//! Experimental v15 sender authority, complementary to stripe_window::Window.
//! This is a local, opt-in laboratory state machine, not a wire protocol or
//! authorization grant. The future authenticated control lane must validate
//! the receiver's ordered codec completion before calling acknowledge.
use crate::stripe_window::{FrameKind, Manifest};
use anyhow::{Result, bail, ensure};
use intralink_core::desktop::{MAX_FRAME_BYTES, MAX_FRAMES, MAX_IN_FLIGHT_RECORDS};
use std::{collections::VecDeque, time::Duration};
use tokio::time::Instant;

#[cfg(any(test, feature = "wan-v15-fixture"))]
#[path = "recovery_v15_async_striped.rs"]
mod async_striped;
#[cfg(any(test, feature = "wan-v15-fixture"))]
#[path = "recovery_v15_fixture_common.rs"]
mod fixture_common;
#[cfg(feature = "wan-v15-fixture")]
pub use async_striped::wan;

#[cfg(test)]
#[path = "recovery_v15_alpn_tests.rs"]
mod alpn_tests;
#[cfg(test)]
#[path = "recovery_v15_continuous_lab.rs"]
mod continuous_lab;
#[cfg(test)]
#[path = "recovery_v15_quic.rs"]
mod quic;
#[path = "recovery_v15_receive.rs"]
pub mod receive;
#[cfg(test)]
#[path = "recovery_v15_sliding_lab.rs"]
mod sliding_lab;
#[path = "recovery_v15_wire.rs"]
pub mod wire;

struct Outstanding {
    manifest: Manifest,
    payload: Box<[u8]>,
    secondary_mask: u64,
    repaired: bool,
    deadline: Instant,
}

/// A canonical subset of the original immutable payload. This borrow cannot
/// outlive the record or mutate the authority while the repair is in use.
pub struct Repair<'a> {
    payload: &'a [u8],
    fragment_bytes: usize,
    mask: u64,
}

impl Repair<'_> {
    pub fn fragments(&self) -> impl Iterator<Item = (usize, &[u8])> + '_ {
        self.payload
            .chunks(self.fragment_bytes)
            .enumerate()
            .filter(|(index, _)| self.mask & (1u64 << index) != 0)
    }
}

/// One global sender credit and retained-payload budget across every lane.
/// Epoch changes are drained barriers. A new epoch admits only its first
/// keyframe until that exact record receives the ordered validated receipt.
pub struct SendWindow {
    outstanding: VecDeque<Outstanding>,
    record_limit: usize,
    byte_limit: usize,
    fragment_bytes: usize,
    lifetime: Duration,
    retained_bytes: usize,
    next: usize,
    epoch: u32,
    needs_keyframe: bool,
    secondary_retired: bool,
    closed: bool,
}

