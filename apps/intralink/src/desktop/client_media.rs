//! One-shot screen lane for the combined CLIENT. Own capture and encoding
//! on one blocking worker, separate from the local stop/input window.
//! Reuses the approved legacy and bound media protocols.
use super::super::codec::Encoder;
#[cfg(target_os = "windows")]
use super::super::host_capture::{CaptureBackend, HostCapture, HostDisplay, Identity};
#[cfg(target_os = "windows")]
use crate::input_ui::topology_store::{Observed, observe_base};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::{AdaptiveResolution, ViewProtocol},
    desktop::{LocalCreditLimit, VideoConfig},
    display_binding::DisplayBinding,
    quality::AdaptiveQuality,
};
#[cfg(target_os = "linux")]
use intralink_input_x11::{ClientGrant, DisplayObservation as Observed, NativeCapture};
use intralink_transport::desktop::{
    Capture, CaptureRequest, Stats, bind_bound_view, bind_parallel_bound_view,
    bind_view_with_protocol, serve_bound_view, serve_parallel_bound_view_with_limit,
    serve_view_with_protocol,
};
use iroh::{EndpointId, SecretKey};
use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

const UI_LEASE: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub(super) struct ApprovedMedia {
    pub observed: Observed,
    pub binding: Option<DisplayBinding>,
    pub parallel_media: bool,
    pub window: LocalCreditLimit,
    pub precise_pacing: bool,
    #[cfg(target_os = "windows")]
    pub identity: Identity,
    pub config: VideoConfig,
    #[cfg(target_os = "windows")]
    pub backend: CaptureBackend,
    pub protocol: ViewProtocol,
}

#[derive(Clone, Copy)]
struct ScreenTransport {
    binding: Option<DisplayBinding>,
    parallel: bool,
    window: LocalCreditLimit,
    precise: bool,
}

impl ApprovedMedia {
    fn transport(&self) -> ScreenTransport {
        ScreenTransport {
            binding: self.binding,
            parallel: self.parallel_media,
            window: self.window,
            precise: self.precise_pacing,
        }
    }
}

struct Permit {
    stopped: AtomicBool,
    pulse: Mutex<Option<Instant>>,
    active: AtomicBool,
    indicator: Indicator,
}
#[cfg(target_os = "windows")]
type Indicator = usize;
#[cfg(target_os = "linux")]
type Indicator = ClientGrant;

impl Permit {
    fn new(indicator: Indicator) -> Self {
        Self {
            stopped: AtomicBool::new(false),
            pulse: Mutex::new(Some(Instant::now())),
            active: AtomicBool::new(false),
            indicator,
        }
    }
    fn check(&self) -> Result<()> {
        ensure!(
            !self.stopped.load(Ordering::Acquire),
            "Local screen approval ended"
        );
        {
            let mut last = self
                .pulse
                .lock()
                .map_err(|_| anyhow::anyhow!("Screen UI lease poisoned"))?;
            ensure!(
                check_pulse(&mut last, Instant::now()),
                "Screen UI lease expired"
            );
        }
        #[cfg(target_os = "windows")]
        ensure!(
            intralink_input_win::indicator_on_input_desktop(self.indicator),
            "Local sharing indicator hidden or closed"
        );
        #[cfg(target_os = "linux")]
        ensure!(
            self.indicator.live(),
            "Local X11 screen grant revoked or expired"
        );
        Ok(())
    }
    fn pulse(&self) -> Result<()> {
        let mut last = self
            .pulse
            .lock()
            .map_err(|_| anyhow::anyhow!("Screen UI lease poisoned"))?;
        let now = Instant::now();
        ensure!(
            !self.stopped.load(Ordering::Acquire) && renew_pulse(&mut last, now),
            "Local screen UI lease ended"
        );
        Ok(())
    }
}

// A sampled expiry or backward observation is irreversible, including when
// the capture worker observes it before the foreground tries to renew.
fn check_pulse(last: &mut Option<Instant>, now: Instant) -> bool {
    let live = last
        .and_then(|previous| now.checked_duration_since(previous))
        .is_some_and(|elapsed| elapsed <= UI_LEASE);
    if !live {
        *last = None;
    }
    live
}

