//! Explicit v13/v14 bound endpoints, no downgrade to legacy or H.264.
use super::*;
use intralink_core::desktop::LocalCreditLimit;

#[derive(Clone, Copy)]
pub(super) struct BoundSession<'a> {
    pub binding: DisplayBinding,
    pub parallel: bool,
    pub limit: LocalCreditLimit,
    pub adaptive: bool,
    pub observation: Option<&'a std::sync::Mutex<Option<HostMediaTelemetry>>>,
}

impl BoundSession<'_> {
    pub(super) fn alpn(self) -> &'static [u8] {
        if self.parallel {
            PARALLEL_VIEW_ALPN
        } else {
            display_binding::VIEW_ALPN
        }
    }
}

/// Explicit direct-only endpoint; the old bound ALPN is not advertised.
pub async fn bind_parallel_bound_view(secret: SecretKey, address: SocketAddr) -> Result<Endpoint> {
    ensure!(
        parallel_media::allowed_address(address),
        "Parallel media requires private IPv4 or loopback"
    );
    bind_for_protocol(secret, address, Some(PARALLEL_VIEW_ALPN)).await
}

/// Only JPEG keyframes, under the existing bounded profile and display
/// approval. No routed entry point or downgrade is provided.
pub async fn serve_parallel_bound_view(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
) -> Result<Stats> {
    serve_parallel_bound_view_with_waiter(
        endpoint,
        approved,
        config,
        source,
        binding,
        LocalCreditLimit::MAX,
        &mut TokioWait,
    )
    .await
}

/// A stricter local cap only; no negotiation or extra authority.
pub async fn serve_parallel_bound_view_with_limit(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
    limit: LocalCreditLimit,
) -> Result<Stats> {
    serve_parallel_bound_view_with_waiter(
        endpoint,
        approved,
        config,
        source,
        binding,
        limit,
        &mut TokioWait,
    )
    .await
}

/// An explicitly selected local pacing policy, with the same v14 wire,
/// identity, credit ordering and approved timing bounds.
pub async fn serve_parallel_bound_view_with_waiter<W: PacerWait>(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
    limit: LocalCreditLimit,
    waiter: &mut W,
) -> Result<Stats> {
    require_parallel_host(endpoint, config)?;
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        waiter,
        false,
        Some(BoundSession {
            binding,
            parallel: true,
            limit,
            adaptive: false,
            observation: None,
        }),
    ))
    .await
}

fn require_parallel_host(endpoint: &Endpoint, config: VideoConfig) -> Result<()> {
    ensure!(
        config.mode() == CodecMode::Jpeg,
        "Parallel media requires JPEG"
    );
    let sockets = endpoint.bound_sockets();
    ensure!(
        !sockets.is_empty() && sockets.into_iter().all(parallel_media::allowed_address),
        "Parallel media requires private IPv4 or loopback"
    );
    Ok(())
}

/// Explicit local diagnostic configuration. The single-stream v13 mode keeps
/// its original eight-record window. No extra values are serialized.
#[derive(Clone, Copy)]
pub struct BoundHostPolicy {
    pub binding: DisplayBinding,
    pub parallel: bool,
    pub limit: LocalCreditLimit,
    pub adaptive: bool,
}

/// Return bounded host timing and path observations only after successful End.
pub async fn serve_bound_view_observed(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    policy: BoundHostPolicy,
) -> Result<(Stats, HostMediaTelemetry)> {
    serve_bound_view_observed_with_waiter(
        endpoint,
        approved,
        config,
        source,
        policy,
        &mut TokioWait,
    )
    .await
}

