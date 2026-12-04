//! Direct approved screen transport policy. No consent or capture ownership.
use super::*;
use intralink_transport::desktop::{
    BoundHostPolicy, serve_bound_view_observed, serve_bound_view_with_waiter,
    serve_parallel_bound_view_with_limit, serve_view_with_protocol_and_waiter,
};

pub(super) async fn serve(
    endpoint: &iroh::Endpoint,
    peer: EndpointId,
    config: VideoConfig,
    protocol: ViewProtocol,
    source: mpsc::Sender<CaptureRequest>,
    screen: ScreenTransport,
) -> Result<Stats> {
    if screen.parallel {
        let binding = screen.binding.context("Missing parallel display binding")?;
        let policy = BoundHostPolicy {
            binding,
            parallel: true,
            limit: screen.window,
            adaptive: screen.adaptive,
        };
        if screen.precise {
            #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
            {
                use intralink_transport::desktop::{
                    serve_bound_view_observed_with_waiter, serve_parallel_bound_view_with_waiter,
                };
                let mut timer = super::super::super::precise_pacing::DeadlineTimer::start().await?;
                let result = if screen.adaptive {
                    serve_bound_view_observed_with_waiter(
                        endpoint, peer, config, source, policy, &mut timer,
                    )
                    .await
                    .map(|(stats, _)| stats)
                } else {
                    serve_parallel_bound_view_with_waiter(
                        endpoint,
                        peer,
                        config,
                        source,
                        binding,
                        screen.window,
                        &mut timer,
                    )
                    .await
                };
                let closed = timer.close();
                let stats = result?;
                closed?;
                Ok(stats)
            }
            #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
            anyhow::bail!("Precise pacing requires Windows wgc-preview");
        } else if screen.adaptive {
            serve_bound_view_observed(endpoint, peer, config, source, policy)
                .await
                .map(|(stats, _)| stats)
        } else {
            serve_parallel_bound_view_with_limit(
                endpoint,
                peer,
                config,
                source,
                binding,
                screen.window,
            )
            .await
        }
    } else {
        let mut waiter =
            crate::desktop::session_pacer::AdaptiveWaiter::start_enabled(screen.high_res_pacer)
                .await;
        let result = if let Some(binding) = screen.binding {
            serve_bound_view_with_waiter(endpoint, peer, config, source, binding, &mut waiter).await
        } else {
            serve_view_with_protocol_and_waiter(
                endpoint,
                peer,
                config,
                source,
                protocol,
                &mut waiter,
            )
            .await
        };
        let _ = waiter.close();
        result
    }
}
