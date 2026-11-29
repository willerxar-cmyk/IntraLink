//! Native X11 unified BASE. One focused ordered-event window, independent
//! pinned lanes and one input owner. No global hooks or native input sink.
#[path = "control_canvas.rs"]
mod canvas;
#[path = "control_x11_events.rs"]
mod events;
#[path = "control_gate.rs"]
mod gate;
#[path = "control_lanes.rs"]
mod lanes;
#[path = "control_x11_physical.rs"]
mod physical;
#[path = "control_x11_spatial.rs"]
mod spatial;
use self::{
    canvas::{Action, Canvas, Chrome, InputState, Lane},
    events::{Gesture, SIZE},
    gate::{Decision, Gate, TargetRegion},
    lanes::{InputLane, OnlineBase, ScreenLane},
};
use super::{
    overview::{CardState, Overview},
    workspace::{self, Session, Target},
};
use crate::{
    MediaMode,
    input_slots::{Slot, start_bound_slot},
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    desktop::ViewPriority,
    display_binding::{DisplayBinding, same_session},
    display_geometry::Display,
    input::Event,
    overview,
};
use intralink_input_x11::{Pad as Window, PadEvent, Poll};
use intralink_transport::{bind_workspace_controller, input_queue::INTERACTIVE_BUDGET};
use intralink_vault::Route;
use iroh::{Endpoint, SecretKey};
use std::{
    sync::{TryLockError, atomic::Ordering},
    time::{Duration, Instant},
};
use tokio::{
    sync::oneshot,
    time::{sleep, timeout},
};

const TICK: Duration = Duration::from_millis(8);
const PRESENT: Duration = Duration::from_millis(16);
const OVERVIEW_REFRESH: Duration = Duration::from_millis(100);

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Repeat for up to eight distinct paired CLIENTs.
    #[arg(long, required_unless_present = "choose", conflicts_with = "choose")]
    device: Vec<String>,
    /// Select previously paired CLIENTs graphically.
    #[arg(long)]
    choose: bool,
    /// Independent input/3 listener port; saved screen route unchanged.
    #[arg(long,required_unless_present_any=["online_relay","tailnet"],conflicts_with_all=["online_relay","tailnet"],value_parser=clap::value_parser!(u16).range(1..=65535))]
    input_port: Option<u16>,
    /// Explicit HTTPS relay origin for paired bound CLIENTs; no LAN fallback.
    #[arg(long, requires = "bound_display")]
    online_relay: Option<intralink_transport::online::RelayRoute>,
    /// Use local enrolled Tailscale/Headscale networking; saved literal IPv4 routes only.
    #[arg(long, requires = "bound_display", conflicts_with = "online_relay")]
    tailnet: bool,
    /// Native P2P via the explicitly selected Iroh relay bootstrap; require a direct IP path.
    #[arg(long, requires_all=["online_relay","bound_display"], conflicts_with="tailnet")]
    native_peer: bool,
    /// Opt-in Tailnet physical KVM preview; requires local layout review and fresh ARM.
    #[arg(long, requires_all=["tailnet","bound_display"], conflicts_with_all=["online_relay","input_port"])]
    tailnet_edges: bool,
    /// Opt-in physical KVM with native direct peer transport; fresh review and ARM required.
    #[arg(long, requires_all=["native_peer","bound_display"], conflicts_with_all=["tailnet","tailnet_edges","input_port"])]
    native_edges: bool,
    /// Require v13/input/3; no fallback or manual source verification.
    #[arg(long)]
    bound_display: bool,
    /// Opt in to v14 parallel JPEG streams on an explicitly bound direct LAN screen.
    #[arg(long, requires = "bound_display", conflicts_with_all=["online_relay","tailnet"])]
    parallel_media: bool,
    #[arg(long, default_value_t = 1080)]
    max_height: u16,
    #[arg(long,default_value_t=60,value_parser=clap::value_parser!(u32).range(1..=60))]
    max_fps: u32,
    #[arg(long, value_enum, default_value = "compact")]
    codec: MediaMode,
}

