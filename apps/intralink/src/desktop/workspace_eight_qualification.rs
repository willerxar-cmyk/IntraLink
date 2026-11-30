//! Opt-in generated qualification of eight independent 1080p workspaces.
//!
//! The production workspace worker, decoder and immutable presentation surface
//! are exercised concurrently over authenticated loopback QUIC. Eight native
//! windows are intentionally not required: one native window presents each of
//! the eight retained snapshots in turn, while the eight surfaces remain
//! independent. No physical capture, input injection, vault, or live network
//! path is used.

use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, MAX_FRAME_BYTES, VideoConfig, ViewPriority},
    media::{
        Delta, LOSSLESS_KEYFRAME_TAG, MAX_DELTA_BYTES, TILE_TAG, encode_delta, encode_keyframe,
    },
    presentation::{PresentationSurface, Snapshot},
};
use intralink_transport::desktop::{
    Capture, CaptureRequest, Stats, bind_view_with_protocol, serve_view_with_protocol,
};
use intralink_vault::Route;
use iroh::{Endpoint, SecretKey};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::timeout,
};

use super::{Session, Target, ViewMode, open_window, start};

const WORKSPACES: usize = 8;
const HEIGHT: u16 = 1080;
const QUALIFICATION_DEADLINE: Duration = Duration::from_secs(45);
const STOP_DEADLINE: Duration = Duration::from_secs(5);
const SNAPSHOT_DEADLINE: Duration = Duration::from_secs(5);
const MULTI_FRAMES: usize = 4;
const WIDTH: usize = 1920;

const WORKSPACE_COLORS: [[u8; 3]; WORKSPACES] = [
    [17, 43, 91],
    [39, 117, 68],
    [83, 31, 139],
    [151, 72, 27],
    [201, 33, 74],
    [22, 146, 154],
    [178, 121, 24],
    [94, 61, 173],
];

struct Fixture {
    listener: Endpoint,
    session: Session,
    served: JoinHandle<Result<Stats>>,
    produced: JoinHandle<Result<()>>,
    color: [u8; 3],
}

fn keyframe(config: VideoConfig, color: [u8; 3]) -> Result<Vec<u8>> {
    let rgb = color.repeat(config.width() as usize * config.height() as usize);
    let mut encoded = Vec::new();
    ensure!(
        encode_keyframe(config, &rgb, &mut encoded, MAX_DELTA_BYTES)
            .map_err(|error| anyhow::anyhow!("Generated keyframe: {error:?}"))?,
        "Generated keyframe exceeded the compact budget"
    );
    ensure!(
        encoded.len() <= MAX_FRAME_BYTES,
        "Generated keyframe exceeded the transport frame limit"
    );
    Ok(encoded)
}

fn expected_pixel(color: [u8; 3]) -> u32 {
    (u32::from(color[0]) << 16) | (u32::from(color[1]) << 8) | u32::from(color[2])
}

fn multi_frame_pixel(workspace: usize, frame: usize, x: usize, y: usize) -> [u8; 3] {
    let base = WORKSPACE_COLORS[workspace];
    match frame {
        0 => base,
        1 if (64..96).contains(&x) && (64..96).contains(&y) => {
            if (x + y).is_multiple_of(2) {
                [250, 219, 35]
            } else {
                [25, 220, 190]
            }
        }
        1 => base,
        2 => [
            base[0].saturating_add(31),
            base[1].saturating_add(29),
            base[2].saturating_add(23),
        ],
        _ => [base[2], base[0], base[1]],
    }
}

fn render_multi_frame(workspace: usize, frame: usize, rgb: &mut Vec<u8>) {
    rgb.resize(WIDTH * usize::from(HEIGHT) * 3, 0);
    for (index, pixel) in rgb.chunks_exact_mut(3).enumerate() {
        let [red, green, blue] = multi_frame_pixel(workspace, frame, index % WIDTH, index / WIDTH);
        pixel.copy_from_slice(&[red, green, blue]);
    }
}

