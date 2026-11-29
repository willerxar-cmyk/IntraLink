//! Privacy-preserving, bounded observation of actual Iroh QUIC paths.
//! Observations never authorize, open, select or migrate a network route.
use iroh::endpoint::{Connection, PathId, PathStats};

const MAX_PATHS: usize = 8;

#[derive(Debug)]
struct Observation {
    id: PathId,
    available: bool,
    direct: bool,
    selected: bool,
    last: PathStats,
    samples: u64,
    rtt_variation_us: u64,
    sent_packets: u64,
    lost_packets: u64,
    sent_bytes: u64,
    lost_bytes: u64,
    counter_resets: u64,
    sample_gaps: u64,
}

impl Observation {
    fn new(id: PathId, direct: bool, selected: bool, last: PathStats) -> Self {
        Self {
            id,
            available: true,
            direct,
            selected,
            last,
            samples: 1,
            rtt_variation_us: 0,
            sent_packets: 0,
            lost_packets: 0,
            sent_bytes: 0,
            lost_bytes: 0,
            counter_resets: 0,
            sample_gaps: 0,
        }
    }

    fn update(&mut self, current: PathStats, direct: bool, selected: bool) {
        if !self.available {
            self.last = current;
            self.available = true;
            self.direct = direct;
            self.selected = selected;
            self.sample_gaps += 1;
            self.samples += 1;
            self.rtt_variation_us = 0;
            return;
        }
        let now = current.rtt.as_micros().min(u64::MAX as u128) as u64;
        let prior = self.last.rtt.as_micros().min(u64::MAX as u128) as u64;
        // Smoothed variation of successive RTT estimates, not packet jitter.
        self.rtt_variation_us = self
            .rtt_variation_us
            .saturating_mul(7)
            .saturating_add(now.abs_diff(prior))
            / 8;
        // Never invent a delta across counter resets or path disappearance.
        let counters = [
            current.sent_packets.checked_sub(self.last.sent_packets),
            current.lost_packets.checked_sub(self.last.lost_packets),
            current.sent_bytes.checked_sub(self.last.sent_bytes),
            current.lost_bytes.checked_sub(self.last.lost_bytes),
        ];
        if let [Some(sent), Some(lost), Some(bytes), Some(lost_bytes)] = counters {
            self.sent_packets = self.sent_packets.saturating_add(sent);
            self.lost_packets = self.lost_packets.saturating_add(lost);
            self.sent_bytes = self.sent_bytes.saturating_add(bytes);
            self.lost_bytes = self.lost_bytes.saturating_add(lost_bytes);
        } else {
            self.counter_resets += 1;
        }
        self.last = current;
        self.available = true;
        self.direct = direct;
        self.selected = selected;
        self.samples += 1;
    }
}

#[derive(Debug, Default)]
pub(super) struct Monitor {
    paths: Vec<Observation>,
    skipped: u64,
    retired: bool,
}

impl Monitor {
    pub fn sample(&mut self, connection: &Connection) {
        if self.retired {
            return;
        }
        let mut seen = [false; MAX_PATHS];
        for path in connection.paths().iter() {
            let id = path.id();
            if let Some(index) = self.paths.iter().position(|old| old.id == id) {
                self.paths[index].update(path.stats(), path.is_ip(), path.is_selected());
                seen[index] = true;
            } else if self.paths.len() < MAX_PATHS {
                seen[self.paths.len()] = true;
                self.paths.push(Observation::new(
                    id,
                    path.is_ip(),
                    path.is_selected(),
                    path.stats(),
                ));
            } else {
                self.skipped += 1;
            }
        }
        for (path, seen) in self.paths.iter_mut().zip(seen) {
            if !seen {
                path.available = false;
            }
        }
    }

    pub fn retire(&mut self, connection: &Connection) {
        self.sample(connection);
        self.retired = true;
        for path in &mut self.paths {
            path.available = false;
        }
    }

    pub fn report(&self, role: &str, lane: &str) {
        for (slot, path) in self.paths.iter().enumerate() {
            println!(
                "STRIPE_PATH role={role} lane={lane} slot={slot} samples={} available={} direct={} selected_at_last_sample={} rtt_us={} rtt_variation_us={} cwnd_bytes={} bandwidth_estimate_bps={:?} quic_sent_packets_delta={} quic_lost_packets_delta={} quic_sent_bytes_delta={} quic_lost_bytes_delta={} counter_resets={} sample_gaps={}",
                path.samples,
                path.available,
                path.direct,
                path.selected,
                path.last.rtt.as_micros(),
                path.rtt_variation_us,
                path.last.cwnd,
                path.last.bandwidth_estimate,
                path.sent_packets,
                path.lost_packets,
                path.sent_bytes,
                path.lost_bytes,
                path.counter_resets,
                path.sample_gaps
            );
        }
        println!(
            "STRIPE_PATH_SCOPE role={role} lane={lane} observed_paths={} skipped_path_samples={} retired={} counters=quic_not_application_goodput",
            self.paths.len(),
            self.skipped,
            self.retired
        );
    }
}
