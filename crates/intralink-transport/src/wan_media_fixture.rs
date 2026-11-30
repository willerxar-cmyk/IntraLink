//! Bounded generated Full HD WAN qualification. No native capture, input,
//! user vault, or new production route. Exact Compact pixels are required.
use crate::{
    desktop::{
        Capture, CaptureRequest, HostMediaTelemetry, Stats, ViewMode,
        serve_bound_connection_observed, view_bound_online,
    },
    online::{RelayRoute, Scopes, dispatch_with_policy},
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::DisplayBinding,
    display_geometry::Display,
    media::{
        Delta, MAX_DELTA_BYTES, TILE_EDGE, apply_delta, apply_keyframe, encode_delta,
        encode_keyframe,
    },
    profile_limits::ReceiverLimits,
};
use iroh::{Endpoint, EndpointId};
use std::{
    future::ready,
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, time::timeout};

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const PIXELS: usize = WIDTH * HEIGHT;
const COLUMNS: usize = WIDTH.div_ceil(TILE_EDGE);
const TILES: usize = COLUMNS * HEIGHT.div_ceil(TILE_EDGE);
const WAIT: Duration = Duration::from_secs(5);

#[path = "wan_media_pacing.rs"]
mod pacing;
use pacing::ObservedWaiter;
pub use pacing::WaitMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workload {
    Ui,
    Mixed,
    Dense,
}

