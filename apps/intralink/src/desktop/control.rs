//! One foreground window, two independent explicitly approved capabilities.
//! All native input is window-scoped. Video decode and input ACKs use the
//! existing independent workers, transports, identities and leases.
#[path = "control_canvas.rs"]
mod canvas;
#[path = "control_gate.rs"]
mod gate;
use self::{
    canvas::{Action, Canvas, Chrome, Click, InputState, Lane},
    gate::{Decision, Gate, TargetRegion},
};
use super::{
    device_picker::{self, Kind},
    workspace::{self, Session, Target},
};
use crate::{
    input_slots::{Slot, start_bound_slot, start_slot},
    input_ui::{Snapshot, desktop_key, local_buttons},
    local::prompt_password,
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    desktop::ViewPriority,
    display_binding::{DisplayBinding, same_session},
    display_geometry::Display,
    input::{Event, Key as RemoteKey},
};
use intralink_transport::{bind_workspace_controller, desktop::ViewMode};
use intralink_vault::{Direction, Route, SessionKind, SessionVault};
use iroh::{Endpoint, SecretKey};
use minifb::{Key, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::TryLockError,
    time::{Duration, Instant},
};
use tokio::time::sleep;
#[cfg(test)]
use tokio::{sync::oneshot, time::timeout};

const TICK: Duration = Duration::from_millis(8);
const PRESENT: Duration = Duration::from_millis(16);

#[path = "control_lanes.rs"]
mod lanes;
use lanes::{InputLane, OnlineBase, ScreenLane};

#[path = "control_workspace.rs"]
mod multi;

fn pointer(window: &Window) -> Option<(usize, usize)> {
    canvas::map_window(
        window.get_size(),
        window.get_unscaled_mouse_pos(MouseMode::Discard)?,
    )
}
fn stop_key(window: &Window) -> bool {
    window.is_key_down(Key::F12) || window.is_key_down(Key::Escape)
}
fn neutral(window: &Window) -> bool {
    window.get_keys().is_empty()
        && local_buttons(window).is_empty()
        && window
            .get_scroll_wheel()
            .is_none_or(|(x, y)| x == 0.0 && y == 0.0)
}
fn keys(window: &Window) -> Result<BTreeSet<RemoteKey>> {
    window
        .get_keys()
        .into_iter()
        .map(|k| desktop_key(k).context("Unsupported or reserved key; control released"))
        .collect()
}

/// A release is safe even when focus is already lost. Unlike activation,
/// it never consumes UI input or requires a focused pointer. If its bounded
/// ACK fails, the caller aborts only the input worker and closes its endpoint.
async fn release(slot: &Slot, window: &mut Window, event: Event) -> Result<()> {
    slot.release_confirmed(window, event).await
}

