//! A single owner-visible Windows CLIENT dashboard. Review is completed
//! before either listener exists. Once serving, only stop actions remain.
#[path = "client_dashboard.rs"]
mod dashboard;
#[path = "client_media.rs"]
mod media;

use self::{
    dashboard::{Action, Dashboard, Details, Phase, Selection, Status},
    media::{ApprovedMedia, ScreenLane},
};
use super::{CaptureBackend, host_capture::HostDisplay};
use crate::{
    MediaMode,
    input_command::EntryPortalMode,
    input_host::{WindowsInput, private_lan},
    input_ui::topology_store::{Observed, observe_base},
    local::prompt_password,
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    desktop::VideoConfig, display_binding::DisplayBinding, input::Event,
    physical_edge::PhysicalScreen,
};
use intralink_input_win::{PortalStyle, physical_primary};
use intralink_transport::input::{
    Delivery, bind_input_bound, bind_input_geometry, serve_input_bound, serve_input_geometry,
};
use intralink_vault::{Direction, SessionKind, SessionVault};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{
    net::SocketAddr,
    path::Path,
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, task::JoinHandle, time::sleep};

const TICK: Duration = Duration::from_millis(8);

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Name of the existing approved inbound BASE identity.
    #[arg(long)]
    controller: String,
    /// Explicit private IPv4 screen listener address; LAN only.
    #[arg(
        long,
        required_unless_present = "online_relay",
        conflicts_with = "online_relay"
    )]
    bind: Option<SocketAddr>,
    /// Separate private-LAN input listener port.
    #[arg(long,required_unless_present="online_relay",conflicts_with="online_relay",value_parser=clap::value_parser!(u16).range(1..=65535))]
    input_port: Option<u16>,
    /// Explicit HTTPS relay origin; bound v13/input/3 only.
    #[arg(long, requires = "bound_display")]
    online_relay: Option<intralink_transport::online::RelayRoute>,
    /// Concrete native capture backend. Auto calibration remains in share-desktop.
    #[arg(long, value_enum, default_value = "snapshot")]
    capture: CaptureBackend,
    #[arg(long,default_value_t=300,value_parser=clap::value_parser!(u16).range(1..=3600))]
    seconds: u16,
    #[arg(long,default_value_t=60,value_parser=clap::value_parser!(u32).range(1..=60))]
    fps: u32,
    #[arg(long, default_value_t = 1080)]
    height: u16,
    #[arg(long,default_value_t=75,value_parser=clap::value_parser!(u8).range(35..=90))]
    quality: u8,
    #[arg(long, value_enum, default_value = "compact")]
    codec: MediaMode,
    #[arg(long,conflicts_with_all=["negotiate_codec","negotiate_profile"])]
    adaptive_resolution: bool,
    #[arg(long, conflicts_with = "negotiate_profile")]
    negotiate_codec: bool,
    #[arg(long)]
    negotiate_profile: bool,
    /// Require v13 video and input/3 with one fresh authenticated display binding.
    #[arg(long, conflicts_with_all=["adaptive_resolution","negotiate_codec"])]
    bound_display: bool,
    /// Optional native click-through arrival effect on the primary desktop.
    #[arg(long, value_enum)]
    entry_portal: Option<EntryPortalMode>,
}

#[derive(Clone)]
struct Approved {
    media: ApprovedMedia,
    physical: PhysicalScreen,
    screen_address: Option<SocketAddr>,
    input_address: Option<SocketAddr>,
    peer: EndpointId,
    portal: Option<PortalStyle>,
}
impl Approved {
    fn verify_primary(&self) -> Result<()> {
        ensure!(
            observe_base()? == self.media.observed && physical_primary()? == self.physical,
            "Approved primary monitor changed; both services stopped"
        );
        let display = HostDisplay::select(self.media.observed.monitor)?;
        ensure!(
            display.identity() == self.media.identity,
            "Approved primary monitor identity changed"
        );
        Ok(())
    }
}

fn addresses(screen: SocketAddr, port: u16) -> Result<SocketAddr> {
    ensure!(
        private_lan(screen),
        "Combined CLIENT requires an explicit private IPv4 LAN bind"
    );
    ensure!(
        port != 0 && screen.port() != port,
        "Screen and input require distinct nonzero UDP ports"
    );
    Ok(SocketAddr::new(screen.ip(), port))
}

