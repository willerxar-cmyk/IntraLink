//! Owned foreground KVM panel, local gestures and acknowledged transition cue.
use super::*;
use crate::input_portal::{DURATION_MS, Mode, Patch};
use intralink_core::{input::Button, overview::Rect};
use spatial::Layout;
const ARM_BUTTON: Rect = Rect {
    x: 16,
    y: 486,
    w: 220,
    h: 40,
};
const STOP_BUTTON: Rect = Rect {
    x: 740,
    y: 486,
    w: 204,
    h: 40,
};

/// An owned window click is the only way to arm. Every new gesture starts
/// neutral; any mixed/interrupted batch cancels it.
#[derive(Default)]
pub(super) struct ArmGesture {
    primed: bool,
    click: canvas::Click,
    point: Option<(usize, usize)>,
    down: bool,
}
impl ArmGesture {
    fn hit(p: (usize, usize)) -> Option<Action> {
        if ARM_BUTTON.contains(p.0, p.1) {
            Some(Action::Arm)
        } else if STOP_BUTTON.contains(p.0, p.1) {
            Some(Action::Close)
        } else {
            None
        }
    }
    pub(super) fn action(&mut self, poll: &Poll, window: &Window) -> Result<Option<Action>> {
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
            if motions_only(poll) && window.neutral()? {
                self.primed = true;
                self.point = window
                    .physical_position()
                    .and_then(|p| window.physical_canvas_point(p));
                self.click.step(true, false, None);
            }
            return Ok(None);
        }
        let screen = window.physical_screen()?;
        let mut result = None;
        for event in &poll.events {
            match *event {
                PadEvent::Input(Event::Move { x, y }) => {
                    self.point = window.physical_canvas_point(screen.from_normalized(x, y))
                }
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down,
                }) => self.down = down,
                _ => unreachable!("prechecked arm batch"),
            }
            if let Some(action) = self
                .click
                .step(true, self.down, self.point.and_then(Self::hit))
            {
                if result.is_some() {
                    *self = Self::default();
                    return Ok(None);
                }
                result = Some(action);
            }
        }
        if result.is_some() {
            let neutral = window.neutral()?;
            *self = Self::default();
            return Ok(result.filter(|_| neutral));
        }
        Ok(None)
    }
}

struct Cue {
    transfer: Transfer,
    started: Instant,
}
pub(super) struct Panel {
    canvas: Vec<u32>,
    patch: Patch,
    cue: Option<Cue>,
    painted: Option<(bool, u8, u64)>,
    last: Option<Instant>,
    animating: bool,
}
impl Panel {
    pub(super) fn new() -> Self {
        Self {
            canvas: vec![0; SIZE.0 * SIZE.1],
            patch: Patch::default(),
            cue: None,
            painted: None,
            last: None,
            animating: false,
        }
    }
    pub(super) fn transition(&mut self, t: Transfer) {
        self.cue = Some(Cue {
            transfer: t,
            started: Instant::now(),
        });
        self.painted = None;
    }
    pub(super) fn draw(
        &mut self,
        window: &mut Window,
        layout: &Layout,
        names: &[&str],
        armed: bool,
        id: u8,
        seconds: u64,
    ) -> Result<()> {
        let state = (armed, id, seconds);
        let animate = self
            .cue
            .as_ref()
            .is_some_and(|c| c.started.elapsed().as_millis() < DURATION_MS)
            && layout.config.portal != Mode::Off;
        if self.painted == Some(state) && !animate && !self.animating {
            return Ok(());
        }
        if animate
            && self.painted == Some(state)
            && self.last.is_some_and(|t| t.elapsed() < PRESENT)
        {
            return Ok(());
        }
        self.patch.restore(&mut self.canvas, SIZE);
        self.canvas.fill(0x101923);
        let title = if id > 0 {
            format!("REMOTE INPUT ACTIVE / {}", names[usize::from(id)])
        } else if armed {
            "LOCAL / ARMED - MOVE TO A SHARED EDGE".into()
        } else {
            "LOCAL / SAFE - CLICK ARM EDGES".into()
        };
        let text = |buf: &mut [u32], at: (usize, usize), value: &str, scale, color| {
            crate::desktop::overview::text(
                buf,
                at,
                value,
                scale,
                (SIZE.0 - at.0) / (6 * scale),
                color,
            )
        };
        text(
            &mut self.canvas,
            (16, 12),
            "INTRALINK / PHYSICAL X11",
            2,
            0xeff5fa,
        );
        text(&mut self.canvas, (16, 37), &title, 1, 0x63ddc2);
        text(
            &mut self.canvas,
            (700, 37),
            &format!("{seconds} SEC / F12 OR ESC"),
            1,
            0xffbd70,
        );
        layout.paint(&mut self.canvas, names, Some(id), false);
        for (r, label, enabled) in [
            (
                ARM_BUTTON,
                if armed { "ARMED" } else { "ARM EDGES" },
                !armed,
            ),
            (
                STOP_BUTTON,
                if id == 0 { "STOP / CLOSE" } else { "F12 / ESC" },
                id == 0,
            ),
        ] {
            overview::fill(
                &mut self.canvas,
                r,
                if enabled { 0x08685c } else { 0x35404e },
            );
            text(&mut self.canvas, (r.x + 12, r.y + 12), label, 2, 0xeff5fa);
        }
        text(
            &mut self.canvas,
            (250, 494),
            "FOREGROUND ONLY / NO GLOBAL HOOK",
            1,
            0xa8b9ca,
        );
        text(
            &mut self.canvas,
            (250, 511),
            "ENTRY MARKER IS NOT A LIVE CURSOR",
            1,
            0xa8b9ca,
        );
        if let Some(cue) = self.cue.as_ref() {
            let t = cue.transfer;
            if let Some(r) = layout.rect(t.target) {
                let axis = |v: u16, n: usize| (usize::from(v) * (n - 1) + 32767) / 65535;
                let at = (r.x + axis(t.x, r.w), r.y + axis(t.y, r.h));
                // Acknowledged entry only, clipped to the local panel.
                overview::fill(
                    &mut self.canvas,
                    Rect {
                        x: at.0.saturating_sub(2),
                        y: at.1.saturating_sub(2),
                        w: 5,
                        h: 5,
                    },
                    0x63ddc2,
                );
                self.patch.draw(
                    &mut self.canvas,
                    SIZE,
                    at,
                    (cue.started.elapsed().as_millis() as f32 / DURATION_MS as f32).min(1.0),
                    true,
                    layout.config.portal,
                );
            }
        }
        window.present_visual(&self.canvas, SIZE)?;
        self.painted = Some(state);
        self.animating = animate;
        self.last = Some(Instant::now());
        Ok(())
    }
}