/// Release is valid even if the owned window is no longer focused/visible.
async fn release(slot: &Slot, window: &mut Window, event: Event) -> Result<()> {
    ensure!(
        matches!(event, Event::Deactivate | Event::End),
        "Invalid release event"
    );
    let (ack, mut accepted) = oneshot::channel();
    slot.pulse()?;
    slot.queue(event, Some(ack))?;
    timeout(INTERACTIVE_BUDGET, async {
        loop {
            tokio::select! {
                result=&mut accepted=>return result.context("Input release not acknowledged"),
                _=sleep(TICK)=>{
                    // Local disappearance must not prevent a release ACK.
                    let _=window.poll();
                    slot.pulse()?;
                }
            }
        }
    })
    .await
    .context("Input release deadline exceeded")??;
    Ok(())
}
fn activation_guard(entry: &Entry, window: &mut Window, region: TargetRegion) -> Result<()> {
    let poll = window.poll()?;
    ensure!(
        entry.region() == Some(region)
            && events::inside_motion(&poll, region)
            && events::position(window)
                .and_then(|p| canvas::normalized(region.rect, p))
                .is_some()
            && window.neutral()?,
        "Local source, input binding or geometry changed during activation"
    );
    Ok(())
}
async fn confirmed(
    entry: &Entry,
    window: &mut Window,
    region: TargetRegion,
    event: Event,
) -> Result<()> {
    activation_guard(entry, window, region)?;
    let slot = entry.input.slot.as_ref().context("Missing input slot")?;
    let (ack, mut accepted) = oneshot::channel();
    slot.pulse()?;
    slot.queue(event, Some(ack))?;
    let deadline = tokio::time::Instant::now() + INTERACTIVE_BUDGET;
    loop {
        activation_guard(entry, window, region)?;
        slot.pulse()?;
        tokio::select! {
            result=&mut accepted=>{
                result.context("Activation not acknowledged")?;
                activation_guard(entry,window,region)?;
                return Ok(())
            }
            _=tokio::time::sleep_until(deadline)=>anyhow::bail!("Activation ACK deadline exceeded"),
            _=sleep(TICK)=>{}
        }
    }
}