impl SendWindow {
    pub fn new(
        records: usize,
        bytes: usize,
        fragment_bytes: usize,
        lifetime: Duration,
    ) -> Result<Self> {
        ensure!(
            (1..=MAX_IN_FLIGHT_RECORDS).contains(&records)
                && (1..=records * MAX_FRAME_BYTES).contains(&bytes)
                && (MAX_FRAME_BYTES.div_ceil(64)..=MAX_FRAME_BYTES).contains(&fragment_bytes)
                && !lifetime.is_zero()
                && lifetime <= Duration::from_secs(5),
            "Invalid v15 sender limits"
        );
        Ok(Self {
            outstanding: VecDeque::with_capacity(records),
            record_limit: records,
            byte_limit: bytes,
            fragment_bytes,
            lifetime,
            retained_bytes: 0,
            next: 1,
            epoch: 1,
            needs_keyframe: true,
            secondary_retired: false,
            closed: false,
        })
    }

    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    pub fn outstanding(&self) -> usize {
        self.outstanding.len()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn secondary_retired(&self) -> bool {
        self.secondary_retired
    }

    /// Primary/control failure, stop or protocol violation is terminal.
    pub fn abort(&mut self) {
        self.outstanding.clear();
        self.retained_bytes = 0;
        self.closed = true;
    }

    pub fn check_deadlines(&mut self, now: Instant) -> Result<()> {
        ensure!(!self.closed, "v15 sender closed");
        if self.outstanding.iter().any(|r| now >= r.deadline) {
            self.abort();
            bail!("v15 record deadline expired");
        }
        Ok(())
    }

    /// Local admission cannot grant more credit. Ordinary pressure rejects an
    /// admission without changing the sequence or damaging the active session.
    pub fn admit(
        &mut self,
        kind: FrameKind,
        payload: Vec<u8>,
        secondary_mask: u64,
        now: Instant,
    ) -> Result<Manifest> {
        self.check_deadlines(now)?;
        let length = payload.len();
        ensure!(
            self.next <= MAX_FRAMES && (1..=MAX_FRAME_BYTES).contains(&length),
            "Invalid v15 record extent or sequence"
        );
        ensure!(
            self.outstanding.len() < self.record_limit
                && length <= self.byte_limit - self.retained_bytes,
            "v15 global credit unavailable"
        );
        ensure!(
            !self.needs_keyframe || (self.outstanding.is_empty() && kind == FrameKind::Keyframe),
            "v15 epoch needs a validated keyframe"
        );
        if let FrameKind::Delta { base } = kind {
            ensure!(base == self.next - 1, "Invalid v15 delta reference");
        }
        let count = length.div_ceil(self.fragment_bytes);
        let allowed = u64::MAX >> (64 - count);
        ensure!(
            secondary_mask & !allowed == 0 && (!self.secondary_retired || secondary_mask == 0),
            "Invalid v15 secondary assignment"
        );
        let deadline = now
            .checked_add(self.lifetime)
            .ok_or_else(|| anyhow::anyhow!("Invalid v15 deadline"))?;
        let manifest = Manifest {
            sequence: self.next,
            epoch: self.epoch,
            length,
            kind,
        };
        self.outstanding.push_back(Outstanding {
            manifest,
            payload: payload.into_boxed_slice(),
            secondary_mask,
            repaired: false,
            deadline,
        });
        self.retained_bytes += length;
        self.next += 1;
        Ok(manifest)
    }

    /// Local sender access. Never grants remote publication or an extra credit.
    pub fn payload(&mut self, sequence: usize, epoch: u32, now: Instant) -> Result<&[u8]> {
        self.check_deadlines(now)?;
        let record = self
            .outstanding
            .iter()
            .find(|r| r.manifest.sequence == sequence && r.manifest.epoch == epoch)
            .ok_or_else(|| anyhow::anyhow!("Unknown v15 payload"))?;
        Ok(&record.payload)
    }

    /// Retire only future secondary assignments. Existing assignments remain
    /// immutable and can be selectively repaired under their original deadline.
    pub fn retire_secondary(&mut self, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        self.secondary_retired = true;
        Ok(())
    }

    /// Only one repair request per admitted record, and only canonical
    /// fragments actually assigned to the failed secondary lane. Any invalid
    /// authenticated control request closes the session instead of repairing it.
    pub fn request_repair(
        &mut self,
        sequence: usize,
        epoch: u32,
        mask: u64,
        now: Instant,
    ) -> Result<Repair<'_>> {
        self.check_deadlines(now)?;
        let position = self.outstanding.iter().position(|record| {
            record.manifest.sequence == sequence && record.manifest.epoch == epoch
        });
        let Some(index) = position.filter(|&index| {
            let record = &self.outstanding[index];
            !record.repaired && mask != 0 && mask & !record.secondary_mask == 0
        }) else {
            self.abort();
            bail!("Invalid or repeated v15 repair request");
        };
        self.secondary_retired = true;
        let record = &mut self.outstanding[index];
        record.repaired = true;
        Ok(Repair {
            payload: &record.payload,
            fragment_bytes: self.fragment_bytes,
            mask,
        })
    }

