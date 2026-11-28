//! One local, one-shot consent/stop surface for the bound X11 CLIENT.
//! X11 itself is not a security isolation boundary. No global input grabs.
use crate::{
    geometry::{self, DisplayObservation},
    native::require_local_x11,
};
use anyhow::{Context, Result, ensure};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use xcb::{Connection, Xid, randr, x};

#[path = "client_panel_paint.rs"]
mod paint;

const WIDTH: u16 = 720;
const HEIGHT: u16 = 320;
const LEASE: Duration = Duration::from_secs(1);
const REVIEW: Duration = Duration::from_secs(180);

xcb::atoms_struct! {
    struct Atoms {
        wm_protocols => b"WM_PROTOCOLS" only_if_exists = false,
        wm_delete => b"WM_DELETE_WINDOW" only_if_exists = false,
        wm_state => b"_NET_WM_STATE" only_if_exists = false,
        wm_above => b"_NET_WM_STATE_ABOVE" only_if_exists = false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Screen,
    Input,
}
impl Lane {
    fn index(self) -> usize {
        match self {
            Self::Screen => 0,
            Self::Input => 1,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub screen: bool,
    pub input: bool,
}
impl Selection {
    fn any(self) -> bool {
        self.screen || self.input
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Off,
    Waiting,
    Connected,
    Controlling,
    Stopping,
    Ended,
    Failed,
}
impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Off => "NOT APPROVED",
            Self::Waiting => "WAITING FOR BASE",
            Self::Connected => "CONNECTED",
            Self::Controlling => "REMOTE CONTROL ACTIVE",
            Self::Stopping => "STOPPING",
            Self::Ended => "ENDED",
            Self::Failed => "FAILED",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Screen,
    Input,
    Confirm,
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Review(Selection),
    Live(Selection),
    Closed,
}
impl Phase {
    fn allowed(self, action: Action) -> bool {
        match (self, action) {
            (Self::Closed, _) => false,
            (_, Action::Close) => true,
            (Self::Review(s), Action::Confirm) => s.any(),
            (Self::Review(_), _) => true,
            (Self::Live(s), Action::Screen) => s.screen,
            (Self::Live(s), Action::Input) => s.input,
            (Self::Live(_), Action::Confirm) => false,
        }
    }
}
#[derive(Clone, Copy)]
struct Rect {
    x: i16,
    y: i16,
    w: u16,
    h: u16,
}
impl Rect {
    fn contains(self, x: i16, y: i16) -> bool {
        x >= self.x
            && y >= self.y
            && i32::from(x) < i32::from(self.x) + i32::from(self.w)
            && i32::from(y) < i32::from(self.y) + i32::from(self.h)
    }
    fn native(self) -> x::Rectangle {
        x::Rectangle {
            x: self.x,
            y: self.y,
            width: self.w,
            height: self.h,
        }
    }
}
const SCREEN: Rect = Rect {
    x: 16,
    y: 137,
    w: 336,
    h: 78,
};
const INPUT: Rect = Rect {
    x: 368,
    y: 137,
    w: 336,
    h: 78,
};
const CONFIRM: Rect = Rect {
    x: 16,
    y: 252,
    w: 446,
    h: 42,
};
const CLOSE: Rect = Rect {
    x: 478,
    y: 252,
    w: 226,
    h: 42,
};
fn hit(phase: Phase, x: i16, y: i16) -> Option<Action> {
    [
        (SCREEN, Action::Screen),
        (INPUT, Action::Input),
        (CONFIRM, Action::Confirm),
        (CLOSE, Action::Close),
    ]
    .into_iter()
    .find(|(r, a)| r.contains(x, y) && phase.allowed(*a))
    .map(|(_, a)| a)
}

struct Lease {
    allowed: AtomicBool,
    pulse: Mutex<Instant>,
}
/// Created only by the local panel after a complete approval gesture.
/// Each lane is independently revoked. A stalled UI cannot renew this lease.
#[derive(Clone)]
pub struct ClientGrant {
    lease: Arc<Lease>,
    lane: Lane,
    window: x::Window,
    observed: DisplayObservation,
}
impl ClientGrant {
    pub(crate) fn stop_window(&self) -> x::Window {
        self.window
    }
    pub(crate) fn check(&self, lane: Lane, observed: DisplayObservation) -> Result<()> {
        ensure!(
            lane == self.lane && observed == self.observed,
            "Wrong local CLIENT grant"
        );
        ensure!(
            self.lease.allowed.load(Ordering::Acquire),
            "Local CLIENT approval revoked"
        );
        ensure!(
            self.lease
                .pulse
                .lock()
                .map_err(|_| anyhow::anyhow!("CLIENT lease poisoned"))?
                .elapsed()
                <= LEASE,
            "CLIENT UI lease expired"
        );
        Ok(())
    }
    pub(crate) fn verify_window(&self, conn: &Connection) -> Result<()> {
        let attrs = conn.wait_for_reply(conn.send_request(&x::GetWindowAttributes {
            window: self.window,
        }))?;
        ensure!(
            attrs.map_state() == x::MapState::Viewable,
            "Local CLIENT panel unavailable"
        );
        Ok(())
    }
    pub fn live(&self) -> bool {
        self.check(self.lane, self.observed).is_ok()
    }
}

pub struct ClientDetails {
    pub name: String,
    pub identity: String,
    pub screen_route: String,
    pub input_route: String,
    pub profile: String,
}
fn ascii(s: &str, max: usize) -> String {
    s.chars()
        .take(max)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// Owns the X11 panel, visibility/focus events, and the irrevocable
/// review-to-live transition. Status supplied by the app is presentation only.
pub struct ClientPanel {
    conn: Connection,
    window: x::Window,
    root: x::Window,
    gc: x::Gcontext,
    wm_protocols: x::Atom,
    wm_delete: x::Atom,
    colors: [u32; 5],
    observed: DisplayObservation,
    details: ClientDetails,
    phase: Phase,
    status: [Status; 2],
    leases: [Arc<Lease>; 2],
    visible: bool,
    mapped: bool,
    pressed: Option<Action>,
    opened: Instant,
    last_check: Instant,
    dirty: bool,
}
impl ClientPanel {
    pub fn open(observed: DisplayObservation, details: ClientDetails) -> Result<Self> {
        let display = require_local_x11()?;
        let (conn, index) =
            Connection::connect_with_extensions(Some(&display), &[xcb::Extension::RandR], &[])?;
        geometry::reject_xwayland(&conn)?;
        let setup = conn.get_setup();
        ensure!(setup.roots().count() == 1, "Multiple X11 roots unsupported");
        let screen = setup
            .roots()
            .nth(index as usize)
            .context("Missing X11 screen")?;
        let root = screen.root();
        geometry::require_randr(&conn)?;
        ensure!(
            geometry::read(&conn, root)? == observed,
            "CLIENT display changed before review"
        );
        ensure!(
            observed.display.width >= WIDTH + 32 && observed.display.height >= HEIGHT + 32,
            "X11 display too small for CLIENT panel"
        );
        let atoms = Atoms::intern_all(&conn)?;
        let mut colors = [0; 5];
        for (slot, (r, g, b)) in colors.iter_mut().zip([
            (0x10, 0x19, 0x23),
            (0xe8, 0xf1, 0xfa),
            (0x26, 0x3b, 0x50),
            (0x08, 0x68, 0x5c),
            (0x96, 0x37, 0x47),
        ]) {
            *slot = conn
                .wait_for_reply(conn.send_request(&x::AllocColor {
                    cmap: screen.default_colormap(),
                    red: r * 257,
                    green: g * 257,
                    blue: b * 257,
                }))?
                .pixel();
        }
        let window: x::Window = conn.generate_id();
        let gc: x::Gcontext = conn.generate_id();
        conn.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: window,
            parent: root,
            x: 16,
            y: 16,
            width: WIDTH,
            height: HEIGHT,
            border_width: 1,
            class: x::WindowClass::InputOutput,
            visual: screen.root_visual(),
            value_list: &[
                x::Cw::BackPixel(colors[0]),
                x::Cw::BorderPixel(colors[1]),
                x::Cw::EventMask(
                    x::EventMask::EXPOSURE
                        | x::EventMask::VISIBILITY_CHANGE
                        | x::EventMask::STRUCTURE_NOTIFY
                        | x::EventMask::FOCUS_CHANGE
                        | x::EventMask::BUTTON_PRESS
                        | x::EventMask::BUTTON_RELEASE
                        | x::EventMask::KEY_PRESS,
                ),
            ],
        })?;
        for (property, data) in [
            (atoms.wm_protocols, atoms.wm_delete),
            (atoms.wm_state, atoms.wm_above),
        ] {
            conn.send_and_check_request(&x::ChangeProperty {
                mode: x::PropMode::Replace,
                window,
                property,
                r#type: x::ATOM_ATOM,
                data: &[data],
            })?;
        }
        conn.send_and_check_request(&x::ChangeProperty {
            mode: x::PropMode::Replace,
            window,
            property: x::ATOM_WM_NAME,
            r#type: x::ATOM_STRING,
            data: b"IntraLink CLIENT - local approval / stop",
        })?;
        conn.send_and_check_request(&x::CreateGc {
            cid: gc,
            drawable: x::Drawable::Window(window),
            value_list: &[x::Gc::Foreground(colors[1]), x::Gc::Background(colors[0])],
        })?;
        conn.send_and_check_request(&randr::SelectInput {
            window: root,
            enable: randr::NotifyMask::SCREEN_CHANGE
                | randr::NotifyMask::CRTC_CHANGE
                | randr::NotifyMask::OUTPUT_CHANGE,
        })?;
        let now = Instant::now();
        let mut panel = Self {
            conn,
            window,
            root,
            gc,
            wm_protocols: atoms.wm_protocols,
            wm_delete: atoms.wm_delete,
            colors,
            observed,
            details,
            phase: Phase::Review(Selection::default()),
            status: [Status::Off; 2],
            leases: std::array::from_fn(|_| {
                Arc::new(Lease {
                    allowed: AtomicBool::new(false),
                    pulse: Mutex::new(now),
                })
            }),
            visible: false,
            mapped: false,
            pressed: None,
            opened: now,
            last_check: now,
            dirty: true,
        };
        panel
            .conn
            .send_and_check_request(&x::MapWindow { window })?;
        while !panel.visible || !panel.mapped {
            panel.poll()?;
            ensure!(
                !panel.closed() && now.elapsed() < Duration::from_secs(2),
                "CLIENT panel not fully visible"
            );
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(panel)
    }
    pub fn closed(&self) -> bool {
        self.phase == Phase::Closed
    }
    pub fn selection(&self) -> Option<Selection> {
        if let Phase::Live(s) = self.phase {
            Some(s)
        } else {
            None
        }
    }
    pub fn grant(&self, lane: Lane) -> Option<ClientGrant> {
        if !matches!(self.phase, Phase::Live(_))
            || !self.leases[lane.index()].allowed.load(Ordering::Acquire)
        {
            return None;
        }
        Some(ClientGrant {
            lease: self.leases[lane.index()].clone(),
            lane,
            window: self.window,
            observed: self.observed,
        })
    }
    pub fn revoke(&mut self, lane: Lane) {
        self.leases[lane.index()]
            .allowed
            .store(false, Ordering::Release);
        if let Phase::Live(mut s) = self.phase {
            match lane {
                Lane::Screen => s.screen = false,
                Lane::Input => s.input = false,
            }
            self.phase = Phase::Live(s);
        }
        self.pressed = None;
        self.dirty = true;
    }
    pub fn stop(&mut self) {
        self.revoke(Lane::Screen);
        self.revoke(Lane::Input);
        self.phase = Phase::Closed;
    }
    pub fn set_status(&mut self, screen: Status, input: Status) {
        let next = [screen, input];
        if self.status != next {
            self.status = next;
            self.dirty = true;
        }
    }
    fn perform(&mut self, action: Action) -> Result<()> {
        if !self.phase.allowed(action) {
            return Ok(());
        }
        match (self.phase, action) {
            (_, Action::Close) => self.stop(),
            (Phase::Review(mut s), Action::Screen) => {
                s.screen = !s.screen;
                self.phase = Phase::Review(s);
            }
            (Phase::Review(mut s), Action::Input) => {
                s.input = !s.input;
                self.phase = Phase::Review(s);
            }
            (Phase::Review(s), Action::Confirm) => {
                ensure!(
                    geometry::read(&self.conn, self.root)? == self.observed,
                    "Display changed during review"
                );
                self.phase = Phase::Live(s);
                self.status = [
                    if s.screen {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                    if s.input {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                ];
                for (i, on) in [s.screen, s.input].into_iter().enumerate() {
                    *self.leases[i]
                        .pulse
                        .lock()
                        .map_err(|_| anyhow::anyhow!("CLIENT lease poisoned"))? = Instant::now();
                    self.leases[i].allowed.store(on, Ordering::Release);
                }
            }
            (Phase::Live(_), Action::Screen) => self.revoke(Lane::Screen),
            (Phase::Live(_), Action::Input) => self.revoke(Lane::Input),
            _ => {}
        }
        self.pressed = None;
        self.dirty = true;
        Ok(())
    }
    fn focused_neutral(&self) -> Result<bool> {
        let focus = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::GetInputFocus {}))?;
        let keys = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::QueryKeymap {}))?;
        let ptr = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::QueryPointer {
                window: self.window,
            }))?;
        Ok(self.visible
            && self.mapped
            && focus.focus() == self.window
            && keys.keys().iter().all(|v| *v == 0)
            && ptr.same_screen()
            && ptr.mask().bits() & 0x1f00 == 0)
    }
    pub fn poll(&mut self) -> Result<()> {
        let result = self.poll_inner();
        if result.is_err() {
            self.stop();
        }
        result
    }
    fn poll_inner(&mut self) -> Result<()> {
        if self.closed() {
            return Ok(());
        }
        if matches!(self.phase, Phase::Review(_)) && self.opened.elapsed() >= REVIEW {
            self.stop();
            return Ok(());
        }
        let mut drained = false;
        for _ in 0..128 {
            let Some(event) = self.conn.poll_for_event()? else {
                drained = true;
                break;
            };
            match event {
                xcb::Event::X(x::Event::MapNotify(e)) if e.window() == self.window => {
                    self.mapped = true
                }
                xcb::Event::X(x::Event::VisibilityNotify(e)) if e.window() == self.window => {
                    self.visible = e.state() == x::Visibility::Unobscured;
                    if !self.visible {
                        self.pressed = None;
                        if matches!(self.phase, Phase::Live(_)) {
                            self.stop();
                        }
                    }
                }
                xcb::Event::X(x::Event::Expose(e)) if e.window() == self.window => {
                    self.dirty = true
                }
                xcb::Event::X(x::Event::FocusOut(e)) if e.event() == self.window => {
                    self.pressed = None
                }
                xcb::Event::X(x::Event::UnmapNotify(e)) if e.window() == self.window => self.stop(),
                xcb::Event::X(x::Event::DestroyNotify(e)) if e.window() == self.window => {
                    self.stop()
                }
                xcb::Event::X(x::Event::ConfigureNotify(e)) if e.window() == self.window => {
                    if e.width() != WIDTH || e.height() != HEIGHT {
                        self.stop();
                    }
                }
                xcb::Event::X(x::Event::ClientMessage(e))
                    if e.window() == self.window
                        && e.r#type() == self.wm_protocols
                        && matches!(e.data(),x::ClientMessageData::Data32(data) if data[0]==self.wm_delete.resource_id()) =>
                {
                    self.stop()
                }
                xcb::Event::X(x::Event::KeyPress(e)) if e.event() == self.window => self.stop(),
                xcb::Event::RandR(_) => self.stop(),
                xcb::Event::X(x::Event::ButtonPress(e)) if e.event() == self.window => {
                    // Revocation never requires a neutral remote keyboard.
                    // Live clicks can only stop, never expand approval.
                    if matches!(self.phase, Phase::Live(_)) {
                        if e.detail() == 1
                            && let Some(action) = hit(self.phase, e.event_x(), e.event_y())
                        {
                            self.perform(action)?;
                        }
                        continue;
                    }
                    self.pressed = if !self.dirty
                        && self.visible
                        && self.mapped
                        && e.detail() == 1
                        && e.state().bits() & 0x1f00 == 0
                    {
                        hit(self.phase, e.event_x(), e.event_y())
                    } else {
                        None
                    };
                }
                xcb::Event::X(x::Event::ButtonRelease(e)) if e.event() == self.window => {
                    let action = self.pressed.take().filter(|a| {
                        e.detail() == 1 && hit(self.phase, e.event_x(), e.event_y()) == Some(*a)
                    });
                    if let Some(action) = action
                        && self.focused_neutral()?
                    {
                        self.perform(action)?;
                    }
                }
                _ => {}
            }
            if self.closed() {
                return Ok(());
            }
        }
        ensure!(drained, "CLIENT local event queue limit exceeded");
        if self.mapped {
            let attrs =
                self.conn
                    .wait_for_reply(self.conn.send_request(&x::GetWindowAttributes {
                        window: self.window,
                    }))?;
            if attrs.map_state() != x::MapState::Viewable {
                self.stop();
                return Ok(());
            }
        }
        if self.last_check.elapsed() >= Duration::from_millis(250) {
            ensure!(
                geometry::read(&self.conn, self.root)? == self.observed,
                "Approved CLIENT geometry changed"
            );
            self.last_check = Instant::now();
        }
        if self.dirty && self.visible && self.mapped {
            self.paint()?;
            self.dirty = false;
        }
        if self.visible && self.mapped && matches!(self.phase, Phase::Live(_)) {
            for lease in &self.leases {
                if lease.allowed.load(Ordering::Acquire) {
                    let mut pulse = lease
                        .pulse
                        .lock()
                        .map_err(|_| anyhow::anyhow!("CLIENT lease poisoned"))?;
                    if pulse.elapsed() > LEASE {
                        lease.allowed.store(false, Ordering::Release);
                    } else {
                        *pulse = Instant::now();
                    }
                }
            }
        }
        Ok(())
    }
}
impl Drop for ClientPanel {
    fn drop(&mut self) {
        self.stop();
        let _ = self.conn.send_and_check_request(&x::FreeGc { gc: self.gc });
        let _ = self.conn.send_and_check_request(&x::DestroyWindow {
            window: self.window,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_panel_never_grants_new_scopes() {
        let empty = Phase::Review(Selection::default());
        assert!(!empty.allowed(Action::Confirm));
        let live = Phase::Live(Selection {
            screen: true,
            input: false,
        });
        assert!(live.allowed(Action::Screen));
        assert!(!live.allowed(Action::Input));
        assert!(!live.allowed(Action::Confirm));
        assert!(live.allowed(Action::Close));
        assert_eq!(hit(live, 380, 160), None);
    }
}

#[cfg(test)]
#[path = "client_panel_tests.rs"]
mod native_tests;
