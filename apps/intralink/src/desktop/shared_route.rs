//! Explicit shared endpoint; direct LAN remains a separate route.
use anyhow::Result;
use intralink_transport::online::{RelayRoute, Scopes, bind_tailnet};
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

#[cfg(test)]
mod tests {
    use super::*;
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
