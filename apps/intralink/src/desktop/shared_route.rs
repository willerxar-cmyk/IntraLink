//! Explicit shared endpoint; direct LAN remains a separate route.
use anyhow::Result;
use intralink_transport::online::{RelayRoute, Scopes, bind_tailnet};
use iroh::{Endpoint, SecretKey};
use std::{fmt, net::SocketAddrV4};
#[derive(Clone)]
pub(super) enum SharedRoute {
    Relay(RelayRoute),
    Tailnet(SocketAddrV4),
}
impl SharedRoute {
    pub(super) async fn bind(&self, secret: SecretKey, scopes: Scopes) -> Result<Endpoint> {
        match self {
            Self::Relay(relay) => relay.bind(secret, scopes).await,
            Self::Tailnet(address) => {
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
            Self::Relay(relay) => write!(f, "HTTPS relay {relay}"),
            Self::Tailnet(address) => write!(f, "TAILNET {}", address.ip()),
        }
    }
}