struct InputLane {
    endpoint: Option<Endpoint>,
    task: JoinHandle<Result<u32>>,
    receiver: mpsc::Receiver<Delivery>,
    native: WindowsInput,
    ready: bool,
    active: bool,
    stopping: bool,
    failed: bool,
}
impl InputLane {
    async fn start(secret: SecretKey, approved: &Approved) -> Result<Self> {
        approved.verify_primary()?;
        let native = WindowsInput::new(approved.portal.map(|s| (s, approved.physical)))?;
        let endpoint = if approved.media.binding.is_some() {
            bind_input_bound(
                secret,
                approved.input_address.context("Missing LAN input route")?,
            )
            .await?
        } else {
            bind_input_geometry(
                secret,
                approved.input_address.context("Missing LAN input route")?,
            )
            .await?
        };
        Ok(Self::attach(endpoint, approved, native))
    }
    fn start_routed(
        connection: tokio::sync::oneshot::Receiver<iroh::endpoint::Connection>,
        approved: &Approved,
    ) -> Result<Self> {
        approved.verify_primary()?;
        let native = WindowsInput::new(approved.portal.map(|s| (s, approved.physical)))?;
        let binding = approved
            .media
            .binding
            .context("Online input requires input/3")?;
        let (send, receiver) = mpsc::channel(1);
        let peer = approved.peer;
        let seconds = approved.media.config.seconds() as u16;
        let task = tokio::spawn(async move {
            let connection = connection.await.context("Online input approval ended")?;
            intralink_transport::input::serve_bound_connection(
                connection, peer, seconds, send, binding,
            )
            .await
        });
        Ok(Self {
            endpoint: None,
            task,
            receiver,
            native,
            ready: false,
            active: false,
            stopping: false,
            failed: false,
        })
    }
    fn attach(endpoint: Endpoint, approved: &Approved, native: WindowsInput) -> Self {
        let (send, receiver) = mpsc::channel(1);
        let listener = endpoint.clone();
        let peer = approved.peer;
        let seconds = approved.media.config.seconds() as u16;
        let display = approved.media.observed.display;
        let binding = approved.media.binding;
        let task = tokio::spawn(async move {
            if let Some(binding) = binding {
                serve_input_bound(&listener, peer, seconds, send, binding).await
            } else {
                serve_input_geometry(&listener, peer, seconds, send, display).await
            }
        });
        Self {
            endpoint: Some(endpoint),
            task,
            receiver,
            native,
            ready: false,
            active: false,
            stopping: false,
            failed: false,
        }
    }
    fn status(&self) -> Status {
        if self.stopping {
            Status::Stopping
        } else if self.active {
            Status::Controlling
        } else if self.ready {
            Status::Active
        } else {
            Status::Waiting
        }
    }
    fn stop(&mut self) -> Result<()> {
        self.stopping = true;
        self.active = false;
        self.task.abort();
        self.receiver.close();
        self.native.release_all()
    }
    fn poll(&mut self, approved: &Approved, dashboard: &Dashboard) -> Result<()> {
        if self.stopping {
            return Ok(());
        }
        if self.task.is_finished() {
            return Ok(());
        }
        ensure!(
            dashboard.visible(),
            "Local input stop indicator is unavailable"
        );
        self.native.poll(true)?;
        // The transport allows one outstanding ordered delivery. No remote
        // event can grow a native queue or monopolize the local UI loop.
        let delivery = match self.receiver.try_recv() {
            Ok(delivery) => delivery,
            Err(mpsc::error::TryRecvError::Empty) => return Ok(()),
            Err(mpsc::error::TryRecvError::Disconnected) => return Ok(()),
        };
        ensure!(
            !delivery.accepted.is_closed() && !self.task.is_finished(),
            "Input acceptance canceled"
        );
        let event = delivery.record.event;
        if event == Event::Activate {
            approved.verify_primary()?;
        }
        ensure!(
            dashboard.visible()
                && !dashboard.closed()
                && !delivery.accepted.is_closed()
                && !self.task.is_finished(),
            "Local input stopped before acceptance"
        );
        let applied = self.native.apply(delivery.record);
        let failed = applied.is_err();
        ensure!(
            delivery.accepted.send(applied).is_ok() && !failed,
            "Native input acceptance failed"
        );
        self.ready = true;
        match event {
            Event::Activate => self.active = true,
            Event::Deactivate | Event::End => self.active = false,
            _ => {}
        }
        Ok(())
    }
    /// Release native input synchronously on its creating UI thread, then
    /// join/close the independent network lane without stalling screen UI.
    fn finish(mut self) -> JoinHandle<Result<()>> {
        let completed = self.task.is_finished() && !self.stopping;
        if !completed {
            self.task.abort();
        }
        self.receiver.close();
        let release = self.native.release_all();
        let failed = self.failed;
        let task = self.task;
        let endpoint = self.endpoint;
        drop(self.receiver);
        drop(self.native);
        tokio::spawn(async move {
            let joined = task.await;
            if let Some(endpoint) = endpoint {
                endpoint.close().await;
            }
            release?;
            if completed {
                joined??;
            }
            ensure!(!failed, "Input stopped after a local rejection");
            Ok(())
        })
    }
}