    /// Only the oldest exact receipt releases credit, never repair or replay.
    pub fn acknowledge(&mut self, sequence: usize, epoch: u32, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        if !self
            .outstanding
            .front()
            .is_some_and(|r| r.manifest.sequence == sequence && r.manifest.epoch == epoch)
        {
            self.abort();
            bail!("Invalid or repeated v15 ordered receipt");
        }
        let record = self.outstanding.pop_front().expect("Verified front record");
        self.retained_bytes -= record.manifest.length;
        if self.needs_keyframe {
            debug_assert_eq!(record.manifest.kind, FrameKind::Keyframe);
            self.needs_keyframe = false;
        }
        Ok(())
    }

    /// Local, drained epoch barrier. Never reset the global sequence.
    pub fn advance_epoch(&mut self, epoch: u32, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        ensure!(
            self.outstanding.is_empty()
                && !self.needs_keyframe
                && self.epoch.checked_add(1) == Some(epoch),
            "Invalid v15 drained epoch barrier"
        );
        self.epoch = epoch;
        self.needs_keyframe = true;
        Ok(())
    }

    /// No success on early End. The eventual wire must independently bind
    /// the final authenticated receipt and FIN before reporting completion.
    pub fn finish(&mut self, last: usize, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let valid = !self.needs_keyframe
            && self.outstanding.is_empty()
            && last != 0
            && last == self.next - 1;
        self.abort();
        ensure!(valid, "Invalid v15 End");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stripe_window::{Insertion, Window};

    const F: usize = MAX_FRAME_BYTES.div_ceil(64);
    const T: Duration = Duration::from_secs(1);

    fn sender() -> SendWindow {
        SendWindow::new(2, 4 * F, F, T).unwrap()
    }

    #[test]
    fn exact_repair_with_existing_receiver_and_epoch_barrier() -> Result<()> {
        let now = Instant::now();
        let mut tx = sender();
        let mut rx = Window::new(2, 4 * F, F, T)?;
        let bytes = vec![37; 2 * F + 7];
        let first = tx.admit(FrameKind::Keyframe, bytes.clone(), 0b110, now)?;
        assert!(
            tx.admit(FrameKind::Delta { base: 1 }, vec![1], 0, now)
                .is_err()
        );
        rx.reserve(first, now)?;
        let original = tx.payload(1, 1, now)?;
        assert_eq!(
            rx.insert(1, 1, 0, &original[..F], now)?,
            Insertion::Accepted
        );
        assert_eq!(
            rx.insert(1, 1, 1, &original[F..2 * F], now)?,
            Insertion::Accepted
        );
        assert_eq!(
            rx.insert(1, 1, 1, &original[F..2 * F], now)?,
            Insertion::Duplicate
        );
        let mask = rx.request_repair(1, now)?;
        assert_eq!(mask, 0b100);
        let repair = tx.request_repair(1, 1, mask, now)?;
        let fragments: Vec<_> = repair.fragments().collect();
        assert_eq!(fragments, vec![(2, &bytes[2 * F..])]);
        for (index, data) in fragments {
            assert_eq!(rx.insert(1, 1, index, data, now)?, Insertion::Accepted);
        }
        assert_eq!(tx.retained_bytes(), bytes.len());
        assert!(tx.secondary_retired());
        assert_eq!(
            rx.commit_next(now, |m, data| {
                assert_eq!(m, first);
                assert_eq!(data, bytes);
                Ok(())
            })?,
            Some(first)
        );
        tx.acknowledge(1, 1, now)?;
        assert_eq!((tx.outstanding(), tx.retained_bytes()), (0, 0));
        assert_eq!(rx.insert(1, 1, 2, &bytes[2 * F..], now)?, Insertion::Stale);
        assert!(
            tx.admit(FrameKind::Delta { base: 1 }, vec![1], 1, now)
                .is_err()
        );
        let next = tx.admit(FrameKind::Delta { base: 1 }, vec![2; F], 0, now)?;
        assert_eq!(next.sequence, 2);
        rx.reserve(next, now)?;
        rx.insert(2, 1, 0, tx.payload(2, 1, now)?, now)?;
        assert!(tx.advance_epoch(2, now).is_err());
        rx.commit_next(now, |_, data| {
            assert_eq!(data, vec![2; F]);
            Ok(())
        })?;
        tx.acknowledge(2, 1, now)?;
        tx.advance_epoch(2, now)?;
        rx.advance_epoch(2, now)?;
        assert!(
            tx.admit(FrameKind::Delta { base: 2 }, vec![3], 0, now)
                .is_err()
        );
        let third = tx.admit(FrameKind::Keyframe, vec![4], 0, now)?;
        assert_eq!((third.sequence, third.epoch), (3, 2));
        rx.reserve(third, now)?;
        rx.insert(3, 2, 0, tx.payload(3, 2, now)?, now)?;
        rx.commit_next(now, |_, data| {
            assert_eq!(data, [4]);
            Ok(())
        })?;
        tx.acknowledge(3, 2, now)?;
        rx.finish(3, now)?;
        tx.finish(3, now)?;
        assert!(tx.is_closed());
        Ok(())
    }

    #[test]
    fn global_record_and_byte_credits_and_immutable_assignments() -> Result<()> {
        let now = Instant::now();
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![0], 0, now)?;
        tx.acknowledge(1, 1, now)?;
        tx.admit(FrameKind::Delta { base: 1 }, vec![1; 3 * F], 0b010, now)?;
        assert!(
            tx.admit(FrameKind::Delta { base: 2 }, vec![2; 2 * F], 0, now)
                .is_err()
        );
        tx.admit(FrameKind::Delta { base: 2 }, vec![2; F], 1, now)?;
        assert_eq!((tx.outstanding(), tx.retained_bytes()), (2, 4 * F));
        assert!(
            tx.admit(FrameKind::Delta { base: 3 }, vec![3], 0, now)
                .is_err()
        );
        tx.retire_secondary(now)?;
        assert_eq!(
            tx.request_repair(3, 1, 1, now)?.fragments().next(),
            Some((0, vec![2; F].as_slice()))
        );
        assert_eq!(
            tx.request_repair(2, 1, 0b010, now)?.fragments().next(),
            Some((1, vec![1; F].as_slice()))
        );
        tx.acknowledge(2, 1, now)?;
        tx.acknowledge(3, 1, now)?;
        assert_eq!(tx.retained_bytes(), 0);
        Ok(())
    }

