//! Native Linux CLIENT: one local review, independent one-shot screen/input
//! grants and one fresh display assertion. No listener before local approval.
#[path = "client_media.rs"]
mod media;
use self::media::{ApprovedMedia, ScreenLane};
use super::CaptureBackend;
use crate::{MediaMode, input_host::private_lan, local::prompt_password};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol, desktop::VideoConfig, display_binding::DisplayBinding, input::Event,
};
use intralink_input_x11::{
    ClientDetails, ClientGrant, ClientPanel, DisplayObservation, Lane, NativeInput, PortalStyle,
    Status, observe_primary,
};
use intralink_transport::input::{Delivery, bind_input_bound, serve_input_bound};
use intralink_vault::{Direction, SessionKind, SessionVault};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{net::SocketAddr, path::Path, time::Duration};
use tokio::{sync::mpsc, task::JoinHandle, time::sleep};

const TICK: Duration = Duration::from_millis(8);

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Existing approved inbound BASE alias.
    #[arg(long)]
    controller: String,
    /// Explicit private IPv4 screen listener address.
    #[arg(long)]
    bind: SocketAddr,
    /// Independently approved input/3 UDP port.
    #[arg(long,value_parser=clap::value_parser!(u16).range(1..=65535))]
    input_port: u16,
    /// Linux combined mode requires v13/input/3; no legacy downgrade.
    #[arg(long)]
    bound_display: bool,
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
    endpoint: Endpoint,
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
        let mut native = NativeInput::open_bound_with_grant(observed, grant)?;
        native.verify_bound()?;
        ensure!(
            native.poll()?,
            "Local input grant unavailable before listener"
        );
        native.enable_entry_portal(portal);
        let endpoint = bind_input_bound(secret, address).await?;
        Ok(Self::attach(endpoint, peer, seconds, binding, native))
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
            endpoint,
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
        let completed = self.task.is_finished() && !cancel;
        if !completed {
            self.task.abort();
        }
        self.deliveries.close();
        let release = self.native.release_all();
        let failed = self.failed;
        drop(self.deliveries);
        drop(self.native);
        tokio::spawn(async move {
            let joined = self.task.await;
            self.endpoint.close().await;
            release?;
            if completed {
                joined??;
            }
            ensure!(!failed, "Input stopped after local rejection");
            Ok(())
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
        input.and(screen)
    }
}
impl Args {
    pub(crate) async fn run(self, path: &Path) -> Result<()> {
        super::require_graphical_terminal()?;
        ensure!(
            self.bound_display,
            "Linux client-desktop requires explicit --bound-display"
        );
        let input_address = addresses(self.bind, self.input_port)?;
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
        println!(
            "Controller: {} ({peer})\n{}\nReview SCREEN and INPUT independently on the visible CLIENT panel. No listener or pixels yet.",
            self.controller,
            observed.describe()
        );
        let mut panel = ClientPanel::open(
            observed,
            ClientDetails {
                name: self.controller,
                identity: peer.to_string(),
                screen_route: self.bind.to_string(),
                input_route: input_address.to_string(),
                profile: format!(
                    "{}P / {} FPS / {} SEC / {:?} / V13+INPUT3 / CUE {}",
                    config.height(),
                    config.fps(),
                    config.seconds(),
                    config.mode(),
                    portal.label()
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
        let binding = DisplayBinding::new(
            *SecretKey::generate().public().as_bytes(),
            observed.monitor,
            observed.display,
        )
        .context("Invalid local CLIENT display binding")?;
        let approved = ApprovedMedia {
            observed,
            binding: Some(binding),
            config,
            protocol: ViewProtocol::Bounded,
        };
        let mut live = Live::default();
        let run = async {
            if selection.screen
                && let Some(grant) = panel.grant(Lane::Screen)
            {
                match ScreenLane::start(secret.clone(), self.bind, peer, approved, grant).await {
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
                    input_address,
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
        let cleanup = live.close(&mut panel).await;
        run?;
        cleanup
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
