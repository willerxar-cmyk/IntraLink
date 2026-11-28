//! Small focused local form. No global input, shell command or background
//! clipboard read. Only explicitly selected public/signed code fields paste.
use super::overview::text;
use anyhow::{Context, Result, ensure};
use intralink_core::{
    overview::{self, HEIGHT, Rect, WIDTH},
    pair_card::{Card, DEFAULT_PORT, MAX_CARD_BYTES},
};
use intralink_vault::MAX_CODE_BYTES;
use minifb::{InputCallback, Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::{
    cell::RefCell,
    net::{Ipv4Addr, SocketAddrV4},
    rc::Rc,
    time::Instant,
};
use zeroize::{Zeroize, Zeroizing};

const BG: u32 = 0x101923;
const CARD: u32 = 0x223245;
const INK: u32 = 0xeff5fa;
const MUTED: u32 = 0xa8b9ca;
const ACCENT: u32 = 0x63ddc2;
const PRIMARY: u32 = 0x08685c;
const NEXT: Rect = Rect {
    x: 660,
    y: 449,
    w: 252,
    h: 54,
};
const BACK: Rect = Rect {
    x: 48,
    y: 449,
    w: 176,
    h: 54,
};
const PASTE: Rect = Rect {
    x: 48,
    y: 278,
    w: 330,
    h: 50,
};
const CLEAR: Rect = Rect {
    x: 394,
    y: 278,
    w: 180,
    h: 50,
};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Password,
    DeviceName,
    PeerName,
    BaseCard,
    Offer,
    Reply,
    PrivateRoute,
}

impl Kind {
    fn max(self) -> usize {
        match self {
            Self::Password => 1024,
            Self::DeviceName | Self::PeerName => 48,
            Self::BaseCard => MAX_CARD_BYTES,
            Self::Offer | Self::Reply => MAX_CODE_BYTES,
            Self::PrivateRoute => 21,
        }
    }

    fn secret(self) -> bool {
        matches!(self, Self::Password)
    }
    fn can_paste(self) -> bool {
        matches!(self, Self::BaseCard | Self::Offer | Self::Reply)
    }

    fn allows(self, c: char) -> bool {
        match self {
            Self::Password => !c.is_control(),
            Self::DeviceName => c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'),
            Self::PeerName => c.is_ascii_alphanumeric() || matches!(c, '-' | '_'),
            Self::BaseCard => c.is_ascii_graphic(),
            Self::Offer | Self::Reply => c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'),
            Self::PrivateRoute => c.is_ascii_digit() || matches!(c, '.' | ':'),
        }
    }

    fn valid(self, value: &str) -> bool {
        if value.is_empty() || value.len() > self.max() || !value.chars().all(|c| self.allows(c)) {
            return false;
        }
        match self {
            Self::Password => value.len() >= 12,
            Self::DeviceName => !value.trim().is_empty(),
            Self::PeerName => true,
            Self::BaseCard => Card::parse(value).is_some_and(|card| card.route().is_none()),
            Self::Offer => {
                (value.starts_with("IL1I.") || value.starts_with("IL2I.")) && value.len() > 5
            }
            Self::Reply => {
                (value.starts_with("IL1A.") || value.starts_with("IL2A.")) && value.len() > 5
            }
            Self::PrivateRoute => private_route(value).is_some(),
        }
    }

    fn append(self, target: &mut String, chars: &str) {
        for c in chars.chars() {
            if self.allows(c) && target.len() + c.len_utf8() <= self.max() {
                target.push(c);
            }
        }
    }

    fn display(self, value: &str) -> String {
        match self {
            Self::Password => format!("{} BYTES ENTERED / HIDDEN", value.len()),
            Self::Offer | Self::Reply | Self::BaseCard => {
                if value.is_empty() {
                    "NO CODE ENTERED".into()
                } else {
                    format!(
                        "{} BYTES / {}",
                        value.len(),
                        if self.valid(value) {
                            "FORMAT READY TO REVIEW"
                        } else {
                            "INCOMPLETE OR INVALID FORMAT"
                        }
                    )
                }
            }
            _ => value.to_owned(),
        }
    }
}

