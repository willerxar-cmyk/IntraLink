//! Foreground view-only QUIC v8/v10-v14 and isolated v9 H.264 diagnostic.
use std::{net::SocketAddr, time::Duration};

use anyhow::{Context, Result, bail, ensure};
#[cfg(test)]
use intralink_core::desktop::{ALPN, CONFIG_BYTES, REQUEST_BYTES, request};
use intralink_core::desktop::{
    CodecMode, CreditWindow, MAX_IN_FLIGHT_RECORDS, MAX_SECONDS, NO_UPDATE, REPEAT, Record,
    VideoConfig, ViewPriority, ack_with_priority, frame_header, parse_length,
};
use intralink_core::{
    adaptive::ViewProtocol,
    display_binding::{self, DisplayBinding},
    h264,
    quality::ReceiptPressure,
};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, endpoint::Connection};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep, timeout},
};

use crate::{HANDSHAKE_LIMIT, bind_for_protocol, direct_target};

const REQUEST_LIMIT: Duration = Duration::from_secs(5);
const IO_LIMIT: Duration = Duration::from_secs(5);
const ACCEPT_LIMIT: Duration = Duration::from_secs(120);

/// A demand for exactly one frame, with ownership of a recyclable media allocation.
pub struct CaptureRequest {
    pub buffer: Vec<u8>,
    pub reply: oneshot::Sender<Result<Capture>>,
    /// Local transport observation, never a new remotely supplied command.
    pub receipt_pressure: ReceiptPressure,
    /// Immutable authenticated desktop selection; absent for isolated H.264 diagnostics.
    pub desktop_config: Option<VideoConfig>,
    /// Local monotonic timestamp for diagnostics; never serialized.
    pub issued_at: std::time::Instant,
    /// A scheduled pipeline demand must be started exactly once by its owner.
    pub permit: Option<CapturePermit>,
}

/// An opaque, session-local grant to begin one previously reserved capture.
/// It cannot be constructed by the viewer and does not grant wire credit.
pub struct CapturePermit {
    not_before: std::time::Instant,
    expires: std::time::Instant,
    started: Option<oneshot::Sender<std::time::Instant>>,
}

impl CaptureRequest {
    pub fn not_before(&self) -> Option<std::time::Instant> {
        self.permit.as_ref().map(|permit| permit.not_before)
    }

    /// Call immediately before the authorized native capture attempt (or a
    /// local End response). The transport verifies the reported monotonic start.
    pub fn begin_capture(&mut self) -> Result<std::time::Instant> {
        ensure!(!self.reply.is_closed(), "Local capture demand canceled");
        let now = std::time::Instant::now();
        if let Some(permit) = &mut self.permit {
            ensure!(
                now >= permit.not_before && now < permit.expires,
                "Capture start outside reserved time window"
            );
            permit
                .started
                .take()
                .context("Capture grant already started")?
                .send(now)
                .map_err(|_| anyhow::anyhow!("Local capture start grant canceled"))?;
        }
        Ok(now)
    }
}

pub enum Capture {
    Frame(Vec<u8>),
    /// Explicit v10 changed frame. Height is transported separately from the codec payload.
    AdaptiveFrame {
        height: u16,
        data: Vec<u8>,
    },
    Repeat(Vec<u8>),
    /// No new observed source generation; never synthesize a Repeat.
    NoUpdate(Vec<u8>),
    End,
}

pub struct VideoFrame {
    pub config: VideoConfig,
    pub payload: Vec<u8>,
    pub sequence: usize,
    pub binding: Option<DisplayBinding>,
}

/// Received only by an explicitly isolated v9 diagnostic consumer.
/// The payload is a structurally checked access-unit envelope, not a trusted
/// or fully validated native decoder input.
pub struct H264Frame {
    pub profile: h264::Profile,
    pub payload: Vec<u8>,
    pub record_sequence: usize,
}

mod bound;
use bound::BoundSession;
pub use bound::{
    bind_bound_view, bind_parallel_bound_view, serve_bound_connection, serve_bound_view,
    serve_bound_view_with_waiter, serve_parallel_bound_view, serve_parallel_bound_view_with_limit,
    serve_parallel_bound_view_with_waiter, view_bound_online,
};
mod parallel_media;
pub use parallel_media::PARALLEL_VIEW_ALPN;
mod handshake;
mod pipeline;
mod profile;
mod receipts;
pub use profile::ViewMode;
use profile::{MediaFrame, RequestedMode, SessionProfile};

