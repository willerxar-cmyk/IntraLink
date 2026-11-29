//! Window-scoped physical XKB input. No root input selection or global grab.
use anyhow::{Context, Result, ensure};
use intralink_core::input::{Button, Event};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use xcb::{Connection, Extension, Xid, x, xkb};

use crate::{
    geometry::{self, DisplayObservation},
    keyboard::Keyboard,
    native::require_local_x11,
    source_roster::{self, Card, DeviceStatus},
    source_visual::{self, VisualFrame},
};

const WIDTH: u16 = 800;
const HEIGHT: u16 = 440;
const LIMIT: usize = 128;

xcb::atoms_struct! {
    struct Atoms {
        wm_protocols => b"WM_PROTOCOLS" only_if_exists = false,
        wm_delete => b"WM_DELETE_WINDOW" only_if_exists = false,
        wm_state => b"_NET_WM_STATE" only_if_exists = false,
        wm_fullscreen => b"_NET_WM_STATE_FULLSCREEN" only_if_exists = false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    Select(usize),
    Local,
    Input(Event),
}

#[derive(Debug, Default)]
pub struct Poll {
    pub ready: bool,
    pub interrupted: bool,
    pub closed: bool,
    pub stop_reason: Option<&'static str>,
    pub events: Vec<PadEvent>,
}

/// Only events delivered to the approved window are converted. A lost focus
/// or pointer boundary is latched even if focus returns within the same poll.
pub struct Pad {
    conn: Connection,
    root: x::Window,
    window: x::Window,
    gc: x::Gcontext,
    wm_protocols: x::Atom,
    wm_delete: x::Atom,
    keyboard: Keyboard,
    keys: BTreeSet<u8>,
    // F1-F8 already held when the roster changes cannot authorize its new state.
    blocked_selections: BTreeSet<u8>,
    buttons: BTreeSet<u8>,
    focused: bool,
    inside: bool,
    visible: bool,
    mapped: bool,
    closed: bool,
    stop_reason: Option<&'static str>,
    width: u16,
    height: u16,
    position: Option<(u16, u16)>,
    title: String,
    roster: Vec<Card>,
    visual: Option<VisualFrame>,
    physical: Option<DisplayObservation>,
}

fn normalized(x: i16, y: i16, width: u16, height: u16) -> Option<(u16, u16)> {
    if width < 2 || height < 2 || x < 0 || y < 0 || x as u16 >= width || y as u16 >= height {
        return None;
    }
    let scale = |v: i16, n: u16| {
        ((u32::from(v as u16) * 65535 + u32::from(n - 1) / 2) / u32::from(n - 1)) as u16
    };
    Some((scale(x, width), scale(y, height)))
}

impl Pad {
    pub fn open() -> Result<Self> {
        Self::open_display(&require_local_x11()?)
    }

    fn open_display(display: &str) -> Result<Self> {
        Self::open_mode(display, None, false)
    }

    /// Fixed native 960x540 visual controller with checked, ordered X11
    /// events. No input/connection authority follows from opening it.
    pub fn open_visual() -> Result<Self> {
        let display = require_local_x11()?;
        let observed = geometry::observe_primary()?;
        Self::open_mode(&display, Some(observed), false)
    }

    fn open_mode(
        display: &str,
        observed: Option<DisplayObservation>,
        physical: bool,
    ) -> Result<Self> {
        let extensions = if observed.is_some() {
            vec![Extension::Xkb, Extension::RandR]
        } else {
            vec![Extension::Xkb]
        };
        let (conn, index) = Connection::connect_with_extensions(Some(display), &extensions, &[])?;
        let (width, height) = if physical {
            let d = observed
                .context("Physical surface requires native geometry")?
                .display;
            ensure!(
                d.width >= source_visual::WIDTH && d.height >= source_visual::HEIGHT,
                "Display too small for visible KVM panel"
            );
            (d.width, d.height)
        } else if observed.is_some() {
            (source_visual::WIDTH, source_visual::HEIGHT)
        } else {
            (WIDTH, HEIGHT)
        };
        let screen = conn
            .get_setup()
            .roots()
            .nth(index as usize)
            .context("Missing X11 screen")?;
        let root = screen.root();
        ensure!(
            screen.width_in_pixels() >= width && screen.height_in_pixels() >= height,
            "X11 display is too small for the input pad"
        );
        if let Some(approved) = observed {
            geometry::reject_xwayland(&conn)?;
            geometry::require_randr(&conn)?;
            ensure!(
                geometry::read(&conn, root)? == approved,
                "Local X11 controller geometry changed"
            );
            conn.send_and_check_request(&xcb::randr::SelectInput {
                window: root,
                enable: xcb::randr::NotifyMask::SCREEN_CHANGE
                    | xcb::randr::NotifyMask::CRTC_CHANGE
                    | xcb::randr::NotifyMask::OUTPUT_CHANGE,
            })?;
        }
        let version = conn.wait_for_reply(conn.send_request(&xkb::UseExtension {
            wanted_major: 1,
            wanted_minor: 0,
        }))?;
        ensure!(version.supported(), "XKB 1.0 required");
        let keyboard = Keyboard::read(&conn)?;
        let changes = xkb::EventType::NEW_KEYBOARD_NOTIFY
            | xkb::EventType::MAP_NOTIFY
            | xkb::EventType::NAMES_NOTIFY;
        conn.send_and_check_request(&xkb::SelectEvents {
            device_spec: xkb::Id::UseCoreKbd as xkb::DeviceSpec,
            affect_which: changes,
            clear: xkb::EventType::empty(),
            select_all: changes,
            affect_map: xkb::MapPart::all(),
            map: xkb::MapPart::all(),
            details: &[],
        })?;
        // Use detectable repeat: a held key is not an artificial release/down
        // pair. Do not change the server's global repeat configuration.
        let repeat = conn.wait_for_reply(conn.send_request(&xkb::PerClientFlags {
            device_spec: xkb::Id::UseCoreKbd as xkb::DeviceSpec,
            change: xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
            value: xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
            ctrls_to_change: xkb::BoolCtrl::empty(),
            auto_ctrls: xkb::BoolCtrl::empty(),
            auto_ctrls_values: xkb::BoolCtrl::empty(),
        }))?;
        ensure!(
            repeat
                .value()
                .contains(xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT),
            "X11 detectable auto-repeat unavailable"
        );
        let atoms = Atoms::intern_all(&conn)?;
        let window: x::Window = conn.generate_id();
        let gc: x::Gcontext = conn.generate_id();
        conn.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: window,
            parent: screen.root(),
            x: if physical { 0 } else { 24 },
            y: if physical { 0 } else { 24 },
            width,
            height,
            border_width: if physical { 0 } else { 1 },
            class: x::WindowClass::InputOutput,
            visual: screen.root_visual(),
            value_list: &[
                x::Cw::BackPixel(screen.black_pixel()),
                x::Cw::BorderPixel(screen.white_pixel()),
                x::Cw::EventMask(
                    x::EventMask::EXPOSURE
                        | x::EventMask::VISIBILITY_CHANGE
                        | x::EventMask::STRUCTURE_NOTIFY
                        | x::EventMask::FOCUS_CHANGE
                        | x::EventMask::ENTER_WINDOW
                        | x::EventMask::LEAVE_WINDOW
                        | x::EventMask::KEY_PRESS
                        | x::EventMask::KEY_RELEASE
                        | x::EventMask::BUTTON_PRESS
                        | x::EventMask::BUTTON_RELEASE
                        | x::EventMask::POINTER_MOTION,
                ),
            ],
        })?;
        conn.send_and_check_request(&x::ChangeProperty {
            mode: x::PropMode::Replace,
            window,
            property: atoms.wm_protocols,
            r#type: x::ATOM_ATOM,
            data: &[atoms.wm_delete],
        })?;
        if physical {
            // Request the normal window-manager fullscreen state. Do not
            // override redirect, raise, grab, or force keyboard focus.
            conn.send_and_check_request(&x::ChangeProperty {
                mode: x::PropMode::Replace,
                window,
                property: atoms.wm_state,
                r#type: x::ATOM_ATOM,
                data: &[atoms.wm_fullscreen],
            })?;
        }
        conn.send_and_check_request(&x::CreateGc {
            cid: gc,
            drawable: x::Drawable::Window(window),
            value_list: &[
                x::Gc::Foreground(screen.white_pixel()),
                x::Gc::Background(screen.black_pixel()),
                x::Gc::GraphicsExposures(false),
            ],
        })?;
        let origin = if physical {
            (
                ((width - source_visual::WIDTH) / 2) as i16,
                ((height - source_visual::HEIGHT) / 2) as i16,
            )
        } else {
            (0, 0)
        };
        let visual = observed
            .map(|approved| VisualFrame::open(&conn, window, screen, approved, origin))
            .transpose()?;
        let mut pad = Self {
            conn,
            root,
            window,
            gc,
            wm_protocols: atoms.wm_protocols,
            wm_delete: atoms.wm_delete,
            keyboard,
            keys: BTreeSet::new(),
            blocked_selections: BTreeSet::new(),
            buttons: BTreeSet::new(),
            focused: false,
            inside: false,
            visible: false,
            mapped: false,
            closed: false,
            stop_reason: None,
            width,
            height,
            position: None,
            title: String::new(),
            roster: Vec::new(),
            visual,
            physical: if physical { observed } else { None },
        };
        if physical {
            pad.set_title("IntraLink PHYSICAL X11 | SAFE")?;
        } else if pad.visual.is_some() {
            pad.set_title("IntraLink CONTROL | SAFE")?;
        } else {
            pad.set_title("IntraLink INPUT | LOCAL | connecting")?;
        }
        pad.conn.send_and_check_request(&x::MapWindow { window })?;
        // A window manager can map a managed window asynchronously.
        let started = Instant::now();
        while !pad.mapped || !pad.visible {
            let output = pad.poll()?;
            ensure!(
                !output.closed && started.elapsed() < Duration::from_secs(2),
                "X11 input pad did not become visible"
            );
            if !pad.mapped || !pad.visible {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if physical {
            pad.verify_physical_surface()?;
        }
        Ok(pad)
    }

    pub fn set_title(&mut self, title: &str) -> Result<()> {
        ensure!(
            title.len() <= 180 && title.is_ascii(),
            "Invalid X11 pad title"
        );
        if self.title != title {
            self.conn.send_and_check_request(&x::ChangeProperty {
                mode: x::PropMode::Replace,
                window: self.window,
                property: x::ATOM_WM_NAME,
                r#type: x::ATOM_STRING,
                data: title.as_bytes(),
            })?;
            self.title = title.to_owned();
            self.paint()?;
        }
        Ok(())
    }

    /// Present only current session-local status. No event mapping or input
    /// permission is derived from these decorative cards.
    pub fn set_roster(&mut self, rows: &[DeviceStatus<'_>], bound: bool) -> Result<()> {
        let next = source_roster::prepare(rows, bound)?;
        if self.roster != next {
            self.blocked_selections
                .extend(self.keys.iter().copied().filter(|code| {
                    self.keyboard
                        .key_for_code(*code)
                        .is_some_and(|key| (58..=65).contains(&key.usage()))
                }));
            self.roster = next;
            self.paint()?;
        }
        Ok(())
    }

    /// Present a completed local canvas through a checked offscreen upload.
    /// Only exact fixed geometry may be used for visual control.
    pub fn present_visual(&mut self, pixels: &[u32], size: (usize, usize)) -> Result<()> {
        ensure!(
            !self.closed
                && self.physical.map_or(
                    (self.width, self.height) == (source_visual::WIDTH, source_visual::HEIGHT),
                    |o| (self.width, self.height) == (o.display.width, o.display.height)
                ),
            "Visual controller size changed"
        );
        self.visual
            .as_mut()
            .context("Not a visual controller")?
            .present(&self.conn, self.window, self.gc, pixels, size)
    }

    /// Repaint only a bounded decorative region of a previously presented
    /// physical controller canvas. The source must be native-size and the
    /// caller still owns all foreground consent and input checks.
    pub fn present_physical_region(
        &mut self,
        pixels: &[u32],
        region: intralink_core::overview::Rect,
    ) -> Result<()> {
        ensure!(
            !self.closed && self.physical.is_some(),
            "Not an open physical KVM surface"
        );
        self.verify_physical_surface()?;
        self.visual
            .as_mut()
            .context("Missing physical canvas")?
            .present_region(&self.conn, self.window, self.gc, pixels, region)
    }

    fn paint(&self) -> Result<()> {
        if let Some(visual) = &self.visual {
            return visual.repaint(&self.conn, self.window, self.gc);
        }
        self.conn.send_and_check_request(&x::ClearArea {
            exposures: false,
            window: self.window,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        })?;
        for (y, text) in [
            (32, self.title.as_bytes()),
            (
                62,
                b"F1-F8 select an approved host. F12 returns local. Escape closes." as &[u8],
            ),
            (
                92,
                b"Input is forwarded only while this window is focused and the pointer is inside."
                    as &[u8],
            ),
        ] {
            self.conn.send_and_check_request(&x::ImageText8 {
                drawable: x::Drawable::Window(self.window),
                gc: self.gc,
                x: 16,
                y,
                string: text,
            })?;
        }
        source_roster::paint(&self.conn, self.window, self.gc, &self.roster)?;
        Ok(())
    }

    fn ready(&self) -> bool {
        self.focused && self.inside && self.visible && self.mapped && !self.closed
    }

    fn close(&mut self, reason: &'static str) {
        self.closed = true;
        self.stop_reason.get_or_insert(reason);
    }

    fn interrupt(&mut self, output: &mut Poll) {
        output.interrupted = true;
        output.events.clear();
        self.keys.clear();
        self.buttons.clear();
        self.position = None;
    }

    fn pointer(&mut self, x: i16, y: i16, output: &mut Poll) {
        let position = normalized(x, y, self.width, self.height);
        if position.is_none() {
            self.inside = false;
            self.interrupt(output);
        } else if self.ready() && self.position != position {
            self.position = position;
            if let Some((x, y)) = position {
                output.events.push(PadEvent::Input(Event::Move { x, y }));
            }
        }
    }

    fn key(&mut self, code: u8, down: bool, output: &mut Poll) {
        if !self.ready() {
            return;
        }
        let Some(key) = self.keyboard.key_for_code(code) else {
            if self.visual.is_some() {
                self.interrupt(output);
                return;
            }
            // An unsupported physical key may be held across activation.
            // Track it locally, but never translate it into an arbitrary code.
            if down {
                self.keys.insert(code);
            } else {
                self.keys.remove(&code);
            }
            return;
        };
        if down {
            if !self.keys.insert(code) {
                return;
            }
            self.blocked_selections.remove(&code);
        } else if !self.keys.remove(&code) {
            return;
        }
        if self.visual.is_some() && matches!(key.usage(), 57 | 66 | 71 | 83 | 226 | 227 | 230 | 231)
        {
            self.interrupt(output);
            return;
        }
        match key.usage() {
            41 if down => self.close("local Escape"),
            58..=65 if !down => {
                if !self.blocked_selections.remove(&code) {
                    output
                        .events
                        .push(PadEvent::Select(usize::from(key.usage() - 58)));
                }
            }
            69 if down => output.events.push(PadEvent::Local),
            41 | 58..=66 | 69 => {}
            _ => output
                .events
                .push(PadEvent::Input(Event::Key { key, down })),
        }
    }

    fn button(&mut self, detail: u8, down: bool, output: &mut Poll) {
        if !self.ready() {
            return;
        }
        if down {
            if !self.buttons.insert(detail) {
                return;
            }
        } else if !self.buttons.remove(&detail) {
            return;
        }
        if self.visual.is_some() && !matches!(detail, 1..=7) {
            self.interrupt(output);
            return;
        }
        match detail {
            1..=3 => {
                let button = match detail {
                    1 => Button::Left,
                    2 => Button::Middle,
                    _ => Button::Right,
                };
                output
                    .events
                    .push(PadEvent::Input(Event::Button { button, down }));
            }
            4..=7 if down => output.events.push(PadEvent::Input(Event::Wheel {
                horizontal: detail >= 6,
                steps: if detail == 4 || detail == 7 { 1 } else { -1 },
            })),
            _ => {}
        }
    }

    /// Recheck actual focus and pointer on the owned window. Never select
    /// global keyboard events; only the neutral check queries held-state bits.
    pub fn neutral(&self) -> Result<bool> {
        if !self.ready() || !self.keys.is_empty() || !self.buttons.is_empty() {
            return Ok(false);
        }
        let focus = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::GetInputFocus {}))?;
        if focus.focus() != self.window {
            return Ok(false);
        }
        let pointer = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::QueryPointer {
                window: self.window,
            }))?;
        if !pointer.same_screen()
            || normalized(pointer.win_x(), pointer.win_y(), self.width, self.height).is_none()
            || pointer.mask().bits() & 0x1f00 != 0
        {
            return Ok(false);
        }
        let keys = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::QueryKeymap {}))?;
        Ok(keys.keys().iter().all(|&byte| byte == 0))
    }

    pub fn poll(&mut self) -> Result<Poll> {
        let mut output = Poll::default();
        let mut drained = false;
        let mut mapping_notice = false;
        for _ in 0..LIMIT {
            let Some(event) = self.conn.poll_for_event()? else {
                drained = true;
                break;
            };
            match event {
                xcb::Event::X(x::Event::FocusIn(e)) if e.event() == self.window => {
                    self.focused = true
                }
                xcb::Event::X(x::Event::FocusOut(e)) if e.event() == self.window => {
                    self.focused = false;
                    self.interrupt(&mut output);
                }
                xcb::Event::X(x::Event::EnterNotify(e)) if e.event() == self.window => {
                    self.inside = true
                }
                xcb::Event::X(x::Event::LeaveNotify(e)) if e.event() == self.window => {
                    self.inside = false;
                    self.interrupt(&mut output);
                }
                xcb::Event::X(x::Event::VisibilityNotify(e)) if e.window() == self.window => {
                    self.visible = e.state() == x::Visibility::Unobscured;
                    if !self.visible {
                        self.interrupt(&mut output);
                    }
                }
                xcb::Event::X(x::Event::Expose(e)) if e.window() == self.window => self.paint()?,
                xcb::Event::X(x::Event::ConfigureNotify(e)) if e.window() == self.window => {
                    if self.width != e.width() || self.height != e.height() {
                        self.width = e.width();
                        self.height = e.height();
                        self.interrupt(&mut output);
                        if self.visual.is_some() {
                            self.close("visual controller resized; reopen");
                        }
                    }
                }
                xcb::Event::X(x::Event::KeyPress(e))
                    if e.event() == self.window && e.response_type() & 0x80 == 0 =>
                {
                    self.key(e.detail(), true, &mut output)
                }
                xcb::Event::X(x::Event::KeyRelease(e))
                    if e.event() == self.window && e.response_type() & 0x80 == 0 =>
                {
                    self.key(e.detail(), false, &mut output)
                }
                xcb::Event::X(x::Event::MotionNotify(e))
                    if e.event() == self.window && e.response_type() & 0x80 == 0 =>
                {
                    self.pointer(e.event_x(), e.event_y(), &mut output)
                }
                xcb::Event::X(x::Event::ButtonPress(e))
                    if e.event() == self.window && e.response_type() & 0x80 == 0 =>
                {
                    self.pointer(e.event_x(), e.event_y(), &mut output);
                    self.button(e.detail(), true, &mut output);
                }
                xcb::Event::X(x::Event::ButtonRelease(e))
                    if e.event() == self.window && e.response_type() & 0x80 == 0 =>
                {
                    self.pointer(e.event_x(), e.event_y(), &mut output);
                    self.button(e.detail(), false, &mut output);
                }
                xcb::Event::X(x::Event::UnmapNotify(e)) if e.window() == self.window => {
                    self.close("pad unmapped");
                }
                xcb::Event::X(x::Event::DestroyNotify(e)) if e.window() == self.window => {
                    self.close("pad destroyed");
                }
                xcb::Event::X(x::Event::ClientMessage(e)) if e.window() == self.window => {
                    if e.r#type() == self.wm_protocols
                        && matches!(e.data(), x::ClientMessageData::Data32(data) if data[0] == self.wm_delete.resource_id())
                    {
                        self.close("window manager close");
                    }
                }
                xcb::Event::RandR(_) if self.visual.is_some() => {
                    self.close("local display configuration changed")
                }
                xcb::Event::X(x::Event::MappingNotify(_)) | xcb::Event::Xkb(_) => {
                    mapping_notice = true;
                }
                _ => {}
            }
            if self.closed {
                break;
            }
        }
        if !drained && !self.closed {
            self.close("event batch limit exceeded");
        }
        if !self.closed && mapping_notice && Keyboard::read(&self.conn)? != self.keyboard {
            self.close("native keyboard or pointer map changed");
        }
        if !self.closed
            && let Some(visual) = self.visual.as_mut()
        {
            visual.verify(&self.conn, self.root)?;
        }
        if !self.closed {
            // Pipeline independent queries and confirm actual focus.
            let focus_request = self.conn.send_request(&x::GetInputFocus {});
            let pointer_request = self.conn.send_request(&x::QueryPointer {
                window: self.window,
            });
            let attrs_request = self.conn.send_request(&x::GetWindowAttributes {
                window: self.window,
            });
            let focus = self.conn.wait_for_reply(focus_request)?;
            let pointer = self.conn.wait_for_reply(pointer_request)?;
            let attrs = self.conn.wait_for_reply(attrs_request)?;
            if self.physical.is_some() {
                self.verify_physical_surface()?;
                ensure!(
                    !pointer.same_screen()
                        || (pointer.root_x(), pointer.root_y())
                            == (pointer.win_x(), pointer.win_y()),
                    "Physical window moved from root origin"
                );
            }
            let focused = focus.focus() == self.window;
            let inside = pointer.same_screen()
                && normalized(pointer.win_x(), pointer.win_y(), self.width, self.height).is_some();
            let mapped = attrs.map_state() == x::MapState::Viewable;
            if (self.focused && !focused) || (self.inside && !inside) || (self.mapped && !mapped) {
                self.interrupt(&mut output);
            }
            if self.mapped && !mapped {
                self.close("pad no longer viewable");
            }
            self.focused = focused;
            self.inside = inside;
            self.mapped = mapped;
            if self.ready() && !output.interrupted {
                self.pointer(pointer.win_x(), pointer.win_y(), &mut output);
            }
        }
        output.ready = self.ready();
        output.closed = self.closed;
        output.stop_reason = self.stop_reason;
        if !output.ready || output.interrupted || output.closed {
            output.events.clear();
        }
        Ok(output)
    }

    pub fn position(&self) -> Option<(u16, u16)> {
        if self.ready() { self.position } else { None }
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        if let Some(visual) = &self.visual {
            visual.close(&self.conn);
        }
        let _ = self.conn.send_and_check_request(&x::FreeGc { gc: self.gc });
        let _ = self.conn.send_and_check_request(&x::DestroyWindow {
            window: self.window,
        });
    }
}

#[path = "source_physical.rs"]
mod physical;
#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