fn renew_pulse(last: &mut Option<Instant>, now: Instant) -> bool {
    if !check_pulse(last, now) {
        return false;
    }
    *last = Some(now);
    true
}

enum Listener {
    Direct(iroh::Endpoint),
    Routed(oneshot::Receiver<intralink_transport::online::RoutedConnection>),
}

pub(super) struct ScreenLane {
    permit: Arc<Permit>,
    stop: Option<oneshot::Sender<()>>,
    network: JoinHandle<Result<Option<Stats>>>,
    capture: JoinHandle<Result<()>>,
}

impl ScreenLane {
    pub async fn start(
        secret: SecretKey,
        address: SocketAddr,
        peer: EndpointId,
        approved: ApprovedMedia,
        indicator: Indicator,
    ) -> Result<Self> {
        ensure!(
            crate::input_host::private_lan(address),
            "Combined screen requires an explicit private IPv4 LAN address"
        );
        let permit = Arc::new(Permit::new(indicator));
        permit.check()?;
        ensure!(
            approved.parallel_media
                || (!approved.precise_pacing && approved.window == LocalCreditLimit::MAX),
            "Local pacing/window options require parallel media"
        );
        ensure!(
            !approved.precise_pacing || cfg!(all(target_os = "windows", feature = "wgc-preview")),
            "Precise pacing requires Windows wgc-preview"
        );
        // No capture, encoder or native screenshot is constructed here.
        // They are created only upon an authenticated capture demand.
        let endpoint = if approved.parallel_media {
            ensure!(
                approved.binding.is_some()
                    && approved.protocol == ViewProtocol::Bounded
                    && approved.config.mode() == intralink_core::desktop::CodecMode::Jpeg,
                "Parallel media requires bound JPEG approval"
            );
            bind_parallel_bound_view(secret, address).await?
        } else if approved.binding.is_some() {
            ensure!(
                approved.protocol == ViewProtocol::Bounded,
                "Bound screen requires bounded profile"
            );
            bind_bound_view(secret, address).await?
        } else {
            bind_view_with_protocol(secret, address, approved.protocol).await?
        };
        let config = approved.config;
        let protocol = approved.protocol;
        Ok(Self::attach(
            Listener::Direct(endpoint),
            peer,
            config,
            protocol,
            approved.transport(),
            permit,
            move |requests, permit| capture_loop(&approved, requests, permit),
        ))
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) async fn fixture_x11(
        secret: SecretKey,
        peer: EndpointId,
        approved: ApprovedMedia,
        grant: ClientGrant,
    ) -> Result<(Self, SocketAddr)> {
        approved.binding.context("Missing fixture binding")?;
        let endpoint = if approved.parallel_media {
            bind_parallel_bound_view(secret, "127.0.0.1:0".parse()?).await?
        } else {
            bind_bound_view(secret, "127.0.0.1:0".parse()?).await?
        };
        let address = endpoint
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .context("Missing fixture screen address")?;
        let permit = Arc::new(Permit::new(grant));
        permit.check()?;
        let lane = Self::attach(
            Listener::Direct(endpoint),
            peer,
            approved.config,
            approved.protocol,
            approved.transport(),
            permit,
            move |requests, permit| capture_loop(&approved, requests, permit),
        );
        Ok((lane, address))
    }

    pub(super) fn start_routed(
        connection: oneshot::Receiver<intralink_transport::online::RoutedConnection>,
        peer: EndpointId,
        approved: ApprovedMedia,
        indicator: Indicator,
    ) -> Result<Self> {
        ensure!(
            approved.binding.is_some()
                && approved.protocol == ViewProtocol::Bounded
                && !approved.parallel_media
                && !approved.precise_pacing
                && approved.window == LocalCreditLimit::MAX,
            "Online screen requires a current v13 binding"
        );
        let permit = Arc::new(Permit::new(indicator));
        permit.check()?;
        Ok(Self::attach(
            Listener::Routed(connection),
            peer,
            approved.config,
            approved.protocol,
            approved.transport(),
            permit,
            move |requests, permit| capture_loop(&approved, requests, permit),
        ))
    }