fn require_loopback(endpoint: &Endpoint) -> Result<()> {
    let sockets = endpoint.bound_sockets();
    ensure!(
        !sockets.is_empty() && sockets.iter().all(|addr| addr.ip().is_loopback()),
        "H.264 diagnostic requires loopback-only endpoint"
    );
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub frames: usize,
    pub repeats: usize,
    pub no_updates: usize,
    pub media_bytes: u64,
}

impl Stats {
    fn records(&self) -> usize {
        self.frames + self.repeats + self.no_updates
    }
}

/// A local, session-owned wait policy. The transport still enforces the
/// negotiated interval and fails closed if a policy returns too early.
pub trait PacerWait: Send {
    fn wait(&mut self, delay: Duration) -> impl std::future::Future<Output = Result<()>> + Send;
}

struct TokioWait;
impl PacerWait for TokioWait {
    async fn wait(&mut self, delay: Duration) -> Result<()> {
        sleep(delay).await;
        Ok(())
    }
}

pub async fn bind_view(secret: SecretKey, addr: SocketAddr) -> Result<Endpoint> {
    bind_view_with_protocol(secret, addr, ViewProtocol::Fixed).await
}

pub async fn bind_view_with_protocol(
    secret: SecretKey,
    addr: SocketAddr,
    protocol: ViewProtocol,
) -> Result<Endpoint> {
    bind_for_protocol(secret, addr, Some(protocol.alpn())).await
}

/// Separate experimental ALPN, never enabled by the normal desktop Host.
pub async fn bind_h264_diagnostic(secret: SecretKey, addr: SocketAddr) -> Result<Endpoint> {
    ensure!(
        addr.ip().is_loopback(),
        "H.264 diagnostic binds loopback only"
    );
    let endpoint = bind_for_protocol(secret, addr, Some(h264::ALPN)).await?;
    if let Err(error) = require_loopback(&endpoint) {
        endpoint.close().await;
        return Err(error);
    }
    Ok(endpoint)
}

/// The caller must maintain visible local consent and cancel by dropping this
/// future and closing the endpoint when the local user stops sharing.
/// No capture request is emitted before identity and protocol validation.
pub async fn serve_view(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
) -> Result<Stats> {
    serve_view_with_protocol(endpoint, approved, config, source, ViewProtocol::Fixed).await
}

pub async fn serve_view_with_protocol(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    protocol: ViewProtocol,
) -> Result<Stats> {
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, protocol),
        source,
        &mut TokioWait,
        false,
        None,
    ))
    .await
}

/// Explicit fixed-geometry local overlap. The same v8 wire and identity
/// handshake are used; unsent demands reserve existing receipt credit.
pub async fn serve_view_pipelined(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
) -> Result<Stats> {
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Fixed),
        source,
        &mut TokioWait,
        true,
        None,
    ))
    .await
}

/// No normal Host or remotely supplied configuration enables this path.
pub async fn serve_h264_diagnostic(
    endpoint: &Endpoint,
    approved: EndpointId,
    profile: h264::Profile,
    source: mpsc::Sender<CaptureRequest>,
) -> Result<Stats> {
    serve_h264_diagnostic_with_waiter(endpoint, approved, profile, source, &mut TokioWait).await
}

/// Optional explicit local timer policy for the isolated diagnostic.
pub async fn serve_h264_diagnostic_with_waiter<W: PacerWait>(
    endpoint: &Endpoint,
    approved: EndpointId,
    profile: h264::Profile,
    source: mpsc::Sender<CaptureRequest>,
    waiter: &mut W,
) -> Result<Stats> {
    require_loopback(endpoint)?;
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::H264(profile),
        source,
        waiter,
        false,
        None,
    ))
    .await
}

