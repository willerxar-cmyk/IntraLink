//! Experimental v15 receiver authority, not a network endpoint.
//! Reuse the bounded reassembler; authenticate control and lane identity in
//! the future transport before invoking this API. No codec or capture grant.
use crate::stripe_window::{FrameKind, Insertion, Manifest, Window};
use anyhow::{Result, bail, ensure};
use intralink_core::desktop::{MAX_FRAME_BYTES, MAX_FRAMES};
use std::{collections::VecDeque, time::Duration};
use tokio::time::Instant;

/// Source of a fragment, established by the local authenticated driver,
/// never a lane label supplied by a remote fragment header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Primary,
    Secondary,
    Repair,
}

struct Admission {
    manifest: Manifest,
    expected: u64,
    secondary: u64,
    present: u64,
    repair: u64,
}

/// One receiver budget, sequence, epoch and publication authority. The
/// underlying Window is the only owner of payload buffers; this wrapper
/// keeps at most one fixed-size lane-assignment entry per admitted record.
pub struct ReceiveWindow {
    window: Window,
    admitted: VecDeque<Admission>,
    fragment_bytes: usize,
    next: usize,
    epoch: u32,
    needs_keyframe: bool,
    secondary_retired: bool,
    closed: bool,
}

impl ReceiveWindow {
    pub fn new(
        records: usize,
        bytes: usize,
        fragment_bytes: usize,
        lifetime: Duration,
    ) -> Result<Self> {
        Ok(Self {
            window: Window::new(records, bytes, fragment_bytes, lifetime)?,
            admitted: VecDeque::with_capacity(records),
            fragment_bytes,
            next: 1,
            epoch: 1,
            needs_keyframe: true,
            secondary_retired: false,
            closed: false,
        })
    }

    pub fn outstanding(&self) -> usize {
        self.window.outstanding()
    }