struct Entry {
    target: Target,
    route: Option<Route>,
    screen: ScreenLane,
    input: InputLane,
    frame: Option<(usize, usize)>,
    epoch: u64,
    sequence: usize,
}
impl Entry {
    fn new(target: Target, route: Option<Route>) -> Self {
        Self {
            target,
            route,
            screen: ScreenLane::new(),
            input: InputLane::new(),
            frame: None,
            epoch: 0,
            sequence: 0,
        }
    }
    fn clear_frame(&mut self) {
        self.frame = None;
        self.epoch = 0;
        self.sequence = 0;
    }
    fn matched(&self) -> bool {
        same_session(self.screen.binding(), self.input.binding())
    }
    fn region(&self) -> Option<TargetRegion> {
        let binding = self.input.binding()?;
        let display = binding.display();
        let video = if self.screen.live()
            && self.matched()
            && !self.screen.stale()
            && self.epoch != 0
            && self.screen.geometry_epoch() == self.epoch
        {
            Some(self.frame?)
        } else if self.screen.status.can_start() {
            None
        } else {
            return None;
        };
        let rect = events::project(match video {
            Some(size) => canvas::video_region(size, display)?,
            None => canvas::input_region(display)?,
        })?;
        Some(TargetRegion {
            rect,
            display,
            video,
            video_epoch: if video.is_some() { self.epoch } else { 0 },
            binding: Some(binding),
            window: SIZE,
        })
    }
    fn chrome(&self, state: InputState, multi: bool) -> Chrome {
        Chrome {
            screen: self.screen.status,
            input: self.input.status,
            state,
            verified: self.matched(),
            bound_mode: true,
            verify_pending: false,
            verify_allowed: false,
            arm_allowed: self.region().is_some(),
            stale: self.screen.stale(),
            display: self.input.display(),
            workspace: multi,
        }
    }
    fn refresh(&mut self, canvas: &mut Canvas) -> Result<bool> {
        if !self.screen.status.open() {
            self.clear_frame();
            return Ok(false);
        }
        let Some(worker) = self.screen.worker.as_ref() else {
            return Ok(false);
        };
        let (invalid, frame, epoch) = match worker.surface.try_lock() {
            Ok(surface) => (
                surface.is_invalidated(),
                surface.snapshot_after(self.sequence),
                worker.geometry_epoch.load(Ordering::Acquire),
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
        if epoch == 0 {
            return Ok(false);
        }
        canvas.frame(&frame)?;
        self.frame = Some(frame.dimensions());
        self.epoch = epoch;
        self.sequence = frame.sequence();
        self.screen.status = Lane::Live;
        Ok(true)
    }
    fn priority(&self, priority: ViewPriority) {
        if let Some(worker) = &self.screen.worker {
            worker.set_priority(priority);
        }
    }
}
struct Control {
    entries: Vec<Entry>,
    selected: usize,
    in_overview: bool,
    overview: Overview,
    canvas: Canvas,
    gate: Gate,
    painted: Option<TargetRegion>,
    chrome: Option<Chrome>,
    placeholder: Option<(Lane, Option<Display>)>,
    gesture: Gesture,
    last_present: Option<Instant>,
    spatial: spatial::Panel,
}
impl Control {
    fn new(entries: Vec<Entry>) -> Result<Self> {
        let count = entries.len();
        Ok(Self {
            entries,
            selected: 0,
            in_overview: count > 1,
            overview: Overview::new(count).context("Invalid workspace size")?,
            canvas: Canvas::new(),
            gate: Gate::default(),
            painted: None,
            chrome: None,
            placeholder: None,
            gesture: Gesture::default(),
            last_present: None,
            spatial: spatial::Panel::default(),
        })
    }
    fn current(&self) -> &Entry {
        &self.entries[self.selected]
    }
    fn devices_available(&self) -> bool {
        self.entries.len() > 1 || self.current().screen.online.is_none()
    }
    fn reset_presentation(&mut self) {
        self.painted = None;
        self.chrome = None;
        self.placeholder = None;
        self.gesture = Gesture::default();
        self.last_present = None;
        self.entries[self.selected].clear_frame();
    }
    async fn disarm(&mut self, window: &mut Window) -> Result<()> {
        if self.gate.state() == InputState::Active {
            let slot = self
                .current()
                .input
                .slot
                .as_ref()
                .context("Input owner disappeared")?;
            release(slot, window, Event::Deactivate).await?;
        }
        self.gate.clear();
        self.gesture = Gesture::default();
        Ok(())
    }
    async fn drive_input(&mut self, window: &mut Window, poll: &Poll) -> Result<()> {
        let region = self.current().region().filter(|r| self.painted == Some(*r));
        let state = self.gate.state();
        if state == InputState::Safe {
            return Ok(());
        }
        // No event from a mixed, interrupted or changed-mapping batch may
        // reach a target, even if the pointer returns during the same poll.
        if !poll.ready || poll.interrupted || poll.closed || region.is_none() {
            return self.disarm(window).await;
        }
        if state == InputState::Waiting
            && poll
                .events
                .iter()
                .any(|event| !matches!(event, PadEvent::Input(Event::Move { .. })))
        {
            return self.disarm(window).await;
        }
        let decision = self.gate.decide(
            region,
            events::position(window),
            poll.ready,
            state == InputState::Active || window.neutral()?,
            false,
        );
        match decision {
            Decision::Release => self.disarm(window).await?,
            Decision::Activate(_) => {
                let region = region.context("Missing armed region")?;
                let entry = self.current();
                confirmed(entry, window, region, Event::Activate).await?;
                let (x, y) = events::position(window)
                    .and_then(|p| canvas::normalized(region.rect, p))
                    .context("Pointer left armed content")?;
                confirmed(entry, window, region, Event::Move { x, y }).await?;
                ensure!(self.gate.acknowledge(region), "Arming changed during ACK");
                // Motion during either ACK wait was not forwarded. Establish
                // the latest still-reviewed position before further events.
                let (x, y) = events::position(window)
                    .and_then(|p| canvas::normalized(region.rect, p))
                    .context("Pointer left content")?;
                let slot = self
                    .current()
                    .input
                    .slot
                    .as_ref()
                    .context("Missing acknowledged owner")?;
                slot.queue(Event::Move { x, y }, None)?;
            }
            Decision::Forward(_) => {
                let region = region.context("Missing active region")?;
                let Some(batch) = events::payload(poll, region) else {
                    return self.disarm(window).await;
                };
                let entry = self.current();
                let slot = entry
                    .input
                    .slot
                    .as_ref()
                    .context("Missing active input slot")?;
                slot.pulse()?;
                for event in batch {
                    ensure!(
                        entry.region() == Some(region),
                        "Input mapping changed while forwarding"
                    );
                    slot.queue(event, None)?;
                }
            }
            Decision::Idle => {}
        }
        Ok(())
    }
    async fn action(
        &mut self,
        action: Action,
        window: &mut Window,
        secret: &SecretKey,
    ) -> Result<bool> {
        ensure!(
            self.gate.state() == InputState::Safe,
            "Local action while input is armed"
        );
        match action {
            Action::Close => return Ok(false),
            Action::Select(index) if self.in_overview => {
                ensure!(index < self.entries.len(), "Invalid selected CLIENT");
                self.entries[self.selected].priority(ViewPriority::Background);
                self.selected = index;
                self.in_overview = false;
                self.current().priority(ViewPriority::Foreground);
                self.reset_presentation();
            }
            Action::Devices if !self.in_overview && self.devices_available() => {
                self.current().priority(ViewPriority::Background);
                self.in_overview = true;
                self.overview.clear();
                self.reset_presentation();
            }
            Action::Screen if !self.in_overview => {
                let e = &mut self.entries[self.selected];
                e.clear_frame();
                if e.screen.status.open() {
                    e.screen.stop();
                } else if e.screen.status.can_start() {
                    e.screen.start(&e.target, secret).await?;
                }
                self.reset_presentation();
            }
            Action::Input if !self.in_overview => {
                let e = &mut self.entries[self.selected];
                if e.input.status.open() {
                    e.input.end(window).await?;
                } else if e.input.status.can_start() {
                    e.input.start(&e.target, e.route.as_ref(), secret).await?;
                }
                self.reset_presentation();
            }
            Action::Physical if self.in_overview => {
                self.spatial.sync(&self.entries);
                let review = match self.spatial.physical_review(&self.entries) {
                    Ok(review) => review,
                    Err(error) => {
                        eprintln!("Physical review rejected: {error:#}");
                        self.reset_presentation();
                        return Ok(true);
                    }
                };
                for entry in &self.entries {
                    entry.priority(ViewPriority::Background);
                }
                let reason = physical::run(&review, &mut self.entries, window).await?;
                self.spatial.physical_finished(reason);
                self.reset_presentation();
            }
            Action::Layout | Action::Map | Action::LayoutEdit(_) if self.in_overview => {
                self.spatial.action(action, &self.entries, secret);
                self.gesture = Gesture::default();
                self.last_present = None;
            }
            Action::Arm if !self.in_overview => {
                if let Some(region) = self.current().region().filter(|r| self.painted == Some(*r))
                    && window.neutral()?
                {
                    self.gate.arm(region);
                }
            }
            _ => {}
        }
        Ok(true)
    }
    async fn tick(&mut self, window: &mut Window, secret: &SecretKey) -> Result<bool> {
        let poll = window.poll()?;
        if poll.closed {
            return Ok(false);
        }
        let prior = self.gate.state();
        self.drive_input(window, &poll).await?;
        if prior == InputState::Safe && self.gate.state() == InputState::Safe {
            let action = if self.in_overview {
                self.spatial.sync(&self.entries);
                if !self.spatial.current() || self.last_present.is_none() {
                    self.gesture = Gesture::default();
                    None
                } else if self.spatial.editing() {
                    self.spatial.edit_event(&poll, window)?
                } else {
                    let layout = self.overview.layout;
                    let selected = self.selected;
                    let panel = &self.spatial;
                    self.gesture
                        .action(&poll, window, |p| panel.hit(layout, p, selected))?
                }
            } else if !self.in_overview {
                let chrome = self
                    .current()
                    .chrome(InputState::Safe, self.devices_available());
                if self.chrome == Some(chrome) && self.current().region() == self.painted {
                    self.gesture
                        .action(&poll, window, |p| chrome.hit(events::chrome_point(p)))?
                } else {
                    self.gesture = Gesture::default();
                    None
                }
            } else {
                None
            };
            if let Some(action) = action
                && !self.action(action, window, secret).await?
            {
                return Ok(false);
            }
        } else {
            self.gesture = Gesture::default();
        }
        // Never wait on a passive lane while another owns active input.
        if self.gate.state() == InputState::Safe {
            for e in &mut self.entries {
                e.input.reap().await;
                e.screen.reap().await;
            }
        }
        self.present(window).await?;
        Ok(true)
    }
    async fn present(&mut self, window: &mut Window) -> Result<()> {
        if self.in_overview {
            self.spatial.sync(&self.entries);
            if !self.spatial.current()
                || self.last_present.is_none()
                || (!self.spatial.is_spatial()
                    && self
                        .last_present
                        .is_some_and(|t| t.elapsed() >= OVERVIEW_REFRESH))
            {
                if !self.spatial.current() {
                    self.gesture = Gesture::default();
                }
                if self.spatial.is_spatial() {
                    self.overview.begin_control();
                } else {
                    render_overview(&mut self.overview, &mut self.entries, self.selected);
                }
                self.spatial
                    .paint(&mut self.overview, &self.entries, self.selected);
                window.present_visual(self.overview.pixels(), SIZE)?;
                self.spatial.mark_painted();
                self.last_present = Some(Instant::now());
            }
            return Ok(());
        }
        let mut dirty = false;
        if self.last_present.is_none_or(|t| t.elapsed() >= PRESENT) {
            dirty = self.entries[self.selected].refresh(&mut self.canvas)?;
        }
        if self.gate.state() != InputState::Safe && self.current().region() != self.painted {
            self.disarm(window).await?;
        }
        let chrome = self
            .current()
            .chrome(self.gate.state(), self.devices_available());
        if self.chrome != Some(chrome) {
            self.gesture = Gesture::default();
            self.canvas
                .chrome(&self.entries[self.selected].target.name, chrome);
            self.chrome = Some(chrome);
            dirty = true;
        }
        if self.current().frame.is_none() {
            let placeholder = (chrome.screen, chrome.display);
            if self.placeholder != Some(placeholder) {
                self.canvas.placeholder(placeholder.0, placeholder.1);
                self.placeholder = Some(placeholder);
                dirty = true;
            }
        } else {
            self.placeholder = None;
        }
        let region = self.current().region();
        dirty |= region != self.painted;
        if dirty {
            window.present_visual(&self.canvas.pixels, (canvas::WIDTH, canvas::HEIGHT))?;
            // A changed decoder mapping during upload is never an armed
            // region; the next tick requires the new frame to be presented.
            self.painted = region.filter(|r| self.current().region() == Some(*r));
            self.last_present = Some(Instant::now());
        }
        Ok(())
    }
    async fn shutdown(&mut self, window: &mut Window, failed: bool) -> Result<()> {
        for entry in &mut self.entries {
            entry.screen.stop();
        }
        let mut uncertain = failed || self.disarm(window).await.is_err();
        if uncertain {
            // Abort all input workers first; never promote a new owner.
            for entry in &mut self.entries {
                entry.input.cancel();
            }
        }
        for entry in &mut self.entries {
            if uncertain {
                entry.input.close(true).await;
            } else if let Err(error) = entry.input.end(window).await {
                eprintln!("Input cleanup: {error:#}");
                uncertain = true;
            }
        }
        for entry in &mut self.entries {
            entry.screen.close().await;
        }
        ensure!(!uncertain, crate::desktop::session_notice::InputUnconfirmed);
        Ok(())
    }
}

fn overview_action(layout: overview::Layout, p: (usize, usize), selected: usize) -> Option<Action> {
    match layout.hit(p.0, p.1)? {
        overview::Action::Focus(i) | overview::Action::Toggle(i) => Some(Action::Select(i)),
        overview::Action::Back => Some(Action::Select(selected)),
        _ => None,
    }
}
fn render_overview(view: &mut Overview, entries: &mut [Entry], selected: usize) {
    view.begin_control();
    for (index, e) in entries.iter_mut().enumerate() {
        let (invalid, busy, snapshot) = if e.screen.status.open() {
            match e.screen.worker.as_ref().filter(|w| !w.task.is_finished()) {
                Some(worker) => match worker.surface.try_lock() {
                    Ok(surface) => (surface.is_invalidated(), false, surface.snapshot_after(0)),
                    Err(TryLockError::WouldBlock) => (false, true, None),
                    Err(TryLockError::Poisoned(_)) => (true, false, None),
                },
                None => (false, false, None),
            }
        } else {
            (false, false, None)
        };
        if invalid {
            e.screen.stop();
        }
        if snapshot.is_some() && !invalid {
            e.screen.status = Lane::Live;
        }
        let state = if !e.screen.status.open() {
            if e.screen.status == Lane::Stopping {
                CardState::Closing
            } else {
                CardState::Inactive
            }
        } else if let Some(frame) = snapshot.as_ref().filter(|_| !invalid) {
            CardState::Live(frame)
        } else if busy {
            CardState::Retain
        } else {
            CardState::Waiting
        };
        let screen = if e.screen.stale() {
            "STALE"
        } else {
            e.screen.status.label()
        };
        view.control_card(
            index,
            &e.target.name,
            index == selected,
            state,
            (screen, e.input.status.label()),
        );
    }
}
#[path = "control_x11_launch.rs"]
mod launch;

#[cfg(test)]
#[path = "control_x11_tests.rs"]
mod tests;
