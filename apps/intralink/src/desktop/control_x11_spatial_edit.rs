//! Local-only native X11 topology draft. Its gestures cannot emit input records.
use super::{Action, Window, events};
use crate::topology_store::{Config, Store};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    display_geometry::{self, Viewport},
    input::{Button, Event},
    overview::{self, Rect},
    screen_topology::Topology,
};
use intralink_input_x11::{PadEvent, Poll};

pub(super) const AREA: Rect = Rect {
    x: 16,
    y: 62,
    w: 928,
    h: 410,
};
const RESET: Rect = Rect {
    x: 16,
    y: 486,
    w: 126,
    h: 40,
};
const PORTAL: Rect = Rect {
    x: 154,
    y: 486,
    w: 208,
    h: 40,
};
const CANCEL: Rect = Rect {
    x: 660,
    y: 486,
    w: 126,
    h: 40,
};
const SAVE: Rect = Rect {
    x: 798,
    y: 486,
    w: 146,
    h: 40,
};

pub(super) const BG: u32 = 0x101923;
const CARD: u32 = 0x223245;
const ACCENT: u32 = 0x63ddc2;
const INK: u32 = 0xeff5fa;
const MUTED: u32 = 0xa8b9ca;

#[derive(Clone)]
pub(in crate::desktop::control_x11) struct Layout {
    pub config: Config,
    topology: Topology,
    view: Viewport,
}
impl Layout {
    pub fn new(config: Config) -> Result<Self> {
        let topology = display_geometry::topology(&config.placements)
            .context("Invalid or overlapping geometry")?;
        let view = Viewport::fit(&topology, AREA.w as u16, AREA.h as u16)
            .context("Geometry cannot be displayed")?;
        Ok(Self {
            config,
            topology,
            view,
        })
    }
    pub fn connected(&self) -> bool {
        self.topology.connected()
    }
    pub fn rect(&self, id: u8) -> Option<Rect> {
        let screen = *self.topology.screens().iter().find(|s| s.id == id)?;
        let (l, t, r, b) = self.view.rect(screen);
        Some(Rect {
            x: AREA.x + l as usize,
            y: AREA.y + t as usize,
            w: (r - l) as usize,
            h: (b - t) as usize,
        })
    }
    pub fn hit(&self, at: (usize, usize)) -> Option<u8> {
        self.topology
            .screens()
            .iter()
            .map(|s| s.id)
            .find(|id| self.rect(*id).is_some_and(|r| r.contains(at.0, at.1)))
    }
    pub fn moved(&self, id: u8, delta: (i32, i32)) -> Result<Self> {
        ensure!(id != 0, "BASE remains anchored");
        let mut config = self.config.clone();
        let old = *config
            .placements
            .get(usize::from(id))
            .context("Unknown CLIENT")?;
        let (dx, dy) = self.view.delta(delta.0, delta.1);
        let desired = (
            old.x.checked_add(dx).context("X overflow")?,
            old.y.checked_add(dy).context("Y overflow")?,
        );
        let tolerance = self.view.delta(12, 0).0.unsigned_abs().min(16384);
        config.placements[usize::from(id)] =
            display_geometry::snapped(&config.placements, id, desired, tolerance)
                .context("Overlapping or invalid drop")?;
        Self::new(config)
    }
    pub fn paint(&self, canvas: &mut [u32], names: &[&str], selected: Option<u8>, editing: bool) {
        overview::fill(canvas, AREA, BG);
        for p in &self.config.placements {
            let r = self.rect(p.id).expect("Validated placement");
            let border = if p.id == 0 || selected == Some(p.id) {
                ACCENT
            } else {
                MUTED
            };
            overview::fill(canvas, r, border);
            if r.w > 2 && r.h > 2 {
                overview::fill(
                    canvas,
                    Rect {
                        x: r.x + 1,
                        y: r.y + 1,
                        w: r.w - 2,
                        h: r.h - 2,
                    },
                    if selected == Some(p.id) {
                        0x174c40
                    } else {
                        CARD
                    },
                );
            }
            if r.w < 20 || r.h < 12 {
                continue;
            }
            let max = (r.w - 8) / 6;
            crate::desktop::overview::text(
                canvas,
                (r.x + 4, r.y + 4),
                names[usize::from(p.id)],
                1,
                max,
                INK,
            );
            if r.h >= 26 {
                let d = p.display;
                crate::desktop::overview::text(
                    canvas,
                    (r.x + 4, r.y + 15),
                    &format!("{}X{} / {}%", d.width, d.height, d.scale),
                    1,
                    max,
                    MUTED,
                );
            }
            if editing && r.h >= 38 {
                crate::desktop::overview::text(
                    canvas,
                    (r.x + 4, r.y + 27),
                    &format!("{} DEG / {},{}", p.display.rotation, p.x, p.y),
                    1,
                    max,
                    MUTED,
                );
            }
        }
    }
}
pub(super) fn label(canvas: &mut [u32], at: (usize, usize), value: &str, scale: usize, color: u32) {
    if at.0 < overview::WIDTH && at.1 < overview::HEIGHT {
        crate::desktop::overview::text(
            canvas,
            at,
            value,
            scale,
            (overview::WIDTH - at.0) / (6 * scale),
            color,
        );
    }
}
pub(super) fn button(canvas: &mut [u32], r: Rect, value: &str, enabled: bool) {
    overview::fill(canvas, r, if enabled { 0x08685c } else { 0x35404e });
    let count = value.chars().count().min(r.w / 12);
    crate::desktop::overview::text(
        canvas,
        (r.x + (r.w - count * 12) / 2, r.y + (r.h - 14) / 2),
        value,
        2,
        count,
        INK,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditAction {
    Reset,
    Portal,
    Cancel,
    Save,
    Select(u8),
    Drag(u8, (i32, i32)),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Button(EditAction),
    Client(u8),
}
#[derive(Default)]
struct LocalDrag {
    primed: bool,
    point: Option<(usize, usize)>,
    press: Option<(Hit, (usize, usize))>,
    down: bool,
}
impl LocalDrag {
    fn hit(layout: &Layout, point: (usize, usize), can_save: bool) -> Option<Hit> {
        for (rect, action, enabled) in [
            (RESET, EditAction::Reset, true),
            (PORTAL, EditAction::Portal, true),
            (CANCEL, EditAction::Cancel, true),
            (SAVE, EditAction::Save, can_save),
        ] {
            if enabled && rect.contains(point.0, point.1) {
                return Some(Hit::Button(action));
            }
        }
        layout.hit(point).filter(|id| *id != 0).map(Hit::Client)
    }
    fn action(
        &mut self,
        poll: &Poll,
        window: &Window,
        layout: &Layout,
        can_save: bool,
    ) -> Result<Option<EditAction>> {
        if !poll.ready
            || poll.interrupted
            || poll.closed
            || poll.events.iter().any(|e| {
                !matches!(
                    e,
                    PadEvent::Input(
                        Event::Move { .. }
                            | Event::Button {
                                button: Button::Left,
                                ..
                            }
                    )
                )
            })
        {
            *self = Self::default();
            return Ok(None);
        }
        if !self.primed {
            if poll
                .events
                .iter()
                .all(|e| matches!(e, PadEvent::Input(Event::Move { .. })))
                && window.neutral()?
            {
                self.primed = true;
                self.point = events::position(window);
            }
            return Ok(None);
        }
        let mut result = None;
        for e in &poll.events {
            match *e {
                PadEvent::Input(Event::Move { x, y }) => self.point = Some(events::point(x, y)),
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down: true,
                }) if !self.down => {
                    self.down = true;
                    self.press = self
                        .point
                        .and_then(|p| Self::hit(layout, p, can_save).map(|hit| (hit, p)));
                }
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down: false,
                }) if self.down => {
                    self.down = false;
                    let next = self
                        .press
                        .take()
                        .zip(self.point)
                        .and_then(|((hit, start), end)| match hit {
                            Hit::Button(a) => {
                                (Self::hit(layout, end, can_save) == Some(hit)).then_some(a)
                            }
                            Hit::Client(id) if AREA.contains(end.0, end.1) => {
                                let delta =
                                    (end.0 as i32 - start.0 as i32, end.1 as i32 - start.1 as i32);
                                Some(if delta == (0, 0) {
                                    EditAction::Select(id)
                                } else {
                                    EditAction::Drag(id, delta)
                                })
                            }
                            _ => None,
                        });
                    if result.is_some() {
                        *self = Self::default();
                        return Ok(None);
                    }
                    result = next;
                }
                _ => {}
            }
        }
        self.point = events::position(window);
        if result.is_some() {
            let valid = window.neutral()?;
            *self = Self::default();
            return Ok(result.filter(|_| valid));
        }
        Ok(None)
    }
}

