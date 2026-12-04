//! Guided, owner-operated LAN or native direct screen sharing for a paired CLIENT.
//! Enumerate local interfaces and display metadata only before approval.
//! Never bind a socket, start capture or expose an input capability until
//! the corresponding, explicitly reviewed screen session is authorized.
use super::{
    CaptureBackend, HostDisplay, StreamOptions, monitors,
    pairing::{ACCENT, INK, MUTED, label},
    pairing_form::{self, Kind},
    screen_review::approve_screen_page,
    share_runtime::{self, ApprovedShare, ShareRoute},
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    Role,
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig},
    display_binding::DisplayBinding,
    display_geometry::Display,
    pair_card::DEFAULT_PORT,
};
use intralink_transport::online::RelayRoute;
use intralink_vault::{Direction, Peer, Profile, SessionKind, SessionVault};
use iroh::EndpointId;
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const DURATION: u64 = 3600;
const HEIGHT: u16 = 1080;
const FPS: u32 = 60;
const QUALITY: u8 = 75;

fn private_addresses(observed: impl IntoIterator<Item = (IpAddr, bool, bool)>) -> Vec<Ipv4Addr> {
    observed
        .into_iter()
        .filter_map(|(ip, up, p2p)| match ip {
            IpAddr::V4(ip) if up && !p2p && ip.is_private() => Some(ip),
            _ => None,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn local_addresses() -> Result<Vec<Ipv4Addr>> {
    let interfaces =
        if_addrs::get_if_addrs().context("Cannot enumerate local network interfaces")?;
    Ok(private_addresses(interfaces.into_iter().map(|iface| {
        (iface.ip(), iface.is_oper_up(), iface.is_p2p())
    })))
}

pub(super) fn verify_local_route(local: SocketAddr) -> Result<()> {
    let SocketAddr::V4(address) = local else {
        anyhow::bail!("Select a private IPv4 address");
    };
    ensure!(
        address.port() != 0 && local_addresses()?.contains(address.ip()),
        "Approved local LAN address is no longer available; select it again"
    );
    Ok(())
}

/// Same chooser for the signed LAN invitation and the later actual listener.
/// Enumeration is read-only, and never probes or attempts remote connectivity.
pub(super) fn choose_local_route(cb: &mut Option<arboard::Clipboard>) -> Result<SocketAddrV4> {
    let addresses = local_addresses()?;
    ensure!(
        !addresses.is_empty(),
        "No active private IPv4 interface; connect to your local network"
    );
    let mut labels = addresses
        .iter()
        .map(|ip| format!("{ip}:{DEFAULT_PORT} / LOCAL NETWORK"))
        .collect::<Vec<_>>();
    labels.push("USE ANOTHER PORT / ADVANCED".into());
    let selected = pairing_form::choose_list(
        "SELECT THIS DEVICE NETWORK",
        "USE THE CLIENT ADDRESS SAVED ON YOUR BASE",
        &labels,
    )?;
    let address = if let Some(ip) = addresses.get(selected) {
        SocketAddrV4::new(*ip, DEFAULT_PORT)
    } else {
        let value = pairing_form::entry(
            "LOCAL NETWORK ADDRESS",
            "ENTER AN ACTIVE PRIVATE IPV4 / PORT OPTIONAL",
            Kind::PrivateRoute,
            cb,
        )?;
        pairing_form::private_route(&value).context("Invalid local address")?
    };
    verify_local_route(address.into())?;
    Ok(address)
}

fn inbound_peers(profile: &Profile) -> Vec<&Peer> {
    if !profile.role().can_receive() {
        return Vec::new();
    }
    profile
        .peers()
        .iter()
        .filter(|peer| peer.direction() == Direction::Inbound)
        .collect()
}

pub(super) fn select_base(profile: &Profile) -> Result<(String, EndpointId)> {
    let peers = inbound_peers(profile);
    let labels = peers
        .iter()
        .map(|peer| {
            let id = peer.identity()?.to_string();
            Ok(format!("{} / ID {}", peer.name(), &id[56..]))
        })
        .collect::<Result<Vec<_>>>()?;
    let index = pairing_form::choose_list(
        "CHOOSE THE APPROVED BASE",
        "SAVED BASE DEVICES / NOT CONNECTED",
        &labels,
    )?;
    let peer = peers.get(index).context("Unknown selected BASE")?;
    Ok((peer.name().to_owned(), peer.identity()?))
}

fn display_label(display: &HostDisplay) -> String {
    let (w, h) = display.size();
    let (x, y) = display.origin();
    format!("DISPLAY {} / {w} X {h} / X {x} Y {y}", display.id())
}

fn select_display() -> Result<HostDisplay> {
    let mut displays = Vec::new();
    let mut ids = BTreeSet::new();
    for monitor in monitors()? {
        let id = monitor
            .id()
            .map_err(|e| anyhow::anyhow!("Display ID: {e}"))?;
        ensure!(ids.insert(id), "Ambiguous display identity");
        displays.push(HostDisplay::select(id)?);
    }
    review_displays(displays)
}

fn review_displays(mut displays: Vec<HostDisplay>) -> Result<HostDisplay> {
    ensure!(
        !displays.is_empty(),
        super::session_notice::NoActiveLocalDisplay
    );
    displays.sort_by_key(HostDisplay::id);
    let labels = displays.iter().map(display_label).collect::<Vec<_>>();
    let selected = pairing_form::choose_list(
        "CHOOSE THE SCREEN TO SHARE",
        "ONLY THE SELECTED ENTIRE DISPLAY WILL BE SHARED",
        &labels,
    )?;
    let display = displays.remove(selected);
    display.verify()?;
    Ok(display)
}

/// Native guided sharing is initially exposed only with the Windows
/// interactive-desktop guard. Portable/X11 must qualify a corresponding
/// guard before the home offers native hosting.
pub(super) fn native_available() -> bool {
    cfg!(all(
        target_os = "windows",
        feature = "input-preview",
        feature = "wgc-preview"
    ))
}

pub(super) fn native_geometry(display: &HostDisplay) -> Result<Display> {
    #[cfg(all(
        target_os = "windows",
        feature = "input-preview",
        feature = "wgc-preview"
    ))]
    {
        let observed = crate::input_ui::topology_store::observe_base()?;
        ensure!(
            observed.monitor == display.id()
                && display.size()
                    == (
                        u32::from(observed.display.width),
                        u32::from(observed.display.height)
                    ),
            "Native sharing requires the reviewed primary display"
        );
        display.verify()?;
        Ok(observed.display)
    }
    #[cfg(not(all(
        target_os = "windows",
        feature = "input-preview",
        feature = "wgc-preview"
    )))]
    {
        let _ = display;
        anyhow::bail!("Native guided sharing is unavailable in this build")
    }
}

