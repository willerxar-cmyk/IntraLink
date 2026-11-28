//! Explicit generated-content native test of the production viewer
//! registration, authenticated v12 stream, decoder and local presentation.
//! No personal screen, OS input, user vault, WAN or external rendezvous.
use super::*;
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::VideoConfig,
    media::{MAX_DELTA_BYTES, encode_keyframe},
};
use intralink_transport::desktop::{
    Capture, CaptureRequest, bind_view_with_protocol, serve_view_with_protocol,
};
use intralink_vault::{Peer, Profile};
use tokio::{sync::mpsc, time::timeout};

#[test]
#[ignore = "requires a native local desktop; generated loopback media only"]
fn guided_registration_decodes_and_presents_two_pinned_sources() -> Result<()> {
    super::super::require_graphical_environment()?;
    crate::local::run_async(|| async {
        let mut window = open_window(false, None)?;
        let mut base = Profile::new(intralink_core::Role::Controller);
        let approved = base.public_id();
        let secret = base.secret_key();
        let endpoint = worker::register_viewer(&mut window, secret, None, true)
            .await?
            .context("Generated viewer registration canceled")?;
        let config = VideoConfig::new(540, 30, 75, 30)
            .context("Invalid fixture profile")?
            .with_mode(CodecMode::Compact);
        let mut fixtures = Vec::new();
        for (index, color) in [[23, 71, 149], [185, 29, 47]].into_iter().enumerate() {
            let host = Profile::new(intralink_core::Role::Host);
            let listener = bind_view_with_protocol(
                host.secret_key(),
                "127.0.0.1:0".parse()?,
                ViewProtocol::Bounded,
            )
            .await?;
            let address = listener
                .bound_sockets()
                .into_iter()
                .find(std::net::SocketAddr::is_ipv4)
                .context("Generated IPv4 listener unavailable")?;
            ensure!(
                address.ip().is_loopback(),
                "Expected loopback-only generated listener"
            );
            let name = format!("generated-client-{index}");
            let route = Route::new("127.0.0.1", address.port())?;
            base.add_peer(Peer::new(
                &name,
                host.public_id(),
                Direction::Outbound,
                Some(route.clone()),
            )?)?;
            let target = Target {
                name,
                identity: host.public_id(),
                route: Some(route),
                mode: ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded),
            };
            let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
            let host_endpoint = listener.clone();
            let serve = tokio::spawn(async move {
                serve_view_with_protocol(
                    &host_endpoint,
                    approved,
                    config,
                    source,
                    ViewProtocol::Bounded,
                )
                .await
            });
            let produce = tokio::spawn(async move {
                let request = requests
                    .recv()
                    .await
                    .context("Missing authenticated demand")?;
                let selected = request
                    .desktop_config
                    .context("Missing negotiated profile")?;
                ensure!(
                    selected.height() == 540 && selected.mode() == CodecMode::Compact,
                    "Unexpected profile"
                );
                let mut data = request.buffer;
                let rgb = color.repeat(selected.width() as usize * selected.height() as usize);
                ensure!(
                    encode_keyframe(selected, &rgb, &mut data, MAX_DELTA_BYTES)
                        .map_err(|e| anyhow!("{e:?}"))?,
                    "Generated keyframe encoding failed"
                );
                ensure!(
                    request
                        .reply
                        .send(Ok(Capture::AdaptiveFrame {
                            height: selected.height() as u16,
                            data
                        }))
                        .is_ok(),
                    "Generated request canceled"
                );
                let end = requests.recv().await.context("Missing terminal demand")?;
                ensure!(
                    end.reply.send(Ok(Capture::End)).is_ok(),
                    "Generated End canceled"
                );
                Ok::<(), anyhow::Error>(())
            });
            let session = start(
                &target,
                endpoint.clone(),
                if index == 0 {
                    ViewPriority::Foreground
                } else {
                    ViewPriority::Background
                },
            );
            fixtures.push((listener, session, serve, produce, color));
        }
        let result = timeout(Duration::from_secs(25), async {
            for (_, session, serve, produce, color) in &mut fixtures {
                let stats = (&mut session.task)
                    .await??
                    .context("Generated stream canceled")?;
                let served = serve.await??;
                produce.await??;
                ensure!(
                    stats == served && stats.frames == 1,
                    "Unexpected generated frame counts"
                );
                let image = session
                    .surface
                    .lock()
                    .map_err(|_| anyhow!("Surface poisoned"))?
                    .snapshot_after(0)
                    .context("Missing decoded frame")?;
                let expected =
                    (u32::from(color[0]) << 16) | (u32::from(color[1]) << 8) | u32::from(color[2]);
                ensure!(
                    image.sequence() == 1
                        && image.pixels().iter().all(|p| p & 0x00ff_ffff == expected),
                    "Generated pixels differ from approved source"
                );
                let (w, h) = image.dimensions();
                window
                    .update_with_buffer(image.pixels(), w, h)
                    .map_err(|e| anyhow!("{e}"))?;
                ensure!(window.is_open(), "Generated viewer closed");
            }
            Ok::<(), anyhow::Error>(())
        })
        .await;
        // All fixture endpoints belong to this test, not a user profile.
        for (listener, session, _, _, _) in &mut fixtures {
            if !session.task.is_finished() {
                session.stop();
            }
            listener.close().await;
        }
        endpoint.close().await;
        result.context("Generated viewer deadline")??;
        println!("GUIDED_VIEWER_NATIVE_PASS sources=2 frames=2 exact_pixels=true cleanup=true");
        Ok(())
    })
}