    fn attach(
        listener: Listener,
        peer: EndpointId,
        config: VideoConfig,
        protocol: ViewProtocol,
        screen: ScreenTransport,
        permit: Arc<Permit>,
        producer: impl FnOnce(mpsc::Receiver<CaptureRequest>, &Permit) -> Result<()> + Send + 'static,
    ) -> Self {
        let ScreenTransport {
            binding,
            parallel,
            window,
            precise,
        } = screen;
        let (source, requests) = mpsc::channel::<CaptureRequest>(1);
        let (stop, mut stopped) = oneshot::channel();
        let network = tokio::spawn(async move {
            match listener {
                Listener::Direct(endpoint) => {
                    let result = tokio::select! {
                        biased;
                        _=&mut stopped=>Ok(None),
                        result=async{
                            if parallel {
                                let binding=binding.context("Missing parallel display binding")?;
                                if precise {
                                    #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
                                    {
                                        use intralink_transport::desktop::serve_parallel_bound_view_with_waiter;
                                        let mut timer=super::super::precise_pacing::DeadlineTimer::start().await?;
                                        let result=serve_parallel_bound_view_with_waiter(&endpoint,peer,config,source,binding,window,&mut timer).await;
                                        let closed=timer.close();
                                        let stats=result?;
                                        closed?;
                                        Ok(stats)
                                    }
                                    #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
                                    anyhow::bail!("Precise pacing requires Windows wgc-preview");
                                } else {
                                    serve_parallel_bound_view_with_limit(&endpoint,peer,config,source,binding,window).await
                                }
                            } else if let Some(binding)=binding{serve_bound_view(&endpoint,peer,config,source,binding).await}
                            else{serve_view_with_protocol(&endpoint,peer,config,source,protocol).await}
                        }=>result.map(Some),
                    };
                    endpoint.close().await;
                    result
                }
                Listener::Routed(connection) => {
                    tokio::select! {
                        biased;
                        _=&mut stopped=>Ok(None),
                        result=async{
                            let binding=binding.context("Missing online screen binding")?;
                            let connection=connection.await.context("Online screen approval ended")?;
                            intralink_transport::desktop::serve_bound_connection(connection,peer,config,source,binding).await
                        }=>result.map(Some),
                    }
                }
            }
        });
        let local = permit.clone();
        let capture = tokio::task::spawn_blocking(move || producer(requests, &local));
        Self {
            permit,
            stop: Some(stop),
            network,
            capture,
        }
    }