fn multi_payloads(config: VideoConfig, workspace: usize) -> Result<Vec<Vec<u8>>> {
    let mut previous = Vec::new();
    let mut current = Vec::new();
    let mut payloads = Vec::with_capacity(MULTI_FRAMES);
    for frame in 0..MULTI_FRAMES {
        render_multi_frame(workspace, frame, &mut current);
        let mut payload = Vec::new();
        let (expected, encoded) = if frame == 0 || frame == MULTI_FRAMES - 1 {
            (
                LOSSLESS_KEYFRAME_TAG,
                encode_keyframe(config, &current, &mut payload, MAX_DELTA_BYTES)
                    .map_err(|error| anyhow::anyhow!("Generated compact keyframe: {error:?}"))?,
            )
        } else {
            (
                TILE_TAG,
                encode_delta(config, &previous, &current, &mut payload, MAX_DELTA_BYTES)
                    .map_err(|error| anyhow::anyhow!("Generated compact delta: {error:?}"))?
                    == Delta::Encoded,
            )
        };
        ensure!(
            encoded,
            "Generated compact frame exceeded the bounded budget"
        );
        ensure!(
            payload.first() == Some(&expected),
            "Generated compact frame kind changed"
        );
        ensure!(
            payload.len() <= MAX_FRAME_BYTES,
            "Generated compact frame exceeded transport limit"
        );
        payloads.push(payload);
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(payloads)
}

fn verify_multi_snapshot(snapshot: &Snapshot, workspace: usize, frame: usize) -> Result<()> {
    let (width, height) = snapshot.dimensions();
    ensure!(
        (width, height) == (WIDTH, usize::from(HEIGHT))
            && snapshot.pixels().len() == WIDTH * usize::from(HEIGHT)
            && snapshot.sequence() == frame + 1,
        "Generated multi-update snapshot geometry or sequence changed"
    );
    for (index, &pixel) in snapshot.pixels().iter().enumerate() {
        let expected = expected_pixel(multi_frame_pixel(
            workspace,
            frame,
            index % WIDTH,
            index / WIDTH,
        ));
        ensure!(
            pixel == expected,
            "Generated multi-update pixel mismatch at index {index}"
        );
    }
    Ok(())
}

async fn wait_for_snapshot(
    surface: &Arc<Mutex<PresentationSurface>>,
    previous_sequence: usize,
) -> Result<Snapshot> {
    timeout(SNAPSHOT_DEADLINE, async {
        loop {
            if let Some(snapshot) = surface
                .lock()
                .map_err(|_| anyhow::anyhow!("Presentation surface poisoned"))?
                .snapshot_after(previous_sequence)
            {
                return Ok(snapshot);
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .context("Generated snapshot publication deadline")?
}

enum UpdateCommand {
    Frame(Vec<u8>),
    Stop,
}

struct UpdateFixture {
    listener: Endpoint,
    session: Session,
    served: JoinHandle<Result<Stats>>,
    produced: JoinHandle<Result<()>>,
    demand: mpsc::Receiver<usize>,
    commands: mpsc::Sender<UpdateCommand>,
    cancel_source: Option<oneshot::Sender<()>>,
}

async fn make_update_fixture(
    viewer: &Endpoint,
    config: VideoConfig,
    index: usize,
    payloads: Vec<Vec<u8>>,
) -> Result<UpdateFixture> {
    let listener = bind_view_with_protocol(
        SecretKey::generate(),
        "127.0.0.1:0".parse()?,
        ViewProtocol::Bounded,
    )
    .await?;
    let address = listener
        .bound_sockets()
        .into_iter()
        .find(std::net::SocketAddr::is_ipv4)
        .context("Generated multi-update host IPv4 listener unavailable")?;
    ensure!(
        address.ip().is_loopback(),
        "Multi-update host escaped loopback"
    );

    let target = Target {
        name: format!("generated-multi-workspace-{index}"),
        identity: listener.id(),
        route: Some(Route::new("127.0.0.1", address.port())?),
        mode: ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded),
    };
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let (demand_tx, demand) = mpsc::channel::<usize>(1);
    let (commands, mut command_rx) = mpsc::channel::<UpdateCommand>(1);
    let (cancel_source, canceled) = oneshot::channel();
    let source_payloads = payloads;
    let host_endpoint = listener.clone();
    let approved = viewer.id();
    let served = tokio::spawn(async move {
        serve_view_with_protocol(
            &host_endpoint,
            approved,
            config,
            source,
            ViewProtocol::Bounded,
        )
        .await
    });
    let produced = tokio::spawn(async move {
        tokio::select! {
            _ = canceled => Ok(()),
            result = async move {
        for (frame, payload) in source_payloads.into_iter().enumerate() {
            let request = tokio::select! {
                request = requests.recv() => request.context("Missing generated multi-update demand")?,
                command = command_rx.recv() => match command {
                    Some(UpdateCommand::Stop) | None => return Ok(()),
                    Some(UpdateCommand::Frame(_)) => anyhow::bail!("Frame command arrived before host demand"),
                },
            };
            ensure!(
                request.desktop_config == Some(config),
                "Generated multi-update profile changed"
            );
            demand_tx
                .send(frame)
                .await
                .map_err(|_| anyhow::anyhow!("Generated host demand gate closed"))?;
            match command_rx
                .recv()
                .await
                .context("Generated frame command missing")?
            {
                UpdateCommand::Frame(data) => {
                    ensure!(
                        data == payload,
                        "Generated frame command did not match demand"
                    );
                    let mut data_with_buffer = request.buffer;
                    data_with_buffer.extend_from_slice(&data);
                    ensure!(
                        request
                            .reply
                            .send(Ok(Capture::AdaptiveFrame {
                                height: config.height() as u16,
                                data: data_with_buffer,
                            }))
                            .is_ok(),
                        "Generated multi-update demand was canceled"
                    );
                }
                UpdateCommand::Stop => {
                    let _ = request.reply.send(Ok(Capture::End));
                    return Ok(());
                }
            }
        }
        let end = tokio::select! {
            request = requests.recv() => request.context("Missing generated multi-update terminal demand")?,
            command = command_rx.recv() => match command {
                Some(UpdateCommand::Stop) | None => return Ok(()),
                Some(UpdateCommand::Frame(_)) => anyhow::bail!("Frame command arrived after final update"),
            },
        };
        ensure!(
            end.reply.send(Ok(Capture::End)).is_ok(),
            "Generated multi-update terminal demand was canceled"
        );
        Ok::<(), anyhow::Error>(())
            } => result,
        }
    });
    let session = start(&target, viewer.clone(), ViewPriority::Background);
    Ok(UpdateFixture {
        listener,
        session,
        served,
        produced,
        demand,
        commands,
        cancel_source: Some(cancel_source),
    })
}

async fn await_demand(fixture: &mut UpdateFixture, expected: usize) -> Result<()> {
    let frame = timeout(SNAPSHOT_DEADLINE, fixture.demand.recv())
        .await
        .context("Generated host demand gate deadline")?
        .context("Generated host demand gate closed")?;
    ensure!(frame == expected, "Generated host demand sequence changed");
    Ok(())
}

async fn finish_update_fixture(fixture: &mut UpdateFixture) -> Result<Stats> {
    let stats = (&mut fixture.session.task)
        .await??
        .context("Generated multi-update workspace canceled")?;
    let served = (&mut fixture.served).await??;
    (&mut fixture.produced).await??;
    ensure!(
        stats == served
            && stats.frames == MULTI_FRAMES
            && stats.repeats == 0
            && stats.no_updates == 0,
        "Generated multi-update frame counts diverged"
    );
    Ok(stats)
}

async fn stop_update_fixtures(fixtures: &mut [UpdateFixture], viewer: &Endpoint) -> Result<()> {
    // Cancel source waits explicitly, even when no further frame command is possible.
    for fixture in fixtures.iter_mut() {
        fixture.session.stop();
        if let Some(cancel) = fixture.cancel_source.take() {
            let _ = cancel.send(());
        }
    }
    for fixture in fixtures.iter_mut() {
        if !fixture.session.task.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.session.task)
                .await
                .context("Multi-update workspace stop deadline")?;
        }
    }
    for fixture in fixtures.iter_mut() {
        fixture.listener.close().await;
    }
    for fixture in fixtures.iter_mut() {
        if !fixture.served.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.served)
                .await
                .context("Multi-update host stop deadline")?;
        }
        if !fixture.produced.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.produced)
                .await
                .context("Multi-update source stop deadline")?;
        }
    }
    viewer.close().await;
    Ok(())
}