struct Viewer {
    canvas: Canvas,
    screen: ScreenLane,
    input: InputLane,
    gate: Gate,
    snapshot: Snapshot,
    click: Click,
    frame: Option<(usize, usize)>,
    frame_epoch: u64,
    sequence: usize,
    bound_mode: bool,
    workspace: bool,
    open_overview: bool,
    unsafe_input: bool,
    verified: bool,
    // A second explicit click confirms monitor matching. No source identity
    // attestation is implied by input/2 metadata or by the video pixels.
    verify_pending: bool,
    last_chrome: Option<Chrome>,
    last_placeholder: Option<(Lane, Option<Display>)>,
    painted_region: Option<TargetRegion>,
    last_present: Instant,
}
impl Viewer {
    fn new() -> Self {
        Self::with_canvas(Canvas::new())
    }
    fn with_canvas(canvas: Canvas) -> Self {
        Self {
            canvas,
            screen: ScreenLane::new(),
            input: InputLane::new(),
            gate: Gate::default(),
            snapshot: Snapshot::default(),
            click: Click::default(),
            frame: None,
            frame_epoch: 0,
            sequence: 0,
            bound_mode: false,
            workspace: false,
            open_overview: false,
            unsafe_input: false,
            verified: false,
            verify_pending: false,
            last_chrome: None,
            last_placeholder: None,
            painted_region: None,
            last_present: Instant::now(),
        }
    }
    fn clear_match(&mut self) {
        self.verified = false;
        self.verify_pending = false;
    }
    fn clear_frame(&mut self) {
        self.frame = None;
        self.frame_epoch = 0;
        self.sequence = 0;
        self.clear_match();
        self.last_placeholder = None;
        self.painted_region = None;
    }
    fn matched(&self) -> bool {
        if self.bound_mode {
            same_session(self.screen.binding(), self.input.binding())
        } else {
            self.verified
        }
    }
    fn desired_region(&self, window: &Window) -> Option<TargetRegion> {
        let display = self.input.display()?;
        let video = if self.screen.live()
            && self.matched()
            && !self.screen.stale()
            && self.frame_epoch != 0
            && self.screen.geometry_epoch() == self.frame_epoch
        {
            Some(self.frame?)
        } else if self.screen.status.can_start() {
            None
        } else {
            return None;
        };
        let rect = match video {
            Some(size) => canvas::video_region(size, display)?,
            None => canvas::input_region(display)?,
        };
        Some(TargetRegion {
            rect,
            display,
            video,
            video_epoch: if video.is_some() { self.frame_epoch } else { 0 },
            binding: self.input.binding(),
            window: window.get_size(),
        })
    }
    fn region(&self, window: &Window) -> Option<TargetRegion> {
        self.desired_region(window)
            .filter(|region| self.painted_region == Some(*region))
    }
    fn chrome(&self, window: &Window) -> Chrome {
        Chrome {
            screen: self.screen.status,
            input: self.input.status,
            state: self.gate.state(),
            verified: self.matched(),
            bound_mode: self.bound_mode,
            verify_pending: self.verify_pending,
            verify_allowed: !self.bound_mode
                && self.screen.live()
                && self.frame.is_some()
                && !self.screen.stale()
                && self.input.display().is_some(),
            arm_allowed: self.desired_region(window).is_some(),
            stale: self.screen.stale(),
            display: self.input.display(),
            workspace: self.workspace,
        }
    }
    async fn disarm(&mut self, window: &mut Window) {
        let active = self.gate.state() == InputState::Active;
        self.gate.clear();
        self.snapshot = Snapshot::default();
        self.click = Click::default();
        if active {
            let result = match &self.input.slot {
                Some(slot) => release(slot, window, Event::Deactivate).await,
                None => Err(anyhow::anyhow!("Active input worker disappeared")),
            };
            if let Err(e) = result {
                self.unsafe_input = true;
                eprintln!("Release failed; ending input only: {e:#}");
                self.input.close(true).await;
            }
        }
    }
    async fn activate(&mut self, window: &mut Window, target: TargetRegion) -> Result<()> {
        let slot = self
            .input
            .slot
            .as_ref()
            .context("Input listener not ready")?;
        ensure!(
            neutral(window) && intralink_input_win::neutral_for_handoff(),
            "Release local keys/buttons before control"
        );
        let screen = &self.screen;
        let guard = |w: &Window| {
            !stop_key(w)
                && neutral(w)
                && intralink_input_win::neutral_for_handoff()
                && w.get_size() == target.window
                && pointer(w)
                    .and_then(|p| canvas::normalized(target.rect, p))
                    .is_some()
                && slot.display() == Some(target.display)
                && slot.binding() == target.binding
                && (!self.bound_mode
                    || target.video.is_none()
                    || same_session(screen.binding(), slot.binding()))
                && (target.video.is_none()
                    || screen.live()
                        && !screen.stale()
                        && target.video_epoch != 0
                        && screen.geometry_epoch() == target.video_epoch)
        };
        slot.confirmed_guarded(Event::Activate, window, guard)
            .await?;
        // A moved pointer must use the current reviewed content position,
        // not an obsolete position from the first ACK wait.
        let entry = pointer(window)
            .and_then(|p| canvas::normalized(target.rect, p))
            .context("Pointer left control region")?;
        slot.confirmed_guarded(
            Event::Move {
                x: entry.0,
                y: entry.1,
            },
            window,
            guard,
        )
        .await?;
        ensure!(
            self.gate.acknowledge(target),
            "Control arm changed before acknowledgment"
        );
        self.snapshot = Snapshot::default();
        Ok(())
    }
    async fn handle(
        &mut self,
        action: Action,
        window: &mut Window,
        target: &Target,
        route: Option<&Route>,
        secret: &SecretKey,
    ) -> Result<bool> {
        if action != Action::Verify {
            self.verify_pending = false;
        }
        match action {
            Action::Close => return Ok(false),
            Action::Devices if self.workspace => {
                self.disarm(window).await;
                self.open_overview = true;
            }
            Action::Devices
            | Action::Select(_)
            | Action::Layout
            | Action::Map
            | Action::Physical => return Ok(true),
            Action::Screen => {
                self.disarm(window).await;
                self.clear_frame();
                if self.screen.status.open() {
                    self.screen.stop();
                } else if self.screen.status.can_start() {
                    self.screen.start(target, secret).await?;
                }
            }
            Action::Input => {
                self.disarm(window).await;
                self.clear_match();
                if self.input.status.open() {
                    self.input.end(window).await;
                } else if self.input.status.can_start() {
                    self.input.start(target, route, secret).await?;
                }
            }
            Action::Verify => {
                if self.bound_mode {
                    return Ok(true);
                }
                if self.verified {
                    self.clear_match();
                } else if self.verify_pending {
                    self.verified = true;
                    self.verify_pending = false;
                } else {
                    self.verify_pending = true;
                }
            }
            Action::Arm => {
                if self.gate.state() != InputState::Safe {
                    self.disarm(window).await;
                } else if let Some(region) = self.region(window)
                    && neutral(window)
                {
                    self.gate.arm(region);
                }
            }
        }
        Ok(true)
    }

