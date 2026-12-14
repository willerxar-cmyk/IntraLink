use std::net::IpAddr;

use anyhow::{Context, Result, ensure};
use intralink_core::Role;
use iroh::{EndpointId, SecretKey};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::invitation::{CodeKind, Invitation};

const SCHEMA_VERSION: u16 = 1;
const MAX_PEERS: usize = 128;
const MAX_USED_INVITES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Inbound,
    Outbound,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    host: String,
    port: u16,
}

impl Route {
    pub fn new(host: &str, port: u16) -> Result<Self> {
        let host = host.to_ascii_lowercase();
        ensure!(port != 0, "Remote port must be nonzero");
        ensure!(valid_host(&host), "Invalid hostname or IP address");
        Ok(Self { host, port })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

/// The signed routing intent is distinct from the pinned peer identity.
/// Legacy address routes retain their exact JSON representation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PairingRoute {
    Address(Route),
    Native(NativeRoute),
}

// Use a strict object rather than an internally tagged unit variant:
// serde can ignore additional fields on a unit variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRoute {
    kind: NativeRouteKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum NativeRouteKind {
    NativePeer,
}

impl PairingRoute {
    pub fn native_peer() -> Self {
        Self::Native(NativeRoute {
            kind: NativeRouteKind::NativePeer,
        })
    }

    pub fn address(&self) -> Option<&Route> {
        match self {
            Self::Address(route) => Some(route),
            Self::Native(_) => None,
        }
    }

    pub fn is_native(&self) -> bool {
        matches!(self, Self::Native(_))
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if let Some(route) = self.address() {
            ensure!(
                Route::new(route.host(), route.port())? == *route,
                "Noncanonical route"
            );
        }
        Ok(())
    }
}

impl From<Route> for PairingRoute {
    fn from(route: Route) -> Self {
        Self::Address(route)
    }
}

impl std::fmt::Display for PairingRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Address(route) => write!(f, "{} port {}", route.host(), route.port()),
            Self::Native(_) => f.write_str("Native P2P / identity only"),
        }
    }
}

fn valid_routable_ip(ip: IpAddr) -> bool {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    };
    if ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => !v4.is_broadcast() && v4.octets()[0] != 0,
        IpAddr::V6(v6) => !v6.is_unicast_link_local(),
    }
}

fn valid_dns_hostname(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && host.rsplit('.').next().is_some_and(|last_label| {
            !last_label.is_empty() && !last_label.bytes().all(|b| b.is_ascii_digit())
        })
}

fn valid_host(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return valid_routable_ip(ip);
    }
    valid_dns_hostname(host)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    name: String,
    identity: String,
    direction: Direction,
    route: Option<PairingRoute>,
}

impl Peer {
    pub fn new(
        name: &str,
        identity: EndpointId,
        direction: Direction,
        route: Option<Route>,
    ) -> Result<Self> {
        Self::new_with_route(name, identity, direction, route.map(Into::into))
    }

