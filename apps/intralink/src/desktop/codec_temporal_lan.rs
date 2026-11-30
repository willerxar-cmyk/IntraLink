//! Comparative generated sequences on real bound QUIC: v13 Compact/Tiles/JPEG,
//! v14 JPEG. Exact per-record ordered fixture checks and local timings.
use super::*;
use intralink_core::{
    adaptive::is_keyframe,
    desktop::{MAX_FRAME_BYTES, Record},
};
use intralink_transport::desktop::{
    BoundHostPolicy, HostMediaTelemetry, Stats, serve_bound_view_observed,
};
#[path = "codec_temporal_fixture.rs"]
mod fixture;
use fixture::{MODES, N, Plan, PlanCard, WORKLOADS, pixel_digest};

const CARD_LIMIT: u64 = 128 * 1024;
const CASES: usize = 24;

#[derive(Serialize, Deserialize)]
struct CodecCard {
    version: u8,
    role: Role,
    identities: [String; 2],
    address: Ipv4Addr,
    port: u16,
    precise: bool,
    plans: Vec<PlanCard>,
}

fn validate_card(
    settings: &Settings,
    local: [EndpointId; 2],
    peer: &CodecCard,
) -> Result<[EndpointId; 2]> {
    let ids = [
        peer.identities[0].parse::<EndpointId>()?,
        peer.identities[1].parse::<EndpointId>()?,
    ];
    ensure!(
        peer.version == 1
            && peer.role != settings.role
            && peer.address == settings.remote
            && peer.port == settings.port
            && peer.precise == settings.precise
            && ids[0] != ids[1]
            && !ids.iter().any(|id| local.contains(id))
            && ids
                .iter()
                .zip(&peer.identities)
                .all(|(id, s)| id.to_string() == *s),
        "Invalid codec comparison peer card"
    );
    if peer.role == Role::Host {
        ensure!(
            peer.plans.len() == WORKLOADS.len() * MODES.len(),
            "Missing peer plans"
        );
        for (i, workload) in WORKLOADS.into_iter().enumerate() {
            for (j, mode) in MODES.into_iter().enumerate() {
                peer.plans[i * MODES.len() + j].validate(workload, mode)?;
            }
        }
    } else {
        ensure!(peer.plans.is_empty(), "Viewer must not supply plans");
    }
    Ok(ids)
}

fn publish(settings: &Settings, card: &CodecCard) -> Result<()> {
    let data = serde_json::to_vec(card)?;
    ensure!(
        data.len() as u64 <= CARD_LIMIT,
        "Local comparison card too large"
    );
    let temp = settings.directory.join("ready.tmp");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    file.write_all(&data)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, settings.directory.join("ready.json"))?;
    println!(
        "CODEC_LAN_READY role={:?} bytes={} plans={}",
        card.role,
        data.len(),
        card.plans.len()
    );
    Ok(())
}

async fn peer_card(settings: &Settings) -> Result<CodecCard> {
    timeout(Duration::from_secs(90), async {
        loop {
            match fs::File::open(settings.directory.join("peer.json")) {
                Ok(file) => {
                    let mut bytes = Vec::new();
                    file.take(CARD_LIMIT + 1).read_to_end(&mut bytes)?;
                    ensure!(bytes.len() as u64 <= CARD_LIMIT, "Peer card exceeds bound");
                    return Ok::<CodecCard, anyhow::Error>(serde_json::from_slice(&bytes)?);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    tokio::time::sleep(Duration::from_millis(100)).await
                }
                Err(e) => return Err(e.into()),
            }
        }
    })
    .await
    .context("Missing independently verified codec card")?
}

#[derive(Clone, Copy)]
struct Trial {
    workload: usize,
    mode: usize,
    parallel: bool,
    trial: usize,
    scope: &'static str,
}

impl Trial {
    fn plan(self) -> usize {
        self.workload * MODES.len() + self.mode
    }
    fn config(self, base: VideoConfig) -> VideoConfig {
        base.with_mode(MODES[self.mode])
    }
    fn label(self) -> String {
        format!(
            "workload={:?} mode={:?} protocol={} trial={} scope={}",
            WORKLOADS[self.workload],
            MODES[self.mode],
            if self.parallel { "v14" } else { "v13" },
            self.trial,
            self.scope
        )
    }
}