    fn refresh_media(&mut self) -> Result<bool> {
        if !self.screen.status.open() {
            if self.frame.is_some() {
                self.clear_frame();
            }
            return Ok(false);
        }
        let Some(worker) = self.screen.worker.as_ref() else {
            return Ok(false);
        };
        let (invalid, frame, epoch) = match worker.surface.try_lock() {
            Ok(surface) => (
                surface.is_invalidated(),
                surface.snapshot_after(self.sequence),
                worker
                    .geometry_epoch
                    .load(std::sync::atomic::Ordering::Acquire),
            ),
            Err(TryLockError::WouldBlock) => (false, None, 0),
            Err(TryLockError::Poisoned(_)) => (true, None, 0),
        };
        if invalid {
            self.screen.stop();
            self.clear_frame();
            return Ok(false);
        }
        let Some(frame) = frame else {
            return Ok(false);
        };
        let geometry = frame.dimensions();
        if epoch == 0 {
            return Ok(false);
        }
        if self.frame != Some(geometry) || self.frame_epoch != epoch {
            self.clear_match();
        }
        self.canvas.frame(&frame)?;
        self.frame = Some(geometry);
        self.frame_epoch = epoch;
        self.sequence = frame.sequence();
        self.screen.status = Lane::Live;
        self.last_placeholder = None;
        Ok(true)
    }

    async fn tick(
        &mut self,
        window: &mut Window,
        target: &Target,
        route: Option<&Route>,
        secret: &SecretKey,
    ) -> Result<bool> {
        if !window.is_open() {
            return Ok(false);
        }
        // A finished/failed video worker can no longer support direct
        // image control. Release input before awaiting screen cleanup.
        if self
            .screen
            .worker
            .as_ref()
            .is_some_and(|w| w.task.is_finished())
        {
            self.disarm(window).await;
            self.clear_frame();
        }
        self.input.reap().await;
        self.screen.reap().await;
        if self.input.display().is_none() {
            if self.gate.state() == InputState::Active {
                self.unsafe_input = true;
            }
            self.gate.clear();
            self.snapshot = Snapshot::default();
            self.clear_match();
        }
        if !self.screen.status.open() && self.frame.is_some() {
            self.clear_frame();
        }
        if self.screen.stale() {
            self.clear_match();
        }
        if !window.is_active() {
            self.verify_pending = false;
        }

        let before = self.region(window);
        let new_frame = if self.last_present.elapsed() >= PRESENT {
            self.refresh_media()?
        } else {
            false
        };
        // Never change the coordinate mapping under an active or pending
        // control. Release first, then show the changed frame/placeholder.
        if self.gate.state() != InputState::Safe
            && (before.is_none() || self.desired_region(window) != before)
        {
            self.disarm(window).await;
        }
        let state = self.chrome(window);
        let mut dirty = new_frame
            || self
                .painted_region
                .is_some_and(|p| p.window != window.get_size());
        if self.last_chrome != Some(state) {
            self.click = Click::default();
            self.canvas.chrome(&target.name, state);
            self.last_chrome = Some(state);
            dirty = true;
        }
        if self.frame.is_none() {
            let key = (self.screen.status, self.input.display());
            if self.last_placeholder != Some(key) {
                self.canvas.placeholder(key.0, key.1);
                self.last_placeholder = Some(key);
                dirty = true;
            }
        }
        // Exactly one normal event pump per tick. ACK waits intentionally
        // pump only to validate neutral state and stop/focus guards.
        if dirty {
            window
                .update_with_buffer(&self.canvas.pixels, canvas::WIDTH, canvas::HEIGHT)
                .map_err(|e| anyhow::anyhow!("Unified viewer: {e}"))?;
            self.last_present = Instant::now();
            self.painted_region = self.desired_region(window);
        } else {
            window.update();
        }
        if !window.is_open() || window.is_key_down(Key::Escape) {
            return Ok(false);
        }
        if !window.is_active() {
            self.verify_pending = false;
        }
        let region = self.region(window);
        let decision = self.gate.decide(
            region,
            pointer(window),
            window.is_active(),
            neutral(window),
            stop_key(window),
        );
        match decision {
            Decision::Release => self.disarm(window).await,
            Decision::Activate(_) => {
                let region = region.context("Missing armed region")?;
                if let Err(e) = self.activate(window, region).await {
                    eprintln!("Activation failed: {e:#}");
                    self.unsafe_input = true;
                    self.gate.clear();
                    self.snapshot = Snapshot::default();
                    self.input.close(true).await;
                }
            }
            Decision::Forward(position) => {
                let slot = self
                    .input
                    .slot
                    .as_ref()
                    .context("Missing active input worker")?;
                match keys(window) {
                    Ok(current) => {
                        if let Err(e) = self
                            .snapshot
                            .forward_with_keys(window, slot, position, current)
                        {
                            eprintln!("Input forwarding failed: {e:#}");
                            self.unsafe_input = true;
                            self.gate.clear();
                            self.snapshot = Snapshot::default();
                            self.input.close(true).await;
                        }
                    }
                    Err(e) => {
                        eprintln!("{e:#}");
                        self.disarm(window).await;
                    }
                }
            }
            Decision::Idle => {}
        }
        if self.gate.state() != InputState::Active {
            let chrome = self.chrome(window);
            // Only interact with the controls that were actually displayed.
            let left = window.get_mouse_down(MouseButton::Left);
            let local = window.is_active()
                && !stop_key(window)
                && window.get_keys().is_empty()
                && !window.get_mouse_down(MouseButton::Right)
                && !window.get_mouse_down(MouseButton::Middle);
            let displayed = self.last_chrome == Some(chrome);
            if let Some(action) =
                self.click
                    .step(local && displayed, left, chrome.hit(pointer(window)))
                && !self.handle(action, window, target, route, secret).await?
            {
                return Ok(false);
            }
        } else {
            self.click = Click::default();
        }
        Ok(true)
    }
}

