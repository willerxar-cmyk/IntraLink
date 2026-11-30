//! One foreground window; independent authorized view sessions and decoder workers.
use anyhow::{Context, Result, anyhow, ensure};
use intralink_core::{
    desktop::{CodecMode, ViewPriority},
    overview::{self, Action},
    presentation::PresentationSurface,
    telemetry::{Counters, RateSampler, SessionCounters},
    workspace::{MAX_DEVICES, WorkspacePolicy},
};
use intralink_transport::{
    bind_workspace_controller,
    desktop::{Stats, ViewMode},
    online::{RelayRoute, Scopes},
};
use intralink_vault::{Direction, Profile, Route, SessionKind, SessionVault};
use iroh::{Endpoint, EndpointId};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use std::{
    path::Path,
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{sync::oneshot, task::JoinHandle};

use super::{
    monitors,
    overview::{CardState, Overview},
    require_graphical_terminal,
    source_status::SourceStatus,
};
use crate::local::prompt_password;

const KEYS: [Key; MAX_DEVICES] = [
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F6,
    Key::F7,
    Key::F8,
];

pub(super) struct Target {
    pub(super) name: String,
    pub(super) identity: EndpointId,
    pub(super) route: Option<Route>,
    pub(super) mode: ViewMode,
}

pub(super) struct Session {
    stop: Option<oneshot::Sender<()>>,
    pub(super) task: JoinHandle<Result<Option<Stats>>>,
    pub(super) surface: Arc<Mutex<PresentationSurface>>,
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    pub(super) binding: Arc<std::sync::OnceLock<intralink_core::display_binding::DisplayBinding>>,
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    pub(super) geometry_epoch: Arc<std::sync::atomic::AtomicU64>,
    background: Arc<AtomicBool>,
    counters: Arc<SessionCounters>,
    pub(super) source_status: Arc<SourceStatus>,
    sampler: RateSampler,
    started: Instant,
    last_presented_sequence: usize,
}

impl Session {
    pub(super) fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }

    pub(super) fn set_priority(&self, priority: ViewPriority) {
        self.background
            .store(priority == ViewPriority::Background, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "workspace_eight_qualification.rs"]
mod eight_qualification;
#[cfg(all(test, feature = "gbr-qualification", target_os = "windows"))]
#[path = "workspace_gbr_qualification.rs"]
mod gbr_qualification;
#[cfg(test)]
#[path = "workspace_guided_tests.rs"]
mod guided_tests;
#[path = "workspace_worker.rs"]
mod worker;
pub(super) fn start(target: &Target, endpoint: Endpoint, priority: ViewPriority) -> Session {
    worker::start(target, endpoint, priority, None, None)
}
pub(super) fn start_online(
    target: &Target,
    endpoint: Endpoint,
    priority: ViewPriority,
    relay: intralink_transport::online::RelayRoute,
) -> Session {
    worker::start(target, endpoint, priority, Some(relay), None)
}

#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
pub(super) fn start_tailnet(
    target: &Target,
    endpoint: Endpoint,
    priority: ViewPriority,
    address: std::net::SocketAddr,
) -> Session {
    worker::start(target, endpoint, priority, None, Some(address))
}

#[derive(Clone, Copy)]
struct MonitorRect {
    x: isize,
    y: isize,
    width: usize,
    height: usize,
}

fn monitor_rect(id: Option<u32>) -> Result<MonitorRect> {
    let monitor = monitors()?
        .into_iter()
        .find(|monitor| match id {
            Some(id) => monitor.id().ok() == Some(id),
            None => monitor.is_primary().ok() == Some(true),
        })
        .context("Selected local monitor unavailable")?;
    let width = monitor
        .width()
        .map_err(|error| anyhow!("Monitor width: {error}"))? as usize;
    let height = monitor
        .height()
        .map_err(|error| anyhow!("Monitor height: {error}"))? as usize;
    ensure!(width > 0 && height > 0, "Invalid local monitor size");
    Ok(MonitorRect {
        x: monitor.x().map_err(|error| anyhow!("Monitor x: {error}"))? as isize,
        y: monitor.y().map_err(|error| anyhow!("Monitor y: {error}"))? as isize,
        width,
        height,
    })
}

fn open_window(fullscreen: bool, monitor_id: Option<u32>) -> Result<Window> {
    let rect = if fullscreen {
        Some(monitor_rect(monitor_id)?)
    } else {
        None
    };
    let (w, h) = rect.map_or((1280, 720), |r| (r.width, r.height));
    let mut window = Window::new(
        "IntraLink Workspace",
        w,
        h,
        WindowOptions {
            borderless: fullscreen,
            title: !fullscreen,
            resize: !fullscreen,
            topmost: fullscreen,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|error| anyhow!("Workspace window: {error}"))?;
    if let Some(rect) = rect {
        window.set_position(rect.x, rect.y);
    }
    // Pace after releasing the shared canvas, never while holding its lock.
    window.set_target_fps(0);
    Ok(window)
}

/// Cycle the *local* presentation monitor; never request another host display.
fn next_local_monitor(current: Option<u32>) -> Result<Option<u32>> {
    let displays = monitors()?;
    let primary = displays
        .iter()
        .find(|monitor| monitor.is_primary().ok() == Some(true))
        .and_then(|monitor| monitor.id().ok());
    let mut ids: Vec<u32> = displays
        .iter()
        .filter_map(|monitor| monitor.id().ok())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() < 2 {
        return Ok(None);
    }
    let next = current
        .or(primary)
        .and_then(|id| ids.iter().position(|candidate| *candidate == id))
        .map_or(0, |position| (position + 1) % ids.len());
    Ok(Some(ids[next]))
}

// Exercise the production window factory and overview painter without
// opening a vault, capturing the desktop, or initiating a network session.
pub fn check_native_windows() -> Result<()> {
    super::require_graphical_environment()?;
    let mut panel = Overview::new(3).context("Invalid diagnostic layout")?;
    let mut window = open_window(false, None)?;
    check_window(&mut window, &mut panel, false, None, "windowed")?;

    let primary = monitor_rect(None)?;
    let mut next = open_window(true, None)?;
    check_window(
        &mut next,
        &mut panel,
        true,
        Some((primary.width, primary.height)),
        "primary fullscreen",
    )?;
    window = next;

    if let Some(id) = next_local_monitor(None)? {
        let rect = monitor_rect(Some(id))?;
        let mut next = open_window(true, Some(id))?;
        check_window(
            &mut next,
            &mut panel,
            true,
            Some((rect.width, rect.height)),
            "secondary fullscreen",
        )?;
        window = next;
    } else {
        println!("Secondary fullscreen: skipped (one available display)");
    }

    let mut next = open_window(false, None)?;
    check_window(&mut next, &mut panel, false, None, "restored windowed")?;
    drop(window);
    println!("Native UI diagnostic passed; no capture or network session performed.");
    Ok(())
}

fn check_window(
    window: &mut Window,
    panel: &mut Overview,
    fullscreen: bool,
    expected_size: Option<(usize, usize)>,
    label: &str,
) -> Result<()> {
    panel.begin(false, fullscreen);
    for (index, name) in ["LOCAL CHECK 1", "LOCAL CHECK 2", "LOCAL CHECK 3"]
        .iter()
        .enumerate()
    {
        panel.card(index, name, index == 0, CardState::Inactive, None);
    }
    window.set_title("IntraLink | Local UI diagnostic - no screen capture");
    window
        .update_with_buffer(panel.pixels(), overview::WIDTH, overview::HEIGHT)
        .map_err(|error| anyhow!("Native diagnostic presentation: {error}"))?;
    ensure!(window.is_open(), "Diagnostic window closed");
    let size = window.get_size();
    ensure!(size.0 > 0 && size.1 > 0, "Invalid native window geometry");
    if let Some(expected) = expected_size {
        ensure!(
            size == expected,
            "{label}: expected {expected:?}, got {size:?}"
        );
    }
    println!("{label}: {} x {}, native buffer accepted", size.0, size.1);
    Ok(())
}

fn show_selection(window: &mut Window, targets: &[Target], policy: &WorkspacePolicy) {
    let slot = policy.selected();
    let name = &targets[slot].name;
    let active = if policy.is_active(slot) {
        "requested"
    } else {
        "stopped"
    };
    let title = format!(
        "IntraLink | F{}: {name} ({active}) | TAB devices, F9 toggle, F10 all-live, F11 fullscreen, F12 local display, ESC exit",
        slot + 1
    );
    window.set_title(&title);
    println!("{title}");
}

fn update_priorities(sessions: &[Option<Session>], policy: &WorkspacePolicy) {
    for (index, session) in sessions.iter().enumerate() {
        if let (Some(session), Some(priority)) = (session, policy.priority(index)) {
            session.set_priority(priority);
        }
    }
}

pub enum Targets {
    Explicit(Vec<String>, Vec<ViewMode>),
    Choose {
        limits: super::ReceiveProfileArgs,
        codec: CodecMode,
        adaptive: bool,
        negotiated: bool,
    },
    /// Explicit native screen-only workspace with no address or input route.
    Native {
        names: Option<Vec<String>>,
        mode: ViewMode,
        route: RelayRoute,
    },
}

#[derive(Clone, Copy)]
struct WindowSettings {
    fullscreen: bool,
    monitor_id: Option<u32>,
    all_live: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReviewChannel {
    Terminal,
    Graphical,
}

/// Every target is drawn from an existing outbound grant. Hold the screen
/// lane and shared profile lease until all owned sessions have closed.
pub async fn run(
    path: &Path,
    selected: Targets,
    fullscreen: bool,
    monitor_id: Option<u32>,
    all_live: bool,
) -> Result<()> {
    if let Targets::Explicit(names, modes) = &selected {
        ensure!(
            modes.len() == names.len(),
            "Missing workspace receiver profiles"
        );
        WorkspacePolicy::new(names.len(), all_live).context("Select 1-8 distinct hosts")?;
    }
    require_graphical_terminal()?;
    let vault = SessionVault::lock(path, SessionKind::Screen)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    run_loaded(
        vault,
        profile,
        selected,
        WindowSettings {
            fullscreen,
            monitor_id,
            all_live,
        },
        ReviewChannel::Terminal,
    )
    .await
}

/// Called only by the local guided home after its explicit screen action.
/// Reload under the screen lease before selecting devices, never trust a
/// stale menu snapshot across the exclusive-to-shared lock transition.
pub(super) async fn run_graphical(
    path: &Path,
    password: zeroize::Zeroizing<String>,
    expected_identity: EndpointId,
    expected_role: intralink_core::Role,
    native: Option<RelayRoute>,
) -> Result<()> {
    super::require_graphical_environment()?;
    let vault = SessionVault::lock(path, SessionKind::Screen)?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.public_id() == expected_identity
            && profile.role() == expected_role
            && profile.role().can_initiate(),
        "Local identity or role changed; unlock and review again"
    );
    if let Some(route) = &native {
        ensure!(route.is_native(), "Choose a direct native route");
    }
    let names = super::device_picker::choose_graphical_screen(&profile, native.is_some()).await?;
    let mode = ViewMode::new(
        CodecMode::Compact,
        intralink_core::adaptive::ViewProtocol::Bounded,
    );
    let selected = match native {
        Some(route) => Targets::Native {
            names: Some(names),
            mode: mode.with_display_binding(),
            route,
        },
        None => {
            let modes = vec![mode; names.len()];
            Targets::Explicit(names, modes)
        }
    };
    run_loaded(
        vault,
        profile,
        selected,
        WindowSettings {
            fullscreen: false,
            monitor_id: None,
            all_live: false,
        },
        ReviewChannel::Graphical,
    )
    .await
}

async fn run_loaded(
    vault: SessionVault,
    profile: Profile,
    selected: Targets,
    settings: WindowSettings,
    review: ReviewChannel,
) -> Result<()> {
    let WindowSettings {
        mut fullscreen,
        mut monitor_id,
        all_live,
    } = settings;
    ensure!(
        profile.role().can_initiate(),
        "This profile cannot initiate sessions"
    );
    let (names, modes, native) = match selected {
        Targets::Explicit(names, modes) => (names, modes, None),
        Targets::Choose {
            limits,
            codec,
            adaptive,
            negotiated,
        } => {
            let (names, _) =
                super::device_picker::choose(&profile, super::device_picker::Kind::Screen).await?;
            let modes = limits.workspace_modes(codec, adaptive, negotiated, &names, &[])?;
            (names, modes, None)
        }
        Targets::Native { names, mode, route } => {
            ensure!(
                route.is_native()
                    && mode.bound_display
                    && mode.protocol == intralink_core::adaptive::ViewProtocol::Bounded,
                "Native screen workspace requires direct v13"
            );
            let names = match names {
                Some(names) => names,
                None => {
                    super::device_picker::choose(&profile, super::device_picker::Kind::NativeScreen)
                        .await?
                        .0
                }
            };
            WorkspacePolicy::new(names.len(), all_live).context("Select 1-8 distinct hosts")?;
            let modes = vec![mode; names.len()];
            (names, modes, Some(route))
        }
    };
    ensure!(
        names.len() == modes.len(),
        "Missing workspace receiver profiles"
    );
    let mut policy =
        WorkspacePolicy::new(names.len(), all_live).context("Select 1-8 distinct hosts")?;
    let mut targets: Vec<Target> = Vec::with_capacity(names.len());
    for (name, mode) in names.iter().zip(modes) {
        let peer = profile.peer(name, Direction::Outbound)?;
        let identity = peer.identity()?;
        ensure!(
            !targets.iter().any(|target| target.identity == identity),
            "Duplicate workspace host"
        );
        targets.push(Target {
            name: name.clone(),
            identity,
            route: if native.is_some() { None } else {
                Some(peer.route().context("Address route required; choose explicit native-workspace for identity-only pairing")?.clone())
            },
            mode,
        });
    }
    // The graphical review must finish before deriving the session key,
    // creating the workspace window or binding any network endpoint.
    if review == ReviewChannel::Graphical {
        super::screen_review::approve(&targets, native.as_ref())?;
    } else if let Some(route) = &native {
        println!("Selected native screen-only rendezvous: {route}");
        for target in &targets {
            println!("{} ({})", target.name, target.identity);
        }
        crate::local::approve(
            "Start these read-only native v13 sessions? The selected HTTPS rendezvous sees public identities and encrypted connection metadata. No input, address fallback or automatic reconnect.",
        )?;
    }
    let secret = profile.secret_key();
    drop(profile);
    let mut overview_panel =
        Overview::new(targets.len()).context("Invalid device overview layout")?;
    let mut window = open_window(fullscreen, monitor_id)?;
    println!(
        "Each Host must locally authorize its own view session. No automatic reconnect or input control."
    );
    for (index, target) in targets.iter().enumerate() {
        println!(
            "F{}: {} (receiver ceiling {}p/{} FPS)",
            index + 1,
            target.name,
            target.mode.limits.height(),
            target.mode.limits.fps()
        );
    }
    let Some(endpoint) = worker::register_viewer(
        &mut window,
        secret,
        native.as_ref(),
        review == ReviewChannel::Graphical,
    )
    .await?
    else {
        return Ok(());
    };
    let open_session = |target: &Target, priority| {
        if let Some(route) = &native {
            start_online(target, endpoint.clone(), priority, route.clone())
        } else {
            start(target, endpoint.clone(), priority)
        }
    };
    let mut sessions: Vec<Option<Session>> = targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            Some(open_session(
                target,
                policy.priority(index).expect("Initially active"),
            ))
        })
        .collect();
    show_selection(&mut window, &targets, &policy);
    let black = [0u32; 4];
    let mut presented: Option<(usize, usize, (usize, usize), bool)> = None;
    let mut banner_pixels = Vec::new();
    // The guided home begins with the actual per-device waiting/live
    // overview instead of an unexplained black screen.
    let mut overview_open = review == ReviewChannel::Graphical;
    let mut last_overview_paint: Option<Instant> = None;
    let mut last_metrics_sample = Instant::now();
    let mut click = super::local_click::ReleaseClick::<Action>::default();
    let result = async {
        while window.is_open() {
            let tick = Instant::now();
            let mut overview_dirty = false;
            // Local overview actions require a complete focused gesture.
            let at=if overview_open {
                window.get_unscaled_mouse_pos(MouseMode::Discard)
                    .and_then(|point| overview::map_point(window.get_size(),point))
                    .and_then(|(x,y)|overview_panel.layout.hit(x,y))
            } else { None };
            let action=click.step(overview_open && window.is_active(),window.get_mouse_down(MouseButton::Left),at);
            if window.is_key_pressed(Key::Escape, KeyRepeat::No) {
                if overview_open && review==ReviewChannel::Terminal {
                    overview_open = false;
                    overview_panel.clear();
                    presented = None;
                } else { break; }
            }
            if window.is_key_pressed(Key::Tab, KeyRepeat::No) {
                overview_open = !overview_open;
                overview_panel.clear();
                presented = None;
                overview_dirty = true;
            }
            if let Some(Action::Focus(index)) = action {
                policy.select(index);
                overview_open = false;
                overview_panel.clear();
                presented = None;
                show_selection(&mut window, &targets, &policy);
            }
            if action == Some(Action::Back) {
                overview_open = false;
                overview_panel.clear();
                presented = None;
            }
            for (index, key) in KEYS.iter().copied().take(targets.len()).enumerate() {
                if window.is_key_pressed(key, KeyRepeat::No) && policy.select(index) {
                    show_selection(&mut window, &targets, &policy);
                    overview_open = false;
                    overview_panel.clear();
                    presented = None;
                }
            }
            let selected = policy.selected();
            let toggle = match action {
                Some(Action::Toggle(index)) => Some(index),
                _ if window.is_key_pressed(Key::F9, KeyRepeat::No) => Some(selected),
                _ => None,
            };
            if let Some(index) = toggle {
                overview_panel.invalidate(index);
                if policy.is_active(index) {
                    policy.set_active(index, false);
                    if let Some(session) = &mut sessions[index] { session.stop(); }
                } else if sessions[index].is_none() {
                    policy.set_active(index, true);
                    sessions[index] = Some(open_session(&targets[index], policy.priority(index).expect("Active slot")));
                } else { println!("Wait for the previous session to close before starting another."); }
                show_selection(&mut window, &targets, &policy);
                if index == selected { presented = None; }
                overview_dirty = true;
            }
            if action == Some(Action::Mode) || window.is_key_pressed(Key::F10, KeyRepeat::No) {
                policy.set_all_live(!policy.all_live());
                println!("All active devices at full authorized profile: {}", policy.all_live());
                overview_dirty = true;
            }
            if action == Some(Action::Fullscreen) || window.is_key_pressed(Key::F11, KeyRepeat::No) {
                // Recreate only the local window. Network sessions and decoded surfaces stay alive.
                match open_window(!fullscreen, monitor_id) {
                    Ok(next) => {
                        fullscreen = !fullscreen;
                        window = next;
                        show_selection(&mut window, &targets, &policy);
                        presented = None;
                        overview_dirty = true;
                    }
                    Err(error) => eprintln!("Cannot change fullscreen; keeping existing window: {error:#}"),
                }
            }
            if window.is_key_pressed(Key::F12, KeyRepeat::No) {
                if !fullscreen {
                    println!("Enter fullscreen with F11 before changing the local display.");
                } else {
                    match next_local_monitor(monitor_id).and_then(|next| {
                        next.map(|id| open_window(true, Some(id)).map(|window| (id, window))).transpose()
                    }) {
                        Ok(Some((id, next))) => {
                            monitor_id = Some(id);
                            window = next;
                            show_selection(&mut window, &targets, &policy);
                            presented = None;
                            overview_dirty = true;
                        }
                        Ok(None) => println!("No additional local display available."),
                        Err(error) => eprintln!("Cannot move fullscreen; keeping existing window: {error:#}"),
                    }
                }
            }
            update_priorities(&sessions, &policy);
            for (index, slot) in sessions.iter_mut().enumerate() {
                if slot.as_ref().is_some_and(|session| session.task.is_finished()) {
                    let session = slot.take().expect("Finished slot exists");
                    let result = session.task.await;
                    match result {
                        Ok(Ok(Some(stats))) => println!("{}: completed, {} changed / {} unchanged / {} no-update records", targets[index].name, stats.frames, stats.repeats, stats.no_updates),
                        Ok(Ok(None)) => println!("{}: disconnected locally", targets[index].name),
                        Ok(Err(error)) => eprintln!("{}: {error:#}", targets[index].name),
                        Err(error) => eprintln!("{}: task failed: {error}", targets[index].name),
                    }
                    policy.set_active(index, false);
                    overview_panel.invalidate(index);
                    overview_dirty = true;
                    if index == selected {
                        presented = None;
                        if review == ReviewChannel::Graphical { overview_open = true; }
                        show_selection(&mut window, &targets, &policy);
                    }
                }
            }
            // Sample local observations once per second, not every UI tick.
            if last_metrics_sample.elapsed() >= Duration::from_secs(1) {
                last_metrics_sample = Instant::now();
                for session in sessions.iter_mut().flatten() {
                    let _ = session.sampler.sample(session.started.elapsed(), session.counters.snapshot());
                }
                if !overview_open && policy.is_active(selected)
                    && let Some(rate) = sessions[selected].as_ref().and_then(|session| session.sampler.latest())
                {
                    let status = if sessions[selected].as_ref().is_some_and(|s| s.source_status.notice_due()) {
                        " | LAST FRAME / NO NEW SAMPLE"
                    } else { "" };
                    window.set_title(&format!("IntraLink | F{}: {}{} | RX {:.0} DEC {:.0} VIEW {:.0} FPS | {:.1} payload Mbps | TAB devices", selected + 1, targets[selected].name, status, rate.received_fps, rate.decoded_fps, rate.presented_fps, rate.payload_mbps));
                }
            }
            if overview_open {
                // Reuse the cached thumbnail if no new decoded sequence exists
                // or the decoder currently owns the lock. Never preserve pixels
                // after invalidation, disconnection or slot reuse.
                if overview_dirty || last_overview_paint.is_none_or(|last| last.elapsed() >= Duration::from_millis(100)) {
                    overview_panel.begin(policy.all_live(), fullscreen);
                    for (index, target) in targets.iter().enumerate() {
                        let previous = overview_panel.sequence(index);
                        let (snapshot, retain) = if policy.is_active(index) {
                            if let Some(session) = &sessions[index] {
                                match session.surface.try_lock() {
                                    Ok(surface) if !surface.is_invalidated() => (surface.snapshot_after(previous), previous > 0),
                                    Err(TryLockError::WouldBlock) => (None, true),
                                    _ => (None, false),
                                }
                            } else { (None, false) }
                        } else { (None, false) };
                        let state = if !policy.is_active(index) {
                            if sessions[index].is_some() { CardState::Closing } else { CardState::Inactive }
                        } else if let Some(ref image) = snapshot { CardState::Live(image) }
                        else if retain { CardState::Retain }
                        else { CardState::Waiting };
                        let rates = sessions[index].as_ref().and_then(|session| session.sampler.latest());
                        let notice = sessions[index].as_ref().is_some_and(|session| session.source_status.notice_due());
                        overview_panel.card_with_status(index, &target.name, selected == index, state, rates, notice);
                    }
                    last_overview_paint = Some(Instant::now());
                    window.update_with_buffer(overview_panel.pixels(), overview::WIDTH, overview::HEIGHT)
                        .map_err(|error| anyhow!("Workspace overview: {error}"))?;
                } else { window.update(); }
                tokio::time::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(tick.elapsed())).await;
                continue;
            }
            last_overview_paint = None;
            let size = window.get_size();
            let notice = sessions[selected].as_ref().is_some_and(|session| session.source_status.notice_due());
            // Take an immutable reference under the short lock. The potentially
            // blocking native presentation happens after that lock is released.
            let snapshot = if policy.is_active(selected)
                && let Some(session) = &sessions[selected]
                && let Ok(surface) = session.surface.try_lock()
            {
                if surface.is_invalidated() { presented = None; }
                let previous = presented.filter(|(slot, _, old_size, old_notice)| *slot == selected && *old_size == size && *old_notice == notice)
                    .map_or(0, |(_, sequence, _, _)| sequence);
                surface.snapshot_after(previous)
            } else { None };
            if let Some(snapshot) = snapshot {
                let (width, height) = snapshot.dimensions();
                let presenting = Instant::now();
                let visible = if notice {
                    super::overview::last_frame_banner(snapshot.pixels(), (width, height), &mut banner_pixels)?;
                    &banner_pixels[..]
                } else { snapshot.pixels() };
                window.update_with_buffer(visible, width, height)
                    .map_err(|error| anyhow!("Workspace display: {error}"))?;
                if let Some(session) = &mut sessions[selected]
                    && snapshot.sequence() > session.last_presented_sequence
                {
                    session.counters.presented(presenting.elapsed());
                    session.last_presented_sequence = snapshot.sequence();
                }
                presented = Some((selected, snapshot.sequence(), size, notice));
            } else {
                if presented.is_none() {
                    window.update_with_buffer(&black, 2, 2).map_err(|error| anyhow!("Workspace display: {error}"))?;
                } else { window.update(); }
            }
            tokio::time::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(tick.elapsed())).await;
        }
        Ok::<(), anyhow::Error>(())
    }.await;
    // Signal all stops before joining any task; one slow host cannot delay other stops.
    for session in sessions.iter_mut().flatten() {
        session.stop();
    }
    for session in sessions.into_iter().flatten() {
        match session.task.await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => eprintln!("Workspace shutdown: {error:#}"),
            Err(error) => eprintln!("Workspace shutdown task: {error}"),
        }
    }
    endpoint.close().await;
    drop(vault);
    result
}