    #[cfg(all(test, target_os = "windows"))]
    pub(super) async fn fixture(
        secret: SecretKey,
        peer: EndpointId,
        config: VideoConfig,
        indicator: usize,
        binding: Option<DisplayBinding>,
        parallel: bool,
        precise: bool,
    ) -> Result<(Self, SocketAddr)> {
        let protocol = if binding.is_some() {
            ViewProtocol::Bounded
        } else {
            ViewProtocol::Fixed
        };
        let endpoint = if parallel {
            ensure!(
                binding.is_some() && config.mode() == intralink_core::desktop::CodecMode::Jpeg,
                "Fixture parallel profile"
            );
            bind_parallel_bound_view(secret, "127.0.0.1:0".parse()?).await?
        } else if binding.is_some() {
            bind_bound_view(secret, "127.0.0.1:0".parse()?).await?
        } else {
            bind_view_with_protocol(secret, "127.0.0.1:0".parse()?, protocol).await?
        };
        let address = endpoint
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .context("Missing generated screen route")?;
        let permit = Arc::new(Permit::new(indicator));
        let lane = Self::attach(
            Listener::Direct(endpoint),
            peer,
            config,
            protocol,
            ScreenTransport {
                binding,
                parallel,
                precise,
                window: if precise {
                    LocalCreditLimit::new(2).unwrap()
                } else {
                    LocalCreditLimit::MAX
                },
            },
            permit,
            move |mut requests, permit| {
                let mut sequence = 0u8;
                let mut encoder = Encoder::new(config);
                while let Some(request) = requests.blocking_recv() {
                    if permit.stopped.load(Ordering::Acquire) || request.reply.is_closed() {
                        break;
                    }
                    if let Err(error) = permit.check() {
                        if permit.stopped.load(Ordering::Acquire) {
                            break;
                        }
                        return Err(error);
                    }
                    ensure!(
                        request.desktop_config == Some(config),
                        "Fixture profile mismatch"
                    );
                    sequence = sequence.wrapping_add(1);
                    permit.active.store(true, Ordering::Release);
                    let frame = image::RgbaImage::from_pixel(
                        config.width(),
                        config.height(),
                        image::Rgba([sequence, 11, 33, 255]),
                    );
                    let payload = encoder.encode(&frame, request.buffer)?;
                    let payload = match payload {
                        Capture::Frame(data) if binding.is_some() => Capture::AdaptiveFrame {
                            height: config.height() as u16,
                            data,
                        },
                        other => other,
                    };
                    if let Err(error) = permit.check() {
                        if permit.stopped.load(Ordering::Acquire) {
                            break;
                        }
                        return Err(error);
                    }
                    if request.reply.send(Ok(payload)).is_err() {
                        break;
                    }
                }
                Ok(())
            },
        );
        Ok((lane, address))
    }

    pub fn active(&self) -> bool {
        self.permit.active.load(Ordering::Acquire) && !self.stopping()
    }
    pub fn stopping(&self) -> bool {
        self.permit.stopped.load(Ordering::Acquire)
    }
    pub fn pulse(&self) -> Result<()> {
        self.permit.pulse()
    }
    pub fn stop(&mut self) {
        self.permit.stopped.store(true, Ordering::Release);
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
    pub fn needs_stop(&self) -> bool {
        self.network.is_finished() || self.capture.is_finished()
    }
    pub fn finished(&self) -> bool {
        self.network.is_finished() && self.capture.is_finished()
    }

    pub async fn join(mut self) -> Result<()> {
        self.stop();
        // Await both even when either returned an error. Native capture
        // may be inside an OS call; its result can never be published after stop.
        let (network, capture) = tokio::join!(&mut self.network, &mut self.capture);
        let capture = capture
            .context("Combined capture worker failed")
            .and_then(|r| r);
        let network = network.context("Combined screen worker failed").and_then(|r| r)
            .map(|stats| {
                if let Some(stats) = stats {
                    println!(
                        "Screen ended: {} changed / {} unchanged / {} no-update records; {} payload bytes",
                        stats.frames, stats.repeats, stats.no_updates, stats.media_bytes
                    );
                }
            });
        super::super::client_outcome::combine(capture, network)
    }
}

fn selected_profile(
    config: VideoConfig,
    protocol: ViewProtocol,
    selected: VideoConfig,
) -> Result<()> {
    ensure!(
        if protocol == ViewProtocol::Bounded {
            intralink_core::profile_limits::ReceiverLimits::within_approval(config, selected)
        } else {
            selected == config.with_mode(selected.mode())
        },
        "Screen negotiation exceeded the approved profile"
    );
    ensure!(
        if matches!(protocol, ViewProtocol::Negotiated | ViewProtocol::Bounded) {
            intralink_core::capabilities::CodecCapabilities::through(config.mode())
                .contains(selected.mode())
        } else {
            selected.mode() == config.mode()
        },
        "Screen codec exceeded local approval"
    );
    Ok(())
}

struct Media {
    #[cfg(target_os = "windows")]
    display: HostDisplay,
    #[cfg(target_os = "windows")]
    capture: HostCapture,
    #[cfg(target_os = "linux")]
    capture: NativeCapture,
    #[cfg(target_os = "linux")]
    raw: Vec<u8>,
    encoder: Encoder,
    selected: VideoConfig,
    quality: AdaptiveQuality,
    resolution: Option<AdaptiveResolution>,
    height: u16,
    #[cfg(target_os = "windows")]
    last_primary_check: Instant,
}
impl Media {
    fn open(
        approved: &ApprovedMedia,
        selected: VideoConfig,
        #[cfg(target_os = "linux")] permit: &Permit,
    ) -> Result<Self> {
        selected_profile(approved.config, approved.protocol, selected)?;
        ensure!(
            approved
                .binding
                .is_none_or(|b| b.monitor() == approved.observed.monitor
                    && b.display() == approved.observed.display),
            "Screen binding differs from approved primary"
        );
        #[cfg(target_os = "windows")]
        ensure!(
            observe_base()? == approved.observed,
            "Approved primary display changed; authorize again"
        );
        #[cfg(target_os = "windows")]
        let display = HostDisplay::select(approved.observed.monitor)?;
        #[cfg(target_os = "windows")]
        ensure!(
            display.identity() == approved.identity,
            "Approved primary display identity changed"
        );
        #[cfg(target_os = "windows")]
        ensure!(
            display.size()
                == (
                    u32::from(approved.observed.display.width),
                    u32::from(approved.observed.display.height)
                ),
            "Approved primary dimensions changed"
        );
        #[cfg(target_os = "windows")]
        let capture = HostCapture::start(&display, approved.backend, selected)?;
        #[cfg(target_os = "linux")]
        let capture = {
            ensure!(
                approved.binding.is_some(),
                "X11 combined screen requires v13 binding"
            );
            NativeCapture::open(approved.observed, permit.indicator.clone())?
        };
        Ok(Self {
            #[cfg(target_os = "windows")]
            display,
            capture,
            #[cfg(target_os = "linux")]
            raw: Vec::new(),
            encoder: Encoder::new(selected),
            selected,
            quality: AdaptiveQuality::new(selected),
            resolution: approved
                .protocol
                .is_adaptive()
                .then(|| AdaptiveResolution::new(selected)),
            height: selected.height() as u16,
            #[cfg(target_os = "windows")]
            last_primary_check: Instant::now(),
        })
    }

