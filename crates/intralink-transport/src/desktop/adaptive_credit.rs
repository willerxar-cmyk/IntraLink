//! Local v14 admission policy, independent of network or wire authority.
//! The ordered CreditWindow remains the sole receipt validator.
const EPOCH: usize = 16;
const CONFIDENCE: u8 = 2;
const MIN_RTT_US: u64 = 1;
const MAX_RTT_US: u64 = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveCreditSummary {
    pub approved: usize,
    pub initial: usize,
    pub final_limit: usize,
    pub min_limit: usize,
    pub max_limit: usize,
    pub byte_ceiling: usize,
    pub increases: u64,
    pub decreases: u64,
    pub path_resets: u64,
    pub background_resets: u64,
    pub epochs: u64,
    pub samples: u64,
}

pub(super) struct Controller {
    report: AdaptiveCreditSummary,
    period_us: u64,
    frame_bytes: usize,
    rtt_us: Option<u64>,
    min_rtt_us: Option<u64>,
    ages: [u64; EPOCH],
    count: usize,
    waits: usize,
    blocked_us: u64,
    good: u8,
    bad: u8,
    settle: usize,
    frozen: bool,
}

impl Controller {
    pub(super) fn new(approved: usize, fps: u32, frame_bytes: usize) -> Option<Self> {
        if !(2..=8).contains(&approved) || !(1..=60).contains(&fps) || frame_bytes == 0 {
            return None;
        }
        let byte_ceiling = approved.min(4).checked_mul(frame_bytes)?;
        Some(Self {
            report: AdaptiveCreditSummary {
                approved,
                initial: 2,
                final_limit: 2,
                min_limit: 2,
                max_limit: 2,
                byte_ceiling,
                increases: 0,
                decreases: 0,
                path_resets: 0,
                background_resets: 0,
                epochs: 0,
                samples: 0,
            },
            period_us: 1_000_000u64.div_ceil(u64::from(fps)),
            frame_bytes,
            rtt_us: None,
            min_rtt_us: None,
            ages: [0; EPOCH],
            count: 0,
            waits: 0,
            blocked_us: 0,
            good: 0,
            bad: 0,
            settle: 0,
            frozen: false,
        })
    }

    pub(super) fn allows(&self, outstanding: usize, bytes: usize) -> bool {
        outstanding < self.report.final_limit
            && bytes <= self.report.byte_ceiling - self.frame_bytes
    }

    /// A larger record window cannot relieve a wait caused by the
    /// independent byte reservation ceiling. Such waits never train growth.
    pub(super) fn record_limited(&self, outstanding: usize, bytes: usize) -> bool {
        outstanding >= self.report.final_limit
            && bytes <= self.report.byte_ceiling - self.frame_bytes
    }

    fn clear_epoch(&mut self) {
        self.count = 0;
        self.waits = 0;
        self.blocked_us = 0;
    }

    fn clear_confidence(&mut self) {
        self.clear_epoch();
        self.good = 0;
        self.bad = 0;
    }

    fn set_limit(&mut self, limit: usize) {
        let old = self.report.final_limit;
        if limit == old {
            return;
        }
        debug_assert!((2..=self.report.approved).contains(&limit));
        // Old in-flight observations cannot immediately train a new window.
        self.settle = old;
        if limit > old {
            self.report.increases += 1;
        } else {
            self.report.decreases += 1;
        }
        self.report.final_limit = limit;
        self.report.min_limit = self.report.min_limit.min(limit);
        self.report.max_limit = self.report.max_limit.max(limit);
        self.clear_confidence();
    }

    pub(super) fn path(&mut self, rtt_us: Option<u64>, changed: bool) {
        if self.frozen {
            return;
        }
        let rtt_us = rtt_us.filter(|x| (MIN_RTT_US..=MAX_RTT_US).contains(x));
        if changed || (self.rtt_us.is_some() && rtt_us.is_none()) {
            self.report.path_resets += 1;
            self.clear_confidence();
            self.settle = self.settle.max(self.report.final_limit);
            self.set_limit(2);
            self.min_rtt_us = None;
        }
        if let Some(rtt) = rtt_us {
            self.min_rtt_us = Some(self.min_rtt_us.map_or(rtt, |old| old.min(rtt)));
        } else {
            self.clear_confidence();
        }
        self.rtt_us = rtt_us;
    }

    pub(super) fn waited(&mut self, us: u64) {
        if !self.frozen && self.settle == 0 {
            self.waits = self.waits.saturating_add(1);
            self.blocked_us = self.blocked_us.saturating_add(us);
        }
    }

