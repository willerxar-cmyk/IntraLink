//! Read-only local Tailscale client adapter, also compatible with Headscale.
//! OS/daemon membership is not IntraLink authentication or local consent.
use anyhow::{Context, Result, ensure};
use intralink_core::network::is_tailnet_v4;
use intralink_vault::Route;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    path::PathBuf,
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};
const STATUS_LIMIT: u64 = 4 * 1024 * 1024;
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg(target_os = "windows")]
#[derive(Clone, Copy)]
pub(crate) enum Mode {
    Disabled,
    Cards,
    Edges,
    NativeEdges,
}
#[cfg(target_os = "windows")]
impl Mode {
    pub(crate) fn new(enabled: bool, edges: bool, native_edges: bool) -> Self {
        if native_edges {
            return Self::NativeEdges;
        }
        match (enabled, edges) {
            (true, true) => Self::Edges,
            (true, false) => Self::Cards,
            _ => Self::Disabled,
        }
    }
    pub(super) fn enabled(self) -> bool {
        matches!(self, Self::Cards | Self::Edges)
    }
    pub(super) fn edges(self) -> bool {
        matches!(self, Self::Edges | Self::NativeEdges)
    }
}

#[derive(Debug)]
pub(super) struct Status {
    pub(super) local: Ipv4Addr,
    peers: BTreeMap<Ipv4Addr, PeerPath>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeerPath {
    Direct,
    Relay,
    PeerRelay,
    Idle,
    Unknown,
}
impl PeerPath {
    fn reported(node: &Value) -> Self {
        if node["Active"].as_bool() != Some(true) {
            Self::Idle
        } else if node["CurAddr"].as_str().is_some_and(|s| !s.is_empty()) {
            Self::Direct
        } else if node["PeerRelay"].as_str().is_some_and(|s| !s.is_empty()) {
            Self::PeerRelay
        } else if node["Relay"].as_str().is_some_and(|s| !s.is_empty()) {
            Self::Relay
        } else {
            Self::Unknown
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Relay => "DERP relay",
            Self::PeerRelay => "peer relay",
            Self::Idle => "idle (no active path reported)",
            Self::Unknown => "unknown",
        }
    }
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
        let mut peers = BTreeMap::new();
        if let Some(nodes) = status["Peer"].as_object() {
            for node in nodes.values() {
                if node["Expired"].as_bool() == Some(true) {
                    continue;
                }
                for ip in addresses(&node["TailscaleIPs"]) {
                    ensure!(
                        ip != local && peers.insert(ip, PeerPath::reported(node)).is_none(),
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
            matches!(address, SocketAddr::V4(a) if self.peers.contains_key(a.ip())),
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
/// Revalidate the reviewed peer and the actual bound local endpoint on
/// each lane start, inside its cancellable worker rather than on the UI.
pub(crate) async fn verify_peer(endpoint: &iroh::Endpoint, address: SocketAddr) -> Result<()> {
    let status = Status::read().await?;
    status.validate_lane(&endpoint.bound_sockets(), address)
}

impl Status {
    fn validate_lane(&self, sockets: &[SocketAddr], address: SocketAddr) -> Result<()> {
        ensure!(
            matches!(sockets, [SocketAddr::V4(a)] if *a.ip() == self.local && a.port()!=0),
            "Tailnet local address changed; close and review again"
        );
        ensure!(
            matches!(address, SocketAddr::V4(a) if a.port()!=0 && self.peers.contains_key(a.ip())),
            "Tailnet peer is no longer visible; review enrollment"
        );
        Ok(())
    }
}
pub(crate) async fn check(peer: Option<Ipv4Addr>) -> Result<()> {
    let status = Status::read().await?;
    println!(
        "TAILNET READY: local IPv4 {} / visible IPv4 peers {}. No connectivity, Headscale server identity or IntraLink permission is implied.",
        status.local,
        status.peers.len()
    );
    if let Some(peer) = peer {
        let path = status
            .peers
            .get(&peer)
            .context("Peer is not visible on the local Tailnet")?;
        println!(
            "TAILNET PEER {peer}: reported path {}. Cached daemon observation only; no probe or permission implied.",
            path.label()
        );
    }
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
    fn lane_rechecks_exact_socket_and_peer_without_dns_or_other_interfaces() {
        let s = status();
        let local = "100.64.0.1:43001".parse().unwrap();
        let peer = "100.64.0.2:45100".parse().unwrap();
        assert!(s.validate_lane(&[local], peer).is_ok());
        assert!(s.validate_lane(&[], peer).is_err());
        assert!(s.validate_lane(&[local, local], peer).is_err());
        assert!(
            s.validate_lane(&["0.0.0.0:43001".parse().unwrap()], peer)
                .is_err()
        );
        assert!(
            s.validate_lane(&[local], "100.64.0.3:45100".parse().unwrap())
                .is_err()
        );
        assert!(
            s.validate_lane(&[local], "100.64.0.2:0".parse().unwrap())
                .is_err()
        );
    }
    #[test]
    fn path_report_does_not_confuse_idle_or_home_relay_with_direct() {
        for (node, expected) in [
            (
                serde_json::json!({"Active":true,"CurAddr":"","Relay":"home","PeerRelay":"192.0.2.1:1:2"}),
                PeerPath::PeerRelay,
            ),
            (
                serde_json::json!({"Active":true,"CurAddr":"192.0.2.1:41641","Relay":"lab"}),
                PeerPath::Direct,
            ),
            (
                serde_json::json!({"Active":true,"CurAddr":"","Relay":"lab"}),
                PeerPath::Relay,
            ),
            (
                serde_json::json!({"Active":false,"CurAddr":"192.0.2.1:41641","Relay":"lab"}),
                PeerPath::Idle,
            ),
            (serde_json::json!({"Active":true}), PeerPath::Unknown),
        ] {
            assert_eq!(PeerPath::reported(&node), expected);
        }
    }
    #[test]
    fn expired_peer_is_not_eligible_for_new_lanes() {
        let s = Status::parse(br#"{"BackendState":"Running","TUN":true,"TailscaleIPs":["100.64.0.1"],"Self":{"TailscaleIPs":["100.64.0.1"]},"Peer":{"expired":{"TailscaleIPs":["100.64.0.2"],"Expired":true}}}"#).unwrap();
        assert!(s.peer(&Route::new("100.64.0.2", 45100).unwrap()).is_err());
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
