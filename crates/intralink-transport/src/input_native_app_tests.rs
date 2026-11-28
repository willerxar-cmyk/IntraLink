//! Real shared-endpoint QUIC tests: no OS capture or input injection.
use super::*;
use crate::{
    desktop::{
        Capture, CaptureRequest, VideoFrame, ViewMode, serve_bound_connection as serve_screen,
        view_with_observations,
    },
    online::{NativeAppScopes, RelayRoute, dispatch_native_app},
};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::VIEW_ALPN,
    media::{MAX_DELTA_BYTES, apply_keyframe, encode_keyframe},
    profile_limits::ReceiverLimits,
};
use iroh::{RelayMode, endpoint::presets};
use tokio::task::JoinHandle;

const WAIT: Duration = Duration::from_secs(15);

async fn endpoints(scopes: NativeAppScopes) -> Result<(Endpoint, Endpoint, SocketAddr)> {
    let host = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_relay_transports()
        .clear_address_lookup()
        .clear_ip_transports()
        .secret_key(SecretKey::generate())
        .alpns(scopes.alpns())
        .bind_addr("127.0.0.1:0")?
        .bind()
        .await?;
    let base = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
    let address = host.bound_sockets()[0];
    Ok((host, base, address))
}

pub(crate) async fn frame(
    requests: &mut mpsc::Receiver<CaptureRequest>,
    frames: &mut mpsc::Receiver<VideoFrame>,
    binding: DisplayBinding,
    sequence: usize,
    shade: u8,
) -> Result<()> {
    let req = timeout(WAIT, requests.recv())
        .await?
        .context("Missing screen demand")?;
    let config = req.desktop_config.context("Missing negotiated config")?;
    let rgb = vec![shade; config.width() as usize * config.height() as usize * 3];
    let mut data = req.buffer;
    ensure!(
        encode_keyframe(config, &rgb, &mut data, MAX_DELTA_BYTES)
            .map_err(|error| anyhow::anyhow!("{error:?}"))?,
        "Generated keyframe budget"
    );
    ensure!(
        req.reply
            .send(Ok(Capture::AdaptiveFrame {
                height: config.height() as u16,
                data,
            }))
            .is_ok(),
        "Screen demand canceled"
    );
    let got = timeout(WAIT, frames.recv())
        .await?
        .context("Missing screen frame")?;
    assert_eq!(got.binding, Some(binding));
    assert_eq!(got.sequence, sequence);
    let mut pixels = Vec::new();
    apply_keyframe(got.config, &got.payload, &mut pixels)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    let expected = u32::from(shade) * 0x010101;
    assert_eq!(pixels.len(), 960 * 540);
    assert!(pixels.iter().all(|pixel| *pixel == expected));
    Ok(())
}

pub(crate) async fn end_screen(requests: &mut mpsc::Receiver<CaptureRequest>) -> Result<()> {
    let req = timeout(WAIT, requests.recv())
        .await?
        .context("Missing screen end demand")?;
    ensure!(
        req.reply.send(Ok(Capture::End)).is_ok(),
        "Screen end canceled"
    );
    Ok(())
}

fn consume(mut deliveries: mpsc::Receiver<Delivery>) -> JoinHandle<Result<Vec<Event>>> {
    tokio::spawn(async move {
        let mut state = State::default();
        let mut events = Vec::new();
        while let Some(delivery) = deliveries.recv().await {
            state.commit(delivery.record)?;
            events.push(delivery.record.event);
            ensure!(
                delivery.accepted.send(Ok(())).is_ok(),
                "Canvas ACK canceled"
            );
        }
        assert!(!state.active() && state.releases().is_empty());
        Ok(events)
    })
}

#[test]
fn native_app_scope_registration_never_includes_physical_input() -> Result<()> {
    assert!(NativeAppScopes::default().alpns().is_empty());
    assert_eq!(
        NativeAppScopes {
            screen: true,
            canvas: false
        }
        .alpns(),
        vec![VIEW_ALPN.to_vec()]
    );
    assert_eq!(
        NativeAppScopes {
            screen: false,
            canvas: true
        }
        .alpns(),
        vec![CANVAS_ALPN.to_vec()]
    );
    assert_eq!(
        NativeAppScopes {
            screen: true,
            canvas: true
        }
        .alpns(),
        vec![VIEW_ALPN.to_vec(), CANVAS_ALPN.to_vec()]
    );
    Ok(())
}

#[tokio::test]
async fn native_app_rejects_relay_only_before_registration() -> Result<()> {
    let relay: RelayRoute = "https://rendezvous.example".parse()?;
    assert!(
        relay
            .bind_native_app(
                SecretKey::generate(),
                NativeAppScopes {
                    screen: true,
                    canvas: true
                }
            )
            .await
            .is_err()
    );
    Ok(())
}

