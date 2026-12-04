//! Experimental Windows/X11 screen viewing. Local approval is session-specific.
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
pub(crate) mod app_canvas_view;
pub(crate) mod app_shell;
mod calibration;
mod capture_fixture;
pub use capture_fixture::PatternArgs;
#[cfg(all(target_os = "windows", feature = "input-preview"))]
pub(crate) mod client_host;
#[cfg(all(target_os = "linux", feature = "input-x11-preview"))]
pub(crate) mod client_host_x11;
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
mod client_outcome;
mod codec;
#[cfg(all(target_os = "windows", feature = "input-preview"))]
pub(crate) mod control;
#[cfg(all(target_os = "linux", feature = "input-x11-preview"))]
pub(crate) mod control_x11;
mod decoder;
mod decoder_surface;
mod host_calibration;
mod jpeg;
mod jpeg_benchmark;
mod jpeg_parallel;
pub use calibration::ProfileCheckArgs;
#[cfg(all(target_os = "windows", feature = "nvenc-preview"))]
pub mod decoder_ipc;
#[cfg(all(target_os = "windows", feature = "nvenc-preview"))]
mod decoder_process;
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
mod guided_control;
mod guided_host;
mod guided_links;
mod guided_rendezvous;
#[cfg(all(target_os = "windows", feature = "nvenc-preview"))]
pub mod h264_check;
mod host_capture;
mod host_pipeline;
#[cfg(all(target_os = "windows", feature = "nvenc-preview"))]
mod live_h264;
#[cfg(all(target_os = "windows", feature = "wgc-preview"))]
mod pipeline_check;
#[cfg(all(target_os = "windows", feature = "wgc-preview"))]
mod precise_pacing;
#[cfg(all(target_os = "windows", feature = "nvenc-preview"))]
mod precise_timer;
mod share_runtime;
pub use host_capture::CaptureBackend;
use host_capture::{HostCapture, HostDisplay};
pub(crate) mod device_picker;
mod local_click;
#[cfg(target_os = "windows")]
pub mod media_check;
mod overview;
pub(crate) mod pairing;
mod pairing_form;
pub(crate) mod pairing_wizard;
#[cfg(all(target_os = "windows", feature = "input-preview"))]
pub(crate) use overview::text as draw_label;
mod setup;
pub(crate) use setup::choose_setup_role;
mod receive_limits;
mod resize;
mod screen_review;
mod session_notice;
mod session_pacer;
pub use receive_limits::ReceiveProfileArgs;
mod source_status;
#[cfg(any(test, all(target_os = "windows", feature = "wgc-preview")))]
mod visual_fidelity;
mod visual_fixture;
#[cfg(all(target_os = "windows", feature = "wgc-preview"))]
mod wgc_check;
pub mod workspace;

use std::{
    io::{self, IsTerminal},
    net::SocketAddr,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, ensure};
use intralink_core::{
    adaptive::{AdaptiveResolution, ViewProtocol},
    desktop::{VideoConfig, ViewPriority},
    journal::Outcome,
    media::{JPEG_TAG, LOSSLESS_KEYFRAME_TAG, TILE_TAG},
    quality::AdaptiveQuality,
};
use intralink_transport::{
    bind_controller,
    desktop::{
        Capture, CaptureRequest, Stats, VideoFrame, ViewMode, bind_view_with_protocol,
        serve_view_pipelined, serve_view_with_protocol_and_waiter, view_with_observations,
    },
};
use intralink_vault::{Direction, SessionKind, SessionVault};
use minifb::{Key, ScaleMode, Window, WindowOptions};
use tokio::sync::{mpsc, oneshot};
use xcap::Monitor;

use crate::{
    local::{approve, prompt_password},
    routing,
};

fn require_graphical_terminal() -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "A local interactive graphical terminal is required"
    );
    require_graphical_environment()
}

pub fn can_open_graphical_app() -> bool {
    require_graphical_environment().is_ok()
}

