//! Explicit, generated JPEG-only v13/v14 comparison. No native capture,
//! real input, vault, or display authority. Identical decode-before-ACK
//! semantics isolate the wire variants; this is not an end-to-end KVM benchmark.
use super::{Decoder, Encoder};
use crate::desktop::{host_calibration, visual_fixture};
use anyhow::{Context, Result, ensure};
use image::{Rgba, RgbaImage};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, LocalCreditLimit, VideoConfig, ViewPriority},
    display_binding::DisplayBinding,
    display_geometry::Display,
    media::JPEG_TAG,
    presentation::{PresentationSurface, Snapshot},
};
use intralink_transport::{
    bind,
    desktop::{
        Capture, CaptureRequest, ViewMode, bind_bound_view, bind_parallel_bound_view,
        serve_bound_view, serve_parallel_bound_view_with_limit, view_with_observations,
    },
};
use iroh::SecretKey;
use std::{
    cell::RefCell,
    future::ready,
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::{sync::mpsc, time::timeout};

const RECORDS: usize = 180;
const FIXTURES: usize = 4;
const PROTOCOL: ViewProtocol = ViewProtocol::Bounded;

struct Frame {
    payload: Vec<u8>,
    samples: [u32; 16],
}

fn sample(pixels: &[u32]) -> [u32; 16] {
    std::array::from_fn(|i| pixels[(pixels.len() - 1) * i / 15])
}

fn fixtures(config: VideoConfig, dense: bool) -> Result<Vec<Frame>> {
    let (w, h) = (config.width(), config.height());
    let mut encoder = Encoder::new(config);
    let mut decoder = Decoder::default();
    let mut pixels = Vec::new();
    let mut result = Vec::new();
    let start = Instant::now();
    for phase in 0..FIXTURES {
        let image = if dense {
            let mut image = host_calibration::dense_fixture((w, h))?;
            // Distinct generated motion, preserving the central color marker.
            for (x, y, pixel) in image.enumerate_pixels_mut() {
                if x < w / 3 && y < h / 3 {
                    pixel[0] ^= (phase * 37) as u8;
                    pixel[1] ^= (phase * 19) as u8;
                }
            }
            image
        } else {
            let mut scene = vec![0; (w * h) as usize];
            visual_fixture::draw(&mut scene, w as usize, h as usize, phase * 91);
            RgbaImage::from_fn(w, h, |x, y| {
                let p = scene[(y * w + x) as usize];
                Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
            })
        };
        let Capture::Frame(payload) = encoder.encode(&image, Vec::new())? else {
            anyhow::bail!("Generated frame did not change");
        };
        ensure!(payload[0] == JPEG_TAG, "Expected production JPEG");
        ensure!(
            !result.iter().any(|old: &Frame| old.payload == payload),
            "Generated fixture repeated"
        );
        decoder.decode_into_protocol(config, &payload, &mut pixels, PROTOCOL)?;
        if dense {
            host_calibration::verify_marker(config, &pixels)?;
        } else {
            visual_fixture::verify_decoded(config, &pixels)?;
        }
        result.push(Frame {
            payload,
            samples: sample(&pixels),
        });
    }
    println!(
        "BOUND_JPEG_FIXTURE workload={} count={} bytes={:?} preencode_and_reference_ms={}",
        if dense { "dense" } else { "visual" },
        result.len(),
        result.iter().map(|f| f.payload.len()).collect::<Vec<_>>(),
        start.elapsed().as_millis()
    );
    Ok(result)
}

struct Resources {
    system: System,
    pid: Pid,
    start_cpu_ms: u64,
    peak_rss_bytes: u64,
    samples: usize,
}

impl Resources {
    fn new() -> Result<Self> {
        let mut value = Self {
            system: System::new()?,
            pid: sysinfo::get_current_pid().context("Current PID unavailable")?,
            start_cpu_ms: 0,
            peak_rss_bytes: 0,
            samples: 0,
        };
        value.start_cpu_ms = value.read()?;
        Ok(value)
    }

    fn read(&mut self) -> Result<u64> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[self.pid]),
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .without_tasks(),
        );
        let process = self
            .system
            .process(self.pid)
            .context("Current process unavailable")?;
        self.peak_rss_bytes = self.peak_rss_bytes.max(process.memory());
        self.samples += 1;
        Ok(process.accumulated_cpu_time())
    }
}