pub(super) fn private_route(value: &str) -> Option<SocketAddrV4> {
    let route = if let Ok(ip) = value.parse::<Ipv4Addr>() {
        SocketAddrV4::new(ip, DEFAULT_PORT)
    } else {
        let route = value.parse::<SocketAddrV4>().ok()?;
        if route.to_string() != value {
            return None;
        }
        route
    };
    (route.ip().is_private() && route.port() != 0).then_some(route)
}

fn clipboard(slot: &mut Option<arboard::Clipboard>) -> Result<&mut arboard::Clipboard> {
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().context("Clipboard unavailable")?);
    }
    slot.as_mut().context("Clipboard unavailable")
}

pub(super) fn copy_code(slot: &mut Option<arboard::Clipboard>, value: &str) -> Result<()> {
    ensure!(
        Kind::BaseCard.valid(value) || Kind::Offer.valid(value) || Kind::Reply.valid(value),
        "Invalid copy payload"
    );
    let cb = clipboard(slot)?;
    #[cfg(target_os = "windows")]
    {
        use arboard::SetExtWindows;
        cb.set()
            .exclude_from_monitoring()
            .text(value)
            .context("Copy failed")?;
    }
    #[cfg(target_os = "linux")]
    cb.set_text(value).context("Copy failed")?;
    Ok(())
}

fn pasted(kind: Kind, slot: &mut Option<arboard::Clipboard>) -> Result<Zeroizing<String>> {
    ensure!(kind.can_paste(), "Paste is unavailable in this field");
    let value = Zeroizing::new(clipboard(slot)?.get_text().context("Paste failed")?);
    ensure!(value.len() <= kind.max() + 4, "Clipboard text too long");
    let trimmed = value.trim_matches(['\r', '\n']);
    ensure!(
        kind.valid(trimmed),
        "Clipboard does not contain the expected code"
    );
    Ok(Zeroizing::new(trimmed.to_owned()))
}

