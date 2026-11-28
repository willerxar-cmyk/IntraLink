//! Optional feedback on generated panel pixels or the local return overlay.
use super::super::portal::{self, Patch};
use super::*;
use intralink_input_win::{EntryPortal, PortalStyle};

pub(super) fn paint_focus_confirmation(canvas: &mut [u32], name: &str) {
    canvas.fill(ui::BG);
    ui::label(
        canvas,
        32,
        32,
        "INTRALINK / LOCAL CONFIRMATION",
        3,
        ui::ACCENT,
    );
    ui::label(
        canvas,
        32,
        112,
        "WINDOWS REQUIRES YOUR FOCUS CONFIRMATION",
        2,
        ui::INK,
    );
    ui::label(canvas, 32, 175, name, 3, ui::ACCENT);
    ui::label(
        canvas,
        32,
        250,
        "CLICK CONFIRM TO HAND OFF / NO REMOTE INPUT YET",
        2,
        ui::MUTED,
    );
    ui::label(
        canvas,
        32,
        320,
        "8 SECOND LIMIT / ESC OR F12 CANCELS",
        2,
        0xffbd70,
    );
    ui::button(canvas, START, "CONFIRM", true);
    ui::button(canvas, CLOSE, "CANCEL", true);
}

const ENTRY: Rect = Rect {
    x: 632,
    y: 112,
    w: 280,
    h: 158,
};
const FRAME: Duration = Duration::from_millis(16);

pub(super) fn paint_capture(canvas: &mut [u32], name: &str, active: bool) {
    canvas.fill(ui::BG);
    ui::label(canvas, 32, 30, "INTRALINK / REMOTE INPUT", 3, ui::ACCENT);
    ui::label(
        canvas,
        32,
        110,
        if active {
            "CONTROL ACTIVE"
        } else {
            "WAITING FOR CLIENT ACK"
        },
        3,
        ui::INK,
    );
    crate::desktop::draw_label(canvas, (32, 174), name, 2, 45, ui::ACCENT);
    ui::label(
        canvas,
        32,
        226,
        if active {
            "MOUSE + KEYBOARD / CLIENT"
        } else {
            "NO INPUT BEFORE ACK"
        },
        2,
        ui::INK,
    );
    ui::label(
        canvas,
        32,
        306,
        "MOVE THROUGH ITS SHARED EDGE TO RETURN",
        2,
        ui::MUTED,
    );
    ui::label(
        canvas,
        32,
        410,
        "F12 / ESC - STOP AND RETURN TO LOCAL",
        3,
        0xffbd70,
    );
    ui::label(
        canvas,
        32,
        475,
        "SYSTEM SHORTCUTS AND UNSUPPORTED KEYS STOP THE PREVIEW",
        1,
        ui::MUTED,
    );
    overview::fill(canvas, ENTRY, 0x57748f);
    overview::fill(
        canvas,
        Rect {
            x: ENTRY.x + 2,
            y: ENTRY.y + 2,
            w: ENTRY.w - 4,
            h: ENTRY.h - 4,
        },
        0x162534,
    );
    ui::label(
        canvas,
        ENTRY.x,
        60,
        if active {
            "ACKNOWLEDGED ENTRY"
        } else {
            "WAITING FOR ACK"
        },
        1,
        ui::MUTED,
    );
}

/// An acknowledged normalized entry is projected into a dedicated local
/// diagram, not mistaken for the current physical or remote cursor.
fn entry_point(position: (u16, u16)) -> (usize, usize) {
    let project = |value: u16, extent: usize| (usize::from(value) * (extent - 1) + 32767) / 65535;
    (
        ENTRY.x + 8 + project(position.0, ENTRY.w - 16),
        ENTRY.y + 8 + project(position.1, ENTRY.h - 16),
    )
}

#[derive(Default)]
pub(super) struct PanelCue {
    patch: Patch,
    animation: Option<(Instant, (usize, usize), Mode)>,
    last: Option<Instant>,
}

impl PanelCue {
    pub fn clear(&mut self, canvas: &mut [u32]) {
        self.patch.restore(canvas, (WIDTH, HEIGHT));
        self.animation = None;
        self.last = None;
    }

    pub fn begin(&mut self, canvas: &mut [u32], position: (u16, u16), mode: Mode, now: Instant) {
        self.clear(canvas);
        let at = entry_point(position);
        // Mark the last ACKed entry only. This is not a synthetic cursor.
        overview::fill(
            canvas,
            Rect {
                x: at.0 - 3,
                y: at.1 - 3,
                w: 7,
                h: 7,
            },
            ui::ACCENT,
        );
        if mode != Mode::Off {
            self.animation = Some((now, at, mode));
        }
    }

