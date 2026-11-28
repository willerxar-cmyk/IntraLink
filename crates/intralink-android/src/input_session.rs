//! Separate native or private LAN foreground app-canvas input.
use anyhow::{Result, bail, ensure};
use intralink_vault::{Direction, Profile};
use iroh::EndpointId;
use serde::Deserialize;
use std::net::SocketAddr;

use super::private_address;
#[cfg(target_os = "android")]
use {
    super::{Lease, canceled},
    anyhow::Context,
    intralink_vault::Vault,
    std::{path::Path, time::Duration},
    tokio::time::timeout,
};

/// Separate foreground-only app-input approval; no platform injection.
#[cfg(any(target_os = "android", test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InputRequest {
    pub name: String,
    pub peer_id: String,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub online_relay: Option<String>,
}

#[cfg(any(target_os = "android", test))]
pub(super) enum InputRoute {
    Lan(SocketAddr),
    Canvas(intralink_transport::online::RelayRoute),
}

#[cfg(any(target_os = "android", test))]
pub(super) fn approve_input(
    profile: &Profile,
    request: InputRequest,
) -> Result<(EndpointId, InputRoute)> {
    ensure!(profile.role().can_receive(), "CLIENT role required");
    let peer = profile
        .peer(&request.name, Direction::Inbound)?
        .identity()?;
    ensure!(
        request.peer_id == peer.to_string(),
        "Approved identity changed"
    );
    let route = match (request.host, request.port, request.online_relay) {
        (Some(host), Some(port), None) => InputRoute::Lan(private_address(&host, port)?),
        (None, None, Some(origin)) => {
            let route: intralink_transport::online::RelayRoute = origin.parse()?;
            InputRoute::Canvas(route.native_peer())
        }
        _ => bail!("Choose a private LAN address or explicit native canvas origin"),
    };
    Ok((peer, route))
}

#[cfg(any(target_os = "android", all(test, feature = "lan-fixture")))]
pub(crate) enum InputNotice {
    Listening,
    Record(intralink_core::input::Record),
}

#[cfg(target_os = "android")]
pub(crate) fn run_input(
    mut lease: Lease<'_>,
    path: &Path,
    password: zeroize::Zeroizing<Vec<u8>>,
    request: InputRequest,
    mut sink: impl FnMut(InputNotice) -> Result<()>,
) -> Result<u32> {
    use intralink_transport::input::{Delivery, bind_input, serve_input, serve_native_canvas};
    use tokio::sync::mpsc;
    ensure!(!*lease.stop.borrow(), "Input approval canceled");
    let vault = Vault::lock(path)?;
    let profile = vault.load(&password)?;
    drop(password);
    let (peer, route) = approve_input(&profile, request)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let bind_seconds = if matches!(route, InputRoute::Canvas(_)) { 25 } else { 10 };
        let endpoint = tokio::select! {
            biased;
            _ = canceled(&mut lease.stop) => bail!("Input approval canceled"),
            result = timeout(Duration::from_secs(bind_seconds), async {
                match &route {
                    InputRoute::Lan(local) => bind_input(profile.secret_key(), *local).await,
                    InputRoute::Canvas(origin) => origin.bind_native_canvas(profile.secret_key(), true).await,
                }
            }) => result.context("Input endpoint bind deadline")??,
        };
        let ready = (|| {
            ensure!(!*lease.stop.borrow(), "Input approval canceled before listening");
            sink(InputNotice::Listening)?;
            ensure!(!*lease.stop.borrow(), "Input approval canceled while listening");
            Ok::<(), anyhow::Error>(())
        })();
        if let Err(error) = ready {
            endpoint.close().await;
            return Err(error);
        }
        let (tx, mut rx) = mpsc::channel::<Delivery>(1);
        let mut stop = lease.stop.clone();
        let consumer = async {
            while let Some(delivery) = rx.recv().await {
                ensure!(
                    !*stop.borrow_and_update() && !delivery.accepted.is_closed(),
                    "Input approval canceled or delivery expired"
                );
                let result = sink(InputNotice::Record(delivery.record));
                ensure!(!*stop.borrow_and_update(), "Input approval canceled");
                let failed = result.is_err();
                ensure!(
                    delivery.accepted.send(result).is_ok(),
                    "Input delivery expired"
                );
                if failed {
                    bail!("Local app input rejected");
                }
            }
            Ok::<(), anyhow::Error>(())
        };
        let result = tokio::select! {
            biased;
            _ = canceled(&mut lease.stop) => Err(anyhow::anyhow!("Input approval canceled")),
            result = timeout(Duration::from_secs(200), async {
                let serve = async {
                    match route {
                        InputRoute::Lan(_) => serve_input(&endpoint, peer, 60, tx).await,
                        InputRoute::Canvas(_) => serve_native_canvas(&endpoint, peer, tx).await,
                    }
                };
                tokio::try_join!(serve, consumer).map(|(count, ())| count)
            }) => result.context("Input session deadline").and_then(|result| result),
        };
        endpoint.close().await;
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::Role;
    use intralink_vault::Peer;

    #[test]
    fn app_canvas_requires_explicit_route_and_reviewed_peer() -> Result<()> {
        let mut client = Profile::new(Role::Host);
        let base = Profile::new(Role::Controller);
        client.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let good = serde_json::json!({
            "name": "base", "peer_id": base.public_id().to_string(),
            "online_relay": "https://rendezvous.example"
        });
        let (peer, route) = approve_input(&client, serde_json::from_value(good.clone())?)?;
        assert_eq!(peer, base.public_id());
        assert!(matches!(route, InputRoute::Canvas(origin) if origin.is_native()));
        for (key, value) in [
            ("host", serde_json::json!("192.168.1.3")),
            ("port", serde_json::json!(45100)),
            ("peer_id", serde_json::json!(client.public_id().to_string())),
            (
                "online_relay",
                serde_json::json!("http://rendezvous.example"),
            ),
            (
                "online_relay",
                serde_json::json!("https://rendezvous.example/path"),
            ),
            ("online_relay", serde_json::json!(null)),
            ("display", serde_json::json!({})),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(
                serde_json::from_value(bad)
                    .map_err(anyhow::Error::from)
                    .and_then(|request| approve_input(&client, request))
                    .is_err(),
                "{key}"
            );
        }
        let mut lan = good;
        lan.as_object_mut().unwrap().remove("online_relay");
        lan["host"] = serde_json::json!("192.168.1.3");
        lan["port"] = serde_json::json!(45100);
        let (_, route) = approve_input(&client, serde_json::from_value(lan)?)?;
        assert!(matches!(route, InputRoute::Lan(address) if address.port() == 45100));
        Ok(())
    }
}
