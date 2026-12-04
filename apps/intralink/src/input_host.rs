//! Common consent, pinned peer, bounded input transport and release lifecycle.
use crate::discovery::{Advertisement, Protocol};
#[cfg(target_os = "windows")]
use crate::input_ui::topology_store;
use crate::local::{approve, prompt_password};
use anyhow::{Result, ensure};
#[cfg(target_os = "linux")]
use intralink_core::display_binding::DisplayBinding;
use intralink_core::input::MAX_SECONDS;
#[cfg(target_os = "windows")]
use intralink_core::input::{Event, Record};
#[cfg(target_os = "windows")]
use intralink_core::input_cue::{ArrivalGate, CueAction};
#[cfg(target_os = "windows")]
use intralink_core::physical_edge::PhysicalScreen;
#[cfg(target_os = "windows")]
use intralink_input_win::{EntryPortal, PortalPhase, PortalStyle, physical_primary};
use intralink_transport::input::{Delivery, bind_input, serve_input};
#[cfg(target_os = "linux")]
use intralink_transport::input::{bind_input_bound, serve_input_bound};
#[cfg(target_os = "windows")]
use intralink_transport::input::{bind_input_geometry, serve_input_geometry};
use intralink_vault::{Direction, SessionKind, SessionVault};
#[cfg(target_os = "windows")]
use std::time::Instant;
use std::{net::SocketAddr, path::Path, time::Duration};
use tokio::{sync::mpsc, time::sleep};

const POLL: Duration = Duration::from_millis(8);

/// Only explicit private IPv4 LANs. No public bind or loopback injection.
pub(super) fn private_lan(address: SocketAddr) -> bool {
    matches!(address.ip(), std::net::IpAddr::V4(ip) if ip.is_private()) && address.port() != 0
}

#[cfg(target_os = "windows")]
struct LocalInput {
    indicator: minifb::Window,
    session: WindowsInput,
}

/// The approved host owns this sink on its local UI thread. No listener,
/// consent, screen authority, or window is created by the sink.
#[cfg(target_os = "windows")]
pub(crate) struct WindowsInput {
    native: intralink_input_win::NativeInput,
    portal: Option<ArrivalCue>,
    badge: Option<LocalControlBadge>,
}

#[cfg(target_os = "windows")]
struct LocalControlBadge {
    surface: intralink_input_win::ControlBadge,
    active: bool,
    connected: bool,
}

#[cfg(target_os = "windows")]
struct ArrivalCue {
    surface: EntryPortal,
    screen: PhysicalScreen,
    gate: ArrivalGate,
}

#[cfg(target_os = "windows")]
impl LocalInput {
    fn open(portal: Option<(PortalStyle, PhysicalScreen)>) -> Result<Self> {
        let indicator = super::input_ui::window(
            "IntraLink: INPUT SHARING - close or focus + ESC to STOP",
            460,
            80,
            true,
            0x00b92436,
        )?;
        ensure!(indicator.is_open(), "Local input indicator closed");
        Ok(Self {
            indicator,
            session: WindowsInput::new(portal)?,
        })
    }

    fn poll(&mut self) -> Result<bool> {
        self.indicator.update();
        let visible = self.indicator.is_open()
            && intralink_input_win::indicator_visible(self.indicator.get_window_handle() as usize)
            && !(self.indicator.is_active() && self.indicator.is_key_down(minifb::Key::Escape));
        self.session.poll(visible)?;
        Ok(visible)
    }

    fn apply(&mut self, record: Record) -> Result<()> {
        self.session.apply(record)
    }

    fn release_all(&mut self) -> Result<()> {
        self.session.release_all()
    }
}

#[cfg(target_os = "windows")]
impl WindowsInput {
    pub(crate) fn new(portal: Option<(PortalStyle, PhysicalScreen)>) -> Result<Self> {
        Ok(Self {
            native: intralink_input_win::NativeInput::default(),
            portal: portal.and_then(|(style, screen)| match EntryPortal::new(style) {
                Ok(surface) => Some(ArrivalCue {
                    surface,
                    screen,
                    gate: ArrivalGate::default(),
                }),
                Err(error) => {
                    eprintln!("Optional transition cue unavailable: {error:#}");
                    None
                }
            }),
            badge: intralink_input_win::ControlBadge::new()
                .ok()
                .map(|surface| LocalControlBadge {
                    surface,
                    active: false,
                    connected: false,
                }),
        })
    }