    fn render(&mut self, canvas: &mut [u32], now: Instant) -> bool {
        let Some((started, at, mode)) = self.animation else {
            return false;
        };
        let elapsed = now.saturating_duration_since(started).as_millis();
        if elapsed >= portal::DURATION_MS {
            let restored = self.patch.restore(canvas, (WIDTH, HEIGHT));
            self.animation = None;
            self.last = None;
            return restored;
        }
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < FRAME)
        {
            return false;
        }
        self.last = Some(now);
        self.patch.draw(
            canvas,
            (WIDTH, HEIGHT),
            at,
            elapsed as f32 / portal::DURATION_MS as f32,
            true,
            mode,
        );
        true
    }

    pub fn pump(&mut self, window: &mut Window, canvas: &mut [u32], now: Instant) -> Result<()> {
        // One event pump per iteration; no second pump that could discard
        // sampled keys/wheel, no sleep and no visual delay before ACKs.
        if self.render(canvas, now) {
            window
                .update_with_buffer(canvas, WIDTH, HEIGHT)
                .map_err(|e| anyhow::anyhow!("Physical transition panel: {e}"))?;
        } else {
            window.update();
        }
        Ok(())
    }
}

/// Native local return overlay, shown only after the capture is destroyed.
/// Optional visuals may fail without changing a confirmed owner.
pub(super) struct BaseCue(Option<EntryPortal>);
impl BaseCue {
    pub fn new(mode: Mode) -> Self {
        let style = match mode {
            Mode::Full => PortalStyle::Full,
            Mode::Reduced => PortalStyle::Reduced,
            Mode::Off => return Self(None),
        };
        Self(match EntryPortal::new(style) {
            Ok(portal) => Some(portal),
            Err(e) => {
                eprintln!("Optional local return cue unavailable: {e:#}");
                None
            }
        })
    }
    pub fn arrive(&mut self, screen: PhysicalScreen, x: u16, y: u16, now: Instant) {
        if let Some(portal) = self.0.as_mut()
            && let Err(e) = portal.begin(screen, x, y, now)
        {
            eprintln!("Optional local return cue disabled: {e:#}");
            self.0 = None;
        }
    }
    pub fn poll(&mut self, now: Instant) {
        if let Some(portal) = self.0.as_mut()
            && let Err(e) = portal.poll(now)
        {
            eprintln!("Optional local return cue disabled: {e:#}");
            self.0 = None;
        }
    }
    pub fn hide(&mut self) {
        if let Some(portal) = self.0.as_mut() {
            portal.hide();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_cue_has_exact_entry_endpoints_and_restores_local_pixels() {
        assert_eq!(entry_point((0, 0)), (ENTRY.x + 8, ENTRY.y + 8));
        assert_eq!(
            entry_point((65535, 65535)),
            (ENTRY.x + ENTRY.w - 9, ENTRY.y + ENTRY.h - 9)
        );
        let now = Instant::now();
        for mode in [Mode::Full, Mode::Reduced, Mode::Off] {
            let mut panel = PanelCue::default();
            let mut pixels = vec![0; WIDTH * HEIGHT];
            paint_capture(&mut pixels, "GENERATED", true);
            panel.begin(&mut pixels, (65535, 0), mode, now);
            let before = pixels.clone();
            let drawn = panel.render(&mut pixels, now + Duration::from_millis(100));
            assert_eq!(drawn, mode != Mode::Off);
            if mode != Mode::Off {
                assert_ne!(pixels, before);
                assert!(!panel.render(&mut pixels, now + Duration::from_millis(105)));
                // No animation can distort the stop or session instructions.
                assert_eq!(&pixels[..72 * WIDTH], &before[..72 * WIDTH]);
                assert_eq!(&pixels[360 * WIDTH..], &before[360 * WIDTH..]);
                assert!(panel.render(&mut pixels, now + Duration::from_millis(220)));
            }
            assert_eq!(pixels, before);
            assert!(!panel.render(&mut pixels, now + Duration::from_millis(500)));
        }
    }
    #[test]
    #[ignore = "requires a local native graphical desktop; generated panel only"]
    fn native_transition_panel_presents_all_modes_without_input() -> Result<()> {
        let mut window = super::super::indicator()?;
        let now = Instant::now();
        let mut canvas = vec![0; WIDTH * HEIGHT];
        let mut cue = PanelCue::default();
        assert!(BaseCue::new(Mode::Off).0.is_none());
        for mode in [Mode::Full, Mode::Reduced, Mode::Off] {
            cue.clear(&mut canvas);
            paint_capture(&mut canvas, "GENERATED CLIENT", true);
            cue.begin(&mut canvas, (65535, 65535), mode, now);
            window
                .update_with_buffer(&canvas, WIDTH, HEIGHT)
                .map_err(|e| anyhow::anyhow!("Fixture panel: {e}"))?;
            let original = canvas.clone();
            cue.pump(&mut window, &mut canvas, now + Duration::from_millis(90))?;
            assert_eq!(canvas != original, mode != Mode::Off);
            cue.pump(&mut window, &mut canvas, now + Duration::from_millis(220))?;
            assert_eq!(canvas, original);
            assert!(window.is_open());
        }
        println!(
            "NATIVE_TRANSITION_PANEL_PASS full/reduced/off; generated panel, exact restore; no native input"
        );
        Ok(())
    }
}
