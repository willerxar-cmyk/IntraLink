//! Foreground, fixed-message native diagnostic. No screen/input capability.
use anyhow::{Context, Result, ensure};
use intralink_core::{MAX_PROBE_BYTES, PROBE, REPLY, is_probe};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, endpoint::Connection};
use std::time::Duration;
use tokio::time::timeout;

use crate::{HANDSHAKE_LIMIT, SESSION_LIMIT, native_peer, online::RelayRoute};

pub(crate) const ALPN: &[u8] = b"intralink/native-probe/1";

struct ProbeGuard<'a>(&'a Connection);
impl Drop for ProbeGuard<'_> {
    fn drop(&mut self) {
        self.0.close(2u32.into(), b"native diagnostic ended");
    }
}

/// The selected HTTPS origin is only for rendezvous. No automatic relay
/// fallback, default origin, saved IP, other ALPN or background service.
pub async fn bind(secret: SecretKey, route: &RelayRoute, receive: bool) -> Result<Endpoint> {
    route.bind_native_probe(secret, receive, None).await
}

pub async fn receive(endpoint: &Endpoint, approved: EndpointId, wait: Duration) -> Result<()> {
    ensure!(
        !wait.is_zero() && wait <= Duration::from_secs(120),
        "Invalid native diagnostic wait"
    );
    let incoming = timeout(wait, endpoint.accept())
        .await
        .context("Native diagnostic accept deadline")?
        .context("Native diagnostic endpoint closed")?;
    let connection = timeout(HANDSHAKE_LIMIT, incoming).await??;
    let _guard = ProbeGuard(&connection);
    ensure!(
        connection.remote_id() == approved,
        "Native diagnostic peer not approved"
    );
    ensure!(
        connection.alpn() == ALPN,
        "Unexpected native diagnostic ALPN"
    );
    let admission = native_peer::admit(&connection).await?;
    timeout(SESSION_LIMIT, async {
        admission.check(&connection)?;
        let (mut tx, mut rx) = connection.accept_bi().await?;
        let data = rx.read_to_end(MAX_PROBE_BYTES).await?;
        admission.check(&connection)?;
        ensure!(is_probe(&data), "Unsupported native diagnostic message");
        tx.write_all(REPLY).await?;
        tx.finish()?;
        // A successful exchange must have delivered the complete response.
        // The sender explicitly closes after reading and checking its FIN.
        let reason = connection.closed().await;
        ensure!(matches!(reason, iroh::endpoint::ConnectionError::ApplicationClosed(ref close) if close.error_code.into_inner() == 0),
            "Native diagnostic ended without successful peer completion");
        Ok::<(), anyhow::Error>(())
    }).await.context("Native diagnostic response deadline")??;
    Ok(())
}

pub async fn send(endpoint: &Endpoint, expected: EndpointId, route: &RelayRoute) -> Result<()> {
    ensure!(
        route.is_native(),
        "Native probe requires an explicit native route"
    );
    send_target(endpoint, expected, route.target(expected)).await
}

async fn send_target(
    endpoint: &Endpoint,
    expected: EndpointId,
    target: EndpointAddr,
) -> Result<()> {
    ensure!(
        target.id == expected,
        "Native diagnostic target identity mismatch"
    );
    let connection = timeout(HANDSHAKE_LIMIT, endpoint.connect(target, ALPN)).await??;
    let _guard = ProbeGuard(&connection);
    ensure!(
        connection.remote_id() == expected && connection.alpn() == ALPN,
        "Native diagnostic identity or ALPN mismatch"
    );
    let admission = native_peer::admit(&connection).await?;
    timeout(SESSION_LIMIT, async {
        admission.check(&connection)?;
        let (mut tx, mut rx) = connection.open_bi().await?;
        tx.write_all(PROBE).await?;
        tx.finish()?;
        let data = rx.read_to_end(MAX_PROBE_BYTES).await?;
        admission.check(&connection)?;
        ensure!(data == REPLY, "Unexpected native diagnostic response");
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Native diagnostic exchange deadline")??;
    connection.close(0u32.into(), b"native probe complete");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pinned_native_probe_and_wrong_peer_are_independent() -> Result<()> {
        let host =
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(ALPN))
                .await?;
        let base = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
        let target = EndpointAddr::new(host.id()).with_ip_addr(host.bound_sockets()[0]);
        let wait = Duration::from_secs(5);
        let (received, sent) = tokio::join!(
            receive(&host, base.id(), wait),
            send_target(&base, host.id(), target.clone())
        );
        received?;
        sent?;
        let (received, sent) = tokio::join!(
            receive(&host, SecretKey::generate().public(), wait),
            send_target(&base, host.id(), target)
        );
        assert!(received.is_err() && sent.is_err());
        base.close().await;
        host.close().await;
        Ok(())
    }
}
