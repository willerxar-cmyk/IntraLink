//! Explicit two-peer generated-only WAN screen diagnostic.
use anyhow::{Context, Result, ensure};
use intralink_transport::{
    online::{RelayRoute, Scopes},
    wan_media_fixture::{self, Plan, WaitMode, Workload},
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
    let role = args.next().context("Usage: wan_media_acceptance SEND|RECEIVE native|relay HTTPS_ORIGIN PEER_FILE ui|mixed|dense FRAMES [standard|precise]")?;
    ensure!(
        matches!(role.as_str(), "SEND" | "RECEIVE"),
        "Invalid generated role"
    );
    let mode = args.next().context("Explicit native or relay")?;
    let route: RelayRoute = args.next().context("Explicit HTTPS origin")?.parse()?;
    let route = match mode.as_str() {
        "native" => route.native_peer(),
        "relay" => route,
        _ => anyhow::bail!("No automatic fallback"),
    };
    let path = std::path::PathBuf::from(args.next().context("Fresh public peer file")?);
    let workload: Workload = args.next().context("Generated workload")?.parse()?;
    let frames: usize = args.next().context("Generated record count")?.parse()?;
    let plan = Plan::new(workload, frames)?;
    let pacing: WaitMode = args.next().as_deref().unwrap_or("standard").parse()?;
    ensure!(
        role == "SEND" || pacing == WaitMode::Standard,
        "Pacing is local to SEND"
    );
    ensure!(
        args.next().is_none() && !path.exists(),
        "Use a fresh peer ID file"
    );
    let send = role == "SEND";
    let secret = SecretKey::generate();
    let id = secret.public();
    println!(
        "WAN_FIXTURE_ID {id} ROLE={role} MODE={mode} WORKLOAD={workload:?} FRAMES={frames} PACING={pacing:?}"
    );
    io::stdout().flush()?;
    let peer = peer_file(&path, id).await?;
    let endpoint = route
        .bind(
            secret,
            Scopes {
                screen: send,
                input: false,
            },
        )
        .await?;
    println!("WAN_FIXTURE_READY {role} {mode} {workload:?} {frames}");
    io::stdout().flush()?;
    let result = timeout(plan.session_limit(), async {
        if send {
            wan_media_fixture::send(&endpoint, peer, &route, plan, pacing).await
        } else {
            wan_media_fixture::receive(&endpoint, peer, &route, plan).await
        }
    })
    .await;
    endpoint.close().await;
    result.context("WAN fixture session deadline")??;
    Ok(())
}
