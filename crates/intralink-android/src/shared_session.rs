//! Explicit combined native app session. One endpoint and exclusive vault
//! owner, two independent local lane workers, no physical input.
use anyhow::{Context, Result, bail, ensure};
use intralink_core::{
    desktop::VideoConfig, display_binding::DisplayBinding, quality::ReceiptPressure,
};
use intralink_transport::{
    desktop::{Capture, CaptureRequest, Stats, serve_bound_connection as serve_screen},
    input::{Delivery, serve_native_canvas_connection},
    online::{NativeAppScopes, RelayRoute, RoutedConnection, dispatch_native_app},
};
use intralink_vault::Profile;
use iroh::{Endpoint, EndpointId};
use serde::Deserialize;
use std::time::Duration;
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

use super::{
    LaneStops, canceled,
    input_session::{InputNotice, InputRequest, InputRoute, approve_input},
    screen_session::{Route, ScreenRequest, approve},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SharedRequest {
    screen: ScreenRequest,
    canvas: InputRequest,
}

struct Plan {
    peer: EndpointId,
    origin: RelayRoute,
    config: VideoConfig,
    binding: DisplayBinding,
}

fn plan(profile: &Profile, request: SharedRequest) -> Result<Plan> {
    let screen = approve(profile, request.screen)?;
    let (peer, canvas) = approve_input(profile, request.canvas)?;
    let Route::Native { origin, binding } = screen.route else {
        bail!("Combined app requires native screen route");
    };
    let InputRoute::Canvas(canvas_origin) = canvas else {
        bail!("Combined app requires native canvas route");
    };
    ensure!(
        screen.peer == peer && origin == canvas_origin,
        "Combined approvals require the same reviewed peer and HTTPS origin"
    );
    ensure!(
        screen.config.seconds() == 15,
        "Combined app permits only the visible 15-second screen preview"
    );
    Ok(Plan {
        peer,
        origin,
        config: screen.config,
        binding,
    })
}

type Incoming = Option<oneshot::Receiver<RoutedConnection>>;

pub(crate) struct ScreenLane {
    runtime: Handle,
    incoming: Incoming,
    peer: EndpointId,
    config: VideoConfig,
    binding: DisplayBinding,
    stop: watch::Receiver<bool>,
}

impl ScreenLane {
    pub fn run(
        mut self,
        mut capture: impl FnMut(VideoConfig, ReceiptPressure, Vec<u8>) -> Result<Capture>,
    ) -> Result<Stats> {
        self.runtime.block_on(async {
            ensure!(!*self.stop.borrow(), "Screen approval canceled");
            let incoming = self.incoming.take().context("Screen scope not registered")?;
            let (tx, mut rx) = mpsc::channel::<CaptureRequest>(1);
            let mut local = self.stop.clone();
            let source = async {
                while let Some(mut req) = rx.recv().await {
                    ensure!(!*local.borrow() && !req.reply.is_closed(), "Screen approval canceled");
                    req.begin_capture()?;
                    let config = req.desktop_config.context("Missing screen configuration")?;
                    let result = capture(config, req.receipt_pressure, req.buffer);
                    ensure!(!*local.borrow_and_update(), "Screen approval canceled");
                    let end = matches!(&result, Ok(Capture::End));
                    let failed = result.is_err();
                    ensure!(req.reply.send(result).is_ok(), "Screen demand expired");
                    ensure!(!failed, "Local capture failed");
                    if end { break; }
                }
                Ok::<(), anyhow::Error>(())
            };
            tokio::select! {
                biased;
                _ = canceled(&mut self.stop) => bail!("Screen approval canceled"),
                result = timeout(Duration::from_secs(self.config.seconds() + 150), async {
                    let media = async {
                        serve_screen(incoming.await?, self.peer, self.config, tx, self.binding).await
                    };
                    tokio::try_join!(media, source).map(|(stats, ())| stats)
                }) => result.context("Screen session deadline")?,
            }
        })
    }
}

pub(crate) struct CanvasLane {
    runtime: Handle,
    incoming: Incoming,
    peer: EndpointId,
    stop: watch::Receiver<bool>,
}

impl CanvasLane {
    pub fn run(mut self, mut sink: impl FnMut(InputNotice) -> Result<()>) -> Result<u32> {
        self.runtime.block_on(async {
            ensure!(!*self.stop.borrow(), "Canvas approval canceled");
            let incoming = self.incoming.take().context("Canvas scope not registered")?;
            sink(InputNotice::Listening)?;
            ensure!(!*self.stop.borrow(), "Canvas approval canceled");
            let (tx, mut rx) = mpsc::channel::<Delivery>(1);
            let mut local = self.stop.clone();
            let consumer = async {
                while let Some(delivery) = rx.recv().await {
                    ensure!(!*local.borrow_and_update() && !delivery.accepted.is_closed(),
                        "Canvas approval canceled or delivery expired");
                    let result = sink(InputNotice::Record(delivery.record));
                    ensure!(!*local.borrow_and_update(), "Canvas approval canceled");
                    let failed = result.is_err();
                    ensure!(delivery.accepted.send(result).is_ok(), "Canvas delivery expired");
                    ensure!(!failed, "Local canvas rejected input");
                }
                Ok::<(), anyhow::Error>(())
            };
            tokio::select! {
                biased;
                _ = canceled(&mut self.stop) => bail!("Canvas approval canceled"),
                result = timeout(Duration::from_secs(200), async {
                    let input = async { serve_native_canvas_connection(incoming.await?, self.peer, tx).await };
                    tokio::try_join!(input, consumer).map(|(count, ())| count)
                }) => result.context("Canvas session deadline")?,
            }
        })
    }
}

pub(crate) struct Outcome {
    pub screen: Result<Stats>,
    pub canvas: Result<u32>,
}

async fn run_lanes(
    endpoint: &Endpoint,
    approved: Plan,
    stops: LaneStops,
    scopes: NativeAppScopes,
    screen: impl FnOnce(ScreenLane) -> Result<Stats> + Send + 'static,
    canvas: impl FnOnce(CanvasLane) -> Result<u32> + Send + 'static,
) -> Result<Outcome> {
    let (mut receivers, router) = dispatch_native_app(endpoint.clone(), approved.peer, scopes);
    let runtime = Handle::current();
    let screen_lane = ScreenLane {
        runtime: runtime.clone(),
        incoming: receivers.screen.take(),
        peer: approved.peer,
        config: approved.config,
        binding: approved.binding,
        stop: stops.screen,
    };
    let canvas_lane = CanvasLane {
        runtime,
        incoming: receivers.canvas.take(),
        peer: approved.peer,
        stop: stops.canvas,
    };
    // Dedicated blocking owners: no JNI callback or capture encode runs
    // on the network workers or the other capability's local thread.
    let screen = tokio::task::spawn_blocking(move || screen(screen_lane));
    let canvas = tokio::task::spawn_blocking(move || canvas(canvas_lane));
    let (routing, screen, canvas) = tokio::join!(router, screen, canvas);
    routing?;
    Ok(Outcome {
        screen: screen.context("Screen owner failed").and_then(|r| r),
        canvas: canvas.context("Canvas owner failed").and_then(|r| r),
    })
}

#[cfg(target_os = "android")]
pub(crate) fn run_shared(
    mut lease: super::SharedLease<'_>,
    path: &std::path::Path,
    password: zeroize::Zeroizing<Vec<u8>>,
    request: SharedRequest,
    screen: impl FnOnce(ScreenLane) -> Result<Stats> + Send + 'static,
    canvas: impl FnOnce(CanvasLane) -> Result<u32> + Send + 'static,
) -> Result<Outcome> {
    ensure!(!*lease.owner.stop.borrow(), "Combined approval canceled");
    // Hold the same exclusive canonical vault lock until both workers and
    // endpoint close complete. Do not allow live role/grant mutations.
    let vault = intralink_vault::Vault::lock(path)?;
    let profile = vault.load(&password)?;
    drop(password);
    let approved = plan(&profile, request)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(2)
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let scopes = NativeAppScopes {
            screen: !*lease.lanes.screen.borrow(),
            canvas: !*lease.lanes.canvas.borrow(),
        };
        ensure!(scopes.screen || scopes.canvas, "Both approvals canceled");
        let endpoint = tokio::select! {
            biased;
            _ = canceled(&mut lease.owner.stop) => bail!("Combined approval canceled"),
            result = timeout(Duration::from_secs(25),
                approved.origin.bind_native_app(profile.secret_key(), scopes)) =>
                result.context("Combined endpoint bind deadline")??,
        };
        let result = run_lanes(&endpoint, approved, lease.lanes, scopes, screen, canvas).await;
        endpoint.close().await;
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::{
        Role,
        adaptive::ViewProtocol,
        desktop::{CodecMode, ViewPriority},
        input::{Event, State},
        media::{MAX_DELTA_BYTES, apply_keyframe, encode_keyframe},
        profile_limits::ReceiverLimits,
    };
    use intralink_transport::{
        desktop::{ViewMode, view_with_observations},
        input::InputConnection,
    };
    use intralink_vault::{Direction, Peer};
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    fn reviewed() -> Result<(Profile, Profile, Value)> {
        let mut client = Profile::new(Role::Host);
        let base = Profile::new(Role::Controller);
        client.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let screen = json!({
            "name":"base", "peer_id":base.public_id().to_string(),
            "online_relay":"https://rendezvous.example",
            "display":{"monitor":0,"width":1080,"height":2400,"scale":250,"rotation":0},
            "height":540,"fps":30,"seconds":15
        });
        let canvas = json!({
            "name":"base", "peer_id":base.public_id().to_string(),
            "online_relay":"https://rendezvous.example"
        });
        Ok((client, base, json!({"screen":screen,"canvas":canvas})))
    }

    #[test]
    fn combined_review_requires_two_matching_native_approvals_and_foreground_screen() -> Result<()>
    {
        let (client, base, valid) = reviewed()?;
        let approved = plan(&client, serde_json::from_value(valid.clone())?)?;
        assert_eq!(approved.peer, base.public_id());
        assert!(approved.origin.is_native());
        assert_eq!(approved.config.seconds(), 15);
        assert_eq!(approved.binding.display().height, 2400);
        for (lane, key, value) in [
            ("canvas", "online_relay", json!("https://other.example")),
            ("canvas", "peer_id", json!(client.public_id().to_string())),
            ("canvas", "host", json!("192.168.1.5")),
            ("screen", "seconds", json!(90)),
            ("screen", "display", json!(null)),
        ] {
            let mut bad = valid.clone();
            bad[lane][key] = value;
            assert!(
                plan(&client, serde_json::from_value(bad)?).is_err(),
                "{lane}/{key}"
            );
        }
        let mut bad = valid;
        bad.as_object_mut().unwrap().remove("canvas");
        assert!(serde_json::from_value::<SharedRequest>(bad).is_err());
        Ok(())
    }

    async fn exercise(cancel_screen: bool) -> Result<()> {
        use super::super::{Registry, registry::AppLane};
        let (client, base, request) = reviewed()?;
        let approved = plan(&client, serde_json::from_value(request)?)?;
        let binding = approved.binding;
        let scopes = NativeAppScopes {
            screen: true,
            canvas: true,
        };
        // Use actual private QUIC transports, never production relay fallback.
        let host = intralink_transport::online::bind_fixture_native_app(
            client.secret_key(),
            "127.0.0.1:0".parse()?,
            scopes,
        )
        .await?;
        let controller =
            intralink_transport::bind(base.secret_key(), "127.0.0.1:0".parse()?, false).await?;
        let address = host.bound_sockets()[0];
        let registry = Arc::new(Registry::new());
        let id = registry.reserve_shared()?;
        let lease = registry.claim_shared(id)?;
        let stops = LaneStops {
            screen: lease.lanes.screen.clone(),
            canvas: lease.lanes.canvas.clone(),
        };
        let captures = Arc::new(AtomicUsize::new(0));
        let received = Arc::new(AtomicUsize::new(0));
        let capture_count = captures.clone();
        let record_count = received.clone();
        let (ready, waiting) = oneshot::channel();
        let owner = run_lanes(
            &host,
            approved,
            stops,
            scopes,
            move |lane| {
                lane.run(move |config, _, mut buffer| {
                    let index = capture_count.fetch_add(1, Ordering::SeqCst);
                    if index == 0 {
                        let rgb = vec![42; config.width() as usize * config.height() as usize * 3];
                        ensure!(
                            encode_keyframe(config, &rgb, &mut buffer, MAX_DELTA_BYTES)
                                .map_err(|e| anyhow::anyhow!("{e:?}"))?,
                            "Fixture encode"
                        );
                        Ok(Capture::AdaptiveFrame {
                            height: config.height() as u16,
                            data: buffer,
                        })
                    } else {
                        buffer.clear();
                        Ok(Capture::NoUpdate(buffer))
                    }
                })
            },
            move |lane| {
                let mut ready = Some(ready);
                let mut state = State::default();
                lane.run(move |notice| {
                    match notice {
                        InputNotice::Listening => {
                            ready
                                .take()
                                .context("Duplicate ready")?
                                .send(())
                                .map_err(|_| anyhow::anyhow!("Ready receiver dropped"))?;
                        }
                        InputNotice::Record(record) => {
                            state.commit(record)?;
                            record_count.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                    Ok(())
                })
            },
        );
        let (first, seen) = oneshot::channel();
        let mut first = Some(first);
        let candidates = [address];
        let view = view_with_observations(
            &controller,
            host.id(),
            &candidates,
            ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
                .with_limits(ReceiverLimits::new(540, 30).unwrap())
                .with_display_binding(),
            Vec::new,
            |frame| {
                let result = (|| {
                    assert_eq!(frame.binding, Some(binding));
                    let mut pixels = Vec::new();
                    apply_keyframe(frame.config, &frame.payload, &mut pixels)
                        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                    assert_eq!(pixels.len(), 960 * 540);
                    assert!(pixels.iter().all(|p| *p == 0x2a2a2a));
                    first
                        .take()
                        .context("Unexpected changed frame")?
                        .send(())
                        .map_err(|_| anyhow::anyhow!("Frame witness dropped"))?;
                    Ok(())
                })();
                std::future::ready(result)
            },
            |_| ViewPriority::Foreground,
        );
        let exercise = async {
            waiting.await?;
            let mut input =
                InputConnection::connect_native_canvas_fixture(&controller, host.id(), address)
                    .await?;
            input.send(Event::Activate).await?;
            seen.await?;
            assert!(registry.reserve().is_err());
            if cancel_screen {
                registry.cancel_lane(id, AppLane::Screen);
                input.send(Event::Move { x: 12345, y: 54321 }).await?;
                input.send(Event::Deactivate).await?;
                input.send(Event::End).await?;
            } else {
                let before = captures.load(Ordering::SeqCst);
                registry.cancel_lane(id, AppLane::Canvas);
                assert!(input.send(Event::Heartbeat).await.is_err());
                // Verify the independent capture owner continues to receive
                // demands after the input lane has ended.
                timeout(Duration::from_secs(2), async {
                    while captures.load(Ordering::SeqCst) <= before {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                })
                .await?;
                registry.cancel_lane(id, AppLane::Screen);
            }
            Ok::<(), anyhow::Error>(())
        };
        let (outcome, _, exercise) = timeout(Duration::from_secs(25), async {
            tokio::join!(owner, view, exercise)
        })
        .await?;
        exercise?;
        let outcome = outcome?;
        assert!(outcome.screen.is_err());
        if cancel_screen {
            assert_eq!(outcome.canvas?, 4);
            assert_eq!(received.load(Ordering::SeqCst), 4);
        } else {
            assert!(outcome.canvas.is_err());
        }
        assert!(registry.reserve().is_err());
        drop(lease);
        assert!(registry.reserve().is_ok());
        controller.close().await;
        host.close().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn combined_screen_cancel_preserves_canvas_and_lease() -> Result<()> {
        exercise(true).await
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn combined_canvas_cancel_preserves_capture_owner_and_lease() -> Result<()> {
        exercise(false).await
    }
}