async fn review(dashboard: &mut Dashboard, details: &Details<'_>) -> Result<Option<Selection>> {
    let mut selection = Selection::default();
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        let phase = Phase::Review(selection);
        dashboard.paint(details, phase)?;
        if dashboard.closed() || Instant::now() >= deadline {
            return Ok(None);
        }
        match dashboard.action(phase) {
            Some(Action::Screen) => selection.screen = !selection.screen,
            Some(Action::Input) => selection.input = !selection.input,
            Some(Action::Close) => return Ok(None),
            Some(Action::Confirm) if selection.any() => return Ok(Some(selection)),
            _ => {}
        }
        sleep(TICK).await;
    }
}

struct Live {
    screen: Option<ScreenLane>,
    input: Option<InputLane>,
    input_cleanup: Option<JoinHandle<Result<()>>>,
    screen_end: Status,
    input_end: Status,
}
impl Live {
    fn phase(&self) -> Phase {
        Phase::Live {
            screen: self.screen.as_ref().map_or(self.screen_end, |s| {
                if s.stopping() {
                    Status::Stopping
                } else if s.active() {
                    Status::Active
                } else {
                    Status::Waiting
                }
            }),
            input: self
                .input
                .as_ref()
                .map_or(self.input_end, InputLane::status),
        }
    }
    fn stop_screen(&mut self) {
        if let Some(screen) = self.screen.as_mut() {
            screen.stop();
        }
    }
    fn stop_input(&mut self) {
        if let Some(input) = self.input.as_mut()
            && let Err(e) = input.stop()
        {
            input.failed = true;
            eprintln!("Input release: {e:#}");
        }
    }
    async fn reap(&mut self) {
        if let Some(screen) = self.screen.as_mut()
            && screen.needs_stop()
        {
            screen.stop();
        }
        if self.screen.as_ref().is_some_and(ScreenLane::finished) {
            let screen = self.screen.take().expect("Finished screen lane");
            self.screen_end = match screen.join().await {
                Ok(()) => Status::Ended,
                Err(e) => {
                    eprintln!("Screen ended: {e:#}");
                    Status::Failed
                }
            };
        }
        if self
            .input
            .as_ref()
            .is_some_and(|input| input.task.is_finished() || input.stopping)
        {
            self.input_end = Status::Stopping;
            self.input_cleanup = Some(self.input.take().expect("Finished input lane").finish());
        }
        if self
            .input_cleanup
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            let task = self.input_cleanup.take().expect("Input cleanup");
            self.input_end = match task.await.context("Input cleanup task").and_then(|r| r) {
                Ok(()) => Status::Ended,
                Err(e) => {
                    eprintln!("Input ended: {e:#}");
                    Status::Failed
                }
            };
        }
    }
    async fn close(mut self) -> Result<()> {
        // Signal both before any potentially slow capture join.
        self.stop_screen();
        self.stop_input();
        if let Some(input) = self.input.take() {
            self.input_cleanup = Some(input.finish());
        }
        let input = if let Some(task) = self.input_cleanup.take() {
            task.await.context("Input cleanup task").and_then(|r| r)
        } else {
            Ok(())
        };
        let screen = if let Some(screen) = self.screen.take() {
            screen.join().await
        } else {
            Ok(())
        };
        input.and(screen)
    }
    async fn run(
        &mut self,
        dashboard: &mut Dashboard,
        details: &Details<'_>,
        approved: &Approved,
        online: bool,
    ) -> Result<()> {
        let mut last_geometry = Instant::now();
        loop {
            let phase = self.phase();
            dashboard.paint(details, phase)?;
            if dashboard.closed() {
                break;
            }
            match dashboard.action(phase) {
                Some(Action::Screen) => self.stop_screen(),
                Some(Action::Input) => self.stop_input(),
                Some(Action::Close) => break,
                // Approval never changes after a listener has existed.
                _ => {}
            }
            if last_geometry.elapsed() >= Duration::from_millis(500) {
                approved.verify_primary()?;
                last_geometry = Instant::now();
            }
            if let Some(screen) = self.screen.as_ref()
                && !screen.stopping()
            {
                screen.pulse()?;
            }
            if let Some(input) = self.input.as_mut()
                && let Err(e) = input.poll(approved, dashboard)
            {
                eprintln!("Input stopped: {e:#}");
                input.failed = true;
                if let Err(release) = input.stop() {
                    eprintln!("Input release: {release:#}");
                }
            }
            self.reap().await;
            if online
                && self.screen.is_none()
                && self.input.is_none()
                && self.input_cleanup.is_none()
            {
                break;
            }
            sleep(TICK).await;
        }
        Ok(())
    }
}

