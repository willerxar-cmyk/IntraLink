//! Explicit isolated laboratory test with a real locally built HTTPS Iroh relay.
//! No production service, vault, screen capture, native input or system CA.
use super::*;
use crate::{
    desktop::{
        Capture, CaptureRequest, VideoFrame, ViewMode, serve_bound_connection as serve_screen,
        view_bound_online,
    },
    input::{Delivery, InputConnection, serve_bound_connection, serve_native_canvas_connection},
    input_queue::INTERACTIVE_BUDGET,
    online::{NativeAppScopes, RelayRoute, Scopes, dispatch_native_app, dispatch_with_policy},
};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::{DisplayBinding, INPUT_ALPN},
    display_geometry::Display,
    input::{Button, Event, Key, State},
    media::{MAX_DELTA_BYTES, apply_keyframe, encode_keyframe},
    profile_limits::ReceiverLimits,
};
use iroh::{Endpoint, SecretKey, tls::CaTlsConfig};
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
};
use tokio::{
    sync::{mpsc, watch},
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum GeneratedScreen {
    Shade(u8),
    End,
}

async fn generated_screen(
    mut requests: mpsc::Receiver<CaptureRequest>,
    commands: watch::Receiver<GeneratedScreen>,
) -> Result<()> {
    let mut previous = None;
    while let Some(req) = requests.recv().await {
        let command = *commands.borrow();
        let mut data = req.buffer;
        let capture = match command {
            GeneratedScreen::End => Capture::End,
            GeneratedScreen::Shade(shade) if previous == Some(shade) => {
                data.clear();
                Capture::NoUpdate(data)
            }
            GeneratedScreen::Shade(shade) => {
                let config = req
                    .desktop_config
                    .context("Missing generated screen config")?;
                let rgb = vec![shade; config.width() as usize * config.height() as usize * 3];
                ensure!(
                    encode_keyframe(config, &rgb, &mut data, MAX_DELTA_BYTES)
                        .map_err(|error| anyhow::anyhow!("{error:?}"))?,
                    "Generated screen keyframe"
                );
                previous = Some(shade);
                Capture::AdaptiveFrame {
                    height: config.height() as u16,
                    data,
                }
            }
        };
        let end = matches!(capture, Capture::End);
        ensure!(
            req.reply.send(Ok(capture)).is_ok(),
            "Generated screen demand canceled"
        );
        if end {
            break;
        }
    }
    Ok(())
}

async fn expect_screen(
    frames: &mut mpsc::Receiver<VideoFrame>,
    binding: DisplayBinding,
    shade: u8,
) -> Result<()> {
    let frame = tokio::time::timeout(Duration::from_secs(5), frames.recv())
        .await?
        .context("Missing generated screen frame")?;
    assert_eq!(frame.binding, Some(binding));
    let mut pixels = Vec::new();
    apply_keyframe(frame.config, &frame.payload, &mut pixels)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(pixels.len(), 960 * 540);
    assert!(pixels.iter().all(|p| *p == u32::from(shade) * 0x010101));
    Ok(())
}

struct RelayChild(Child);
impl RelayChild {
    fn stop(&mut self) -> Result<()> {
        self.0.kill()?;
        self.0.wait()?;
        Ok(())
    }
}
impl Drop for RelayChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn bind_pair(
    route: &RelayRoute,
    ca: &CaTlsConfig,
    base: &SecretKey,
    host: &SecretKey,
) -> Result<(Endpoint, Endpoint)> {
    tokio::try_join!(
        route.bind_with_ca(base.clone(), Scopes::default(), Some(ca.clone())),
        route.bind_with_ca(
            host.clone(),
            Scopes {
                screen: false,
                input: true
            },
            Some(ca.clone())
        )
    )
}

async fn pair_connections(
    route: &RelayRoute,
    base: &Endpoint,
    host: &Endpoint,
) -> Result<(Connection, Connection)> {
    let accept = async {
        Ok::<_, anyhow::Error>(
            host.accept()
                .await
                .context("Local fixture relay accept")?
                .await?,
        )
    };
    let dial =
        async { Ok::<_, anyhow::Error>(base.connect(route.target(host.id()), INPUT_ALPN).await?) };
    let (out, incoming) = tokio::time::timeout(Duration::from_secs(15), async {
        tokio::try_join!(dial, accept)
    })
    .await??;
    ensure!(
        out.remote_id() == host.id() && incoming.remote_id() == base.id(),
        "Native fixture peer pin mismatch"
    );
    Ok((out, incoming))
}

#[tokio::test]
#[ignore = "requires isolated network namespace, verified Iroh relay binary and disposable trusted test CA"]
async fn native_peer_local_relay_outage_and_relay_only_denial() -> Result<()> {
    // The harness must create a fresh owner-only directory and TLS materials.
    let directory = PathBuf::from(std::env::var("INTRALINK_NATIVE_LAB_DIR")?);
    let binary = PathBuf::from(std::env::var("INTRALINK_NATIVE_LAB_RELAY")?);
    ensure!(
        directory.is_absolute() && binary.is_absolute() && binary.is_file(),
        "Explicit isolated lab paths required"
    );
    let ca_bytes = fs::read(directory.join("ca.der"))?;
    ensure!(
        !ca_bytes.is_empty() && ca_bytes.len() <= 16 * 1024,
        "Invalid test CA size"
    );
    let ca = CaTlsConfig::default().with_extra_roots([ca_bytes.into()]);
    let base = SecretKey::generate();
    let host = SecretKey::generate();
    let canvas_base_key = SecretKey::generate();
    let canvas_host_key = SecretKey::generate();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    drop(listener);
    let config = directory.join("relay.toml");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&config)?;
    writeln!(
        file,
        r#"enable_relay = true
enable_metrics = false
enable_quic_addr_discovery = false
http_bind_addr = "127.0.0.1:0"
access.allowlist = ["{}", "{}", "{}", "{}"]
[tls]
https_bind_addr = "127.0.0.1:{port}"
cert_mode = "Manual"
manual_cert_path = "server.crt"
manual_key_path = "server.key"
"#,
        base.public(),
        host.public(),
        canvas_base_key.public(),
        canvas_host_key.public()
    )?;
    drop(file);
    let log = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join("relay.log"))?;
    let mut relay = RelayChild(
        Command::new(binary)
            .current_dir(&directory)
            .arg("--config-path")
            .arg(&config)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()?,
    );
    let ready = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_ok()
            {
                return Ok::<(), anyhow::Error>(());
            }
            ensure!(
                relay.0.try_wait()?.is_none(),
                "Local test relay failed to start"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    ready??;
    let route: RelayRoute = format!("https://127.0.0.1:{port}/").parse()?;

    // A real HTTPS relay-only pair cannot satisfy the direct admission.
    let (a, b) = bind_pair(&route, &ca, &base, &host).await?;
    let (out, incoming) = pair_connections(&route, &a, &b).await?;
    ensure!(
        admit(&out).await.is_err(),
        "Relay-only path must not admit native application"
    );
    ensure!(!selected_direct(&out), "Relay-only fixture reported direct");
    out.close(0u32.into(), b"relay-only negative complete");
    incoming.close(0u32.into(), b"relay-only negative complete");
    a.close().await;
    b.close().await;
    println!("NATIVE_RELAY_ONLY_DENIED_PASS");

    assert!(
        crate::native_probe::bind(base.clone(), &route, false)
            .await
            .is_err()
    );
    let native = route.native_peer();
    // Diagnostic registration admits the fixed probe ALPN only. Use the
    // exact same pinned identities as production; the CA is test-only.
    let (probe_base, probe_host) = tokio::try_join!(
        native.bind_native_probe(base.clone(), false, Some(ca.clone())),
        native.bind_native_probe(host.clone(), true, Some(ca.clone()))
    )?;
    for alpn in [
        intralink_core::display_binding::VIEW_ALPN,
        INPUT_ALPN,
        intralink_core::ALPN,
    ] {
        // Poll the accepting side as well: an unsupported ALPN may be
        // rejected during handshake or never reach an accepted connection.
        let (dial, accepted) = tokio::join!(
            tokio::time::timeout(
                Duration::from_secs(3),
                probe_base.connect(native.target(probe_host.id()), alpn)
            ),
            tokio::time::timeout(Duration::from_secs(3), async {
                let incoming = probe_host.accept().await.context("Probe endpoint closed")?;
                let connection = incoming.await?;
                Ok::<_, anyhow::Error>(connection)
            })
        );
        ensure!(
            !matches!(dial, Ok(Ok(_))) && !matches!(accepted, Ok(Ok(_))),
            "Diagnostic endpoint admitted a forbidden ALPN"
        );
        println!(
            "NATIVE_DIAGNOSTIC_SCOPE_DENIED {}",
            String::from_utf8_lossy(alpn)
        );
    }
    tokio::try_join!(
        crate::native_probe::receive(&probe_host, probe_base.id(), Duration::from_secs(10)),
        crate::native_probe::send(&probe_base, probe_host.id(), &native)
    )?;
    probe_base.close().await;
    probe_host.close().await;
    println!("NATIVE_DIAGNOSTIC_DIRECT_AND_SCOPE_ISOLATION_PASS");

    // Distinct fixture identities prevent registration contention with the
    // existing physical-input lane; no real user profile or OS input.
    let app_scopes = NativeAppScopes {
        screen: true,
        canvas: true,
    };
    let (canvas_base, canvas_host) = tokio::try_join!(
        native.bind_native_app_with_ca(
            canvas_base_key,
            NativeAppScopes::default(),
            Some(ca.clone())
        ),
        native.bind_native_app_with_ca(canvas_host_key, app_scopes, Some(ca.clone()))
    )?;
    let (mut app_lanes, app_routing) =
        dispatch_native_app(canvas_host.clone(), canvas_base.id(), app_scopes);
    let app_router = tokio::spawn(app_routing);
    let (canvas_tx, mut canvas_rx) = mpsc::channel::<Delivery>(1);
    let canvas_base_id = canvas_base.id();
    let canvas_lane = app_lanes
        .canvas
        .take()
        .context("Missing app canvas scope")?;
    let canvas_worker = tokio::spawn(async move {
        serve_native_canvas_connection(canvas_lane.await?, canvas_base_id, canvas_tx).await
    });
    let canvas_consumer = tokio::spawn(async move {
        let mut state = State::default();
        let mut records = Vec::new();
        while let Some(delivery) = canvas_rx.recv().await {
            state.commit(delivery.record)?;
            records.push(delivery.record.event);
            delivery
                .accepted
                .send(Ok(()))
                .map_err(|_| anyhow::anyhow!("Canvas fixture ACK canceled"))?;
        }
        ensure!(
            !state.active() && state.releases().is_empty(),
            "Canvas fixture remained active"
        );
        Ok::<_, anyhow::Error>(records)
    });
    let mut canvas =
        InputConnection::connect_native_canvas(&canvas_base, canvas_host.id(), &native).await?;
    ensure!(
        canvas.display().is_none() && canvas.binding().is_none(),
        "Canvas must not expose display binding"
    );
    canvas
        .send_with_budget(Event::Activate, INTERACTIVE_BUDGET)
        .await?;
    canvas
        .send_with_budget(Event::Move { x: 12345, y: 54321 }, INTERACTIVE_BUDGET)
        .await?;
    println!("NATIVE_CANVAS_ADMITTED_PASS");

    let (a, b) = bind_pair(&native, &ca, &base, &host).await?;
    let (out, incoming) = pair_connections(&native, &a, &b).await?;
    let (out_admission, in_admission) = tokio::try_join!(admit(&out), admit(&incoming))?;
    // An OS network-change notification alone does not revoke a healthy path.
    tokio::join!(a.network_change(), b.network_change());
    out_admission.check(&out)?;
    in_admission.check(&incoming)?;
    println!("NATIVE_NETWORK_CHANGE_NOTIFICATION_PASS");
    ensure!(
        selected_direct(&out) && selected_direct(&incoming),
        "Both ends must select direct IP"
    );
    // A second, production input/3 lane uses the real native router and
    // authenticated display binding. Its consumer owns only fixture memory.
    let scopes = Scopes {
        screen: false,
        input: true,
    };
    let (mut receivers, route_worker) = dispatch_with_policy(b.clone(), a.id(), scopes, true);
    let router = tokio::spawn(route_worker);
    let approved = a.id();
    let binding = DisplayBinding::new(
        [1; 32],
        1,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .context("Invalid fixture display")?;
    let (sink, mut deliveries) = mpsc::channel::<Delivery>(1);
    let input_rx = receivers.input.take().context("Missing input scope")?;
    let input_worker = tokio::spawn(async move {
        serve_bound_connection(input_rx.await?, approved, 30, sink, binding).await
    });
    let consumer = tokio::spawn(async move {
        let mut state = State::default();
        let mut count = 0;
        while let Some(delivery) = deliveries.recv().await {
            state.commit(delivery.record)?;
            count += 1;
            delivery
                .accepted
                .send(Ok(()))
                .map_err(|_| anyhow::anyhow!("Fixture acceptance canceled"))?;
        }
        Ok::<_, anyhow::Error>((count, state.releases()))
    });
    let mut session = InputConnection::connect_bound_online(&a, b.id(), &native).await?;
    router.await??;
    assert_eq!(session.binding(), Some(binding));
    assert!(!session.active());
    let key = Key::new(225).context("Invalid fixture key")?;
    for event in [
        Event::Activate,
        Event::Key { key, down: true },
        Event::Button {
            button: Button::Left,
            down: true,
        },
    ] {
        session.send_with_budget(event, INTERACTIVE_BUDGET).await?;
    }
    assert!(session.active());

    // The app canvas shares a single registration on each side with a real
    // bound v13 screen. The generated frames have no user screen content.
    let app_binding = DisplayBinding::new(
        [7; 32],
        0,
        Display {
            width: 1080,
            height: 2400,
            scale: 250,
            rotation: 0,
        },
    )
    .context("Invalid app screen binding")?;
    let app_config = VideoConfig::new(540, 30, 75, 60)
        .context("Invalid app screen config")?
        .with_mode(CodecMode::Compact);
    let (source, requests) = mpsc::channel::<CaptureRequest>(1);
    let (screen_command, commands) = watch::channel(GeneratedScreen::Shade(17));
    // Keep the real local capture worker responsive throughout the other
    // lanes' exchanges and close handshakes. The previous sparse fixture
    // could leave a demand unanswered for its unchanged five-second budget.
    let producer = tokio::spawn(generated_screen(requests, commands));
    let screen_lane = app_lanes
        .screen
        .take()
        .context("Missing app screen scope")?;
    let screen_worker = tokio::spawn(async move {
        serve_screen(
            screen_lane.await?,
            canvas_base_id,
            app_config,
            source,
            app_binding,
        )
        .await
    });
    let (send_frame, mut frames) = mpsc::channel::<VideoFrame>(1);
    let viewer = canvas_base.clone();
    let screen_peer = canvas_host.id();
    let screen_route = native.clone();
    let screen_view = tokio::spawn(async move {
        view_bound_online(
            &viewer,
            screen_peer,
            &screen_route,
            ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
                .with_limits(ReceiverLimits::new(540, 30).unwrap())
                .with_display_binding(),
            Vec::new,
            |frame| {
                let tx = send_frame.clone();
                async move {
                    tx.send(frame)
                        .await
                        .context("Fixture screen consumer closed")
                }
            },
            |_| ViewPriority::Foreground,
        )
        .await
    });
    app_router.await??;
    expect_screen(&mut frames, app_binding, 17).await?;
    println!("NATIVE_APP_SHARED_SCREEN_CANVAS_ADMITTED_PASS");

    // Both endpoint IDs were reached using only the selected relay origin,
    // no supplied direct addresses. After path admission, keep original
    // authenticated connections open and stop the actual owned relay child.
    relay.stop()?;
    ensure!(relay.0.try_wait()?.is_some(), "Relay child did not exit");
    println!("NATIVE_BOOTSTRAP_STOPPED");
    screen_command.send(GeneratedScreen::Shade(51))?;
    expect_screen(&mut frames, app_binding, 51).await?;
    let exchange = async {
        let (mut tx, mut rx) = out.open_bi().await?;
        for n in 0..20u8 {
            out_admission.check(&out)?;
            tx.write_all(&[n; 1024]).await?;
            let mut ack = [0; 1];
            rx.read_exact(&mut ack).await?;
            ensure!(ack == [n], "Post-stop ACK mismatch");
            session
                .send_with_budget(Event::Heartbeat, INTERACTIVE_BUDGET)
                .await?;
            canvas
                .send_with_budget(Event::Heartbeat, INTERACTIVE_BUDGET)
                .await?;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tx.finish()?;
        ensure!(rx.read_to_end(0).await?.is_empty(), "Unexpected response");
        Ok::<(), anyhow::Error>(())
    };
    let receive = async {
        let (mut tx, mut rx) = incoming.accept_bi().await?;
        for n in 0..20u8 {
            in_admission.check(&incoming)?;
            let mut data = [0; 1024];
            rx.read_exact(&mut data).await?;
            ensure!(data == [n; 1024], "Post-stop payload mismatch");
            tx.write_all(&[n]).await?;
        }
        ensure!(rx.read_to_end(0).await?.is_empty(), "Unexpected request");
        tx.finish()?;
        Ok::<(), anyhow::Error>(())
    };
    tokio::time::timeout(Duration::from_secs(20), async {
        tokio::try_join!(exchange, receive)
    })
    .await??;
    println!(
        "NATIVE_BOOTSTRAP_OUTAGE_PASS direct_selected_both_ends=true payload_bytes=20480 acknowledgments=20"
    );
    canvas
        .send_with_budget(Event::Deactivate, INTERACTIVE_BUDGET)
        .await?;
    canvas
        .send_with_budget(Event::End, INTERACTIVE_BUDGET)
        .await?;
    let canvas_count = tokio::time::timeout(Duration::from_secs(4), canvas_worker).await???;
    let canvas_records = tokio::time::timeout(Duration::from_secs(1), canvas_consumer).await???;
    ensure!(
        canvas_count == 24
            && canvas_records.len() == 24
            && canvas_records[0] == Event::Activate
            && canvas_records[1] == (Event::Move { x: 12345, y: 54321 })
            && canvas_records[2..22]
                .iter()
                .all(|event| *event == Event::Heartbeat)
            && canvas_records[22..] == [Event::Deactivate, Event::End],
        "Unexpected canvas fixture records"
    );
    // After the real relay is stopped and the canvas lane ended, the
    // original screen lane still delivers a new exact generated frame.
    screen_command.send(GeneratedScreen::Shade(83))?;
    expect_screen(&mut frames, app_binding, 83).await?;
    screen_command.send(GeneratedScreen::End)?;
    producer.await??;
    assert_eq!(screen_worker.await??.frames, 3);
    assert_eq!(screen_view.await??.frames, 3);
    println!("NATIVE_APP_SHARED_SCREEN_AFTER_CANVAS_END_AND_RELAY_STOP_PASS frames=3");
    canvas_base.close().await;
    canvas_host.close().await;
    println!(
        "NATIVE_CANVAS_BOOTSTRAP_OUTAGE_PASS records={canvas_count} post_outage_heartbeats=20"
    );
    // Endpoint shutdown is not a guarantee that the remote QUIC idle
    // connection receives a close frame. Test the existing production
    // interactive send deadline, not an invented raw-QUIC close deadline.
    b.close().await;
    assert!(in_admission.check(&incoming).is_err());
    let started = Instant::now();
    assert!(
        session
            .send_with_budget(Event::Heartbeat, INTERACTIVE_BUDGET)
            .await
            .is_err()
    );
    let elapsed = started.elapsed();
    assert!(!session.active());
    assert!(
        session
            .send_with_budget(Event::Activate, INTERACTIVE_BUDGET)
            .await
            .is_err()
    );
    let result = tokio::time::timeout(Duration::from_secs(4), input_worker).await??;
    assert!(result.is_err());
    let (count, releases) = tokio::time::timeout(Duration::from_secs(1), consumer).await???;
    assert_eq!(count, 23);
    assert_eq!(
        releases,
        vec![
            Event::Key { key, down: false },
            Event::Button {
                button: Button::Left,
                down: false
            },
        ]
    );
    println!(
        "NATIVE_ENDPOINT_LOSS_INPUT_FENCED_PASS input_records={count} owned_releases={} failure_ms={:.3} budget_ms={}",
        releases.len(),
        elapsed.as_secs_f64() * 1000.0,
        INTERACTIVE_BUDGET.as_millis()
    );
    out.close(2u32.into(), b"fixture raw lane cleanup");
    assert!(out_admission.check(&out).is_err());
    a.close().await;
    Ok(())
}
