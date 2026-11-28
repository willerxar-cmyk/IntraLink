//! Foreground screen-only transport. Native mode uses the same v13 binding
//! and direct-path policy as desktop; app-canvas input is a different scope.
use anyhow::{Context, Result, ensure};
use intralink_core::{
    desktop::{CodecMode, VideoConfig},
    display_binding::DisplayBinding,
    display_geometry::Display,
};
use intralink_transport::online::RelayRoute;
use intralink_vault::{Direction, Profile};
use iroh::{EndpointId, SecretKey};
use serde::Deserialize;
use std::net::SocketAddr;

use super::private_address;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalDisplay {
    monitor: u32,
    width: u16,
    height: u16,
    scale: u16,
    rotation: u16,
}

impl LocalDisplay {
    fn binding(&self) -> Result<DisplayBinding> {
        // The Android UI only approves the measured default full display.
        // A fresh public nonce is never persisted or reused for app input.
        ensure!(
            self.monitor == 0,
            "Native screen requires the default Android display"
        );
        DisplayBinding::new(
            *SecretKey::generate().public().as_bytes(),
            self.monitor,
            Display {
                width: self.width,
                height: self.height,
                scale: self.scale,
                rotation: self.rotation,
            },
        )
        .context("Invalid approved Android display geometry")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScreenRequest {
    name: String,
    peer_id: String,
    host: Option<String>,
    port: Option<u16>,
    online_relay: Option<String>,
    display: Option<LocalDisplay>,
    height: u16,
    fps: u32,
    #[serde(default = "preview_seconds")]
    seconds: u64,
}

const fn preview_seconds() -> u64 {
    15
}

pub(super) enum Route {
    Lan(SocketAddr),
    Native {
        origin: RelayRoute,
        binding: DisplayBinding,
    },
}

pub(super) struct Approved {
    pub peer: EndpointId,
    pub config: VideoConfig,
    pub route: Route,
}

pub(super) fn approve(profile: &Profile, request: ScreenRequest) -> Result<Approved> {
    ensure!(profile.role().can_receive(), "CLIENT role required");
    let peer = profile
        .peer(&request.name, Direction::Inbound)?
        .identity()?;
    ensure!(
        request.peer_id == peer.to_string(),
        "Approved identity changed"
    );
    ensure!(
        matches!(request.seconds, 15 | 90),
        "Unsupported local sharing duration"
    );
    let config = VideoConfig::new(request.height, request.fps, 75, request.seconds)
        .context("Invalid local screen limits")?
        .with_mode(CodecMode::Compact);
    let route = match (
        request.online_relay,
        request.display,
        request.host,
        request.port,
    ) {
        (None, None, Some(host), Some(port)) => Route::Lan(private_address(&host, port)?),
        (Some(origin), Some(display), None, None) => {
            let origin: RelayRoute = origin.parse()?;
            Route::Native {
                origin: origin.native_peer(),
                binding: display.binding()?,
            }
        }
        _ => anyhow::bail!(
            "Choose an approved private LAN address or native HTTPS origin and measured display"
        ),
    };
    Ok(Approved {
        peer,
        config,
        route,
    })
}

#[cfg(any(target_os = "android", all(test, feature = "lan-fixture")))]
async fn serve_approved(
    approved: &Approved,
    endpoint: &iroh::Endpoint,
    source: tokio::sync::mpsc::Sender<intralink_transport::desktop::CaptureRequest>,
) -> Result<intralink_transport::desktop::Stats> {
    use intralink_core::adaptive::ViewProtocol;
    use intralink_transport::{
        desktop::{serve_bound_connection, serve_view_with_protocol},
        online::{NativeAppScopes, dispatch_native_app},
    };
    match &approved.route {
        Route::Lan(_) => {
            serve_view_with_protocol(
                endpoint,
                approved.peer,
                approved.config,
                source,
                ViewProtocol::Bounded,
            )
            .await
        }
        Route::Native { binding, .. } => {
            let scopes = NativeAppScopes {
                screen: true,
                canvas: false,
            };
            let (mut lanes, routing) = dispatch_native_app(endpoint.clone(), approved.peer, scopes);
            ensure!(lanes.canvas.is_none(), "Unexpected canvas scope");
            let screen = lanes.screen.take().context("Missing screen scope")?;
            let ((), stats) = tokio::try_join!(routing, async {
                serve_bound_connection(
                    screen.await?,
                    approved.peer,
                    approved.config,
                    source,
                    *binding,
                )
                .await
            })?;
            Ok(stats)
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) fn run_screen(
    mut lease: super::Lease<'_>,
    path: &std::path::Path,
    password: zeroize::Zeroizing<Vec<u8>>,
    request: ScreenRequest,
    mut capture: impl FnMut(
        VideoConfig,
        intralink_core::quality::ReceiptPressure,
        Vec<u8>,
    ) -> Result<intralink_transport::desktop::Capture>,
) -> Result<(Profile, u64, intralink_transport::desktop::Stats)> {
    use super::canceled;
    use intralink_core::adaptive::ViewProtocol;
    use intralink_transport::{
        desktop::{Capture, CaptureRequest, bind_view_with_protocol},
        online::NativeAppScopes,
    };
    use intralink_vault::Vault;
    use std::time::{Duration, Instant};
    use tokio::{sync::mpsc, time::timeout};

    ensure!(!*lease.stop.borrow(), "Screen approval canceled");
    let vault = Vault::lock(path)?;
    let profile = vault.load(&password)?;
    drop(password);
    let approved = approve(&profile, request)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let started = Instant::now();
    let stats = runtime.block_on(async {
        let scopes = NativeAppScopes { screen: true, canvas: false };
        let native = matches!(approved.route, Route::Native { .. });
        let bind_wait = Duration::from_secs(if native {25} else {10});
        let endpoint = tokio::select! {
            biased;
            _ = canceled(&mut lease.stop) => anyhow::bail!("Screen approval canceled"),
            result = timeout(bind_wait, async {
                match &approved.route {
                    Route::Lan(address) => bind_view_with_protocol(profile.secret_key(), *address, ViewProtocol::Bounded).await,
                    Route::Native { origin, .. } => origin.bind_native_app(profile.secret_key(), scopes).await,
                }
            }) => result.context("Screen endpoint bind deadline")??,
        };
        let (tx, mut rx) = mpsc::channel::<CaptureRequest>(1);
        let mut stop = lease.stop.clone();
        // The JNI owner keeps sole ownership of the local capture adapter.
        // No frame is acquired before a verified, locally approved demand.
        let source = async {
            while let Some(mut req) = rx.recv().await {
                ensure!(!*stop.borrow(), "Screen approval canceled");
                req.begin_capture()?;
                let chosen = req.desktop_config.context("Missing approved screen configuration")?;
                let result = capture(chosen, req.receipt_pressure, req.buffer);
                ensure!(!*stop.borrow_and_update(), "Screen approval canceled");
                let end = matches!(&result, Ok(Capture::End));
                let failed = result.is_err();
                ensure!(req.reply.send(result).is_ok(), "Screen demand canceled");
                ensure!(!failed, "Local screen source failed");
                if end { break; }
            }
            Ok::<(), anyhow::Error>(())
        };
        let session_seconds = approved.config.seconds() + if native {150} else {20};
        let serve = serve_approved(&approved, &endpoint, tx);
        let result = tokio::select! {
            biased;
            _ = canceled(&mut lease.stop) => Err(anyhow::anyhow!("Screen approval canceled")),
            result = timeout(Duration::from_secs(session_seconds), async {
                tokio::try_join!(serve, source).map(|(stats, ())| stats)
            }) => result.context("Screen session deadline").and_then(|result| result),
        };
        endpoint.close().await;
        result
    })?;
    Ok((
        profile,
        started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
        stats,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::Role;
    use intralink_vault::Peer;
    use serde_json::json;

    #[test]
    fn native_screen_requires_explicit_route_identity_and_current_display() -> Result<()> {
        let mut client = Profile::new(Role::Host);
        let base = Profile::new(Role::Controller);
        client.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let good = json!({
            "name":"base","peer_id":base.public_id().to_string(),
            "online_relay":"https://rendezvous.example",
            "display":{"monitor":0,"width":1080,"height":2400,"scale":250,"rotation":0},
            "height":1080,"fps":60
        });
        let approved = approve(&client, serde_json::from_value(good.clone())?)?;
        assert_eq!(approved.peer, base.public_id());
        assert_eq!(approved.config.seconds(), 15);
        let Route::Native { origin, binding } = approved.route else {
            panic!("Native route required")
        };
        assert!(origin.is_native());
        assert_eq!(binding.display().height, 2400);
        let second = approve(&client, serde_json::from_value(good.clone())?)?;
        let Route::Native { binding: fresh, .. } = second.route else {
            panic!("Native route required")
        };
        assert_ne!(binding, fresh);
        for (key, value) in [
            ("host", json!("192.168.1.2")),
            ("port", json!(45100)),
            ("online_relay", json!("http://rendezvous.example")),
            ("display", json!(null)),
            ("peer_id", json!(client.public_id().to_string())),
            ("seconds", json!(91)),
            ("height", json!(541)),
            ("fps", json!(61)),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(
                approve(&client, serde_json::from_value(bad)?).is_err(),
                "{key}"
            );
        }
        for (key, value) in [
            ("monitor", json!(1)),
            ("width", json!(0)),
            ("scale", json!(0)),
            ("rotation", json!(45)),
        ] {
            let mut bad = good.clone();
            bad["display"][key] = value;
            assert!(
                approve(&client, serde_json::from_value(bad)?).is_err(),
                "{key}"
            );
        }
        let mut legacy = good;
        legacy.as_object_mut().unwrap().remove("online_relay");
        legacy.as_object_mut().unwrap().remove("display");
        legacy["host"] = json!("192.168.1.2");
        legacy["port"] = json!(45100);
        let approved = approve(&client, serde_json::from_value(legacy)?)?;
        assert!(matches!(approved.route, Route::Lan(address) if address.port()==45100));
        Ok(())
    }
    #[cfg(feature = "lan-fixture")]
    #[tokio::test]
    async fn approved_native_screen_worker_delivers_exact_pixels_without_input() -> Result<()> {
        use intralink_core::{
            adaptive::ViewProtocol,
            desktop::ViewPriority,
            display_binding::INPUT_ALPN,
            media::{MAX_DELTA_BYTES, apply_keyframe, encode_keyframe},
            profile_limits::ReceiverLimits,
        };
        use intralink_transport::{
            desktop::{Capture, CaptureRequest, ViewMode, view_with_observations},
            online::{Scopes, bind_fixture_lan},
        };
        use std::time::Duration;
        use tokio::{sync::mpsc, time::timeout};
        let mut client = Profile::new(Role::Host);
        let base = Profile::new(Role::Controller);
        client.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let approved = approve(
            &client,
            serde_json::from_value(json!({
                "name":"base","peer_id":base.public_id().to_string(),
                "online_relay":"https://rendezvous.example",
                "display":{"monitor":0,"width":1080,"height":2400,"scale":250,"rotation":0},
                "height":540,"fps":30
            }))?,
        )?;
        let Route::Native { binding, .. } = approved.route else {
            panic!("Native route required")
        };
        // Real private pinned QUIC, with the exact Android screen worker and
        // native path admission. Relay-origin discovery is tested separately.
        let host = bind_fixture_lan(
            client.secret_key(),
            "127.0.0.1:0".parse()?,
            Scopes {
                screen: true,
                input: false,
            },
        )
        .await?;
        let controller =
            intralink_transport::bind(base.secret_key(), "127.0.0.1:0".parse()?, false).await?;
        let address = host.bound_sockets()[0];
        let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
        let producer = async {
            let request = requests
                .recv()
                .await
                .context("Missing authenticated screen demand")?;
            let config = request.desktop_config.context("Missing screen config")?;
            assert_eq!(config, approved.config);
            let rgb = vec![17; config.width() as usize * config.height() as usize * 3];
            let mut data = request.buffer;
            ensure!(
                encode_keyframe(config, &rgb, &mut data, MAX_DELTA_BYTES)
                    .map_err(|error| anyhow::anyhow!("{error:?}"))?,
                "Fixture keyframe"
            );
            ensure!(
                request
                    .reply
                    .send(Ok(Capture::AdaptiveFrame {
                        height: config.height() as u16,
                        data
                    }))
                    .is_ok(),
                "Capture canceled"
            );
            let request = requests.recv().await.context("Missing end demand")?;
            ensure!(request.reply.send(Ok(Capture::End)).is_ok(), "End canceled");
            Ok::<(), anyhow::Error>(())
        };
        let mut pixels = Vec::new();
        let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
            .with_limits(ReceiverLimits::new(540, 30).unwrap())
            .with_display_binding();
        let candidates = [address];
        let viewer = view_with_observations(
            &controller,
            host.id(),
            &candidates,
            mode,
            Vec::new,
            |frame| {
                assert_eq!(frame.binding, Some(binding));
                std::future::ready(
                    apply_keyframe(frame.config, &frame.payload, &mut pixels)
                        .map_err(|error| anyhow::anyhow!("{error:?}")),
                )
            },
            |_| ViewPriority::Foreground,
        );
        let denied = async {
            let dial = timeout(
                Duration::from_secs(3),
                controller.connect(
                    iroh::EndpointAddr::new(host.id()).with_ip_addr(address),
                    INPUT_ALPN,
                ),
            )
            .await;
            ensure!(
                !matches!(dial, Ok(Ok(_))),
                "Screen-only endpoint admitted input"
            );
            Ok::<(), anyhow::Error>(())
        };
        let (sent, received, (), ()) = timeout(Duration::from_secs(20), async {
            tokio::try_join!(
                serve_approved(&approved, &host, source),
                viewer,
                producer,
                denied
            )
        })
        .await??;
        assert_eq!(sent.frames, 1);
        assert_eq!(received.frames, 1);
        assert_eq!(pixels.len(), 960 * 540);
        assert!(pixels.iter().all(|pixel| *pixel == 0x111111));
        controller.close().await;
        host.close().await;
        Ok(())
    }
}