fn trials(scope: &'static str) -> Vec<Trial> {
    let choices = [(0, false), (1, false), (2, false), (0, true)];
    let mut out = Vec::with_capacity(CASES);
    for workload in 0..WORKLOADS.len() {
        for repetition in 0..2 {
            for i in 0..choices.len() {
                let (mode, parallel) = choices[if repetition == 0 {
                    i
                } else {
                    choices.len() - 1 - i
                }];
                out.push(Trial {
                    workload,
                    mode,
                    parallel,
                    trial: repetition * choices.len() + i + 1,
                    scope,
                });
            }
        }
    }
    out
}

fn record_count(stats: &Stats) -> usize {
    stats.frames + stats.repeats + stats.no_updates
}

fn verify_stats(stats: &Stats, plan: &PlanCard) -> Result<()> {
    let [jpeg, tiles, lossless, repeats] = plan.counts();
    ensure!(
        record_count(stats) == N
            && stats.frames == jpeg + tiles + lossless
            && stats.repeats == repeats
            && stats.no_updates == 0
            && stats.media_bytes == plan.bytes(),
        "Codec plan accounting mismatch"
    );
    Ok(())
}

async fn send_case(
    endpoint: &iroh::Endpoint,
    peer: EndpointId,
    config: VideoConfig,
    trial: Trial,
    plan: &Plan,
    precise: bool,
) -> Result<()> {
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let mut resources = Resources::new()?;
    let started = Instant::now();
    let producer = async {
        for &slot in &plan.card.order {
            let request = requests
                .recv()
                .await
                .context("Missing generated capture demand")?;
            ensure!(
                request.desktop_config == Some(config),
                "Codec profile changed"
            );
            let mut data = request.buffer;
            data.clear();
            data.extend_from_slice(&plan.payloads[usize::from(slot)]);
            let capture = if data.is_empty() {
                Capture::Repeat(data)
            } else {
                Capture::AdaptiveFrame {
                    height: config.height() as u16,
                    data,
                }
            };
            ensure!(
                request.reply.send(Ok(capture)).is_ok(),
                "Generated capture canceled"
            );
        }
        let end = requests.recv().await.context("Missing End demand")?;
        ensure!(
            end.reply.send(Ok(Capture::End)).is_ok(),
            "Generated End canceled"
        );
        Ok::<(), anyhow::Error>(())
    };
    let policy = BoundHostPolicy {
        binding: binding(endpoint.id(), config)?,
        parallel: trial.parallel,
        limit: LocalCreditLimit::MAX,
        adaptive: false,
    };
    let serve = async {
        if precise {
            #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
            {
                use intralink_transport::desktop::serve_bound_view_observed_with_waiter;
                let mut timer = crate::desktop::precise_pacing::DeadlineTimer::start().await?;
                let result = serve_bound_view_observed_with_waiter(
                    endpoint, peer, config, source, policy, &mut timer,
                )
                .await;
                let closed = timer.close();
                let result = result?;
                closed?;
                Ok(result)
            }
            #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
            anyhow::bail!("Native precise host unavailable")
        } else {
            serve_bound_view_observed(endpoint, peer, config, source, policy).await
        }
    };
    let ((stats, report), ()) = timeout(Duration::from_secs(85), async {
        tokio::try_join!(serve, producer)
    })
    .await??;
    let elapsed = started.elapsed();
    verify_stats(&stats, &plan.card)?;
    verify_report(&report, record_count(&stats))?;
    let cpu = resources.read()?.saturating_sub(resources.start_cpu_ms);
    println!(
        "CODEC_LAN_HOST {} records={} frames={} repeats={} bytes={} wall_ms={} cpu_ms={cpu} sampled_rss_bytes={} ack_p95_us={} ack_p99_us={} rtt_p50_us={} peak_records={} peak_payload_bytes={} lost_packets_delta={} sent_packets_delta={}",
        trial.label(),
        record_count(&stats),
        stats.frames,
        stats.repeats,
        stats.media_bytes,
        elapsed.as_millis(),
        resources.peak_rss_bytes,
        report.issue_to_ack_read.p95_us,
        report.issue_to_ack_read.p99_us,
        report.quic_rtt.p50_us,
        report.peak_outstanding_records,
        report.peak_outstanding_payload_bytes,
        report.quic_lost_packets_delta,
        report.quic_sent_packets_delta
    );
    Ok(())
}