    pub fn reserved_bytes(&self) -> usize {
        self.window.reserved_bytes()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn secondary_retired(&self) -> bool {
        self.secondary_retired
    }

    /// Primary/control loss, malformed remote input or local stop. Nothing
    /// can reopen this instance or release a second receipt after abort.
    pub fn abort(&mut self) {
        self.window.abort();
        self.admitted.clear();
        self.closed = true;
    }

    fn checked<T>(&mut self, result: Result<T>) -> Result<T> {
        if result.is_err() {
            self.abort();
        }
        result
    }

    pub fn check_deadlines(&mut self, now: Instant) -> Result<()> {
        ensure!(!self.closed, "v15 receiver closed");
        let result = self.window.check_deadlines(now);
        self.checked(result)
    }

    /// The admitted assignment is immutable and bounded. A keyframe is a
    /// publication barrier, not just a manifest tag: until its validation
    /// succeeds, another record in that epoch is not admitted.
    pub fn reserve(&mut self, manifest: Manifest, secondary_mask: u64, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = self.reserve_inner(manifest, secondary_mask, now);
        self.checked(result)
    }

    fn reserve_inner(
        &mut self,
        manifest: Manifest,
        secondary_mask: u64,
        now: Instant,
    ) -> Result<()> {
        ensure!(
            manifest.epoch == self.epoch
                && manifest.sequence == self.next + self.admitted.len()
                && manifest.sequence <= MAX_FRAMES
                && (1..=MAX_FRAME_BYTES).contains(&manifest.length),
            "Invalid v15 receiver manifest"
        );
        ensure!(
            !self.needs_keyframe
                || (self.admitted.is_empty() && manifest.kind == FrameKind::Keyframe),
            "v15 receiver needs a validated keyframe"
        );
        let count = manifest.length.div_ceil(self.fragment_bytes);
        let expected = u64::MAX >> (64 - count);
        ensure!(
            secondary_mask & !expected == 0 && (!self.secondary_retired || secondary_mask == 0),
            "Invalid v15 receiver lane assignment"
        );
        self.window.reserve(manifest, now)?;
        self.admitted.push_back(Admission {
            manifest,
            expected,
            secondary: secondary_mask,
            present: 0,
            repair: 0,
        });
        Ok(())
    }

    /// The actual trusted lane must agree with the admitted mask or the
    /// one requested repair. Committed records have no retained proof, so
    /// every stale replay is terminal rather than silently accepted.
    pub fn insert(
        &mut self,
        lane: Lane,
        sequence: usize,
        epoch: u32,
        index: usize,
        bytes: &[u8],
        now: Instant,
    ) -> Result<Insertion> {
        self.check_deadlines(now)?;
        let result = self.insert_inner(lane, sequence, epoch, index, bytes, now);
        self.checked(result)
    }

    fn insert_inner(
        &mut self,
        lane: Lane,
        sequence: usize,
        epoch: u32,
        index: usize,
        bytes: &[u8],
        now: Instant,
    ) -> Result<Insertion> {
        ensure!(
            sequence > 0
                && sequence <= MAX_FRAMES
                && epoch != 0
                && index < 64
                && !bytes.is_empty()
                && bytes.len() <= self.fragment_bytes,
            "Invalid v15 fragment envelope"
        );
        ensure!(
            sequence >= self.next && epoch == self.epoch,
            "Invalid v15 fragment epoch"
        );
        let record = self
            .admitted
            .get_mut(sequence - self.next)
            .ok_or_else(|| anyhow::anyhow!("v15 fragment without admission"))?;
        let bit = 1u64 << index;
        ensure!(record.expected & bit != 0, "Invalid v15 fragment index");
        let allowed = match lane {
            Lane::Primary => record.secondary & bit == 0,
            Lane::Secondary => !self.secondary_retired && record.secondary & bit != 0,
            Lane::Repair => self.secondary_retired && record.repair & bit != 0,
        };
        ensure!(allowed, "v15 fragment arrived on an unapproved lane");
        let result = self.window.insert(sequence, epoch, index, bytes, now)?;
        record.present |= bit;
        Ok(result)
    }

    /// A locally verified secondary loss cannot reactivate that lane. The
    /// driver must stop delivering from it before calling this method.
    /// Existing assignments remain immutable until acknowledged.
    pub fn retire_secondary(&mut self, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        self.secondary_retired = true;
        Ok(())
    }

    /// Called only after the driver has finished the original primary
    /// transfer for this record. Missing primary data is terminal, not an
    /// excuse for repair. A repair never extends the original deadline.
    pub fn request_repair(&mut self, sequence: usize, now: Instant) -> Result<u64> {
        self.check_deadlines(now)?;
        let result = self.request_repair_inner(sequence, now);
        self.checked(result)
    }

    fn request_repair_inner(&mut self, sequence: usize, now: Instant) -> Result<u64> {
        ensure!(self.secondary_retired, "v15 secondary has not retired");
        let index = sequence
            .checked_sub(self.next)
            .ok_or_else(|| anyhow::anyhow!("Stale v15 repair record"))?;
        let record = self
            .admitted
            .get_mut(index)
            .ok_or_else(|| anyhow::anyhow!("Unknown v15 repair record"))?;
        let missing = record.expected & !record.present;
        ensure!(
            record.repair == 0 && missing != 0 && missing & !record.secondary == 0,
            "Invalid v15 selective repair"
        );
        let mask = self.window.request_repair(sequence, now)?;
        ensure!(mask == missing, "v15 reassembly mask mismatch");
        record.repair = mask;
        Ok(mask)
    }

    /// Only ordered, actual codec validation releases a logical receipt.
    /// A complete later record cannot publish ahead of its base.
    pub fn commit_next(
        &mut self,
        now: Instant,
        validate: impl FnOnce(Manifest, &[u8]) -> Result<()>,
    ) -> Result<Option<Manifest>> {
        self.check_deadlines(now)?;
        let result = self.commit_inner(now, validate);
        self.checked(result)
    }

    fn commit_inner(
        &mut self,
        now: Instant,
        validate: impl FnOnce(Manifest, &[u8]) -> Result<()>,
    ) -> Result<Option<Manifest>> {
        let Some(front) = self.admitted.front() else {
            return Ok(None);
        };
        if front.present != front.expected {
            return Ok(None);
        }
        let expected = front.manifest;
        let committed = self.window.commit_next(now, |manifest, data| {
            ensure!(manifest == expected, "v15 receiver manifest mismatch");
            validate(manifest, data)
        })?;
        ensure!(
            committed == Some(expected),
            "v15 receiver completion mismatch"
        );
        self.admitted.pop_front();
        self.next += 1;
        self.needs_keyframe = false;
        Ok(committed)
    }

    /// An authenticated remote epoch command is legal only at a fully
    /// drained, validated boundary; invalid control permanently closes.
    pub fn advance_epoch(&mut self, last: usize, epoch: u32, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = (|| {
            ensure!(
                !self.needs_keyframe
                    && self.admitted.is_empty()
                    && last == self.next - 1
                    && last != 0
                    && self.epoch.checked_add(1) == Some(epoch),
                "Invalid v15 receiver epoch barrier"
            );
            self.window.advance_epoch(epoch, now)?;
            self.epoch = epoch;
            self.needs_keyframe = true;
            Ok(())
        })();
        self.checked(result)
    }

    /// Call after the authenticated control End and verified lane FINs.
    /// The future driver, not this model, must prove the actual FINs.
    pub fn finish(&mut self, last: usize, epoch: u32, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        if epoch != self.epoch
            || self.needs_keyframe
            || !self.admitted.is_empty()
            || last == 0
            || last != self.next - 1
        {
            self.abort();
            bail!("Invalid v15 receiver End");
        }
        let result = self.window.finish(last, now);
        self.abort();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery_v15::SendWindow;

    const F: usize = MAX_FRAME_BYTES.div_ceil(64);
    const T: Duration = Duration::from_secs(1);

    fn receiver() -> ReceiveWindow {
        ReceiveWindow::new(3, 8 * F, F, T).unwrap()
    }

    fn manifest(sequence: usize, epoch: u32, length: usize, kind: FrameKind) -> Manifest {
        Manifest {
            sequence,
            epoch,
            length,
            kind,
        }
    }

    fn first(rx: &mut ReceiveWindow, now: Instant) -> Result<()> {
        rx.reserve(manifest(1, 1, 1, FrameKind::Keyframe), 0, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, &[7], now)?;
        assert_eq!(
            rx.commit_next(now, |_, data| {
                assert_eq!(data, [7]);
                Ok(())
            })?
            .unwrap()
            .sequence,
            1
        );
        Ok(())
    }

    #[test]
    fn real_sender_receiver_model_orders_partial_repair_and_epoch() -> Result<()> {
        let now = Instant::now();
        let mut rx = receiver();
        let mut tx = SendWindow::new(3, 8 * F, F, T)?;
        let m = tx.admit(FrameKind::Keyframe, vec![7], 0, now)?;
        rx.reserve(m, 0, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, tx.payload(1, 1, now)?, now)?;
        rx.commit_next(now, |_, data| {
            assert_eq!(data, [7]);
            Ok(())
        })?;
        tx.acknowledge(1, 1, now)?;
        let payload = vec![11; F + 3];
        let m2 = tx.admit(FrameKind::Delta { base: 1 }, payload.clone(), 2, now)?;
        let m3 = tx.admit(FrameKind::Delta { base: 2 }, vec![13], 0, now)?;
        rx.reserve(m2, 2, now)?;
        rx.reserve(m3, 0, now)?;
        rx.insert(Lane::Primary, 3, 1, 0, tx.payload(3, 1, now)?, now)?;
        assert!(
            rx.commit_next(now, |_, _| panic!("Out-of-order publication"))?
                .is_none()
        );
        rx.insert(Lane::Primary, 2, 1, 0, &tx.payload(2, 1, now)?[..F], now)?;
        rx.retire_secondary(now)?;
        let mask = rx.request_repair(2, now)?;
        assert_eq!(mask, 2);
        let repair = tx.request_repair(2, 1, mask, now)?;
        for (index, data) in repair.fragments() {
            assert_eq!(
                rx.insert(Lane::Repair, 2, 1, index, data, now)?,
                Insertion::Accepted
            );
            assert_eq!(
                rx.insert(Lane::Repair, 2, 1, index, data, now)?,
                Insertion::Duplicate
            );
        }
        assert_eq!(rx.reserved_bytes(), payload.len() + 1);
        assert_eq!(
            rx.commit_next(now, |m, data| {
                assert_eq!(m, m2);
                assert_eq!(data, payload);
                Ok(())
            })?,
            Some(m2)
        );
        tx.acknowledge(2, 1, now)?;
        assert_eq!(
            rx.commit_next(now, |m, data| {
                assert_eq!(m, m3);
                assert_eq!(data, [13]);
                Ok(())
            })?,
            Some(m3)
        );
        tx.acknowledge(3, 1, now)?;
        assert_eq!((rx.outstanding(), rx.reserved_bytes()), (0, 0));
        assert!(rx.secondary_retired() && tx.secondary_retired());
        tx.advance_epoch(2, now)?;
        rx.advance_epoch(3, 2, now)?;
        let m4 = tx.admit(FrameKind::Keyframe, vec![17], 0, now)?;
        rx.reserve(m4, 0, now)?;
        rx.insert(Lane::Primary, 4, 2, 0, tx.payload(4, 2, now)?, now)?;
        assert_eq!(
            rx.commit_next(now, |_, bytes| {
                assert_eq!(bytes, [17]);
                Ok(())
            })?,
            Some(m4)
        );
        tx.acknowledge(4, 2, now)?;
        rx.finish(4, 2, now)?;
        tx.finish(4, now)?;
        assert!(rx.is_closed() && tx.is_closed());
        Ok(())
    }

    #[test]
    fn first_keyframe_must_be_validated_and_barriers_are_drained() -> Result<()> {
        let now = Instant::now();
        for kind in [FrameKind::Delta { base: 1 }, FrameKind::Keyframe] {
            let mut rx = receiver();
            rx.reserve(manifest(1, 1, 1, FrameKind::Keyframe), 0, now)?;
            assert!(rx.reserve(manifest(2, 1, 1, kind), 0, now).is_err());
            assert!(rx.is_closed());
            assert_eq!(rx.reserved_bytes(), 0);
        }
        let mut rx = receiver();
        first(&mut rx, now)?;
        rx.reserve(manifest(2, 1, 1, FrameKind::Delta { base: 1 }), 0, now)?;
        assert!(rx.advance_epoch(1, 2, now).is_err());
        assert!(rx.is_closed());
        let mut rx = receiver();
        first(&mut rx, now)?;
        rx.advance_epoch(1, 2, now)?;
        assert!(
            rx.reserve(manifest(2, 2, 1, FrameKind::Delta { base: 1 }), 0, now)
                .is_err()
        );
        assert!(rx.is_closed());
        Ok(())
    }

    #[test]
    fn wrong_lane_unsolicited_repair_and_conflicting_duplicate_are_terminal() -> Result<()> {
        let now = Instant::now();
        for (lane, index) in [(Lane::Primary, 1), (Lane::Secondary, 0), (Lane::Repair, 1)] {
            let mut rx = receiver();
            rx.reserve(manifest(1, 1, F + 1, FrameKind::Keyframe), 2, now)?;
            let data = if index == 0 { vec![1; F] } else { vec![1] };
            assert!(rx.insert(lane, 1, 1, index, &data, now).is_err());
            assert!(rx.is_closed());
            assert_eq!(rx.reserved_bytes(), 0);
        }
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, 1, FrameKind::Keyframe), 0, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, &[1], now)?;
        assert!(rx.insert(Lane::Primary, 1, 1, 0, &[2], now).is_err());
        assert!(rx.is_closed());
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, F + 1, FrameKind::Keyframe), 2, now)?;
        rx.retire_secondary(now)?;
        assert!(rx.insert(Lane::Secondary, 1, 1, 1, &[1], now).is_err());
        assert!(rx.is_closed());
        Ok(())
    }

    #[test]
    fn repair_requires_retirement_complete_primary_and_one_request() -> Result<()> {
        let now = Instant::now();
        for (retire, primary) in [(false, true), (true, false)] {
            let mut rx = receiver();
            rx.reserve(manifest(1, 1, F + 1, FrameKind::Keyframe), 2, now)?;
            if primary {
                rx.insert(Lane::Primary, 1, 1, 0, &vec![1; F], now)?;
            }
            if retire {
                rx.retire_secondary(now)?;
            }
            assert!(rx.request_repair(1, now).is_err());
            assert!(rx.is_closed());
            assert_eq!(rx.reserved_bytes(), 0);
        }
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, F + 1, FrameKind::Keyframe), 2, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, &vec![1; F], now)?;
        rx.retire_secondary(now)?;
        assert_eq!(rx.request_repair(1, now)?, 2);
        assert!(rx.request_repair(1, now).is_err());
        assert!(rx.is_closed());
        Ok(())
    }

    #[test]
    fn stale_replays_and_wrong_epoch_boundary_fail_closed() -> Result<()> {
        let now = Instant::now();
        for (sequence, epoch, index, data) in [
            (1, 1, 0, vec![7]),
            (1, 1, 0, vec![9]),
            (1, 1, 63, vec![7]),
            (1, 1, 64, vec![7]),
            (1, 2, 0, vec![7]),
        ] {
            let mut rx = receiver();
            first(&mut rx, now)?;
            rx.advance_epoch(1, 2, now)?;
            assert!(
                rx.insert(Lane::Primary, sequence, epoch, index, &data, now)
                    .is_err()
            );
            assert!(rx.is_closed());
            assert_eq!(rx.reserved_bytes(), 0);
        }
        let mut rx = receiver();
        first(&mut rx, now)?;
        assert!(rx.advance_epoch(2, 2, now).is_err());
        assert!(rx.is_closed());
        Ok(())
    }

    #[test]
    fn expired_repair_failed_codec_wrong_end_and_stop_release_all() -> Result<()> {
        let now = Instant::now();
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, F + 1, FrameKind::Keyframe), 2, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, &vec![1; F], now)?;
        rx.retire_secondary(now)?;
        rx.request_repair(1, now)?;
        assert!(rx.insert(Lane::Repair, 1, 1, 1, &[1], now + T).is_err());
        assert_eq!(rx.reserved_bytes(), 0);
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, 1, FrameKind::Keyframe), 0, now)?;
        rx.insert(Lane::Primary, 1, 1, 0, &[7], now)?;
        assert!(rx.commit_next(now, |_, _| bail!("Codec rejected")).is_err());
        assert!(rx.is_closed());
        let mut rx = receiver();
        first(&mut rx, now)?;
        rx.advance_epoch(1, 2, now)?;
        assert!(rx.finish(1, 2, now).is_err());
        assert!(rx.is_closed());
        let mut rx = receiver();
        rx.reserve(manifest(1, 1, 1, FrameKind::Keyframe), 0, now)?;
        rx.abort();
        assert!(rx.insert(Lane::Primary, 1, 1, 0, &[1], now).is_err());
        assert_eq!(rx.reserved_bytes(), 0);
        Ok(())
    }
}