    pub(crate) fn set_remote_connected(&mut self, connected: bool) {
        if let Some(badge) = self.badge.as_mut() {
            badge.connected = connected;
            if !connected && !badge.active {
                badge.surface.hide();
            } else if let Ok(screen) = intralink_input_win::primary_monitor_bounds() {
                let _ = badge.surface.set_controlling(
                    badge.connected || badge.active,
                    screen,
                    Instant::now(),
                );
            }
        }
    }

    pub(crate) fn poll(&mut self, visible: bool) -> Result<()> {
        if let Some(cue) = self.portal.as_mut() {
            if visible {
                if let Err(error) = cue.surface.poll(Instant::now()) {
                    eprintln!("Optional transition cue disabled: {error:#}");
                    self.portal = None;
                }
            } else {
                cue.surface.hide();
                cue.gate = ArrivalGate::default();
            }
        }
        if let Some(badge) = self.badge.as_mut() {
            if visible && (badge.active || badge.connected) {
                if let Ok(screen) = intralink_input_win::primary_monitor_bounds()
                    && let Err(error) = badge.surface.set_controlling(true, screen, Instant::now())
                {
                    eprintln!("Local control side badge disabled: {error:#}");
                    self.badge = None;
                }
            } else {
                badge.surface.hide();
            }
        }
        Ok(())
    }

    pub(crate) fn apply(&mut self, record: Record) -> Result<()> {
        self.native.apply(record)?;
        if let Some(badge) = self.badge.as_mut() {
            match record.event {
                Event::Activate => {
                    badge.active = true;
                    if let Ok(screen) = intralink_input_win::primary_monitor_bounds() {
                        let _ = badge.surface.set_controlling(true, screen, Instant::now());
                    }
                }
                Event::Deactivate => {
                    badge.active = false;
                    if !badge.connected {
                        badge.surface.hide();
                    }
                }
                Event::End => {
                    badge.active = false;
                    badge.connected = false;
                    badge.surface.hide();
                }
                _ => {}
            }
        }
        if let Some(cue) = self.portal.as_mut() {
            let result = match cue.gate.accepted(record.event) {
                CueAction::None => Ok(()),
                CueAction::Hide => {
                    cue.surface.hide();
                    Ok(())
                }
                CueAction::Arrive(x, y) => {
                    cue.surface
                        .begin_phase(cue.screen, x, y, PortalPhase::Arrival, Instant::now())
                }
                CueAction::Released(x, y) => cue.surface.begin_phase(
                    cue.screen,
                    x,
                    y,
                    PortalPhase::Departure,
                    Instant::now(),
                ),
            };
            // A visual failure must never turn an accepted native event,
            // especially a release, into a failed ACK or new authority.
            if let Err(error) = result {
                eprintln!("Optional transition cue disabled: {error:#}");
                self.portal = None;
            }
        }
        Ok(())
    }

    pub(crate) fn release_all(&mut self) -> Result<()> {
        if let Some(cue) = self.portal.as_mut() {
            cue.surface.hide();
            cue.gate = ArrivalGate::default();
        }
        if let Some(badge) = self.badge.as_mut() {
            badge.active = false;
            badge.connected = false;
            badge.surface.hide();
        }
        self.native.release_all()
    }
}

#[cfg(target_os = "linux")]
type LocalInput = intralink_input_x11::NativeInput;

#[cfg(target_os = "windows")]
const CONSENT: &str = "Allow this paired controller to operate the current Windows user desktop for this session? The visible red window stops access; close it or focus it and press Escape. Do not use elevated, sensitive or unattended desktops.";
#[cfg(target_os = "linux")]
const CONSENT: &str = "Allow this paired controller to operate the current local X11 desktop for this session? Keep the red stop window fully visible. Click it or press a key in it to stop. Closing, hiding or obscuring it stops access. Only a single-monitor X11 login is supported. Do not use privileged, sensitive or unattended desktops.";

