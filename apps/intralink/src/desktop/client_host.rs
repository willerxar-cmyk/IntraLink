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
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    desktop::{LocalCreditLimit, VideoConfig},
    display_binding::DisplayBinding,
    input::Event,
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
    #[arg(long,required_unless_present_any=["online_relay","tailnet"],conflicts_with_all=["online_relay","tailnet"],value_parser=clap::value_parser!(u16).range(1..=65535))]
    input_port: Option<u16>,
    /// Explicit HTTPS relay origin; bound v13/input/3 only.
    #[arg(long, requires = "bound_display")]
    online_relay: Option<intralink_transport::online::RelayRoute>,
    /// Use an enrolled Tailscale/Headscale IPv4 socket for both bound lanes.
    #[arg(long, requires_all=["bound_display","bind"], conflicts_with="online_relay")]
    tailnet: bool,
    /// Native P2P via the explicitly selected Iroh relay bootstrap; require a direct IP path.
    #[arg(long, requires_all=["online_relay","bound_display"], conflicts_with="tailnet")]
    native_peer: bool,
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
    /// Opt in to v14 parallel JPEG streams on an explicitly bound direct LAN screen.
    #[arg(long, requires = "bound_display", conflicts_with_all=["online_relay","tailnet"])]
    parallel_media: bool,
    /// Local maximum unacknowledged v14 records (1-8); default preserves wire ceiling.
    #[arg(long, requires = "parallel_media", value_parser=clap::value_parser!(u8).range(1..=8))]
    media_window: Option<u8>,
    /// Opt in to measured v14 credit adaptation (starts at two, never exceeds --media-window).
    #[arg(long, requires = "parallel_media")]
    adaptive_media_window: bool,
    /// Use a private native high-resolution timer (Windows wgc-preview).
    #[arg(long, requires = "parallel_media")]
    precise_pacing: bool,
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
        connection: tokio::sync::oneshot::Receiver<intralink_transport::online::RoutedConnection>,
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
        self.native
            .set_remote_connected(!matches!(event, Event::End));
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
        let cancel_requested = self.stopping || !self.task.is_finished();
        if !self.task.is_finished() {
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
            super::client_outcome::finish_input(joined, cancel_requested, release, failed)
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
        super::client_outcome::finish_lanes(
            input,
            screen,
            self.input_end == Status::Failed,
            self.screen_end == Status::Failed,
        )
    }
    async fn run(
        &mut self,
        dashboard: &mut Dashboard,
        details: &Details<'_>,
        approved: &Approved,
        online: bool,
    ) -> Result<()> {
        let mut last_geometry = Instant::now();
        let mut last_ui = Instant::now();
        loop {
            let now = Instant::now();
            ensure!(
                now.duration_since(last_ui) <= Duration::from_secs(1),
                "Local CLIENT UI lease expired"
            );
            last_ui = now;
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

#[path = "client_host_launch.rs"]
mod launch;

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
