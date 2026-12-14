//! Standard focused local input form. Password fields mask characters as
//! bullets (`••••`) by default with an explicit SHOW/HIDE toggle; Ctrl+V pastes
//! directly into any field without requiring a separate paste button.
use super::overview::{fold_glyph_char, glyph, text};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    overview::{self, HEIGHT, Rect, WIDTH},
    pair_card::{Card, DEFAULT_PORT, MAX_CARD_BYTES},
};
use intralink_vault::MAX_CODE_BYTES;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window};
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    time::Instant,
};
use zeroize::{Zeroize, Zeroizing};

const BG: u32 = 0x101923;
const CARD: u32 = 0x223245;
const INK: u32 = 0xeff5fa;
const MUTED: u32 = 0xa8b9ca;
const ACCENT: u32 = 0x63ddc2;
const PRIMARY: u32 = 0x097668;
const NEXT: Rect = Rect {
    x: 660,
    y: 449,
    w: 252,
    h: 54,
};
const BACK: Rect = Rect {
    x: 48,
    y: 449,
    w: 196,
    h: 54,
};
const TOGGLE_SHOW: Rect = Rect {
    x: 48,
    y: 278,
    w: 244,
    h: 50,
};
const CLEAR_PW: Rect = Rect {
    x: 308,
    y: 278,
    w: 164,
    h: 50,
};
const CLEAR_STD: Rect = Rect {
    x: 48,
    y: 278,
    w: 164,
    h: 50,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Password,
    DeviceName,
    PeerName,
    BaseCard,
    Offer,
    Reply,
    PrivateRoute,
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    InputPort,
    Rendezvous,
}

impl Kind {
    fn max(self) -> usize {
        match self {
            Self::Password => 1024,
            Self::DeviceName | Self::PeerName => 48,
            Self::BaseCard => MAX_CARD_BYTES,
            Self::Offer | Self::Reply => MAX_CODE_BYTES,
            Self::PrivateRoute => 21,
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            Self::InputPort => 5,
            Self::Rendezvous => 512,
        }
    }

    fn secret(self) -> bool {
        matches!(self, Self::Password)
    }

