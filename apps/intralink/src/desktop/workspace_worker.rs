//! Ordered decode and transport worker shared by direct and online viewers.
use super::*;
use crate::{desktop::codec::Decoder, routing};
use intralink_core::adaptive::is_keyframe;
use intralink_transport::{
    desktop::{VideoFrame, view_bound_online, view_with_observations},
    online::RelayRoute,
};
use tokio::sync::mpsc;

// v14 only: retain the receipt fence until the actual decoder and bound
// presentation state accept the complete JPEG. Legacy paths retain their
// existing queue-acceptance receipt semantics.
struct DecodeJob {
    frame: VideoFrame,
    accepted: Option<oneshot::Sender<()>>,
}

/// Keep the viewer's foreground window cancellable during route
/// registration. No application stream is opened until this returns.
pub(super) async fn register_viewer(
    window: &mut Window,
    secret: iroh::SecretKey,
    native: Option<&RelayRoute>,
    guided: bool,
) -> Result<Option<Endpoint>> {
    if guided {
        let mut pending = vec![0x101923; overview::WIDTH * overview::HEIGHT];
        super::super::overview::text(
            &mut pending,
            (48, 120),
            "PREPARING SCREEN CONNECTION",
            3,
            45,
            0xeff5fa,
        );
        super::super::overview::text(
            &mut pending,
            (48, 180),
            "WAITING FOR THE APPROVED ROUTE",
            2,
            65,
            0xa8b9ca,
        );
        super::super::overview::text(
            &mut pending,
            (48, 220),
            "ESC OR CLOSE TO CANCEL",
            2,
            65,
            0x63ddc2,
        );
        window
            .update_with_buffer(&pending, overview::WIDTH, overview::HEIGHT)
            .map_err(|error| anyhow!("Workspace registration: {error}"))?;
    }
    let registration = async {
        if let Some(route) = native {
            route.bind(secret, Scopes::default()).await
        } else {
            bind_workspace_controller(secret).await
        }
    };
    tokio::pin!(registration);
    let endpoint = loop {
        tokio::select! {
            biased;
            result=&mut registration=>break result?,
            _=tokio::time::sleep(Duration::from_millis(33))=>{
                window.update();
                if !window.is_open() || window.is_key_down(Key::Escape) {return Ok(None);}
            }
        }
    };
    window.update();
    if !window.is_open() || window.is_key_down(Key::Escape) {
        endpoint.close().await;
        return Ok(None);
    }
    Ok(Some(endpoint))
}