impl Args {
    pub(crate) async fn run(self, path: &Path) -> Result<()> {
        super::require_graphical_terminal()?;
        let (screen_address, input_address) = match (&self.online_relay, self.bind, self.input_port)
        {
            (Some(_), None, None) if self.bound_display => (None, None),
            (None, Some(screen), Some(port)) => (Some(screen), Some(addresses(screen, port)?)),
            _ => anyhow::bail!("Select explicit private LAN ports or bound online relay"),
        };
        self.capture.validate()?;
        ensure!(
            self.capture != CaptureBackend::Auto,
            "Choose a concrete capture backend; use the separate calibration command for Auto"
        );
        let config = VideoConfig::new(self.height, self.fps, self.quality, u64::from(self.seconds))
            .context("Invalid approved video profile (height 540/720/1080)")?
            .with_mode(self.codec.into());
        let protocol = super::view_protocol(
            self.adaptive_resolution,
            self.negotiate_codec,
            self.negotiate_profile || self.bound_display,
        );
        // One unlock, same exact inbound grant. Retain both capability lanes
        // through all workers and cleanup. No duplicate listener per profile.
        let screen_vault = SessionVault::lock(path, SessionKind::Screen)?;
        let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
        let password = prompt_password()?;
        let profile = screen_vault.load(password.as_bytes())?;
        drop(password);
        ensure!(
            profile.role().can_receive(),
            "Profile cannot receive sessions"
        );
        let peer = profile
            .peer(&self.controller, Direction::Inbound)?
            .identity()?;
        let secret = profile.secret_key();
        drop(profile);
        // Intentionally one physical primary display for this initial
        // combined host. The legacy independent screen listener remains.
        let observed: Observed = observe_base()?;
        let physical = physical_primary()?;
        ensure!(
            physical.size() == (observed.display.width, observed.display.height),
            "Primary geometry mismatch"
        );
        let host_display = HostDisplay::select(observed.monitor)?;
        ensure!(
            host_display.size()
                == (
                    u32::from(observed.display.width),
                    u32::from(observed.display.height)
                ),
            "Primary capture geometry mismatch"
        );
        host_display.verify()?;
        let identity = host_display.identity();
        drop(host_display);
        let mut approved = Approved {
            media: ApprovedMedia {
                observed,
                binding: None,
                identity,
                config,
                backend: self.capture,
                protocol,
            },
            physical,
            screen_address,
            input_address,
            peer,
            portal: self.entry_portal.map(Into::into),
        };
        let identity = peer.to_string();
        let (screen_route, input_route) = if let Some(relay) = &self.online_relay {
            println!(
                "ONLINE RELAY: {relay} / no LAN fallback. The relay sees endpoint identity and connection metadata; end-to-end QUIC is still pinned and encrypted. Review local SCREEN and INPUT independently."
            );
            (format!("ONLINE {relay}"), format!("ONLINE {relay}"))
        } else {
            (
                screen_address.context("Missing screen route")?.to_string(),
                input_address.context("Missing input route")?.to_string(),
            )
        };
        let description = format!(
            "{}P / {} FPS / {} SEC / {:?} / {:?} / {:?}{}",
            config.height(),
            config.fps(),
            config.seconds(),
            config.mode(),
            protocol,
            self.capture,
            if self.bound_display {
                " / BOUND V13 + INPUT3"
            } else {
                ""
            }
        );
        let details = Details {
            name: &self.controller,
            identity: &identity,
            display: observed.display,
            screen_route: &screen_route,
            input_route: &input_route,
            profile: &description,
        };
        let mut dashboard = Dashboard::open()?;
        println!(
            "BASE: {} ({peer})\nPrimary monitor: {} / {}x{}\nReview the separate permissions in the visible dashboard. No listener is open.",
            self.controller, observed.monitor, observed.display.width, observed.display.height
        );
        let Some(selection) = review(&mut dashboard, &details).await? else {
            return Ok(());
        };
        approved.verify_primary()?;
        if self.bound_display {
            // Generate a fresh public random group identifier only after
            // explicit local approval. No key or binding is persisted.
            let nonce = *SecretKey::generate().public().as_bytes();
            approved.media.binding = Some(
                DisplayBinding::new(nonce, observed.monitor, observed.display)
                    .context("Invalid approved display binding")?,
            );
        }
        // Show the locked, stop-only phase BEFORE any listener opens.
        dashboard.paint(
            &details,
            Phase::Live {
                screen: if selection.screen {
                    Status::Waiting
                } else {
                    Status::Off
                },
                input: if selection.input {
                    Status::Waiting
                } else {
                    Status::Off
                },
            },
        )?;
        ensure!(
            !dashboard.closed(),
            "Local dashboard closed before starting"
        );
        let mut live = Live {
            screen: None,
            input: None,
            input_cleanup: None,
            screen_end: Status::Off,
            input_end: Status::Off,
        };
        let mut relay_endpoint = None;
        let mut router = None;
        let result = async {
            if let Some(relay) = &self.online_relay {
                let scopes = intralink_transport::online::Scopes {
                    screen: selection.screen,
                    input: selection.input,
                };
                let registration = relay.bind(secret.clone(), scopes);
                tokio::pin!(registration);
                let phase = Phase::Live {
                    screen: if selection.screen {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                    input: if selection.input {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                };
                let endpoint = loop {
                    tokio::select! {
                        result=&mut registration=>break result?,
                        _=sleep(TICK)=>{
                            dashboard.paint(&details,phase)?;
                            if dashboard.closed()||dashboard.action(phase).is_some(){return Ok(());}
                        }
                    }
                };
                relay_endpoint = Some(endpoint.clone());
                dashboard.window.update();
                ensure!(
                    !dashboard.closed() && dashboard.visible(),
                    "Local CLIENT approval ended during registration"
                );
                approved.verify_primary()?;
                let (mut incoming, routing) =
                    intralink_transport::online::dispatch(endpoint, peer, scopes);
                router = Some(tokio::spawn(routing));
                if let Some(connection) = incoming.screen.take() {
                    match ScreenLane::start_routed(
                        connection,
                        peer,
                        approved.media.clone(),
                        dashboard.handle(),
                    ) {
                        Ok(screen) => live.screen = Some(screen),
                        Err(error) => {
                            eprintln!("Online screen: {error:#}");
                            live.screen_end = Status::Failed;
                        }
                    }
                }
                if let Some(connection) = incoming.input.take() {
                    match InputLane::start_routed(connection, &approved) {
                        Ok(input) => live.input = Some(input),
                        Err(error) => {
                            eprintln!("Online input: {error:#}");
                            live.input_end = Status::Failed;
                        }
                    }
                }
                return live.run(&mut dashboard, &details, &approved, true).await;
            }
            if selection.screen {
                match ScreenLane::start(
                    secret.clone(),
                    approved
                        .screen_address
                        .context("Missing LAN screen route")?,
                    peer,
                    approved.media.clone(),
                    dashboard.handle(),
                )
                .await
                {
                    Ok(screen) => live.screen = Some(screen),
                    Err(e) => {
                        eprintln!("Screen listener: {e:#}");
                        live.screen_end = Status::Failed;
                    }
                }
            }
            dashboard.window.update();
            if dashboard.closed() {
                return Ok(());
            }
            approved.verify_primary()?;
            if selection.input {
                match InputLane::start(secret, &approved).await {
                    Ok(input) => live.input = Some(input),
                    Err(e) => {
                        eprintln!("Input listener: {e:#}");
                        live.input_end = Status::Failed;
                    }
                }
            }
            live.run(&mut dashboard, &details, &approved, false).await
        }
        .await;
        if let Some(task) = router.take() {
            task.abort();
            let _ = task.await;
        }
        let closed = live.close().await;
        if let Some(endpoint) = relay_endpoint {
            endpoint.close().await;
        }
        result?;
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_ports_remain_private_distinct_and_nonzero() {
        let address = "192.168.1.20:45100".parse().unwrap();
        assert_eq!(
            addresses(address, 45101).unwrap(),
            "192.168.1.20:45101".parse().unwrap()
        );
        assert!(addresses(address, 45100).is_err());
        assert!(addresses(address, 0).is_err());
        for route in [
            "0.0.0.0:45100",
            "127.0.0.1:45100",
            "8.8.8.8:45100",
            "192.168.1.20:0",
        ] {
            assert!(addresses(route.parse().unwrap(), 45101).is_err());
        }
    }
}

#[cfg(test)]
#[path = "client_host_tests.rs"]
mod integration_tests;
