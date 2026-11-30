//! Explicit bilateral generated-JPEG LAN test. No real capture, input, vault,
//! discovery or relay. Exchange only ephemeral public identities and fixture
//! fingerprints through independently controlled scratch directories.
use super::*;
use iroh::EndpointId;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
};

const LAN_RECORDS: usize = 60;
const ADAPTIVE_RECORDS: usize = 180;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum Role {
    Host,
    Viewer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Reference {
    length: usize,
    fingerprint: u64,
    samples: [u32; 16],
}

#[derive(Debug, Serialize, Deserialize)]
struct Card {
    role: Role,
    identities: [String; 2],
    address: Ipv4Addr,
    port: u16,
    precise: bool,
    adaptive_comparison: bool,
    visual: Vec<Reference>,
    dense: Vec<Reference>,
}

struct Settings {
    role: Role,
    local: Ipv4Addr,
    remote: Ipv4Addr,
    port: u16,
    precise: bool,
    adaptive_comparison: bool,
    directory: PathBuf,
}

impl Settings {
    fn read() -> Result<Self> {
        let get = |name| std::env::var(name).with_context(|| format!("Missing {name}"));
        let role = match get("INTRALINK_LAN_ROLE")?.as_str() {
            "host" => Role::Host,
            "viewer" => Role::Viewer,
            _ => anyhow::bail!("Require explicit host or viewer role"),
        };
        let local: Ipv4Addr = get("INTRALINK_LAN_LOCAL")?.parse()?;
        let remote: Ipv4Addr = get("INTRALINK_LAN_REMOTE")?.parse()?;
        ensure!(
            local.is_private() && remote.is_private() && local != remote,
            "Require two distinct explicitly assigned private IPv4 addresses"
        );
        let port: u16 = get("INTRALINK_LAN_PORT")?.parse()?;
        ensure!(
            (1024..u16::MAX).contains(&port),
            "Require two nonprivileged UDP ports"
        );
        let precise = match get("INTRALINK_LAN_PRECISE")?.as_str() {
            "0" => false,
            "1" => true,
            _ => anyhow::bail!("Require explicit pacing selection 0 or 1"),
        };
        ensure!(
            !precise
                || role == Role::Viewer
                || cfg!(all(target_os = "windows", feature = "wgc-preview")),
            "Native precise host requires Windows wgc-preview"
        );
        let adaptive_comparison = match std::env::var("INTRALINK_LAN_ADAPTIVE_COMPARISON") {
            Ok(value) if value == "1" => true,
            Ok(value) if value == "0" => false,
            Err(std::env::VarError::NotPresent) => false,
            _ => anyhow::bail!("Invalid adaptive comparison selection"),
        };
        let directory = PathBuf::from(get("INTRALINK_LAN_DIR")?);
        ensure!(
            directory.is_absolute() && directory.is_dir(),
            "Require existing isolated absolute directory"
        );
        ensure!(
            !directory.join("ready.json").exists() && !directory.join("peer.json").exists(),
            "Fixture directory must be fresh"
        );
        Ok(Self {
            role,
            local,
            remote,
            port,
            precise,
            adaptive_comparison,
            directory,
        })
    }
    fn address(&self, remote: bool, parallel: bool) -> SocketAddr {
        SocketAddr::new(
            IpAddr::V4(if remote { self.remote } else { self.local }),
            self.port + u16::from(parallel),
        )
    }
}

// Noncryptographic fixture fingerprint; not an authentication mechanism.
// Pinned QUIC identities protect the wire; repeated frames are also compared
// byte-for-byte against the first verified instance of each fixture phase.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

fn reference(frames: &[Frame]) -> Vec<Reference> {
    frames
        .iter()
        .map(|frame| Reference {
            length: frame.payload.len(),
            fingerprint: fingerprint(&frame.payload),
            samples: frame.samples,
        })
        .collect()
}

fn publish_card(directory: &Path, card: &Card) -> Result<()> {
    let temporary = directory.join("ready.tmp");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)?;
    serde_json::to_writer(&mut file, card)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, directory.join("ready.json"))?;
    println!("BOUND_LAN_READY {}", serde_json::to_string(card)?);
    Ok(())
}

