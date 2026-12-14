//! Persistent single-window shell + System Tray lifecycle for IntraLink Desktop.
//! Reuses one 960x540 native window across onboarding, unlock, home dashboard,
//! pairing, QR codes, device selection, and local review screens. Closing the
//! window parks the app in the Windows System Tray (notification area), where
//! the user can click to reopen or right-click and choose “Fechar IntraLink” to request exit.
use anyhow::{Result, anyhow};
use intralink_core::overview::{HEIGHT, WIDTH};
use intralink_vault::MAX_CODE_BYTES;
use minifb::{InputCallback, Key, Window, WindowOptions};
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};
use zeroize::{Zeroize, Zeroizing};

#[cfg(any(test, all(target_os = "windows", feature = "input-preview")))]
const TRAY_TOOLTIP: &str = concat!(
    "IntraLink — Clique para abrir. ",
    "Para sair, clique com o botão direito e escolha “Fechar IntraLink”.",
);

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

struct HostedWindow {
    window: Window,
    chars: Rc<RefCell<Zeroizing<String>>>,
}

#[derive(Default)]
struct ShellState {
    active_depth: usize,
    hosted: Option<HostedWindow>,
    quit_requested: bool,
    #[cfg(all(target_os = "windows", feature = "input-preview"))]
    tray: Option<intralink_input_win::SystemTray>,
}

thread_local! {
    static SHELL: RefCell<ShellState> = RefCell::new(ShellState::default());
}

#[derive(Debug)]
pub(super) struct WindowClosed;
impl std::fmt::Display for WindowClosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Application window closed")
    }
}
impl std::error::Error for WindowClosed {}

#[derive(Debug)]
pub(super) struct QuitApp;
impl std::fmt::Display for QuitApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Application exit requested from system tray")
    }
}
impl std::error::Error for QuitApp {}

pub(super) struct Scope;
impl Scope {
    #[cfg(test)]
    pub(super) fn enter() -> Self {
        SHELL.with(|cell| {
            cell.borrow_mut().active_depth += 1;
        });
        Self
    }

    pub(super) fn enter_with_tray() -> Self {
        SHELL.with(|cell| {
            let mut state = cell.borrow_mut();
            state.active_depth += 1;
            state.quit_requested = false;
            #[cfg(all(target_os = "windows", feature = "input-preview"))]
            if state.tray.is_none() {
                state.tray = intralink_input_win::SystemTray::new(TRAY_TOOLTIP).ok();
            }
        });
        Self
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        SHELL.with(|cell| {
            let mut state = cell.borrow_mut();
            state.active_depth = state.active_depth.saturating_sub(1);
            if state.active_depth == 0 {
                state.hosted = None;
                state.quit_requested = false;
                #[cfg(all(target_os = "windows", feature = "input-preview"))]
                {
                    state.tray = None;
                }
            }
        });
    }
}

pub(crate) fn suspend() {
    SHELL.with(|cell| {
        cell.borrow_mut().hosted = None;
    });
}

pub(super) fn has_tray() -> bool {
    #[cfg(all(target_os = "windows", feature = "input-preview"))]
    {
        SHELL.with(|cell| cell.borrow().tray.is_some())
    }
    #[cfg(not(all(target_os = "windows", feature = "input-preview")))]
    {
        false
    }
}

fn poll_tray_quit() -> bool {
    SHELL.with(|cell| {
        #[cfg(all(target_os = "windows", feature = "input-preview"))]
        {
            let mut state = cell.borrow_mut();
            if let Some(tray) = state.tray.as_mut()
                && matches!(tray.poll(), Some(intralink_input_win::TrayAction::Exit))
            {
                state.quit_requested = true;
            }
            state.quit_requested
        }
        #[cfg(not(all(target_os = "windows", feature = "input-preview")))]
        {
            cell.borrow().quit_requested
        }
    })
}

/// Closes any visible dashboard window and waits in the notification area.
/// Returns `true` when the user asks to reopen IntraLink, or `false` when
/// quitting (or if no system tray is available on this platform/build).
pub(super) fn wait_in_tray_or_exit() -> bool {
    suspend();
    if SHELL.with(|cell| cell.borrow().quit_requested) {
        return false;
    }
    #[cfg(all(target_os = "windows", feature = "input-preview"))]
    {
        if !has_tray() {
            return false;
        }
        loop {
            let event = SHELL.with(|cell| {
                let mut state = cell.borrow_mut();
                if state.quit_requested {
                    return Some(intralink_input_win::TrayAction::Exit);
                }
                state
                    .tray
                    .as_mut()
                    .and_then(intralink_input_win::SystemTray::poll)
            });
            match event {
                Some(intralink_input_win::TrayAction::Open) => return true,
                Some(intralink_input_win::TrayAction::Exit) => {
                    SHELL.with(|cell| cell.borrow_mut().quit_requested = true);
                    return false;
                }
                None => std::thread::sleep(std::time::Duration::from_millis(40)),
            }
        }
    }
    #[cfg(not(all(target_os = "windows", feature = "input-preview")))]
    {
        false
    }
}

