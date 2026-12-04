//! Adaptive local waiter for bounded v12/v13 desktop screen sessions.
//! Uses the private high-resolution Windows waitable timer when running WGC
//! capture so 60 FPS streams do not degrade to ~32 FPS under 15.6 ms sleep,
//! falling back transparently to `tokio::time::sleep` otherwise.
use std::time::Duration;

use anyhow::Result;
use intralink_transport::desktop::PacerWait;

use super::CaptureBackend;

pub(in crate::desktop) struct AdaptiveWaiter {
    #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
    timer: Option<super::precise_pacing::DeadlineTimer>,
}

impl AdaptiveWaiter {
    pub(in crate::desktop) async fn start(backend: CaptureBackend) -> Self {
        Self::start_enabled(matches!(
            backend,
            CaptureBackend::Wgc | CaptureBackend::WgcGpu
        ))
        .await
    }

    pub(in crate::desktop) async fn start_enabled(enabled: bool) -> Self {
        #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
        if enabled {
            return Self {
                timer: super::precise_pacing::DeadlineTimer::start().await.ok(),
            };
        }
        let _ = enabled;
        Self {
            #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
            timer: None,
        }
    }

    pub(in crate::desktop) fn close(&mut self) -> Result<()> {
        #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
        if let Some(mut timer) = self.timer.take() {
            return timer.close();
        }
        Ok(())
    }
}

impl PacerWait for AdaptiveWaiter {
    async fn wait(&mut self, delay: Duration) -> Result<()> {
        #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
        if let Some(timer) = &mut self.timer {
            return PacerWait::wait(timer, delay).await;
        }
        tokio::time::sleep(delay).await;
        Ok(())
    }
}