    #[test]
    fn invalid_remote_control_expiry_and_stop_are_terminal() -> Result<()> {
        let now = Instant::now();
        for (sequence, epoch, mask) in [
            (0, 1, 2),
            (1, 0, 2),
            (1, 2, 2),
            (1, 1, 0),
            (1, 1, 1),
            (1, 1, 4),
        ] {
            let mut tx = sender();
            tx.admit(FrameKind::Keyframe, vec![1; 2 * F], 2, now)?;
            assert!(tx.request_repair(sequence, epoch, mask, now).is_err());
            assert!(tx.is_closed());
            assert_eq!(tx.retained_bytes(), 0);
        }
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![1; 2 * F], 2, now)?;
        tx.request_repair(1, 1, 2, now)?;
        assert!(tx.request_repair(1, 1, 2, now).is_err());
        assert!(tx.is_closed());
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![1], 0, now)?;
        tx.acknowledge(1, 1, now)?;
        tx.admit(FrameKind::Delta { base: 1 }, vec![2], 0, now)?;
        tx.admit(FrameKind::Delta { base: 2 }, vec![3], 0, now)?;
        assert!(tx.acknowledge(3, 1, now).is_err());
        assert!(tx.is_closed());
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![1], 0, now)?;
        assert!(tx.check_deadlines(now + T).is_err());
        assert_eq!(tx.retained_bytes(), 0);
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![1], 0, now)?;
        assert!(tx.finish(1, now).is_err());
        assert!(tx.is_closed());
        let mut tx = sender();
        tx.admit(FrameKind::Keyframe, vec![1], 0, now)?;
        tx.abort();
        assert!(tx.payload(1, 1, now).is_err());
        assert_eq!(tx.retained_bytes(), 0);
        Ok(())
    }
}
