//! Explicit v13 endpoint, no downgrade to legacy or H.264.
use super::*;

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
    Box::pin(serve_media(
        endpoint,
        approved,
        SessionProfile::Desktop(config, ViewProtocol::Bounded),
        source,
        &mut TokioWait,
        false,
        Some(binding),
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
        Some(binding),
    ))
    .await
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
        mode.bound_display && mode.protocol == ViewProtocol::Bounded,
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
