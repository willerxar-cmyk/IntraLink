//! Explicit generated-only experimental v15 WAN acceptance.
use anyhow::{Context, Result, ensure};
use intralink_transport::{
    online::RelayRoute,
    recovery_v15::wan::{self, Plan},
};
use iroh::{EndpointId, SecretKey};
use std::{
    io::{self, Write},
    path::Path,
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};

async fn peer_file(path: &Path, local: EndpointId) -> Result<EndpointId> {
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        if path.is_file() {
            ensure!(
                std::fs::metadata(path)?.len() <= 128,
                "Oversized public peer ID"
            );
            let raw = std::fs::read_to_string(path)?;
            let peer: EndpointId = raw.trim().parse()?;
            ensure!(
                peer != local && peer.to_string() == raw.trim(),
                "Invalid pinned peer ID"
            );
            return Ok(peer);
        }
        ensure!(Instant::now() < deadline, "Peer exchange deadline");
        sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let role = args.next().context("Usage: wan_v15_acceptance SEND|RECEIVE HTTPS_ORIGIN FRESH_PEER_FILE clean|fin:ODD|reset:ODD|observe(SEND)|stop:ODD(RECEIVE)")?;
    ensure!(
        matches!(role.as_str(), "SEND" | "RECEIVE"),
        "Invalid generated role"
    );
    let route = args
        .next()
        .context("Explicit HTTPS bootstrap origin")?
        .parse::<RelayRoute>()?
        .native_peer();
    let path = std::path::PathBuf::from(args.next().context("Fresh public peer file")?);
    let plan: Plan = args.next().context("Generated fault plan")?.parse()?;
    ensure!(
        args.next().is_none() && !path.exists(),
        "Use a fresh peer ID file"
    );
    let send = role == "SEND";
    let secret = SecretKey::generate();
    let id = secret.public();
    println!("V15_WAN_ID {id} ROLE={role} PLAN={plan:?}");
    io::stdout().flush()?;
    let peer = peer_file(&path, id).await?;
    let started = Instant::now();
    let endpoint = wan::bind(&route, secret, !send, plan).await?;
    println!(
        "V15_WAN_READY role={role} registration_ms={}",
        started.elapsed().as_millis()
    );
    io::stdout().flush()?;
    let result = wan::run(&endpoint, &route, peer, send, plan).await;
    timeout(Duration::from_secs(3), endpoint.close())
        .await
        .context("WAN endpoint close deadline")?;
    result
}