pub(super) async fn run(
    path: &Path,
    address: SocketAddr,
    controller: &str,
    seconds: u16,
    advertise_lan: bool,
    #[cfg(target_os = "linux")] bound_display: bool,
    #[cfg(target_os = "windows")] display_geometry: bool,
    #[cfg(target_os = "windows")] entry_portal: Option<PortalStyle>,
    #[cfg(target_os = "linux")] entry_portal: Option<intralink_input_x11::PortalStyle>,
) -> Result<()> {
    ensure!(
        private_lan(address),
        "Input preview requires an explicit private IPv4 LAN address"
    );
    ensure!(
        (1..=MAX_SECONDS).contains(&seconds),
        "Invalid input duration"
    );
    let vault = SessionVault::lock(path, SessionKind::Input)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(profile.role().can_receive(), "Profile cannot receive input");
    let peer = profile.peer(controller, Direction::Inbound)?.identity()?;
    let secret = profile.secret_key();
    drop(profile);
    println!(
        "Controller: {controller} ({peer})\nInput-only session: primary display, keyboard, mouse, wheel; no screen stream."
    );
    if advertise_lan {
        println!(
            "LAN announcement exposes this public identity and private IP/port, not a grant. Only the approved BASE can authenticate."
        );
    }
    #[cfg(target_os = "windows")]
    let observed = if display_geometry {
        let observed = topology_store::observe_base()?;
        let d = observed.display;
        println!(
            "Input/2 shares the approved primary display metadata only with {controller}: {}x{}, {}% scale, {} degrees rotation. Geometry changes stop the session.",
            d.width, d.height, d.scale, d.rotation
        );
        Some(observed)
    } else {
        None
    };
    #[cfg(target_os = "windows")]
    let portal = if let Some(style) = entry_portal {
        let observed =
            observed.ok_or_else(|| anyhow::anyhow!("Arrival portal requires input/2"))?;
        let screen = physical_primary()?;
        ensure!(
            screen.size() == (observed.display.width, observed.display.height),
            "Physical monitor and approved geometry disagree"
        );
        println!(
            "Show a small translucent, click-through arrival cue on this primary desktop after the first accepted pointer move of each activation ({style:?}). No capture or cursor hiding."
        );
        Some((style, screen))
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let approved_x11 = if bound_display {
        ensure!(
            !advertise_lan,
            "Bound input uses the paired private route; no input/1 announcement"
        );
        let observation = intralink_input_x11::observe_primary()?;
        println!(
            "Input/3 will share this session-scoped native coordinate assertion only with {controller}.\n{}\nThis does not approve video or assert toolkit DPI. Display changes stop input.",
            observation.describe()
        );
        Some(observation)
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    if let Some(style) = entry_portal {
        ensure!(bound_display, "X11 entry cue requires bound display");
        println!(
            "Local arrival/release cue: {}. Decorative only; skips the stop window. No new input or screen permission.",
            style.label()
        );
    }
    approve(CONSENT)?;
    // Native initialization and the visible local stop control must succeed
    // before a listening endpoint can be opened.
    #[cfg(target_os = "windows")]
    let mut native = LocalInput::open(portal)?;
    #[cfg(target_os = "linux")]
    let mut native = match approved_x11 {
        Some(observation) => LocalInput::open_bound(observation)?,
        None => LocalInput::open()?,
    };
    ensure!(native.poll()?, "Local input indicator is not ready");
    #[cfg(target_os = "linux")]
    native.enable_entry_portal(entry_portal.unwrap_or_default());
    #[cfg(target_os = "windows")]
    let endpoint = if let Some(observed) = observed {
        ensure!(
            topology_store::observe_base()? == observed,
            "Primary display changed before session; approve again"
        );
        bind_input_geometry(secret, address).await?
    } else {
        bind_input(secret, address).await?
    };
    #[cfg(target_os = "linux")]
    let binding = if let Some(observation) = approved_x11 {
        native.verify_bound()?;
        let nonce = *iroh::SecretKey::generate().public().as_bytes();
        Some(
            DisplayBinding::new(nonce, observation.monitor, observation.display)
                .ok_or_else(|| anyhow::anyhow!("Invalid approved X11 binding"))?,
        )
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let endpoint = if binding.is_some() {
        bind_input_bound(secret, address).await?
    } else {
        bind_input(secret, address).await?
    };
    #[cfg(target_os = "windows")]
    let protocol = if display_geometry {
        Protocol::InputGeometry
    } else {
        Protocol::Input
    };
    #[cfg(target_os = "linux")]
    let protocol = Protocol::Input;
    let advertisement = if advertise_lan {
        match Advertisement::for_protocol(endpoint.id(), address, protocol) {
            Ok(advertisement) => Some(advertisement),
            Err(error) => {
                endpoint.close().await;
                return Err(error.context("Could not advertise approved input listener"));
            }
        }
    } else {
        None
    };
    let (sender, mut receiver) = mpsc::channel::<Delivery>(1);
    let listener = endpoint.clone();
    let mut task = tokio::spawn(async move {
        #[cfg(target_os = "windows")]
        if let Some(observed) = observed {
            return serve_input_geometry(&listener, peer, seconds, sender, observed.display).await;
        }
        #[cfg(target_os = "linux")]
        if let Some(binding) = binding {
            return serve_input_bound(&listener, peer, seconds, sender, binding).await;
        }
        serve_input(&listener, peer, seconds, sender).await
    });
    #[cfg(target_os = "windows")]
    let mut last_geometry_check = Instant::now();
    #[cfg(target_os = "windows")]
    let mut check_geometry = |force: bool| -> Result<()> {
        if let Some(observed) = observed
            && (force || last_geometry_check.elapsed() >= Duration::from_millis(500))
        {
            ensure!(
                topology_store::observe_base()? == observed,
                "Primary display changed; input session stopped"
            );
            if let Some((_, screen)) = portal {
                ensure!(
                    physical_primary()? == screen,
                    "Physical destination monitor changed; input stopped"
                );
            }
            last_geometry_check = Instant::now();
        }
        Ok(())
    };
    println!(
        "Input listener active for {controller}. Local approval is session-specific; no video."
    );
    let local = async {
        loop {
            if !native.poll()? || task.is_finished() { break; }
            #[cfg(target_os = "windows")]
            check_geometry(false)?;
            tokio::select! {
                biased;
                delivery = receiver.recv() => {
                    let Some(delivery) = delivery else { break; };
                    if !native.poll()? || task.is_finished() || delivery.accepted.is_closed() { break; }
                    #[cfg(target_os = "windows")]
                    check_geometry(delivery.record.event == Event::Activate)?;
                    if !native.poll()? || task.is_finished() || delivery.accepted.is_closed() { break; }
                    let applied = native.apply(delivery.record);
                    let failed = applied.is_err();
                    if delivery.accepted.send(applied).is_err() || failed {
                        anyhow::bail!("Input acceptance failed; closing session");
                    }
                }
                _ = sleep(POLL) => {}
            }
        }
        Ok::<(), anyhow::Error>(())
    }.await;
    // Cancel producer and discard queued deliveries before releasing owned
    // input. The vault remains locked until endpoint closure and cleanup.
    let completed = task.is_finished();
    if !completed {
        task.abort();
    }
    drop(receiver);
    let released = native.release_all();
    let joined = (&mut task).await;
    endpoint.close().await;
    if let Some(advertisement) = advertisement {
        advertisement.stop().await;
    }
    local?;
    released?;
    if completed {
        joined??;
    }
    println!("Input session closed. Owned held input released.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "windows")]
    #[test]
    fn arrival_cue_is_once_per_activation_and_never_retriggered_by_motion() {
        let mut gate = ArrivalGate::default();
        let motion = Event::Move { x: 10, y: 20 };
        assert_eq!(gate.accepted(motion), CueAction::None);
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Heartbeat), CueAction::None);
        assert_eq!(gate.accepted(motion), CueAction::Arrive(10, 20));
        assert_eq!(gate.accepted(motion), CueAction::None);
        assert_eq!(
            gate.accepted(Event::Deactivate),
            CueAction::Released(10, 20)
        );
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::End), CueAction::Hide);
        assert_eq!(gate.accepted(motion), CueAction::None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn release_cue_uses_only_last_accepted_move_and_never_survives_end() {
        let mut gate = ArrivalGate::default();
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(
            gate.accepted(Event::Move { x: 1, y: 2 }),
            CueAction::Arrive(1, 2)
        );
        assert_eq!(gate.accepted(Event::Move { x: 3, y: 4 }), CueAction::None);
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Released(3, 4));
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(
            gate.accepted(Event::Move { x: 5, y: 6 }),
            CueAction::Arrive(5, 6)
        );
        assert_eq!(gate.accepted(Event::End), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Move { x: 7, y: 8 }), CueAction::None);
    }

    #[test]
    fn input_preview_rejects_public_loopback_and_wildcard_routes() {
        assert!(private_lan("192.168.1.20:45100".parse().unwrap()));
        assert!(!private_lan("127.0.0.1:45100".parse().unwrap()));
        assert!(!private_lan("0.0.0.0:45100".parse().unwrap()));
        assert!(!private_lan("1.1.1.1:45100".parse().unwrap()));
        assert!(!private_lan("192.168.1.20:0".parse().unwrap()));
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "input_x11_bound_tests.rs"]
mod x11_bound_tests;