fn percentiles(samples: &mut [u64]) -> [u64; 4] {
    samples.sort_unstable();
    let n = samples.len();
    [
        samples[n.div_ceil(2) - 1],
        samples[(n * 95).div_ceil(100) - 1],
        samples[(n * 99).div_ceil(100) - 1],
        samples[n - 1],
    ]
}

fn micros(duration: Duration) -> u64 {
    duration.as_micros() as u64
}

#[derive(Clone, Copy)]
struct TrialPolicy {
    parallel: bool,
    precise: bool,
    limit: LocalCreditLimit,
}

impl TrialPolicy {
    fn new(parallel: bool, precise: bool, limit: u8) -> Self {
        Self {
            parallel,
            precise,
            limit: LocalCreditLimit::new(limit).unwrap(),
        }
    }
}

async fn run(
    config: VideoConfig,
    fixture: Arc<Vec<Frame>>,
    policy: TrialPolicy,
    workload: &str,
    trial: usize,
) -> Result<()> {
    let TrialPolicy {
        parallel,
        precise,
        limit,
    } = policy;
    let binding = DisplayBinding::new(
        *SecretKey::generate().public().as_bytes(),
        1,
        Display {
            width: config.width() as u16,
            height: config.height() as u16,
            scale: 100,
            rotation: 0,
        },
    )
    .context("Generated binding")?;
    let host = if parallel {
        bind_parallel_bound_view(SecretKey::generate(), "127.0.0.1:0".parse()?).await?
    } else {
        bind_bound_view(SecretKey::generate(), "127.0.0.1:0".parse()?).await?
    };
    let viewer = bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
    let address = host
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing generated IPv4 address")?;
    let mode = ViewMode::new(CodecMode::Jpeg, PROTOCOL).with_display_binding();
    let mode = if parallel {
        mode.with_parallel_media()
    } else {
        mode
    };
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let issues = Arc::new(Mutex::new(Vec::with_capacity(RECORDS)));
    let producer_issues = issues.clone();
    let completed = Arc::new(AtomicUsize::new(0));
    let producer_completed = completed.clone();
    let peak_pending = Arc::new(AtomicUsize::new(0));
    let producer_peak = peak_pending.clone();
    let producer_fixture = fixture.clone();
    let listener = host.clone();
    let approved = viewer.id();
    let protocol = if parallel { "v14" } else { "v13" };
    let mut resources = Resources::new()?;
    let started = Instant::now();
    let mut serving = tokio::spawn(async move {
        let produce = async {
            for index in 0..RECORDS {
                let request = requests.recv().await.context("Missing capture demand")?;
                ensure!(request.desktop_config == Some(config), "Profile changed");
                producer_issues.lock().unwrap().push(request.issued_at);
                producer_peak.fetch_max(
                    (index + 1).saturating_sub(producer_completed.load(Ordering::Acquire)),
                    Ordering::Relaxed,
                );
                let mut data = request.buffer;
                data.clear();
                data.extend_from_slice(&producer_fixture[index % FIXTURES].payload);
                ensure!(
                    request
                        .reply
                        .send(Ok(Capture::AdaptiveFrame {
                            height: config.height() as u16,
                            data,
                        }))
                        .is_ok(),
                    "Capture canceled"
                );
            }
            let request = requests.recv().await.context("Missing End demand")?;
            ensure!(request.reply.send(Ok(Capture::End)).is_ok(), "End canceled");
            Ok::<(), anyhow::Error>(())
        };
        let serve = async {
            if precise {
                #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
                {
                    use intralink_transport::desktop::{
                        serve_bound_view_with_waiter, serve_parallel_bound_view_with_waiter,
                    };
                    let mut timer = crate::desktop::precise_pacing::DeadlineTimer::start().await?;
                    let result = if parallel {
                        serve_parallel_bound_view_with_waiter(
                            &listener, approved, config, source, binding, limit, &mut timer,
                        )
                        .await
                    } else {
                        serve_bound_view_with_waiter(
                            &listener, approved, config, source, binding, &mut timer,
                        )
                        .await
                    };
                    let closed = timer.close();
                    let stats = result?;
                    closed?;
                    Ok(stats)
                }
                #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
                anyhow::bail!("Native precise comparison requires Windows wgc-preview");
            } else if parallel {
                serve_parallel_bound_view_with_limit(
                    &listener, approved, config, source, binding, limit,
                )
                .await
            } else {
                serve_bound_view(&listener, approved, config, source, binding).await
            }
        };
        let (stats, ()) = tokio::try_join!(serve, produce)?;
        Ok::<_, anyhow::Error>(stats)
    });
    let mut decoder = Decoder::default();
    let mut surface = PresentationSurface::default();
    let mut held: Option<Snapshot> = None;
    let mut received = Vec::with_capacity(RECORDS);
    let mut decoded = Vec::with_capacity(RECORDS);
    let mut decode_cost = Vec::with_capacity(RECORDS);
    let mut completions = Vec::with_capacity(RECORDS);
    let recycle = RefCell::new(Vec::new());
    let receiver = view_with_observations(
        &viewer,
        host.id(),
        std::slice::from_ref(&address),
        mode,
        || std::mem::take(&mut *recycle.borrow_mut()),
        |frame| {
            let result = (|| -> Result<()> {
                let index = decoded.len();
                ensure!(
                    index < RECORDS
                        && frame.sequence == index + 1
                        && frame.binding == Some(binding)
                        && frame.config == config,
                    "Unexpected frame order, binding or geometry"
                );
                let expected = &fixture[index % FIXTURES];
                ensure!(frame.payload == expected.payload, "JPEG payload mismatch");
                let issued = issues.lock().unwrap()[index];
                let arrival = Instant::now();
                received.push(micros(arrival.duration_since(issued)));
                // Both versions run the same complete-decode/surface fence.
                // Keep the prior immutable snapshot through the next update.
                tokio::task::block_in_place(|| {
                    surface.update_keyframe(
                        frame.sequence,
                        (config.width() as usize, config.height() as usize),
                        |pixels| {
                            decoder.decode_into_protocol(config, &frame.payload, pixels, PROTOCOL)
                        },
                    )
                })?;
                let finished = Instant::now();
                decode_cost.push(micros(finished.duration_since(arrival)));
                decoded.push(micros(finished.duration_since(issued)));
                completions.push(finished);
                if let Some(previous) = held.take() {
                    ensure!(
                        previous.sequence() == index
                            && sample(previous.pixels()) == fixture[(index - 1) % FIXTURES].samples,
                        "Held snapshot changed"
                    );
                }
                let current = surface
                    .snapshot_after(index)
                    .context("Missing decoded surface")?;
                ensure!(
                    sample(current.pixels()) == expected.samples,
                    "Decoded samples mismatch"
                );
                held = Some(current);
                *recycle.borrow_mut() = frame.payload;
                completed.store(index + 1, Ordering::Release);
                if index.is_multiple_of(16) {
                    resources.read()?;
                }
                Ok(())
            })();
            ready(result)
        },
        |_| ViewPriority::Foreground,
    );
    let result = timeout(Duration::from_secs(45), async {
        tokio::try_join!(async { (&mut serving).await? }, receiver)
    })
    .await;
    viewer.close().await;
    host.close().await;
    if !serving.is_finished() {
        serving.abort();
    }
    let (sent, received_stats) = result??;
    let elapsed = started.elapsed();
    ensure!(
        sent == received_stats
            && sent.frames == RECORDS
            && decoded.len() == RECORDS
            && sent.repeats == 0
            && sent.no_updates == 0,
        "Incomplete comparison"
    );
    let cpu_ms = resources.read()?.saturating_sub(resources.start_cpu_ms);
    let mut cadence: Vec<_> = completions
        .windows(2)
        .map(|pair| micros(pair[1].duration_since(pair[0])))
        .collect();
    let active = completions.last().unwrap().duration_since(completions[0]);
    let fps = (RECORDS - 1) as f64 / active.as_secs_f64();
    let mut per_second = vec![0usize; active.as_secs() as usize];
    for instant in &completions {
        let second = instant.duration_since(completions[0]).as_secs() as usize;
        if let Some(count) = per_second.get_mut(second) {
            *count += 1;
        }
    }
    let pending = peak_pending.load(Ordering::Relaxed);
    ensure!(
        pending <= limit.get(),
        "Observed source backlog exceeded local credit limit"
    );
    let pacing = if precise { "precise" } else { "tokio" };
    let window = limit.get();
    println!(
        "BOUND_JPEG_RESULT workload={workload} protocol={protocol} pacing={pacing} window={window} pending_peak={pending} trial={trial} records={} bytes={} fps={fps:.3} complete_seconds={:?} wall_ms={} process_cpu_ms={cpu_ms} sampled_peak_rss_bytes={} resource_samples={} issue_to_payload_us={:?} decode_surface_us={:?} issue_to_surface_us={:?} cadence_us={:?}",
        sent.frames,
        sent.media_bytes,
        per_second,
        elapsed.as_millis(),
        resources.peak_rss_bytes,
        resources.samples,
        percentiles(&mut received),
        percentiles(&mut decode_cost),
        percentiles(&mut decoded),
        percentiles(&mut cadence)
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "explicit generated 1080p JPEG v13/v14 performance comparison; run alone in Release"]
async fn bound_jpeg_v13_v14_comparison() -> Result<()> {
    let config = VideoConfig::new(1080, 60, 75, 30).context("Comparison profile")?;
    for (workload, dense) in [("visual", false), ("dense", true)] {
        let fixture = Arc::new(fixtures(config, dense)?);
        for (trial, parallel) in [false, true, true, false, false, true]
            .into_iter()
            .enumerate()
        {
            run(
                config,
                fixture.clone(),
                TrialPolicy::new(parallel, false, 8),
                workload,
                trial + 1,
            )
            .await?;
        }
    }
    println!(
        "BOUND_JPEG_COMPARISON_PASS scope=preencoded_generated_local_loopback_decode_surface_not_presentation"
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "explicit 1080p generated bound JPEG local timer/window comparison; run alone in Release"]
async fn bound_jpeg_local_policy_comparison() -> Result<()> {
    let config = VideoConfig::new(1080, 60, 75, 30).context("Comparison profile")?;
    #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
    let policies = [
        TrialPolicy::new(false, false, 8),
        TrialPolicy::new(true, false, 8),
        TrialPolicy::new(false, true, 8),
        TrialPolicy::new(true, true, 8),
        TrialPolicy::new(true, true, 2),
    ];
    #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
    let policies = [
        TrialPolicy::new(true, false, 8),
        TrialPolicy::new(true, false, 2),
    ];
    for (workload, dense) in [("visual", false), ("dense", true)] {
        let fixture = Arc::new(fixtures(config, dense)?);
        for repetition in 0..3 {
            for index in 0..policies.len() {
                let selected = if repetition == 1 {
                    policies.len() - 1 - index
                } else {
                    index
                };
                run(
                    config,
                    fixture.clone(),
                    policies[selected],
                    workload,
                    repetition * policies.len() + index + 1,
                )
                .await?;
            }
        }
    }
    println!(
        "BOUND_JPEG_LOCAL_POLICY_PASS scope=preencoded_generated_local_loopback_decode_surface_not_presentation"
    );
    Ok(())
}

#[path = "codec_bound_lan.rs"]
mod bilateral_lan;
