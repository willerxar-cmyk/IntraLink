//! Pinned QUIC bound display transport. Generated data only; no native IO.
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::{self, BINDING_BYTES, DisplayBinding, same_session},
    display_geometry::Display,
    input::Event,
    media::{MAX_DELTA_BYTES, encode_keyframe},
};
use intralink_transport::{
    bind_workspace_controller,
    desktop::{
        Capture, CaptureRequest, ViewMode, bind_bound_view, serve_bound_view,
        view_with_observations,
    },
    input::{Delivery, InputConnection, bind_input_bound, serve_input_bound},
};
use iroh::{Endpoint, EndpointAddr, SecretKey};
use std::{net::SocketAddr, time::Duration};
use tokio::{sync::mpsc, time::timeout};

fn address(e: &Endpoint) -> Result<SocketAddr> {
    e.bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing generated IPv4 socket")
}
fn binding(n: u8, monitor: u32) -> DisplayBinding {
    DisplayBinding::new(
        [n; 32],
        monitor,
        Display {
            width: 3840,
            height: 2160,
            scale: 175,
            rotation: 0,
        },
    )
    .unwrap()
}
fn mode() -> ViewMode {
    ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding()
}

async fn scenario(other: DisplayBinding, expected_match: bool) -> Result<()> {
    let secret = SecretKey::generate();
    let screen = bind_bound_view(secret.clone(), "127.0.0.1:0".parse()?).await?;
    let input = bind_input_bound(secret, "127.0.0.1:0".parse()?).await?;
    assert_eq!(screen.id(), input.id());
    let secret = SecretKey::generate();
    let base = bind_workspace_controller(secret.clone()).await?;
    let base2 = bind_workspace_controller(secret).await?;
    let sa = address(&screen)?;
    let ia = address(&input)?;
    assert_ne!(sa.port(), ia.port());
    let approved = base.id();
    let expected = screen.id();
    let a = binding(1, 42);
    let config = VideoConfig::new(540, 30, 75, 30)
        .context("Invalid fixture profile")?
        .with_mode(CodecMode::Compact);
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let host = screen.clone();
    let video =
        tokio::spawn(async move { serve_bound_view(&host, approved, config, source, a).await });
    let (frames, mut received) = mpsc::channel(1);
    let controller = base.clone();
    let view = tokio::spawn(async move {
        view_with_observations(
            &controller,
            expected,
            &[sa],
            mode(),
            Vec::new,
            |frame| {
                let frames = frames.clone();
                async move {
                    frames
                        .send(frame)
                        .await
                        .context("Fixture frame receiver closed")
                }
            },
            |_| ViewPriority::Foreground,
        )
        .await
    });
    let (sink, mut deliveries) = mpsc::channel::<Delivery>(1);
    let host = input.clone();
    let control =
        tokio::spawn(async move { serve_input_bound(&host, approved, 30, sink, other).await });
    let consumer = tokio::spawn(async move {
        let mut events = Vec::new();
        while let Some(d) = deliveries.recv().await {
            events.push(d.record.event);
            ensure!(d.accepted.send(Ok(())).is_ok(), "Fixture ACK canceled");
        }
        Ok::<_, anyhow::Error>(events)
    });
    let mut connection = InputConnection::connect_bound(&base2, expected, &[ia]).await?;
    assert_eq!(connection.binding(), Some(other));
    assert_eq!(connection.display(), Some(other.display()));
    assert!(!connection.active());
    let request = requests
        .recv()
        .await
        .context("No authenticated capture demand")?;
    let selected = request
        .desktop_config
        .context("Missing negotiated profile")?;
    let mut data = request.buffer;
    let rgb = [1, 2, 3].repeat(selected.width() as usize * selected.height() as usize);
    assert!(
        encode_keyframe(selected, &rgb, &mut data, MAX_DELTA_BYTES)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?
    );
    ensure!(
        request
            .reply
            .send(Ok(Capture::AdaptiveFrame {
                height: selected.height() as u16,
                data
            }))
            .is_ok(),
        "Frame canceled"
    );
    let frame = received.recv().await.context("No decoded wire frame")?;
    assert_eq!(frame.binding, Some(a));
    assert_eq!(
        same_session(frame.binding, connection.binding()),
        expected_match
    );
    // This models the BASE policy: a mismatch does not authorize direct
    // visual input. Input-only authorization is independently available.
    if expected_match {
        connection.send(Event::Activate).await?;
        connection.send(Event::Move { x: 100, y: 200 }).await?;
        connection.send(Event::Deactivate).await?;
    }
    connection.send(Event::End).await?;
    drop(connection);
    assert_eq!(control.await??, if expected_match { 4 } else { 1 });
    assert_eq!(
        consumer.await??,
        if expected_match {
            vec![
                Event::Activate,
                Event::Move { x: 100, y: 200 },
                Event::Deactivate,
                Event::End,
            ]
        } else {
            vec![Event::End]
        }
    );
    input.close().await;
    base2.close().await;
    let request = requests
        .recv()
        .await
        .context("Missing independent screen end")?;
    ensure!(
        request.reply.send(Ok(Capture::End)).is_ok(),
        "Screen end canceled"
    );
    assert_eq!(video.await??.frames, 1);
    assert_eq!(view.await??.frames, 1);
    screen.close().await;
    base.close().await;
    Ok(())
}