fn verify_report(report: &HostMediaTelemetry, records: usize) -> Result<()> {
    ensure!(
        report.records == records
            && report.acknowledgments == records
            && report.issue_to_ack_read.count == records as u64
            && report.timing_anomalies == 0
            && report.peak_outstanding_records <= 8
            && report.adaptive.is_none(),
        "Invalid host observation accounting"
    );
    Ok(())
}

struct Receiver<'a> {
    plan: &'a PlanCard,
    config: VideoConfig,
    binding: DisplayBinding,
    decoder: Decoder,
    surface: PresentationSurface,
    held: Option<(Snapshot, [u32; 16])>,
    verified: Vec<Option<Vec<u8>>>,
    recycle: Vec<u8>,
    decode_times: Vec<u64>,
    completed: Vec<Instant>,
    changed: Vec<Instant>,
    digest: Option<u64>,
    frame_ready: bool,
    bad_control: bool,
}

impl<'a> Receiver<'a> {
    fn new(plan: &'a PlanCard, config: VideoConfig, binding: DisplayBinding) -> Self {
        Self {
            plan,
            config,
            binding,
            decoder: Decoder::default(),
            surface: PresentationSurface::default(),
            held: None,
            verified: (0..plan.entries.len()).map(|_| None).collect(),
            recycle: Vec::new(),
            decode_times: Vec::new(),
            completed: Vec::new(),
            changed: Vec::new(),
            digest: None,
            frame_ready: false,
            bad_control: false,
        }
    }

    fn frame(&mut self, frame: intralink_transport::desktop::VideoFrame) -> Result<()> {
        let index = self.completed.len();
        ensure!(
            !self.bad_control
                && !self.frame_ready
                && index < N
                && frame.sequence == index + 1
                && frame.config == self.config
                && frame.binding == Some(self.binding),
            "Unexpected ordered codec frame"
        );
        let entry = self.plan.at(index);
        ensure!(
            entry.0 == frame.payload.len()
                && frame.payload.first() == Some(&entry.3)
                && entry.0 <= MAX_FRAME_BYTES,
            "Codec payload extent/tag mismatch"
        );
        let slot = usize::from(self.plan.order[index]);
        if let Some(previous) = &self.verified[slot] {
            ensure!(
                *previous == frame.payload,
                "Repeated dictionary payload changed"
            );
        } else {
            ensure!(
                fingerprint(&frame.payload) == entry.1,
                "Codec payload fingerprint mismatch"
            );
            self.verified[slot] = Some(frame.payload.clone());
        }
        let start = Instant::now();
        let size = (self.config.width() as usize, self.config.height() as usize);
        let keyframe = is_keyframe(self.config.mode(), &frame.payload);
        let decode = |pixels: &mut Vec<u32>| {
            self.decoder
                .decode_into_protocol(self.config, &frame.payload, pixels, PROTOCOL)
        };
        if keyframe {
            self.surface.update_keyframe(frame.sequence, size, decode)?;
        } else {
            self.surface.update(frame.sequence, size, decode)?;
        }
        self.decode_times.push(micros(start.elapsed()));
        if let Some((previous, samples)) = self.held.take() {
            ensure!(sample(previous.pixels()) == samples, "Held surface mutated");
        }
        let current = self
            .surface
            .snapshot_after(index)
            .context("Missing changed surface")?;
        let digest = pixel_digest(current.pixels());
        ensure!(
            digest == entry.2,
            "Full decoded canvas fingerprint mismatch at {}",
            frame.sequence
        );
        self.digest = Some(digest);
        let samples = sample(current.pixels());
        self.held = Some((current, samples));
        self.recycle = frame.payload;
        self.frame_ready = true;
        self.changed.push(Instant::now());
        Ok(())
    }