async fn shared_app_session(canvas_first: bool) -> Result<()> {
    let scopes = NativeAppScopes {
        screen: true,
        canvas: true,
    };
    let (host, base, address) = endpoints(scopes).await?;
    let (mut lanes, routing) = dispatch_native_app(host.clone(), base.id(), scopes);
    let router = tokio::spawn(routing);
    let target = EndpointAddr::new(host.id()).with_ip_addr(address);
    // No physical input/3 or diagnostic can negotiate with this registration.
    let forbidden = base.connect(target.clone(), display_binding::INPUT_ALPN);
    assert!(!matches!(
        timeout(Duration::from_secs(2), forbidden).await,
        Ok(Ok(_))
    ));
    let approved = base.id();
    let config = VideoConfig::new(540, 30, 75, 60)
        .context("Fixture config")?
        .with_mode(CodecMode::Compact);
    let binding = DisplayBinding::new(
        [7; 32],
        0,
        Display {
            width: 1080,
            height: 2400,
            scale: 250,
            rotation: 0,
        },
    )
    .context("Fixture display")?;
    let (source, mut requests) = mpsc::channel(1);
    let screen_lane = lanes.screen.take().context("Screen scope missing")?;
    let screen = tokio::spawn(async move {
        serve_screen(screen_lane.await?, approved, config, source, binding).await
    });
    let (send_frame, mut frames) = mpsc::channel(1);
    let controller = base.clone();
    let expected = host.id();
    let view = tokio::spawn(async move {
        view_with_observations(
            &controller,
            expected,
            &[address],
            ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
                .with_limits(ReceiverLimits::new(540, 30).unwrap())
                .with_display_binding(),
            Vec::new,
            |frame| {
                let tx = send_frame.clone();
                async move { tx.send(frame).await.context("Frame consumer closed") }
            },
            |_| ViewPriority::Foreground,
        )
        .await
    });
    let (sink, deliveries) = mpsc::channel(1);
    let canvas_lane = lanes.canvas.take().context("Canvas scope missing")?;
    let canvas = tokio::spawn(async move {
        serve_native_canvas_connection(canvas_lane.await?, approved, sink).await
    });
    let consumer = consume(deliveries);
    let mut input =
        InputConnection::connect_target(&base, host.id(), target, Version::Canvas, true).await?;
    assert!(input.binding().is_none() && input.display().is_none());
    router.await??;
    input.send(Event::Activate).await?;
    let first = Event::Move { x: 1200, y: 3400 };
    let second = Event::Move { x: 65000, y: 500 };
    input.send(first).await?;
    frame(&mut requests, &mut frames, binding, 1, 17).await?;
    if canvas_first {
        input.send(Event::Deactivate).await?;
        input.send(Event::End).await?;
        drop(input);
        assert_eq!(canvas.await??, 4);
        assert_eq!(
            consumer.await??,
            vec![Event::Activate, first, Event::Deactivate, Event::End]
        );
        frame(&mut requests, &mut frames, binding, 2, 83).await?;
        end_screen(&mut requests).await?;
        assert_eq!(screen.await??.frames, 2);
        assert_eq!(view.await??.frames, 2);
    } else {
        end_screen(&mut requests).await?;
        assert_eq!(screen.await??.frames, 1);
        assert_eq!(view.await??.frames, 1);
        assert!(input.active());
        input.send(second).await?;
        input.send(Event::Deactivate).await?;
        input.send(Event::End).await?;
        drop(input);
        assert_eq!(canvas.await??, 5);
        assert_eq!(
            consumer.await??,
            vec![
                Event::Activate,
                first,
                second,
                Event::Deactivate,
                Event::End
            ]
        );
    }
    host.close().await;
    base.close().await;
    Ok(())
}

#[tokio::test]
async fn native_app_same_endpoint_canvas_stop_preserves_screen() -> Result<()> {
    timeout(Duration::from_secs(40), shared_app_session(true)).await??;
    Ok(())
}

#[tokio::test]
async fn native_app_same_endpoint_screen_stop_preserves_canvas() -> Result<()> {
    timeout(Duration::from_secs(40), shared_app_session(false)).await??;
    Ok(())
}

#[tokio::test]
async fn native_app_last_attempt_does_not_abort_consumed_sibling() -> Result<()> {
    let scopes = NativeAppScopes {
        screen: true,
        canvas: true,
    };
    let (host, base, address) = endpoints(scopes).await?;
    let target = EndpointAddr::new(host.id()).with_ip_addr(address);
    let (mut lanes, routing) = dispatch_native_app(host.clone(), base.id(), scopes);
    let router = tokio::spawn(routing);
    let other = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
    for _ in 0..7 {
        let rejected = timeout(WAIT, other.connect(target.clone(), CANVAS_ALPN)).await??;
        timeout(WAIT, rejected.closed()).await?;
    }
    let (sink, deliveries) = mpsc::channel(1);
    let approved = base.id();
    let canvas_lane = lanes.canvas.take().context("Missing canvas scope")?;
    let worker = tokio::spawn(async move {
        serve_native_canvas_connection(canvas_lane.await?, approved, sink).await
    });
    let consumer = consume(deliveries);
    let mut session =
        InputConnection::connect_target(&base, host.id(), target, Version::Canvas, true).await?;
    assert!(
        lanes
            .screen
            .take()
            .context("Missing pending screen scope")?
            .await
            .is_err()
    );
    router.await??;
    session.send(Event::End).await?;
    assert_eq!(worker.await??, 1);
    assert_eq!(consumer.await??, vec![Event::End]);
    host.close().await;
    base.close().await;
    other.close().await;
    Ok(())
}