// Local windows require an actual graphical environment. Legacy CLI
// sessions also require an interactive terminal; the guided read-only
// viewer supplies its own explicit graphical review instead.
fn require_graphical_environment() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        ensure!(
            std::env::var_os("DISPLAY").is_some(),
            "An active X11 desktop is required"
        );
        ensure!(
            std::env::var_os("WAYLAND_DISPLAY").is_none()
                && std::env::var("XDG_SESSION_TYPE").ok().as_deref() != Some("wayland"),
            "Wayland capture is not enabled in this preview; a permissioned portal adapter is required"
        );
    }
    Ok(())
}

#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
mod shared_route;
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
pub(crate) mod tailnet;

fn monitors() -> Result<Vec<Monitor>> {
    Monitor::all().map_err(|err| anyhow!("Cannot enumerate local displays: {err}"))
}

pub fn list_displays() -> Result<()> {
    require_graphical_terminal()?;
    for monitor in monitors()? {
        let id = monitor
            .id()
            .map_err(|err| anyhow!("Display ID unavailable: {err}"))?;
        let name = monitor
            .name()
            .map_err(|err| anyhow!("Display name unavailable: {err}"))?;
        let width = monitor
            .width()
            .map_err(|err| anyhow!("Display width unavailable: {err}"))?;
        let height = monitor
            .height()
            .map_err(|err| anyhow!("Display height unavailable: {err}"))?;
        println!("{id}: {name:?} ({width} x {height})");
    }
    Ok(())
}

pub fn view_protocol(adaptive: bool, negotiated: bool, bounded: bool) -> ViewProtocol {
    if bounded {
        ViewProtocol::Bounded
    } else if negotiated {
        ViewProtocol::Negotiated
    } else if adaptive {
        ViewProtocol::Adaptive
    } else {
        ViewProtocol::Fixed
    }
}

#[derive(Clone, Copy)]
pub struct StreamOptions {
    pub fixed_quality: bool,
    pub protocol: ViewProtocol,
    pub pipeline: bool,
    pub precise_pacing: bool,
}

impl StreamOptions {
    pub(super) fn validate(self, backend: CaptureBackend) -> Result<()> {
        ensure!(
            !self.pipeline || (self.fixed_quality && self.protocol == ViewProtocol::Fixed),
            "Pipeline requires fixed quality and fixed v8 geometry"
        );
        if self.precise_pacing {
            ensure!(
                self.pipeline && matches!(backend, CaptureBackend::Wgc | CaptureBackend::WgcGpu),
                "Precise pacing requires --pipeline --fixed-quality and explicit --capture wgc or wgc-gpu"
            );
            ensure!(
                cfg!(all(
                    target_os = "windows",
                    feature = "wgc-preview",
                    feature = "input-preview"
                )),
                "Precise pacing requires the guarded Windows WGC desktop build"
            );
        }
        Ok(())
    }
}