pub(super) struct Draft {
    pub store: Store,
    pub layout: Layout,
    selected: Option<u8>,
    notice: &'static str,
    gesture: LocalDrag,
    save_ready: bool,
}
impl Draft {
    pub fn open(store: Store) -> Result<Self> {
        let (config, notice) = match store.load() {
            Ok(Some(config)) => (config, "SAVED POSITIONS RESTORED / REVIEW AND SAVE"),
            Ok(None) => (store.defaults(), "DRAG CLIENTS / TOUCH EDGES TO CONNECT"),
            Err(error) => {
                eprintln!("Saved topology unavailable: {error:#}");
                (
                    store.defaults(),
                    "SAVED FILE INVALID / SAVE EXPLICITLY REPLACES",
                )
            }
        };
        let layout = Layout::new(config)?;
        let save_ready = layout.connected() && store.validate(&layout.config).is_ok();
        Ok(Self {
            store,
            layout,
            selected: None,
            notice,
            gesture: LocalDrag::default(),
            save_ready,
        })
    }
    pub fn can_save(&self) -> bool {
        self.save_ready
    }
    pub fn event(&mut self, poll: &Poll, window: &Window) -> Result<Option<Action>> {
        let can_save = self.can_save();
        Ok(self
            .gesture
            .action(poll, window, &self.layout, can_save)?
            .map(Action::LayoutEdit))
    }
    pub fn edit(&mut self, action: EditAction) -> Result<()> {
        match action {
            EditAction::Reset => {
                self.layout = Layout::new(self.store.defaults())?;
                self.selected = None;
                self.notice = "DEFAULT POSITIONS / SAVE TO REVIEW";
            }
            EditAction::Portal => self.layout.config.portal = self.layout.config.portal.next(),
            EditAction::Select(id) => self.selected = Some(id),
            EditAction::Drag(id, delta) => {
                self.selected = Some(id);
                match self.layout.moved(id, delta) {
                    Ok(layout) => {
                        self.layout = layout;
                        self.notice = "POSITION UPDATED / TOUCH EDGES TO CONNECT";
                    }
                    Err(e) => {
                        eprintln!("Layout drop: {e:#}");
                        self.notice = "INVALID DROP / PREVIOUS POSITION KEPT";
                    }
                }
            }
            EditAction::Save | EditAction::Cancel => anyhow::bail!("Unexpected local draft action"),
        }
        // Topology validation is paid only after a completed local edit.
        self.save_ready =
            self.layout.connected() && self.store.validate(&self.layout.config).is_ok();
        self.gesture = LocalDrag::default();
        Ok(())
    }
    pub fn paint(&self, canvas: &mut [u32], names: &[&str]) {
        canvas.fill(BG);
        label(canvas, (16, 12), "INTRALINK / ARRANGE DISPLAYS", 2, INK);
        label(canvas, (16, 36), self.notice, 1, ACCENT);
        label(
            canvas,
            (16, 48),
            "READ-ONLY DISPLAY GEOMETRY / DRAG A CLIENT / BASE IS FIXED",
            1,
            MUTED,
        );
        self.layout.paint(canvas, names, self.selected, true);
        button(canvas, RESET, "RESET", true);
        button(
            canvas,
            PORTAL,
            &format!("CUE PREF {}", self.layout.config.portal.label()),
            true,
        );
        button(canvas, CANCEL, "CANCEL", true);
        button(canvas, SAVE, "SAVE", self.can_save());
        label(
            canvas,
            (378, 495),
            if self.can_save() {
                "ALL EDGES CONNECTED"
            } else if self.layout.connected() {
                "LAYOUT OUT OF RANGE"
            } else {
                "CONNECT ALL SCREENS"
            },
            1,
            if self.can_save() { ACCENT } else { 0xffbd70 },
        );
        label(canvas, (378, 512), "NO INPUT WHILE EDITING", 1, MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{topology_portal_mode::Mode, topology_store::Observed};
    use intralink_core::display_geometry::{Display, Placement};
    use iroh::SecretKey;
    fn display(w: u16, h: u16) -> Display {
        Display {
            width: w,
            height: h,
            scale: 100,
            rotation: 0,
        }
    }
    #[test]
    fn drag_preserves_measured_geometry_and_rejects_overlap() -> Result<()> {
        let config = Config {
            placements: vec![
                Placement {
                    id: 0,
                    x: 0,
                    y: 0,
                    display: display(1024, 768),
                },
                Placement {
                    id: 1,
                    x: 1024,
                    y: 0,
                    display: display(1920, 1080),
                },
            ],
            portal: Mode::Full,
        };
        let layout = Layout::new(config.clone())?;
        let r = layout.rect(1).unwrap();
        assert_eq!(layout.hit((r.x, r.y)), Some(1));
        assert_eq!(layout.hit((0, 0)), None);
        assert_eq!(
            layout.hit((layout.rect(0).unwrap().x, layout.rect(0).unwrap().y)),
            Some(0)
        );
        assert!(layout.moved(0, (5, 5)).is_err());
        let scale = layout.view.delta(1, 0).0;
        assert!(scale > 0);
        let invalid = layout.moved(1, (-((r.w / 2) as i32), 0));
        assert!(invalid.is_err());
        assert_eq!(layout.config.placements, config.placements);
        let far = layout.moved(1, (100, 0))?;
        assert!(!far.connected());
        assert_eq!(
            far.config.placements[1].display,
            config.placements[1].display
        );
        Ok(())
    }
    #[test]
    fn saved_geometry_is_only_a_draft_until_review() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.vault");
        let base = SecretKey::generate().public();
        let peer = SecretKey::generate().public();
        let observed = Observed {
            monitor: 7,
            display: display(1024, 768),
        };
        let store = || {
            Store::new(&path, base, vec![peer], observed)?.with_displays(vec![display(1920, 1080)])
        };
        let mut first = Draft::open(store()?)?;
        assert!(!path.with_file_name("test.vault.kvm-topology").exists());
        first.edit(EditAction::Portal)?;
        first.store.save(&first.layout.config)?;
        let next = Draft::open(store()?)?;
        assert_eq!(next.layout.config.portal.label(), "REDUCED");
        assert!(next.layout.connected());
        Ok(())
    }
}
