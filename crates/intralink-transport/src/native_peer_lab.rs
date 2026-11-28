//! Explicit isolated laboratory test with a real locally built HTTPS Iroh relay.
//! No production service, vault, screen capture, native input or system CA.
use super::*;
use crate::online::{RelayRoute, Scopes};
use intralink_core::display_binding::INPUT_ALPN;
use iroh::{Endpoint, SecretKey, tls::CaTlsConfig};
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

struct RelayChild(Child);
impl RelayChild {
    fn stop(&mut self) -> Result<()> {
        self.0.kill()?;
        self.0.wait()?;
        Ok(())
    }
}
impl Drop for RelayChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn bind_pair(
    route: &RelayRoute,
    ca: &CaTlsConfig,
    base: &SecretKey,
    host: &SecretKey,
) -> Result<(Endpoint, Endpoint)> {
    tokio::try_join!(
        route.bind_with_ca(base.clone(), Scopes::default(), Some(ca.clone())),
        route.bind_with_ca(
            host.clone(),
            Scopes {
                screen: false,
                input: true
            },
            Some(ca.clone())
        )
    )
}

async fn pair_connections(
    route: &RelayRoute,
    base: &Endpoint,
    host: &Endpoint,
) -> Result<(Connection, Connection)> {
    let accept = async {
        Ok::<_, anyhow::Error>(
            host.accept()
                .await
                .context("Local fixture relay accept")?
                .await?,
        )
    };
    let dial =
        async { Ok::<_, anyhow::Error>(base.connect(route.target(host.id()), INPUT_ALPN).await?) };
    let (out, incoming) = tokio::time::timeout(Duration::from_secs(15), async {
        tokio::try_join!(dial, accept)
    })
    .await??;
    ensure!(
        out.remote_id() == host.id() && incoming.remote_id() == base.id(),
        "Native fixture peer pin mismatch"
    );
    Ok((out, incoming))
}

#[tokio::test]
#[ignore = "requires isolated network namespace, verified Iroh relay binary and disposable trusted test CA"]
async fn native_peer_local_relay_outage_and_relay_only_denial() -> Result<()> {
    // The harness must create a fresh owner-only directory and TLS materials.
    let directory = PathBuf::from(std::env::var("INTRALINK_NATIVE_LAB_DIR")?);
    let binary = PathBuf::from(std::env::var("INTRALINK_NATIVE_LAB_RELAY")?);
    ensure!(
        directory.is_absolute() && binary.is_absolute() && binary.is_file(),
        "Explicit isolated lab paths required"
    );
    let ca_bytes = fs::read(directory.join("ca.der"))?;
    ensure!(
        !ca_bytes.is_empty() && ca_bytes.len() <= 16 * 1024,
        "Invalid test CA size"
    );
    let ca = CaTlsConfig::default().with_extra_roots([ca_bytes.into()]);
    let base = SecretKey::generate();
    let host = SecretKey::generate();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    drop(listener);
    let config = directory.join("relay.toml");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&config)?;
    writeln!(
        file,
        r#"enable_relay = true
enable_metrics = false
enable_quic_addr_discovery = false
http_bind_addr = "127.0.0.1:0"
access.allowlist = ["{}", "{}"]
[tls]
https_bind_addr = "127.0.0.1:{port}"
cert_mode = "Manual"
manual_cert_path = "server.crt"
manual_key_path = "server.key"
"#,
        base.public(),
        host.public()
    )?;
    drop(file);
    let log = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join("relay.log"))?;
    let mut relay = RelayChild(
        Command::new(binary)
            .current_dir(&directory)
            .arg("--config-path")
            .arg(&config)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()?,
    );
    let ready = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_ok()
            {
                return Ok::<(), anyhow::Error>(());
            }
            ensure!(
                relay.0.try_wait()?.is_none(),
                "Local test relay failed to start"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    ready??;
    let route: RelayRoute = format!("https://127.0.0.1:{port}/").parse()?;

    // A real HTTPS relay-only pair cannot satisfy the direct admission.
    let (a, b) = bind_pair(&route, &ca, &base, &host).await?;
    let (out, incoming) = pair_connections(&route, &a, &b).await?;
    ensure!(
        admit(&out).await.is_err(),
        "Relay-only path must not admit native application"
    );
    ensure!(!selected_direct(&out), "Relay-only fixture reported direct");
    out.close(0u32.into(), b"relay-only negative complete");
    incoming.close(0u32.into(), b"relay-only negative complete");
    a.close().await;
    b.close().await;
    println!("NATIVE_RELAY_ONLY_DENIED_PASS");

    let native = route.native_peer();
    let (a, b) = bind_pair(&native, &ca, &base, &host).await?;
    let (out, incoming) = pair_connections(&native, &a, &b).await?;
    let (out_admission, in_admission) = tokio::try_join!(admit(&out), admit(&incoming))?;
    // An OS network-change notification alone does not revoke a healthy path.
    tokio::join!(a.network_change(), b.network_change());
    out_admission.check(&out)?;
    in_admission.check(&incoming)?;
    println!("NATIVE_NETWORK_CHANGE_NOTIFICATION_PASS");
    ensure!(
        selected_direct(&out) && selected_direct(&incoming),
        "Both ends must select direct IP"
    );
    // Both endpoint IDs were reached using only the selected relay origin,
    // no supplied direct addresses. After path admission, keep original
    // authenticated connections open and stop the actual owned relay child.
    relay.stop()?;
    ensure!(relay.0.try_wait()?.is_some(), "Relay child did not exit");
    println!("NATIVE_BOOTSTRAP_STOPPED");
    let exchange = async {
        let (mut tx, mut rx) = out.open_bi().await?;
        for n in 0..20u8 {
            out_admission.check(&out)?;
            tx.write_all(&[n; 1024]).await?;
            let mut ack = [0; 1];
            rx.read_exact(&mut ack).await?;
            ensure!(ack == [n], "Post-stop ACK mismatch");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tx.finish()?;
        ensure!(rx.read_to_end(0).await?.is_empty(), "Unexpected response");
        Ok::<(), anyhow::Error>(())
    };
    let receive = async {
        let (mut tx, mut rx) = incoming.accept_bi().await?;
        for n in 0..20u8 {
            in_admission.check(&incoming)?;
            let mut data = [0; 1024];
            rx.read_exact(&mut data).await?;
            ensure!(data == [n; 1024], "Post-stop payload mismatch");
            tx.write_all(&[n]).await?;
        }
        ensure!(rx.read_to_end(0).await?.is_empty(), "Unexpected request");
        tx.finish()?;
        Ok::<(), anyhow::Error>(())
    };
    tokio::time::timeout(Duration::from_secs(20), async {
        tokio::try_join!(exchange, receive)
    })
    .await??;
    println!(
        "NATIVE_BOOTSTRAP_OUTAGE_PASS direct_selected_both_ends=true payload_bytes=20480 acknowledgments=20"
    );
    // Real endpoint shutdown must invalidate the existing admitted lane.
    b.close().await;
    tokio::time::timeout(Duration::from_secs(5), out.closed()).await?;
    assert!(out_admission.check(&out).is_err());
    assert!(in_admission.check(&incoming).is_err());
    println!("NATIVE_ENDPOINT_LOSS_ADMISSION_REVOKED_PASS");
    a.close().await;
    Ok(())
}
