//! Generated same-identity dual-lane fixture. Native UI and control records
//! only (Activate, Heartbeat, Deactivate have no Windows input payload).
//! No screenshots, real key/button events, or pointer movement.
use super::*;
use crate::desktop::codec::Decoder;
use intralink_core::{
    Role,
    adaptive::ViewProtocol,
    desktop::{CodecMode, ViewPriority},
};
use intralink_transport::{
    bind_workspace_controller,
    desktop::{ViewMode, view_with_observations},
    input::InputConnection,
};
use intralink_vault::{Profile, Route};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::time::timeout;

fn phase_details<'a>(
    name: &'a str,
    identity: &'a str,
    display: intralink_core::display_geometry::Display,
) -> Details<'a> {
    Details {
        name,
        identity,
        display,
        screen_route: "GENERATED SCREEN",
        input_route: "GENERATED INPUT",
        profile: "540P / 30 FPS / COMPACT / GENERATED",
    }
}

async fn pump(
    live: &mut Live,
    dashboard: &mut Dashboard,
    details: &Details<'_>,
    approved: &Approved,
) -> Result<()> {
    dashboard.paint(details, live.phase())?;
    ensure!(!dashboard.closed(), "Generated dashboard closed");
    if let Some(screen) = &live.screen
        && !screen.stopping()
    {
        screen.pulse()?;
    }
    if let Some(input) = live.input.as_mut() {
        input.poll(approved, dashboard)?;
    }
    live.reap().await;
    Ok(())
}

async fn send(
    live: &mut Live,
    dashboard: &mut Dashboard,
    details: &Details<'_>,
    approved: &Approved,
    connection: &mut InputConnection,
    event: Event,
) -> Result<()> {
    ensure!(
        matches!(
            event,
            Event::Activate | Event::Heartbeat | Event::Deactivate
        ),
        "Fixture must not inject native input"
    );
    let sending = connection.send(event);
    tokio::pin!(sending);
    timeout(Duration::from_secs(5), async {
        loop {
            tokio::select! {
                result=&mut sending=>return result,
                _=sleep(TICK)=>pump(live,dashboard,details,approved).await?,
            }
        }
    })
    .await??;
    Ok(())
}