fn select_native_display() -> Result<HostDisplay> {
    ensure!(
        native_available(),
        "Native guided sharing is unavailable in this build"
    );
    let mut primary = None;
    for monitor in monitors()? {
        if monitor.is_primary().map_err(|e| anyhow::anyhow!("{e}"))? {
            ensure!(primary.is_none(), "Ambiguous primary display");
            primary = Some(monitor.id().map_err(|e| anyhow::anyhow!("{e}"))?);
        }
    }
    let display = HostDisplay::select(primary.context("No primary display")?)?;
    native_geometry(&display)?;
    Ok(display)
}

fn reviewed_origin(origin: &RelayRoute) -> Result<String> {
    let canonical = origin.to_string();
    ensure!(
        origin.is_native() && pairing_form::rendezvous(&canonical)? == *origin,
        "Unreviewable native origin"
    );
    Ok(canonical)
}

pub(super) fn review_origin(origin: &RelayRoute, deadline: Instant, heading: &str) -> Result<()> {
    let canonical = reviewed_origin(origin)?;
    approve_screen_page(deadline, "NEXT REVIEW", |canvas, remaining| {
        label(canvas, 48, 20, heading, 2, ACCENT);
        label(canvas, 48, 49, "REVIEW INTERNET DIRECT P2P", 3, INK);
        label(canvas, 48, 99, "TRUSTED HTTPS RENDEZVOUS", 2, INK);
        for (index, row) in canonical.as_bytes().chunks(72).enumerate() {
            label(
                canvas,
                48,
                140 + index * 18,
                std::str::from_utf8(row).expect("validated ASCII origin"),
                2,
                INK,
            );
        }
        label(
            canvas,
            48,
            306,
            "SERVICE SEES PUBLIC IDS AND ENCRYPTED BOOTSTRAP METADATA",
            1,
            MUTED,
        );
        label(
            canvas,
            48,
            332,
            "DIRECT IP REQUIRED / NO RELAY FALLBACK",
            2,
            ACCENT,
        );
        label(
            canvas,
            48,
            382,
            &format!("REVIEW EXPIRES IN {remaining} S"),
            1,
            MUTED,
        );
    })
}

