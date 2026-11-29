//! Cancellation-safe absolute deadline waits for guarded WGC and diagnostics.
//! No global timer-resolution change, busy-spin, CUDA or capture permission.
use anyhow::{Context, Result, ensure};
use intralink_d3d11::PreciseTimer;
use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};

const MAX_SLICE: Duration = Duration::from_millis(20);

struct Request {
    due: Instant,
    reply: oneshot::Sender<Result<()>>,
}

pub(super) struct DeadlineTimer {
    requests: Option<mpsc::Sender<Request>>,
    pending: Option<oneshot::Receiver<Result<()>>>,
    thread: Option<JoinHandle<Result<()>>>,
}

impl DeadlineTimer {
    pub(super) async fn start() -> Result<Self> {
        let (requests, mut inbox) = mpsc::channel::<Request>(1);
        let (ready, started) = oneshot::channel();
        let thread = thread::Builder::new()
            .name("intralink-capture-deadline".into())
            .spawn(move || -> Result<()> {
                let mut timer = match PreciseTimer::new() {
                    Ok(timer) => timer,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return Ok(());
                    }
                };
                if ready.send(Ok(())).is_ok() {
                    while let Some(request) = inbox.blocking_recv() {
                        let delay = request.due.saturating_duration_since(Instant::now());
                        let result = timer.wait(delay);
                        let failed = result.is_err();
                        if request.reply.send(result).is_err() || failed {
                            break;
                        }
                    }
                }
                timer.close()
            })?;
        let mut timer = Self {
            requests: Some(requests),
            pending: None,
            thread: Some(thread),
        };
        // Keep ownership while awaiting startup; cancellation joins via Drop.
        match started
            .await
            .context("Capture deadline worker startup lost")?
        {
            Ok(()) => Ok(timer),
            Err(error) => {
                timer.close()?;
                Err(error)
            }
        }
    }

    /// Cancellation of a select branch retains the exact in-flight response.
    /// A later call cannot consume that response as authorization to start a
    /// different deadline: check the new absolute deadline against the clock.
    pub(super) async fn wait(&mut self, due: Instant) -> Result<()> {
        loop {
            if let Some(pending) = &mut self.pending {
                let result = pending.await;
                self.pending.take();
                result.context("Capture deadline worker disconnected")??;
            }
            let now = Instant::now();
            if now >= due {
                return Ok(());
            }
            let (reply, response) = oneshot::channel();
            self.requests
                .as_ref()
                .context("Capture deadline worker closed")?
                .try_send(Request {
                    due: due.min(now + MAX_SLICE),
                    reply,
                })
                .map_err(|_| anyhow::anyhow!("Capture deadline request slot unavailable"))?;
            self.pending = Some(response);
        }
    }

    pub(super) fn close(&mut self) -> Result<()> {
        self.requests.take();
        self.pending.take();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| anyhow::anyhow!("Capture deadline worker panicked"))??;
        }
        Ok(())
    }
}

impl intralink_transport::desktop::PacerWait for DeadlineTimer {
    async fn wait(&mut self, delay: Duration) -> Result<()> {
        DeadlineTimer::wait(self, Instant::now() + delay).await
    }
}

impl Drop for DeadlineTimer {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            eprintln!("Capture deadline worker shutdown: {error:#}");
        }
    }
}

/// Preserve the previous Tokio path for the exact same diagnostic workload.
pub(super) async fn wait_due(
    timer: Option<&mut DeadlineTimer>,
    due: Option<Instant>,
) -> Result<()> {
    if let Some(due) = due {
        if let Some(timer) = timer {
            timer.wait(due).await?;
        } else {
            super::host_pipeline::wait_due(Some(due)).await;
        }
        ensure!(Instant::now() >= due, "Capture deadline returned early");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires the real Windows high-resolution waitable timer"]
    async fn native_deadline_wait_survives_cancelled_select_without_early_start() -> Result<()> {
        let mut timer = DeadlineTimer::start().await?;
        let first = Instant::now() + Duration::from_millis(100);
        // Poll the future, then deliberately drop it before completion.
        tokio::select! {
            biased;
            result = timer.wait(first) => anyhow::bail!("Unexpected first deadline completion: {result:?}"),
            _ = std::future::ready(()) => {}
        }
        assert!(timer.pending.is_some());
        let second = Instant::now() + Duration::from_millis(45);
        timer.wait(second).await?;
        assert!(Instant::now() >= second);
        assert!(timer.pending.is_none());
        for _ in 0..16 {
            let due = Instant::now() + Duration::from_millis(2);
            timer.wait(due).await?;
            assert!(Instant::now() >= due);
        }
        // Drop a live select future, then close with pending work.
        let due = Instant::now() + Duration::from_millis(100);
        tokio::select! {
            biased;
            result = timer.wait(due) => anyhow::bail!("Unexpected last deadline completion: {result:?}"),
            _ = std::future::ready(()) => {}
        }
        timer.close()?;
        assert!(timer.thread.is_none() && timer.pending.is_none());
        println!("NATIVE_DEADLINE_CANCEL_PASS no_early_start=true pending_joined=true");
        Ok(())
    }
}
