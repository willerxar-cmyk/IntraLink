//! Experimental, transport-neutral reassembly for explicitly negotiated media.
//! No socket, codec, capture or input authority is granted by this state machine.
use anyhow::{Result, bail, ensure};
use intralink_core::desktop::{MAX_FRAME_BYTES, MAX_FRAMES, MAX_IN_FLIGHT_RECORDS};
use std::{collections::VecDeque, time::Duration};
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Keyframe,
    Delta { base: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub sequence: usize,
    pub epoch: u32,
    pub length: usize,
    pub kind: FrameKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insertion {
    Accepted,
    Duplicate,
    Stale,
}

struct Pending {
    manifest: Manifest,
    bytes: Vec<u8>,
    deadline: Instant,
    present: u64,
    expected: u64,
    repair_requested: bool,
    detached: bool,
}

/// One global credit and allocation budget, not one per lane. Control admits
/// manifests in order; authenticated data lanes may complete in any order.
/// Canonical fragment extents preclude arbitrary overlap and unbounded metadata.
pub struct Window {
    pending: VecDeque<Pending>,
    record_limit: usize,
    byte_limit: usize,
    fragment_bytes: usize,
    lifetime: Duration,
    reserved_bytes: usize,
    next: usize,
    epoch: u32,
    needs_keyframe: bool,
    closed: bool,
}

impl Window {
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
            "Invalid reassembly limits"
        );
        Ok(Self {
            pending: VecDeque::with_capacity(records),
            record_limit: records,
            byte_limit: bytes,
            fragment_bytes,
            lifetime,
            reserved_bytes: 0,
            next: 1,
            epoch: 1,
            needs_keyframe: true,
            closed: false,
        })
    }

    pub fn reserved_bytes(&self) -> usize {
        self.reserved_bytes
    }

    pub fn outstanding(&self) -> usize {
        self.pending.len()
    }

    /// Cancel all records and permanently close this session state.
    pub fn abort(&mut self) {
        self.pending.clear();
        self.reserved_bytes = 0;
        self.closed = true;
    }

    // Invalid protocol input, expired record or invalid codec payload is terminal.
    fn checked<T>(&mut self, result: Result<T>) -> Result<T> {
        if result.is_err() {
            self.abort();
        }
        result
    }

    pub fn check_deadlines(&mut self, now: Instant) -> Result<()> {
        ensure!(!self.closed, "Reassembly session closed");
        if self.pending.iter().any(|record| now >= record.deadline) {
            self.abort();
            bail!("Reassembly deadline expired");
        }
        Ok(())
    }

    /// A profile change is an ordered control barrier; the next manifest must
    /// establish a fresh reference. Sequence numbers never reset.
    pub fn advance_epoch(&mut self, epoch: u32, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = self.advance_epoch_inner(epoch);
        self.checked(result)
    }

    fn advance_epoch_inner(&mut self, epoch: u32) -> Result<()> {
        ensure!(
            self.pending.is_empty() && self.epoch.checked_add(1) == Some(epoch),
            "Invalid profile barrier"
        );
        self.epoch = epoch;
        self.needs_keyframe = true;
        Ok(())
    }

    pub fn reserve(&mut self, manifest: Manifest, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = self.reserve_inner(manifest, now, false);
        self.checked(result)
    }

    // The sliding driver owns one admitted buffer in a bounded worker. It
    // must return that exact complete record before ordered validation.
    pub(crate) fn reserve_detached(&mut self, manifest: Manifest, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = self.reserve_inner(manifest, now, true);
        self.checked(result)
    }

    fn reserve_inner(&mut self, manifest: Manifest, now: Instant, detached: bool) -> Result<()> {
        ensure!(
            manifest.sequence == self.next + self.pending.len()
                && manifest.sequence <= MAX_FRAMES
                && manifest.epoch == self.epoch
                && (1..=MAX_FRAME_BYTES).contains(&manifest.length),
            "Invalid record manifest"
        );
        ensure!(
            self.pending.len() < self.record_limit
                && manifest.length <= self.byte_limit - self.reserved_bytes,
            "Global reassembly credit exceeded"
        );
        if let FrameKind::Delta { base } = manifest.kind {
            ensure!(
                !self.needs_keyframe && base == manifest.sequence - 1,
                "Missing or invalid frame reference"
            );
        }
        let count = manifest.length.div_ceil(self.fragment_bytes);
        let expected = u64::MAX >> (64 - count);
        let deadline = now
            .checked_add(self.lifetime)
            .ok_or_else(|| anyhow::anyhow!("Invalid deadline"))?;
        self.pending.push_back(Pending {
            manifest,
            bytes: if detached {
                Vec::new()
            } else {
                vec![0; manifest.length]
            },
            deadline,
            present: 0,
            expected,
            repair_requested: false,
            detached,
        });
        self.reserved_bytes += manifest.length;
        self.needs_keyframe = false;
        Ok(())
    }

    pub fn insert(
        &mut self,
        sequence: usize,
        epoch: u32,
        index: usize,
        bytes: &[u8],
        now: Instant,
    ) -> Result<Insertion> {
        self.check_deadlines(now)?;
        let result = self.insert_inner(sequence, epoch, index, bytes);
        self.checked(result)
    }

    fn insert_inner(
        &mut self,
        sequence: usize,
        epoch: u32,
        index: usize,
        bytes: &[u8],
    ) -> Result<Insertion> {
        ensure!(sequence != 0 && epoch != 0, "Invalid fragment identity");
        if sequence < self.next && epoch <= self.epoch {
            return Ok(Insertion::Stale);
        }
        ensure!(
            sequence >= self.next && epoch == self.epoch,
            "Invalid fragment epoch"
        );
        let record = self
            .pending
            .get_mut(sequence - self.next)
            .ok_or_else(|| anyhow::anyhow!("Fragment without admitted manifest"))?;
        ensure!(
            !record.detached && index < 64 && record.expected & (1u64 << index) != 0,
            "Invalid fragment index"
        );
        let bit = 1u64 << index;
        let start = index * self.fragment_bytes;
        let end = (start + self.fragment_bytes).min(record.manifest.length);
        ensure!(bytes.len() == end - start, "Invalid fragment extent");
        let destination = &mut record.bytes[start..end];
        if record.present & bit != 0 {
            ensure!(destination == bytes, "Conflicting duplicate fragment");
            return Ok(Insertion::Duplicate);
        }
        destination.copy_from_slice(bytes);
        record.present |= bit;
        Ok(Insertion::Accepted)
    }

    /// A single selective replay request per admitted record, never an
    /// extension of its absolute deadline. The bitmap names canonical ranges.
    pub fn request_repair(&mut self, sequence: usize, now: Instant) -> Result<u64> {
        self.check_deadlines(now)?;
        let result = self.repair_inner(sequence);
        self.checked(result)
    }

    fn repair_inner(&mut self, sequence: usize) -> Result<u64> {
        let index = sequence
            .checked_sub(self.next)
            .ok_or_else(|| anyhow::anyhow!("Stale repair request"))?;
        let record = self
            .pending
            .get_mut(index)
            .ok_or_else(|| anyhow::anyhow!("Unknown repair record"))?;
        let missing = record.expected & !record.present;
        ensure!(
            !record.detached && !record.repair_requested && missing != 0,
            "Repeated or empty repair request"
        );
        record.repair_requested = true;
        Ok(missing)
    }

    /// The caller validates/applies the actual codec atomically before a receipt
    /// becomes eligible. A later complete record cannot skip a missing base.
    /// A returned manifest is the sole logical receipt; no duplicate ACK.
    pub fn commit_next(
        &mut self,
        now: Instant,
        validate: impl FnOnce(Manifest, &[u8]) -> Result<()>,
    ) -> Result<Option<Manifest>> {
        Ok(self
            .commit_next_recycled(now, validate)?
            .map(|(manifest, _)| manifest))
    }

    // The caller retains a bounded record credit until the verified complete
    // detached buffer is returned. No fragment insertion is permitted while
    // it is detached.
    pub(crate) fn restore_complete(
        &mut self,
        manifest: Manifest,
        bytes: Vec<u8>,
        present: u64,
        now: Instant,
    ) -> Result<()> {
        self.check_deadlines(now)?;
        let result = (|| {
            let index = manifest
                .sequence
                .checked_sub(self.next)
                .ok_or_else(|| anyhow::anyhow!("Stale detached record"))?;
            let record = self
                .pending
                .get_mut(index)
                .ok_or_else(|| anyhow::anyhow!("Unknown detached record"))?;
            ensure!(
                record.detached
                    && record.manifest == manifest
                    && bytes.len() == manifest.length
                    && bytes.capacity() <= MAX_FRAME_BYTES
                    && present == record.expected,
                "Invalid detached completion"
            );
            record.bytes = bytes;
            record.present = present;
            record.detached = false;
            Ok(())
        })();
        self.checked(result)
    }

    pub(crate) fn commit_next_recycled(
        &mut self,
        now: Instant,
        validate: impl FnOnce(Manifest, &[u8]) -> Result<()>,
    ) -> Result<Option<(Manifest, Vec<u8>)>> {
        self.check_deadlines(now)?;
        let Some(record) = self.pending.front() else {
            return Ok(None);
        };
        if record.present != record.expected {
            return Ok(None);
        }
        let result = validate(record.manifest, &record.bytes);
        self.checked(result)?;
        let record = self.pending.pop_front().expect("validated front record");
        self.reserved_bytes -= record.manifest.length;
        self.next += 1;
        Ok(Some((record.manifest, record.bytes)))
    }

    /// No silent success on early End, including a fully assembled but
    /// unpublished record. The caller sends End ACK only after this succeeds.
    pub fn finish(&mut self, last: usize, now: Instant) -> Result<()> {
        self.check_deadlines(now)?;
        let result = if self.pending.is_empty() && last == self.next - 1 && last != 0 {
            Ok(())
        } else {
            Err(anyhow::anyhow!("Invalid reassembly End"))
        };
        self.abort();
        result
    }
}

#[cfg(test)]
#[path = "stripe_window_tests.rs"]
mod tests;