    fn send(
        &mut self,
        request: CaptureRequest,
        approved: &ApprovedMedia,
        permit: &Permit,
    ) -> Result<bool> {
        permit.check()?;
        ensure!(!request.reply.is_closed(), "Screen request was canceled");
        ensure!(
            request.desktop_config == Some(self.selected),
            "Selected profile changed"
        );
        #[cfg(target_os = "windows")]
        if self.last_primary_check.elapsed() >= Duration::from_millis(250) {
            ensure!(
                observe_base()? == approved.observed,
                "Approved primary display changed"
            );
            self.last_primary_check = Instant::now();
        }
        #[cfg(target_os = "windows")]
        let observed = self.capture.capture(&self.display, || {
            permit.check()?;
            ensure!(!request.reply.is_closed(), "Screen request was canceled");
            Ok(())
        })?;
        #[cfg(target_os = "linux")]
        let observed = {
            self.capture.capture_rgba(&mut self.raw)?;
            permit.check()?;
            ensure!(!request.reply.is_closed(), "Screen request was canceled");
            let d = self.capture.display();
            Some(
                image::RgbaImage::from_raw(
                    u32::from(d.width),
                    u32::from(d.height),
                    std::mem::take(&mut self.raw),
                )
                .context("Invalid approved native RGBA sample")?,
            )
        };
        let mut encode_time = Duration::ZERO;
        let encoded = if let Some(frame) = observed {
            let started = Instant::now();
            let encoded = self.encoder.encode(&frame, request.buffer)?;
            encode_time = started.elapsed();
            #[cfg(target_os = "windows")]
            self.capture.recycle(frame);
            #[cfg(target_os = "linux")]
            {
                self.raw = frame.into_raw();
            }
            encoded
        } else {
            Capture::NoUpdate(request.buffer)
        };
        #[cfg(target_os = "windows")]
        {
            self.display.verify()?;
            self.capture.check_health()?;
        }
        #[cfg(target_os = "linux")]
        self.capture.verify()?;
        permit.check()?;
        let changed = matches!(&encoded, Capture::Frame(_));
        let encoded = match encoded {
            Capture::Frame(data) if approved.protocol.is_adaptive() => Capture::AdaptiveFrame {
                height: self.height,
                data,
            },
            other => other,
        };
        if request.reply.send(Ok(encoded)).is_err() {
            return Ok(false);
        }
        if let Some(next) = self.quality.observe(request.receipt_pressure, changed) {
            self.encoder.set_jpeg_quality(next)?;
        }
        if let Some(policy) = self.resolution.as_mut()
            && let Some(next) = policy.observe(request.receipt_pressure, encode_time, changed)
        {
            #[cfg(target_os = "windows")]
            self.capture.retarget(next)?;
            self.encoder.reconfigure(next)?;
            self.height = next.height() as u16;
        }
        Ok(true)
    }
}
#[cfg(target_os = "windows")]
impl Drop for Media {
    fn drop(&mut self) {
        if let Err(e) = self.capture.stop() {
            eprintln!("Combined capture cleanup: {e:#}");
        }
    }
}

fn capture_loop(
    approved: &ApprovedMedia,
    mut requests: mpsc::Receiver<CaptureRequest>,
    permit: &Permit,
) -> Result<()> {
    let mut media: Option<Media> = None;
    while let Some(request) = requests.blocking_recv() {
        if permit.stopped.load(Ordering::Acquire) || request.reply.is_closed() {
            break;
        }
        let result = (|| -> Result<bool> {
            permit.check()?;
            if media.is_none() {
                let selected = request
                    .desktop_config
                    .context("Missing authenticated media selection")?;
                media = Some(Media::open(
                    approved,
                    selected,
                    #[cfg(target_os = "linux")]
                    permit,
                )?);
                permit.active.store(true, Ordering::Release);
            }
            media
                .as_mut()
                .context("Screen capture missing")?
                .send(request, approved, permit)
        })();
        match result {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) if permit.stopped.load(Ordering::Acquire) => {
                // An observed lease expiry remains a failure even if the UI
                // has subsequently signaled stop. Normal explicit stop can
                // race with a canceled request or a native grant revocation.
                if permit
                    .pulse
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Screen UI lease poisoned"))?
                    .is_none()
                {
                    return Err(e);
                }
                break;
            }
            Err(e) => return Err(e),
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(mut media) = media {
        media.capture.stop()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::desktop::CodecMode;
    #[test]
    fn expired_screen_ui_pulse_cannot_be_renewed() {
        let start = Instant::now();
        let mut last = Some(start);
        assert!(renew_pulse(&mut last, start + Duration::from_millis(900)));
        assert!(!check_pulse(&mut last, start + Duration::from_millis(1901)));
        assert_eq!(last, None);
        assert!(!renew_pulse(&mut last, start + Duration::from_millis(901)));
        assert!(!renew_pulse(&mut last, start));
        let mut backward = Some(start + Duration::from_millis(1));
        assert!(!check_pulse(&mut backward, start));
        assert!(!renew_pulse(
            &mut backward,
            start + Duration::from_millis(2)
        ));
    }

    #[test]
    fn combined_host_preserves_existing_negotiation_ceiling() {
        let config = VideoConfig::new(1080, 60, 75, 300)
            .unwrap()
            .with_mode(CodecMode::Compact);
        assert!(selected_profile(config, ViewProtocol::Fixed, config).is_ok());
        assert!(
            selected_profile(
                config,
                ViewProtocol::Fixed,
                config.with_mode(CodecMode::Jpeg)
            )
            .is_err()
        );
        let lower = VideoConfig::new(540, 30, 75, 300)
            .unwrap()
            .with_mode(CodecMode::Jpeg);
        assert!(selected_profile(config, ViewProtocol::Bounded, lower).is_ok());
        let high = VideoConfig::new(1080, 60, 90, 300)
            .unwrap()
            .with_mode(CodecMode::Compact);
        assert!(selected_profile(config, ViewProtocol::Bounded, high).is_err());
    }
}
