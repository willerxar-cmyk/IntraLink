//! Independent viewer endpoint ownership and bounded cleanup.
use super::*;

pub(super) struct ScreenLane {
    #[cfg(target_os = "windows")]
    pub(super) online: Option<OnlineBase>,
    pub(super) endpoint: Option<Endpoint>,
    pub(super) worker: Option<Session>,
    pub(super) status: Lane,
}
impl ScreenLane {
    pub(super) fn new() -> Self {
        Self {
            #[cfg(target_os = "windows")]
            online: None,
            endpoint: None,
            worker: None,
            status: Lane::Idle,
        }
    }
    pub(super) async fn start(&mut self, target: &Target, secret: &SecretKey) -> Result<()> {
        ensure!(
            self.status.can_start() && self.worker.is_none() && self.endpoint.is_none(),
            "Screen lane already owns a session"
        );
        #[cfg(target_os = "windows")]
        if let Some(online) = &self.online {
            ensure!(target.mode.bound_display, "Online screen requires v13");
            self.worker = Some(workspace::start_online(
                target,
                online.endpoint.clone(),
                ViewPriority::Foreground,
                online.relay.clone(),
            ));
            self.status = Lane::Connecting;
            return Ok(());
        }
        match bind_workspace_controller(secret.clone()).await {
            Ok(endpoint) => {
                self.worker = Some(workspace::start(
                    target,
                    endpoint.clone(),
                    ViewPriority::Foreground,
                ));
                self.endpoint = Some(endpoint);
                self.status = Lane::Connecting;
            }
            Err(e) => {
                eprintln!("Screen connection: {e:#}");
                self.status = Lane::Failed;
            }
        }
        Ok(())
    }
    pub(super) fn stop(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.stop();
            self.status = Lane::Stopping;
        }
    }
    pub(super) async fn reap(&mut self) {
        if self.worker.as_ref().is_some_and(|w| w.task.is_finished()) {
            let worker = self.worker.take().expect("Finished screen worker");
            let result = worker.task.await;
            self.status = match result {
                Ok(Ok(_)) => Lane::Ended,
                Ok(Err(e)) => {
                    eprintln!("Screen session: {e:#}");
                    Lane::Failed
                }
                Err(e) => {
                    eprintln!("Screen worker: {e}");
                    Lane::Failed
                }
            };
            if let Some(endpoint) = self.endpoint.take() {
                endpoint.close().await;
            }
        }
    }
    pub(super) async fn close(&mut self) {
        self.stop();
        if let Some(worker) = self.worker.take()
            && let Err(e) = worker.task.await.context("Screen join").and_then(|r| r)
        {
            eprintln!("Screen cleanup: {e:#}");
        }
        if let Some(endpoint) = self.endpoint.take() {
            endpoint.close().await;
        }
        self.status = Lane::Ended;
    }
    pub(super) fn stale(&self) -> bool {
        self.status == Lane::Live
            && self
                .worker
                .as_ref()
                .is_some_and(|w| w.source_status.notice_due() || !w.source_status.sample_recent())
    }
    pub(super) fn binding(&self) -> Option<DisplayBinding> {
        self.worker
            .as_ref()
            .filter(|_| self.live())
            .and_then(|w| w.binding.get().copied())
    }
    pub(super) fn geometry_epoch(&self) -> u64 {
        self.worker
            .as_ref()
            .filter(|_| self.live())
            .map_or(0, |worker| {
                worker
                    .geometry_epoch
                    .load(std::sync::atomic::Ordering::Acquire)
            })
    }
    pub(super) fn live(&self) -> bool {
        self.status == Lane::Live && self.worker.as_ref().is_some_and(|w| !w.task.is_finished())
    }
}

pub(super) struct InputLane {
    #[cfg(target_os = "windows")]
    pub(super) online: Option<OnlineBase>,
    pub(super) endpoint: Option<Endpoint>,
    pub(super) slot: Option<Slot>,
    pub(super) status: Lane,
}
impl InputLane {
    pub(super) fn new() -> Self {
        Self {
            #[cfg(target_os = "windows")]
            online: None,
            endpoint: None,
            slot: None,
            status: Lane::Idle,
        }
    }
    pub(super) async fn start(
        &mut self,
        target: &Target,
        route: &Route,
        secret: &SecretKey,
    ) -> Result<()> {
        ensure!(
            self.status.can_start() && self.slot.is_none() && self.endpoint.is_none(),
            "Input lane already owns a session"
        );
        #[cfg(target_os = "windows")]
        if let Some(online) = &self.online {
            ensure!(target.mode.bound_display, "Online input requires input/3");
            self.slot = Some(crate::input_slots::start_bound_slot_online(
                &online.endpoint,
                target.name.clone(),
                target.identity,
                online.relay.clone(),
            ));
            self.status = Lane::Connecting;
            return Ok(());
        }
        match bind_workspace_controller(secret.clone()).await {
            Ok(endpoint) => {
                #[cfg(target_os = "windows")]
                let slot = if target.mode.bound_display {
                    start_bound_slot(
                        &endpoint,
                        target.name.clone(),
                        target.identity,
                        route.clone(),
                    )
                } else {
                    start_slot(
                        &endpoint,
                        target.name.clone(),
                        target.identity,
                        route.clone(),
                        vec![],
                        true,
                    )
                };
                #[cfg(target_os = "linux")]
                let slot = {
                    ensure!(
                        target.mode.bound_display,
                        "Linux combined control requires input/3"
                    );
                    start_bound_slot(
                        &endpoint,
                        target.name.clone(),
                        target.identity,
                        route.clone(),
                    )
                };
                self.slot = Some(slot);
                self.endpoint = Some(endpoint);
                self.status = Lane::Connecting;
            }
            Err(e) => {
                eprintln!("Input connection: {e:#}");
                self.status = Lane::Failed;
            }
        }
        Ok(())
    }
    pub(super) fn binding(&self) -> Option<DisplayBinding> {
        self.slot.as_ref().and_then(Slot::binding)
    }
    pub(super) fn display(&self) -> Option<Display> {
        self.slot.as_ref().and_then(Slot::display)
    }
    pub(super) async fn reap(&mut self) {
        if self.slot.as_ref().is_some_and(|s| s.task.is_finished()) {
            let slot = self.slot.take().expect("Finished input worker");
            self.status = match slot.task.await {
                Ok(Ok(())) => Lane::Ended,
                Ok(Err(e)) => {
                    eprintln!("Input session: {e:#}");
                    Lane::Failed
                }
                Err(e) => {
                    eprintln!("Input worker: {e}");
                    Lane::Failed
                }
            };
            if let Some(endpoint) = self.endpoint.take() {
                endpoint.close().await;
            }
        } else if self.display().is_some() {
            self.status = Lane::Live;
        }
    }
    pub(super) fn cancel(&mut self) {
        if let Some(slot) = &self.slot {
            slot.task.abort();
            self.status = Lane::Stopping;
        }
    }
    pub(super) async fn end(&mut self, window: &mut Window) {
        if let Some(slot) = self.slot.as_ref().filter(|slot| slot.connected())
            && let Err(e) = release(slot, window, Event::End).await
        {
            eprintln!("Input End not acknowledged; disconnecting: {e:#}");
        }
        self.close(false).await;
    }
    pub(super) async fn close(&mut self, failed: bool) {
        self.cancel();
        if let Some(slot) = self.slot.take() {
            let _ = slot.task.await;
        }
        if let Some(endpoint) = self.endpoint.take() {
            endpoint.close().await;
        }
        self.status = if failed { Lane::Failed } else { Lane::Ended };
    }
}
