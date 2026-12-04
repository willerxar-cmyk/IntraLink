//! Terminal-free entry policy for the existing combined desktop engines.
//! Selection/review never registers a listener or grants a capability.
use super::{
    guided_host,
    pairing::{ACCENT, INK, MUTED, label},
    pairing_form::{self, Kind},
    screen_review::approve_screen_page,
    shared_route::SharedRoute,
    workspace::Target,
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    Role, adaptive::ViewProtocol, desktop::CodecMode, profile_limits::ReceiverLimits,
    workspace::MAX_DEVICES,
};
use intralink_transport::{desktop::ViewMode, online::RelayRoute};
use intralink_vault::{Direction, Peer, Profile, Route, SessionVault};
use iroh::EndpointId;
use std::{
    collections::BTreeSet,
    net::SocketAddr,
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

/// The wizard drops its exclusive vault before opening the two shared session
/// leases. Reload and compare the local identity and role under those leases.
pub(super) struct Unlock {
    password: Zeroizing<String>,
    identity: EndpointId,
    role: Role,
}
impl Unlock {
    pub(super) fn new(password: Zeroizing<String>, identity: EndpointId, role: Role) -> Self {
        Self {
            password,
            identity,
            role,
        }
    }
    fn verify(&self, profile: &Profile) -> Result<()> {
        ensure!(
            profile.public_id() == self.identity && profile.role() == self.role,
            "Local identity or role changed; unlock again"
        );
        Ok(())
    }
}

pub(super) fn load(vault: &SessionVault, unlock: Option<Unlock>) -> Result<Profile> {
    if let Some(unlock) = unlock {
        let profile = vault.load(unlock.password.as_bytes())?;
        unlock.verify(&profile)?;
        return Ok(profile);
    }
    let password = crate::local::prompt_password()?;
    vault.load(password.as_bytes())
}

pub(super) fn require_environment(guided: bool) -> Result<()> {
    if guided {
        super::require_graphical_environment()
    } else {
        super::require_graphical_terminal()
    }
}

pub(super) fn view_mode() -> ViewMode {
    ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding()
}

/// Explicit route intent. Legacy addressed grants may use native P2P, but
/// their saved address must not become a fallback in the guided route.
pub(super) fn selected_routes(
    peer: &Peer,
    shared: Option<&SharedRoute>,
    input_port: Option<u16>,
) -> Result<(Option<Route>, Option<Route>)> {
    ensure!(
        peer.direction() == Direction::Outbound,
        "Outbound CLIENT grant required"
    );
    if let Some(route) = shared {
        ensure!(
            route.native_peer() && input_port.is_none(),
            "Explicit direct-only route required"
        );
        return Ok((None, None));
    }
    ensure!(
        super::device_picker::supports_private_screen(peer),
        "Choose a saved private IPv4 route"
    );
    ensure!(
        input_port.is_some_and(|port| port != 0),
        "Select a nonzero input port"
    );
    super::shared_route::selected_routes(peer, None, input_port)
}

const DEFAULT_INPUT_PORT: u16 = intralink_core::pair_card::DEFAULT_PORT + 1;

fn choose_input_port(cb: &mut Option<arboard::Clipboard>) -> Result<u16> {
    let standard = format!("STANDARD INPUT PORT / {DEFAULT_INPUT_PORT}");
    let choice = pairing_form::choose(
        "INPUT CONNECTION",
        "USE THE SAME INPUT PORT ON BASE AND CLIENT",
        &[&standard, "CHOOSE ANOTHER PORT / ADVANCED"],
    )?;
    if choice == 0 {
        Ok(DEFAULT_INPUT_PORT)
    } else {
        let value = pairing_form::entry(
            "INPUT PORT",
            "ENTER THE SAME NONZERO PORT ON BOTH DEVICES",
            Kind::InputPort,
            cb,
        )?;
        let port = value.parse::<u16>()?;
        ensure!(port != 0, "Input port must be nonzero");
        Ok(port)
    }
}

struct SelectedRoute {
    address: Option<SocketAddr>,
    input: Option<u16>,
    origin: Option<RelayRoute>,
    persist_origin: Option<String>,
    edges: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteChoice {
    Lan,
    Native,
    Spatial,
}
impl RouteChoice {
    fn label(self) -> &'static str {
        match self {
            Self::Lan => "LOCAL WI-FI OR LAN",
            Self::Native => "INTERNET / DIRECT P2P",
            Self::Spatial => "INTERNET / SPATIAL KVM (2-8 CLIENTS)",
        }
    }
}
#[derive(Clone)]
pub(super) struct RouteOptions {
    lan: bool,
    native: bool,
    spatial: bool,
    saved_rendezvous: Option<String>,
}
impl RouteOptions {
    pub(super) fn from_profile(profile: &Profile, host: bool) -> Self {
        let saved_rendezvous = profile.trusted_rendezvous().map(ToOwned::to_owned);
        if host {
            let inbound = profile.role().can_receive()
                && profile
                    .peers()
                    .iter()
                    .any(|p| p.direction() == Direction::Inbound);
            return Self {
                lan: inbound,
                native: inbound,
                spatial: false,
                saved_rendezvous,
            };
        }
        let count = profile
            .peers()
            .iter()
            .filter(|p| p.direction() == Direction::Outbound)
            .count();
        let base = profile.role().can_initiate();
        Self {
            lan: base
                && profile
                    .peers()
                    .iter()
                    .any(super::device_picker::supports_private_screen),
            native: base && count > 0,
            spatial: base && count >= 2,
            saved_rendezvous,
        }
    }
    fn choices(&self) -> Vec<RouteChoice> {
        [
            (self.lan, RouteChoice::Lan),
            (self.native, RouteChoice::Native),
            (self.spatial, RouteChoice::Spatial),
        ]
        .into_iter()
        .filter_map(|(enabled, route)| enabled.then_some(route))
        .collect()
    }
}

fn choose_route(
    host: bool,
    routes: RouteOptions,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<SelectedRoute> {
    let choices = routes.choices();
    ensure!(!choices.is_empty(), "No saved device supports this action");
    let options = choices
        .iter()
        .map(|choice| choice.label())
        .collect::<Vec<_>>();
    let selected = choices[pairing_form::choose(
        "HOW TO CONNECT",
        "SAVED ROUTES ONLY / PEER APPROVAL STILL REQUIRED",
        &options,
    )?];
    if selected != RouteChoice::Lan {
        let chosen =
            super::guided_rendezvous::select_or_enter(routes.saved_rendezvous.as_deref(), cb)?;
        return Ok(SelectedRoute {
            address: None,
            input: None,
            origin: Some(chosen.route),
            persist_origin: chosen.persist,
            edges: selected == RouteChoice::Spatial,
        });
    }
    let address = if host {
        Some(SocketAddr::V4(guided_host::choose_local_route(cb)?))
    } else {
        None
    };
    let port = choose_input_port(cb)?;
    ensure!(
        address.is_none_or(|address| address.port() != port),
        "Choose a different input port from the screen port"
    );
    Ok(SelectedRoute {
        address,
        input: Some(port),
        origin: None,
        persist_origin: None,
        edges: false,
    })
}

pub(super) async fn run(
    path: &Path,
    unlock: Unlock,
    host: bool,
    routes: RouteOptions,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<()> {
    super::require_graphical_environment()?;
    #[cfg(target_os = "windows")]
    ensure!(
        cfg!(feature = "wgc-preview"),
        "Guided combined Windows control requires the full WGC candidate"
    );
    let SelectedRoute {
        address,
        input,
        origin,
        persist_origin,
        edges,
    } = choose_route(host, routes, cb)?;
    if let Some(canonical) = persist_origin
        && let Ok(vault) = intralink_vault::Vault::lock(path)
        && let Ok(loaded) = vault.load(unlock.password.as_bytes())
        && unlock.verify(&loaded).is_ok()
    {
        let _ = vault.set_trusted_rendezvous(unlock.password.as_bytes(), Some(&canonical));
    }
    #[cfg(target_os = "windows")]
    {
        if host {
            super::client_host::Args::run_graphical(path, unlock, address, input, origin).await
        } else {
            super::control::run_graphical(path, unlock, input, origin, edges).await
        }
    }
    #[cfg(target_os = "linux")]
    {
        if host {
            super::client_host_x11::Args::run_graphical(path, unlock, address, input, origin).await
        } else {
            super::control_x11::Args::run_graphical(path, unlock, input, origin, edges).await
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Review {
    name: String,
    identity: String,
    route: String,
}

fn review_records<'a>(
    targets: impl Iterator<Item = (&'a Target, Option<&'a Route>)>,
    native: bool,
) -> Result<Vec<Review>> {
    let mut records = Vec::new();
    let mut identities = BTreeSet::new();
    for (target, input) in targets {
        ensure!(
            identities.insert(target.identity),
            "Duplicate CLIENT identity"
        );
        ensure!(
            target.name.len() <= 48 && !target.name.is_empty() && target.name.is_ascii(),
            "Unreviewable CLIENT label"
        );
        ensure!(
            target.mode.protocol == ViewProtocol::Bounded
                && target.mode.bound_display
                && target.mode.limits == ReceiverLimits::MAX,
            "Combined review requires v13/input3"
        );
        let route = if native {
            ensure!(
                target.route.is_none() && input.is_none(),
                "Native review cannot contain an address fallback"
            );
            "DIRECT P2P / PINNED IDENTITY ONLY".into()
        } else {
            let screen = target
                .route
                .as_ref()
                .context("Missing saved LAN screen route")?;
            let input = input.context("Missing LAN input route")?;
            let ip = screen.host().parse::<std::net::Ipv4Addr>()?;
            ensure!(
                ip.is_private()
                    && screen.host() == input.host()
                    && screen.port() != 0
                    && input.port() != 0
                    && screen.port() != input.port(),
                "Review requires distinct private LAN ports on the pinned CLIENT"
            );
            format!(
                "SCREEN {ip}:{} / INPUT {ip}:{}",
                screen.port(),
                input.port()
            )
        };
        records.push(Review {
            name: target.name.clone(),
            identity: target.identity.to_string(),
            route,
        });
    }
    ensure!(
        (1..=MAX_DEVICES).contains(&records.len()),
        "Select 1-8 paired CLIENTs"
    );
    Ok(records)
}

pub(super) fn review_base<'a>(
    targets: impl Iterator<Item = (&'a Target, Option<&'a Route>)>,
    shared: Option<&SharedRoute>,
) -> Result<()> {
    let native = shared.is_some();
    let records = review_records(targets, native)?;
    let physical = matches!(shared, Some(SharedRoute::NativeEdges(_)));
    ensure!(
        !physical || records.len() >= 2,
        "Spatial KVM requires at least two CLIENTs"
    );
    let deadline = Instant::now() + Duration::from_secs(300);
    if let Some(shared) = shared {
        match shared {
            SharedRoute::Relay(origin) | SharedRoute::NativeEdges(origin) if origin.is_native() => {
                guided_host::review_origin(origin, deadline, "INTRALINK / BASE CONTROL")?
            }
            _ => anyhow::bail!("Guided BASE requires direct native routing, no relay fallback"),
        }
    }
    const PER_PAGE: usize = 3;
    let pages = records.len().div_ceil(PER_PAGE);
    for (index, group) in records.chunks(PER_PAGE).enumerate() {
        approve_screen_page(
            deadline,
            if index + 1 == pages {
                "OPEN SAFE WORKSPACE"
            } else {
                "NEXT REVIEW"
            },
            |canvas, remaining| {
                label(
                    canvas,
                    48,
                    20,
                    "INTRALINK / SCREEN AND KEYBOARD CONTROL",
                    2,
                    ACCENT,
                );
                label(
                    canvas,
                    48,
                    49,
                    &format!("REVIEW {} / {pages}", index + 1),
                    3,
                    INK,
                );
                label(
                    canvas,
                    48,
                    85,
                    "START SCREEN AND INPUT SEPARATELY / CLIENT MUST APPROVE",
                    2,
                    MUTED,
                );
                for (row, record) in group.iter().enumerate() {
                    let y = 126 + row * 72;
                    label(canvas, 48, y, &record.name, 2, INK);
                    label(canvas, 48, y + 22, &record.identity, 2, INK);
                    label(canvas, 48, y + 44, &record.route, 2, MUTED);
                }
                label(
                    canvas,
                    48,
                    348,
                    if physical {
                        "SPATIAL PREVIEW / REVIEW LAYOUT AND ARM LOCALLY"
                    } else {
                        "INPUT STARTS SAFE / EXPLICIT ARM / F12 RELEASE / ESC CLOSE"
                    },
                    2,
                    ACCENT,
                );
                if physical {
                    label(
                        canvas,
                        48,
                        366,
                        "F12 RELEASE / ESC CLOSE / NO AUTOMATIC INPUT OWNERSHIP",
                        1,
                        MUTED,
                    );
                }
                label(
                    canvas,
                    48,
                    382,
                    &format!("RECEIVER CEILING 1080P / 60 FPS / {remaining} S LEFT"),
                    1,
                    MUTED,
                );
            },
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_vault::PairingRoute;

    #[test]
    fn route_menu_does_not_offer_incompatible_saved_routes() -> Result<()> {
        let mut profile = Profile::new(Role::Controller);
        assert!(
            RouteOptions::from_profile(&profile, false)
                .choices()
                .is_empty()
        );
        let peer = Profile::new(Role::Host).public_id();
        profile.add_peer(Peer::new_with_route(
            "native",
            peer,
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?)?;
        assert_eq!(
            RouteOptions::from_profile(&profile, false).choices(),
            vec![RouteChoice::Native]
        );
        profile.add_peer(Peer::new(
            "lan",
            Profile::new(Role::Host).public_id(),
            Direction::Outbound,
            Some(Route::new("192.168.1.20", 45100)?),
        )?)?;
        assert_eq!(
            RouteOptions::from_profile(&profile, false).choices(),
            vec![RouteChoice::Lan, RouteChoice::Native, RouteChoice::Spatial]
        );
        assert!(
            RouteOptions::from_profile(&profile, true)
                .choices()
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn unlock_fences_identity_and_role() -> Result<()> {
        let profile = Profile::new(Role::Controller);
        let unlock = Unlock::new(
            Zeroizing::new("generated-test-only".into()),
            profile.public_id(),
            Role::Controller,
        );
        unlock.verify(&profile)?;
        let wrong_id = Profile::new(Role::Controller);
        assert!(unlock.verify(&wrong_id).is_err());
        let wrong_role = Unlock::new(
            Zeroizing::new("generated-test-only".into()),
            profile.public_id(),
            Role::Host,
        );
        assert!(wrong_role.verify(&profile).is_err());
        Ok(())
    }

    #[test]
    fn guided_combined_routes_do_not_fallback_or_reuse_screen_port() -> Result<()> {
        let id = Profile::new(Role::Host).public_id();
        let saved = Peer::new(
            "client",
            id,
            Direction::Outbound,
            Some(Route::new("192.168.1.20", 45100)?),
        )?;
        let native = SharedRoute::Relay(pairing_form::rendezvous("https://relay.example.org")?);
        assert_eq!(selected_routes(&saved, Some(&native), None)?, (None, None));
        assert!(selected_routes(&saved, Some(&native), Some(45101)).is_err());
        assert!(selected_routes(&saved, None, Some(45100)).is_err());
        assert!(selected_routes(&saved, None, Some(0)).is_err());
        let (screen, input) = selected_routes(&saved, None, Some(45101))?;
        assert_eq!(screen.as_ref().map(Route::port), Some(45100));
        assert_eq!(input.as_ref().map(Route::port), Some(45101));
        let native_only = Peer::new_with_route(
            "native",
            id,
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?;
        assert!(selected_routes(&native_only, None, Some(45101)).is_err());
        assert_eq!(
            selected_routes(&native_only, Some(&native), None)?,
            (None, None)
        );
        let inbound = Peer::new("base", id, Direction::Inbound, None)?;
        assert!(selected_routes(&inbound, Some(&native), None).is_err());
        let public = Peer::new(
            "public",
            id,
            Direction::Outbound,
            Some(Route::new("8.8.8.8", 45100)?),
        )?;
        assert!(selected_routes(&public, None, Some(45101)).is_err());
        let relay_only = SharedRoute::Relay("https://relay.example.org".parse()?);
        assert!(selected_routes(&saved, Some(&relay_only), None).is_err());
        Ok(())
    }

    #[test]
    fn eight_distinct_native_targets_are_reviewed_without_addresses() -> Result<()> {
        let mut targets = (0..MAX_DEVICES)
            .map(|i| Target {
                name: format!("client-{i}"),
                identity: Profile::new(Role::Host).public_id(),
                route: None,
                mode: view_mode(),
            })
            .collect::<Vec<_>>();
        let records = review_records(targets.iter().map(|target| (target, None)), true)?;
        assert_eq!(records.len(), MAX_DEVICES);
        for (record, target) in records.iter().zip(&targets) {
            assert_eq!(record.identity, target.identity.to_string());
        }
        targets.push(Target {
            name: "one-too-many".into(),
            identity: Profile::new(Role::Host).public_id(),
            route: None,
            mode: view_mode(),
        });
        assert!(review_records(targets.iter().map(|target| (target, None)), true).is_err());
        Ok(())
    }

    #[test]
    fn guided_review_validates_complete_pins_and_routes() -> Result<()> {
        let mut target = Target {
            name: "client".into(),
            identity: Profile::new(Role::Host).public_id(),
            route: Some(Route::new("192.168.1.20", 45100)?),
            mode: view_mode(),
        };
        let input = Route::new("192.168.1.20", 45101)?;
        let rows = review_records([(&target, Some(&input))].into_iter(), false)?;
        assert_eq!(rows[0].identity, target.identity.to_string());
        assert_eq!(
            rows[0].route,
            "SCREEN 192.168.1.20:45100 / INPUT 192.168.1.20:45101"
        );
        assert!(
            review_records(
                [(&target, Some(&input)), (&target, Some(&input))].into_iter(),
                false
            )
            .is_err()
        );
        assert!(review_records([(&target, None)].into_iter(), true).is_err());
        target.route = None;
        assert_eq!(
            review_records([(&target, None)].into_iter(), true)?[0].route,
            "DIRECT P2P / PINNED IDENTITY ONLY"
        );
        target.mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded);
        assert!(review_records([(&target, None)].into_iter(), true).is_err());
        Ok(())
    }
}