fn create_hosted(title: &str) -> Result<HostedWindow> {
    super::require_graphical_environment()?;
    let mut window = Window::new(title, WIDTH, HEIGHT, WindowOptions::default())
        .map_err(|e| anyhow!("Local desktop window: {e}"))?;
    window.set_target_fps(60);
    let chars = Rc::new(RefCell::new(Zeroizing::new(String::new())));
    window.set_input_callback(Box::new(Chars(Rc::clone(&chars))));
    Ok(HostedWindow { window, chars })
}

pub(super) struct WindowLease {
    hosted: Option<HostedWindow>,
    pooled: bool,
    escape_armed: bool,
    enter_armed: bool,
    enter_held: bool,
}

pub(super) fn acquire(title: &str) -> Result<WindowLease> {
    super::require_graphical_environment()?;
    if poll_tray_quit() {
        return Err(QuitApp.into());
    }
    let pooled = SHELL.with(|cell| cell.borrow().active_depth > 0);
    let hosted = if pooled {
        let reused = SHELL.with(|cell| cell.borrow_mut().hosted.take());
        match reused {
            Some(mut existing) if existing.window.is_open() => {
                existing.window.set_title(title);
                existing.chars.borrow_mut().zeroize();
                existing
            }
            _ => create_hosted(title)?,
        }
    } else {
        create_hosted(title)?
    };
    let escape_down = hosted.window.is_key_down(Key::Escape);
    let enter_down =
        hosted.window.is_key_down(Key::Enter) || hosted.window.is_key_down(Key::NumPadEnter);
    Ok(WindowLease {
        hosted: Some(hosted),
        pooled,
        escape_armed: !escape_down,
        enter_armed: !enter_down,
        enter_held: false,
    })
}

impl WindowLease {
    fn inner(&self) -> &HostedWindow {
        self.hosted.as_ref().expect("Active window lease")
    }

    pub(super) fn take_chars(&self) -> Zeroizing<String> {
        self.inner().chars.replace(Zeroizing::new(String::new()))
    }

    pub(super) fn clear_chars(&self) {
        self.inner().chars.borrow_mut().zeroize();
    }

    pub(super) fn escape_pressed(&mut self, allow_escape: bool) -> bool {
        if self.pooled && poll_tray_quit() {
            return true;
        }
        let down = self.inner().window.is_key_down(Key::Escape);
        if !down {
            self.escape_armed = true;
            return false;
        }
        allow_escape && self.escape_armed
    }

    pub(super) fn enter_released(&mut self) -> bool {
        let window = &self.inner().window;
        if !window.is_active() {
            self.enter_armed = false;
            self.enter_held = false;
            return false;
        }
        let down = window.is_key_down(Key::Enter) || window.is_key_down(Key::NumPadEnter);
        if !self.enter_armed {
            if !down {
                self.enter_armed = true;
            }
            return false;
        }
        if down {
            self.enter_held = true;
            false
        } else if self.enter_held {
            self.enter_held = false;
            true
        } else {
            false
        }
    }

    pub(super) fn closed_or_canceled(&self, fallback_msg: &'static str) -> anyhow::Error {
        if self.pooled && SHELL.with(|cell| cell.borrow().quit_requested) {
            QuitApp.into()
        } else if self.pooled && !self.inner().window.is_open() {
            WindowClosed.into()
        } else {
            super::pairing_form::Canceled(fallback_msg).into()
        }
    }
}

impl Deref for WindowLease {
    type Target = Window;
    fn deref(&self) -> &Self::Target {
        &self.inner().window
    }
}

impl DerefMut for WindowLease {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.hosted.as_mut().expect("Active window lease").window
    }
}

impl Drop for WindowLease {
    fn drop(&mut self) {
        if let Some(hosted) = self.hosted.take() {
            hosted.chars.borrow_mut().zeroize();
            let keep = self.pooled
                && hosted.window.is_open()
                && !SHELL.with(|cell| cell.borrow().quit_requested);
            if keep {
                SHELL.with(|cell| {
                    let mut state = cell.borrow_mut();
                    if state.active_depth > 0 && state.hosted.is_none() {
                        state.hosted = Some(hosted);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_tooltip_names_the_exit_menu_item() {
        assert!(TRAY_TOOLTIP.contains("Clique para abrir"));
        assert!(TRAY_TOOLTIP.contains("botão direito e escolha “Fechar IntraLink”"));
        // NOTIFYICONDATAW::szTip reserves one of its 128 UTF-16 units for the terminator.
        assert!(!TRAY_TOOLTIP.contains('\0'));
        assert!(TRAY_TOOLTIP.encode_utf16().count() < 128);
    }

    #[test]
    fn scope_tracks_nested_depth_and_suspend_is_safe_without_window() {
        suspend();
        SHELL.with(|cell| assert_eq!(cell.borrow().active_depth, 0));
        {
            let _outer = Scope::enter();
            SHELL.with(|cell| assert_eq!(cell.borrow().active_depth, 1));
            {
                let _inner = Scope::enter();
                SHELL.with(|cell| assert_eq!(cell.borrow().active_depth, 2));
                suspend();
            }
            SHELL.with(|cell| assert_eq!(cell.borrow().active_depth, 1));
        }
        SHELL.with(|cell| {
            let state = cell.borrow();
            assert_eq!(state.active_depth, 0);
            assert!(state.hosted.is_none());
        });
    }
}
