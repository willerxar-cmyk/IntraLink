//! Direct-path admission for the explicitly selected native peer route.
//! Iroh performs encrypted endpoint-ID rendezvous and NAT traversal. Do not
//! make an authentication or consent decision from a network address.
use anyhow::{Context, Result, ensure};
use iroh::endpoint::{Connection, PathEvent};
use std::time::Duration;
use tokio_stream::StreamExt;

const DIRECT_WAIT: Duration = Duration::from_secs(8);

pub(crate) fn selected_direct(connection: &Connection) -> bool {
    connection
        .paths()
        .iter()
        .any(|p| p.is_selected() && p.is_ip())
}

/// Wait before application negotiation, then monitor path changes without
/// owning the connection. An observed loss of direct selection closes the
/// lane; there is no application retry over the relay. Transport migration
/// and observer notification are not atomic, so already queued encrypted
/// datagrams may briefly traverse the relay before closure.
pub(crate) async fn admit(connection: &Connection) -> Result<()> {
    {
        let mut paths = connection.paths_stream();
        let direct = tokio::time::timeout(DIRECT_WAIT, paths.wait_any(|p| p.is_selected() && p.is_ip()))
            .await.context("Native peer direct path timed out; use the explicitly approved relay mode if necessary")?;
        ensure!(direct.is_some(), "Native peer closed before direct path");
    }
    let mut events = connection.path_events();
    ensure!(
        selected_direct(connection),
        "Native peer direct path changed before admission"
    );
    let lane = if connection.alpn() == intralink_core::display_binding::VIEW_ALPN {
        "screen"
    } else if connection.alpn() == intralink_core::display_binding::INPUT_ALPN {
        "input"
    } else {
        "peer"
    };
    println!("NATIVE_PEER_DIRECT_READY lane={lane}");
    let weak = connection.weak_handle();
    let closed = weak.closed();
    tokio::spawn(async move {
        tokio::pin!(closed);
        loop {
            let event = tokio::select! {
                biased;
                _=&mut closed=>break,
                event=events.next()=>event,
            };
            let Some(event) = event else {
                break;
            };
            let Some(connection) = weak.upgrade() else {
                break;
            };
            let explicitly_relayed =
                matches!(&event, PathEvent::Selected { remote_addr, .. } if !remote_addr.is_ip());
            let missed_path_history = matches!(event, PathEvent::Lagged { .. });
            if explicitly_relayed || missed_path_history || !selected_direct(&connection) {
                eprintln!("NATIVE_PEER_DIRECT_LOST lane={lane}; closing lane");
                connection.close(2u32.into(), b"direct path lost");
                break;
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::{EndpointAddr, SecretKey};
    #[tokio::test]
    async fn direct_admission_preserves_pinned_loopback_exchange() -> Result<()> {
        let host = crate::bind_for_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            Some(b"native-peer-fixture"),
        )
        .await?;
        let base = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
        let target = EndpointAddr::new(host.id()).with_ip_addr(host.bound_sockets()[0]);
        let exchange = async {
            let c = base.connect(target, b"native-peer-fixture").await?;
            ensure!(c.remote_id() == host.id(), "Host pin mismatch");
            admit(&c).await?;
            let (mut tx, mut rx) = c.open_bi().await?;
            tx.write_all(b"direct").await?;
            tx.finish()?;
            ensure!(rx.read_to_end(16).await? == b"ack", "Direct reply mismatch");
            c.close(0u32.into(), b"done");
            Ok::<(), anyhow::Error>(())
        };
        let receive = async {
            let c = host.accept().await.context("No fixture peer")?.await?;
            ensure!(c.remote_id() == base.id(), "Base pin mismatch");
            admit(&c).await?;
            let (mut tx, mut rx) = c.accept_bi().await?;
            ensure!(
                rx.read_to_end(16).await? == b"direct",
                "Direct request mismatch"
            );
            tx.write_all(b"ack").await?;
            tx.finish()?;
            let _ = c.closed().await;
            Ok::<(), anyhow::Error>(())
        };
        tokio::time::timeout(Duration::from_secs(15), async {
            tokio::try_join!(exchange, receive)
        })
        .await??;
        host.close().await;
        base.close().await;
        Ok(())
    }
}

#[cfg(test)]
#[path = "native_peer_lab.rs"]
mod lab;