/// Network tasks never own a native GUI or capture handle. Cancellation has
/// priority over incoming data; the foreground window keeps processing events.
pub async fn share(
    path: &Path,
    controller: &str,
    local: SocketAddr,
    monitor_id: u32,
    config: VideoConfig,
    backend: CaptureBackend,
    options: StreamOptions,
) -> Result<Outcome> {
    let StreamOptions {
        fixed_quality,
        protocol,
        pipeline,
        precise_pacing,
    } = options;
    options.validate(backend)?;
    require_graphical_terminal()?;
    backend.validate()?;
    ensure!(local.port() != 0, "Specify a nonzero listening port");
    let vault = SessionVault::lock(path, SessionKind::Screen)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.role().can_receive(),
        "This profile cannot receive sessions"
    );
    let peer = profile.peer(controller, Direction::Inbound)?.identity()?;
    let secret = profile.secret_key();
    drop(profile);
    let display = HostDisplay::select(monitor_id)?;
    let (backend, config) = if backend == CaptureBackend::Auto {
        // Only an owned generated window is read before approval. Resolve a
        // concrete measured choice, then verify the selected real display again.
        let measured = host_calibration::select(config)?;
        display.verify()?;
        (
            CaptureBackend::from_measured(measured.path),
            measured.config,
        )
    } else {
        (backend, config)
    };
    let name = display.name();
    let (width, height) = display.size();
    println!(
        "Controller: {controller} ({peer})\nDisplay: {name:?} ({monitor_id}, {width} x {height})\nOutput: {} x {}, max {} fps, mode {:?}, JPEG quality {}, duration {}s.",
        config.width(),
        config.height(),
        config.fps(),
        config.mode(),
        config.quality(),
        config.seconds()
    );
    println!("Explicit capture backend: {backend:?}");
    if pipeline {
        println!("Local pipeline: two reserved ordered demands; fixed quality and geometry");
        if precise_pacing {
            println!(
                "Pacing: private high-resolution timer; stop on hidden indicator, inactive input desktop or expired local UI lease."
            );
        } else {
            println!("Pacing: standard asynchronous deadline.");
        }
    }
    if matches!(protocol, ViewProtocol::Negotiated | ViewProtocol::Bounded) {
        let caps = intralink_core::capabilities::CodecCapabilities::through(config.mode());
        println!(
            "Approved software codec ceiling: {:?}; allowed mask: {:#05b}. Best mutual codec will be selected before capture.",
            config.mode(),
            caps.bits()
        );
    }
    if fixed_quality {
        println!("JPEG quality: fixed at {}", config.quality());
    } else {
        println!(
            "JPEG quality: adaptive, 35-{} (receipt pressure)",
            config.quality()
        );
    }
    println!(
        "Resolution policy: {protocol:?}; approved maximum {}p; adaptive minimum 540p",
        config.height()
    );
    approve(
        "Share the entire selected display with this exact controller for ONE read-only session? Close sensitive windows first. The recipient may save what they see. Ctrl+C stops the foreground process.",
    )?;
    share_runtime::run(
        vault,
        share_runtime::ApprovedShare {
            peer,
            secret,
            route: share_runtime::ShareRoute::Lan(local),
            display,
            config,
            backend,
            options: StreamOptions {
                fixed_quality,
                protocol,
                pipeline,
                precise_pacing,
            },
            guided: false,
        },
    )
    .await
}