pub async fn serve_bound_view_observed_with_waiter<W: PacerWait>(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    policy: BoundHostPolicy,
    waiter: &mut W,
) -> Result<(Stats, HostMediaTelemetry)> {
    ensure!(
        !policy.adaptive || (policy.parallel && policy.limit.get() >= 2),
        "Adaptive media window requires parallel media and a maximum of at least two"
    );
    if policy.parallel {
        require_parallel_host(endpoint, config)?;
    } else {
        ensure!(
            policy.limit == LocalCreditLimit::MAX,
            "Observed v13 keeps original receipt window"
        );
    }
    let observation = std::sync::Mutex::new(None);
    let stats = Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        waiter,
        false,
        Some(BoundSession {
            binding: policy.binding,
            parallel: policy.parallel,
            limit: policy.limit,
            adaptive: policy.adaptive,
            observation: Some(&observation),
        }),
    ))
    .await?;
    let telemetry = observation
        .into_inner()
        .map_err(|_| anyhow::anyhow!("Host observation poisoned"))?
        .context("Missing completed host observation")?;
    Ok((stats, telemetry))
}

pub async fn bind_bound_view(secret: SecretKey, address: SocketAddr) -> Result<Endpoint> {
    bind_for_protocol(secret, address, Some(display_binding::VIEW_ALPN)).await
}

pub async fn serve_bound_view(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
) -> Result<Stats> {
    serve_bound_view_with_waiter(endpoint, approved, config, source, binding, &mut TokioWait).await
}

/// Local comparison/host pacing hook for the existing bound single stream.
pub async fn serve_bound_view_with_waiter<W: PacerWait>(
    endpoint: &Endpoint,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
    waiter: &mut W,
) -> Result<Stats> {
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        waiter,
        false,
        Some(BoundSession {
            binding,
            parallel: false,
            limit: LocalCreditLimit::MAX,
            adaptive: false,
            observation: None,
        }),
    ))
    .await
}

/// Only use an independently approved bound screen lane on a routed
/// connection. Pin and ALPN are checked again by the common host.
pub async fn serve_bound_connection(
    connection: crate::online::RoutedConnection,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
) -> Result<Stats> {
    Box::pin(serve_media_connection(
        connection.into_parts(),
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        &mut TokioWait,
        false,
        Some(BoundSession {
            binding,
            parallel: false,
            limit: LocalCreditLimit::MAX,
            adaptive: false,
            observation: None,
        }),
    ))
    .await
}

/// Generated-only WAN qualification hook. Identical bound v13 policy and
/// native direct admission, with local host telemetry retained after End.
#[cfg(feature = "lan-fixture")]
pub(crate) async fn serve_bound_connection_observed<W: PacerWait>(
    connection: crate::online::RoutedConnection,
    approved: EndpointId,
    config: VideoConfig,
    source: mpsc::Sender<CaptureRequest>,
    binding: DisplayBinding,
    waiter: &mut W,
) -> Result<(Stats, HostMediaTelemetry)> {
    let observation = std::sync::Mutex::new(None);
    let stats = Box::pin(serve_media_connection(
        connection.into_parts(),
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        waiter,
        false,
        Some(BoundSession {
            binding,
            parallel: false,
            limit: LocalCreditLimit::MAX,
            adaptive: false,
            observation: Some(&observation),
        }),
    ))
    .await?;
    let telemetry = observation
        .into_inner()
        .map_err(|_| anyhow::anyhow!("WAN fixture host observation poisoned"))?
        .context("Missing completed WAN fixture observation")?;
    Ok((stats, telemetry))
}

/// The explicit relay target never resolves a saved route or downgrades.
pub async fn view_bound_online<F, Fut, B, P>(
    endpoint: &Endpoint,
    expected: EndpointId,
    relay: &crate::online::RelayRoute,
    mode: ViewMode,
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
    ensure!(
        mode.bound_display && mode.protocol == ViewProtocol::Bounded && !mode.parallel_media,
        "Online video requires v13"
    );
    view_with_target(
        endpoint,
        expected,
        (relay.target(expected), relay.is_native()),
        mode,
        take_buffer,
        display,
        observe,
    )
    .await
}