async fn serve_media<W: PacerWait>(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: SessionProfile,
    source: mpsc::Sender<CaptureRequest>,
    waiter: &mut W,
    pipelined: bool,
    binding: Option<BoundSession>,
) -> Result<Stats> {
    let incoming = timeout(ACCEPT_LIMIT, endpoint.accept())
        .await
        .context("No incoming view connection before deadline")?
        .context("View endpoint closed")?;
    let connection = timeout(HANDSHAKE_LIMIT, async { incoming.await }).await??;
    serve_media_connection(
        (connection, None),
        approved,
        config,
        source,
        waiter,
        pipelined,
        binding,
    )
    .await
}

async fn serve_media_connection<W: PacerWait>(
    routed: (Connection, Option<crate::native_peer::DirectAdmission>),
    approved: EndpointId,
    config: SessionProfile,
    source: mpsc::Sender<CaptureRequest>,
    waiter: &mut W,
    pipelined: bool,
    binding: Option<BoundSession>,
) -> Result<Stats> {
    let (connection, admission) = routed;
    let admission = admission.as_ref();
    // A canceled shared-endpoint lane must close only its own connection.
    let guard = ViewConnectionGuard(Some(&connection));
    if connection.remote_id() != approved {
        connection.close(1u32.into(), b"not authorized");
        bail!("Unapproved controller; desktop request rejected");
    }
    let result = async {
        let requested = config.requested();
        ensure!(
            connection.alpn() == binding.map_or_else(|| requested.alpn(), BoundSession::alpn),
            "Unexpected media ALPN"
        );
        crate::native_peer::check(admission, &connection)?;
        let (mut tx, mut rx) = timeout(REQUEST_LIMIT, connection.accept_bi()).await??;
        let config = handshake::host(&mut tx, &mut rx, config).await?;
        crate::native_peer::check(admission, &connection)?;
        if let Some(bound) = binding {
            handshake::send_binding(&mut tx, &mut rx, bound.binding).await?;
        }
        let mut parallel = if let Some(bound) = binding.filter(|b| b.parallel) {
            ensure!(
                !pipelined
                    && admission.is_none()
                    && config
                        .desktop_config()
                        .is_some_and(|c| c.mode() == CodecMode::Jpeg),
                "Parallel media requires direct bounded JPEG"
            );
            Some(parallel_media::Sender::open(&connection, bound.binding).await?)
        } else {
            None
        };
        // Read receipts independently so background priority does not wait for
        // the credit window to fill. The queue and both futures are session-local.
        let (receipt_tx, mut receipt_rx) = mpsc::channel::<[u8; 4]>(MAX_IN_FLIGHT_RECORDS);
        let read_receipts = async move {
            loop {
                let mut bytes = [0; 4];
                if rx.read_exact(&mut bytes).await.is_err() || receipt_tx.send(bytes).await.is_err()
                {
                    break;
                }
            }
        };
        let stream = async {
            crate::native_peer::check(admission, &connection)?;
            let deadline = Instant::now() + Duration::from_secs(config.seconds());
            let (stats, mut credit) = if pipelined {
                let SessionProfile::Desktop(profile, ViewProtocol::Fixed) = config else {
                    bail!("Pipelined demand requires fixed desktop profile");
                };
                pipeline::stream(&mut tx, &mut receipt_rx, &source, profile, deadline).await?
            } else {
                let mut pacer = config.pacer();
                let mut media_state = config.media_guard();
                let mut stats = Stats::default();
                let mut buffer = Vec::new();
                let mut credit =
                    CreditWindow::with_limit(binding.map_or(Default::default(), |b| b.limit));
                while stats.records() < config.max_frames() && Instant::now() < deadline {
                    crate::native_peer::check(admission, &connection)?;
                    receipts::drain(&mut credit, &mut receipt_rx)?;
                    let credit_wait = !credit.has_credit();
                    if credit_wait {
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        if remaining.is_zero() {
                            break;
                        }
                        // No further capture while the bounded receipt window is full.
                        // A deadline or invalid receipt closes the session fail-closed.
                        let received = timeout(IO_LIMIT.min(remaining), receipt_rx.recv())
                            .await
                            .context("Desktop receipt window stalled")?
                            .context("Desktop receipt stream closed")?;
                        ensure!(credit.acknowledge(received), "Invalid frame acknowledgment");
                        receipts::drain(&mut credit, &mut receipt_rx)?;
                    }
                    // A full window remains a pressure observation, but a newer
                    // background receipt overrides quality adaptation.
                    let receipt_pressure = receipts::pressure(&credit, credit_wait);
                    let started = Instant::now();
                    let remaining = deadline.saturating_duration_since(started);
                    if remaining.is_zero() {
                        break;
                    }
                    crate::native_peer::check(admission, &connection)?;
                    let (reply, response) = oneshot::channel();
                    let frame = timeout(remaining.min(IO_LIMIT), async {
                        source
                            .send(CaptureRequest {
                                buffer,
                                reply,
                                receipt_pressure,
                                desktop_config: config.desktop_config(),
                                issued_at: started.into_std(),
                                permit: None,
                            })
                            .await
                            .map_err(|_| anyhow::anyhow!("Local capture source stopped"))?;
                        response.await.context("Local capture response dropped")?
                    })
                    .await
                    .context("Local capture timed out")??;
                    if Instant::now() >= deadline {
                        break;
                    }
                    crate::native_peer::check(admission, &connection)?;
                    let (header, data, height) = match frame {
                        Capture::End => break,
                        Capture::Repeat(data) => {
                            ensure!(stats.frames > 0 && data.is_empty(), "Invalid local repeat");
                            (REPEAT, data, None)
                        }
                        Capture::NoUpdate(data) => {
                            ensure!(
                                stats.frames > 0 && data.is_empty(),
                                "Invalid local no-update"
                            );
                            (NO_UPDATE, data, None)
                        }
                        Capture::Frame(data) => (
                            frame_header(data.len()).context("Invalid local frame length")?,
                            data,
                            None,
                        ),
                        Capture::AdaptiveFrame { height, data } => (
                            frame_header(data.len()).context("Invalid local frame length")?,
                            data,
                            Some(height),
                        ),
                    };
                    let observation = parse_length(header).context("Invalid local record")?;
                    if matches!(observation, Record::Frame(_)) {
                        media_state.accept(height, &data)?;
                    }
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    timeout(IO_LIMIT.min(remaining), async {
                        tx.write_all(&header).await?;
                        if matches!(observation, Record::Frame(_)) {
                            if let Some(height) = height {
                                tx.write_all(&height.to_be_bytes()).await?;
                            }
                            if let Some(lane) = &mut parallel {
                                lane.write(&mut tx, stats.records() + 1, &data).await?;
                            } else {
                                tx.write_all(&data).await?;
                            }
                        }
                        Ok::<(), anyhow::Error>(())
                    })
                    .await
                    .context("Desktop transfer timed out")??;
                    ensure!(credit.record_sent(), "Frame credit exhausted");
                    match observation {
                        Record::Repeat => stats.repeats += 1,
                        Record::NoUpdate => stats.no_updates += 1,
                        Record::Frame(_) => {
                            stats.frames += 1;
                            stats.media_bytes += data.len() as u64;
                        }
                        Record::End => bail!("Unexpected local end"),
                    }
                    buffer = data;
                    buffer.clear();
                    // Apply any newly available priority before choosing cadence.
                    receipts::drain(&mut credit, &mut receipt_rx)?;
                    // No-update can reduce polling demand, but does not verify unchanged pixels.
                    let interval = pacer
                        .with_priority(!matches!(observation, Record::Frame(_)), credit.priority());
                    let delay = interval
                        .saturating_sub(started.elapsed())
                        .min(deadline.saturating_duration_since(Instant::now()));
                    if !delay.is_zero() {
                        let due = Instant::now() + delay;
                        timeout(IO_LIMIT, waiter.wait(delay))
                            .await
                            .context("Media pacing wait timed out")??;
                        ensure!(Instant::now() >= due, "Media pacing wait returned early");
                    }
                }
                (stats, credit)
            };
            // No new capture after the deadline. Drain the remaining receipts
            // under a single cleanup budget rather than one timeout per record.
            // Keep the local capture channel alive until transport cleanup ends.
            timeout(IO_LIMIT, async {
                while credit.outstanding() > 0 {
                    let received = receipt_rx
                        .recv()
                        .await
                        .context("Desktop receipt stream closed")?;
                    ensure!(
                        credit.acknowledge(received),
                        "Invalid final frame acknowledgment"
                    );
                }
                Ok::<(), anyhow::Error>(())
            })
            .await
            .context("Desktop receipt drain timed out")??;
            crate::native_peer::check(admission, &connection)?;
            if let Some(lane) = parallel.take() {
                lane.finish()?;
            }
            timeout(IO_LIMIT, tx.write_all(&[0; 4])).await??;
            tx.finish()?;
            // All expected ACKs were consumed. Do not race the peer's QUIC close
            // against delivery of its send-side FIN. No further messages are handled.
            let _ = timeout(IO_LIMIT, connection.closed()).await;
            Ok::<Stats, anyhow::Error>(stats)
        };
        parallel_media::guard_streams(binding.is_some_and(|b| b.parallel), &connection, async {
            tokio::pin!(stream);
            tokio::select! {
                biased;
                result = &mut stream => result,
                () = read_receipts => stream.await,
            }
        })
        .await
    }
    .await;
    guard.finish(result.is_ok());
    result
}

