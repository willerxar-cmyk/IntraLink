//! Explicit fixture negotiation profiles and terminal summaries.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Single,
    Streams,
    Connections,
    Repair,
    RepairCutover,
    Window,
    WindowCutover,
    WindowCompact,
    WindowCompactCutover,
    WindowAdaptive,
    WindowAdaptiveCutover,
    WindowAdaptiveCompact,
    WindowAdaptiveCompactCutover,
    WindowSliding,
    WindowSlidingCutover,
    WindowSlidingCompact,
    WindowSlidingCompactCutover,
    WindowContinuousAdaptive,
    WindowContinuousAdaptiveCutover,
    WindowContinuousAdaptiveCompact,
    WindowContinuousAdaptiveCompactCutover,
}
impl Mode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "single" => Ok(Self::Single),
            "streams" => Ok(Self::Streams),
            "connections" => Ok(Self::Connections),
            "repair" => Ok(Self::Repair),
            "repair-cutover" => Ok(Self::RepairCutover),
            "window" => Ok(Self::Window),
            "window-cutover" => Ok(Self::WindowCutover),
            "window-compact" => Ok(Self::WindowCompact),
            "window-compact-cutover" => Ok(Self::WindowCompactCutover),
            "window-adaptive" => Ok(Self::WindowAdaptive),
            "window-adaptive-cutover" => Ok(Self::WindowAdaptiveCutover),
            "window-adaptive-compact" => Ok(Self::WindowAdaptiveCompact),
            "window-adaptive-compact-cutover" => Ok(Self::WindowAdaptiveCompactCutover),
            "window-sliding" => Ok(Self::WindowSliding),
            "window-sliding-cutover" => Ok(Self::WindowSlidingCutover),
            "window-sliding-compact" => Ok(Self::WindowSlidingCompact),
            "window-sliding-compact-cutover" => Ok(Self::WindowSlidingCompactCutover),
            "window-continuous-adaptive" => Ok(Self::WindowContinuousAdaptive),
            "window-continuous-adaptive-cutover" => Ok(Self::WindowContinuousAdaptiveCutover),
            "window-continuous-adaptive-compact" => Ok(Self::WindowContinuousAdaptiveCompact),
            "window-continuous-adaptive-compact-cutover" => {
                Ok(Self::WindowContinuousAdaptiveCompactCutover)
            }
            _ => anyhow::bail!(
                "Expected a supported single, streams, connections, repair, window, window-adaptive window-sliding or window-continuous-adaptive mode (including cutover and Compact variants)"
            ),
        }
    }

    pub(super) fn tag(self) -> u8 {
        match self {
            Self::Single => 1,
            Self::Streams => 2,
            Self::Connections => 3,
            Self::Repair => 4,
            Self::RepairCutover => 5,
            Self::Window => 6,
            Self::WindowCutover => 7,
            Self::WindowCompact => 8,
            Self::WindowCompactCutover => 9,
            Self::WindowAdaptive => 10,
            Self::WindowAdaptiveCutover => 11,
            Self::WindowAdaptiveCompact => 12,
            Self::WindowAdaptiveCompactCutover => 13,
            Self::WindowSliding => 14,
            Self::WindowSlidingCutover => 15,
            Self::WindowSlidingCompact => 16,
            Self::WindowSlidingCompactCutover => 17,
            Self::WindowContinuousAdaptive => 18,
            Self::WindowContinuousAdaptiveCutover => 19,
            Self::WindowContinuousAdaptiveCompact => 20,
            Self::WindowContinuousAdaptiveCompactCutover => 21,
        }
    }

    pub(super) fn repair(self) -> bool {
        matches!(self, Self::Repair | Self::RepairCutover)
    }

    pub(super) fn window(self) -> bool {
        matches!(
            self,
            Self::Window | Self::WindowCutover | Self::WindowCompact | Self::WindowCompactCutover
        ) || self.adaptive()
            || self.sliding()
    }

    pub(super) fn compact(self) -> bool {
        matches!(
            self,
            Self::WindowCompact
                | Self::WindowCompactCutover
                | Self::WindowAdaptiveCompact
                | Self::WindowAdaptiveCompactCutover
                | Self::WindowSlidingCompact
                | Self::WindowSlidingCompactCutover
                | Self::WindowContinuousAdaptiveCompact
                | Self::WindowContinuousAdaptiveCompactCutover
        )
    }
    pub(super) fn window_cutover(self) -> bool {
        matches!(
            self,
            Self::WindowCutover
                | Self::WindowCompactCutover
                | Self::WindowAdaptiveCutover
                | Self::WindowAdaptiveCompactCutover
                | Self::WindowSlidingCutover
                | Self::WindowSlidingCompactCutover
                | Self::WindowContinuousAdaptiveCutover
                | Self::WindowContinuousAdaptiveCompactCutover
        )
    }

    pub(super) fn sliding(self) -> bool {
        matches!(
            self,
            Self::WindowSliding
                | Self::WindowSlidingCutover
                | Self::WindowSlidingCompact
                | Self::WindowSlidingCompactCutover
        ) || self.continuous_adaptive()
    }

    pub(super) fn continuous_adaptive(self) -> bool {
        matches!(
            self,
            Self::WindowContinuousAdaptive
                | Self::WindowContinuousAdaptiveCutover
                | Self::WindowContinuousAdaptiveCompact
                | Self::WindowContinuousAdaptiveCompactCutover
        )
    }

    pub(super) fn adaptive(self) -> bool {
        matches!(
            self,
            Self::WindowAdaptive
                | Self::WindowAdaptiveCutover
                | Self::WindowAdaptiveCompact
                | Self::WindowAdaptiveCompactCutover
        )
    }

    pub(super) fn alpn(self) -> &'static [u8] {
        if self.continuous_adaptive() {
            CONTINUOUS_ADAPTIVE_ALPN
        } else if self.sliding() {
            SLIDING_ALPN
        } else if self.adaptive() {
            ADAPTIVE_ALPN
        } else if self.window() {
            WINDOW_ALPN
        } else {
            ALPN
        }
    }

    pub(super) fn connections(self) -> bool {
        self == Self::Connections || self.repair() || self.window()
    }

    pub(super) fn lanes(self) -> usize {
        if self == Self::Single { 1 } else { 2 }
    }
}

