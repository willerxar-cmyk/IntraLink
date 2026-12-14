//! Local CLIENT consent and stop surface. No transport in this module.
//! Once committed, the approval object cannot acquire another capability.
use super::super::overview::text;
use anyhow::Result;
use intralink_core::display_geometry::Display;
use intralink_core::overview::{self, HEIGHT, Rect, WIDTH};
use minifb::{Key, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};

const BG: u32 = 0x101923;
const CARD: u32 = 0x223245;
const INK: u32 = 0xeff5fa;
const MUTED: u32 = 0xa8b9ca;
const ACCENT: u32 = 0x63ddc2;
const WARN: u32 = 0xffbd70;
const DANGER: u32 = 0xb34153;
const BUTTON: u32 = 0x097668;

const SCREEN: Rect = Rect {
    x: 24,
    y: 236,
    w: 446,
    h: 66,
};
const INPUT: Rect = Rect {
    x: 490,
    y: 236,
    w: 446,
    h: 66,
};
const CONFIRM: Rect = Rect {
    x: 24,
    y: 435,
    w: 604,
    h: 70,
};
const CLOSE: Rect = Rect {
    x: 648,
    y: 435,
    w: 288,
    h: 70,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Selection {
    pub screen: bool,
    pub input: bool,
}
impl Selection {
    pub fn any(self) -> bool {
        self.screen || self.input
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Screen,
    Input,
    Confirm,
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Off,
    Waiting,
    Active,
    Controlling,
    Stopping,
    Ended,
    Failed,
}
impl Status {
    pub fn open(self) -> bool {
        matches!(self, Self::Waiting | Self::Active | Self::Controlling)
    }
    fn button_text(self, lane: &str) -> String {
        if self.open() {
            format!("STOP {lane}")
        } else {
            format!("{lane} / {}", self.text())
        }
    }

    fn text_color(self) -> u32 {
        match self {
            Self::Off | Self::Ended => MUTED,
            _ => WARN,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Off => "NOT APPROVED",
            Self::Waiting => "WAITING FOR BASE",
            Self::Active => "CONNECTED",
            Self::Controlling => "REMOTE CONTROL ACTIVE",
            Self::Stopping => "STOPPING",
            Self::Ended => "ENDED",
            Self::Failed => "FAILED",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Review(Selection),
    Live { screen: Status, input: Status },
}
impl Phase {
    pub fn enabled(self, action: Action) -> bool {
        match (self, action) {
            (_, Action::Close) => true,
            (Self::Review(_), Action::Screen | Action::Input) => true,
            (Self::Review(s), Action::Confirm) => s.any(),
            (Self::Live { screen, .. }, Action::Screen) => screen.open(),
            (Self::Live { input, .. }, Action::Input) => input.open(),
            (Self::Live { .. }, Action::Confirm) => false,
        }
    }
    fn hit(self, point: Option<(usize, usize)>) -> Option<Action> {
        let (x, y) = point?;
        [
            (SCREEN, Action::Screen),
            (INPUT, Action::Input),
            (CONFIRM, Action::Confirm),
            (CLOSE, Action::Close),
        ]
        .into_iter()
        .find(|(r, a)| r.contains(x, y) && self.enabled(*a))
        .map(|(_, a)| a)
    }
}

#[derive(Default)]
struct Click {
    neutral: bool,
    down: bool,
    pressed: Option<Action>,
}
impl Click {
    fn step(&mut self, focused: bool, down: bool, hit: Option<Action>) -> Option<Action> {
        if !focused {
            *self = Self::default();
            return None;
        }
        if !self.neutral {
            self.neutral = !down;
            self.down = down;
            return None;
        }
        let result = if down && !self.down {
            self.pressed = hit;
            None
        } else if !down && self.down {
            self.pressed.take().filter(|p| Some(*p) == hit)
        } else {
            None
        };
        self.down = down;
        result
    }
}

pub(super) struct Details<'a> {
    pub name: &'a str,
    pub identity: &'a str,
    pub display: Display,
    pub screen_route: &'a str,
    pub input_route: &'a str,
    pub profile: &'a str,
}
pub(super) struct Dashboard {
    pub window: Window,
    canvas: Vec<u32>,
    click: Click,
    phase: Option<Phase>,
}
impl Dashboard {
    pub fn open() -> Result<Self> {
        let mut window = Window::new(
            "IntraLink | CLIENT / local approval",
            960,
            540,
            WindowOptions {
                topmost: true,
                resize: true,
                scale_mode: ScaleMode::AspectRatioStretch,
                ..WindowOptions::default()
            },
        )
        .map_err(|e| anyhow::anyhow!("CLIENT dashboard: {e}"))?;
        window.set_target_fps(0);
        Ok(Self {
            window,
            canvas: vec![BG; WIDTH * HEIGHT],
            click: Click::default(),
            phase: None,
        })
    }
    pub fn handle(&self) -> usize {
        self.window.get_window_handle() as usize
    }
    pub fn visible(&self) -> bool {
        self.window.is_open() && intralink_input_win::indicator_on_input_desktop(self.handle())
    }
    pub fn closed(&self) -> bool {
        !self.visible() || self.window.is_key_down(Key::Escape)
    }
    pub fn paint(&mut self, details: &Details<'_>, phase: Phase) -> Result<()> {
        if self.phase != Some(phase) {
            self.click = Click::default();
            render(&mut self.canvas, details, phase);
            self.window
                .update_with_buffer(&self.canvas, WIDTH, HEIGHT)
                .map_err(|e| anyhow::anyhow!("CLIENT dashboard: {e}"))?;
            self.phase = Some(phase);
        } else {
            self.window.update();
        }
        Ok(())
    }
    pub fn action(&mut self, phase: Phase) -> Option<Action> {
        if self.phase != Some(phase) {
            self.click = Click::default();
            return None;
        }
        let hit = self
            .window
            .get_unscaled_mouse_pos(MouseMode::Discard)
            .and_then(|p| overview::map_point(self.window.get_size(), p));
        let focused = self.window.is_active()
            && self.visible()
            && !self.window.is_key_down(Key::Escape)
            && self.window.get_keys().is_empty()
            && !self.window.get_mouse_down(MouseButton::Right)
            && !self.window.get_mouse_down(MouseButton::Middle);
        self.click.step(
            focused,
            self.window.get_mouse_down(MouseButton::Left),
            phase.hit(hit),
        )
    }
}

fn label(canvas: &mut [u32], x: usize, y: usize, message: &str, scale: usize, color: u32) {
    if x < WIDTH && y < HEIGHT {
        text(
            canvas,
            (x, y),
            message,
            scale,
            (WIDTH - x) / (6 * scale),
            color,
        );
    }
}
fn button(canvas: &mut [u32], rect: Rect, message: &str, enabled: bool, color: u32) {
    overview::fill(canvas, rect, if enabled { color } else { 0x35404e });
    let len = message.chars().count().min(rect.w / 12);
    text(
        canvas,
        (rect.x + (rect.w - len * 12) / 2, rect.y + (rect.h - 14) / 2),
        message,
        2,
        len,
        INK,
    );
}

fn render(canvas: &mut [u32], details: &Details<'_>, phase: Phase) {
    canvas.fill(BG);
    label(canvas, 24, 17, "INTRALINK / CLIENT", 3, ACCENT);
    label(
        canvas,
        24,
        49,
        match phase {
            Phase::Review(_) => "LOCAL REVIEW / NO LISTENERS OPEN",
            Phase::Live { .. } => "LOCAL STOP CONTROLS / ONE-SHOT SESSION",
        },
        2,
        MUTED,
    );
    label(canvas, 24, 87, &format!("BASE: {}", details.name), 2, INK);
    // Show the complete pinned identity, never only a suffix or avatar.
    for (i, chunk) in details.identity.as_bytes().chunks(64).enumerate() {
        if let Ok(value) = std::str::from_utf8(chunk) {
            label(canvas, 24, 113 + i * 13, value, 1, MUTED);
        }
    }
    label(
        canvas,
        24,
        155,
        &format!(
            "PRIMARY: {}X{} / {}% / ROT {}",
            details.display.width,
            details.display.height,
            details.display.scale,
            details.display.rotation
        ),
        2,
        INK,
    );
    label(
        canvas,
        24,
        184,
        &format!(
            "SCREEN {} / INPUT {}",
            details.screen_route, details.input_route
        ),
        1,
        MUTED,
    );
    label(canvas, 24, 204, details.profile, 1, MUTED);
    overview::fill(
        canvas,
        Rect {
            x: 24,
            y: 320,
            w: 446,
            h: 94,
        },
        CARD,
    );
    overview::fill(
        canvas,
        Rect {
            x: 490,
            y: 320,
            w: 446,
            h: 94,
        },
        CARD,
    );
    match phase {
        Phase::Review(selection) => {
            button(
                canvas,
                SCREEN,
                if selection.screen {
                    "SCREEN SELECTED"
                } else {
                    "ALLOW SCREEN"
                },
                true,
                if selection.screen { BUTTON } else { CARD },
            );
            button(
                canvas,
                INPUT,
                if selection.input {
                    "INPUT SELECTED"
                } else {
                    "ALLOW INPUT"
                },
                true,
                if selection.input { BUTTON } else { CARD },
            );
            label(canvas, 36, 335, "VIEW ENTIRE PRIMARY DISPLAY", 1, INK);
            label(canvas, 36, 354, "RECIPIENT MAY SAVE THE IMAGE", 1, MUTED);
            label(canvas, 36, 375, "CLOSE SENSITIVE WINDOWS FIRST", 1, WARN);
            label(canvas, 502, 335, "MOUSE AND KEYBOARD ACCESS", 1, INK);
            label(canvas, 502, 354, "CURRENT WINDOWS DESKTOP", 1, MUTED);
            label(canvas, 502, 375, "OWNER PRESENT / NO ELEVATION", 1, WARN);
            button(
                canvas,
                CONFIRM,
                "CONFIRM AND START SELECTED SERVICES",
                selection.any(),
                BUTTON,
            );
        }
        Phase::Live { screen, input } => {
            button(
                canvas,
                SCREEN,
                &screen.button_text("SCREEN"),
                screen.open(),
                DANGER,
            );
            button(
                canvas,
                INPUT,
                &input.button_text("INPUT"),
                input.open(),
                DANGER,
            );
            label(canvas, 36, 335, screen.text(), 2, screen.text_color());
            label(canvas, 502, 335, input.text(), 2, input.text_color());
            label(
                canvas,
                36,
                378,
                "SCREEN AND INPUT STOP SEPARATELY",
                1,
                MUTED,
            );
            label(
                canvas,
                502,
                378,
                "NO NEW PERMISSIONS IN THIS WINDOW",
                1,
                MUTED,
            );
            button(canvas, CONFIRM, "SESSION APPROVALS LOCKED", false, CARD);
        }
    }
    button(
        canvas,
        CLOSE,
        if matches!(phase, Phase::Review(_)) {
            "CANCEL"
        } else {
            "STOP ALL"
        },
        true,
        DANGER,
    );
    label(
        canvas,
        24,
        519,
        "ESC / CLOSE / MINIMIZE REQUESTS STOP   -   VERIFY STATUS",
        1,
        MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    #[test]
    fn active_button_fills_contrast_with_dashboard_and_labels() {
        fn luminance(rgb: u32) -> f64 {
            let linear = |shift: u32| {
                let c = f64::from((rgb >> shift) & 255) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
        }

        fn contrast(a: u32, b: u32) -> f64 {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }

        for fill in [DANGER, BUTTON] {
            let edge = contrast(fill, BG);
            let label = contrast(INK, fill);
            assert!(edge >= 3.0, "button {fill:#08x} edge {edge:.2}");
            assert!(label >= 4.5, "button {fill:#08x} label {label:.2}");
        }
    }

    #[test]
    fn approval_requires_complete_fresh_click_and_live_phase_cannot_grant() {
        let review = Phase::Review(Selection::default());
        assert!(!review.enabled(Action::Confirm));
        assert!(
            Phase::Review(Selection {
                screen: true,
                input: false
            })
            .enabled(Action::Confirm)
        );
        let mut click = Click::default();
        assert_eq!(click.step(true, true, Some(Action::Screen)), None);
        assert_eq!(click.step(true, false, Some(Action::Screen)), None);
        assert_eq!(click.step(true, true, Some(Action::Screen)), None);
        assert_eq!(click.step(false, false, Some(Action::Screen)), None);
        assert_eq!(click.step(true, false, Some(Action::Screen)), None);
        assert_eq!(click.step(true, true, Some(Action::Screen)), None);
        assert_eq!(
            click.step(true, false, Some(Action::Screen)),
            Some(Action::Screen)
        );
        for status in [
            Status::Off,
            Status::Waiting,
            Status::Active,
            Status::Controlling,
            Status::Stopping,
            Status::Ended,
            Status::Failed,
        ] {
            let live = Phase::Live {
                screen: status,
                input: status,
            };
            assert!(!live.enabled(Action::Confirm));
            assert_eq!(live.enabled(Action::Screen), status.open());
            assert_eq!(live.enabled(Action::Input), status.open());
        }
    }
    #[test]
    fn live_buttons_show_status_when_disabled_and_only_offer_available_stops() {
        for (status, screen, input, enabled, color) in [
            (
                Status::Off,
                "SCREEN / NOT APPROVED",
                "INPUT / NOT APPROVED",
                false,
                MUTED,
            ),
            (Status::Waiting, "STOP SCREEN", "STOP INPUT", true, WARN),
            (Status::Active, "STOP SCREEN", "STOP INPUT", true, WARN),
            (Status::Controlling, "STOP SCREEN", "STOP INPUT", true, WARN),
            (
                Status::Stopping,
                "SCREEN / STOPPING",
                "INPUT / STOPPING",
                false,
                WARN,
            ),
            (
                Status::Ended,
                "SCREEN / ENDED",
                "INPUT / ENDED",
                false,
                MUTED,
            ),
            (
                Status::Failed,
                "SCREEN / FAILED",
                "INPUT / FAILED",
                false,
                WARN,
            ),
        ] {
            assert_eq!(status.text_color(), color);
            for (lane, rect, action, expected) in [
                ("SCREEN", SCREEN, Action::Screen, screen),
                ("INPUT", INPUT, Action::Input, input),
            ] {
                let label = status.button_text(lane);
                assert_eq!(label, expected);
                assert!(label.len() * 12 <= rect.w);
                let other = if enabled { Status::Off } else { Status::Active };
                let live = if action == Action::Screen {
                    Phase::Live {
                        screen: status,
                        input: other,
                    }
                } else {
                    Phase::Live {
                        screen: other,
                        input: status,
                    }
                };
                assert_eq!(live.hit(Some((rect.x, rect.y))), enabled.then_some(action));
                assert!(!live.enabled(Action::Confirm));
                assert!(live.enabled(Action::Close));
            }
        }
    }

    #[test]
    #[ignore = "requires local native Windows desktop; generated consent/stop states only"]
    fn native_client_dashboard_presents_review_and_independent_stops() -> Result<()> {
        let details = Details {
            name: "GENERATED BASE",
            identity: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            display: Display {
                width: 1920,
                height: 1080,
                scale: 100,
                rotation: 0,
            },
            screen_route: "192.168.1.2:45100",
            input_route: "192.168.1.2:45101",
            profile: "1080P / 60 FPS / 300 SEC / COMPACT",
        };
        let mut dashboard = Dashboard::open()?;
        for phase in [
            Phase::Review(Selection::default()),
            Phase::Review(Selection {
                screen: true,
                input: true,
            }),
            Phase::Live {
                screen: Status::Waiting,
                input: Status::Waiting,
            },
            Phase::Live {
                screen: Status::Active,
                input: Status::Active,
            },
            Phase::Live {
                screen: Status::Ended,
                input: Status::Active,
            },
            Phase::Live {
                screen: Status::Ended,
                input: Status::Ended,
            },
        ] {
            dashboard.paint(&details, phase)?;
            ensure!(dashboard.visible(), "Generated dashboard not visible");
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        println!(
            "NATIVE_CLIENT_DASHBOARD_PASS review, both active, independent stop; no listener or input"
        );
        Ok(())
    }
}
