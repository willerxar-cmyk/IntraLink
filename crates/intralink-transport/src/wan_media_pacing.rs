//! Diagnostic-only monotonic pacing comparison. No global timer change,
//! busy-spin, new dependency or change to transport admission/deadlines.
use super::Samples;
use crate::desktop::PacerWait;
use anyhow::{Context, Result, ensure};
use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};

const SLICE: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaitMode {
    #[default]
    Standard,
    Precise,
}
impl std::str::FromStr for WaitMode {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "standard" => Ok(Self::Standard),
            "precise" => Ok(Self::Precise),
            _ => anyhow::bail!("Expected standard or precise local pacing"),
        }
    }
}

struct Request {
    due: Instant,
    reply: oneshot::Sender<()>,
}
struct Worker {
    queue: Option<mpsc::Sender<Request>>,
    thread: Option<JoinHandle<()>>,
}
impl Worker {
    fn new() -> Result<Self> {
        let (queue, mut inbox) = mpsc::channel::<Request>(1);
        let thread = thread::Builder::new()
            .name("intralink-wan-deadline".into())
            .spawn(move || {
                while let Some(request) = inbox.blocking_recv() {
                    // Use the platform standard-library sleep on a dedicated
                    // thread, not Tokio's timer wheel. Check an absolute deadline
                    // and cancellation after each bounded slice.
                    loop {
                        if request.reply.is_closed() {
                            break;
                        }
                        let remaining = request.due.saturating_duration_since(Instant::now());
                        if remaining.is_zero() {
                            let _ = request.reply.send(());
                            break;
                        }
                        thread::sleep(remaining.min(SLICE));
                    }
                }
            })?;
        Ok(Self {
            queue: Some(queue),
            thread: Some(thread),
        })
    }

    async fn wait(&mut self, due: Instant) -> Result<()> {
        let (reply, result) = oneshot::channel();
        self.queue
            .as_ref()
            .context("Deadline worker closed")?
            .send(Request { due, reply })
            .await
            .map_err(|_| anyhow::anyhow!("Deadline worker stopped"))?;
        result.await.context("Deadline response dropped")?;
        ensure!(Instant::now() >= due, "Deadline worker returned early");
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        self.queue.take();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| anyhow::anyhow!("Deadline worker panicked"))?;
        }
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            eprintln!("WAN pacing worker shutdown: {error:#}");
        }
    }
}

pub(super) struct ObservedWaiter {
    mode: WaitMode,
    worker: Option<Worker>,
    requested: Samples,
    elapsed: Samples,
    overshoot: Samples,
}
impl ObservedWaiter {
    pub(super) fn new(mode: WaitMode) -> Result<Self> {
        Ok(Self {
            mode,
            worker: if mode == WaitMode::Precise {
                Some(Worker::new()?)
            } else {
                None
            },
            requested: Samples::default(),
            elapsed: Samples::default(),
            overshoot: Samples::default(),
        })
    }
    pub(super) fn close(&mut self) -> Result<()> {
        if let Some(mut worker) = self.worker.take() {
            worker.close()?;
        }
        Ok(())
    }
    pub(super) fn report(&self) {
        println!(
            "WAN_PACING mode={:?} worker_joined={}",
            self.mode,
            self.worker.is_none()
        );
        self.requested.report("pacing_requested");
        self.elapsed.report("pacing_elapsed");
        self.overshoot.report("pacing_overshoot");
    }
}
impl PacerWait for ObservedWaiter {
    async fn wait(&mut self, delay: Duration) -> Result<()> {
        let started = Instant::now();
        let due = started
            .checked_add(delay)
            .context("Pacing deadline overflow")?;
        match self.mode {
            WaitMode::Standard => tokio::time::sleep(delay).await,
            WaitMode::Precise => {
                self.worker
                    .as_mut()
                    .context("Precise pacing worker unavailable")?
                    .wait(due)
                    .await?
            }
        }
        let completed = Instant::now();
        ensure!(completed >= due, "Diagnostic pacing returned early");
        self.requested.push(delay);
        self.elapsed.push(completed.duration_since(started));
        self.overshoot.push(completed.duration_since(due));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn wan_media_pacing_never_early_and_cancellation_does_not_reuse_response() -> Result<()> {
        for mode in [WaitMode::Standard, WaitMode::Precise] {
            let mut waiter = ObservedWaiter::new(mode)?;
            let delay = Duration::from_millis(5);
            let start = Instant::now();
            waiter.wait(delay).await?;
            assert!(start.elapsed() >= delay);
            // Cancel a request after it was polled, then ask for a new deadline.
            tokio::select! {
                biased;
                result = waiter.wait(Duration::from_secs(1)) => anyhow::bail!("Unexpected completion: {result:?}"),
                _ = std::future::ready(()) => {}
            }
            let start = Instant::now();
            waiter.wait(delay).await?;
            assert!(start.elapsed() >= delay);
            assert_eq!(waiter.requested.0.len(), 2);
            assert_eq!(waiter.overshoot.0.len(), 2);
            waiter.close()?;
            assert!(waiter.worker.is_none());
        }
        Ok(())
    }
}
