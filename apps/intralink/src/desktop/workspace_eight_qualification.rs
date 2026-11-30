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
    media::{MAX_DELTA_BYTES, encode_keyframe},
};
use intralink_transport::desktop::{
    Capture, CaptureRequest, Stats, bind_view_with_protocol, serve_view_with_protocol,
};
use intralink_vault::Route;
use iroh::{Endpoint, SecretKey};
use std::time::Duration;
use tokio::{sync::mpsc, task::JoinHandle, time::timeout};

use super::{Session, Target, ViewMode, open_window, start};

const WORKSPACES: usize = 8;
const HEIGHT: u16 = 1080;
const QUALIFICATION_DEADLINE: Duration = Duration::from_secs(45);
const STOP_DEADLINE: Duration = Duration::from_secs(5);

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
        let colors: [[u8; 3]; WORKSPACES] = [
            [17, 43, 91],
            [39, 117, 68],
            [83, 31, 139],
            [151, 72, 27],
            [201, 33, 74],
            [22, 146, 154],
            [178, 121, 24],
            [94, 61, 173],
        ];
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
