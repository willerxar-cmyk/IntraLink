//! Experimental allocation between two already authenticated connections.
//! This policy cannot open, migrate, authorize or bind a network path.
use super::*;
use iroh::endpoint::{PathId, PathStats};

const MIN_BYTES: u64 = 64 * 1024;
const MIN_PACKETS: u64 = 32;
const STREAK: u8 = 3;
const MAX_SAMPLE_US: u64 = 5_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Share {
    Low,
    #[default]
    Equal,
    High,
}

impl Share {
    pub fn tag(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Equal => 2,
            Self::High => 3,
        }
    }

    pub fn parse(tag: u8) -> Result<Self> {
        match tag {
            1 => Ok(Self::Low),
            2 => Ok(Self::Equal),
            3 => Ok(Self::High),
            _ => anyhow::bail!("Invalid adaptive share"),
        }
    }

    // Every four canonical fragments reserve at least one for each lane.
    // Index 0 always stays on the primary, index 1 on the secondary.
    pub fn mask(self) -> u64 {
        match self {
            Self::Low => 0x2222_2222_2222_2222,
            Self::Equal => 0xaaaa_aaaa_aaaa_aaaa,
            Self::High => 0xeeee_eeee_eeee_eeee,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct PathReading {
    id: PathId,
    stats: PathStats,
}

impl PathReading {
    pub fn selected(connection: &Connection) -> Option<Self> {
        let paths = connection.paths();
        let mut selected = paths.iter().filter(|p| p.is_selected() && p.is_ip());
        let path = selected.next()?;
        if selected.next().is_some() {
            return None;
        }
        Some(Self {
            id: path.id(),
            stats: path.stats(),
        })
    }

    // A new selected path or reset counter invalidates this interval.
    pub fn score(self, end: Self, bytes: u64, receive_us: u64) -> Option<f64> {
        if self.id != end.id {
            return None;
        }
        score_interval(self.stats, end.stats, bytes, receive_us)
    }

    // Continuous workers overlap. Their service durations are summed as
    // work costs, while QUIC counters belong to an independent, disjoint
    // wall-clock interval. Do not equate ACKed bytes to that interval's
    // transmitted bytes; require adequate samples of both instead.
    pub fn score_service(self, end: Self, bytes: u64, service_us: u64) -> Option<f64> {
        if self.id != end.id {
            return None;
        }
        score_with_coverage(
            self.stats,
            end.stats,
            bytes,
            service_us,
            MIN_BYTES,
            4 * MAX_SAMPLE_US,
        )
    }
}

fn score_interval(before: PathStats, end: PathStats, bytes: u64, receive_us: u64) -> Option<f64> {
    score_with_coverage(before, end, bytes, receive_us, bytes, MAX_SAMPLE_US)
}

fn score_with_coverage(
    before: PathStats,
    end: PathStats,
    bytes: u64,
    receive_us: u64,
    minimum_sent: u64,
    maximum_us: u64,
) -> Option<f64> {
    if bytes < MIN_BYTES || !(1..=maximum_us).contains(&receive_us) {
        return None;
    }
    let sent = end.sent_packets.checked_sub(before.sent_packets)?;
    let lost = end.lost_packets.checked_sub(before.lost_packets)?;
    let sent_bytes = end.sent_bytes.checked_sub(before.sent_bytes)?;
    let lost_bytes = end.lost_bytes.checked_sub(before.lost_bytes)?;

    if sent < MIN_PACKETS || sent_bytes < minimum_sent || end.cwnd == 0 || end.rtt.is_zero() {
        return None;
    }
    let rtt = end.rtt.as_secs_f64();
    let variation = (rtt - before.rtt.as_secs_f64()).abs();
    let measured = bytes as f64 * 1_000_000.0 / receive_us.max(1000) as f64;
    // Use receiver-observed completion rate (including scheduling/queue
    // delay), with a conservative congestion/loss/RTT penalty. The
    // receiver's duration is advisory, never a grant or delivery proof.
    let capacity = end.cwnd as f64 / rtt;
    let capacity = end
        .bandwidth_estimate
        .filter(|&bps| bps > 0)
        .map_or(capacity, |bps| capacity.min(bps as f64 / 8.0));
    let packet_loss = lost.min(sent) as f64 / sent as f64;
    let byte_loss = lost_bytes.min(sent_bytes) as f64 / sent_bytes as f64;
    let loss = packet_loss.max(byte_loss);
    let score = measured.min(capacity) * (1.0 - loss) / (1.0 + rtt / 0.020 + variation / 0.010);
    (score.is_finite() && score >= 0.0).then_some(score)
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Confidence {
    pub valid: usize,
    pub uncertain: usize,
    pub decisions: usize,
    pub fallbacks: usize,
}

impl Confidence {
    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_ADAPTIVE_CONFIDENCE role={role} valid_batches={} uncertain_batches={} decisions={} confidence_fallbacks={} scope=sender_completed_active_batches",
            self.valid, self.uncertain, self.decisions, self.fallbacks
        );
    }
}

#[derive(Default, Debug)]
pub(super) struct Policy {
    share: Share,
    candidate: Share,
    streak: u8,
    uncertain: u8,
    confidence: Confidence,
}

impl Policy {
    pub fn share(&self) -> Share {
        self.share
    }

    pub fn confidence(&self) -> Confidence {
        self.confidence
    }

    // Three consecutive confident intervals are required to move one step.
    // A wider exit threshold prevents chatter near an allocation boundary.
    pub fn observe(&mut self, scores: Option<(f64, f64)>) -> bool {
        let Some((primary, secondary)) = scores.filter(|(a, b)| {
            a.is_finite()
                && b.is_finite()
                && *a >= 0.0
                && *b >= 0.0
                && (*a + *b).is_finite()
                && *a + *b > 0.0
        }) else {
            self.streak = 0;
            self.uncertain = self.uncertain.saturating_add(1);
            self.confidence.uncertain += 1;
            // If observations remain insufficient, stop favoring an old
            // estimate. The independent lane retirement rules still win.
            if self.uncertain >= STREAK && self.share != Share::Equal {
                self.share = Share::Equal;
                self.confidence.decisions += 1;
                self.confidence.fallbacks += 1;
                return true;
            }
            return false;
        };
        self.uncertain = 0;
        self.confidence.valid += 1;
        let fraction = secondary / (primary + secondary);
        let desired = match self.share {
            Share::Equal if fraction < 0.35 => Share::Low,
            Share::Equal if fraction > 0.65 => Share::High,
            Share::Low if fraction > 0.45 => Share::Equal,
            Share::High if fraction < 0.55 => Share::Equal,
            current => current,
        };
        if desired == self.share {
            self.streak = 0;
            return false;
        }
        if self.streak == 0 || self.candidate != desired {
            self.candidate = desired;
            self.streak = 1;
        } else {
            self.streak += 1;
        }
        if self.streak == STREAK {
            self.share = desired;
            self.confidence.decisions += 1;
            self.streak = 0;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Allocation {
    pub batches: [usize; 3],
    pub primary_bytes: u64,
    pub secondary_bytes: u64,
    pub changes: usize,
    last: Option<Share>,
}

impl Allocation {
    pub fn record(&mut self, active: bool, share: Share, total: u64, secondary: u64) {
        self.primary_bytes += total - secondary;
        self.secondary_bytes += secondary;
        if active {
            self.batches[usize::from(share.tag() - 1)] += 1;
            if self.last.is_some_and(|previous| previous != share) {
                self.changes += 1;
            }
            self.last = Some(share);
        }
    }

    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_ADAPTIVE role={role} low_batches={} equal_batches={} high_batches={} share_changes={} primary_assigned_bytes={} secondary_assigned_bytes={} scope=initial_logical_assignment_not_wire_throughput",
            self.batches[0],
            self.batches[1],
            self.batches[2],
            self.changes,
            self.primary_bytes,
            self.secondary_bytes
        );
    }
}

pub(super) fn timing(primary: Duration, secondary: Duration) -> [u8; 16] {
    let mut wire = [0; 16];
    wire[..8].copy_from_slice(&(primary.as_micros().max(1) as u64).to_be_bytes());
    wire[8..].copy_from_slice(&(secondary.as_micros().max(1) as u64).to_be_bytes());
    wire
}

pub(super) fn parse_timing(wire: [u8; 16]) -> Result<(u64, u64)> {
    let primary = u64::from_be_bytes(wire[..8].try_into()?);
    let secondary = u64::from_be_bytes(wire[8..].try_into()?);
    ensure!(
        (1..=MAX_SAMPLE_US).contains(&primary) && (1..=MAX_SAMPLE_US).contains(&secondary),
        "Invalid adaptive completion interval"
    );
    Ok((primary, secondary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn striped_fixture_adaptive_hysteresis_confidence_and_recovery() {
        let mut policy = Policy::default();
        assert_eq!(policy.share(), Share::Equal);
        for _ in 0..2 {
            assert!(!policy.observe(Some((100.0, 10.0))));
        }
        assert!(!policy.observe(None));
        for _ in 0..2 {
            assert!(!policy.observe(Some((100.0, 10.0))));
        }
        assert!(policy.observe(Some((100.0, 10.0))));
        assert_eq!(policy.share(), Share::Low);
        for _ in 0..8 {
            assert!(!policy.observe(Some((60.0, 40.0))));
        }
        for _ in 0..2 {
            assert!(!policy.observe(Some((10.0, 100.0))));
        }
        assert!(policy.observe(Some((10.0, 100.0))));
        assert_eq!(policy.share(), Share::Equal);
        for _ in 0..2 {
            assert!(!policy.observe(Some((10.0, 100.0))));
        }
        assert!(policy.observe(Some((10.0, 100.0))));
        assert_eq!(policy.share(), Share::High);
        assert!(!policy.observe(Some((f64::NAN, 1.0))));
        assert!(!policy.observe(Some((0.0, 0.0))));
        assert!(policy.observe(Some((f64::MAX, f64::MAX))));
        assert_eq!(policy.share(), Share::Equal);
        assert_eq!(policy.confidence().decisions, 4);
        assert_eq!(policy.confidence().fallbacks, 1);
        assert_eq!(policy.confidence().uncertain, 4);
    }

    #[test]
    fn striped_fixture_adaptive_scores_require_confident_monotonic_samples() {
        let mut before = PathStats::default();
        before.sent_packets = 100;
        before.sent_bytes = 1_000_000;
        before.lost_packets = 2;
        before.lost_bytes = 500;
        before.rtt = Duration::from_millis(10);
        before.cwnd = 1_000_000;
        let mut healthy = before;
        healthy.sent_packets += 100;
        healthy.sent_bytes += 128 * 1024;
        let bytes = 128 * 1024;
        let reference = score_interval(before, healthy, bytes, 20_000).unwrap();
        assert!(reference > score_interval(before, healthy, bytes, 80_000).unwrap());
        let mut impaired = healthy;
        impaired.lost_packets += 25;
        impaired.lost_bytes += 64 * 1024;
        assert!(score_interval(before, impaired, bytes, 20_000).unwrap() <= reference * 0.51);
        impaired = healthy;
        impaired.rtt = Duration::from_millis(80);
        assert!(score_interval(before, impaired, bytes, 20_000).unwrap() < reference);
        impaired = healthy;
        impaired.bandwidth_estimate = Some(8_000);
        assert!(score_interval(before, impaired, bytes, 20_000).unwrap() < reference);
        impaired = healthy;
        impaired.sent_packets = 1;
        assert!(score_interval(before, impaired, bytes, 20_000).is_none());
        impaired = healthy;
        impaired.sent_bytes -= 1;
        assert!(score_interval(before, impaired, bytes, 20_000).is_none());
        impaired = healthy;
        impaired.lost_bytes = 0;
        assert!(score_interval(before, impaired, bytes, 20_000).is_none());
        assert!(score_interval(before, healthy, MIN_BYTES - 1, 20_000).is_none());
        assert!(score_interval(before, healthy, bytes, 0).is_none());
        assert!(score_interval(before, healthy, bytes, MAX_SAMPLE_US + 1).is_none());
    }

    #[test]
    fn striped_fixture_adaptive_canonical_masks_and_timing() -> Result<()> {
        for tag in 1..=3 {
            let share = Share::parse(tag)?;
            assert_eq!(share.mask().count_ones(), u32::from(tag) * 16);
            assert_eq!(share.mask() & 3, 2);
        }
        assert!(Share::parse(0).is_err());
        assert!(Share::parse(4).is_err());
        assert!(parse_timing([0; 16]).is_err());
        assert!(parse_timing([255; 16]).is_err());
        assert_eq!(
            parse_timing(timing(Duration::from_millis(1), Duration::from_millis(2)))?,
            (1000, 2000)
        );
        Ok(())
    }
}
