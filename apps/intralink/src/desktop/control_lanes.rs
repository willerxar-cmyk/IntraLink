//! Independent viewer endpoint ownership and bounded cleanup.
use super::*;

#[derive(Clone)]
pub(super) struct OnlineBase {
    pub(super) endpoint: Endpoint,
    pub(super) route: crate::desktop::shared_route::SharedRoute,
}

impl OnlineBase {
    /// One registration for the entire selected cohort. Only the outer
    /// workspace owns the endpoint lifetime; neither lane closes it.
    pub(super) async fn register(
        route: crate::desktop::shared_route::SharedRoute,
        secret: &SecretKey,
        mut keep_running: impl FnMut() -> Result<bool>,
    ) -> Result<Option<Self>> {
        if !keep_running()? {
            return Ok(None);
        }
        let endpoint = {
            let registration = route.bind(
                secret.clone(),
                intralink_transport::online::Scopes::default(),
            );
            tokio::pin!(registration);
            loop {
                tokio::select! {
                    biased;
                    result=&mut registration=>break result?,
                    _=tokio::time::sleep(Duration::from_millis(8))=>{
                        if !keep_running()? {return Ok(None);}
                    }
                }
            }
        };
        // Close even if a stop/visibility failure races registration.
        match keep_running() {
            Ok(true) => Ok(Some(Self { endpoint, route })),
            result => {
                endpoint.close().await;
                result.map(|_| None)
            }
        }
    }

    pub(super) fn attach(&self, screen: &mut ScreenLane, input: &mut InputLane) {
        screen.online = Some(self.clone());
        input.online = Some(self.clone());
    }
}

pub(super) struct ScreenLane {
    pub(super) online: Option<OnlineBase>,
    pub(super) endpoint: Option<Endpoint>,
    pub(super) worker: Option<Session>,
    pub(super) status: Lane,
}
impl ScreenLane {
    pub(super) fn new() -> Self {
        Self {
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
        if let Some(online) = &self.online {
            ensure!(target.mode.bound_display, "Online screen requires v13");
            self.worker = Some(match &online.route {
                crate::desktop::shared_route::SharedRoute::Relay(relay)
                | crate::desktop::shared_route::SharedRoute::NativeEdges(relay) => {
                    workspace::start_online(
                        target,
                        online.endpoint.clone(),
                        ViewPriority::Foreground,
                        relay.clone(),
                    )
                }
                crate::desktop::shared_route::SharedRoute::Tailnet { .. } => {
                    workspace::start_tailnet(
                        target,
                        online.endpoint.clone(),
                        ViewPriority::Foreground,
                        crate::desktop::tailnet::saved_address(
                            target
                                .route
                                .as_ref()
                                .context("Tailnet address route missing")?,
                        )?,
                    )
                }
            });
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
    pub(super) online: Option<OnlineBase>,
    pub(super) endpoint: Option<Endpoint>,
    pub(super) slot: Option<Slot>,
    pub(super) status: Lane,
}
impl InputLane {
    pub(super) fn new() -> Self {
        Self {
            online: None,
            endpoint: None,
            slot: None,
            status: Lane::Idle,
        }
    }
    pub(super) async fn start(
        &mut self,
        target: &Target,
        route: Option<&Route>,
        secret: &SecretKey,
    ) -> Result<()> {
        ensure!(
            self.status.can_start() && self.slot.is_none() && self.endpoint.is_none(),
            "Input lane already owns a session"
        );
        if let Some(online) = &self.online {
            ensure!(target.mode.bound_display, "Online input requires input/3");
            self.slot = Some(match &online.route {
                crate::desktop::shared_route::SharedRoute::Relay(relay)
                | crate::desktop::shared_route::SharedRoute::NativeEdges(relay) => {
                    crate::input_slots::start_bound_slot_online(
                        &online.endpoint,
                        target.name.clone(),
                        target.identity,
                        relay.clone(),
                    )
                }
                crate::desktop::shared_route::SharedRoute::Tailnet { .. } => {
                    crate::input_slots::start_bound_slot_tailnet(
                        &online.endpoint,
                        target.name.clone(),
                        target.identity,
                        crate::desktop::tailnet::saved_address(
                            target
                                .route
                                .as_ref()
                                .context("Tailnet address route missing")?,
                        )?,
                    )
                }
            });
            self.status = Lane::Connecting;
            return Ok(());
        }
        let route = route.context("Direct input route missing")?;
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
    pub(super) fn permits_spatial(&self) -> bool {
        self.online
            .as_ref()
            .is_none_or(|route| route.route.permits_edges())
    }
    pub(super) fn spatial_entry_ready(&self) -> bool {
        self.permits_spatial()
            && (self.online.is_none() || self.slot.as_ref().is_some_and(Slot::recent_spatial_ack))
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
    /// End is successful only if the connected peer acknowledged it.
    /// Cancel an unestablished lane locally; do not turn an existing
    /// failure into a successful End during cleanup.
    pub(super) async fn end(&mut self, window: &mut Window) -> Result<()> {
        if self.slot.is_none() && self.endpoint.is_none() {
            return Ok(());
        }
        let result = match self.slot.as_ref() {
            Some(slot) if slot.connected() => release(slot, window, Event::End)
                .await
                .context("Input end not acknowledged; close workspace and check CLIENT")
                .context(crate::desktop::session_notice::InputUnconfirmed),
            _ if self.status == Lane::Live => Err(anyhow::anyhow!(
                "Input connection disappeared before End acknowledgment; check CLIENT"
            )
            .context(crate::desktop::session_notice::InputUnconfirmed)),
            _ => Ok(()),
        };
        self.close(result.is_err() || self.status == Lane::Failed)
            .await;
        result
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
