//! Real native root capture + pinned QUIC + XTEST on a disposable Xvfb
//! display. xdotool is only a CI fixture driver, never a product dependency.
use super::super::codec::Decoder;
use super::*;
use intralink_core::{
    desktop::{CodecMode, ViewPriority},
    display_binding::same_session,
};
use intralink_transport::online::dispatch;
use intralink_transport::{
    bind_workspace_controller,
    desktop::{ViewMode, view_with_observations},
    input::InputConnection,
};
use std::{
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::time::timeout;

fn xdo(args: &[&str]) -> Result<String> {
    let out = Command::new("xdotool").args(args).output()?;
    ensure!(
        out.status.success(),
        "Fixture window driver failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
fn click(panel: &mut ClientPanel, window: &str, x: &str, y: &str) -> Result<()> {
    xdo(&[
        "windowfocus",
        "--sync",
        window,
        "mousemove",
        "--window",
        window,
        x,
        y,
        "click",
        "1",
    ])?;
    panel.poll()
}
async fn until(
    live: &mut Live,
    panel: &mut ClientPanel,
    done: impl Fn(&Live) -> bool,
) -> Result<()> {
    timeout(Duration::from_secs(12), async {
        while !done(live) {
            ensure!(live.step(panel).await?, "Generated CLIENT panel closed");
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}
async fn send(
    live: &mut Live,
    panel: &mut ClientPanel,
    connection: &mut InputConnection,
    event: Event,
) -> Result<()> {
    let sending = connection.send(event);
    tokio::pin!(sending);
    timeout(Duration::from_secs(5), async {
        loop {
            tokio::select! {
                result=&mut sending=>return result,
                _=sleep(TICK)=>{ensure!(live.step(panel).await?,"Generated panel stopped");}
            }
        }
    })
    .await??;
    Ok(())
}

async fn scenario(input_first: bool, routed: bool, parallel: bool) -> Result<()> {
    ensure!(!parallel || !routed, "Parallel media is direct only");
    let observed = observe_primary()?;
    let base_secret = SecretKey::generate();
    let host_secret = SecretKey::generate();
    let base = bind_workspace_controller(base_secret.clone()).await?;
    let input_base = if routed {
        base.clone()
    } else {
        bind_workspace_controller(base_secret).await?
    };
    let mut panel = ClientPanel::open(
        observed,
        ClientDetails {
            name: "GENERATED BASE".into(),
            identity: base.id().to_string(),
            screen_route: "LOOPBACK FIXTURE".into(),
            input_route: "LOOPBACK FIXTURE".into(),
            profile: if parallel {
                "540P / 30 FPS / V14 JPEG + INPUT3"
            } else {
                "540P / 30 FPS / BOUND V13 + INPUT3"
            }
            .into(),
        },
    )?;
    let window = xdo(&[
        "search",
        "--onlyvisible",
        "--name",
        "^IntraLink CLIENT - local approval / stop$",
    ])?;
    ensure!(
        window.lines().count() == 1 && !window.is_empty(),
        "Expected exactly one fixture panel"
    );
    // Complete local approval; no grants/listeners before the confirm click.
    assert!(panel.grant(Lane::Screen).is_none());
    click(&mut panel, &window, "40", "155")?;
    click(&mut panel, &window, "390", "155")?;
    click(&mut panel, &window, "40", "270")?;
    ensure!(
        panel.selection().is_some_and(|s| s.screen && s.input),
        "Fixture local review not approved"
    );
    let binding = DisplayBinding::new(
        *SecretKey::generate().public().as_bytes(),
        observed.monitor,
        observed.display,
    )
    .context("Fixture binding")?;
    let config = VideoConfig::new(540, 30, 75, 30)
        .context("Fixture profile")?
        .with_mode(if parallel {
            CodecMode::Jpeg
        } else {
            CodecMode::Compact
        });
    let approved = ApprovedMedia {
        parallel_media: parallel,
        window: if parallel {
            LocalCreditLimit::new(2).unwrap()
        } else {
            LocalCreditLimit::MAX
        },
        adaptive_window: parallel,
        precise_pacing: false,
        observed,
        binding: Some(binding),
        config,
        protocol: ViewProtocol::Bounded,
    };
    // Exercise production routed lane attachment using a private isolated
    // QUIC endpoint, without relying on a public relay in hosted CI.
    let mut shared = None;
    let mut router = None;
    let (screen, screen_address, input, input_address, expected) = if routed {
        use intralink_core::display_binding::{INPUT_ALPN, VIEW_ALPN};
        use iroh::{RelayMode, endpoint::presets};
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_relay_transports()
            .clear_address_lookup()
            .clear_ip_transports()
            .secret_key(host_secret)
            .alpns(vec![VIEW_ALPN.to_vec(), INPUT_ALPN.to_vec()])
            .bind_addr("127.0.0.1:0".parse::<SocketAddr>()?)?
            .bind()
            .await?;
        let address = endpoint
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .context("Shared fixture address")?;
        let expected = endpoint.id();
        let (mut incoming, route) = dispatch(
            endpoint.clone(),
            base.id(),
            Scopes {
                screen: true,
                input: true,
            },
        );
        router = Some(tokio::spawn(route));
        shared = Some(endpoint);
        let screen = ScreenLane::start_routed(
            incoming.screen.take().context("Missing routed screen")?,
            base.id(),
            approved,
            panel.grant(Lane::Screen).context("Screen grant")?,
        )?;
        let input = InputLane::start_routed(
            incoming.input.take().context("Missing routed input")?,
            base.id(),
            30,
            (observed, binding),
            panel.grant(Lane::Input).context("Input grant")?,
            PortalStyle::default(),
        )?;
        (screen, address, input, address, expected)
    } else {
        let (screen, screen_address) = ScreenLane::fixture_x11(
            host_secret.clone(),
            base.id(),
            approved,
            panel.grant(Lane::Screen).context("Screen grant")?,
        )
        .await?;
        let native = NativeInput::open_bound_with_grant(
            observed,
            panel.grant(Lane::Input).context("Input grant")?,
        )?;
        let endpoint = bind_input_bound(host_secret, "127.0.0.1:0".parse()?).await?;
        let input_address = endpoint
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .context("Fixture input route")?;
        let expected = endpoint.id();
        let input = InputLane::attach(endpoint, base.id(), 30, binding, native);
        (screen, screen_address, input, input_address, expected)
    };
    let mut live = Live {
        screen: Some(screen),
        input: Some(input),
        ..Live::default()
    };
    let received = Arc::new(AtomicUsize::new(0));
    let count = received.clone();
    let view_endpoint = base.clone();
    let view = tokio::spawn(async move {
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        view_with_observations(
            &view_endpoint,
            expected,
            &[screen_address],
            if parallel {
                ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded)
                    .with_display_binding()
                    .with_parallel_media()
            } else {
                ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding()
            },
            Vec::new,
            |frame| {
                let result = (|| -> Result<()> {
                    assert!(same_session(frame.binding, Some(binding)));
                    decoder.decode_into_protocol(
                        frame.config,
                        &frame.payload,
                        &mut pixels,
                        ViewProtocol::Bounded,
                    )?;
                    ensure!(!pixels.is_empty(), "Empty decoded native root");
                    count.fetch_add(1, Ordering::Release);
                    Ok(())
                })();
                std::future::ready(result)
            },
            |_| ViewPriority::Foreground,
        )
        .await
    });
    let run = async {
        let mut connection =
            InputConnection::connect_bound(&input_base, expected, &[input_address]).await?;
        assert_eq!(connection.binding(), Some(binding));
        until(&mut live, &mut panel, |_| {
            received.load(Ordering::Acquire) > 0
        })
        .await?;
        send(&mut live, &mut panel, &mut connection, Event::Activate).await?;
        if input_first {
            click(&mut panel, &window, "390", "155")?;
            until(&mut live, &mut panel, |l| {
                l.input.is_none() && l.input_cleanup.is_none()
            })
            .await?;
            // Change a generated panel status (stop already changed pixels);
            // connection/transport stays active after input revocation.
            ensure!(
                live.screen.as_ref().is_some_and(ScreenLane::active),
                "Screen stopped with input"
            );
            assert!(!view.is_finished());
            click(&mut panel, &window, "40", "155")?;
        } else {
            click(&mut panel, &window, "40", "155")?;
            until(&mut live, &mut panel, |l| l.screen.is_none()).await?;
            assert!(live.input.is_some());
            send(
                &mut live,
                &mut panel,
                &mut connection,
                Event::Move { x: 65535, y: 65535 },
            )
            .await?;
            send(&mut live, &mut panel, &mut connection, Event::Deactivate).await?;
            click(&mut panel, &window, "390", "155")?;
        }
        until(&mut live, &mut panel, |l| {
            l.screen.is_none() && l.input.is_none() && l.input_cleanup.is_none()
        })
        .await?;
        assert!(panel.grant(Lane::Screen).is_none() && panel.grant(Lane::Input).is_none());
        Ok::<(), anyhow::Error>(())
    }
    .await;
    let closed = live.close(&mut panel).await;
    if let Some(task) = router {
        task.abort();
        let _ = task.await;
    }
    if let Some(endpoint) = shared {
        endpoint.close().await;
    }
    base.close().await;
    if !routed {
        input_base.close().await;
    }
    let _ = timeout(Duration::from_secs(5), view).await?;
    run?;
    closed?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_combined_client_native_bound_lanes() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb display required"
    );
    for order in [false, true] {
        timeout(Duration::from_secs(30), scenario(order, false, false)).await??;
    }
    println!(
        "NATIVE_X11_COMBINED_CLIENT_PASS actual native root via shared encoder and v13, input/3 same binding; both stop orders in Xvfb"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_combined_client_routed_bound_lanes() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb display required"
    );
    for order in [false, true] {
        timeout(Duration::from_secs(30), scenario(order, true, false)).await??;
    }
    println!(
        "NATIVE_X11_ROUTED_CLIENT_PASS shared endpoint; independent native screen/input stop orders; isolated Xvfb"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_parallel_combined_client_bound_lanes() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb display required"
    );
    for order in [false, true] {
        timeout(Duration::from_secs(30), scenario(order, false, true)).await??;
    }
    println!(
        "NATIVE_X11_PARALLEL_CLIENT_PASS actual isolated Xvfb root JPEG v14 and input/3; both stop orders"
    );
    Ok(())
}