#[derive(Clone, Copy)]
pub struct Config {
    pub(super) mode: Mode,
    pub(super) records: u16,
    pub(super) bytes: usize,
}
impl Config {
    pub fn new(mode: Mode, records: u16, bytes: usize) -> Result<Self> {
        ensure!(
            (1..=MAX_RECORDS).contains(&records)
                && (mode.lanes()..=MAX_FRAME_BYTES).contains(&bytes)
                && (!mode.window() || bytes > window_wire::FRAGMENT)
                && (!mode.compact() || (bytes == window_wire::COMPACT_LIMIT && records <= 120))
                && bytes
                    .checked_mul(usize::from(records))
                    .is_some_and(|n| n <= MAX_BYTES),
            "Striping fixture outside record, frame or total-byte budget"
        );
        Ok(Self {
            mode,
            records,
            bytes,
        })
    }

    pub(super) fn hello(self, group: [u8; 32]) -> [u8; HELLO_BYTES] {
        let mut out = [0; HELLO_BYTES];
        out[..4].copy_from_slice(if self.mode.continuous_adaptive() {
            b"ILW5"
        } else if self.mode.sliding() {
            b"ILW4"
        } else if self.mode.adaptive() {
            b"ILW3"
        } else if self.mode.window() {
            b"ILW2"
        } else {
            b"ILS1"
        });
        out[4] = self.mode.tag();
        out[5..7].copy_from_slice(&self.records.to_be_bytes());
        out[7..11].copy_from_slice(&(self.bytes as u32).to_be_bytes());
        out[11..].copy_from_slice(&group);
        out
    }