pub async fn receive(path: &Path, device: &str, mode: ViewMode) -> Result<Outcome> {
    require_graphical_terminal()?;
    let vault = SessionVault::lock(path, SessionKind::Screen)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.role().can_initiate(),
        "This profile cannot initiate sessions"
    );
    let peer = profile.peer(device, Direction::Outbound)?;
    let identity = peer.identity()?;
    let route = peer.route().context("Outbound route missing")?.clone();
    let secret = profile.secret_key();
    drop(profile);
    println!("Request one view-only session from {device} ({identity}) in {mode:?} mode.");
    let candidates = routing::resolve(&route).await?;
    let mut window = Window::new(
        "IntraLink: Connecting - ESC to disconnect",
        960,
        540,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|err| anyhow!("Cannot open the remote view: {err}"))?;
    window.set_target_fps(60);
    let endpoint = bind_controller(secret, &candidates).await?;
    // Stateful updates must arrive in order. One queued changed record is
    // sufficient to absorb short rendering delays; backpressure replaces drops.
    let (frames, mut pending) = mpsc::channel::<VideoFrame>(1);
    // Return only consumed payload allocations. A full pool discards the
    // allocation rather than blocking the window or increasing queue size.
    let (recycle, mut recycled) = mpsc::channel::<Vec<u8>>(2);
    let source_status = Arc::new(source_status::SourceStatus::default());
    let observed = source_status.clone();
    let (stop, mut stop_rx) = oneshot::channel();
    let task = tokio::spawn(async move {
        let result = tokio::select! {
            biased;
            _ = &mut stop_rx => Ok(None),
            outcome = view_with_observations(&endpoint, identity, &candidates, mode,
                || recycled.try_recv().unwrap_or_default(),
                |frame| {
                    let frames = frames.clone();
                    async move {
                        frames.send(frame).await.map_err(|_| anyhow!("Local viewer stopped"))
                    }
                },
                move |record| { observed.observe(record); ViewPriority::Foreground },
            ) => outcome.map(Some),
        };
        endpoint.close().await;
        result
    });
    let mut pixels = vec![0; 960 * 540];
    let mut dimensions = (960, 540);
    let mut last_sequence = 0;
    let mut notice = false;
    let mut banner_sequence = 0;
    let mut banner_pixels = Vec::new();
    let mut decoder = codec::Decoder::default();
    let mut rendered = 0u64;
    let mut keyframes = 0u64;
    let mut lossless = 0u64;
    let mut tiles = 0u64;
    let mut decode_time = Duration::ZERO;
    let started = Instant::now();
    let local_result = (|| -> Result<()> {
        while window.is_open() && !window.is_key_down(Key::Escape) {
            if let Ok(frame) = pending.try_recv() {
                ensure!(frame.sequence > last_sequence, "Out-of-order media record");
                let decode_started = Instant::now();
                decoder.decode_into_protocol(
                    frame.config,
                    &frame.payload,
                    &mut pixels,
                    mode.protocol,
                )?;
                decode_time += decode_started.elapsed();
                rendered += 1;
                match frame.payload.first().copied() {
                    Some(JPEG_TAG) => keyframes += 1,
                    Some(LOSSLESS_KEYFRAME_TAG) => lossless += 1,
                    Some(TILE_TAG) => tiles += 1,
                    _ => anyhow::bail!("Unknown decoded media record"),
                }
                let next_dimensions = (
                    frame.config.width() as usize,
                    frame.config.height() as usize,
                );
                if (last_sequence == 0 || dimensions != next_dimensions) && !notice {
                    window.set_title(&format!(
                        "IntraLink: Remote view - {}p - ESC to disconnect",
                        frame.config.height()
                    ));
                }
                dimensions = next_dimensions;
                last_sequence = frame.sequence;
                let mut buffer = frame.payload;
                buffer.clear();
                // No future decoder access to these bytes; the pixel canvas is independent.
                let _ = recycle.try_send(buffer);
            }
            let next_notice = last_sequence != 0 && source_status.notice_due();
            if next_notice && (!notice || banner_sequence != last_sequence) {
                overview::last_frame_banner(&pixels, dimensions, &mut banner_pixels)?;
                banner_sequence = last_sequence;
            }
            if next_notice != notice {
                if next_notice {
                    window.set_title(
                        "IntraLink: LAST FRAME - no new native sample - ESC to disconnect",
                    );
                } else {
                    window.set_title(&format!(
                        "IntraLink: Remote view - {}p - ESC to disconnect",
                        dimensions.1
                    ));
                }
                notice = next_notice;
            }
            let visible = if notice { &banner_pixels } else { &pixels };
            window
                .update_with_buffer(visible, dimensions.0, dimensions.1)
                .map_err(|err| anyhow!("Viewer update failed: {err}"))?;
            if task.is_finished() && pending.is_empty() {
                break;
            }
        }
        Ok(())
    })();
    if !task.is_finished() {
        let _ = stop.send(());
    }
    drop(pending);
    drop(recycle);
    let network_result = task.await.context("Desktop network task failed")?;
    drop(window);
    drop(vault);
    println!(
        "Viewer disconnected. Decoded changed frames: {rendered}; JPEG keyframes: {keyframes}; lossless keyframes: {lossless}; tile updates: {tiles}; total decode {:.3} ms",
        decode_time.as_secs_f64() * 1000.0
    );
    local_result?;
    Ok(report(network_result?, started))
}

fn report(stats: Option<Stats>, started: Instant) -> Outcome {
    if let Some(stats) = stats {
        println!(
            "Changed frames: {}; unchanged records: {}; no-update records: {}; Media payload: {} bytes; total foreground elapsed: {:.2}s",
            stats.frames,
            stats.repeats,
            stats.no_updates,
            stats.media_bytes,
            started.elapsed().as_secs_f64()
        );
        Outcome::Completed
    } else {
        println!("Session cancelled locally.");
        Outcome::Cancelled
    }
}
