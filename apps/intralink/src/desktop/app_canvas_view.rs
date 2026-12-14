//! Separate read-only viewer beside the focused app canvas pad. Never use
//! captured monitor geometry as app-canvas coordinates.
use super::workspace::{self, Session, Target};
use anyhow::{Context, Result};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, ViewPriority},
    profile_limits::ReceiverLimits,
};
use intralink_transport::{desktop::ViewMode, online::RelayRoute};
use iroh::{Endpoint, EndpointId};
use minifb::{Key, ScaleMode, Window, WindowOptions};
use std::{sync::TryLockError, time::Duration};

#[derive(Default, PartialEq, Eq)]
enum TitleState {
    #[default]
    Connecting,
    Live,
    Stale,
}

#[derive(Default)]
struct PresentationState {
    sequence: usize,
    size: Option<(usize, usize)>,
    title: TitleState,
}

impl PresentationState {
    fn previous_sequence(&self, size: (usize, usize)) -> usize {
        if self.size == Some(size) {
            self.sequence
        } else {
            0
        }
    }

    fn record_frame(&mut self, sequence: usize, size: (usize, usize)) {
        self.sequence = sequence;
        self.size = Some(size);
    }

    fn title_update(&mut self, stale: bool) -> Option<&'static str> {
        let next = if stale {
            TitleState::Stale
        } else if self.sequence != 0 {
            TitleState::Live
        } else {
            TitleState::Connecting
        };
        if next == self.title {
            return None;
        }
        self.title = next;
        Some(match self.title {
            TitleState::Connecting => "connecting",
            TitleState::Live => "close this window to stop screen",
            TitleState::Stale => "NO FRESH UPDATE",
        })
    }
}

fn window_title(name: &str, status: &str) -> String {
    format!("IntraLink | READ ONLY | {status} | {name}")
}

pub(crate) struct AppCanvasView {
    window: Option<Window>,
    worker: Option<Session>,
    name: String,
    presentation: PresentationState,
}

impl AppCanvasView {
    pub(crate) fn open(
        name: &str,
        identity: EndpointId,
        endpoint: &Endpoint,
        origin: RelayRoute,
    ) -> Result<Self> {
        let mut window = Window::new(
            "IntraLink | APP SCREEN ONLY | connecting",
            960,
            540,
            WindowOptions {
                resize: true,
                scale_mode: ScaleMode::AspectRatioStretch,
                ..WindowOptions::default()
            },
        )
        .map_err(|e| anyhow::anyhow!("Read-only app screen: {e}"))?;
        window.set_target_fps(0);
        window
            .update_with_buffer(&[0; 4], 2, 2)
            .map_err(|e| anyhow::anyhow!("Read-only app screen: {e}"))?;
        let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
            .with_limits(ReceiverLimits::new(1080, 60).context("Default view limits")?)
            .with_display_binding();
        let target = Target {
            name: name.to_owned(),
            identity,
            route: None,
            mode,
        };
        let worker =
            workspace::start_online(&target, endpoint.clone(), ViewPriority::Foreground, origin);
        Ok(Self {
            window: Some(window),
            worker: Some(worker),
            name: name.to_owned(),
            presentation: PresentationState::default(),
        })
    }

    fn stop(&mut self) {
        self.window = None;
        if let Some(worker) = &mut self.worker {
            worker.stop();
        }
    }

    /// Only this lane stops on a window, render or decode failure.
    pub(crate) async fn tick(&mut self) {
        if self.worker.as_ref().is_some_and(|w| w.task.is_finished()) {
            self.window = None;
            if let Some(worker) = self.worker.take() {
                match worker.task.await {
                    Ok(Ok(_)) => println!("Read-only app screen ended."),
                    Ok(Err(error)) => eprintln!("Read-only app screen: {error:#}"),
                    Err(error) => eprintln!("Read-only app screen worker: {error}"),
                }
            }
            return;
        }
        if let Err(error) = self.present() {
            eprintln!("Read-only app screen: {error:#}");
            self.stop();
        }
    }

    fn present(&mut self) -> Result<()> {
        let (Some(window), Some(worker)) = (&mut self.window, &self.worker) else {
            return Ok(());
        };
        if !window.is_open() || (window.is_active() && window.is_key_down(Key::Escape)) {
            self.stop();
            return Ok(());
        }
        let size = window.get_size();
        let snapshot = match worker.surface.try_lock() {
            Ok(surface) if surface.is_invalidated() => anyhow::bail!("Screen decoder invalidated"),
            Ok(surface) => surface.snapshot_after(self.presentation.previous_sequence(size)),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Poisoned(_)) => anyhow::bail!("Screen surface unavailable"),
        };
        // Both MiniFB calls pump local events; use exactly one per tick.
        if let Some(frame) = snapshot {
            let (width, height) = frame.dimensions();
            window
                .update_with_buffer(frame.pixels(), width, height)
                .map_err(|e| anyhow::anyhow!("Screen presentation: {e}"))?;
            self.presentation.record_frame(frame.sequence(), size);
        } else {
            window.update();
        }
        if !window.is_open() || (window.is_active() && window.is_key_down(Key::Escape)) {
            self.stop();
            return Ok(());
        }
        let stale = worker.source_status.notice_due();
        if let Some(title) = self.presentation.title_update(stale) {
            window.set_title(&window_title(&self.name, title));
        }
        Ok(())
    }

    /// After the pad closes, retain only the read-only viewer and its
    /// original shared registration until the viewer independently ends.
    pub(crate) async fn finish(mut self) {
        while self.worker.is_some() {
            self.tick().await;
            tokio::time::sleep(Duration::from_millis(16)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_name_keeps_read_only_and_stale_warning_at_the_front() {
        let name = "long application name ".repeat(20);
        let title = window_title(&name, "NO FRESH UPDATE");

        assert_eq!(
            title.strip_suffix(&name),
            Some("IntraLink | READ ONLY | NO FRESH UPDATE | ")
        );
    }

    #[test]
    fn resize_requests_a_redraw_even_without_a_new_frame() {
        let mut state = PresentationState::default();
        state.record_frame(12, (960, 540));
        assert_eq!(state.previous_sequence((960, 540)), 12);
        assert_eq!(state.previous_sequence((800, 600)), 0);
        // A successful redraw must settle the request.
        state.record_frame(12, (800, 600));
        assert_eq!(state.previous_sequence((800, 600)), 12);
    }

    #[test]
    fn same_title_is_not_rewritten_for_each_new_frame() {
        let mut state = PresentationState::default();
        state.record_frame(12, (960, 540));
        assert_eq!(
            state.title_update(false),
            Some("close this window to stop screen")
        );
        state.record_frame(13, (960, 540));
        assert_eq!(state.title_update(false), None);
    }

    #[test]
    fn stale_title_survives_late_frame_and_clears_on_fresh_source() {
        let mut state = PresentationState::default();
        state.record_frame(12, (960, 540));
        assert_eq!(
            state.title_update(false),
            Some("close this window to stop screen")
        );
        assert_eq!(state.title_update(true), Some("NO FRESH UPDATE"));
        state.record_frame(13, (960, 540));
        assert_eq!(state.title_update(true), None);
        assert_eq!(
            state.title_update(false),
            Some("close this window to stop screen")
        );
    }
}