pub(crate) async fn run(
    path: &Path,
    device: Vec<String>,
    choose: bool,
    input_port: Option<u16>,
    mode: ViewMode,
    relay: Option<intralink_transport::online::RelayRoute>,
    tailnet_mode: super::tailnet::Mode,
) -> Result<()> {
    let tailnet = tailnet_mode.enabled();
    let edges = tailnet_mode.edges();
    ensure!(
        !edges || tailnet || relay.as_ref().is_some_and(|r| r.is_native()),
        "Remote KVM needs Tailnet or native direct mode"
    );
    ensure!(
        (choose && device.is_empty())
            || (!choose && (1..=intralink_core::workspace::MAX_DEVICES).contains(&device.len())),
        "Select 1-8 paired CLIENTs"
    );
    ensure!(
        device.iter().collect::<BTreeSet<_>>().len() == device.len(),
        "Duplicate CLIENT selection"
    );
    ensure!(
        !edges || choose || device.len() >= 2,
        "Remote edge preview requires at least two selected CLIENTs"
    );
    super::require_graphical_terminal()?;
    ensure!(
        usize::from(relay.is_some()) + usize::from(input_port.is_some()) + usize::from(tailnet)
            == 1,
        "Select exactly one LAN, relay or Tailnet route"
    );
    ensure!(
        relay.is_none() && !tailnet || mode.bound_display,
        "Online preview requires bound display"
    );
    ensure!(
        input_port.is_none_or(|p| p != 0),
        "Input port must be nonzero"
    );
    let tailnet_status = if tailnet {
        Some(super::tailnet::Status::read().await?)
    } else {
        None
    };
    let shared_route = if let Some(status) = &tailnet_status {
        Some(super::shared_route::SharedRoute::Tailnet {
            address: std::net::SocketAddrV4::new(status.local, 0),
            edges,
        })
    } else {
        relay.map(|r| {
            if edges {
                super::shared_route::SharedRoute::NativeEdges(r)
            } else {
                super::shared_route::SharedRoute::Relay(r)
            }
        })
    };
    // Fixed nonblocking order. These leases also serialize the legacy
    // separate desktop commands and forbid any profile mutation.
    let screen_vault = SessionVault::lock(path, SessionKind::Screen)?;
    let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
    let password = prompt_password()?;
    let profile = screen_vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.role().can_initiate(),
        "Profile cannot initiate sessions"
    );
    let names = if choose {
        let (names, _) = device_picker::choose(
            &profile,
            Kind::Control {
                native: shared_route
                    .as_ref()
                    .is_some_and(crate::desktop::shared_route::SharedRoute::native_peer),
            },
        )
        .await?;
        names
    } else {
        device
    };
    ensure!(
        (1..=intralink_core::workspace::MAX_DEVICES).contains(&names.len()),
        "Select 1-8 paired CLIENTs"
    );
    ensure!(
        !edges || names.len() >= 2,
        "Remote edge preview requires at least two selected CLIENTs"
    );
    let mut targets = Vec::new();
    let mut identities = BTreeSet::new();
    for name in names {
        let peer = profile.peer(&name, Direction::Outbound)?;
        let (route, input_route) =
            super::shared_route::selected_routes(peer, shared_route.as_ref(), input_port)?;
        if let Some(status) = &tailnet_status {
            status.peer(route.as_ref().context("Tailnet address route missing")?)?;
        }
        let identity = peer.identity()?;
        ensure!(identities.insert(identity), "Duplicate CLIENT identity");
        targets.push((
            Target {
                name,
                identity,
                route,
                mode,
            },
            input_route,
        ));
    }
    let secret = profile.secret_key();
    drop(profile);
    if let Some(shared) = &shared_route {
        for (target, _) in &targets {
            println!(
                "ONLINE CLIENT: {} ({}) / {}",
                target.name,
                target.identity,
                super::shared_route::address_label(target.route.as_ref())
            );
        }
        crate::local::approve(&format!(
            "ONLINE BASE: {} selected CLIENT(s) via {shared}. The network operator may see connection metadata; QUIC peer authentication and encryption remain end-to-end. No alternate route or LAN fallback. Each CLIENT must approve its capabilities locally. F12 releases; Escape closes.",
            targets.len()
        ))?;
    }
    if targets.len() > 1 {
        return multi::run(path, targets, &secret, shared_route).await;
    }
    let (target, input_route) = targets.pop().context("Missing selected CLIENT")?;
    if shared_route.is_none() {
        println!(
            "CLIENT: {} ({})\nScreen route: {}\nInput route: {}\nStarts SAFE; click each capability separately. CLIENT must approve both. F12 releases; Escape closes.",
            target.name,
            target.identity,
            super::shared_route::address_label(target.route.as_ref()),
            super::shared_route::address_label(input_route.as_ref())
        );
    }
    let mut window = Window::new(
        if shared_route.is_some() {
            "IntraLink | ONLINE / Screen + Input / SAFE"
        } else {
            "IntraLink | Screen + Input / SAFE"
        },
        1280,
        720,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("Unified control window: {e}"))?;
    window.set_target_fps(0);
    let mut viewer = Viewer::new();
    viewer.bound_mode = mode.bound_display;
    // Paint and establish a fresh visible UI before any listener connection.
    let chrome = viewer.chrome(&window);
    viewer.canvas.chrome(&target.name, chrome);
    viewer.canvas.placeholder(Lane::Idle, None);
    window
        .update_with_buffer(&viewer.canvas.pixels, canvas::WIDTH, canvas::HEIGHT)
        .map_err(|e| anyhow::anyhow!("Unified window: {e}"))?;
    viewer.last_chrome = Some(chrome);
    // The shared relay registration is owner-approved and outbound only.
    // Keep the visible BASE responsive while registering.
    let online = if let Some(route) = shared_route {
        let Some(online) = OnlineBase::register(route, &secret, || {
            window.update();
            Ok(window.is_open()
                && intralink_input_win::indicator_visible(window.get_window_handle() as usize)
                && !stop_key(&window))
        })
        .await?
        else {
            return Ok(());
        };
        online.attach(&mut viewer.screen, &mut viewer.input);
        Some(online)
    } else {
        None
    };
    let result = async {
        loop {
            if !viewer
                .tick(&mut window, &target, input_route.as_ref(), &secret)
                .await?
            {
                break;
            }
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    // Cancel both producers before waiting on either cleanup. In particular
    // input must not stay active while video decoding or shutdown stalls.
    viewer.screen.stop();
    viewer.disarm(&mut window).await;
    viewer.input.end(&mut window).await;
    viewer.screen.close().await;
    if let Some(online) = online {
        online.endpoint.close().await;
    }
    result
}

#[cfg(test)]
#[path = "control_integration_tests.rs"]
mod tests;
