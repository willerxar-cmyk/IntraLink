//! Small focused local form. No global input, shell command or background
//! clipboard read. Only explicitly selected public/signed code fields paste.
use super::overview::text;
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
    fn can_paste(self) -> bool {
        matches!(
            self,
            Self::Password | Self::BaseCard | Self::Offer | Self::Reply | Self::Rendezvous
        )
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

pub(super) fn rendezvous(value: &str) -> Result<intralink_transport::online::RelayRoute> {
    // Validate through the exact existing TLS/route parser. Also restrict the
    // GUI to characters that the local review renderer can display faithfully
    // (DNS names/IPv4/IPv6, including the optional explicit port).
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Next,
    Back,
    Paste,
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
    let mut focused_before = false;
    let mut status = "";
    let mut dirty = true;
    let start = Instant::now();
    while window.is_open()
        && !window.escape_pressed(allow_escape)
        && (!allow_escape || start.elapsed().as_secs() < 300)
    {
        if dirty {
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
            if matches!(kind, Kind::Rendezvous) {
                // Four complete rows are sufficient for the bounded 512 ASCII bytes.
                for (index, row) in value.as_bytes().chunks(128).enumerate() {
                    label(
                        &mut canvas,
                        64,
                        184 + index * 16,
                        std::str::from_utf8(row).context("Invalid origin text")?,
                        1,
                        INK,
                    );
                }
            } else {
                label(&mut canvas, 64, 201, &kind.display(&value), 2, INK);
            }
            label(&mut canvas, 48, 353, status, 2, ACCENT);
            label(
                &mut canvas,
                48,
                391,
                if allow_escape {
                    "TYPE OR CTRL+V PASTE / ENTER CONTINUE / BACKSPACE EDIT / ESC BACK"
                } else {
                    "TYPE OR CTRL+V PASTE / ENTER CONTINUE / BACKSPACE EDIT"
                },
                1,
                MUTED,
            );
            if kind.can_paste() {
                button(
                    &mut canvas,
                    PASTE,
                    match kind {
                        Kind::Password => "PASTE PASSPHRASE",
                        Kind::Rendezvous => "PASTE HTTPS ORIGIN",
                        _ => "PASTE CONNECTION CODE",
                    },
                    CARD,
                );
            }
            button(&mut canvas, CLEAR, "CLEAR", CARD);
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
            && focused_before
            && kind.can_paste()
            && (window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl))
            && window.is_key_pressed(Key::V, KeyRepeat::No);
        if focused && focused_before && !ctrl_paste {
            let before = value.len();
            kind.append(&mut value, &pending);
            if window.is_key_pressed(Key::Backspace, KeyRepeat::Yes) && value.pop().is_some() {
                dirty = true;
            }
            dirty |= before != value.len() || !pending.is_empty();
        }
        let enter_submit = window.enter_released();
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
        let clicked = click.step(focused, window.get_mouse_down(MouseButton::Left), hit);
        let action = if ctrl_paste {
            Some(Hit::Paste)
        } else if enter_submit {
            Some(Hit::Next)
        } else {
            clicked
        };
        dirty |= action.is_some();
        match action {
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
                    status = if kind.secret() {
                        "PASSPHRASE LOADED / HIDDEN"
                    } else {
                        "CODE LOADED / REVIEW IS STILL REQUIRED"
                    };
                }
                Err(_) => {
                    value.zeroize();
                    status = if kind.secret() {
                        "CLIPBOARD PASSPHRASE MUST BE 12-1024 BYTES"
                    } else {
                        "NO VALID EXPECTED CODE IN CLIPBOARD"
                    };
                }
            },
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
    )
}

pub(super) fn choose_root(
    title: &str,
    detail: &str,
    actions: &[&str],
    exit_label: &str,
) -> Result<usize> {
    choose_until_opts(title, detail, actions, None, exit_label, false)
}

fn choose_until(title: &str, detail: &str, actions: &[&str], deadline: Instant) -> Result<usize> {
    choose_until_opts(title, detail, actions, Some(deadline), "BACK", true)
}

fn choose_until_opts(
    title: &str,
    detail: &str,
    actions: &[&str],
    deadline: Option<Instant>,
    back_label: &str,
    allow_escape: bool,
) -> Result<usize> {
    ensure!(
        (1..=5).contains(&actions.len()),
        "Invalid local action count"
    );
    let mut window = super::app_shell::acquire("IntraLink | Secure connection")?;
    let mut canvas = vec![BG; WIDTH * HEIGHT];
    let mut click = Click::default();
    let rect = |i| Rect {
        x: 48,
        y: 153 + i * 55,
        w: 864,
        h: 49,
    };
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
            rect(i),
            action,
            if i == 0 { PRIMARY } else { CARD },
        );
    }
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
            Some(Hit::Choice(i)) if deadline.is_none_or(|d| Instant::now() < d) => return Ok(i),
            Some(Hit::Back) => break,
            _ => {}
        }
    }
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
        // Each page retains its own neutral/focus gate. The overall bound is
        // checked after the local choice before any selection is consumed.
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
    fn input_policy_is_bounded_and_hides_password_bytes() {
        assert!(Kind::Password.can_paste());
        assert!(!Kind::PeerName.can_paste());
        assert!(Kind::BaseCard.can_paste() && Kind::Offer.can_paste() && Kind::Reply.can_paste());
        assert!(!Kind::Password.valid("short123456"));
        assert!(!Kind::Password.valid("bad-control\x07pass"));
        assert!(Kind::Password.valid("correct-horse-battery-staple"));
        let mut password = String::new();
        Kind::Password.append(&mut password, &"x".repeat(2000));
        assert_eq!(password.len(), 1024);
        assert!(!Kind::Password.display(&password).contains("xxx"));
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
        assert!(Kind::Rendezvous.can_paste());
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
