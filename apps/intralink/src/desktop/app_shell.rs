//! Persistent single-window shell for the interactive desktop application.
//! Reuses one 960x540 native window across onboarding, unlock, home dashboard,
//! pairing, QR codes, device selection, and local review screens so navigation
//! never closes or flickers between steps. Live capture/viewer sessions call
//! `suspend()` right before opening their dedicated session surface.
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

pub(super) struct Scope;
impl Scope {
    pub(super) fn enter() -> Self {
        SHELL.with(|cell| {
            cell.borrow_mut().active_depth += 1;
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
            }
        });
    }
}

pub(crate) fn suspend() {
    SHELL.with(|cell| {
        cell.borrow_mut().hosted = None;
    });
}

fn create_hosted(title: &str) -> Result<HostedWindow> {
    super::require_graphical_environment()?;
    let mut window = Window::new(title, WIDTH, HEIGHT, WindowOptions::default())
        .map_err(|e| anyhow!("Local desktop window: {e}"))?;
    window.set_target_fps(30);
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
        if self.pooled && !self.inner().window.is_open() {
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
            if self.pooled && hosted.window.is_open() {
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