    pub(super) fn ack(&mut self, foreground: bool, changed_frame: bool, age_us: Option<u64>) {
        if self.frozen {
            return;
        }
        if !foreground {
            self.report.background_resets += 1;
            self.clear_confidence();
            self.set_limit(2);
            return;
        }
        if !changed_frame {
            self.clear_confidence();
            return;
        }
        if self.settle > 0 {
            self.settle -= 1;
            self.clear_epoch();
            return;
        }
        let (Some(rtt), Some(min_rtt), Some(age)) = (self.rtt_us, self.min_rtt_us, age_us) else {
            self.clear_confidence();
            return;
        };
        // Age includes transmission and consumer work. Never label its
        // excess over QUIC RTT as measured network queue delay.
        self.ages[self.count] = age.saturating_sub(rtt);
        self.count += 1;
        self.report.samples += 1;
        if self.count < EPOCH {
            return;
        }
        self.ages.sort_unstable();
        let p90_excess = self.ages[(EPOCH * 90).div_ceil(100) - 1];
        let period = self.period_us;
        let inflated = rtt > min_rtt + (min_rtt / 2).max(period);
        let high = inflated || p90_excess > (rtt + period * 2).max(period * 4);
        let useful_wait = self.waits >= EPOCH / 4 && self.blocked_us >= period * 2;
        let low = !inflated && useful_wait && p90_excess <= period * 2;
        self.report.epochs += 1;
        self.clear_epoch();
        if high {
            self.good = 0;
            self.bad = self.bad.saturating_add(1);
            if self.bad >= CONFIDENCE {
                self.set_limit(self.report.final_limit.saturating_sub(1).max(2));
                self.clear_confidence();
            }
        } else if low {
            self.bad = 0;
            self.good = self.good.saturating_add(1);
            if self.good >= CONFIDENCE {
                self.set_limit((self.report.final_limit + 1).min(self.report.approved));
                self.clear_confidence();
            }
        } else {
            self.good = 0;
            self.bad = 0;
        }
    }

    pub(super) fn freeze(&mut self) {
        self.frozen = true;
    }
    pub(super) fn summary(&self) -> AdaptiveCreditSummary {
        self.report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn controller(max: usize) -> Controller {
        let mut c = Controller::new(max, 60, 2 * 1024 * 1024).unwrap();
        c.path(Some(10_000), false);
        c
    }
    fn epoch(c: &mut Controller, age: u64, wait: bool) {
        for _ in 0..EPOCH {
            if wait {
                c.waited(6_000);
            }
            c.ack(true, true, Some(age));
        }
    }
    fn grow(c: &mut Controller) {
        epoch(c, 20_000, true);
        assert_eq!(c.summary().final_limit, 2);
        epoch(c, 20_000, true);
        assert_eq!(c.summary().final_limit, 3);
    }
    #[test]
    fn requires_sustained_need_not_merely_fast_acks() {
        let mut c = controller(8);
        for _ in 0..8 {
            epoch(&mut c, 20_000, false);
        }
        assert_eq!(c.summary().final_limit, 2);
        grow(&mut c);
        assert_eq!(c.summary().increases, 1);
    }
    #[test]
    fn hysteresis_drains_before_refill_and_preserves_ceiling() {
        let mut c = controller(3);
        grow(&mut c);
        for _ in 0..8 {
            epoch(&mut c, 20_000, true);
        }
        assert_eq!(c.summary().final_limit, 3);
        epoch(&mut c, 200_000, true);
        assert_eq!(c.summary().final_limit, 3);
        epoch(&mut c, 200_000, true);
        assert_eq!(c.summary().final_limit, 2);
        assert!(!c.allows(3, 0));
        assert!(!c.allows(2, 0));
        assert!(c.allows(1, 0));
        assert_eq!(c.summary().max_limit, 3);
        assert_eq!(c.summary().decreases, 1);
    }
    #[test]
    fn byte_reservation_is_bounded_and_floor_is_two() {
        assert!(Controller::new(1, 60, 1).is_none());
        assert!(Controller::new(9, 60, 1).is_none());
        let mut c = controller(8);
        for _ in 0..32 {
            epoch(&mut c, 200_000, true);
        }
        assert_eq!(c.summary().final_limit, 2);
        let cap = c.summary().byte_ceiling;
        assert!(c.allows(0, cap - c.frame_bytes));
        assert!(!c.allows(0, cap - c.frame_bytes + 1));
        assert!(!c.allows(0, cap));
        assert!(c.record_limited(2, cap - c.frame_bytes));
        assert!(!c.record_limited(2, cap));
        assert!(!c.record_limited(1, cap));
    }
    #[test]
    fn path_changes_background_and_end_discard_stale_training() {
        let mut c = controller(8);
        grow(&mut c);
        c.path(None, true);
        assert_eq!(c.summary().final_limit, 2);
        for _ in 0..8 {
            epoch(&mut c, 20_000, true);
        }
        assert_eq!(c.summary().final_limit, 2);
        c.path(Some(12_000), false);
        for _ in 0..4 {
            epoch(&mut c, 20_000, true);
        }
        assert!(c.summary().final_limit > 2);
        c.ack(false, true, Some(20_000));
        assert_eq!(c.summary().final_limit, 2);
        c.freeze();
        let before = c.summary();
        c.path(Some(100_000), true);
        for _ in 0..8 {
            epoch(&mut c, 20_000, true);
        }
        assert_eq!(c.summary(), before);
    }
    #[test]
    fn control_records_and_missing_timestamps_cannot_train_growth() {
        let mut c = controller(8);
        for _ in 0..EPOCH * 8 {
            c.waited(100_000);
            c.ack(true, false, Some(5_000));
            c.ack(true, true, None);
        }
        assert_eq!(c.summary().samples, 0);
        assert_eq!(c.summary().final_limit, 2);
    }
    #[test]
    fn rtt_inflation_shrinks_only_after_confident_epochs() {
        let mut c = controller(8);
        grow(&mut c);
        // Exclude in-flight samples from the previous cap.
        for _ in 0..2 {
            c.ack(true, true, Some(20_000));
        }
        c.path(Some(50_000), false);
        epoch(&mut c, 60_000, true);
        assert_eq!(c.summary().final_limit, 3);
        epoch(&mut c, 60_000, true);
        assert_eq!(c.summary().final_limit, 2);
    }
}