// Each session has a bounded ordered queue and one independent decode worker.
// Only fully decoded pixels are shared with the foreground window; no delta is dropped.
pub(super) fn start(
    target: &Target,
    endpoint: Endpoint,
    priority: ViewPriority,
    relay: Option<RelayRoute>,
    explicit: Option<std::net::SocketAddr>,
) -> Session {
    let mode = target.mode;
    let identity = target.identity;
    let route = target.route.clone();
    let (stop, mut cancelled) = oneshot::channel();
    let surface = Arc::new(Mutex::new(PresentationSurface::default()));
    let decode_surface = surface.clone();
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    let binding = Arc::new(std::sync::OnceLock::new());
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    let decoded_binding = binding.clone();
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    let geometry_epoch = Arc::new(std::sync::atomic::AtomicU64::new(0));
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    let decoded_epoch = geometry_epoch.clone();
    let background = Arc::new(AtomicBool::new(priority == ViewPriority::Background));
    let feedback = background.clone();
    let counters = Arc::new(SessionCounters::default());
    let receive_counters = counters.clone();
    let decode_counters = counters.clone();
    let source_status = Arc::new(SourceStatus::default());
    let observed = source_status.clone();
    let started = Instant::now();
    let task = tokio::spawn(async move {
        ensure!(
            !mode.parallel_media || (relay.is_none() && explicit.is_none()),
            "Parallel media requires an explicit direct LAN route"
        );
        let candidates = if relay.is_some() {
            Vec::new()
        } else if let Some(address) = explicit {
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            tokio::select! {
                biased;
                _=&mut cancelled=>return Ok(None),
                result=super::super::tailnet::verify_peer(&endpoint, address)=>result?,
            }
            vec![address]
        } else {
            tokio::select! {
                biased;
                _=&mut cancelled=>return Ok(None),
                result=routing::resolve(route.as_ref().context("Direct screen route missing")?)=>result?,
            }
        };
        let (frames, mut pending) = mpsc::channel::<DecodeJob>(1);
        let (recycle, mut recycled) = mpsc::channel::<Vec<u8>>(2);
        let mut decoder_task = tokio::task::spawn_blocking(move || -> Result<()> {
            let mut decoder = Decoder::default();
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            let (mut previous_dimensions, mut epoch) = (None, 0u64);
            while let Some(DecodeJob {
                mut frame,
                accepted,
            }) = pending.blocking_recv()
            {
                if accepted.as_ref().is_some_and(oneshot::Sender::is_closed) {
                    break;
                }
                let mut surface = decode_surface
                    .lock()
                    .map_err(|_| anyhow!("Media surface lock poisoned"))?;
                let dimensions = (
                    frame.config.width() as usize,
                    frame.config.height() as usize,
                );
                // Suspend visual input before a new coordinate mapping is decoded.
                // Ordinary same-geometry frames do not disturb the active region.
                #[cfg(any(
                    all(target_os = "windows", feature = "input-preview"),
                    all(target_os = "linux", feature = "input-x11-preview")
                ))]
                if previous_dimensions != Some(dimensions) {
                    decoded_epoch.store(0, Ordering::Release);
                    epoch = epoch
                        .checked_add(1)
                        .context("Presentation geometry epoch exhausted")?;
                    previous_dimensions = Some(dimensions);
                }
                let decoding = Instant::now();
                let decode = |pixels: &mut Vec<u32>| {
                    decoder.decode_into_protocol(
                        frame.config,
                        &frame.payload,
                        pixels,
                        mode.protocol,
                    )
                };
                let result = if mode.protocol.is_adaptive()
                    && is_keyframe(frame.config.mode(), &frame.payload)
                {
                    surface.update_keyframe(frame.sequence, dimensions, decode)
                } else {
                    surface.update(frame.sequence, dimensions, decode)
                };
                #[cfg(any(
                    all(target_os = "windows", feature = "input-preview"),
                    all(target_os = "linux", feature = "input-x11-preview")
                ))]
                if result.is_err() {
                    decoded_epoch.store(0, Ordering::Release);
                }
                result?;
                #[cfg(any(
                    all(target_os = "windows", feature = "input-preview"),
                    all(target_os = "linux", feature = "input-x11-preview")
                ))]
                {
                    if mode.bound_display {
                        let valid = frame.binding.is_some_and(|metadata| {
                            *decoded_binding.get_or_init(|| metadata) == metadata
                        });
                        if !valid {
                            decoded_epoch.store(0, Ordering::Release);
                            anyhow::bail!("Missing or changed authenticated display binding");
                        }
                    }
                    // Publish under the surface lock so the presenter can
                    // read one coherent snapshot and its mapping generation.
                    decoded_epoch.store(epoch, Ordering::Release);
                }
                drop(surface);
                decode_counters.decoded(decoding.elapsed());
                frame.payload.clear();
                let _ = recycle.try_send(frame.payload);
                if let Some(accepted) = accepted
                    && accepted.send(()).is_err()
                {
                    // A canceled transport must not admit another decode job.
                    break;
                }
            }
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            decoded_epoch.store(0, Ordering::Release);
            Ok(())
        });
        let (result, worker_done) = {
            let take_buffer = || recycled.try_recv().unwrap_or_default();
            let display = move |frame: VideoFrame| {
                receive_counters.received(frame.payload.len());
                let frames = frames.clone();
                async move {
                    let (accepted, receipt) = if mode.parallel_media {
                        let (tx, rx) = oneshot::channel();
                        (Some(tx), Some(rx))
                    } else {
                        (None, None)
                    };
                    frames
                        .send(DecodeJob { frame, accepted })
                        .await
                        .map_err(|_| anyhow!("Workspace decoder stopped"))?;
                    if let Some(receipt) = receipt {
                        receipt.await.context("Parallel JPEG decode not accepted")?;
                    }
                    Ok(())
                }
            };
            let observe = move |record| {
                observed.observe(record);
                if feedback.load(Ordering::Relaxed) {
                    ViewPriority::Background
                } else {
                    ViewPriority::Foreground
                }
            };
            let network = async {
                match relay {
                    Some(relay) => {
                        view_bound_online(
                            &endpoint,
                            identity,
                            &relay,
                            mode,
                            take_buffer,
                            display,
                            observe,
                        )
                        .await
                    }
                    None => {
                        view_with_observations(
                            &endpoint,
                            identity,
                            &candidates,
                            mode,
                            take_buffer,
                            display,
                            observe,
                        )
                        .await
                    }
                }
            };
            tokio::pin!(network);
            tokio::select! {
                biased;
                _ = &mut cancelled => (Ok(None), false),
                result = &mut network => (result.map(Some), false),
                result = &mut decoder_task => {
                    let error = match result {
                        Ok(Err(error)) => error,
                        Err(error) => anyhow!("Decoder worker failed: {error}"),
                        Ok(Ok(())) => anyhow!("Decoder stopped before transport completed"),
                    };
                    (Err(error), true)
                }
            }
        }; // dropping network releases its sender and any in-progress operation
        // The viewer guard closes only its connection. The workspace owns
        // the shared endpoint; stopping this slot must never close it.
        if !worker_done {
            decoder_task
                .await
                .context("Workspace decoder join failed")??;
        }
        result
    });
    Session {
        stop: Some(stop),
        task,
        surface,
        #[cfg(any(
            all(target_os = "windows", feature = "input-preview"),
            all(target_os = "linux", feature = "input-x11-preview")
        ))]
        binding,
        #[cfg(any(
            all(target_os = "windows", feature = "input-preview"),
            all(target_os = "linux", feature = "input-x11-preview")
        ))]
        geometry_epoch,
        background,
        counters,
        source_status,
        sampler: RateSampler::new(Duration::ZERO, Counters::default()),
        started,
        last_presented_sequence: 0,
    }
}

#[cfg(test)]
#[path = "workspace_parallel_tests.rs"]
mod parallel_tests;