fn select_backend() -> Result<CaptureBackend> {
    #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
    {
        let selected = pairing_form::choose(
            "CHOOSE SCREEN CAPTURE",
            "SELECT A BACKEND / NO AUTOMATIC FALLBACK",
            &[
                "WINDOWS GPU SCALING / RECOMMENDED",
                "WINDOWS GRAPHICS CAPTURE",
                "PORTABLE SNAPSHOT / COMPATIBILITY",
            ],
        )?;
        Ok(match selected {
            0 => CaptureBackend::WgcGpu,
            1 => CaptureBackend::Wgc,
            _ => CaptureBackend::Snapshot,
        })
    }
    #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
    {
        Ok(CaptureBackend::Snapshot)
    }
}

fn select_duration() -> Result<u64> {
    let selected = pairing_form::choose(
        "SESSION DURATION CEILING",
        "STOP ANYTIME WITH ESC OR THE RED INDICATOR",
        &[
            "60 MINUTES / STANDARD SESSION",
            "15 MINUTES / SHORT SESSION",
            "5 MINUTES / QUICK CHECK",
        ],
    )?;
    Ok(match selected {
        0 => DURATION,
        1 => 900,
        _ => 300,
    })
}

#[cfg(test)]
fn profile_config() -> Result<VideoConfig> {
    profile_config_for(DURATION)
}

fn profile_config_for(seconds: u64) -> Result<VideoConfig> {
    Ok(VideoConfig::new(HEIGHT, FPS, QUALITY, seconds)
        .context("Invalid guided screen profile")?
        .with_mode(CodecMode::Compact))
}

struct ShareReview<'a> {
    name: &'a str,
    peer: EndpointId,
    route_label: String,
    display: &'a HostDisplay,
    backend: CaptureBackend,
    config: VideoConfig,
}
fn render_review(canvas: &mut [u32], review: &ShareReview<'_>, remaining: u64) {
    let display = review.display;
    let (width, height) = display.size();
    let (x, y) = display.origin();
    label(canvas, 48, 20, "INTRALINK / SHARE MY SCREEN", 2, ACCENT);
    label(canvas, 48, 49, "REVIEW SCREEN SHARING", 3, INK);
    label(
        canvas,
        48,
        88,
        "ONE READ-ONLY SESSION / NO KEYBOARD OR MOUSE ACCESS",
        2,
        MUTED,
    );
    label(canvas, 48, 126, &format!("BASE / {}", review.name), 2, INK);
    label(canvas, 48, 150, &review.peer.to_string(), 2, INK);
    label(canvas, 48, 184, &review.route_label, 2, INK);
    label(
        canvas,
        48,
        218,
        &format!("DISPLAY {} / {width} X {height}", display.id()),
        2,
        INK,
    );
    label(
        canvas,
        48,
        242,
        &format!("POSITION X {x} Y {y} / ROTATION {}", display.rotation()),
        2,
        MUTED,
    );
    label(
        canvas,
        48,
        270,
        &format!(
            "{:?} / {}P / {} FPS MAX / {} SEC",
            review.backend,
            review.config.height(),
            review.config.fps(),
            review.config.seconds()
        ),
        2,
        INK,
    );
    label(
        canvas,
        48,
        306,
        "THE ENTIRE DISPLAY WILL BE VISIBLE TO THIS BASE.",
        2,
        INK,
    );
    label(
        canvas,
        48,
        332,
        "CLOSE PRIVATE WINDOWS FIRST. THE BASE MAY SAVE WHAT IT SEES.",
        2,
        INK,
    );
    label(
        canvas,
        48,
        382,
        &format!("CLICK THE SHARING INDICATOR OR ESC TO STOP / {remaining} S LEFT"),
        1,
        MUTED,
    );
}

