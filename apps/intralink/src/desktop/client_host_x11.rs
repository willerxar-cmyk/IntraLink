//! Native Linux CLIENT: one local review, independent one-shot screen/input
//! grants and one fresh display assertion. No listener before local approval.
#[path = "client_media.rs"]
mod media;
use self::media::{ApprovedMedia, ScreenLane};
use super::CaptureBackend;
use crate::{MediaMode, input_host::private_lan};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{LocalCreditLimit, VideoConfig},
    display_binding::DisplayBinding,
    input::Event,
};
use intralink_input_x11::{
    ClientDetails, ClientGrant, ClientPanel, DisplayObservation, Lane, NativeInput, PortalStyle,
    Status, observe_primary,
};
use intralink_transport::{
    input::{Delivery, bind_input_bound, serve_bound_connection, serve_input_bound},
    online::{RelayRoute, Scopes},
};
use intralink_vault::{Direction, SessionKind, SessionVault};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{net::SocketAddr, path::Path, time::Duration};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::sleep,
};

const TICK: Duration = Duration::from_millis(8);

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Existing approved inbound BASE alias.
    #[arg(long)]
    controller: String,
    /// Explicit private IPv4 screen listener address.
    #[arg(
        long,
        required_unless_present = "online_relay",
        conflicts_with = "online_relay"
    )]
    bind: Option<SocketAddr>,
    /// Independently approved input/3 UDP port.
    #[arg(long,required_unless_present_any=["online_relay","tailnet"],conflicts_with_all=["online_relay","tailnet"],value_parser=clap::value_parser!(u16).range(1..=65535))]
    input_port: Option<u16>,
    /// Explicit HTTPS relay origin, no LAN fallback.
    #[arg(long, requires = "bound_display")]
    online_relay: Option<RelayRoute>,
    /// Use an enrolled Tailscale/Headscale IPv4 socket for both bound lanes.
    #[arg(long, requires_all=["bound_display","bind"], conflicts_with="online_relay")]
    tailnet: bool,
    /// Native P2P via the explicitly selected Iroh relay bootstrap; require a direct IP path.
    #[arg(long, requires_all=["online_relay","bound_display"], conflicts_with="tailnet")]
    native_peer: bool,
    /// Linux combined mode requires v13/input/3; no legacy downgrade.
    #[arg(long)]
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
    /// Snapshot uses the verified native X11 root, not an alternate backend.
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
    /// Local arrival/release cue, disabled by default; never expands input approval.
    #[arg(long, value_enum)]
    entry_portal: Option<crate::input_command::EntryPortalMode>,
}

fn addresses(screen: SocketAddr, port: u16) -> Result<SocketAddr> {
    ensure!(
        private_lan(screen),
        "Combined X11 CLIENT requires explicit private IPv4 LAN bind"
    );
    ensure!(
        port != 0 && port != screen.port(),
        "Screen and input require distinct nonzero ports"
    );
    Ok(SocketAddr::new(screen.ip(), port))
}

