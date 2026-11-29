//! Guided, owner-operated LAN screen sharing for a paired CLIENT.
//! Enumerate local interfaces and display metadata only before approval.
//! Never bind a socket, start capture or expose an input capability until
//! the corresponding, explicitly reviewed screen session is authorized.
use super::{
    CaptureBackend, HostDisplay, StreamOptions, monitors,
    pairing::{ACCENT, INK, MUTED, label},
    pairing_form::{self, Kind},
    screen_review::approve_screen_page,
    share_runtime::{self, ApprovedShare},
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    Role,
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig},
    pair_card::DEFAULT_PORT,
};
use intralink_vault::{Direction, Peer, Profile, SessionKind, SessionVault};
use iroh::EndpointId;
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const DURATION: u64 = 300;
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

fn select_base(profile: &Profile) -> Result<(String, EndpointId)> {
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

fn select_backend() -> Result<CaptureBackend> {
    #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
    {
        let selected = pairing_form::choose(
            "CHOOSE SCREEN CAPTURE",
            "SELECT A BACKEND / NO AUTOMATIC FALLBACK",
            &[
                "WINDOWS GRAPHICS CAPTURE",
                "PORTABLE SNAPSHOT",
                "WINDOWS GPU SCALING",
            ],
        )?;
        Ok(match selected {
            0 => CaptureBackend::Wgc,
            1 => CaptureBackend::Snapshot,
            _ => CaptureBackend::WgcGpu,
        })
    }
    #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
    {
        Ok(CaptureBackend::Snapshot)
    }
}

fn profile_config() -> Result<VideoConfig> {
    Ok(VideoConfig::new(HEIGHT, FPS, QUALITY, DURATION)
        .context("Invalid guided screen profile")?
        .with_mode(CodecMode::Compact))
}

struct ShareReview<'a> {
    name: &'a str,
    peer: EndpointId,
    local: SocketAddrV4,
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
    label(
        canvas,
        48,
        184,
        &format!("LOCAL ADDRESS / {}", review.local),
        2,
        INK,
    );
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
    let local = choose_local_route(cb)?;
    let display = select_display()?;
    let config = profile_config()?;
    let backend = select_backend()?;
    backend.validate()?;
    display.verify()?;
    verify_local_route(local.into())?;
    let review = ShareReview {
        name: &name,
        peer,
        local,
        display: &display,
        backend,
        config,
    };
    approve_screen_page(
        Instant::now() + Duration::from_secs(300),
        "START SHARING",
        |canvas, remaining| render_review(canvas, &review, remaining),
    )?;
    display.verify()?;
    verify_local_route(local.into())?;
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
            local: local.into(),
            display,
            config,
            backend,
            options: StreamOptions {
                fixed_quality: false,
                protocol: ViewProtocol::Bounded,
                pipeline: false,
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
            local,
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
            (1080, 60, 300, 75, CodecMode::Compact)
        );
        Ok(())
    }
}