async fn stop_fixtures(fixtures: &mut [Fixture], viewer: &Endpoint) -> Result<()> {
    // Signal every worker before joining any of them; one stalled route cannot
    // delay cancellation of the other logical workspaces.
    for fixture in fixtures.iter_mut() {
        fixture.session.stop();
    }
    for fixture in fixtures.iter_mut() {
        if !fixture.session.task.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.session.task)
                .await
                .context("Workspace worker stop deadline")?;
        }
    }
    for fixture in fixtures.iter_mut() {
        fixture.listener.close().await;
    }
    for fixture in fixtures.iter_mut() {
        if !fixture.served.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.served)
                .await
                .context("Generated host stop deadline")??;
        }
        if !fixture.produced.is_finished() {
            let _ = timeout(STOP_DEADLINE, &mut fixture.produced)
                .await
                .context("Generated source stop deadline")??;
        }
    }
    viewer.close().await;
    Ok(())
}

#[test]
#[ignore = "opt-in native generated eight-workspace qualification"]
fn generated_eight_workspaces_present_independent_1080p_surfaces() -> Result<()> {
    super::super::require_graphical_environment()?;
    crate::local::run_async(|| async {
        let mut window = open_window(false, None)?;
        window.set_title("IntraLink | generated eight-workspace qualification");

        // Two-record ceiling leaves room for the explicit terminal demand;
        // the generated source still returns exactly one frame, then End.
        let config = VideoConfig::new(HEIGHT, 1, 90, 2)
            .context("Invalid generated 1080p qualification profile")?
            .with_mode(CodecMode::Compact);
        let colors = WORKSPACE_COLORS;
        let payloads: Vec<_> = colors
            .into_iter()
            .map(|color| keyframe(config, color))
            .collect::<Result<_>>()?;

        // The viewer endpoint is generated for this run and is loopback-only.
        let viewer = bind_view_with_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            ViewProtocol::Bounded,
        )
        .await?;
        ensure!(
            viewer
                .bound_sockets()
                .iter()
                .all(|address| address.ip().is_loopback()),
            "Qualification viewer escaped loopback"
        );

        let mut fixtures = Vec::with_capacity(WORKSPACES);
        for (index, (color, payload)) in colors.into_iter().zip(payloads).enumerate() {
            let listener = bind_view_with_protocol(
                SecretKey::generate(),
                "127.0.0.1:0".parse()?,
                ViewProtocol::Bounded,
            )
            .await?;
            let address = listener
                .bound_sockets()
                .into_iter()
                .find(std::net::SocketAddr::is_ipv4)
                .context("Generated host IPv4 listener unavailable")?;
            ensure!(
                address.ip().is_loopback(),
                "Qualification host escaped loopback"
            );

            let target = Target {
                name: format!("generated-workspace-{index}"),
                identity: listener.id(),
                route: Some(Route::new("127.0.0.1", address.port())?),
                mode: ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded),
            };
            let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
            let host_endpoint = listener.clone();
            let approved = viewer.id();
            let served = tokio::spawn(async move {
                serve_view_with_protocol(
                    &host_endpoint,
                    approved,
                    config,
                    source,
                    ViewProtocol::Bounded,
                )
                .await
            });
            let produced = tokio::spawn(async move {
                let request = requests
                    .recv()
                    .await
                    .context("Missing generated authenticated demand")?;
                let selected = request
                    .desktop_config
                    .context("Missing negotiated generated profile")?;
                ensure!(
                    selected == config,
                    "Generated workspace profile was not exactly 1080p compact"
                );
                let mut data = request.buffer;
                data.extend_from_slice(&payload);
                ensure!(
                    request
                        .reply
                        .send(Ok(Capture::AdaptiveFrame {
                            height: selected.height() as u16,
                            data,
                        }))
                        .is_ok(),
                    "Generated frame demand was canceled"
                );
                let end = requests
                    .recv()
                    .await
                    .context("Missing generated terminal demand")?;
                ensure!(
                    end.reply.send(Ok(Capture::End)).is_ok(),
                    "Generated terminal demand was canceled"
                );
                Ok::<(), anyhow::Error>(())
            });
            let session = start(&target, viewer.clone(), ViewPriority::Background);
            fixtures.push(Fixture {
                listener,
                session,
                served,
                produced,
                color,
            });
        }

        let mut retained = Vec::with_capacity(WORKSPACES);
        let result = timeout(QUALIFICATION_DEADLINE, async {
            for fixture in &mut fixtures {
                let stats = (&mut fixture.session.task)
                    .await??
                    .context("Generated workspace worker canceled")?;
                let served = (&mut fixture.served).await??;
                (&mut fixture.produced).await??;
                ensure!(
                    stats == served && stats.frames == 1,
                    "Generated workspace frame counts diverged"
                );

                let snapshot = fixture
                    .session
                    .surface
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Presentation surface poisoned"))?
                    .snapshot_after(0)
                    .context("Missing decoded generated snapshot")?;
                let (width, height) = snapshot.dimensions();
                ensure!(
                    (width, height) == (1920, usize::from(HEIGHT))
                        && snapshot.pixels().len() == width * height
                        && snapshot.sequence() == 1,
                    "Generated snapshot geometry or sequence changed"
                );
                ensure!(
                    snapshot
                        .pixels()
                        .iter()
                        .copied()
                        .all(|pixel| pixel == expected_pixel(fixture.color)),
                    "Generated snapshot pixels differ from the source"
                );

                // Exercise the real native presenter with one window reused for
                // eight independent surfaces; the snapshots stay retained below.
                window
                    .update_with_buffer(snapshot.pixels(), width, height)
                    .map_err(|error| {
                        anyhow::anyhow!("Native qualification presentation: {error}")
                    })?;
                ensure!(window.is_open(), "Qualification window closed");
                retained.push(snapshot);
            }
            Ok::<(), anyhow::Error>(())
        })
        .await;

        let cleanup = stop_fixtures(&mut fixtures, &viewer).await;
        cleanup?;
        result.context("Generated eight-workspace qualification deadline")??;

        for (snapshot, color) in retained.iter().zip(colors) {
            ensure!(
                snapshot
                    .pixels()
                    .iter()
                    .copied()
                    .all(|pixel| pixel == expected_pixel(color)),
                "A retained generated snapshot changed after later presentation"
            );
        }
        println!(
            "EIGHT_WORKSPACE_NATIVE_PASS workspaces={WORKSPACES} width=1920 height={HEIGHT} surfaces=8 native_windows=1 exact_pixels=true retained_snapshots=true loopback=true cleanup=true"
        );
        Ok(())
    })
}