#[tokio::test]
async fn bound_channels_match_only_one_approval_and_monitor() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        scenario(binding(1, 42), true).await?;
        scenario(binding(2, 42), false).await?;
        scenario(binding(1, 43), false).await?;
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}

#[tokio::test]
async fn wrong_input_binding_echo_never_reaches_sink() -> Result<()> {
    let host = bind_input_bound(SecretKey::generate(), "127.0.0.1:0".parse()?).await?;
    let base = bind_workspace_controller(SecretKey::generate()).await?;
    let addr = address(&host)?;
    let (sink, mut deliveries) = mpsc::channel(1);
    let listener = host.clone();
    let approved = base.id();
    let serving = tokio::spawn(async move {
        serve_input_bound(&listener, approved, 30, sink, binding(1, 42)).await
    });
    let conn = base
        .connect(
            EndpointAddr::new(host.id()).with_ip_addr(addr),
            display_binding::INPUT_ALPN,
        )
        .await?;
    let (mut tx, mut rx) = conn.open_bi().await?;
    tx.write_all(display_binding::INPUT_HELLO).await?;
    let mut ready = [0; 8];
    rx.read_exact(&mut ready).await?;
    assert_eq!(&ready, display_binding::INPUT_READY);
    let mut duration = [0; 2];
    rx.read_exact(&mut duration).await?;
    let mut bytes = [0; BINDING_BYTES];
    rx.read_exact(&mut bytes).await?;
    assert_eq!(DisplayBinding::decode(&bytes), Some(binding(1, 42)));
    tx.write_all(&binding(2, 42).encode()).await?;
    assert!(timeout(Duration::from_secs(5), serving).await??.is_err());
    assert!(deliveries.recv().await.is_none());
    host.close().await;
    base.close().await;
    Ok(())
}

#[tokio::test]
async fn old_alpn_cannot_negotiate_bound_channels() -> Result<()> {
    let host = bind_input_bound(SecretKey::generate(), "127.0.0.1:0".parse()?).await?;
    let base = bind_workspace_controller(SecretKey::generate()).await?;
    let address = address(&host)?;
    // Drive accept so unsupported ALPN fails instead of waiting for a
    // listener. The bound service also explicitly validates its ALPN.
    let (sink, _rx) = mpsc::channel(1);
    let listener = host.clone();
    let approved = base.id();
    let serving = tokio::spawn(async move {
        serve_input_bound(&listener, approved, 10, sink, binding(1, 42)).await
    });
    assert!(
        timeout(
            Duration::from_secs(8),
            InputConnection::connect_geometry(&base, host.id(), &[address])
        )
        .await?
        .is_err()
    );
    serving.abort();
    let _ = serving.await;
    host.close().await;
    base.close().await;
    Ok(())
}