struct InputLane {
    endpoint: Option<Endpoint>,
    task: JoinHandle<Result<u32>>,
    deliveries: mpsc::Receiver<Delivery>,
    native: NativeInput,
    ready: bool,
    active: bool,
    failed: bool,
}
impl InputLane {
    async fn start(
        secret: SecretKey,
        address: SocketAddr,
        peer: EndpointId,
        seconds: u16,
        approved: (DisplayObservation, DisplayBinding),
        grant: ClientGrant,
        portal: PortalStyle,
    ) -> Result<Self> {
        let (observed, binding) = approved;
        ensure!(private_lan(address), "Combined input requires private IPv4");
        let native = Self::native(observed, grant, portal)?;
        let endpoint = bind_input_bound(secret, address).await?;
        Ok(Self::attach(endpoint, peer, seconds, binding, native))
    }
    fn native(
        observed: DisplayObservation,
        grant: ClientGrant,
        portal: PortalStyle,
    ) -> Result<NativeInput> {
        let mut native = NativeInput::open_bound_with_grant(observed, grant)?;
        native.verify_bound()?;
        ensure!(
            native.poll()?,
            "Local input grant unavailable before listener"
        );
        native.enable_entry_portal(portal);
        Ok(native)
    }
    fn start_routed(
        connection: oneshot::Receiver<intralink_transport::online::RoutedConnection>,
        peer: EndpointId,
        seconds: u16,
        approved: (DisplayObservation, DisplayBinding),
        grant: ClientGrant,
        portal: PortalStyle,
    ) -> Result<Self> {
        let (observed, binding) = approved;
        let native = Self::native(observed, grant, portal)?;
        let (tx, deliveries) = mpsc::channel(1);
        let task = tokio::spawn(async move {
            let connection = connection.await.context("Online input approval ended")?;
            serve_bound_connection(connection, peer, seconds, tx, binding).await
        });
        Ok(Self {
            endpoint: None,
            task,
            deliveries,
            native,
            ready: false,
            active: false,
            failed: false,
        })
    }
    fn attach(
        endpoint: Endpoint,
        peer: EndpointId,
        seconds: u16,
        binding: DisplayBinding,
        native: NativeInput,
    ) -> Self {
        let (tx, deliveries) = mpsc::channel(1);
        let listener = endpoint.clone();
        let task =
            tokio::spawn(
                async move { serve_input_bound(&listener, peer, seconds, tx, binding).await },
            );
        Self {
            endpoint: Some(endpoint),
            task,
            deliveries,
            native,
            ready: false,
            active: false,
            failed: false,
        }
    }
    fn status(&self) -> Status {
        if self.active {
            Status::Controlling
        } else if self.ready {
            Status::Connected
        } else {
            Status::Waiting
        }
    }
    fn poll(&mut self) -> Result<()> {
        ensure!(self.native.poll()?, "Local X11 input grant ended");
        if self.task.is_finished() {
            return Ok(());
        }
        let delivery = match self.deliveries.try_recv() {
            Ok(d) => d,
            Err(mpsc::error::TryRecvError::Empty | mpsc::error::TryRecvError::Disconnected) => {
                return Ok(());
            }
        };
        ensure!(
            !delivery.accepted.is_closed() && !self.task.is_finished(),
            "Input acceptance canceled"
        );
        let event = delivery.record.event;
        // NativeInput validates the current grant, exact RandR observation on
        // activation, ordered state and checked XTEST requests before the ACK.
        let applied = self.native.apply(delivery.record);
        let ok = applied.is_ok();
        ensure!(
            delivery.accepted.send(applied).is_ok() && ok,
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
    fn finish(mut self, cancel: bool) -> JoinHandle<Result<()>> {
        let cancel_requested = cancel || !self.task.is_finished();
        if !self.task.is_finished() {
            self.task.abort();
        }
        self.deliveries.close();
        let release = self.native.release_all();
        let failed = self.failed;
        drop(self.deliveries);
        drop(self.native);
        tokio::spawn(async move {
            let joined = self.task.await;
            if let Some(endpoint) = self.endpoint {
                endpoint.close().await;
            }
            super::client_outcome::finish_input(joined, cancel_requested, release, failed)
        })
    }
}

struct Live {
    screen: Option<ScreenLane>,
    input: Option<InputLane>,
    input_cleanup: Option<JoinHandle<Result<()>>>,
    screen_end: Status,
    input_end: Status,
}
impl Default for Live {
    fn default() -> Self {
        Self {
            screen: None,
            input: None,
            input_cleanup: None,
            screen_end: Status::Off,
            input_end: Status::Off,
        }
    }
}
impl Live {
    fn status(&self) -> (Status, Status) {
        let screen = self.screen.as_ref().map_or(self.screen_end, |s| {
            if s.stopping() {
                Status::Stopping
            } else if s.active() {
                Status::Connected
            } else {
                Status::Waiting
            }
        });
        (
            screen,
            self.input
                .as_ref()
                .map_or(self.input_end, InputLane::status),
        )
    }
    fn stop_screen(&mut self, panel: &mut ClientPanel) {
        panel.revoke(Lane::Screen);
        if let Some(s) = self.screen.as_mut() {
            s.stop();
        }
    }
    fn stop_input(&mut self, panel: &mut ClientPanel, cancel: bool) {
        panel.revoke(Lane::Input);
        if let Some(i) = self.input.take() {
            self.input_end = Status::Stopping;
            self.input_cleanup = Some(i.finish(cancel));
        }
    }
    async fn step(&mut self, panel: &mut ClientPanel) -> Result<bool> {
        let (screen, input) = self.status();
        panel.set_status(screen, input);
        panel.poll()?;
        if panel.closed() {
            return Ok(false);
        }
        if self.screen.is_some() && panel.grant(Lane::Screen).is_none() {
            self.stop_screen(panel);
        }
        if self.input.is_some() && panel.grant(Lane::Input).is_none() {
            self.stop_input(panel, true);
        }
        if let Some(screen) = self.screen.as_mut() {
            if screen.needs_stop() {
                screen.stop();
            } else if !screen.stopping() {
                screen.pulse()?;
            }
        }
        if self.screen.as_ref().is_some_and(ScreenLane::finished) {
            panel.revoke(Lane::Screen);
            self.screen_end = match self
                .screen
                .take()
                .expect("Finished screen lane")
                .join()
                .await
            {
                Ok(()) => Status::Ended,
                Err(e) => {
                    eprintln!("Screen ended: {e:#}");
                    Status::Failed
                }
            };
        }
        if let Some(input) = self.input.as_mut() {
            if input.task.is_finished() {
                self.stop_input(panel, false);
            } else if let Err(e) = input.poll() {
                eprintln!("Input stopped: {e:#}");
                input.failed = true;
                self.stop_input(panel, true);
            }
        }
        if self
            .input_cleanup
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            self.input_end = match self
                .input_cleanup
                .take()
                .expect("Finished input cleanup")
                .await
                .context("Input cleanup")
                .and_then(|r| r)
            {
                Ok(()) => Status::Ended,
                Err(e) => {
                    eprintln!("Input ended: {e:#}");
                    Status::Failed
                }
            };
        }
        Ok(true)
    }
    async fn close(mut self, panel: &mut ClientPanel) -> Result<()> {
        panel.stop();
        // Signal both lanes, then release owned input immediately; never wait
        // on a potentially slow native capture before releasing held keys.
        self.stop_screen(panel);
        self.stop_input(panel, true);
        let input = if let Some(task) = self.input_cleanup.take() {
            task.await.context("Input cleanup").and_then(|r| r)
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
}
impl Args {
    pub(crate) async fn run(self, path: &Path) -> Result<()> {
        self.run_inner(path, None).await
    }

    pub(in crate::desktop) async fn run_graphical(
        path: &Path,
        unlock: super::guided_control::Unlock,
        bind: Option<SocketAddr>,
        input_port: Option<u16>,
        relay: Option<intralink_transport::online::RelayRoute>,
    ) -> Result<()> {
        let native_peer = relay.is_some();
        Self {
            controller: String::new(),
            bind,
            input_port,
            online_relay: relay,
            tailnet: false,
            native_peer,
            bound_display: true,
            parallel_media: false,
            media_window: None,
            adaptive_media_window: false,
            capture: CaptureBackend::Snapshot,
            seconds: 3600,
            fps: 60,
            height: 1080,
            quality: 75,
            codec: crate::MediaMode::Compact,
            entry_portal: None,
        }
        .run_inner(path, Some(unlock))
        .await
    }

    async fn run_inner(
        mut self,
        path: &Path,
        unlock: Option<super::guided_control::Unlock>,
    ) -> Result<()> {
        let guided = unlock.is_some();
        ensure!(
            self.parallel_media || self.media_window.is_none(),
            "Local media window requires parallel media"
        );
        let window = self
            .media_window
            .map(LocalCreditLimit::new)
            .unwrap_or(Some(LocalCreditLimit::MAX))
            .context("Invalid local media window")?;
        ensure!(
            !self.adaptive_media_window || (self.parallel_media && window.get() >= 2),
            "Adaptive media window requires parallel media and a maximum of at least two"
        );
        ensure!(
            !self.parallel_media
                || (self.bound_display
                    && self.online_relay.is_none()
                    && !self.tailnet
                    && intralink_core::desktop::CodecMode::from(self.codec)
                        == intralink_core::desktop::CodecMode::Jpeg),
            "Parallel media requires --bound-display --codec jpeg on direct LAN"
        );
        super::guided_control::require_environment(guided)?;
        ensure!(
            self.bound_display,
            "Linux client-desktop requires explicit --bound-display"
        );
        let tailnet = if self.tailnet {
            Some(
                super::tailnet::Status::read()
                    .await?
                    .require_local(self.bind.context("Missing Tailscale bind")?)?,
            )
        } else {
            None
        };
        let shared_route = tailnet
            .map(super::shared_route::SharedRoute::tailnet_client)
            .or_else(|| {
                self.online_relay
                    .clone()
                    .map(|r| if self.native_peer { r.native_peer() } else { r })
                    .map(super::shared_route::SharedRoute::Relay)
            });
        let (screen_address, input_address) = match (&self.online_relay, self.bind, self.input_port)
        {
            (Some(_), None, None) => (None, None),
            (None, Some(_), None) if tailnet.is_some() => (None, None),
            (None, Some(screen), Some(port)) => (Some(screen), Some(addresses(screen, port)?)),
            _ => anyhow::bail!("Select explicit private LAN ports or bound online relay"),
        };
        let portal: PortalStyle = self.entry_portal.map(Into::into).unwrap_or_default();
        ensure!(
            self.capture == CaptureBackend::Snapshot,
            "Combined X11 supports only native snapshot capture"
        );
        let config = VideoConfig::new(self.height, self.fps, self.quality, u64::from(self.seconds))
            .context("Invalid approved video profile (height 540/720/1080)")?
            .with_mode(self.codec.into());
        let observed = observe_primary()?;
        super::codec::validate_source_size(
            u32::from(observed.display.width),
            u32::from(observed.display.height),
        )?;
        let screen_vault = SessionVault::lock(path, SessionKind::Screen)?;
        let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
        let profile = super::guided_control::load(&screen_vault, unlock)?;
        if guided {
            self.controller = super::guided_host::select_base(&profile)?.0;
        }
        ensure!(
            profile.role().can_receive(),
            "Profile cannot receive sessions"
        );
        let peer = profile
            .peer(&self.controller, Direction::Inbound)?
            .identity()?;
        let secret = profile.secret_key();
        drop(profile);
        println!(
            "Controller: {} ({peer})\n{}\nReview SCREEN and INPUT independently on the visible CLIENT panel. No listener or pixels yet.",
            self.controller,
            observed.describe()
        );
        let (screen_route, input_route) = if let Some(address) = tailnet {
            println!(
                "TAILNET: {address}; both independently approved lanes share this explicit UDP socket. No LAN or Iroh relay fallback. Review SCREEN and INPUT locally."
            );
            (format!("TAILNET {address}"), "SAME TAILNET SOCKET".into())
        } else if let Some(relay) = &self.online_relay {
            if self.native_peer {
                println!(
                    "NATIVE PEER: {relay} / rendezvous only before direct admission. Ephemeral IPv4/IPv6 UDP sockets; no Tailscale daemon. Loss of direct path closes the lane."
                );
                (
                    if guided {
                        "NATIVE P2P / REVIEWED HTTPS ORIGIN".into()
                    } else {
                        "NATIVE P2P (see terminal)".into()
                    },
                    "DIRECT IP REQUIRED".into(),
                )
            } else {
                println!(
                    "ONLINE RELAY: {relay} / no LAN fallback. The relay sees endpoint identity and connection metadata; QUIC peer authentication and encryption remain end-to-end. Review SCREEN and INPUT independently."
                );
                (
                    "ONLINE HTTPS RELAY (see terminal)".into(),
                    "SAME RELAY / NO LAN FALLBACK".into(),
                )
            }
        } else {
            (
                screen_address.context("Missing screen route")?.to_string(),
                input_address.context("Missing input route")?.to_string(),
            )
        };
        if guided {
            if let Some(address) = screen_address {
                super::guided_host::verify_local_route(address)?;
            }
            if let Some(origin) = self.online_relay.as_ref() {
                super::guided_host::review_origin(
                    origin,
                    std::time::Instant::now() + Duration::from_secs(300),
                    "INTRALINK / CLIENT CONTROL",
                )?;
            }
        }
        crate::desktop::app_shell::suspend();
        let mut panel = ClientPanel::open(
            observed,
            ClientDetails {
                name: self.controller,
                identity: peer.to_string(),
                screen_route,
                input_route,
                profile: format!(
                    "{}P / {} FPS / {} SEC / {:?} / {}+INPUT3 / CUE {}{}",
                    config.height(),
                    config.fps(),
                    config.seconds(),
                    config.mode(),
                    if self.parallel_media {
                        "V14 PARALLEL"
                    } else {
                        "V13"
                    },
                    portal.label(),
                    if self.parallel_media {
                        format!(
                            " / WIN {}{}",
                            window.get(),
                            if self.adaptive_media_window {
                                " AUTO (2-MAX)"
                            } else {
                                ""
                            }
                        )
                    } else {
                        String::new()
                    }
                ),
            },
        )?;
        let selection = loop {
            panel.poll()?;
            if panel.closed() {
                return Ok(());
            }
            if let Some(selection) = panel.selection() {
                break selection;
            }
            sleep(TICK).await;
        };
        // Same fresh local approval identifier for both approved lanes; no
        // persisted grants and no reuse of standalone input-only assertions.
        ensure!(
            observe_primary()? == observed,
            "Approved X11 geometry changed"
        );
        if guided && let Some(address) = screen_address {
            super::guided_host::verify_local_route(address)?;
        }
        let binding = DisplayBinding::new(
            *SecretKey::generate().public().as_bytes(),
            observed.monitor,
            observed.display,
        )
        .context("Invalid local CLIENT display binding")?;
        let approved = ApprovedMedia {
            observed,
            binding: Some(binding),
            parallel_media: self.parallel_media,
            window,
            adaptive_window: self.adaptive_media_window,
            precise_pacing: false,
            config,
            protocol: ViewProtocol::Bounded,
        };
        let mut live = Live::default();
        let mut relay_endpoint = None;
        let mut router = None;
        let run = async {
            if let Some(route) = &shared_route {
                let scopes = Scopes { screen: selection.screen, input: selection.input };
                // Keep the visible grant alive while registration is pending.
                // Stop both before registration completes -> cancel immediately.
                let registration = route.bind(secret.clone(), scopes);
                tokio::pin!(registration);
                let endpoint = loop {
                    tokio::select! {
                        result=&mut registration=>break result?,
                        _=sleep(TICK)=>{
                            panel.poll()?;
                            if panel.closed() || panel.grant(Lane::Screen).is_none() && panel.grant(Lane::Input).is_none() { return Ok(()); }
                        }
                    }
                };
                relay_endpoint = Some(endpoint.clone());
                panel.poll()?;
                if panel.closed() { return Ok(()); }
                ensure!(observe_primary()? == observed, "Approved X11 geometry changed during registration");
                // A scope revoked during registration is never dispatched.
                let scopes = Scopes {
                    screen: panel.grant(Lane::Screen).is_some(),
                    input: panel.grant(Lane::Input).is_some(),
                };
                let (mut incoming, routing) = intralink_transport::online::dispatch_with_policy(endpoint, peer, scopes, route.native_peer());
                router = Some(tokio::spawn(routing));
                if let Some(connection) = incoming.screen.take()
                    && let Some(grant) = panel.grant(Lane::Screen)
                {
                    match ScreenLane::start_routed(connection, peer, approved.clone(), grant) {
                        Ok(screen) => live.screen = Some(screen),
                        Err(e) => {
                            eprintln!("Online screen: {e:#}");
                            panel.revoke(Lane::Screen);
                            live.screen_end = Status::Failed;
                        }
                    }
                }
                if let Some(connection) = incoming.input.take()
                    && let Some(grant) = panel.grant(Lane::Input)
                {
                    match InputLane::start_routed(connection, peer, self.seconds, (observed, binding), grant, portal) {
                        Ok(input) => live.input = Some(input),
                        Err(e) => {
                            eprintln!("Online input: {e:#}");
                            panel.revoke(Lane::Input);
                            live.input_end = Status::Failed;
                        }
                    }
                }
                while live.step(&mut panel).await? {
                    if live.screen.is_none() && live.input.is_none() && live.input_cleanup.is_none() {
                        break;
                    }
                    sleep(TICK).await;
                }
                return Ok(());
            }
            if selection.screen
                && let Some(grant) = panel.grant(Lane::Screen)
            {
                match ScreenLane::start(secret.clone(), screen_address.context("Missing LAN screen route")?, peer, approved, grant).await {
                    Ok(s) => live.screen = Some(s),
                    Err(e) => {
                        eprintln!("Screen listener: {e:#}");
                        panel.revoke(Lane::Screen);
                        live.screen_end = Status::Failed;
                    }
                }
            }
            panel.poll()?;
            if panel.closed() {
                return Ok(());
            }
            if selection.input
                && let Some(grant) = panel.grant(Lane::Input)
            {
                match InputLane::start(
                    secret,
                    input_address.context("Missing LAN input route")?,
                    peer,
                    self.seconds,
                    (observed, binding),
                    grant,
                    portal,
                )
                .await
                {
                    Ok(i) => live.input = Some(i),
                    Err(e) => {
                        eprintln!("Input listener: {e:#}");
                        panel.revoke(Lane::Input);
                        live.input_end = Status::Failed;
                    }
                }
            }
            while live.step(&mut panel).await? {
                sleep(TICK).await;
            }
            Ok::<(), anyhow::Error>(())
        }
        .await;
        if let Some(task) = router.take() {
            task.abort();
            let _ = task.await;
        }
        let cleanup = live.close(&mut panel).await;
        if let Some(endpoint) = relay_endpoint {
            endpoint.close().await;
        }
        super::client_outcome::combine(run, cleanup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_x11_ports_are_private_distinct_and_nonzero() {
        let screen = "192.168.1.20:45100".parse().unwrap();
        assert_eq!(
            addresses(screen, 45101).unwrap(),
            "192.168.1.20:45101".parse().unwrap()
        );
        assert!(addresses(screen, 45100).is_err());
        assert!(addresses(screen, 0).is_err());
        assert!(addresses("127.0.0.1:45100".parse().unwrap(), 45101).is_err());
    }
}

#[cfg(test)]
#[path = "client_host_x11_tests.rs"]
mod integration_tests;