#[test]
#[ignore = "opt-in bounded native generated eight-workspace multi-update qualification"]
fn generated_eight_workspaces_retain_mixed_compact_updates() -> Result<()> {
    super::super::require_graphical_environment()?;
    crate::local::run_async(|| async {
        let mut window = open_window(false, None)?;
        window.set_title("IntraLink | generated eight-workspace multi-update qualification");
        let config = VideoConfig::new(HEIGHT, 60, 90, 30)
            .context("Invalid generated bounded multi-update profile")?
            .with_mode(CodecMode::Compact);
        let viewer = bind_view_with_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            ViewProtocol::Bounded,
        )
        .await?;
        ensure!(
            viewer
                .bound_sockets()
                .iter()
                .all(|address| address.ip().is_loopback()),
            "Multi-update viewer escaped loopback"
        );

        // Generate all CPU-heavy fixtures before starting the first live session.
        let payloads = (0..WORKSPACES)
            .map(|index| multi_payloads(config, index))
            .collect::<Result<Vec<_>>>()?;
        let mut fixtures = Vec::with_capacity(WORKSPACES);
        for (index, frames) in payloads.iter().enumerate() {
            fixtures.push(make_update_fixture(&viewer, config, index, frames.clone()).await?);
        }

        let victim = 0;
        let mut retained = Vec::with_capacity(WORKSPACES);
        let mut native_presentations = 0usize;
        let mut active_frames = 0usize;
        let result = timeout(QUALIFICATION_DEADLINE, async {
            for (fixture, frames) in fixtures.iter_mut().zip(&payloads) {
                await_demand(fixture, 0).await?;
                fixture
                    .commands
                    .send(UpdateCommand::Frame(frames[0].clone()))
                    .await
                    .map_err(|_| anyhow::anyhow!("Initial multi-update command canceled"))?;
            }
            for (index, fixture) in fixtures.iter().enumerate() {
                let snapshot = wait_for_snapshot(&fixture.session.surface, 0).await?;
                verify_multi_snapshot(&snapshot, index, 0)?;
                retained.push(snapshot);
                let snapshot = retained
                    .last()
                    .context("Initial retained multi-update snapshot missing")?;
                window
                    .update_with_buffer(snapshot.pixels(), WIDTH, usize::from(HEIGHT))
                    .map_err(|error| {
                        anyhow::anyhow!("Native multi-update presentation: {error}")
                    })?;
                ensure!(window.is_open(), "Multi-update qualification window closed");
                native_presentations += 1;
            }

            fixtures[victim].session.stop();
            let _ = fixtures[victim].commands.send(UpdateCommand::Stop).await;
            let stopped = timeout(STOP_DEADLINE, &mut fixtures[victim].session.task)
                .await
                .context("Independent workspace stop deadline")?
                .context("Independent workspace join failed")?
                .context("Independent workspace stop failed")?;
            if let Some(stats) = stopped {
                ensure!(
                    stats.frames == 1,
                    "Stopped workspace accepted an update after cancellation"
                );
            }
            ensure!(
                !fixtures[1].session.task.is_finished(),
                "Sibling workspace stopped with canceled workspace"
            );

            for frame in 1..MULTI_FRAMES {
                for (index, (fixture, frames)) in fixtures.iter_mut().zip(&payloads).enumerate() {
                    if index == victim {
                        continue;
                    }
                    await_demand(fixture, frame).await?;
                    fixture
                        .commands
                        .send(UpdateCommand::Frame(frames[frame].clone()))
                        .await
                        .map_err(|_| anyhow::anyhow!("Multi-update command canceled"))?;
                    let snapshot = wait_for_snapshot(&fixture.session.surface, frame).await?;
                    verify_multi_snapshot(&snapshot, index, frame)?;
                    window
                        .update_with_buffer(snapshot.pixels(), WIDTH, usize::from(HEIGHT))
                        .map_err(|error| {
                            anyhow::anyhow!("Native multi-update presentation: {error}")
                        })?;
                    ensure!(window.is_open(), "Multi-update qualification window closed");
                    native_presentations += 1;
                }
            }

            for (index, fixture) in fixtures.iter_mut().enumerate() {
                if index != victim {
                    active_frames += finish_update_fixture(fixture).await?.frames;
                }
            }
            for (index, snapshot) in retained.iter().enumerate() {
                verify_multi_snapshot(snapshot, index, 0)?;
            }
            Ok::<(), anyhow::Error>(())
        })
        .await;

        let cleanup = stop_update_fixtures(&mut fixtures, &viewer).await;
        let qualification = result
            .context("Generated bounded multi-update qualification deadline")
            .and_then(|result| result);
        if let Err(error) = qualification {
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(error.context(format!(
                    "Multi-update cleanup also failed: {cleanup_error:#}"
                ))),
            };
        }
        cleanup?;
        ensure!(
            native_presentations == 1 + (WORKSPACES - 1) * MULTI_FRAMES,
            "Native presentation count did not match completed snapshots"
        );
        println!(
            "EIGHT_WORKSPACE_MULTI_UPDATE_PASS workspaces={WORKSPACES} updates_per_active_workspace={MULTI_FRAMES} decoded_frames={active_frames} native_presentations={native_presentations} retained_prior_snapshots={WORKSPACES} sparse_delta=true dense_delta=true keyframes=true exact_pixels=true loopback=true bounded_profile_seconds=30 sustained_60fps_claim=false independent_stop=true"
        );
        Ok(())
    })
}
