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
