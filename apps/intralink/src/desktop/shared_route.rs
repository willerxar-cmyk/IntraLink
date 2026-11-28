//! Explicit shared endpoint; direct LAN remains a separate route.
use anyhow::{Context, Result, ensure};
use intralink_transport::online::{RelayRoute, Scopes, bind_tailnet};
use intralink_vault::{Peer, Route};
use iroh::{Endpoint, SecretKey};
use std::{fmt, net::SocketAddrV4};
#[derive(Clone)]
pub(super) enum SharedRoute {
    Relay(RelayRoute),
    NativeEdges(RelayRoute),
    Tailnet { address: SocketAddrV4, edges: bool },
}
impl SharedRoute {
    pub(super) fn tailnet_client(address: SocketAddrV4) -> Self {
        Self::Tailnet {
            address,
            edges: false,
        }
    }
    pub(super) fn native_peer(&self) -> bool {
        matches!(self, Self::Relay(route) | Self::NativeEdges(route) if route.is_native())
    }
    pub(super) fn permits_edges(&self) -> bool {
        matches!(self, Self::Tailnet { edges: true, .. })
            || matches!(self, Self::NativeEdges(route) if route.is_native())
    }

    pub(super) async fn bind(&self, secret: SecretKey, scopes: Scopes) -> Result<Endpoint> {
        match self {
            Self::Relay(relay) => relay.bind(secret, scopes).await,
            Self::NativeEdges(relay) => {
                anyhow::ensure!(
                    relay.is_native(),
                    "Physical KVM requires explicit native direct peer transport"
                );
                relay.bind(secret, scopes).await
            }
            Self::Tailnet { address, .. } => {
                // Recheck after the owner review, before opening any socket.
                let status = super::tailnet::Status::read().await?;
                anyhow::ensure!(
                    status.local == *address.ip(),
                    "Local Tailscale address changed; review again"
                );
                bind_tailnet(secret, *address, scopes).await
            }
        }
    }
}
impl fmt::Display for SharedRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NativeEdges(relay) => write!(
                f,
                "NATIVE P2P via {relay} / direct IP / EXPLICIT PHYSICAL KVM PREVIEW"
            ),
            Self::Relay(relay) if relay.is_native() => write!(
                f,
                "NATIVE P2P via {relay} / ephemeral UDP / direct IP required; relay may see encrypted bootstrap"
            ),
            Self::Relay(relay) => write!(f, "HTTPS relay {relay}"),
            Self::Tailnet { address, edges } => write!(
                f,
                "TAILNET {}{}",
                address.ip(),
                if *edges {
                    " / EXPLICIT PHYSICAL KVM PREVIEW"
                } else {
                    ""
                }
            ),
        }
    }
}

/// Resolve the address metadata only for the modes that use it.
pub(super) fn selected_routes(
    peer: &Peer,
    shared: Option<&SharedRoute>,
    input_port: Option<u16>,
) -> Result<(Option<Route>, Option<Route>)> {
    let intent = peer
        .pairing_route()
        .context("Missing outbound routing intent")?;
    if intent.is_native() {
        ensure!(
            shared.is_some_and(SharedRoute::native_peer) && input_port.is_none(),
            "Identity-only pairing requires explicit --native-peer; no LAN, Tailnet or relay-only fallback"
        );
        return Ok((None, None));
    }
    let route = intent.address().context("Missing saved screen route")?;
    ensure!(
        input_port.is_none_or(|p| route.port() != p),
        "Use a distinct input listener port"
    );
    Ok((
        Some(route.clone()),
        Some(crate::input_slots::input_route(route, input_port)?),
    ))
}

pub(super) fn address_label(route: Option<&Route>) -> String {
    match route {
        Some(route) => format!("{}:{}", route.host(), route.port()),
        None => "identity only / no saved address".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_only_grants_require_explicit_native_mode() -> Result<()> {
        use intralink_vault::{Direction, PairingRoute};
        let peer = Peer::new_with_route(
            "client",
            SecretKey::generate().public(),
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?;
        let relay: RelayRoute = "https://relay.example.org".parse()?;
        let tailnet = SharedRoute::tailnet_client("100.64.0.1:0".parse()?);
        assert!(selected_routes(&peer, None, Some(45101)).is_err());
        assert!(selected_routes(&peer, Some(&tailnet), None).is_err());
        assert!(selected_routes(&peer, Some(&SharedRoute::Relay(relay.clone())), None).is_err());
        assert!(
            selected_routes(&peer, Some(&SharedRoute::NativeEdges(relay.clone())), None).is_err()
        );
        let native = SharedRoute::Relay(relay.clone().native_peer());
        assert!(selected_routes(&peer, Some(&native), Some(45101)).is_err());
        assert_eq!(selected_routes(&peer, Some(&native), None)?, (None, None));
        let edges = SharedRoute::NativeEdges(relay.native_peer());
        assert_eq!(selected_routes(&peer, Some(&edges), None)?, (None, None));
        let old = Peer::new(
            "old",
            SecretKey::generate().public(),
            Direction::Outbound,
            Some(Route::new("192.168.1.2", 45100)?),
        )?;
        let (screen, input) = selected_routes(&old, None, Some(45101))?;
        assert_eq!(screen.as_ref().map(Route::port), Some(45100));
        assert_eq!(input.as_ref().map(Route::port), Some(45101));
        assert!(selected_routes(&old, None, Some(45100)).is_err());
        Ok(())
    }

    #[test]
    fn remote_edges_require_explicit_tailnet_or_native_mode() {
        let address = "100.64.0.1:0".parse().unwrap();
        assert!(!SharedRoute::tailnet_client(address).permits_edges());
        assert!(
            SharedRoute::Tailnet {
                address,
                edges: true
            }
            .permits_edges()
        );
        let relay: RelayRoute = "https://relay.example.org".parse().unwrap();
        assert!(!SharedRoute::Relay(relay.clone()).permits_edges());
        assert!(!SharedRoute::Relay(relay.clone().native_peer()).permits_edges());
        assert!(!SharedRoute::NativeEdges(relay.clone()).permits_edges());
        assert!(SharedRoute::NativeEdges(relay.native_peer()).permits_edges());
    }
}