    pub(super) fn split(self) -> usize {
        if self.mode == Mode::Single {
            self.bytes
        } else {
            self.bytes.div_ceil(2)
        }
    }
}

#[derive(Debug)]
pub struct Summary {
    pub records: usize,
    pub bytes: u64,
    pub elapsed: Duration,
    pub connections: usize,
    pub data_streams: usize,
    pub repaired_records: usize,
    pub repaired_bytes: u64,
    pub primary_only_records: usize,
    pub window_peak_records: usize,
    pub window_peak_payload_bytes: usize,
    pub window_repair_us: u64,
    pub window_codec_records: usize,
    window_paths: Option<(path_metrics::Monitor, path_metrics::Monitor)>,
    pub(super) adaptive_allocation: Option<adaptive::Allocation>,
    pub(super) adaptive_confidence: Option<adaptive::Confidence>,
    pub(super) sliding: Option<sliding::Stats>,
}
impl Summary {
    pub(super) fn new(config: Config, started: Instant, connections: usize) -> Self {
        Self {
            records: usize::from(config.records),
            bytes: config.bytes as u64 * u64::from(config.records),
            elapsed: started.elapsed(),
            connections,
            data_streams: config.mode.lanes(),
            repaired_records: 0,
            repaired_bytes: 0,
            primary_only_records: 0,
            window_peak_records: 0,
            window_peak_payload_bytes: 0,
            window_repair_us: 0,
            window_codec_records: 0,
            window_paths: None,
            adaptive_allocation: None,
            adaptive_confidence: None,
            sliding: None,
        }
    }

    pub(super) fn with_recovery(mut self, recovery: repair::Recovery) -> Self {
        self.repaired_records = recovery.repaired_records;
        self.repaired_bytes = recovery.repaired_bytes;
        self.primary_only_records = recovery.primary_only_records;
        self
    }

    pub(super) fn with_window(mut self, metrics: window_wire::Metrics) -> Self {
        self.window_peak_records = metrics.peak_records;
        self.window_peak_payload_bytes = metrics.peak_bytes;
        self.window_repair_us = metrics.repair_us;
        self.window_codec_records = metrics.codec_records;
        self.bytes = metrics.logical_bytes;
        self.window_paths = Some((metrics.primary_paths, metrics.secondary_paths));
        self.adaptive_allocation = metrics.allocation;
        self.adaptive_confidence = metrics.confidence;
        self.sliding = metrics.sliding;
        self.with_recovery(metrics.recovery)
    }

    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_PASS role={role} records={} exact_bytes={} connections={} data_streams={} elapsed_s={:.6} goodput_mib_s={:.3} repaired_records={} repaired_bytes={} primary_only_records={} window_peak_records={} window_peak_payload_bytes={} window_repair_us={} window_codec_records={} scope={}",
            self.records,
            self.bytes,
            self.connections,
            self.data_streams,
            self.elapsed.as_secs_f64(),
            self.bytes as f64 / (1024.0 * 1024.0) / self.elapsed.as_secs_f64(),
            self.repaired_records,
            self.repaired_bytes,
            self.primary_only_records,
            self.window_peak_records,
            self.window_peak_payload_bytes,
            self.window_repair_us,
            self.window_codec_records,
            if self.window_codec_records > 0 {
                "generated_rgb_compact_codec_window_not_video_fps"
            } else if self.window_peak_records > 0 {
                "generated_records_window_not_video_fps"
            } else {
                "generated_records_one_credit_not_video_fps"
            }
        );
        if let Some((primary, secondary)) = &self.window_paths {
            primary.report(role, "primary");
            secondary.report(role, "secondary");
        }
        if let Some(allocation) = &self.adaptive_allocation {
            allocation.report(role);
        }
        if let Some(confidence) = &self.adaptive_confidence {
            confidence.report(role);
        }
        if let Some(sliding) = &self.sliding {
            sliding.report(role);
        }
    }
}
