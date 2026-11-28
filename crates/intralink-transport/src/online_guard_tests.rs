//! Real pinned QUIC with a deterministic admission-loss injection at a
//! precise application boundary. No OS input, capture or network changes.
use super::*;
use crate::{
    desktop::{
        Capture, CaptureRequest, ViewMode, serve_bound_connection as serve_screen,
        view_with_observations,
    },
    input::{Delivery, InputConnection, serve_bound_connection as serve_input},
};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::DisplayBinding,
    display_geometry::Display,
    input::{Button, Event, Key, State},
};
use std::net::SocketAddr;
use tokio::sync::mpsc;

fn binding() -> DisplayBinding {
    DisplayBinding::new(
        [1; 32],
        42,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .unwrap()
}
async fn endpoints(scopes: Scopes) -> Result<(Endpoint, Endpoint, SocketAddr)> {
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

#[tokio::test]
async fn admission_loss_during_input_acceptance_blocks_ack_and_preserves_sibling() -> Result<()> {
    let scopes = Scopes {
        screen: true,
        input: true,
    };
    let (host, base, addr) = endpoints(scopes).await?;
    let (mut receivers, routing) = dispatch_with_policy(host.clone(), base.id(), scopes, true);
    let router = tokio::spawn(routing);
    let input_rx = receivers.input.take().context("Missing input scope")?;
    let screen_rx = receivers.screen.take().context("Missing screen scope")?;
    let (sink, mut deliveries) = mpsc::channel::<Delivery>(1);
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let key = Key::new(4).unwrap();
    let (done, mut input_failed) = oneshot::channel();
    let input_client = async {
        let mut session = InputConnection::connect_bound(&base, host.id(), &[addr]).await?;
        session.send(Event::Activate).await?;
        session.send(Event::Key { key, down: true }).await?;
        assert!(
            session
                .send(Event::Button {
                    button: Button::Left,
                    down: true
                })
                .await
                .is_err()
        );
        assert!(!session.active());
        assert!(session.send(Event::Heartbeat).await.is_err());
        assert!(session.send(Event::Activate).await.is_err());
        let _ = done.send(());
        Ok::<(), anyhow::Error>(())
    };
    let input_host = async {
        let routed = input_rx.await?;
        let admission = routed
            .admission
            .clone()
            .context("Native input admission missing")?;
        let worker = serve_input(routed, base.id(), 30, sink, binding());
        let consumer = async {
            let mut state = State::default();
            for event in [
                Event::Activate,
                Event::Key { key, down: true },
                Event::Button {
                    button: Button::Left,
                    down: true,
                },
            ] {
                let delivery = deliveries.recv().await.context("Missing input delivery")?;
                assert_eq!(delivery.record.event, event);
                state.commit(delivery.record)?;
                if matches!(event, Event::Button { .. }) {
                    // Inject observer invalidation after the local sink applied
                    // the event but before its acceptance becomes a wire ACK.
                    admission.invalidate();
                }
                ensure!(
                    delivery.accepted.send(Ok(())).is_ok(),
                    "Acceptance was dropped early"
                );
            }
            assert!(deliveries.recv().await.is_none());
            assert_eq!(
                state.releases(),
                vec![
                    Event::Key { key, down: false },
                    Event::Button {
                        button: Button::Left,
                        down: false
                    },
                ]
            );
            Ok::<(), anyhow::Error>(())
        };
        let (result, consumed) = tokio::join!(worker, consumer);
        consumed?;
        assert!(result.is_err());
        Ok::<(), anyhow::Error>(())
    };
    let screen_host = async {
        let routed = screen_rx.await?;
        let config = VideoConfig::new(540, 30, 75, 30)
            .unwrap()
            .with_mode(CodecMode::Compact);
        assert!(routed.admission.is_some());
        let worker = serve_screen(routed, base.id(), config, source, binding());
        let producer = async {
            let req = requests
                .recv()
                .await
                .context("Missing sibling capture request")?;
            (&mut input_failed).await?;
            ensure!(
                req.reply.send(Ok(Capture::End)).is_ok(),
                "Sibling capture was canceled"
            );
            Ok::<(), anyhow::Error>(())
        };
        let (stats, ()) = tokio::try_join!(worker, producer)?;
        assert_eq!(stats.frames, 0);
        Ok::<(), anyhow::Error>(())
    };
    let screen_client = async {
        let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding();
        let stats = view_with_observations(
            &base,
            host.id(),
            &[addr],
            mode,
            Vec::new,
            |_| std::future::ready(Err(anyhow::anyhow!("Unexpected media"))),
            |_| ViewPriority::Foreground,
        )
        .await?;
        assert_eq!(stats.frames, 0);
        Ok::<(), anyhow::Error>(())
    };
    timeout(Duration::from_secs(20), async {
        tokio::try_join!(input_client, input_host, screen_host, screen_client)
    })
    .await??;
    router.await??;
    base.close().await;
    host.close().await;
    Ok(())
}

#[tokio::test]
async fn admission_loss_after_capture_prevents_frame_publication() -> Result<()> {
    use intralink_core::media::{MAX_DELTA_BYTES, encode_keyframe};
    let scopes = Scopes {
        screen: true,
        input: false,
    };
    let (host, base, addr) = endpoints(scopes).await?;
    let (mut receivers, routing) = dispatch_with_policy(host.clone(), base.id(), scopes, true);
    let router = tokio::spawn(routing);
    let screen_rx = receivers.screen.take().context("Missing screen scope")?;
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let worker = async {
        let routed = screen_rx.await?;
        let admission = routed
            .admission
            .clone()
            .context("Missing native admission")?;
        let config = VideoConfig::new(540, 30, 75, 30)
            .unwrap()
            .with_mode(CodecMode::Compact);
        let serve = serve_screen(routed, base.id(), config, source, binding());
        let producer = async {
            let request = requests.recv().await.context("Missing capture request")?;
            let config = request.desktop_config.context("Missing desktop config")?;
            let rgb =
                vec![17; usize::try_from(config.width())? * usize::try_from(config.height())? * 3];
            let mut encoded = request.buffer;
            ensure!(
                encode_keyframe(config, &rgb, &mut encoded, MAX_DELTA_BYTES)
                    .map_err(|error| anyhow::anyhow!("Fixture encoder: {error:?}"))?,
                "Failed to generate fixture keyframe"
            );
            admission.invalidate();
            ensure!(
                request.reply.send(Ok(Capture::Frame(encoded))).is_ok(),
                "Capture response canceled early"
            );
            Ok::<(), anyhow::Error>(())
        };
        let (served, produced) = tokio::join!(serve, producer);
        produced?;
        let error = served.expect_err("Revoked screen published a capture");
        assert!(
            error.to_string().contains("Native direct admission lost"),
            "{error:#}"
        );
        Ok::<(), anyhow::Error>(())
    };
    let client = async {
        let mut frames = 0;
        let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding();
        let result = view_with_observations(
            &base,
            host.id(),
            &[addr],
            mode,
            Vec::new,
            |_| {
                frames += 1;
                std::future::ready(Ok(()))
            },
            |_| ViewPriority::Foreground,
        )
        .await;
        assert!(result.is_err());
        assert_eq!(frames, 0);
        Ok::<(), anyhow::Error>(())
    };
    timeout(Duration::from_secs(20), async {
        tokio::try_join!(worker, client)
    })
    .await??;
    router.await??;
    base.close().await;
    host.close().await;
    Ok(())
}