async fn until(
    live: &mut Live,
    dashboard: &mut Dashboard,
    details: &Details<'_>,
    approved: &Approved,
    done: impl Fn(&Live) -> bool,
) -> Result<()> {
    timeout(Duration::from_secs(8), async {
        while !done(live) {
            pump(live, dashboard, details, approved).await?;
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}

async fn scenario(
    dashboard: &mut Dashboard,
    input_first: bool,
    bound: bool,
    parallel: bool,
    precise: bool,
) -> Result<()> {
    let observed = observe_base()?;
    let physical = physical_primary()?;
    let display = HostDisplay::select(observed.monitor)?;
    let identity = display.identity();
    let config = VideoConfig::new(540, 30, 75, 30)
        .context("Invalid generated profile")?
        .with_mode(if parallel {
            CodecMode::Jpeg
        } else {
            CodecMode::Compact
        });
    let mut base = Profile::new(Role::Controller);
    let mut client = Profile::new(Role::Host);
    let label = base.public_id().to_string();
    let details = phase_details("GENERATED BASE", &label, observed.display);
    dashboard.paint(
        &details,
        Phase::Live {
            screen: Status::Waiting,
            input: Status::Waiting,
        },
    )?;
    // Both listeners and the producer below are generated loopback-only
    // fixtures. Production binds remain explicitly private IPv4.
    let binding = if bound {
        Some(
            DisplayBinding::new(
                *SecretKey::generate().public().as_bytes(),
                observed.monitor,
                observed.display,
            )
            .context("Fixture binding")?,
        )
    } else {
        None
    };
    let input_endpoint = if bound {
        bind_input_bound(client.secret_key(), "127.0.0.1:0".parse()?).await?
    } else {
        bind_input_geometry(client.secret_key(), "127.0.0.1:0".parse()?).await?
    };
    let input_address = input_endpoint
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing input socket")?;
    let (screen, screen_address) = ScreenLane::fixture(
        client.secret_key(),
        base.public_id(),
        config,
        dashboard.handle(),
        binding,
        parallel,
        precise,
    )
    .await?;
    let offer = client.create_invite(
        base.public_id(),
        Route::new("127.0.0.1", screen_address.port())?,
        1000,
        120,
    )?;
    let reply = base.accept_invite("fixture", &offer, 1001)?;
    client.confirm_invite("base", &reply, 1002)?;
    let peer = client.peer("base", Direction::Inbound)?.identity()?;
    let expected = base.peer("fixture", Direction::Outbound)?.identity()?;
    let approved = Approved {
        media: ApprovedMedia {
            parallel_media: parallel,
            window: if precise {
                LocalCreditLimit::new(2).unwrap()
            } else {
                LocalCreditLimit::MAX
            },
            adaptive_window: precise,
            precise_pacing: precise,
            observed,
            binding,
            identity,
            config,
            backend: CaptureBackend::Snapshot,
            protocol: if bound {
                ViewProtocol::Bounded
            } else {
                ViewProtocol::Fixed
            },
        },
        physical,
        screen_address: Some(screen_address),
        input_address: Some(input_address),
        peer,
        portal: None,
    };
    approved.verify_primary()?;
    let mut changed = approved.clone();
    changed.media.observed.monitor ^= 1;
    assert!(changed.verify_primary().is_err());

    let input = InputLane::attach(input_endpoint, &approved, WindowsInput::new(None)?);
    let mut live = Live {
        screen: Some(screen),
        input: Some(input),
        input_cleanup: None,
        screen_end: Status::Off,
        input_end: Status::Off,
    };

    let screen_base = bind_workspace_controller(base.secret_key()).await?;
    let input_base = bind_workspace_controller(base.secret_key()).await?;
    let frames = Arc::new(AtomicUsize::new(0));
    let observed_frames = frames.clone();
    let endpoint = screen_base.clone();
    let viewing = tokio::spawn(async move {
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        view_with_observations(
            &endpoint,
            expected,
            &[screen_address],
            if parallel {
                ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded)
                    .with_display_binding()
                    .with_parallel_media()
            } else if bound {
                ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding()
            } else {
                ViewMode::new(CodecMode::Compact, ViewProtocol::Fixed)
            },
            Vec::new,
            |frame| {
                let result = (|| -> Result<()> {
                    assert_eq!(frame.config, config);
                    assert_eq!(frame.binding, binding);
                    decoder.decode_into_protocol(
                        config,
                        &frame.payload,
                        &mut pixels,
                        if bound {
                            ViewProtocol::Bounded
                        } else {
                            ViewProtocol::Fixed
                        },
                    )?;
                    ensure!(
                        pixels.len() == config.width() as usize * config.height() as usize,
                        "Generated decoded length mismatch"
                    );
                    observed_frames.fetch_add(1, Ordering::Release);
                    Ok(())
                })();
                std::future::ready(result)
            },
            |_| ViewPriority::Foreground,
        )
        .await
    });
    let result = async {
        let mut connection = if bound {
            InputConnection::connect_bound(&input_base, expected, &[input_address]).await?
        } else {
            InputConnection::connect_geometry(&input_base, expected, &[input_address]).await?
        };
        assert_eq!(connection.binding(), binding);
        assert_eq!(connection.display(), Some(observed.display));
        assert!(!connection.active());
        send(
            &mut live,
            dashboard,
            &details,
            &approved,
            &mut connection,
            Event::Activate,
        )
        .await?;
        assert!(live.input.as_ref().is_some_and(|input| input.active));
        until(&mut live, dashboard, &details, &approved, |_| {
            frames.load(Ordering::Acquire) >= 2
        })
        .await?;
        assert!(live.screen.as_ref().is_some_and(ScreenLane::active));
        if input_first {
            live.stop_input();
            until(&mut live, dashboard, &details, &approved, |live| {
                live.input.is_none() && live.input_cleanup.is_none()
            })
            .await?;
            assert_eq!(live.input_end, Status::Ended);
            assert!(live.screen.as_ref().is_some_and(ScreenLane::active));
            let previous = frames.load(Ordering::Acquire);
            until(&mut live, dashboard, &details, &approved, |_| {
                frames.load(Ordering::Acquire) >= previous + 2
            })
            .await?;
            live.stop_screen();
            until(&mut live, dashboard, &details, &approved, |live| {
                live.screen.is_none()
            })
            .await?;
            assert_eq!(live.screen_end, Status::Ended);
        } else {
            live.stop_screen();
            until(&mut live, dashboard, &details, &approved, |live| {
                live.screen.is_none()
            })
            .await?;
            assert_eq!(live.screen_end, Status::Ended);
            assert!(live.input.as_ref().is_some_and(|input| input.active));
            send(
                &mut live,
                dashboard,
                &details,
                &approved,
                &mut connection,
                Event::Heartbeat,
            )
            .await?;
            send(
                &mut live,
                dashboard,
                &details,
                &approved,
                &mut connection,
                Event::Deactivate,
            )
            .await?;
            assert!(
                live.input
                    .as_ref()
                    .is_some_and(|input| input.ready && !input.active)
            );
            live.stop_input();
            until(&mut live, dashboard, &details, &approved, |live| {
                live.input.is_none() && live.input_cleanup.is_none()
            })
            .await?;
            assert_eq!(live.input_end, Status::Ended);
        }
        drop(connection);
        Ok::<(), anyhow::Error>(())
    }
    .await;
    let cleanup = live.close().await;
    input_base.close().await;
    screen_base.close().await;
    let _ = timeout(Duration::from_secs(5), viewing).await?;
    result?;
    cleanup
}

#[tokio::test]
#[ignore = "requires local native Windows desktop; generated screen frames and no-payload input control records only"]
async fn native_combined_client_workers_stop_independently() -> Result<()> {
    let mut dashboard = Dashboard::open()?;
    for (input_first, bound) in [(true, false), (false, false), (true, true), (false, true)] {
        timeout(
            Duration::from_secs(30),
            scenario(&mut dashboard, input_first, bound, false, false),
        )
        .await??;
    }
    println!(
        "NATIVE_CLIENT_WORKERS_PASS legacy and bound both stop orders; pinned loopback, generated media, no native injection"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires local native Windows desktop; generated JPEG and no-payload input control only"]
async fn native_parallel_client_workers_stop_independently() -> Result<()> {
    let mut dashboard = Dashboard::open()?;
    for input_first in [true, false] {
        timeout(
            Duration::from_secs(30),
            scenario(&mut dashboard, input_first, true, true, false),
        )
        .await??;
    }
    println!(
        "NATIVE_PARALLEL_CLIENT_PASS generated JPEG v14, input/3, both stop orders; no native injection"
    );
    Ok(())
}

#[cfg(feature = "wgc-preview")]
#[tokio::test]
#[ignore = "requires native Windows timer and visible generated CLIENT dashboard"]
async fn native_precise_parallel_client_stop_orders() -> Result<()> {
    let mut dashboard = Dashboard::open()?;
    for input_first in [true, false] {
        timeout(
            Duration::from_secs(30),
            scenario(&mut dashboard, input_first, true, true, true),
        )
        .await??;
    }
    println!(
        "NATIVE_PRECISE_PARALLEL_CLIENT_PASS window=2 both_stop_orders=true generated_only=true"
    );
    Ok(())
}
