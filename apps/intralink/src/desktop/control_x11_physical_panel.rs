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
    #[cfg(test)]
    fixture_metrics: FixtureMetrics,
}

#[cfg(test)]
#[derive(Default)]
struct FixtureMetrics {
    full: usize,
    partial: usize,
    partial_pixels: usize,
    full_max: Duration,
    partial_max: Duration,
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
            #[cfg(test)]
            fixture_metrics: FixtureMetrics::default(),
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
        #[cfg(test)]
        let measured = Instant::now();
        let full = self.painted != Some(state);
        let previous = self.patch.bounds();
        self.patch.restore(&mut self.canvas, SIZE);
        if full {
            self.paint_base(layout, names, armed, id, seconds);
        }
        self.paint_cue(layout, full);
        if full {
            window.present_visual(&self.canvas, SIZE)?;
            #[cfg(test)]
            {
                self.fixture_metrics.full += 1;
                self.fixture_metrics.full_max =
                    self.fixture_metrics.full_max.max(measured.elapsed());
            }
        } else if let Some(region) = union(previous, self.patch.bounds()) {
            window.present_physical_region(&self.canvas, region)?;
            #[cfg(test)]
            {
                self.fixture_metrics.partial += 1;
                self.fixture_metrics.partial_pixels =
                    self.fixture_metrics.partial_pixels.max(region.w * region.h);
                self.fixture_metrics.partial_max =
                    self.fixture_metrics.partial_max.max(measured.elapsed());
            }
        }
        self.painted = Some(state);
        self.animating = animate;
        self.last = Some(Instant::now());
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn report_fixture(&self) {
        let m = &self.fixture_metrics;
        println!(
            "X11_PHYSICAL_PANEL_METRICS full={} partial={} partial_max_pixels={} full_max_ms={:.3} partial_max_ms={:.3}",
            m.full,
            m.partial,
            m.partial_pixels,
            m.full_max.as_secs_f64() * 1000.0,
            m.partial_max.as_secs_f64() * 1000.0
        );
    }

    fn paint_base(&mut self, layout: &Layout, names: &[&str], armed: bool, id: u8, seconds: u64) {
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
    }

    fn paint_cue(&mut self, layout: &Layout, marker: bool) {
        if let Some(cue) = self.cue.as_ref() {
            let t = cue.transfer;
            if let Some(r) = layout.rect(t.target) {
                let axis = |v: u16, n: usize| (usize::from(v) * (n - 1) + 32767) / 65535;
                let at = (r.x + axis(t.x, r.w), r.y + axis(t.y, r.h));
                // The marker is part of the static canvas. Partial updates
                // restore the exact saved pixels before drawing the next cue.
                if marker {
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
                }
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
    }
}

fn union(previous: Option<Rect>, current: Option<Rect>) -> Option<Rect> {
    match (previous, current) {
        (Some(a), Some(b)) => {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Some(Rect {
                x,
                y,
                w: (a.x + a.w).max(b.x + b.w) - x,
                h: (a.y + a.h).max(b.y + b.h) - y,
            })
        }
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_cue_region_covers_restoration_and_new_pixels() {
        let a = Rect {
            x: 0,
            y: 10,
            w: 20,
            h: 15,
        };
        let b = Rect {
            x: 15,
            y: 4,
            w: 20,
            h: 15,
        };
        assert_eq!(
            union(Some(a), Some(b)),
            Some(Rect {
                x: 0,
                y: 4,
                w: 35,
                h: 21
            })
        );
        assert_eq!(union(Some(a), None), Some(a));
        assert_eq!(union(None, Some(b)), Some(b));
        assert_eq!(union(None, None), None);
    }
}