async fn await_peer(settings: &Settings, local: [EndpointId; 2]) -> Result<Card> {
    let peer = timeout(Duration::from_secs(90), async {
        loop {
            match fs::File::open(settings.directory.join("peer.json")) {
                Ok(file) => {
                    let mut bytes = Vec::new();
                    file.take(16385).read_to_end(&mut bytes)?;
                    ensure!(bytes.len() <= 16384, "Public fixture card too large");
                    return Ok::<Card, anyhow::Error>(serde_json::from_slice(&bytes)?);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(error) => return Err(error.into()),
            }
        }
    })
    .await
    .context("Pinned peer card not provided")??;
    validate_peer(settings, local, &peer)?;
    Ok(peer)
}

fn validate_peer(
    settings: &Settings,
    local: [EndpointId; 2],
    peer: &Card,
) -> Result<[EndpointId; 2]> {
    let ids = [
        peer.identities[0].parse::<EndpointId>()?,
        peer.identities[1].parse::<EndpointId>()?,
    ];
    ensure!(
        ids[0] != ids[1]
            && !local.contains(&ids[0])
            && !local.contains(&ids[1])
            && ids
                .iter()
                .zip(&peer.identities)
                .all(|(id, text)| id.to_string() == *text)
            && peer.role != settings.role
            && peer.address == settings.remote
            && peer.port == settings.port
            && peer.precise == settings.precise
            && peer.adaptive_comparison == settings.adaptive_comparison,
        "Peer card does not match independently selected fixture"
    );
    if peer.role == Role::Host {
        for refs in [&peer.visual, &peer.dense] {
            ensure!(refs.len() == FIXTURES && refs.iter().all(|r| (2..=intralink_core::desktop::MAX_FRAME_BYTES).contains(&r.length)),
                "Invalid generated fixture references");
        }
    } else {
        ensure!(
            peer.visual.is_empty() && peer.dense.is_empty(),
            "Viewer card contains references"
        );
    }
    Ok(ids)
}

fn binding(host: EndpointId, config: VideoConfig) -> Result<DisplayBinding> {
    DisplayBinding::new(
        *host.as_bytes(),
        1,
        Display {
            width: config.width() as u16,
            height: config.height() as u16,
            scale: 100,
            rotation: 0,
        },
    )
    .context("Generated LAN display binding")
}

#[path = "codec_bound_lan_cases.rs"]
mod case_plan;
use case_plan::{Case, cases};

fn print_result(
    role: &str,
    case: Case,
    stats: (usize, u64),
    elapsed: Duration,
    resource_usage: (u64, u64),
    timing: [u64; 4],
    seconds: &[usize],
) {
    let policy = case.policy;
    let (records, bytes) = stats;
    let (cpu_ms, rss) = resource_usage;
    println!(
        "BOUND_LAN_RESULT role={role} workload={} protocol={} pacing={} window={} trial={} records={records} bytes={bytes} wall_ms={} fps={:.3} mib_s={:.3} cpu_ms={cpu_ms} sampled_peak_rss_bytes={rss} local_timing_us={timing:?} complete_seconds={seconds:?} adaptive={}",
        if case.dense { "dense" } else { "visual" },
        if policy.parallel { "v14" } else { "v13" },
        if policy.precise { "precise" } else { "tokio" },
        policy.limit.get(),
        case.trial,
        elapsed.as_millis(),
        records as f64 / elapsed.as_secs_f64(),
        bytes as f64 / (1024.0 * 1024.0 * elapsed.as_secs_f64()),
        case.adaptive
    );
}

async fn host_case(
    endpoint: &iroh::Endpoint,
    peer: EndpointId,
    config: VideoConfig,
    case: Case,
    frames: &[Frame],
) -> Result<()> {
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let mut resources = Resources::new()?;
    let mut demand_intervals = Vec::with_capacity(case.records - 1);
    let mut previous: Option<Instant> = None;
    let start = Instant::now();
    let produce = async {
        for index in 0..case.records {
            let request = requests
                .recv()
                .await
                .context("Missing LAN capture demand")?;
            ensure!(
                request.desktop_config == Some(config),
                "LAN profile changed"
            );
            if let Some(last) = previous.replace(request.issued_at) {
                demand_intervals.push(micros(request.issued_at.duration_since(last)));
            }
            let mut data = request.buffer;
            data.clear();
            data.extend_from_slice(&frames[index % FIXTURES].payload);
            ensure!(
                request
                    .reply
                    .send(Ok(Capture::AdaptiveFrame { height: 1080, data }))
                    .is_ok(),
                "LAN capture canceled"
            );
            if index.is_multiple_of(16) {
                resources.read()?;
            }
        }
        let request = requests.recv().await.context("Missing LAN End demand")?;
        ensure!(
            request.reply.send(Ok(Capture::End)).is_ok(),
            "LAN End canceled"
        );
        Ok::<(), anyhow::Error>(())
    };
    let bound = binding(endpoint.id(), config)?;
    let policy = case.policy;
    let host_policy = intralink_transport::desktop::BoundHostPolicy {
        binding: bound,
        parallel: policy.parallel,
        limit: policy.limit,
        adaptive: case.adaptive,
    };
    let serve = async {
        if policy.precise {
            #[cfg(all(target_os = "windows", feature = "wgc-preview"))]
            {
                use intralink_transport::desktop::serve_bound_view_observed_with_waiter;
                let mut timer = crate::desktop::precise_pacing::DeadlineTimer::start().await?;
                let result = serve_bound_view_observed_with_waiter(
                    endpoint,
                    peer,
                    config,
                    source,
                    host_policy,
                    &mut timer,
                )
                .await;
                let closed = timer.close();
                let result = result?;
                closed?;
                Ok(result)
            }
            #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
            anyhow::bail!("Precise host unavailable");
        } else {
            intralink_transport::desktop::serve_bound_view_observed(
                endpoint,
                peer,
                config,
                source,
                host_policy,
            )
            .await
        }
    };
    let ((stats, telemetry), ()) = timeout(Duration::from_secs(85), async {
        tokio::try_join!(serve, produce)
    })
    .await??;
    ensure!(
        telemetry.records == case.records
            && telemetry.acknowledgments == case.records
            && telemetry.issue_to_ack_read.count == case.records as u64
            && telemetry.timing_anomalies == 0
            && telemetry.peak_outstanding_records <= policy.limit.get(),
        "LAN host observation mismatch"
    );
    if case.adaptive {
        let report = telemetry
            .adaptive
            .context("Missing adaptive policy report")?;
        ensure!(
            report.approved == policy.limit.get()
                && report.min_limit >= 2
                && report.max_limit <= report.approved
                && telemetry.peak_outstanding_payload_bytes <= report.byte_ceiling,
            "Adaptive LAN credit bounds changed"
        );
        println!(
            "BOUND_LAN_ADAPTIVE workload={} trial={} report={report:?}",
            if case.dense { "dense" } else { "visual" },
            case.trial
        );
    } else {
        ensure!(
            telemetry.adaptive.is_none(),
            "Fixed LAN case unexpectedly adapted"
        );
    }
    println!(
        "BOUND_LAN_HOST_TELEMETRY workload={} protocol={} pacing={} window={} trial={} records={} acks={} peak_records={} peak_payload_bytes={} capture_wait={:?} write={:?} issue_to_ack_read={:?} write_start_to_ack_read={:?} ack_queue={:?} credit_wait={:?} quic_rtt={:?} quic_sent_packets_delta={} quic_lost_packets_delta={} quic_sent_bytes_delta={} quic_lost_bytes_delta={} path_changes={} path_gaps={} counter_resets={} timing_anomalies={}",
        if case.dense { "dense" } else { "visual" },
        if policy.parallel { "v14" } else { "v13" },
        if policy.precise { "precise" } else { "tokio" },
        policy.limit.get(),
        case.trial,
        telemetry.records,
        telemetry.acknowledgments,
        telemetry.peak_outstanding_records,
        telemetry.peak_outstanding_payload_bytes,
        telemetry.capture_wait,
        telemetry.write,
        telemetry.issue_to_ack_read,
        telemetry.write_start_to_ack_read,
        telemetry.ack_queue,
        telemetry.credit_wait,
        telemetry.quic_rtt,
        telemetry.quic_sent_packets_delta,
        telemetry.quic_lost_packets_delta,
        telemetry.quic_sent_bytes_delta,
        telemetry.quic_lost_bytes_delta,
        telemetry.path_changes,
        telemetry.path_gaps,
        telemetry.counter_resets,
        telemetry.timing_anomalies
    );
    let elapsed = start.elapsed();
    let cpu = resources.read()?.saturating_sub(resources.start_cpu_ms);
    ensure!(
        stats.frames == case.records && stats.repeats == 0 && stats.no_updates == 0,
        "Incomplete LAN send"
    );
    ensure!(
        stats.media_bytes
            == (0..case.records)
                .map(|i| frames[i % FIXTURES].payload.len() as u64)
                .sum::<u64>(),
        "LAN sender byte count differs"
    );
    print_result(
        "host",
        case,
        (stats.frames, stats.media_bytes),
        elapsed,
        (cpu, resources.peak_rss_bytes),
        percentiles(&mut demand_intervals),
        &[],
    );
    Ok(())
}

async fn viewer_case(
    endpoint: &iroh::Endpoint,
    peer: EndpointId,
    address: SocketAddr,
    config: VideoConfig,
    case: Case,
    references: &[Reference],
) -> Result<()> {
    let expected_binding = binding(peer, config)?;
    let mut mode = ViewMode::new(CodecMode::Jpeg, PROTOCOL).with_display_binding();
    if case.policy.parallel {
        mode = mode.with_parallel_media();
    }
    let mut decoder = Decoder::default();
    let mut surface = PresentationSurface::default();
    let mut held: Option<Snapshot> = None;
    let mut verified: [Option<Vec<u8>>; FIXTURES] = std::array::from_fn(|_| None);
    let mut decode_times = Vec::with_capacity(case.records);
    let mut stage_times = [(); 6].map(|_| Vec::with_capacity(case.records));
    let mut split_records = 0usize;
    let mut completions = Vec::with_capacity(case.records);
    let mut resources = Resources::new()?;
    let mut bytes = 0u64;
    let recycle = RefCell::new(Vec::new());
    let start = Instant::now();
    let stats = timeout(
        Duration::from_secs(85),
        view_with_observations(
            endpoint,
            peer,
            std::slice::from_ref(&address),
            mode,
            || std::mem::take(&mut *recycle.borrow_mut()),
            |frame| {
                let result = (|| -> Result<()> {
                    let index = completions.len();
                    ensure!(
                        index < case.records
                            && frame.sequence == index + 1
                            && frame.config == config
                            && frame.binding == Some(expected_binding),
                        "Invalid LAN record metadata"
                    );
                    let phase = index % FIXTURES;
                    let expected = &references[phase];
                    ensure!(
                        frame.payload.len() == expected.length,
                        "LAN payload extent changed"
                    );
                    if let Some(previous) = &verified[phase] {
                        ensure!(
                            *previous == frame.payload,
                            "LAN repeated fixture bytes changed"
                        );
                    } else {
                        ensure!(
                            fingerprint(&frame.payload) == expected.fingerprint,
                            "LAN fixture fingerprint mismatch"
                        );
                        verified[phase] = Some(frame.payload.clone());
                    }
                    let decode = Instant::now();
                    tokio::task::block_in_place(|| {
                        surface.update_keyframe(
                            frame.sequence,
                            (config.width() as usize, config.height() as usize),
                            |pixels| {
                                let timing = decoder.decode_into_profiled(
                                    config,
                                    &frame.payload,
                                    pixels,
                                    PROTOCOL,
                                )?;
                                split_records += usize::from(timing.split);
                                for (series, sample) in stage_times.iter_mut().zip([
                                    timing.header_us,
                                    timing.inspect_us,
                                    timing.reconstruct_us,
                                    timing.scratch_us,
                                    timing.decode_us,
                                    timing.pack_us,
                                ]) {
                                    series.push(sample);
                                }
                                Ok::<(), anyhow::Error>(())
                            },
                        )
                    })?;
                    let done = Instant::now();
                    decode_times.push(micros(done.duration_since(decode)));
                    if let Some(previous) = held.take() {
                        ensure!(
                            previous.sequence() == index
                                && sample(previous.pixels())
                                    == references[(index - 1) % FIXTURES].samples,
                            "Previously held LAN surface mutated"
                        );
                    }
                    let current = surface
                        .snapshot_after(index)
                        .context("Missing LAN decoded surface")?;
                    ensure!(
                        sample(current.pixels()) == expected.samples,
                        "LAN decoded reference mismatch"
                    );
                    if case.dense {
                        host_calibration::verify_marker(config, current.pixels())?;
                    } else {
                        visual_fixture::verify_decoded(config, current.pixels())?;
                    }
                    held = Some(current);
                    bytes += frame.payload.len() as u64;
                    *recycle.borrow_mut() = frame.payload;
                    completions.push(done);
                    if index.is_multiple_of(16) {
                        resources.read()?;
                    }
                    Ok(())
                })();
                ready(result)
            },
            |_| ViewPriority::Foreground,
        ),
    )
    .await??;
    let elapsed = start.elapsed();
    let cpu = resources.read()?.saturating_sub(resources.start_cpu_ms);
    ensure!(
        stats.frames == case.records
            && stats.media_bytes == bytes
            && completions.len() == case.records
            && stats.repeats == 0
            && stats.no_updates == 0,
        "Incomplete LAN receive"
    );
    let active = completions.last().unwrap().duration_since(completions[0]);
    let mut seconds = vec![0; active.as_secs() as usize];
    for instant in &completions {
        if let Some(count) =
            seconds.get_mut(instant.duration_since(completions[0]).as_secs() as usize)
        {
            *count += 1;
        }
    }
    print_result(
        "viewer",
        case,
        (stats.frames, bytes),
        elapsed,
        (cpu, resources.peak_rss_bytes),
        percentiles(&mut decode_times),
        &seconds,
    );
    println!(
        "BOUND_LAN_DECODE_STAGES workload={} protocol={} window={} trial={} records={} split_records={} header_us={:?} inspect_us={:?} reconstruct_us={:?} scratch_us={:?} decode_us={:?} pack_us={:?}",
        if case.dense { "dense" } else { "visual" },
        if case.policy.parallel { "v14" } else { "v13" },
        case.policy.limit.get(),
        case.trial,
        completions.len(),
        split_records,
        percentiles(&mut stage_times[0]),
        percentiles(&mut stage_times[1]),
        percentiles(&mut stage_times[2]),
        percentiles(&mut stage_times[3]),
        percentiles(&mut stage_times[4]),
        percentiles(&mut stage_times[5])
    );
    println!(
        "BOUND_LAN_ACTIVE_FPS workload={} protocol={} window={} trial={} fps={:.3}",
        if case.dense { "dense" } else { "visual" },
        if case.policy.parallel { "v14" } else { "v13" },
        case.policy.limit.get(),
        case.trial,
        (case.records - 1) as f64 / active.as_secs_f64()
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires explicit paired private IPv4 test machines and out-of-band public fixture cards"]
async fn bound_jpeg_bilateral_lan_comparison() -> Result<()> {
    let settings = Settings::read()?;
    let config = VideoConfig::new(1080, 60, 75, 60).context("LAN generated profile")?;
    // Distinct ephemeral IDs isolate address/path caches across ALPNs.
    // Never let one listener's learned route target a different protocol.
    let secret = SecretKey::generate();
    let parallel_secret = SecretKey::generate();
    let identities = [secret.public(), parallel_secret.public()];
    let host = settings.role == Role::Host;
    let frames = if host {
        Some([fixtures(config, false)?, fixtures(config, true)?])
    } else {
        None
    };
    let single = if host {
        bind_bound_view(secret, settings.address(false, false)).await?
    } else {
        bind(secret, SocketAddr::new(settings.local.into(), 0), false).await?
    };
    let parallel = if host {
        bind_parallel_bound_view(parallel_secret, settings.address(false, true)).await?
    } else {
        bind(
            parallel_secret,
            SocketAddr::new(settings.local.into(), 0),
            false,
        )
        .await?
    };
    let card = Card {
        role: settings.role,
        identities: identities.map(|identity| identity.to_string()),
        address: settings.local,
        port: settings.port,
        precise: settings.precise,
        adaptive_comparison: settings.adaptive_comparison,
        visual: frames.as_ref().map_or_else(Vec::new, |f| reference(&f[0])),
        dense: frames.as_ref().map_or_else(Vec::new, |f| reference(&f[1])),
    };
    let result = async {
        publish_card(&settings.directory, &card)?;
        let peer = await_peer(&settings, identities).await?;
        let peer_ids = validate_peer(&settings, identities, &peer)?;
        for case in cases(settings.precise, settings.adaptive_comparison) {
            let index = usize::from(case.policy.parallel);
            let peer_id = peer_ids[index];
            let endpoint = if case.policy.parallel {
                &parallel
            } else {
                &single
            };
            if let Some(frames) = &frames {
                host_case(
                    endpoint,
                    peer_id,
                    config,
                    case,
                    &frames[usize::from(case.dense)],
                )
                .await?;
            } else {
                // The previous connection has finished before opening the next.
                tokio::time::sleep(Duration::from_millis(100)).await;
                viewer_case(
                    endpoint,
                    peer_id,
                    settings.address(true, case.policy.parallel),
                    config,
                    case,
                    if case.dense {
                        &peer.dense
                    } else {
                        &peer.visual
                    },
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
        "BOUND_LAN_PASS role={:?} cases={} records={} scope=generated_preencoded_jpeg_not_physical_kvm",
        settings.role,
        if settings.adaptive_comparison { 12 } else { 20 },
        if settings.adaptive_comparison {
            12 * ADAPTIVE_RECORDS
        } else {
            20 * LAN_RECORDS
        }
    );
    Ok(())
}

#[test]
fn lan_public_card_pins_distinct_protocol_identities_and_exact_route() -> Result<()> {
    let settings = Settings {
        role: Role::Host,
        local: Ipv4Addr::new(192, 168, 10, 1),
        remote: Ipv4Addr::new(192, 168, 10, 2),
        port: 45940,
        precise: false,
        adaptive_comparison: false,
        directory: PathBuf::new(),
    };
    let local = [
        SecretKey::generate().public(),
        SecretKey::generate().public(),
    ];
    let remote = [
        SecretKey::generate().public(),
        SecretKey::generate().public(),
    ];
    let mut peer = Card {
        role: Role::Viewer,
        identities: remote.map(|id| id.to_string()),
        address: settings.remote,
        port: settings.port,
        precise: settings.precise,
        adaptive_comparison: settings.adaptive_comparison,
        visual: Vec::new(),
        dense: Vec::new(),
    };
    assert_eq!(validate_peer(&settings, local, &peer)?, remote);
    peer.identities[1] = peer.identities[0].clone();
    assert!(validate_peer(&settings, local, &peer).is_err());
    peer.identities[1] = local[1].to_string();
    assert!(validate_peer(&settings, local, &peer).is_err());
    peer.identities[1] = remote[1].to_string();
    peer.port += 1;
    assert!(validate_peer(&settings, local, &peer).is_err());
    peer.port = settings.port;
    peer.address = settings.local;
    assert!(validate_peer(&settings, local, &peer).is_err());
    Ok(())
}

#[path = "codec_temporal_lan.rs"]
mod temporal_codec;