/// Deliver each changed record in order to a bounded consumer. Repeat records
/// never trigger decoding. Receipt acknowledges acceptance by the consumer.
pub async fn view<F, Fut>(
    endpoint: &Endpoint,
    expected: EndpointId,
    candidates: &[SocketAddr],
    mode: CodecMode,
    display: F,
) -> Result<Stats>
where
    F: FnMut(VideoFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
{
    view_with_buffers(endpoint, expected, candidates, mode, Vec::new, display).await
}

/// A consumer may return ownership of previously decoded payload allocations.
/// The provider must be nonblocking; an empty pool simply yields an empty Vec.
/// Ordered updates and credit acknowledgment semantics remain unchanged.
pub async fn view_with_buffers<F, Fut, B>(
    endpoint: &Endpoint,
    expected: EndpointId,
    candidates: &[SocketAddr],
    mode: CodecMode,
    take_buffer: B,
    display: F,
) -> Result<Stats>
where
    F: FnMut(VideoFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
    B: FnMut() -> Vec<u8>,
{
    view_with_policy(
        endpoint,
        expected,
        candidates,
        mode,
        take_buffer,
        display,
        || ViewPriority::Foreground,
    )
    .await
}

/// Each viewer owns its own connection, even if multiple sessions share an endpoint.
/// Dropping a viewer future (local toggle/cancel) closes just this connection.
struct ViewConnectionGuard<'a>(Option<&'a Connection>);

impl ViewConnectionGuard<'_> {
    fn finish(mut self, success: bool) {
        if let Some(connection) = self.0.take() {
            if success {
                connection.close(0u32.into(), b"viewer closed");
            } else {
                connection.close(2u32.into(), b"view stopped");
            }
        }
    }
}