    // The existing observer callback cannot return an error. Validate the
    // expected control order here and fail the diagnostic on mismatch (before
    // the next changed ACK or at End); wire legality stays in the real receiver.
    fn observe(&mut self, record: Record) -> ViewPriority {
        let index = self.completed.len();
        let valid = if index >= N {
            false
        } else {
            let entry = self.plan.at(index);
            match record {
                Record::Frame(length) => {
                    self.frame_ready && entry.0 == length && self.digest == Some(entry.2)
                }
                Record::Repeat => !self.frame_ready && entry.0 == 0 && self.digest == Some(entry.2),
                _ => false,
            }
        };
        self.bad_control |= !valid;
        self.frame_ready = false;
        if index < N {
            self.completed.push(Instant::now());
        }
        ViewPriority::Foreground
    }
}

async fn receive_case(
    endpoint: &iroh::Endpoint,
    peer: EndpointId,
    address: SocketAddr,
    config: VideoConfig,
    trial: Trial,
    plan: &PlanCard,
) -> Result<()> {
    let mut mode = ViewMode::new(config.mode(), PROTOCOL).with_display_binding();
    if trial.parallel {
        mode = mode.with_parallel_media();
    }
    let state = RefCell::new(Receiver::new(plan, config, binding(peer, config)?));
    let mut resources = Resources::new()?;
    let start = Instant::now();
    let stats = timeout(
        Duration::from_secs(85),
        view_with_observations(
            endpoint,
            peer,
            std::slice::from_ref(&address),
            mode,
            || std::mem::take(&mut state.borrow_mut().recycle),
            |frame| {
                ready(tokio::task::block_in_place(|| {
                    state.borrow_mut().frame(frame)
                }))
            },
            |record| state.borrow_mut().observe(record),
        ),
    )
    .await??;
    let elapsed = start.elapsed();
    let mut state = state.into_inner();
    verify_stats(&stats, plan)?;
    ensure!(
        !state.bad_control
            && !state.frame_ready
            && state.completed.len() == N
            && state.changed.len() == stats.frames,
        "Codec receive control/changed accounting mismatch"
    );
    let active = state
        .completed
        .last()
        .unwrap()
        .duration_since(state.completed[0]);
    let mut seconds = vec![0; active.as_secs() as usize];
    let mut changed_seconds = vec![0; seconds.len()];
    for when in &state.completed {
        if let Some(count) =
            seconds.get_mut(when.duration_since(state.completed[0]).as_secs() as usize)
        {
            *count += 1;
        }
    }
    for when in &state.changed {
        if let Some(count) = changed_seconds
            .get_mut(when.saturating_duration_since(state.completed[0]).as_secs() as usize)
        {
            *count += 1;
        }
    }
    let cpu = resources.read()?.saturating_sub(resources.start_cpu_ms);
    println!(
        "CODEC_LAN_VIEWER {} records={} frames={} repeats={} bytes={} wall_ms={} record_fps={:.3} changed_per_wall_second={:.3} active_record_fps={:.3} cpu_ms={cpu} sampled_rss_bytes={} decode_us={:?} complete_record_seconds={seconds:?} complete_changed_seconds={changed_seconds:?} full_canvas_fingerprints=true",
        trial.label(),
        record_count(&stats),
        stats.frames,
        stats.repeats,
        stats.media_bytes,
        elapsed.as_millis(),
        N as f64 / elapsed.as_secs_f64(),
        stats.frames as f64 / elapsed.as_secs_f64(),
        (N - 1) as f64 / active.as_secs_f64(),
        resources.peak_rss_bytes,
        percentiles(&mut state.decode_times)
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "explicit generated private LAN multi-codec comparison with out-of-band cards"]
async fn bound_temporal_codec_lan_comparison() -> Result<()> {
    let settings = Settings::read()?;
    ensure!(
        !settings.adaptive_comparison,
        "Separate codec comparison requires fixed windows"
    );
    let base = VideoConfig::new(1080, 60, 75, 60).unwrap();
    let host = settings.role == Role::Host;
    let mut plans = Vec::new();
    if host {
        for workload in WORKLOADS {
            for mode in MODES {
                plans.push(fixture::build(base.with_mode(mode), workload)?);
            }
        }
    }
    let keys = [SecretKey::generate(), SecretKey::generate()];
    let ids = keys.each_ref().map(SecretKey::public);
    let [single_key, parallel_key] = keys;
    let single = if host {
        bind_bound_view(single_key, settings.address(false, false)).await?
    } else {
        bind(single_key, SocketAddr::new(settings.local.into(), 0), false).await?
    };
    let parallel = if host {
        bind_parallel_bound_view(parallel_key, settings.address(false, true)).await?
    } else {
        bind(
            parallel_key,
            SocketAddr::new(settings.local.into(), 0),
            false,
        )
        .await?
    };
    let card = CodecCard {
        version: 1,
        role: settings.role,
        identities: ids.map(|id| id.to_string()),
        address: settings.local,
        port: settings.port,
        precise: settings.precise,
        plans: plans.iter().map(|p| p.card.clone()).collect(),
    };
    let result = async {
        publish(&settings, &card)?;
        let other = peer_card(&settings).await?;
        let other_ids = validate_card(&settings, ids, &other)?;
        for trial in trials("physical_lan") {
            let index = usize::from(trial.parallel);
            let endpoint = if trial.parallel { &parallel } else { &single };
            let config = trial.config(base);
            if host {
                send_case(
                    endpoint,
                    other_ids[index],
                    config,
                    trial,
                    &plans[trial.plan()],
                    settings.precise,
                )
                .await?;
            } else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                receive_case(
                    endpoint,
                    other_ids[index],
                    settings.address(true, trial.parallel),
                    config,
                    trial,
                    &other.plans[trial.plan()],
                )
                .await?;
            }
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    single.close().await;
    parallel.close().await;
    result?;
    println!(
        "CODEC_LAN_PASS role={:?} cases={CASES} records={} scope=generated_ordered_preencoded_not_native_kvm",
        settings.role,
        CASES * N
    );
    Ok(())
}

/// Same ordered plans and actual bound QUIC implementation, without physical
/// network qualification. Both roles share a process; CPU and RSS overlap.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "explicit Release generated codec comparison over authenticated loopback"]
async fn bound_temporal_codec_loopback_comparison() -> Result<()> {
    let base = VideoConfig::new(1080, 60, 75, 60).unwrap();
    println!("CODEC_LOOPBACK_SCOPE shared_process_cpu_rss=true no_physical_lan=true");
    let mut plans = Vec::new();
    for workload in WORKLOADS {
        for mode in MODES {
            plans.push(fixture::build(base.with_mode(mode), workload)?);
        }
    }
    let address: SocketAddr = "127.0.0.1:0".parse()?;
    let single_host = bind_bound_view(SecretKey::generate(), address).await?;
    let parallel_host = bind_parallel_bound_view(SecretKey::generate(), address).await?;
    let single_viewer = bind(SecretKey::generate(), address, false).await?;
    let parallel_viewer = bind(SecretKey::generate(), address, false).await?;
    let result = async {
        for trial in trials("loopback") {
            let (host, viewer) = if trial.parallel {
                (&parallel_host, &parallel_viewer)
            } else {
                (&single_host, &single_viewer)
            };
            let addr = host
                .bound_sockets()
                .into_iter()
                .find(SocketAddr::is_ipv4)
                .context("Missing loopback route")?;
            let config = trial.config(base);
            let plan = &plans[trial.plan()];
            tokio::try_join!(
                send_case(host, viewer.id(), config, trial, plan, false),
                receive_case(viewer, host.id(), addr, config, trial, &plan.card)
            )?;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    single_viewer.close().await;
    parallel_viewer.close().await;
    single_host.close().await;
    parallel_host.close().await;
    result?;
    println!("CODEC_LOOPBACK_PASS cases={CASES} records={}", CASES * N);
    Ok(())
}
