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

pub(crate) struct AppCanvasView {
    window: Option<Window>,
    worker: Option<Session>,
    name: String,
    sequence: usize,
    stale: bool,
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
            sequence: 0,
            stale: false,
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
        window.update();
        if !window.is_open() || (window.is_active() && window.is_key_down(Key::Escape)) {
            self.stop();
            return Ok(());
        }
        let snapshot = match worker.surface.try_lock() {
            Ok(surface) if surface.is_invalidated() => anyhow::bail!("Screen decoder invalidated"),
            Ok(surface) => surface.snapshot_after(self.sequence),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Poisoned(_)) => anyhow::bail!("Screen surface unavailable"),
        };
        if let Some(frame) = snapshot {
            let (width, height) = frame.dimensions();
            window
                .update_with_buffer(frame.pixels(), width, height)
                .map_err(|e| anyhow::anyhow!("Screen presentation: {e}"))?;
            self.sequence = frame.sequence();
            window.set_title(&format!(
                "IntraLink | {} | READ ONLY | close this window to stop screen",
                self.name
            ));
        }
        let stale = worker.source_status.notice_due();
        if stale != self.stale {
            self.stale = stale;
            window.set_title(&format!(
                "IntraLink | {} | READ ONLY | {}",
                self.name,
                if stale { "NO FRESH UPDATE" } else { "SCREEN" }
            ));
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