    fn allows(self, c: char) -> bool {
        match self {
            Self::Password => !c.is_control(),
            Self::DeviceName => {
                c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\'' | '.' | '(' | ')')
            }
            Self::PeerName => c.is_ascii_alphanumeric() || matches!(c, '-' | '_'),
            Self::BaseCard => c.is_ascii_graphic(),
            Self::Offer | Self::Reply => c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'),
            Self::PrivateRoute => c.is_ascii_digit() || matches!(c, '.' | ':'),
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            Self::InputPort => c.is_ascii_digit(),
            Self::Rendezvous => {
                c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '/' | '-' | '[' | ']')
            }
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
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            Self::InputPort => value.parse::<u16>().is_ok_and(|port| port != 0),
            Self::Rendezvous => rendezvous(value).is_ok(),
        }
    }

    fn append(self, target: &mut String, chars: &str) {
        for c in chars.chars() {
            if self.allows(c) && target.len() + c.len_utf8() <= self.max() {
                target.push(c);
            }
        }
    }

    fn masked_display(value: &str) -> String {
        "\u{2022}".repeat(value.chars().count())
    }

    fn display(self, value: &str) -> String {
        match self {
            Self::Password => Self::masked_display(value),
            Self::Offer | Self::Reply | Self::BaseCard => {
                if value.is_empty() {
                    "NO CODE ENTERED (PRESS CTRL+V TO PASTE)".into()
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

/// Case-preserving 5x7 glyph set covering lowercase, uppercase, digits, bullet
/// mask, and printable ASCII punctuation so revealed passwords display accurately.
fn exact_glyph(c: char) -> [u8; 7] {
    match c {
        '\u{2022}' => [0, 14, 31, 31, 31, 14, 0],
        'a' => [0, 0, 14, 1, 15, 17, 15],
        'b' => [16, 16, 30, 17, 17, 17, 30],
        'c' => [0, 0, 14, 17, 16, 17, 14],
        'd' => [1, 1, 15, 17, 17, 17, 15],
        'e' => [0, 0, 14, 17, 31, 16, 14],
        'f' => [6, 9, 8, 28, 8, 8, 8],
        'g' => [0, 15, 17, 17, 15, 1, 14],
        'h' => [16, 16, 30, 17, 17, 17, 17],
        'i' => [4, 0, 12, 4, 4, 4, 14],
        'j' => [2, 0, 6, 2, 2, 18, 12],
        'k' => [16, 16, 18, 20, 24, 20, 18],
        'l' => [12, 4, 4, 4, 4, 4, 14],
        'm' => [0, 0, 26, 21, 21, 17, 17],
        'n' => [0, 0, 30, 17, 17, 17, 17],
        'o' => [0, 0, 14, 17, 17, 17, 14],
        'p' => [0, 0, 30, 17, 30, 16, 16],
        'q' => [0, 0, 15, 17, 15, 1, 1],
        'r' => [0, 0, 22, 25, 16, 16, 16],
        's' => [0, 0, 15, 16, 14, 1, 30],
        't' => [8, 8, 28, 8, 8, 9, 6],
        'u' => [0, 0, 17, 17, 17, 19, 13],
        'v' => [0, 0, 17, 17, 17, 10, 4],
        'w' => [0, 0, 17, 17, 21, 21, 10],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 0, 17, 17, 15, 1, 14],
        'z' => [0, 0, 31, 2, 4, 8, 31],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '"' => [10, 10, 10, 0, 0, 0, 0],
        '#' => [10, 31, 10, 10, 31, 10, 0],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '*' => [0, 4, 21, 14, 21, 4, 0],
        ';' => [0, 12, 12, 0, 12, 4, 8],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        '\\' => [16, 8, 8, 4, 2, 2, 1],
        '^' => [4, 10, 17, 0, 0, 0, 0],
        '`' => [8, 4, 2, 0, 0, 0, 0],
        '{' => [6, 8, 8, 16, 8, 8, 6],
        '|' => [4, 4, 4, 4, 4, 4, 4],
        '}' => [12, 2, 2, 1, 2, 2, 12],
        '~' => [0, 0, 8, 21, 2, 0, 0],
        other => {
            if other.is_lowercase() {
                let folded = fold_glyph_char(other).to_ascii_lowercase();
                if folded != other && folded.is_ascii_lowercase() {
                    return exact_glyph(folded);
                }
            }
            glyph(fold_glyph_char(other))
        }
    }
}

fn exact_text(
    canvas: &mut [u32],
    origin: (usize, usize),
    value: &str,
    scale: usize,
    max: usize,
    color: u32,
) {
    for (i, character) in value.chars().take(max).enumerate() {
        let x = origin.0 + i * 6 * scale;
        for (row, mask) in exact_glyph(character).iter().enumerate() {
            for col in 0..5 {
                if mask & (1 << (4 - col)) != 0 {
                    overview::fill(
                        canvas,
                        Rect {
                            x: x + col * scale,
                            y: origin.1 + row * scale,
                            w: scale,
                            h: scale,
                        },
                        color,
                    );
                }
            }
        }
    }
}

fn tail_window(value: &str, max_chars: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max_chars {
        chars.into_iter().collect()
    } else {
        chars[chars.len() - max_chars..].iter().collect()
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

pub(super) fn rendezvous(value: &str) -> Result<intralink_transport::online::RelayRoute> {
    ensure!(
        value.len() <= 512 && value.chars().all(|c| Kind::Rendezvous.allows(c)),
        "Use an HTTPS origin with a DNS name or IP and optional port"
    );
    let route: intralink_transport::online::RelayRoute = value.parse()?;
    let canonical = route.to_string();
    ensure!(
        canonical.len() <= 512 && canonical.chars().all(|c| Kind::Rendezvous.allows(c)),
        "Unsupported graphical rendezvous origin"
    );
    Ok(route.native_peer())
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

fn read_clipboard_text(slot: &mut Option<arboard::Clipboard>) -> Result<Zeroizing<String>> {
    let raw = Zeroizing::new(clipboard(slot)?.get_text().context("Paste failed")?);
    let trimmed = raw.trim_matches(['\r', '\n']);
    ensure!(!trimmed.is_empty(), "Clipboard is empty");
    Ok(Zeroizing::new(trimmed.to_owned()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Next,
    Back,
    ToggleShow,
    Clear,
    Choice(usize),
}

type Click = super::local_click::ReleaseClick<Hit>;

#[derive(Debug)]
pub(super) struct Canceled(pub(super) &'static str);
impl std::fmt::Display for Canceled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Canceled {}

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

fn draw_input_box(
    canvas: &mut [u32],
    kind: Kind,
    value: &str,
    show_password: bool,
    focused: bool,
) -> Result<()> {
    let outer = Rect {
        x: 48,
        y: 173,
        w: 864,
        h: 84,
    };
    overview::fill(canvas, outer, if focused { ACCENT } else { 0x384b61 });
    overview::fill(
        canvas,
        Rect {
            x: outer.x + 2,
            y: outer.y + 2,
            w: outer.w - 4,
            h: outer.h - 4,
        },
        CARD,
    );

    if matches!(kind, Kind::Password) {
        if value.is_empty() {
            exact_text(canvas, (64, 196), "Type password...", 2, 48, MUTED);
            if focused {
                overview::fill(
                    canvas,
                    Rect {
                        x: 64,
                        y: 193,
                        w: 3,
                        h: 20,
                    },
                    ACCENT,
                );
            }
        } else {
            let shown = if show_password {
                tail_window(value, 66)
            } else {
                tail_window(&Kind::masked_display(value), 66)
            };
            let count = shown.chars().count();
            exact_text(canvas, (64, 196), &shown, 2, 66, INK);
            if focused {
                let cursor_x = (64 + count * 12 + 2).min(outer.x + outer.w - 14);
                overview::fill(
                    canvas,
                    Rect {
                        x: cursor_x,
                        y: 193,
                        w: 3,
                        h: 20,
                    },
                    ACCENT,
                );
            }
        }
        let byte_len = value.len();
        let meter = if byte_len >= 12 {
            format!("{byte_len} BYTES / READY (PRESS ENTER OR CLICK CONTINUE)")
        } else {
            format!("{byte_len} / 12 UTF-8 BYTES MINIMUM")
        };
        label(
            canvas,
            64,
            234,
            &meter,
            1,
            if byte_len >= 12 { ACCENT } else { MUTED },
        );
    } else if matches!(kind, Kind::Rendezvous) {
        if value.is_empty() {
            exact_text(canvas, (64, 201), "https://relay.example.org", 2, 66, MUTED);
            if focused {
                overview::fill(
                    canvas,
                    Rect {
                        x: 64,
                        y: 198,
                        w: 3,
                        h: 20,
                    },
                    ACCENT,
                );
            }
        } else {
            for (index, row) in value.as_bytes().chunks(128).enumerate() {
                label(
                    canvas,
                    64,
                    184 + index * 16,
                    std::str::from_utf8(row).context("Invalid origin text")?,
                    1,
                    INK,
                );
            }
        }
    } else if matches!(kind, Kind::DeviceName | Kind::PeerName) {
        let shown = tail_window(value, 66);
        let count = shown.chars().count();
        exact_text(canvas, (64, 201), &shown, 2, 66, INK);
        if focused {
            let cursor_x = (64 + count * 12 + 2).min(outer.x + outer.w - 14);
            overview::fill(
                canvas,
                Rect {
                    x: cursor_x,
                    y: 198,
                    w: 3,
                    h: 20,
                },
                ACCENT,
            );
        }
    } else {
        label(canvas, 64, 201, &kind.display(value), 2, INK);
    }
    Ok(())
}

pub(super) fn entry(
    title: &str,
    hint: &str,
    kind: Kind,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<Zeroizing<String>> {
    entry_with_back(title, hint, kind, cb, "BACK", true)
}

pub(super) fn entry_with_back(
    title: &str,
    hint: &str,
    kind: Kind,
    cb: &mut Option<arboard::Clipboard>,
    back_label: &str,
    allow_escape: bool,
) -> Result<Zeroizing<String>> {
    let mut window = super::app_shell::acquire("IntraLink | Secure pairing")?;
    window.clear_chars();
    let mut value = Zeroizing::new(String::with_capacity(kind.max()));
    let mut canvas = vec![BG; WIDTH * HEIGHT];
    let mut click = Click::default();
    let mut show_password = false;
    let mut last_focused = window.is_active();
    let mut status = "";
    let mut dirty = true;
    let start = Instant::now();
    while window.is_open()
        && !window.escape_pressed(allow_escape)
        && (!allow_escape || start.elapsed().as_secs() < 300)
    {
        let focused = window.is_active();
        if focused != last_focused {
            last_focused = focused;
            dirty = true;
        }
        if dirty {
            canvas.fill(BG);
            label(&mut canvas, 48, 22, "INTRALINK / SECURE PAIRING", 2, ACCENT);
            label(&mut canvas, 48, 65, title, 3, INK);
            label(&mut canvas, 48, 116, hint, 2, MUTED);
            draw_input_box(&mut canvas, kind, &value, show_password, focused)?;
            if kind.secret() {
                button(
                    &mut canvas,
                    TOGGLE_SHOW,
                    if show_password {
                        "HIDE PASSWORD"
                    } else {
                        "SHOW PASSWORD"
                    },
                    if show_password { PRIMARY } else { CARD },
                );
                button(&mut canvas, CLEAR_PW, "CLEAR", CARD);
            } else {
                button(&mut canvas, CLEAR_STD, "CLEAR", CARD);
            }
            label(&mut canvas, 48, 353, status, 2, ACCENT);
            label(
                &mut canvas,
                48,
                391,
                if allow_escape {
                    "TYPE NORMALLY / CTRL+V PASTE / ENTER CONTINUE / BACKSPACE ERASE / ESC BACK"
                } else {
                    "TYPE NORMALLY / CTRL+V PASTE / ENTER CONTINUE / BACKSPACE ERASE"
                },
                1,
                MUTED,
            );
            button(&mut canvas, BACK, back_label, CARD);
            button(
                &mut canvas,
                NEXT,
                "CONTINUE",
                if kind.valid(&value) { PRIMARY } else { CARD },
            );
            present(&mut window, &canvas)?;
            dirty = false;
        } else {
            window.update();
        }
        if !window.is_open() || window.escape_pressed(allow_escape) {
            break;
        }
        let focused = window.is_active();
        let pending = window.take_chars();
        let ctrl_paste = focused
            && (window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl))
            && window.is_key_pressed(Key::V, KeyRepeat::No);
        if ctrl_paste {
            match read_clipboard_text(cb) {
                Ok(pasted) => {
                    if matches!(kind, Kind::BaseCard | Kind::Offer | Kind::Reply) {
                        value.zeroize();
                    }
                    let before = value.len();
                    kind.append(&mut value, &pasted);
                    status = if value.len() > before {
                        if kind.secret() {
                            ""
                        } else {
                            "PASTED FROM CLIPBOARD"
                        }
                    } else {
                        "CLIPBOARD CONTAINS UNSUPPORTED CHARACTERS"
                    };
                }
                Err(_) => {
                    status = "CLIPBOARD IS EMPTY OR UNAVAILABLE";
                }
            }
            dirty = true;
        } else if focused {
            let before = value.len();
            kind.append(&mut value, &pending);
            if window.is_key_pressed(Key::Backspace, KeyRepeat::Yes) && value.pop().is_some() {
                status = "";
                dirty = true;
            }
            if before != value.len() {
                status = "";
                dirty = true;
            }
        }
        let enter_submit = window.enter_released();
        let clear_rect = if kind.secret() { CLEAR_PW } else { CLEAR_STD };
        let hit = pointer(&window).and_then(|(x, y)| {
            if BACK.contains(x, y) {
                Some(Hit::Back)
            } else if NEXT.contains(x, y) {
                Some(Hit::Next)
            } else if clear_rect.contains(x, y) {
                Some(Hit::Clear)
            } else if kind.secret() && TOGGLE_SHOW.contains(x, y) {
                Some(Hit::ToggleShow)
            } else {
                None
            }
        });
        let clicked = click.step(focused, window.get_mouse_down(MouseButton::Left), hit);
        let action = if enter_submit {
            Some(Hit::Next)
        } else {
            clicked
        };
        dirty |= action.is_some();
        match action {
            Some(Hit::Back) => break,
            Some(Hit::ToggleShow) => {
                show_password = !show_password;
            }
            Some(Hit::Clear) => {
                value.zeroize();
                status = "";
            }
            Some(Hit::Next) if kind.valid(&value) => return Ok(value),
            Some(Hit::Next) => {
                status = if kind.secret() {
                    "ENTER AT LEAST 12 UTF-8 BYTES"
                } else {
                    "CHECK THE REQUIRED FIELD"
                };
            }
            _ => {}
        }
    }
    Err(window.closed_or_canceled("Local entry canceled or expired"))
}

pub(super) fn choose(title: &str, detail: &str, actions: &[&str]) -> Result<usize> {
    choose_until_opts(
        title,
        detail,
        actions,
        Some(Instant::now() + std::time::Duration::from_secs(300)),
        "BACK",
        true,
        1,
    )
}

pub(super) fn choose_root(
    title: &str,
    detail: &str,
    actions: &[&str],
    exit_label: &str,
) -> Result<usize> {
    choose_until_opts(title, detail, actions, None, exit_label, false, 1)
}

pub(super) fn choose_device_role(exit_label: &str) -> Result<usize> {
    choose_until_opts(
        "CHOOSE THIS DEVICE ROLE",
        "ROLE ONLY / NO REMOTE ACCESS APPROVED",
        &["BASE / REQUEST ACCESS", "CLIENT / REVIEW REQUESTS"],
        None,
        exit_label,
        false,
        2,
    )
}

fn choose_until(title: &str, detail: &str, actions: &[&str], deadline: Instant) -> Result<usize> {
    choose_until_opts(title, detail, actions, Some(deadline), "BACK", true, 1)
}

fn choice_color(index: usize, primary_count: usize) -> u32 {
    if index < primary_count { PRIMARY } else { CARD }
}

const CHOICE_KEYS: [(Key, Key); 5] = [
    (Key::Key1, Key::NumPad1),
    (Key::Key2, Key::NumPad2),
    (Key::Key3, Key::NumPad3),
    (Key::Key4, Key::NumPad4),
    (Key::Key5, Key::NumPad5),
];

/// Foreground-only numeric selection gate (`1`..=`5` / `NumPad1`..=`NumPad5`).
/// Mirrors `ReleaseClick`: arms only after observing a focused neutral state
/// (no `1..=5` key held and left mouse button released), resets on focus loss,
/// concurrent mouse click, multi-key chord, or out-of-range key, and fires
/// `Some(index)` only when a single valid key (`index < action_count`) is released.
#[derive(Default)]
struct ChoiceKeyGate {
    ready: bool,
    pressed: Option<usize>,
}

impl ChoiceKeyGate {
    fn step(
        &mut self,
        focused: bool,
        mouse_down: bool,
        keys_down: [bool; 5],
        action_count: usize,
    ) -> Option<usize> {
        if !focused || mouse_down {
            *self = Self::default();
            return None;
        }
        let mut active = None;
        let mut count = 0usize;
        for (index, &down) in keys_down.iter().enumerate() {
            if down {
                active = Some(index);
                count += 1;
            }
        }
        match (count, active) {
            (0, _) => {
                if !self.ready {
                    self.ready = true;
                    self.pressed = None;
                    None
                } else {
                    self.pressed.take().filter(|&index| index < action_count)
                }
            }
            (1, Some(index)) => {
                if !self.ready || index >= action_count {
                    *self = Self::default();
                } else if self.pressed.is_none() {
                    self.pressed = Some(index);
                } else if self.pressed != Some(index) {
                    *self = Self::default();
                }
                None
            }
            _ => {
                *self = Self::default();
                None
            }
        }
    }
}

fn choice_keys_down(window: &Window) -> [bool; 5] {
    CHOICE_KEYS.map(|(top, pad)| window.is_key_down(top) || window.is_key_down(pad))
}

fn choice_hint(action_count: usize, allow_escape: bool) -> String {
    let keys = if action_count <= 1 {
        "CLICK AN OPTION OR PRESS 1".to_owned()
    } else {
        format!("CLICK AN OPTION OR PRESS 1-{action_count}")
    };
    if allow_escape {
        format!("{keys} / ESC BACK")
    } else {
        keys
    }
}

fn choice_rect(index: usize) -> Rect {
    Rect {
        x: 48,
        y: 153 + index * 55,
        w: 864,
        h: 49,
    }
}

fn choice_hint_y() -> usize {
    430
}

fn choose_until_opts(
    title: &str,
    detail: &str,
    actions: &[&str],
    deadline: Option<Instant>,
    back_label: &str,
    allow_escape: bool,
    primary_count: usize,
) -> Result<usize> {
    ensure!(
        (1..=5).contains(&actions.len()),
        "Invalid local action count"
    );
    let mut window = super::app_shell::acquire("IntraLink | Secure connection")?;
    window.clear_chars();
    let mut canvas = vec![BG; WIDTH * HEIGHT];
    let mut click = Click::default();
    let mut keys = ChoiceKeyGate::default();
    canvas.fill(BG);
    label(&mut canvas, 48, 22, "INTRALINK / LOCAL DEVICE", 2, ACCENT);
    label(&mut canvas, 48, 65, title, 3, INK);
    label(
        &mut canvas,
        48,
        116,
        detail,
        if detail.len() > 72 { 1 } else { 2 },
        MUTED,
    );
    for (i, action) in actions.iter().enumerate() {
        button(
            &mut canvas,
            choice_rect(i),
            action,
            choice_color(i, primary_count),
        );
    }
    label(
        &mut canvas,
        48,
        choice_hint_y(),
        &choice_hint(actions.len(), allow_escape),
        1,
        MUTED,
    );
    button(&mut canvas, BACK, back_label, CARD);
    present(&mut window, &canvas)?;
    while window.is_open()
        && !window.escape_pressed(allow_escape)
        && deadline.is_none_or(|d| Instant::now() < d)
    {
        window.update();
        if !window.is_open() || window.escape_pressed(allow_escape) {
            break;
        }
        let focused = window.is_active();
        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if let Some(i) = keys.step(
            focused,
            mouse_down,
            choice_keys_down(&window),
            actions.len(),
        ) && deadline.is_none_or(|d| Instant::now() < d)
        {
            window.clear_chars();
            return Ok(i);
        }
        let at = pointer(&window).and_then(|(x, y)| {
            if BACK.contains(x, y) {
                Some(Hit::Back)
            } else {
                (0..actions.len())
                    .find(|&i| choice_rect(i).contains(x, y))
                    .map(Hit::Choice)
            }
        });
        match click.step(focused, mouse_down, at) {
            Some(Hit::Choice(i)) if deadline.is_none_or(|d| Instant::now() < d) => {
                window.clear_chars();
                return Ok(i);
            }
            Some(Hit::Back) => break,
            _ => {}
        }
    }
    window.clear_chars();
    Err(window.closed_or_canceled("Local selection canceled or expired"))
}

pub(super) fn choose_list(title: &str, detail: &str, actions: &[String]) -> Result<usize> {
    ensure!(
        (1..=128).contains(&actions.len()),
        "No available choice or choice limit exceeded"
    );
    const PAGE: usize = 3;
    let mut page = 0usize;
    let deadline = Instant::now() + std::time::Duration::from_secs(300);
    loop {
        ensure!(Instant::now() < deadline, "Local list review expired");
        let start = page * PAGE;
        let end = (start + PAGE).min(actions.len());
        let mut visible = actions[start..end]
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let actual = visible.len();
        if page > 0 {
            visible.push("PREVIOUS PAGE");
        }
        if end < actions.len() {
            visible.push("NEXT PAGE");
        }
        let selected = choose_until(
            title,
            &format!(
                "{detail} / PAGE {} OF {}",
                page + 1,
                actions.len().div_ceil(PAGE)
            ),
            &visible,
            deadline,
        )?;
        ensure!(Instant::now() < deadline, "Local list review expired");
        if selected < actual {
            return Ok(start + selected);
        }
        if page > 0 && selected == actual {
            page -= 1;
        } else {
            page += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_policy_masks_password_by_default_and_renders_distinct_case() {
        assert!(!Kind::Password.valid("short123456"));
        assert!(!Kind::Password.valid("bad-control\x07pass"));
        assert!(Kind::Password.valid("correct-horse-battery-staple"));
        let mut password = String::new();
        Kind::Password.append(&mut password, &"x".repeat(2000));
        assert_eq!(password.len(), 1024);
        assert!(!Kind::Password.display(&password).contains('x'));
        assert_eq!(Kind::Password.display("Abc123!@#").chars().count(), 9);
        assert_ne!(exact_glyph('a'), exact_glyph('A'));
        assert_ne!(exact_glyph('@'), exact_glyph('?'));
        assert_ne!(exact_glyph('!'), exact_glyph('?'));

        let mut hidden_canvas = vec![BG; WIDTH * HEIGHT];
        let mut shown_canvas = vec![BG; WIDTH * HEIGHT];
        draw_input_box(
            &mut hidden_canvas,
            Kind::Password,
            "SenhaForte@2026!",
            false,
            true,
        )
        .unwrap();
        draw_input_box(
            &mut shown_canvas,
            Kind::Password,
            "SenhaForte@2026!",
            true,
            true,
        )
        .unwrap();
        assert_ne!(hidden_canvas, shown_canvas);

        assert!(Kind::DeviceName.valid("Estação São Paulo (I9)"));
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
    fn origin_is_bounded_and_uses_existing_tls_policy() {
        for value in [
            "https://relay.example.org",
            "https://relay.example.org:8443/",
            "https://[fd00::1]:8443",
        ] {
            assert!(Kind::Rendezvous.valid(value));
            assert!(rendezvous(value).unwrap().is_native());
        }
        for invalid in [
            "http://relay.example.org",
            "https://user:pass@relay.example.org",
            "https://relay.example.org/private",
            "https://relay.example.org/?x=1",
            "https://relay.example.org/#x",
            "https://relay.example.org\\path",
            " https://relay.example.org",
        ] {
            assert!(!Kind::Rendezvous.valid(invalid), "{invalid}");
        }
        assert!(!Kind::Rendezvous.valid(&format!("https://{}.example", "a".repeat(512))));
    }

    #[test]
    fn role_choices_have_equal_visual_weight() {
        assert_eq!(choice_color(0, 2), PRIMARY);
        assert_eq!(choice_color(1, 2), PRIMARY);
        assert_eq!(choice_color(0, 1), PRIMARY);
        assert_eq!(choice_color(1, 1), CARD);
    }

    #[test]
    fn primary_button_meets_srgb_contrast_against_background_and_ink() {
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
        let primary_vs_bg = (luminance(PRIMARY) + 0.05) / (luminance(BG) + 0.05);
        let ink_vs_primary = (luminance(INK) + 0.05) / (luminance(PRIMARY) + 0.05);
        assert!(
            primary_vs_bg >= 3.0,
            "PRIMARY vs BG contrast {primary_vs_bg:.2} < 3.0"
        );
        assert!(
            ink_vs_primary >= 4.5,
            "INK vs PRIMARY contrast {ink_vs_primary:.2} < 4.5"
        );
    }

    #[test]
    fn rendezvous_input_box_renders_placeholder_cursor_and_multiline_value() {
        let mut unfocused_empty = vec![BG; WIDTH * HEIGHT];
        draw_input_box(&mut unfocused_empty, Kind::Rendezvous, "", false, false).unwrap();
        assert!(unfocused_empty.contains(&MUTED));
        assert!(!unfocused_empty.contains(&INK));
        assert!(!unfocused_empty.contains(&ACCENT));
        assert_eq!(unfocused_empty[198 * WIDTH + 64], CARD);

        let mut focused_empty = vec![BG; WIDTH * HEIGHT];
        draw_input_box(&mut focused_empty, Kind::Rendezvous, "", false, true).unwrap();
        assert!(focused_empty.contains(&MUTED));
        assert!(!focused_empty.contains(&INK));
        assert_eq!(focused_empty[198 * WIDTH + 64], ACCENT);
        assert_eq!(focused_empty[217 * WIDTH + 66], ACCENT);

        let long_origin = format!("https://{}.relay.example.org:8443", "a".repeat(120));
        let mut populated = vec![BG; WIDTH * HEIGHT];
        draw_input_box(&mut populated, Kind::Rendezvous, &long_origin, false, true).unwrap();
        assert!(!populated.contains(&MUTED));
        assert_eq!(populated[198 * WIDTH + 64], CARD);
        let row0_has_ink = (184..191).any(|y| (64..860).any(|x| populated[y * WIDTH + x] == INK));
        let row1_has_ink = (200..207).any(|y| (64..860).any(|x| populated[y * WIDTH + x] == INK));
        assert!(row0_has_ink);
        assert!(row1_has_ink);
    }

    #[test]
    fn choice_key_gate_enforces_neutral_focus_single_key_and_bounds() {
        const NONE: [bool; 5] = [false; 5];
        let key = |idx: usize| {
            let mut down = NONE;
            down[idx] = true;
            down
        };

        assert_eq!(CHOICE_KEYS.len(), 5);
        assert_eq!(choice_hint(1, false), "CLICK AN OPTION OR PRESS 1");
        assert_eq!(
            choice_hint(4, true),
            "CLICK AN OPTION OR PRESS 1-4 / ESC BACK"
        );
        let hint_y = choice_hint_y();
        let fifth = choice_rect(4);
        assert!(fifth.y + fifth.h < hint_y);
        assert!(hint_y + 7 < BACK.y);

        // 1. Pre-held key when opening the menu must be ignored on release.
        let mut gate = ChoiceKeyGate::default();
        assert_eq!(gate.step(true, false, key(0), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), None);

        // 2. Valid press -> release after neutral state fires Some(index).
        assert_eq!(gate.step(true, false, key(1), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), Some(1));

        // 3. Focus loss while key is held cancels selection and requires neutral re-arm.
        assert_eq!(gate.step(true, false, key(0), 3), None);
        assert_eq!(gate.step(false, false, key(0), 3), None);
        assert_eq!(gate.step(true, false, key(0), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), None);

        // 4. Two simultaneous keys cancel selection even when released one by one.
        assert_eq!(gate.step(true, false, key(0), 3), None);
        assert_eq!(
            gate.step(true, false, [true, true, false, false, false], 3),
            None
        );
        assert_eq!(gate.step(true, false, key(0), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), None);

        // 5. Concurrent mouse click cancels key selection.
        assert_eq!(gate.step(true, false, key(2), 3), None);
        assert_eq!(gate.step(true, true, key(2), 3), None);
        assert_eq!(gate.step(true, false, key(2), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), None);

        // 6. Out-of-range key (>= actions.len()) never activates; max valid key (5th) works.
        assert_eq!(gate.step(true, false, key(3), 3), None);
        assert_eq!(gate.step(true, false, NONE, 3), None);
        assert_eq!(gate.step(true, false, key(4), 5), None);
        assert_eq!(gate.step(true, false, NONE, 5), Some(4));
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