impl Drop for ViewConnectionGuard<'_> {
    fn drop(&mut self) {
        if let Some(connection) = self.0.take() {
            connection.close(2u32.into(), b"view cancelled");
        }
    }
}

/// Feedback is an efficiency hint only; it cannot elevate the host-approved FPS.
pub async fn view_with_policy<F, Fut, B, P>(
    endpoint: &Endpoint,
    expected: EndpointId,
    candidates: &[SocketAddr],
    mode: CodecMode,
    take_buffer: B,
    display: F,
    mut priority: P,
) -> Result<Stats>
where
    F: FnMut(VideoFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
    B: FnMut() -> Vec<u8>,
    P: FnMut() -> ViewPriority,
{
    view_with_observations(
        endpoint,
        expected,
        candidates,
        mode,
        take_buffer,
        display,
        |_| priority(),
    )
    .await
}

/// Observe each accepted ordered media record without decoding no-update
/// records. The observer must be nonblocking and cannot grant authorization.
pub async fn view_with_observations<F, Fut, B, P>(
    endpoint: &Endpoint,
    expected: EndpointId,
    candidates: &[SocketAddr],
    mode: impl Into<ViewMode>,
    take_buffer: B,
    display: F,
    observe: P,
) -> Result<Stats>
where
    F: FnMut(VideoFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
    B: FnMut() -> Vec<u8>,
    P: FnMut(Record) -> ViewPriority,
{
    let mode = mode.into();
    ensure!(
        !mode.parallel_media
            || candidates.iter().all(|&address| {
                address.port() != 0 && parallel_media::allowed_address(address)
            }),
        "Parallel media requires private IPv4 or loopback candidates"
    );
    view_with_target(
        endpoint,
        expected,
        (direct_target(expected, candidates)?, false),
        mode,
        take_buffer,
        display,
        observe,
    )
    .await
}

async fn view_with_target<F, Fut, B, P>(
    endpoint: &Endpoint,
    expected: EndpointId,
    target: (EndpointAddr, bool),
    mode: ViewMode,
    take_buffer: B,
    mut display: F,
    observe: P,
) -> Result<Stats>
where
    F: FnMut(VideoFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
    B: FnMut() -> Vec<u8>,
    P: FnMut(Record) -> ViewPriority,
{
    ensure!(
        !mode.parallel_media || (mode.bound_display && mode.codec == CodecMode::Jpeg && !target.1),
        "Parallel media requires direct bound JPEG"
    );
    ensure!(
        !mode.bound_display || mode.protocol == ViewProtocol::Bounded,
        "Bound display requires v13 bounded negotiation"
    );
    ensure!(
        mode.protocol == ViewProtocol::Bounded
            || mode.limits == intralink_core::profile_limits::ReceiverLimits::MAX,
        "Receiver limits require the bounded v12 protocol"
    );
    Box::pin(view_media(
        endpoint,
        expected,
        target,
        RequestedMode::Desktop(mode),
        take_buffer,
        move |frame| {
            let result = match frame.profile {
                SessionProfile::Desktop(config, _) => Ok(display(VideoFrame {
                    config,
                    payload: frame.payload,
                    sequence: frame.sequence,
                    binding: frame.binding,
                })),
                SessionProfile::H264(_) => {
                    Err(anyhow::anyhow!("Unexpected H.264 frame in software viewer"))
                }
            };
            async move { result?.await }
        },
        observe,
    ))
    .await
}

/// Request exactly the caller's locally selected profile. No codec fallback,
/// discovery, remote addresses or normal desktop renderer in this diagnostic.
pub async fn view_h264_diagnostic<F, Fut>(
    endpoint: &Endpoint,
    expected: EndpointId,
    candidates: &[SocketAddr],
    profile: h264::Profile,
    mut display: F,
) -> Result<Stats>
where
    F: FnMut(H264Frame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
{
    require_loopback(endpoint)?;
    ensure!(
        candidates.iter().all(|addr| addr.ip().is_loopback()),
        "H.264 diagnostic routes must be loopback"
    );
    Box::pin(view_media(
        endpoint,
        expected,
        (direct_target(expected, candidates)?, false),
        RequestedMode::H264(profile),
        Vec::new,
        move |frame| {
            let result = match frame.profile {
                SessionProfile::H264(profile) => Ok(display(H264Frame {
                    profile,
                    payload: frame.payload,
                    record_sequence: frame.sequence,
                })),
                SessionProfile::Desktop(_, _) => {
                    Err(anyhow::anyhow!("Unexpected v8 frame in H.264 diagnostic"))
                }
            };
            async move { result?.await }
        },
        |_| ViewPriority::Foreground,
    ))
    .await
}

mod viewer;
use viewer::view_media;

/// Keep accepted payload lengths bounded even if the local buffer provider
/// returns a larger allocation. Use exact reservation instead of geometric growth.
fn prepare_payload(data: &mut Vec<u8>, length: usize) -> Result<()> {
    ensure!(
        (1..=intralink_core::desktop::MAX_FRAME_BYTES).contains(&length),
        "Invalid payload size"
    );
    if data.capacity() > intralink_core::desktop::MAX_FRAME_BYTES {
        *data = Vec::new();
    }
    data.clear();
    data.try_reserve_exact(length)
        .context("Could not allocate desktop payload")?;
    data.resize(length, 0);
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod h264_tests;

#[cfg(test)]
mod adaptive_tests;

#[cfg(test)]
mod negotiated_tests;

#[cfg(test)]
mod bounded_tests;

#[cfg(test)]
mod pipeline_tests;
