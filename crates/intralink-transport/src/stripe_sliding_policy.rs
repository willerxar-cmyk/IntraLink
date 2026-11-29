//! Continuous allocation: one nonoverlapping QUIC observation interval per
//! four ordered healthy completions. Worker timing is a service-cost signal,
//! not additive wall-clock time or an independent per-record QUIC sample.
use super::*;
use adaptive::{Confidence, PathReading, Policy, Share};
use window_wire::{FRAGMENT, extent};

const RECORDS_PER_SAMPLE: usize = 4;
const MAX_INTERVAL: Duration = Duration::from_secs(5);

pub(super) fn assigned(length: usize, share: Option<Share>) -> (u64, u64) {
    let selection = share.map_or(0, Share::mask);
    let secondary = (0..length.div_ceil(FRAGMENT))
        .filter(|&index| selection & (1u64 << index) != 0)
        .map(|index| extent(length, index).len() as u64)
        .sum::<u64>();
    (length as u64 - secondary, secondary)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::striped_fixture) struct Assignment {
    pub records: [usize; 3],
    pub primary_bytes: u64,
    pub secondary_bytes: u64,
    pub changes: usize,
    last: Option<Share>,
}

impl Assignment {
    pub fn record(&mut self, length: usize, share: Option<Share>) {
        let (primary, secondary) = assigned(length, share);
        self.primary_bytes += primary;
        self.secondary_bytes += secondary;
        if let Some(share) = share {
            self.records[usize::from(share.tag() - 1)] += 1;
            self.changes += usize::from(self.last.is_some_and(|last| last != share));
            self.last = Some(share);
        }
    }

    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_CONTINUOUS_ADAPTIVE role={role} low_records={} equal_records={} high_records={} share_changes={} primary_assigned_bytes={} secondary_assigned_bytes={} scope=initial_logical_assignment_not_wire_bytes",
            self.records[0],
            self.records[1],
            self.records[2],
            self.changes,
            self.primary_bytes,
            self.secondary_bytes
        );
    }
}

#[derive(Clone, Copy)]
struct Snapshot {
    primary: Option<PathReading>,
    secondary: Option<PathReading>,
    time: Instant,
}

impl Snapshot {
    fn capture(primary: &Connection, secondary: &Connection) -> Self {
        Self {
            primary: PathReading::selected(primary),
            secondary: PathReading::selected(secondary),
            time: Instant::now(),
        }
    }
}

#[derive(Default)]
struct Service {
    records: usize,
    primary_bytes: u64,
    secondary_bytes: u64,
    primary_us: u64,
    secondary_us: u64,
}

impl Service {
    fn add(&mut self, length: usize, share: Share, timing: (u64, u64)) {
        let (primary, secondary) = assigned(length, Some(share));
        self.records += 1;
        self.primary_bytes += primary;
        self.secondary_bytes += secondary;
        self.primary_us += timing.0;
        self.secondary_us += timing.1;
    }

    fn scores(&self, start: Snapshot, end: Snapshot) -> Option<(f64, f64)> {
        let elapsed = end.time.checked_duration_since(start.time)?;
        if elapsed.is_zero() || elapsed > MAX_INTERVAL {
            return None;
        }
        let primary =
            start
                .primary?
                .score_service(end.primary?, self.primary_bytes, self.primary_us)?;
        let secondary = start.secondary?.score_service(
            end.secondary?,
            self.secondary_bytes,
            self.secondary_us,
        )?;
        Some((primary, secondary))
    }
}

pub(super) struct Sampler {
    policy: Policy,
    baseline: Snapshot,
    service: Service,
    warming: bool,
}

impl Sampler {
    pub fn new(primary: &Connection, secondary: &Connection) -> Self {
        Self {
            policy: Policy::default(),
            baseline: Snapshot::capture(primary, secondary),
            service: Service::default(),
            warming: false,
        }
    }

    pub fn share(&self) -> Share {
        self.policy.share()
    }
    pub fn confidence(&self) -> Confidence {
        self.policy.confidence()
    }

    // Old assignments may still be in flight after a decision. Their
    // ordered receipts cannot train the new share. At the first matching
    // receipt, establish a fresh path baseline, then collect new records.
    pub fn observe(
        &mut self,
        primary: &Connection,
        secondary: &Connection,
        share: Share,
        length: usize,
        timing: (u64, u64),
    ) {
        if share != self.share() {
            self.warming = true;
            self.service = Service::default();
            return;
        }
        if self.warming {
            self.baseline = Snapshot::capture(primary, secondary);
            self.warming = false;
            return;
        }
        self.service.add(length, share, timing);
        if self.service.records < RECORDS_PER_SAMPLE {
            return;
        }
        let end = Snapshot::capture(primary, secondary);
        let scores = self.service.scores(self.baseline, end);
        // Move the baseline on *every* sample, including rejected samples.
        // No QUIC packet/byte delta can be consumed by two intervals.
        self.baseline = end;
        self.service = Service::default();
        if self.policy.observe(scores) {
            self.warming = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn striped_fixture_continuous_adaptive_assignment_covers_tails_and_retirement() {
        for length in [1, FRAGMENT + 1, FRAGMENT * 4, MAX_FRAME_BYTES] {
            for share in [
                None,
                Some(Share::Low),
                Some(Share::Equal),
                Some(Share::High),
            ] {
                let (primary, secondary) = assigned(length, share);
                assert_eq!(primary + secondary, length as u64);
                assert!(primary > 0);
                if share.is_none() {
                    assert_eq!(secondary, 0);
                }
            }
        }
        let mut stats = Assignment::default();
        for share in [Some(Share::Equal), Some(Share::Low), Some(Share::Low), None] {
            stats.record(4 * FRAGMENT, share);
        }
        assert_eq!(stats.records, [2, 1, 0]);
        assert_eq!(stats.changes, 1);
        assert_eq!(
            stats.primary_bytes + stats.secondary_bytes,
            (16 * FRAGMENT) as u64
        );
        assert_eq!(stats.secondary_bytes, (4 * FRAGMENT) as u64);
    }
}