impl std::str::FromStr for Workload {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "ui" => Ok(Self::Ui),
            "mixed" => Ok(Self::Mixed),
            "dense" => Ok(Self::Dense),
            _ => anyhow::bail!("Expected ui, mixed or dense generated workload"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    workload: Workload,
    frames: usize,
}

impl Plan {
    pub fn new(workload: Workload, frames: usize) -> Result<Self> {
        ensure!(
            (2..=1200).contains(&frames),
            "Fixture count outside 2..=1200"
        );
        Ok(Self { workload, frames })
    }
    fn config(self) -> VideoConfig {
        // Explicit bounded long test session, not a change to any per-IO deadline.
        VideoConfig::new(1080, 60, 75, 180)
            .expect("Fixture configuration")
            .with_mode(CodecMode::Compact)
    }
    pub fn session_limit(self) -> Duration {
        Duration::from_secs(self.config().seconds() + 30)
    }
    fn binding(self) -> DisplayBinding {
        // Generated-only assertion distinguishes plans, not a real local grant.
        let mut nonce = [0; 32];
        nonce[..8].copy_from_slice(b"WANFIX01");
        nonce[8] = match self.workload {
            Workload::Ui => 1,
            Workload::Mixed => 2,
            Workload::Dense => 3,
        };
        nonce[9..17].copy_from_slice(&(self.frames as u64).to_be_bytes());
        DisplayBinding::new(
            nonce,
            1,
            Display {
                width: 1920,
                height: 1080,
                scale: 100,
                rotation: 0,
            },
        )
        .expect("Fixture binding")
    }
    fn color(self, tile: usize, row: usize, frame: usize) -> [u8; 3] {
        let marker = frame * 17 % TILES;
        let relative = (tile + TILES - marker) % TILES;
        let active = match self.workload {
            Workload::Ui => relative == 0,
            Workload::Mixed => relative < 64,
            Workload::Dense => true,
        };
        if !active {
            // Fixed tile-aligned document-like bands; efficiently encodable.
            let shade = if (tile / COLUMNS).is_multiple_of(7) {
                45
            } else {
                216
            };
            return [shade, shade, if tile % COLUMNS < 4 { 140 } else { shade }];
        }
        let band = if self.workload == Workload::Ui {
            0
        } else {
            row / 8
        };
        let seed = (tile as u32)
            .wrapping_mul(0x0013_9e37)
            .wrapping_add((frame as u32).wrapping_mul(0x0001_0103))
            .wrapping_add((band as u32).wrapping_mul(0x0003_3d21));
        let b = seed.to_le_bytes();
        [b[0], b[1], b[2]]
    }
    fn render(self, frame: usize, rgb: &mut Vec<u8>) {
        rgb.resize(PIXELS * 3, 0);
        for (y, row) in rgb.chunks_exact_mut(WIDTH * 3).enumerate() {
            for (x, tile) in row.chunks_mut(TILE_EDGE * 3).enumerate() {
                let color = self.color((y / TILE_EDGE) * COLUMNS + x, y % TILE_EDGE, frame);
                for pixel in tile.chunks_exact_mut(3) {
                    pixel.copy_from_slice(&color);
                }
            }
        }
    }
    fn verify(self, frame: usize, canvas: &[u32]) -> Result<()> {
        ensure!(canvas.len() == PIXELS, "Wrong generated surface extent");
        // Compare every decoded pixel, not only a fingerprint or sampled tiles.
        for (y, row) in canvas.chunks_exact(WIDTH).enumerate() {
            for (x, tile) in row.chunks(TILE_EDGE).enumerate() {
                let [r, g, b] = self.color((y / TILE_EDGE) * COLUMNS + x, y % TILE_EDGE, frame);
                let expected = u32::from_be_bytes([0, r, g, b]);
                ensure!(
                    tile.iter().all(|&pixel| pixel == expected),
                    "Generated pixel mismatch at frame {frame}, row {y}, tile {x}"
                );
            }
        }
        Ok(())
    }
    fn encode(
        self,
        frame: usize,
        previous: &[u8],
        current: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<()> {
        let config = self.config();
        if frame == 0 {
            ensure!(
                encode_keyframe(config, current, output, MAX_DELTA_BYTES)
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?,
                "Exact keyframe over budget"
            );
        } else {
            ensure!(
                encode_delta(config, previous, current, output, MAX_DELTA_BYTES)
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?
                    == Delta::Encoded,
                "Exact delta over budget or unchanged"
            );
        }
        Ok(())
    }
    fn decode(self, frame: usize, payload: &[u8], canvas: &mut Vec<u32>) -> Result<()> {
        if frame == 0 {
            apply_keyframe(self.config(), payload, canvas).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        } else {
            apply_delta(self.config(), payload, canvas).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        }
        self.verify(frame, canvas)
    }
}

#[derive(Default)]
struct Samples(Vec<u64>);

impl Samples {
    fn push(&mut self, duration: Duration) {
        self.0
            .push(duration.as_micros().try_into().unwrap_or(u64::MAX));
    }
    fn report(&self, label: &str) {
        let mut values = self.0.clone();
        values.sort_unstable();
        let percentile = |p: usize| {
            values
                .get((values.len() * p).div_ceil(100).saturating_sub(1))
                .copied()
                .unwrap_or(0)
        };
        println!(
            "WAN_TIMING {label} count={} p50_us={} p95_us={} p99_us={} max_us={}",
            values.len(),
            percentile(50),
            percentile(95),
            percentile(99),
            values.last().copied().unwrap_or(0)
        );
    }
}

fn exact_stats(stats: &Stats, plan: Plan) -> Result<()> {
    ensure!(
        stats.frames == plan.frames && stats.repeats == 0 && stats.no_updates == 0,
        "Incomplete WAN fixture: {stats:?}"
    );
    Ok(())
}

pub async fn send(
    endpoint: &Endpoint,
    peer: EndpointId,
    route: &RelayRoute,
    plan: Plan,
    mode: WaitMode,
) -> Result<()> {
    let mut waiter = ObservedWaiter::new(mode)?;
    let (mut incoming, router) = dispatch_with_policy(
        endpoint.clone(),
        peer,
        Scopes {
            screen: true,
            input: false,
        },
        route.is_native(),
    );
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let serve = async {
        let connection = incoming
            .screen
            .take()
            .context("Missing generated screen scope")?
            .await?;
        serve_bound_connection_observed(
            connection,
            peer,
            plan.config(),
            source,
            plan.binding(),
            &mut waiter,
        )
        .await
    };
    let producer = async {
        let mut current = Vec::new();
        let mut previous = Vec::new();
        let mut timings = Samples::default();
        let mut render = Samples::default();
        let mut encode = Samples::default();
        let mut demand_gap = Samples::default();
        let mut dispatch_lag = Samples::default();
        let mut previous_issue: Option<Instant> = None;
        for frame in 0..plan.frames {
            let req = timeout(WAIT, requests.recv())
                .await?
                .context("Missing generated capture demand")?;
            ensure!(
                req.desktop_config == Some(plan.config()),
                "WAN fixture profile changed"
            );
            let start = Instant::now();
            if let Some(previous) = previous_issue {
                demand_gap.push(
                    req.issued_at
                        .checked_duration_since(previous)
                        .context("Nonmonotonic generated demand")?,
                );
            }
            previous_issue = Some(req.issued_at);
            dispatch_lag.push(
                start
                    .checked_duration_since(req.issued_at)
                    .context("Future generated demand")?,
            );
            plan.render(frame, &mut current);
            let rendered = Instant::now();
            let mut payload = req.buffer;
            plan.encode(frame, &previous, &current, &mut payload)?;
            let encoded = Instant::now();
            render.push(rendered.duration_since(start));
            encode.push(encoded.duration_since(rendered));
            std::mem::swap(&mut previous, &mut current);
            timings.push(start.elapsed());
            req.reply
                .send(Ok(Capture::AdaptiveFrame {
                    height: 1080,
                    data: payload,
                }))
                .map_err(|_| anyhow::anyhow!("Generated capture canceled"))?;
        }
        let req = timeout(WAIT, requests.recv())
            .await?
            .context("Missing final capture demand")?;
        req.reply
            .send(Ok(Capture::End))
            .map_err(|_| anyhow::anyhow!("Generated End canceled"))?;
        timings.report("render_encode");
        render.report("render_only");
        encode.report("encode_only");
        demand_gap.report("demand_gap");
        dispatch_lag.report("demand_dispatch_lag");
        Ok::<(), anyhow::Error>(())
    };
    let result = tokio::try_join!(serve, producer, router);
    let joined = waiter.close();
    let ((stats, telemetry), (), ()) = result?;
    joined?;
    waiter.report();
    exact_stats(&stats, plan)?;
    report_host(&telemetry, plan)?;
    println!(
        "WAN_SEND_PASS workload={:?} frames={} bytes={}",
        plan.workload, stats.frames, stats.media_bytes
    );
    Ok(())
}

fn report_host(telemetry: &HostMediaTelemetry, plan: Plan) -> Result<()> {
    ensure!(
        telemetry.records == plan.frames && telemetry.acknowledgments == plan.frames,
        "Incomplete host receipt accounting: {telemetry:?}"
    );
    println!("WAN_HOST_TELEMETRY {telemetry:?}");
    Ok(())
}

pub async fn receive(
    endpoint: &Endpoint,
    peer: EndpointId,
    route: &RelayRoute,
    plan: Plan,
) -> Result<()> {
    let start = Instant::now();
    let mut frames = 0usize;
    let mut bytes = 0u64;
    let mut max_payload = 0usize;
    let mut canvas = Vec::new();
    let mut first = None::<Duration>;
    let mut last = None::<Duration>;
    let mut decode = Samples::default();
    let mut gaps = Samples::default();
    let mut seconds = vec![0usize; plan.session_limit().as_secs() as usize + 1];
    let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
        .with_limits(ReceiverLimits::new(1080, 60).expect("Fixture limits"))
        .with_display_binding();
    let stats = view_bound_online(
        endpoint,
        peer,
        route,
        mode,
        Vec::new,
        |frame| {
            let result = (|| -> Result<()> {
                let began = Instant::now();
                ensure!(
                    frames < plan.frames
                        && frame.sequence == frames + 1
                        && frame.config == plan.config()
                        && frame.binding == Some(plan.binding()),
                    "Unexpected WAN record, profile, or binding"
                );
                plan.decode(frames, &frame.payload, &mut canvas)?;
                let completed = start.elapsed();
                decode.push(began.elapsed());
                if let Some(previous) = last {
                    gaps.push(completed - previous);
                }
                first.get_or_insert(completed);
                last = Some(completed);
                let bucket = seconds
                    .get_mut(completed.as_secs() as usize)
                    .context("WAN fixture cadence out of bounds")?;
                *bucket += 1;
                bytes += frame.payload.len() as u64;
                max_payload = max_payload.max(frame.payload.len());
                frames += 1;
                Ok(())
            })();
            ready(result)
        },
        |_| ViewPriority::Foreground,
    )
    .await?;
    exact_stats(&stats, plan)?;
    ensure!(
        frames == plan.frames && bytes == stats.media_bytes,
        "Receiver byte/count mismatch"
    );
    let first = first.context("Missing first validated frame")?;
    let last = last.context("Missing last validated frame")?;
    let wall = start.elapsed();
    let complete = &seconds[..last.as_secs() as usize];
    let first_bucket = first.as_secs() as usize;
    let post_start = complete.get(first_bucket + 1..).unwrap_or_default();
    let worst = complete.iter().min().copied();
    let worst_post = post_start.iter().min().copied();
    decode.report("decode_verify");
    gaps.report("validated_frame_gap");
    println!(
        "WAN_RECEIVE_PASS workload={:?} frames={frames} bytes={bytes} max_payload={max_payload} checked_pixels={} wall_ms={:.3} first_validated_ms={:.3} last_validated_ms={:.3} validated_fps_including_start={:.3} validated_fps_between_first_last={:.3} payload_mbps_including_start={:.3} worst_complete_second={worst:?} worst_post_start_second={worst_post:?} complete_seconds={complete:?}",
        plan.workload,
        frames * PIXELS,
        wall.as_secs_f64() * 1000.0,
        first.as_secs_f64() * 1000.0,
        last.as_secs_f64() * 1000.0,
        frames as f64 / last.as_secs_f64(),
        (frames - 1) as f64 / (last - first).as_secs_f64(),
        bytes as f64 * 8.0 / last.as_secs_f64() / 1_000_000.0
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wan_media_workloads_roundtrip_exact_and_vary_payload() -> Result<()> {
        let mut totals = Vec::new();
        for workload in [Workload::Ui, Workload::Mixed, Workload::Dense] {
            let plan = Plan::new(workload, 4)?;
            let mut previous = Vec::new();
            let mut current = Vec::new();
            let mut output = Vec::new();
            let mut canvas = Vec::new();
            let mut total = 0;
            for frame in 0..4 {
                plan.render(frame, &mut current);
                plan.encode(frame, &previous, &current, &mut output)?;
                plan.decode(frame, &output, &mut canvas)?;
                assert!(output.len() <= MAX_DELTA_BYTES);
                if frame > 0 {
                    total += output.len();
                }
                std::mem::swap(&mut previous, &mut current);
            }
            canvas[PIXELS - 1] ^= 1;
            assert!(plan.verify(3, &canvas).is_err());
            totals.push(total);
        }
        assert!(totals[0] < totals[1] && totals[1] < totals[2]);
        Ok(())
    }
    #[test]
    fn wan_media_profile_limits_and_distinct_binding() -> Result<()> {
        assert!(Plan::new(Workload::Ui, 1).is_err());
        assert!(Plan::new(Workload::Ui, 1201).is_err());
        assert!("other".parse::<Workload>().is_err());
        assert_ne!(
            Plan::new(Workload::Ui, 120)?.binding(),
            Plan::new(Workload::Dense, 120)?.binding()
        );
        assert_ne!(
            Plan::new(Workload::Ui, 120)?.binding(),
            Plan::new(Workload::Ui, 1200)?.binding()
        );
        Ok(())
    }
}