struct Chars(Rc<RefCell<Zeroizing<String>>>);
impl InputCallback for Chars {
    fn add_char(&mut self, uni_char: u32) {
        if let Some(c) = char::from_u32(uni_char) {
            let mut value = self.0.borrow_mut();
            if !c.is_control() && value.len() + c.len_utf8() <= MAX_CODE_BYTES {
                value.push(c);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Next,
    Back,
    Paste,
    Clear,
    Choice(usize),
}

#[derive(Default)]
struct Click {
    ready: bool,
    down: bool,
    pressed: Option<Hit>,
}
impl Click {
    fn step(&mut self, focused: bool, down: bool, hit: Option<Hit>) -> Option<Hit> {
        if !focused {
            *self = Self::default();
            return None;
        }
        if !self.ready {
            self.ready = !down;
            self.down = down;
            return None;
        }
        let result = if down && !self.down {
            self.pressed = hit;
            None
        } else if !down && self.down {
            self.pressed.take().filter(|value| Some(*value) == hit)
        } else {
            None
        };
        self.down = down;
        result
    }
}

fn label(canvas: &mut [u32], x: usize, y: usize, s: &str, scale: usize, color: u32) {
    text(canvas, (x, y), s, scale, (WIDTH - x) / (6 * scale), color);
}
fn button(canvas: &mut [u32], rect: Rect, s: &str, color: u32) {
    overview::fill(canvas, rect, color);
    text(
        canvas,
        (rect.x + 16, rect.y + (rect.h - 14) / 2),
        s,
        2,
        (rect.w - 32) / 12,
        INK,
    );
}
fn window(title: &str) -> Result<Window> {
    super::require_graphical_environment()?;
    let mut result = Window::new(title, WIDTH, HEIGHT, WindowOptions::default())
        .map_err(|e| anyhow::anyhow!("Local pairing window: {e}"))?;
    result.set_target_fps(30);
    Ok(result)
}
fn present(window: &mut Window, canvas: &[u32]) -> Result<()> {
    window
        .update_with_buffer(canvas, WIDTH, HEIGHT)
        .map_err(|e| anyhow::anyhow!("Local pairing window: {e}"))
}
fn pointer(window: &Window) -> Option<(usize, usize)> {
    window
        .get_mouse_pos(MouseMode::Discard)
        .and_then(|point| overview::map_point(window.get_size(), point))
}

pub(super) fn entry(
    title: &str,
    hint: &str,
    kind: Kind,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<Zeroizing<String>> {
    let mut window = window("IntraLink | Secure pairing")?;
    let chars = Rc::new(RefCell::new(Zeroizing::new(String::new())));
    window.set_input_callback(Box::new(Chars(Rc::clone(&chars))));
    let mut value = Zeroizing::new(String::with_capacity(kind.max()));
    let mut canvas = vec![BG; WIDTH * HEIGHT];
    let mut click = Click::default();
    let mut focused_before = false;
    let mut status = "";
    let start = Instant::now();
    while window.is_open() && !window.is_key_down(Key::Escape) && start.elapsed().as_secs() < 300 {
        canvas.fill(BG);
        label(&mut canvas, 48, 22, "INTRALINK / SECURE PAIRING", 2, ACCENT);
        label(&mut canvas, 48, 65, title, 3, INK);
        label(&mut canvas, 48, 116, hint, 2, MUTED);
        overview::fill(
            &mut canvas,
            Rect {
                x: 48,
                y: 173,
                w: 864,
                h: 82,
            },
            CARD,
        );
        label(&mut canvas, 64, 201, &kind.display(&value), 2, INK);
        label(&mut canvas, 48, 353, status, 2, ACCENT);
        label(
            &mut canvas,
            48,
            391,
            "TYPE LOCALLY / BACKSPACE EDIT / ESC CANCEL",
            1,
            MUTED,
        );
        if kind.can_paste() {
            button(&mut canvas, PASTE, "PASTE CONNECTION CODE", CARD);
        }
        button(&mut canvas, CLEAR, "CLEAR", CARD);
        button(&mut canvas, BACK, "CANCEL", CARD);
        button(
            &mut canvas,
            NEXT,
            "CONTINUE",
            if kind.valid(&value) { PRIMARY } else { CARD },
        );
        present(&mut window, &canvas)?;
        if !window.is_open() || window.is_key_down(Key::Escape) {
            break;
        }
        let focused = window.is_active();
        let pending = chars.replace(Zeroizing::new(String::new()));
        if focused && focused_before {
            kind.append(&mut value, &pending);
            if window.is_key_pressed(Key::Backspace, KeyRepeat::Yes) {
                value.pop();
            }
        } else if kind.secret() {
            value.zeroize();
        }
        focused_before = focused;
        let hit = pointer(&window).and_then(|(x, y)| {
            if BACK.contains(x, y) {
                Some(Hit::Back)
            } else if NEXT.contains(x, y) {
                Some(Hit::Next)
            } else if CLEAR.contains(x, y) {
                Some(Hit::Clear)
            } else if kind.can_paste() && PASTE.contains(x, y) {
                Some(Hit::Paste)
            } else {
                None
            }
        });
        match click.step(focused, window.get_mouse_down(MouseButton::Left), hit) {
            Some(Hit::Back) => break,
            Some(Hit::Clear) => {
                value.zeroize();
                status = "";
            }
            Some(Hit::Next) if kind.valid(&value) => return Ok(value),
            Some(Hit::Next) => status = "CHECK THE REQUIRED FIELD",
            Some(Hit::Paste) => match pasted(kind, cb) {
                Ok(next) => {
                    value = next;
                    status = "CODE LOADED / REVIEW IS STILL REQUIRED";
                }
                Err(_) => {
                    value.zeroize();
                    status = "NO VALID EXPECTED CODE IN CLIPBOARD";
                }
            },
            _ => {}
        }
    }
    anyhow::bail!("Local entry canceled or expired")
}

pub(super) fn choose(title: &str, detail: &str, actions: &[&str]) -> Result<usize> {
    ensure!(
        (1..=5).contains(&actions.len()),
        "Invalid local action count"
    );
    let mut window = window("IntraLink | Secure connection")?;
    let mut canvas = vec![BG; WIDTH * HEIGHT];
    let mut click = Click::default();
    let start = Instant::now();
    let rect = |i| Rect {
        x: 48,
        y: 153 + i * 55,
        w: 864,
        h: 49,
    };
    while window.is_open() && !window.is_key_down(Key::Escape) && start.elapsed().as_secs() < 300 {
        canvas.fill(BG);
        label(&mut canvas, 48, 22, "INTRALINK / SECURE PAIRING", 2, ACCENT);
        label(&mut canvas, 48, 65, title, 3, INK);
        label(&mut canvas, 48, 116, detail, 2, MUTED);
        for (i, action) in actions.iter().enumerate() {
            button(
                &mut canvas,
                rect(i),
                action,
                if i == 0 { PRIMARY } else { CARD },
            );
        }
        button(&mut canvas, BACK, "CLOSE", CARD);
        present(&mut window, &canvas)?;
        if !window.is_open() || window.is_key_down(Key::Escape) {
            break;
        }
        let at = pointer(&window).and_then(|(x, y)| {
            if BACK.contains(x, y) {
                Some(Hit::Back)
            } else {
                (0..actions.len())
                    .find(|&i| rect(i).contains(x, y))
                    .map(Hit::Choice)
            }
        });
        match click.step(
            window.is_active(),
            window.get_mouse_down(MouseButton::Left),
            at,
        ) {
            Some(Hit::Choice(i)) => return Ok(i),
            Some(Hit::Back) => break,
            _ => {}
        }
    }
    anyhow::bail!("Local selection canceled or expired")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_policy_is_bounded_and_never_pastes_password() {
        assert!(!Kind::Password.can_paste());
        assert!(!Kind::PeerName.can_paste());
        assert!(Kind::BaseCard.can_paste() && Kind::Offer.can_paste() && Kind::Reply.can_paste());
        let mut password = String::new();
        Kind::Password.append(&mut password, &"x".repeat(2000));
        assert_eq!(password.len(), 1024);
        assert!(!Kind::Password.display(&password).contains("xxx"));
        let mut code = String::new();
        Kind::Offer.append(&mut code, "IL2I.aB_-\n");
        assert_eq!(code, "IL2I.aB_-");
        assert!(Kind::Offer.valid(&code));
        assert!(!Kind::Reply.valid(&code));
        assert!(Kind::Reply.valid("IL2A.aB_-"));
        assert!(!Kind::Offer.valid("IL2A.aB_-"));
        assert!(!Kind::Offer.valid("ILC1:BASE:bad"));
        assert!(!Kind::PeerName.valid("has space"));
        let id = "a".repeat(64);
        assert!(Kind::BaseCard.valid(&format!("ILC1:BASE:{id}")));
        assert!(!Kind::BaseCard.valid(&format!("ILC1:CLIENT:{id}:10.0.0.2:45100")));
    }
    #[test]
    fn private_route_defaults_port_without_public_or_noncanonical_routes() {
        assert_eq!(private_route("192.168.1.10").unwrap().port(), DEFAULT_PORT);
        assert_eq!(private_route("10.0.0.2:50000").unwrap().port(), 50000);
        for invalid in [
            "8.8.8.8",
            "127.0.0.1",
            "10.0.0.2:0",
            "192.168.01.2",
            "10.0.0.2:045100",
        ] {
            assert!(private_route(invalid).is_none(), "{invalid}");
        }
    }
    #[test]
    fn focused_complete_click_required() {
        let mut click = Click::default();
        assert_eq!(click.step(true, true, Some(Hit::Next)), None);
        assert_eq!(click.step(true, false, Some(Hit::Next)), None);
        assert_eq!(click.step(true, true, Some(Hit::Next)), None);
        assert_eq!(click.step(false, false, Some(Hit::Next)), None);
        assert_eq!(click.step(true, false, Some(Hit::Next)), None);
        assert_eq!(click.step(true, true, Some(Hit::Next)), None);
        assert_eq!(click.step(true, false, Some(Hit::Back)), None);
        assert_eq!(click.step(true, true, Some(Hit::Next)), None);
        assert_eq!(click.step(true, false, Some(Hit::Next)), Some(Hit::Next));
    }
}