    pub fn new_with_route(
        name: &str,
        identity: EndpointId,
        direction: Direction,
        route: Option<PairingRoute>,
    ) -> Result<Self> {
        let peer = Self {
            name: name.to_owned(),
            identity: identity.to_string(),
            direction,
            route,
        };
        peer.validate()?;
        Ok(peer)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn identity(&self) -> Result<EndpointId> {
        self.identity.parse().context("Invalid peer identity")
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn route(&self) -> Option<&Route> {
        self.route.as_ref().and_then(PairingRoute::address)
    }

    pub fn pairing_route(&self) -> Option<&PairingRoute> {
        self.route.as_ref()
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.is_empty()
                && self.name.len() <= 48
                && self
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "Peer name must be 1-48 ASCII letters, digits, underscores or hyphens"
        );
        let id = self.identity()?;
        ensure!(
            self.identity == id.to_string(),
            "Noncanonical peer identity"
        );
        match (&self.direction, &self.route) {
            (Direction::Inbound, None) => Ok(()),
            (Direction::Outbound, Some(route)) => route.validate(),
            _ => anyhow::bail!("Only outbound grants may contain a route"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UsedInvite {
    nonce: [u8; 16],
    expires: u64,
}

/// Summary of an explicit, local role transition. No new grants are created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleChange {
    pub previous: Role,
    pub next: Role,
    pub revoked_grants: usize,
    pub canceled_invite: bool,
}

/// All private material remains local; only `public_id` is intended for exchange.
/// Do not derive Debug or Clone for the profile.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    schema: u16,
    role: Role,
    private_key: [u8; 32],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trusted_rendezvous: Option<String>,
    peers: Vec<Peer>,
    // Additive fields allow loading an original v0.2 vault without resetting identity.
    #[serde(default)]
    pending_invite: Option<Invitation>,
    #[serde(default)]
    used_invites: Vec<UsedInvite>,
}

impl Drop for Profile {
    fn drop(&mut self) {
        self.private_key.zeroize();
    }
}

impl Profile {
    pub fn new(role: Role) -> Self {
        Self {
            schema: SCHEMA_VERSION,
            role,
            private_key: SecretKey::generate().to_bytes(),
            device_name: None,
            trusted_rendezvous: None,
            peers: Vec::new(),
            pending_invite: None,
            used_invites: Vec::new(),
        }
    }

    /// Create a named local identity. Names are metadata, never credentials.
    pub fn new_named(role: Role, name: &str) -> Result<Self> {
        let mut profile = Self::new(role);
        profile.rename_device(name)?;
        Ok(profile)
    }

    pub fn device_name(&self) -> Option<&str> {
        self.device_name.as_deref()
    }

    pub fn trusted_rendezvous(&self) -> Option<&str> {
        self.trusted_rendezvous.as_deref()
    }

    pub(crate) fn set_trusted_rendezvous(&mut self, origin: Option<&str>) -> Result<()> {
        self.trusted_rendezvous = match origin {
            Some(raw) => Some(validate_rendezvous_origin(raw)?),
            None => None,
        };
        Ok(())
    }

    pub(crate) fn rename_device(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        validate_device_name(name)?;
        self.device_name = Some(name.to_owned());
        Ok(())
    }

    pub fn role_change_impact(&self, next: Role) -> RoleChange {
        RoleChange {
            previous: self.role,
            next,
            revoked_grants: self
                .peers
                .iter()
                .filter(|peer| !direction_allowed(next, peer.direction))
                .count(),
            canceled_invite: self.role != next && self.pending_invite.is_some(),
        }
    }

    /// Only the authenticated Vault migration path may modify role.
    /// Retain replay receipts even when a controller becomes a client.
    pub(crate) fn apply_role_change(&mut self, next: Role) -> RoleChange {
        let impact = self.role_change_impact(next);
        if self.role != next {
            self.peers
                .retain(|peer| direction_allowed(next, peer.direction));
            self.pending_invite = None;
            self.role = next;
        }
        impact
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub fn secret_key(&self) -> SecretKey {
        SecretKey::from_bytes(&self.private_key)
    }

    pub fn public_id(&self) -> EndpointId {
        self.secret_key().public()
    }

    pub fn peers(&self) -> &[Peer] {
        &self.peers
    }

    pub fn peer(&self, name: &str, direction: Direction) -> Result<&Peer> {
        self.peers
            .iter()
            .find(|peer| peer.name == name && peer.direction == direction)
            .context("No matching locally approved peer")
    }

    pub fn add_peer(&mut self, peer: Peer) -> Result<()> {
        self.validate_peer(&peer)?;
        ensure!(self.peers.len() < MAX_PEERS, "Peer limit reached");
        ensure!(
            !self.peers.iter().any(|existing| existing.name == peer.name),
            "Name already exists; revoke the previous grant before replacing it"
        );
        ensure!(
            !self.peers.iter().any(|existing| {
                existing.identity == peer.identity && existing.direction == peer.direction
            }),
            "Identity already has a grant in this direction"
        );
        self.peers.push(peer);
        Ok(())
    }

    pub fn revoke(&mut self, name: &str) -> Result<()> {
        let index = self
            .peers
            .iter()
            .position(|peer| peer.name == name)
            .context("No matching grant to revoke")?;
        self.peers.remove(index);
        Ok(())
    }

    /// Create one pending host offer. Replacing it invalidates the previous code.
    pub fn create_invite(
        &mut self,
        controller: EndpointId,
        route: Route,
        now: u64,
        ttl: u64,
    ) -> Result<String> {
        self.create_invite_with_route(controller, route.into(), now, ttl)
    }

    pub fn create_invite_with_route(
        &mut self,
        controller: EndpointId,
        route: PairingRoute,
        now: u64,
        ttl: u64,
    ) -> Result<String> {
        ensure!(
            self.role.can_receive(),
            "Only host or hybrid profiles can issue offers"
        );
        ensure!(
            !self
                .peers
                .iter()
                .any(|peer| peer.direction == Direction::Inbound
                    && peer.identity == controller.to_string()),
            "Controller already has an inbound grant"
        );
        let invite = Invitation::new(self.public_id(), controller, route, now, ttl)?;
        let code = invite.encode(CodeKind::Invite, &self.secret_key())?;
        self.pending_invite = Some(invite);
        Ok(code)
    }

    pub fn accept_invite(&mut self, name: &str, code: &str, now: u64) -> Result<String> {
        ensure!(
            self.role.can_initiate(),
            "Only controller or hybrid profiles can accept offers"
        );
        let invite = Invitation::inspect_offer(code, now)?;
        ensure!(
            invite.controller()? == self.public_id(),
            "Offer targets a different controller"
        );
        self.used_invites.retain(|used| used.expires > now);
        ensure!(
            !self
                .used_invites
                .iter()
                .any(|used| used.nonce == invite.nonce()),
            "Offer already accepted"
        );
        ensure!(
            self.used_invites.len() < MAX_USED_INVITES,
            "Recent invitation limit reached; wait for expiry"
        );
        let peer = Peer::new_with_route(
            name,
            invite.host()?,
            Direction::Outbound,
            Some(invite.route().clone()),
        )?;
        let acceptance = invite.encode(CodeKind::Acceptance, &self.secret_key())?;
        self.add_peer(peer)?;
        self.used_invites.push(UsedInvite {
            nonce: invite.nonce(),
            expires: invite.expires(),
        });
        Ok(acceptance)
    }

    /// Final host approval and consumption are persisted in the same vault write.
    pub fn confirm_invite(&mut self, name: &str, code: &str, now: u64) -> Result<()> {
        ensure!(
            self.role.can_receive(),
            "This profile cannot receive grants"
        );
        let invite = Invitation::inspect_acceptance(code, now)?;
        ensure!(
            invite.host()? == self.public_id(),
            "Acceptance targets a different host"
        );
        ensure!(
            self.pending_invite.as_ref() == Some(&invite),
            "No matching outstanding invitation (used, replaced or canceled)"
        );
        self.add_peer(Peer::new(
            name,
            invite.controller()?,
            Direction::Inbound,
            None,
        )?)?;
        self.pending_invite = None;
        Ok(())
    }

    /// Read-only metadata of the locally issued offer. This is not a grant.
    pub fn pending_invite(&self) -> Option<&Invitation> {
        self.pending_invite.as_ref()
    }

    pub fn cancel_invite(&mut self) -> Result<()> {
        ensure!(
            self.pending_invite.take().is_some(),
            "No outstanding invitation"
        );
        Ok(())
    }

    fn validate_peer(&self, peer: &Peer) -> Result<()> {
        peer.validate()?;
        ensure!(
            peer.identity()? != self.public_id(),
            "Self-pairing is forbidden"
        );
        ensure!(
            direction_allowed(self.role, peer.direction),
            "Grant is forbidden for this profile role"
        );
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(self.schema == SCHEMA_VERSION, "Unsupported profile schema");
        ensure!(self.peers.len() <= MAX_PEERS, "Too many peer grants");
        if let Some(invite) = &self.pending_invite {
            invite.validate()?;
            ensure!(
                self.role.can_receive() && invite.host()? == self.public_id(),
                "Invalid pending offer owner"
            );
        }
        ensure!(
            self.used_invites.len() <= MAX_USED_INVITES,
            "Too many invitation receipts"
        );
        // Historical receipts are inert in host-only mode. Never remove them
        // during role changes: returning to controller must not permit replay.
        if let Some(name) = &self.device_name {
            validate_device_name(name)?;
        }
        if let Some(origin) = &self.trusted_rendezvous {
            ensure!(
                &validate_rendezvous_origin(origin)? == origin,
                "Noncanonical trusted rendezvous origin"
            );
        }
        for (index, used) in self.used_invites.iter().enumerate() {
            ensure!(
                !self.used_invites[..index]
                    .iter()
                    .any(|previous| previous.nonce == used.nonce),
                "Duplicate invitation receipt"
            );
        }
        for (index, peer) in self.peers.iter().enumerate() {
            self.validate_peer(peer)?;
            ensure!(
                !self.peers[..index].iter().any(|previous| {
                    previous.name == peer.name
                        || (previous.identity == peer.identity
                            && previous.direction == peer.direction)
                }),
                "Duplicate peer grant"
            );
        }
        Ok(())
    }
}

fn direction_allowed(role: Role, direction: Direction) -> bool {
    match direction {
        Direction::Inbound => role.can_receive(),
        Direction::Outbound => role.can_initiate(),
    }
}

fn validate_device_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && name == name.trim()
            && !name.chars().any(|c| c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')),
        "Device name must contain 1-64 UTF-8 bytes without control characters"
    );
    Ok(())
}

/// Validate and canonicalize an owner-selected HTTPS rendezvous origin (`https://host[:port]/`).
pub fn validate_rendezvous_origin(value: &str) -> Result<String> {
    ensure!(
        value.len() <= 512
            && value.is_ascii()
            && !value.bytes().any(|b| b.is_ascii_whitespace())
            && value.chars().all(
                |c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '/' | '-' | '[' | ']')
            ),
        "Use an explicit HTTPS origin without credentials, path, query or whitespace"
    );
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("HTTPS://"))
        .context("Rendezvous origin must start with https://")?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    ensure!(
        !authority.is_empty() && !authority.contains('/'),
        "Rendezvous origin must not include a URL path"
    );
    let (host_part, port_part) = if let Some(after_bracket) = authority.strip_prefix('[') {
        let (ipv6, tail) = after_bracket
            .split_once(']')
            .context("Unclosed IPv6 bracket in rendezvous origin")?;
        let addr: IpAddr = ipv6.parse().context("Invalid IPv6 rendezvous host")?;
        ensure!(
            addr.is_ipv6() && valid_routable_ip(addr),
            "Invalid IPv6 rendezvous address"
        );
        let port = match tail {
            "" => None,
            _ => Some(
                tail.strip_prefix(':')
                    .context("Unexpected characters after IPv6 host")?,
            ),
        };
        (format!("[{}]", addr), port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        ensure!(!h.contains(':'), "Bracket IPv6 hosts in HTTPS origins");
        (h.to_ascii_lowercase(), Some(p))
    } else {
        (authority.to_ascii_lowercase(), None)
    };
    if !host_part.starts_with('[') {
        ensure!(
            valid_host(&host_part),
            "Invalid rendezvous hostname or IPv4"
        );
    }
    let port_suffix = if let Some(raw_port) = port_part {
        ensure!(
            !raw_port.is_empty() && !raw_port.starts_with('0'),
            "Noncanonical rendezvous port"
        );
        let port: u16 = raw_port.parse().context("Invalid rendezvous port")?;
        ensure!(port != 0, "Rendezvous port must be nonzero");
        if port == 443 {
            String::new()
        } else {
            format!(":{port}")
        }
    } else {
        String::new()
    };
    let canonical = format!("https://{host_part}{port_suffix}/");
    ensure!(
        canonical.len() <= 512,
        "Canonical rendezvous origin too long"
    );
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_needs_both_approvals_and_cannot_be_reused() -> Result<()> {
        let mut host = Profile::new(Role::Host);
        let mut controller = Profile::new(Role::Controller);
        let mut stranger = Profile::new(Role::Controller);
        let offer = host.create_invite(
            controller.public_id(),
            Route::new("localhost", 45100)?,
            1000,
            300,
        )?;
        assert!(host.peers().is_empty());
        assert!(stranger.accept_invite("host", &offer, 1020).is_err());
        assert!(controller.accept_invite("host", &offer, 1300).is_err());
        let acceptance = controller.accept_invite("host", &offer, 1020)?;
        assert!(host.peers().is_empty());
        assert_eq!(
            controller.peer("host", Direction::Outbound)?.identity()?,
            host.public_id()
        );
        host.confirm_invite("owner", &acceptance, 1030)?;
        assert_eq!(
            host.peer("owner", Direction::Inbound)?.identity()?,
            controller.public_id()
        );
        assert!(host.peer("owner", Direction::Outbound).is_err());
        host.revoke("owner")?;
        controller.revoke("host")?;
        assert!(host.confirm_invite("owner", &acceptance, 1040).is_err());
        assert!(controller.accept_invite("host", &offer, 1040).is_err());
        Ok(())
    }

    #[test]
    fn canceled_or_replaced_offers_cannot_activate() -> Result<()> {
        let mut host = Profile::new(Role::Host);
        let mut controller = Profile::new(Role::Controller);
        let route = Route::new("localhost", 45100)?;
        let offer = host.create_invite(controller.public_id(), route.clone(), 1000, 300)?;
        let receipt = controller.accept_invite("host", &offer, 1001)?;
        let replacement = host.create_invite(controller.public_id(), route.clone(), 1002, 300)?;
        assert!(host.confirm_invite("owner", &receipt, 1003).is_err());
        controller.revoke("host")?;
        let receipt = controller.accept_invite("host", &replacement, 1004)?;
        host.cancel_invite()?;
        assert!(host.confirm_invite("owner", &receipt, 1005).is_err());
        assert!(host.peers().is_empty());
        let owner_id = host.public_id();
        assert!(
            controller
                .create_invite(owner_id, route, 1000, 300)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn legacy_profile_fields_are_accepted() -> Result<()> {
        let profile = Profile::new(Role::Host);
        let id = profile.public_id();
        // Reproduce v0.2's JSON field set; encryption envelope is unchanged.
        let mut old = serde_json::to_value(&profile)?;
        let object = old.as_object_mut().context("Expected JSON object")?;
        object.remove("pending_invite");
        object.remove("used_invites");
        let restored: Profile = serde_json::from_value(old)?;
        restored.validate()?;
        assert_eq!(restored.public_id(), id);
        assert!(restored.pending_invite.is_none());
        Ok(())
    }

    #[test]
    fn role_isolation_and_revocation() -> Result<()> {
        let mut host = Profile::new(Role::Host);
        let controller = Profile::new(Role::Controller);
        let route = Route::new("127.0.0.1", 45100)?;
        let outbound = Peer::new(
            "out",
            controller.public_id(),
            Direction::Outbound,
            Some(route),
        )?;
        assert!(host.add_peer(outbound).is_err());
        let inbound = Peer::new("owner", controller.public_id(), Direction::Inbound, None)?;
        host.add_peer(inbound.clone())?;
        assert!(host.add_peer(inbound).is_err());
        assert!(host.peer("owner", Direction::Outbound).is_err());
        assert_eq!(
            host.peer("owner", Direction::Inbound)?.identity()?,
            controller.public_id()
        );
        host.revoke("owner")?;
        assert!(host.peer("owner", Direction::Inbound).is_err());
        assert!(host.revoke("owner").is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_routes_and_self_pairing() -> Result<()> {
        for invalid in [
            "",
            "https://host",
            "host:45100",
            "0.0.0.0",
            "::",
            "ff02::1",
            "a..b",
            "a b",
        ] {
            assert!(Route::new(invalid, 45100).is_err(), "{invalid}");
        }
        assert!(Route::new("example.net", 0).is_err());
        assert!(Route::new("2001:db8::1", 45100).is_ok());
        let mut hybrid = Profile::new(Role::Hybrid);
        let own_id = hybrid.public_id();
        assert!(
            hybrid
                .add_peer(Peer::new("self", own_id, Direction::Inbound, None)?)
                .is_err()
        );
        assert!(
            Peer::new(
                "bad",
                own_id,
                Direction::Inbound,
                Some(Route::new("localhost", 45100)?)
            )
            .is_err()
        );
        assert!(Peer::new("bad", own_id, Direction::Outbound, None).is_err());
        Ok(())
    }

    #[test]
    fn routable_ip_and_dns_host_policy_hardens_routes() -> Result<()> {
        for valid_ip in [
            "127.0.0.1",
            "192.168.1.10",
            "10.0.0.1",
            "172.16.0.1",
            "100.64.0.1",
            "198.51.100.7",
            "::1",
            "fd00::1",
            "2001:db8::1",
            "::ffff:192.168.1.10",
            "::ffff:127.0.0.1",
        ] {
            let ip: IpAddr = valid_ip.parse()?;
            assert!(valid_routable_ip(ip), "{valid_ip}");
        }
        for invalid_ip in [
            "0.0.0.0",
            "0.1.2.3",
            "0.255.255.255",
            "255.255.255.255",
            "224.0.0.1",
            "::",
            "ff02::1",
            "fe80::1",
            "febf::1",
            "::ffff:0.0.0.0",
            "::ffff:0.1.2.3",
            "::ffff:255.255.255.255",
            "::ffff:224.0.0.1",
        ] {
            let ip: IpAddr = invalid_ip.parse()?;
            assert!(!valid_routable_ip(ip), "{invalid_ip}");
        }

        for valid_host_input in [
            "localhost",
            "LOCALHOST",
            "relay-01.intralink.example",
            "01.edge.intralink.local",
            "node.example.org",
            "workstation-1",
            "127.0.0.1",
            "192.168.1.10",
            "fd00::1",
            "2001:db8::1",
            "::ffff:192.168.1.10",
        ] {
            let route = Route::new(valid_host_input, 45100)?;
            assert_eq!(route.host(), valid_host_input.to_ascii_lowercase());
            assert_eq!(route.port(), 45100);
        }

        for invalid_host_input in [
            "0.0.0.0",
            "0.1.2.3",
            "0.255.255.255",
            "255.255.255.255",
            "224.0.0.1",
            "::",
            "ff02::1",
            "fe80::1",
            "febf::1",
            "[fe80::1]",
            "[fd00::1]",
            "::ffff:0.0.0.0",
            "::ffff:0.1.2.3",
            "::ffff:255.255.255.255",
            "::ffff:224.0.0.1",
            "192.168.1.999",
            "192.168.01.10",
            "10.0.0.256",
            "10.0.0.1.2",
            "12345",
            "127.1",
            "relay.999",
            ".example.org",
            "example.org.",
            "-bad.example",
            "bad-.example",
        ] {
            assert!(
                Route::new(invalid_host_input, 45100).is_err(),
                "{invalid_host_input}"
            );
        }
        Ok(())
    }

    #[test]
    fn rendezvous_origin_enforces_routable_ips_and_rfc1123_tlds() -> Result<()> {
        for (raw, expected) in [
            ("https://localhost", "https://localhost/"),
            ("https://localhost:8443", "https://localhost:8443/"),
            (
                "https://relay-01.intralink.example",
                "https://relay-01.intralink.example/",
            ),
            (
                "https://Relay-01.IntraLink.Example:443/",
                "https://relay-01.intralink.example/",
            ),
            ("https://192.168.1.10:8443", "https://192.168.1.10:8443/"),
            ("https://[fd00::1]:8443", "https://[fd00::1]:8443/"),
            ("https://[2001:db8::1]:443", "https://[2001:db8::1]/"),
            (
                "https://[::ffff:192.168.1.10]",
                "https://[::ffff:192.168.1.10]/",
            ),
            (
                "https://[::ffff:192.168.1.10]:8443",
                "https://[::ffff:192.168.1.10]:8443/",
            ),
            ("https://[::1]:8443", "https://[::1]:8443/"),
        ] {
            assert_eq!(validate_rendezvous_origin(raw)?, expected, "{raw}");
        }

        for invalid in [
            "https://255.255.255.255",
            "https://255.255.255.255:8443",
            "https://0.0.0.0:8443",
            "https://0.1.2.3",
            "https://0.1.2.3:8443",
            "https://224.0.0.1:8443",
            "https://[::]:8443",
            "https://[ff02::1]:8443",
            "https://[fe80::1]",
            "https://[fe80::1]:8443",
            "https://[febf::1]:8443",
            "https://[::ffff:0.0.0.0]:8443",
            "https://[::ffff:0.1.2.3]:8443",
            "https://[::ffff:255.255.255.255]:8443",
            "https://[::ffff:224.0.0.1]:8443",
            "https://192.168.1.999:8443",
            "https://192.168.01.10:8443",
            "https://10.0.0.256:8443",
            "https://10.0.0.1.2:8443",
            "https://12345:8443",
            "https://[192.168.1.10]:8443",
            "https://fd00::1:8443",
        ] {
            assert!(validate_rendezvous_origin(invalid).is_err(), "{invalid}");
        }

        let mut profile = Profile::new(Role::Controller);
        let peer_id = Profile::new(Role::Host).public_id();
        profile.add_peer(Peer::new(
            "office",
            peer_id,
            Direction::Outbound,
            Some(Route::new("relay-01.intralink.example", 45100)?),
        )?)?;
        profile.set_trusted_rendezvous(Some("https://[fd00::1]:8443"))?;
        profile.validate()?;

        for tampered_origin in [
            "https://255.255.255.255:8443/",
            "https://[fe80::1]:8443/",
            "https://[::ffff:0.0.0.0]:8443/",
            "https://[::ffff:255.255.255.255]:8443/",
            "https://192.168.1.999:8443/",
        ] {
            let mut value = serde_json::to_value(&profile)?;
            value["trusted_rendezvous"] = serde_json::Value::String(tampered_origin.to_owned());
            let loaded: Profile = serde_json::from_value(value)?;
            assert!(loaded.validate().is_err(), "{tampered_origin}");
        }

        for tampered_host in [
            "255.255.255.255",
            "0.1.2.3",
            "fe80::1",
            "::ffff:0.0.0.0",
            "::ffff:255.255.255.255",
            "192.168.1.999",
            "192.168.01.10",
        ] {
            let mut value = serde_json::to_value(&profile)?;
            value["peers"][0]["route"]["host"] =
                serde_json::Value::String(tampered_host.to_owned());
            let loaded: Profile = serde_json::from_value(value)?;
            assert!(loaded.validate().is_err(), "{tampered_host}");
        }
        Ok(())
    }
}
