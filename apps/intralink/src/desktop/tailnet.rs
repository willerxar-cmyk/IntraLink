//! Read-only local Tailscale client adapter, also compatible with Headscale.
//! OS/daemon membership is not IntraLink authentication or local consent.
use anyhow::{Context, Result, ensure};
use intralink_core::network::is_tailnet_v4;
use intralink_vault::Route;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    path::PathBuf,
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};
const STATUS_LIMIT: u64 = 4 * 1024 * 1024;
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub(super) struct Status {
    pub(super) local: Ipv4Addr,
    peers: BTreeSet<Ipv4Addr>,
}
impl Status {
    fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() as u64 <= STATUS_LIMIT,
            "Tailscale status exceeds limit"
        );
        let status: Value = serde_json::from_slice(bytes)
            .map_err(|_| anyhow::anyhow!("Invalid local Tailscale status JSON"))?;
        ensure!(
            status["BackendState"].as_str() == Some("Running"),
            "Tailscale is not connected; join your Headscale tailnet locally first"
        );
        ensure!(
            status["TUN"].as_bool() == Some(true),
            "Tailscale must use an OS tunnel interface; userspace proxy mode is not supported"
        );
        let addresses = |value: &Value| -> BTreeSet<Ipv4Addr> {
            value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str()?.parse::<Ipv4Addr>().ok())
                .filter(|ip| is_tailnet_v4(*ip))
                .collect()
        };
        let local = addresses(&status["TailscaleIPs"]);
        ensure!(
            local.len() == 1,
            "Expected one default-pool Tailscale IPv4 address"
        );
        let local = *local.first().context("Missing Tailscale IPv4")?;
        ensure!(
            addresses(&status["Self"]["TailscaleIPs"]).contains(&local),
            "Tailscale self address mismatch"
        );
        let mut peers = BTreeSet::new();
        if let Some(nodes) = status["Peer"].as_object() {
            for node in nodes.values() {
                for ip in addresses(&node["TailscaleIPs"]) {
                    ensure!(
                        ip != local && peers.insert(ip),
                        "Ambiguous Tailscale peer address"
                    );
                }
            }
        }
        Ok(Self { local, peers })
    }
    pub(super) async fn read() -> Result<Self> {
        let binary = executable()?;
        let mut child = Command::new(binary)
            .args(["status", "--json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("Could not query local Tailscale")?;
        let stdout = child
            .stdout
            .take()
            .context("Missing Tailscale status output")?;
        let bytes = timeout(STATUS_TIMEOUT, async {
            let mut bytes = Vec::new();
            stdout
                .take(STATUS_LIMIT + 1)
                .read_to_end(&mut bytes)
                .await?;
            ensure!(
                bytes.len() as u64 <= STATUS_LIMIT,
                "Tailscale status exceeds limit"
            );
            ensure!(
                child.wait().await?.success(),
                "Tailscale status query failed"
            );
            Ok::<_, anyhow::Error>(bytes)
        })
        .await
        .context("Tailscale status query timed out")??;
        Self::parse(&bytes)
    }
    pub(super) fn require_local(&self, address: SocketAddr) -> Result<SocketAddrV4> {
        match address {
            SocketAddr::V4(a) if *a.ip() == self.local && a.port() != 0 => Ok(a),
            _ => anyhow::bail!("Bind the exact local Tailscale IPv4 with a nonzero UDP port"),
        }
    }
    pub(super) fn peer(&self, route: &Route) -> Result<SocketAddr> {
        let address = saved_address(route)?;
        ensure!(
            matches!(address, SocketAddr::V4(a) if self.peers.contains(a.ip())),
            "Saved route is not a distinct visible Tailscale peer; verify enrollment"
        );
        Ok(address)
    }
}
pub(super) fn saved_address(route: &Route) -> Result<SocketAddr> {
    let ip: Ipv4Addr = route
        .host()
        .parse()
        .context("Tailnet route must be a literal Tailscale IPv4; no DNS fallback")?;
    ensure!(
        is_tailnet_v4(ip) && route.host() == ip.to_string() && route.port() != 0,
        "Invalid saved Tailscale IPv4 route"
    );
    Ok(SocketAddr::V4(SocketAddrV4::new(ip, route.port())))
}
fn executable() -> Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let paths =
        [
            PathBuf::from(std::env::var_os("ProgramFiles").context("ProgramFiles unavailable")?)
                .join("Tailscale")
                .join("tailscale.exe"),
        ];
    #[cfg(target_os = "linux")]
    let paths = [
        PathBuf::from("/usr/bin/tailscale"),
        PathBuf::from("/usr/local/bin/tailscale"),
    ];
    paths.into_iter().find(|p| p.is_absolute() && p.is_file()).context("Tailscale client not installed in a standard location; install and enroll it locally with Headscale")
}
pub(crate) async fn check() -> Result<()> {
    let status = Status::read().await?;
    println!(
        "TAILNET READY: local IPv4 {} / visible IPv4 peers {}. No connectivity, Headscale server identity or IntraLink permission is implied.",
        status.local,
        status.peers.len()
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status() -> Status {
        Status::parse(br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1","fd7a:115c:a1e0::1"],"Self":{"TailscaleIPs":["100.64.0.1"]},"Peer":{"id":{"TailscaleIPs":["100.64.0.2"]}}}"#).unwrap()
    }
    #[test]
    fn status_requires_running_exact_self_and_distinct_visible_peer() {
        let s = status();
        assert_eq!(s.local, "100.64.0.1".parse::<Ipv4Addr>().unwrap());
        assert!(s.peer(&Route::new("100.64.0.2", 45100).unwrap()).is_ok());
        for host in [
            "100.64.0.1",
            "100.64.0.3",
            "192.168.1.2",
            "100.100.100.100",
            "client.example.net",
        ] {
            assert!(s.peer(&Route::new(host, 45100).unwrap()).is_err(), "{host}");
        }
        assert!(s.require_local("100.64.0.1:45100".parse().unwrap()).is_ok());
        for addr in [
            "0.0.0.0:45100",
            "100.64.0.2:45100",
            "100.64.0.1:0",
            "[::ffff:100.64.0.1]:45100",
        ] {
            assert!(s.require_local(addr.parse().unwrap()).is_err());
        }
    }
    #[test]
    fn incomplete_or_unhealthy_daemon_fails_closed() {
        for bytes in [
            br#"{"BackendState":"Running","TUN":false,"TailscaleIPs":["100.64.0.1"],"Self":{"TailscaleIPs":["100.64.0.1"]}}"#.as_slice(),
            br#"{}"#.as_slice(),
            br#"{"BackendState":"Stopped","TailscaleIPs":["100.64.0.1"]}"#,
            br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1"],"Self":{"TailscaleIPs":["100.64.0.2"]}}"#,
            br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1","100.64.0.2"],"Self":{"TailscaleIPs":["100.64.0.1"]}}"#,
            br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1"],"Self":{"TailscaleIPs":["100.64.0.1"]},"Peer":{"x":{"TailscaleIPs":["100.64.0.1"]}}}"#,
            br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1"],"Self":{"TailscaleIPs":["100.64.0.1"]},"Peer":{"x":{"TailscaleIPs":["100.64.0.2"]},"y":{"TailscaleIPs":["100.64.0.2"]}}}"#,
            b"not-json"
        ] {assert!(Status::parse(bytes).is_err());}
    }
}