/// Called only after the local home unlock/choice. Reopen under an exclusive
/// screen capability lease before selecting the actual current pinned grant.
pub(super) async fn run(
    path: &Path,
    password: Zeroizing<String>,
    expected_identity: EndpointId,
    expected_role: Role,
    native: Option<RelayRoute>,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<()> {
    super::require_graphical_environment()?;
    let vault = SessionVault::lock(path, SessionKind::Screen)?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.public_id() == expected_identity
            && profile.role() == expected_role
            && profile.role().can_receive(),
        "Local identity or role changed; unlock again"
    );
    let (name, peer) = select_base(&profile)?;
    let (local, display, geometry) = if let Some(origin) = &native {
        let display = select_native_display()?;
        let geometry = native_geometry(&display)?;
        ensure!(origin.is_native(), "Direct native route required");
        (None, display, Some(geometry))
    } else {
        (Some(choose_local_route(cb)?), select_display()?, None)
    };
    let config = profile_config_for(select_duration()?)?;
    let backend = if native.is_some() {
        // The guarded initial native path is explicitly WGC, never snapshot
        // or automatic fallback when Windows capture cannot start.
        CaptureBackend::Wgc
    } else {
        select_backend()?
    };
    backend.validate()?;
    display.verify()?;
    if let Some(local) = local {
        verify_local_route(local.into())?;
    }
    let route_label = if let Some(geometry) = geometry {
        format!(
            "DIRECT P2P / V13 / PRIMARY DISPLAY / {}% SCALE",
            geometry.scale
        )
    } else {
        format!(
            "LOCAL ADDRESS / {}",
            local.context("Missing reviewed LAN address")?
        )
    };
    let deadline = Instant::now() + Duration::from_secs(300);
    if let Some(origin) = &native {
        review_origin(origin, deadline, "INTRALINK / SHARE MY SCREEN")?;
    }
    let review = ShareReview {
        name: &name,
        peer,
        route_label,
        display: &display,
        backend,
        config,
    };
    approve_screen_page(deadline, "START SHARING", |canvas, remaining| {
        render_review(canvas, &review, remaining)
    })?;
    display.verify()?;
    let route = match (local, native, geometry) {
        (Some(local), None, None) => {
            verify_local_route(local.into())?;
            ShareRoute::Lan(local.into())
        }
        (None, Some(origin), Some(geometry)) => {
            ensure!(
                native_geometry(&display)? == geometry,
                "Reviewed display geometry changed"
            );
            let nonce = *iroh::SecretKey::generate().public().as_bytes();
            let binding = DisplayBinding::new(nonce, display.id(), geometry)
                .context("Invalid reviewed display binding")?;
            ShareRoute::Native { origin, binding }
        }
        _ => anyhow::bail!("Invalid reviewed route"),
    };
    let secret = profile.secret_key();
    drop(profile);
    // The actual existing screen engine rechecks the local display/address,
    // presents a visible stop window, and authenticates the pinned BASE before
    // requesting the first real capture. Never starts an input service.
    share_runtime::run(
        vault,
        ApprovedShare {
            peer,
            secret,
            route,
            display,
            config,
            backend,
            options: StreamOptions {
                fixed_quality: false,
                protocol: ViewProtocol::Bounded,
                pipeline: false,
                precise_pacing: false,
            },
            guided: true,
        },
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_display_inventory_has_actionable_guidance() {
        let error = review_displays(Vec::new())
            .err()
            .expect("An empty display inventory cannot be reviewed");
        assert_eq!(
            super::super::session_notice::guidance(&error),
            (
                "NO ACTIVE LOCAL DISPLAY",
                "CONNECT AN ACTIVE DISPLAY BEFORE SHARING",
            )
        );
    }

    #[test]
    fn local_interface_filter_excludes_unusable_and_deduplicates() -> Result<()> {
        let rows = [
            ("192.168.2.4", true, false),
            ("10.0.0.1", true, false),
            ("192.168.2.4", true, false),
            ("172.16.0.2", false, false),
            ("10.2.0.3", true, true),
            ("8.8.8.8", true, false),
            ("127.0.0.1", true, false),
            ("169.254.1.2", true, false),
            ("100.64.0.2", true, false),
            ("fd00::1", true, false),
            ("0.0.0.0", true, false),
        ]
        .into_iter()
        .map(|(value, up, p2p)| Ok((value.parse::<IpAddr>()?, up, p2p)))
        .collect::<Result<Vec<_>>>()?;
        assert_eq!(
            private_addresses(rows),
            vec![Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(192, 168, 2, 4)]
        );
        assert!(verify_local_route("127.0.0.1:45100".parse()?).is_err());
        assert!(verify_local_route("0.0.0.0:45100".parse()?).is_err());
        assert!(verify_local_route("192.168.1.1:0".parse()?).is_err());
        Ok(())
    }
    #[test]
    #[ignore = "requires actual local interfaces and display metadata; no screen capture"]
    fn native_display_and_interface_review_presents_without_capture() -> Result<()> {
        use intralink_core::overview::{HEIGHT, WIDTH};
        use minifb::{Window, WindowOptions};
        super::super::require_graphical_environment()?;
        let addresses = local_addresses()?;
        ensure!(!addresses.is_empty(), "No local private address available");
        let local = SocketAddrV4::new(addresses[0], DEFAULT_PORT);
        verify_local_route(local.into())?;
        let displays = monitors()?;
        let monitor = displays
            .iter()
            .find(|m| m.is_primary().ok() == Some(true))
            .context("Missing actual primary display")?;
        let display = HostDisplay::select(monitor.id().map_err(|e| anyhow::anyhow!("{e}"))?)?;
        display.verify()?;
        let base = Profile::new(Role::Controller);
        let review = ShareReview {
            name: "generated-base",
            peer: base.public_id(),
            route_label: format!("LOCAL ADDRESS / {local}"),
            display: &display,
            backend: CaptureBackend::Snapshot,
            config: profile_config()?,
        };
        let mut window = Window::new(
            "IntraLink | Generated share review test",
            WIDTH,
            HEIGHT,
            WindowOptions::default(),
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        window.set_target_fps(30);
        let mut pixels = vec![0x101923; WIDTH * HEIGHT];
        render_review(&mut pixels, &review, 299);
        for _ in 0..8 {
            window
                .update_with_buffer(&pixels, WIDTH, HEIGHT)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            ensure!(window.is_open(), "Generated share review closed");
        }
        println!(
            "GUIDED_HOST_NATIVE_REVIEW_PASS local_interfaces={} displays={} submissions=8 capture=false",
            addresses.len(),
            displays.len()
        );
        Ok(())
    }

    #[test]
    fn native_review_requires_canonical_direct_origin() -> Result<()> {
        let raw = "https://relay.example.org:8443";
        let relay: RelayRoute = raw.parse()?;
        assert!(reviewed_origin(&relay).is_err());
        let native = pairing_form::rendezvous(raw)?;
        let canonical = reviewed_origin(&native)?;
        assert_eq!(canonical, native.to_string());
        assert_eq!(
            canonical
                .as_bytes()
                .chunks(72)
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            canonical.as_bytes()
        );
        assert!(pairing_form::rendezvous("http://relay.example.org").is_err());
        assert!(pairing_form::rendezvous("https://relay.example.org/private").is_err());
        Ok(())
    }

    #[test]
    fn inbound_scope_and_media_defaults_are_explicit() -> Result<()> {
        let mut host = Profile::new(Role::Host);
        let base = Profile::new(Role::Controller);
        assert!(inbound_peers(&host).is_empty());
        host.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        assert_eq!(inbound_peers(&host)[0].identity()?, base.public_id());
        assert!(inbound_peers(&base).is_empty());
        let cfg = profile_config()?;
        assert_eq!(
            (
                cfg.height(),
                cfg.fps(),
                cfg.seconds(),
                cfg.quality(),
                cfg.mode()
            ),
            (1080, 60, 3600, 75, CodecMode::Compact)
        );
        assert_eq!(profile_config_for(900)?.seconds(), 900);
        assert_eq!(profile_config_for(300)?.seconds(), 300);
        Ok(())
    }
}
