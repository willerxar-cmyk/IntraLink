//! Versioned, generated-only multi-record fixture. The fixed negotiated profile
//! bounds sender retention, receiver reservation and all fragment queues.
use super::*;
use crate::stripe_window::{FrameKind, Insertion, Manifest, Window};
use tokio::{sync::mpsc, time::Instant as Clock};
pub(super) const COMPACT_LIMIT: usize = codec::ENCODED_LIMIT;

const WIDTH: usize = 4;
pub(super) const FRAGMENT: usize = MAX_FRAME_BYTES.div_ceil(64);
const SECONDARY_BUDGET: Duration = Duration::from_millis(750);
const EPOCH: u32 = 1;
pub(super) const MANIFEST_BYTES: usize = 17;
pub(super) const HEADER_BYTES: usize = 13;

#[derive(Default)]
pub(super) struct Metrics {
    pub recovery: repair::Recovery,
    pub peak_records: usize,
    pub peak_bytes: usize,
    pub repair_us: u64,
    pub logical_bytes: u64,
    pub codec_records: usize,
    pub primary_paths: path_metrics::Monitor,
    pub secondary_paths: path_metrics::Monitor,
    pub allocation: Option<adaptive::Allocation>,
    pub confidence: Option<adaptive::Confidence>,
    pub sliding: Option<sliding::Stats>,
}

fn batch_header(first: u32, count: usize, active: bool) -> [u8; 6] {
    let mut out = [0; 6];
    out[..4].copy_from_slice(&first.to_be_bytes());
    out[4] = count as u8;
    out[5] = u8::from(active);
    out
}

pub(super) fn parse_manifest(
    raw: [u8; MANIFEST_BYTES],
    sequence: u32,
    config: Config,
) -> Result<Manifest> {
    let length = u32::from_be_bytes(raw[8..12].try_into()?) as usize;
    let m = Manifest {
        sequence: sequence as usize,
        epoch: EPOCH,
        length,
        kind: codec::kind(config.mode.compact(), sequence as usize),
    };
    ensure!(
        (1..=config.bytes).contains(&length)
            && (config.mode.compact() || length == config.bytes)
            && raw == manifest_wire(m),
        "Invalid window manifest"
    );
    Ok(m)
}

pub(super) fn manifest_wire(m: Manifest) -> [u8; MANIFEST_BYTES] {
    let mut out = [0; MANIFEST_BYTES];
    out[..4].copy_from_slice(&(m.sequence as u32).to_be_bytes());
    out[4..8].copy_from_slice(&m.epoch.to_be_bytes());
    out[8..12].copy_from_slice(&(m.length as u32).to_be_bytes());
    if let FrameKind::Delta { base } = m.kind {
        out[12] = 1;
        out[13..].copy_from_slice(&(base as u32).to_be_bytes());
    }
    out
}

pub(super) fn mask(length: usize) -> u64 {
    u64::MAX >> (64 - length.div_ceil(FRAGMENT))
}

fn assignment(manifests: &[Manifest], selection: u64) -> u64 {
    manifests
        .iter()
        .map(|m| {
            (0..m.length.div_ceil(FRAGMENT))
                .filter(|&index| selection & (1u64 << index) != 0)
                .map(|index| extent(m.length, index).len() as u64)
                .sum::<u64>()
        })
        .sum()
}

pub(super) fn extent(length: usize, index: usize) -> std::ops::Range<usize> {
    let start = index * FRAGMENT;
    start..(start + FRAGMENT).min(length)
}

pub(super) fn fragment_header(sequence: u32, index: usize, length: usize) -> [u8; HEADER_BYTES] {
    let mut out = [0; HEADER_BYTES];
    out[..4].copy_from_slice(&sequence.to_be_bytes());
    out[4..8].copy_from_slice(&EPOCH.to_be_bytes());
    out[8] = index as u8;
    out[9..].copy_from_slice(&(length as u32).to_be_bytes());
    out
}

pub(super) fn request(sequence: u32, bitmap: u64) -> [u8; 16] {
    let mut out = [0; 16];
    out[..4].copy_from_slice(&sequence.to_be_bytes());
    out[4..8].copy_from_slice(&EPOCH.to_be_bytes());
    out[8..].copy_from_slice(&bitmap.to_be_bytes());
    out
}

pub(super) fn ack(sequence: u32) -> [u8; 8] {
    let mut out = [0; 8];
    out[..4].copy_from_slice(&sequence.to_be_bytes());
    out[4..].copy_from_slice(&EPOCH.to_be_bytes());
    out
}

fn retire<T>(lanes: &mut repair::Lanes<T>, monitor: &mut path_metrics::Monitor) {
    if lanes.secondary.take().is_some() {
        monitor.retire(&lanes.secondary_connection);
        lanes
            .secondary_connection
            .close(0u32.into(), b"window secondary retired");
    }
}

pub(super) async fn write_fragment(
    tx: &mut SendStream,
    sequence: u32,
    index: usize,
    payload: &[u8],
    fault: Fault,
) -> Result<()> {
    let data = &payload[extent(payload.len(), index)];
    let wire_sequence = if fault.wrong_record() {
        sequence + 1
    } else {
        sequence
    };
    tx.write_all(&fragment_header(wire_sequence, index, data.len()))
        .await?;
    if fault.corrupt() {
        let (last, prefix) = data.split_last().context("Empty window fragment")?;
        tx.write_all(prefix).await?;
        tx.write_all(&[last ^ 1]).await?;
    } else if fault.truncated() {
        tx.write_all(&data[..data.len() / 2]).await?;
        tx.finish()?;
        anyhow::bail!("Fixture truncated lane");
    } else {
        tx.write_all(data).await?;
    }
    Ok(())
}

// Later records are deliberately written first to exercise out-of-order
// completion. Each stream has a deterministic canonical fragment schedule.
async fn write_lane(
    tx: &mut SendStream,
    first: u32,
    records: &[Vec<u8>],
    selection: u64,
    fault: Fault,
) -> Result<()> {
    for (offset, payload) in records.iter().enumerate().rev() {
        for index in 0..payload.len().div_ceil(FRAGMENT) {
            if selection & (1u64 << index) != 0 {
                write_fragment(tx, first + offset as u32, index, payload, fault).await?;
            }
        }
    }
    Ok(())
}

struct Fragment {
    sequence: u32,
    index: usize,
    bytes: Vec<u8>,
}

// Only transport failure on the secondary may request repair. Complete
// invalid headers are terminal even if another lane could supply the data.
async fn read_fragment(
    rx: &mut RecvStream,
    sequence: u32,
    index: usize,
    length: usize,
    secondary: bool,
) -> Result<Option<Fragment>> {
    let mut raw = [0; HEADER_BYTES];
    if let Err(error) = rx.read_exact(&mut raw).await {
        if secondary {
            return Ok(None);
        }
        return Err(error.into());
    }
    let size = extent(length, index).len();
    ensure!(
        raw == fragment_header(sequence, index, size),
        "Invalid window fragment header"
    );
    let mut bytes = vec![0; size];
    if let Err(error) = rx.read_exact(&mut bytes).await {
        if secondary {
            return Ok(None);
        }
        return Err(error.into());
    }
    Ok(Some(Fragment {
        sequence,
        index,
        bytes,
    }))
}

async fn read_lane(
    rx: &mut RecvStream,
    manifests: &[Manifest],
    selection: u64,
    secondary: bool,
    tx: mpsc::Sender<Fragment>,
) -> Result<bool> {
    for manifest in manifests.iter().rev() {
        for index in 0..manifest.length.div_ceil(FRAGMENT) {
            if selection & (1u64 << index) != 0 {
                let Some(fragment) = read_fragment(
                    rx,
                    manifest.sequence as u32,
                    index,
                    manifest.length,
                    secondary,
                )
                .await?
                else {
                    return Ok(false);
                };
                tx.send(fragment).await.context("Window owner closed")?;
            }
        }
    }
    Ok(true)
}

async fn collect(
    window: &mut Window,
    mut rx: mpsc::Receiver<Fragment>,
    first: u32,
    missing: &mut [u64],
) -> Result<()> {
    while let Some(fragment) = rx.recv().await {
        ensure!(
            window.insert(
                fragment.sequence as usize,
                EPOCH,
                fragment.index,
                &fragment.bytes,
                Clock::now()
            )? == Insertion::Accepted,
            "Unexpected replay within window batch"
        );
        missing[(fragment.sequence - first) as usize] &= !(1u64 << fragment.index);
    }
    Ok(())
}

pub(super) async fn send(
    mut lanes: repair::Lanes<SendStream>,
    primary_connection: &Connection,
    config: Config,
    fault: Fault,
    acknowledged: &AtomicUsize,
) -> Result<Metrics> {
    let mut stats = Metrics {
        allocation: config.mode.adaptive().then(adaptive::Allocation::default),
        ..Metrics::default()
    };
    stats.primary_paths.sample(primary_connection);
    stats.secondary_paths.sample(&lanes.secondary_connection);
    let mut source = codec::Source::new(config.mode.compact());
    let mut policy = adaptive::Policy::default();
    let mut first = 1u32;
    while first <= u32::from(config.records) {
        let count = WIDTH.min((u32::from(config.records) - first + 1) as usize);
        let active = lanes.secondary.is_some();
        let mut records = Vec::with_capacity(count);
        let mut manifests = Vec::with_capacity(count);
        for offset in 0..count {
            let (manifest, payload) = source.encode(first + offset as u32, config.bytes)?;
            manifests.push(manifest);
            records.push(payload);
        }
        let payload_bytes: usize = manifests.iter().map(|m| m.length).sum();
        stats.peak_records = stats.peak_records.max(count);
        stats.peak_bytes = stats.peak_bytes.max(payload_bytes);
        stats.logical_bytes += payload_bytes as u64;
        let share = policy.share();
        let selection = if active { share.mask() } else { 0 };
        let secondary_bytes = assignment(&manifests, selection);
        if let Some(allocation) = &mut stats.allocation {
            allocation.record(active, share, payload_bytes as u64, secondary_bytes);
        }
        timeout(IO, async {
            let header = batch_header(first, count, active);
            lanes.control_tx.write_all(&header).await?;
            if config.mode.adaptive() {
                let tag = if active { share.tag() } else { 0 };
                #[cfg(test)]
                let tag = if first == 1 && fault == Fault::BadShare {
                    4
                } else {
                    tag
                };
                lanes.control_tx.write_all(&[tag]).await?;
            }
            for &manifest in &manifests {
                lanes.control_tx.write_all(&manifest_wire(manifest)).await?;
            }
            let mut admitted = [0; 6];
            lanes.control_rx.read_exact(&mut admitted).await?;
            ensure!(admitted == header, "Window admission mismatch");
            if config.mode.adaptive() {
                let mut echoed = [0; 1];
                lanes.control_rx.read_exact(&mut echoed).await?;
                ensure!(
                    echoed[0] == if active { share.tag() } else { 0 },
                    "Adaptive assignment confirmation mismatch"
                );
            }
            let primary_before = config
                .mode
                .adaptive()
                .then(|| adaptive::PathReading::selected(primary_connection))
                .flatten();
            let secondary_before = config
                .mode
                .adaptive()
                .then(|| adaptive::PathReading::selected(&lanes.secondary_connection))
                .flatten();
            if active
                && config.mode.window_cutover()
                && first + count as u32 > (u32::from(config.records) / 2).max(1)
            {
                retire(&mut lanes, &mut stats.secondary_paths);
            }
            let current_fault = if first == 1 { fault } else { Fault::None };
            #[cfg(test)]
            if active
                && first == 1
                && matches!(fault, Fault::PrimaryDuringRepair | Fault::RepeatedRepair)
            {
                retire(&mut lanes, &mut stats.secondary_paths);
            }
            if let Some(secondary) = lanes.secondary.as_mut() {
                let (primary, second) = tokio::join!(
                    async {
                        #[cfg(test)]
                        if fault == Fault::SlowPrimary {
                            tokio::time::sleep(Duration::from_millis(180)).await;
                        }
                        write_lane(
                            &mut lanes.primary,
                            first,
                            &records,
                            !selection,
                            current_fault,
                        )
                        .await
                    },
                    timeout(SECONDARY_BUDGET, async {
                        #[cfg(test)]
                        if current_fault == Fault::Delayed {
                            tokio::time::sleep(SECONDARY_BUDGET * 2).await;
                        }
                        #[cfg(test)]
                        if fault == Fault::SlowSecondary {
                            tokio::time::sleep(Duration::from_millis(180)).await;
                        }
                        write_lane(secondary, first, &records, selection, Fault::None).await
                    }),
                );
                primary?;
                if !matches!(second, Ok(Ok(()))) {
                    retire(&mut lanes, &mut stats.secondary_paths);
                }
            } else {
                write_lane(
                    &mut lanes.primary,
                    first,
                    &records,
                    !selection,
                    current_fault,
                )
                .await?;
                if !active {
                    stats.recovery.primary_only_records += count;
                }
            }

            // Requests are consumed once in manifest order, before any ACK.
            // Only indices initially assigned to the secondary are eligible.
            let mut bitmaps = [0u64; WIDTH];
            for (offset, bitmap) in bitmaps[..count].iter_mut().enumerate() {
                let mut raw = [0; 16];
                lanes.control_rx.read_exact(&mut raw).await?;
                *bitmap = u64::from_be_bytes(raw[8..].try_into()?);
                ensure!(
                    raw == request(first + offset as u32, *bitmap)
                        && (*bitmap == 0
                            || (active
                                && *bitmap & !(mask(manifests[offset].length) & selection) == 0)),
                    "Invalid window repair request"
                );
            }
            let scores = if config.mode.adaptive() {
                let mut raw = [0; 16];
                lanes.control_rx.read_exact(&mut raw).await?;
                let (primary_us, secondary_us) = adaptive::parse_timing(raw)?;
                if active && lanes.secondary.is_some() && bitmaps.iter().all(|&bits| bits == 0) {
                    let primary = primary_before
                        .zip(adaptive::PathReading::selected(primary_connection))
                        .and_then(|(start, end)| {
                            start.score(end, payload_bytes as u64 - secondary_bytes, primary_us)
                        });
                    let secondary = secondary_before
                        .zip(adaptive::PathReading::selected(&lanes.secondary_connection))
                        .and_then(|(start, end)| start.score(end, secondary_bytes, secondary_us));
                    primary.zip(secondary)
                } else {
                    None
                }
            } else {
                None
            };
            let repair_started = Instant::now();
            if bitmaps.iter().any(|&bits| bits != 0) {
                retire(&mut lanes, &mut stats.secondary_paths);
            }
            #[cfg(test)]
            if first == 1 && fault == Fault::PrimaryDuringRepair {
                primary_connection.close(9u32.into(), b"fixture window primary lost during repair");
            }
            lanes
                .control_tx
                .write_all(&[u8::from(lanes.secondary.is_some())])
                .await?;
            for (offset, &bits) in bitmaps[..count].iter().enumerate() {
                if bits != 0 {
                    stats.recovery.repaired_records += 1;
                }
                for index in 0..manifests[offset].length.div_ceil(FRAGMENT) {
                    if bits & (1u64 << index) != 0 {
                        write_fragment(
                            &mut lanes.primary,
                            first + offset as u32,
                            index,
                            &records[offset],
                            Fault::None,
                        )
                        .await?;
                        stats.recovery.repaired_bytes +=
                            extent(manifests[offset].length, index).len() as u64;
                    }
                }
            }
            if bitmaps.iter().any(|&bits| bits != 0) {
                stats.repair_us += repair_started.elapsed().as_micros() as u64;
            }
            for offset in 0..count {
                let mut raw = [0; 8];
                lanes.control_rx.read_exact(&mut raw).await?;
                ensure!(raw == ack(first + offset as u32), "Invalid window ACK");
                acknowledged.fetch_add(1, Ordering::Release);
                stats.codec_records += usize::from(config.mode.compact());
            }
            if config.mode.adaptive() && active && lanes.secondary.is_some() {
                policy.observe(scores);
            }
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Window sender batch deadline")??;
        stats.primary_paths.sample(primary_connection);
        stats.secondary_paths.sample(&lanes.secondary_connection);
        first += count as u32;
    }
    timeout(IO, async {
        lanes.primary.finish()?;
        if let Some(secondary) = lanes.secondary.as_mut() {
            secondary.finish()?;
        }
        lanes
            .control_tx
            .write_all(&batch_header(first, 0, lanes.secondary.is_some()))
            .await?;
        let mut raw = [0; 8];
        lanes.control_rx.read_exact(&mut raw).await?;
        ensure!(raw == ack(first), "Invalid window End ACK");
        lanes.control_rx.read_to_end(0).await?;
        lanes.control_tx.finish()?;
        ensure!(
            lanes.control_tx.stopped().await?.is_none(),
            "Window control reset"
        );
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Window sender End deadline")??;
    stats.primary_paths.sample(primary_connection);
    stats.secondary_paths.sample(&lanes.secondary_connection);
    if config.mode.adaptive() {
        stats.confidence = Some(policy.confidence());
    }
    Ok(stats)
}

pub(super) async fn receive(
    mut lanes: repair::Lanes<RecvStream>,
    primary_connection: &Connection,
    config: Config,
    #[cfg(test)] fault: Fault,
    published: &AtomicUsize,
) -> Result<Metrics> {
    let mut stats = Metrics {
        allocation: config.mode.adaptive().then(adaptive::Allocation::default),
        ..Metrics::default()
    };
    stats.primary_paths.sample(primary_connection);
    stats.secondary_paths.sample(&lanes.secondary_connection);
    let mut window = Window::new(WIDTH, WIDTH * config.bytes, FRAGMENT, IO)?;
    let mut sink = codec::Sink::new(config.mode.compact());
    let mut first = 1u32;
    while first <= u32::from(config.records) {
        let count = WIDTH.min((u32::from(config.records) - first + 1) as usize);
        let deadline = Clock::now() + IO;
        // The outer timer owns the entire admission/read/repair/ACK phase,
        // including silence, channel backpressure and cancellation.
        timeout(IO, async {
            let mut header = [0; 6];
            lanes.control_rx.read_exact(&mut header).await?;
            let active = header[5] == 1;
            ensure!(
                header == batch_header(first, count, active)
                    && (!active || lanes.secondary.is_some()),
                "Invalid window batch or retired lane"
            );
            if !active {
                retire(&mut lanes, &mut stats.secondary_paths);
                stats.recovery.primary_only_records += count;
            }
            let share = if config.mode.adaptive() {
                let mut tag = [0; 1];
                lanes.control_rx.read_exact(&mut tag).await?;
                if active {
                    adaptive::Share::parse(tag[0])?
                } else {
                    ensure!(tag[0] == 0, "Retired lane assignment");
                    adaptive::Share::Equal
                }
            } else {
                adaptive::Share::Equal
            };
            let selection = if active { share.mask() } else { 0 };
            let mut manifests = Vec::with_capacity(count);
            for offset in 0..count {
                let mut raw = [0; MANIFEST_BYTES];
                lanes.control_rx.read_exact(&mut raw).await?;
                let manifest = parse_manifest(raw, first + offset as u32, config)?;
                window.reserve(manifest, Clock::now())?;
                manifests.push(manifest);
            }
            stats.logical_bytes += window.reserved_bytes() as u64;
            if let Some(allocation) = &mut stats.allocation {
                allocation.record(
                    active,
                    share,
                    window.reserved_bytes() as u64,
                    assignment(&manifests, selection),
                );
            }
            stats.peak_records = stats.peak_records.max(window.outstanding());
            stats.peak_bytes = stats.peak_bytes.max(window.reserved_bytes());
            lanes.control_tx.write_all(&header).await?;
            if config.mode.adaptive() {
                let tag = if active { share.tag() } else { 0 };
                #[cfg(test)]
                let tag = if first == 1 && fault == Fault::BadShareEcho {
                    4
                } else {
                    tag
                };
                lanes.control_tx.write_all(&[tag]).await?;
            }

            let mut missing = [0; WIDTH];
            for (bits, manifest) in missing.iter_mut().zip(&manifests) {
                *bits = mask(manifest.length);
            }
            // Two queued fragments plus at most one scratch fragment per
            // reader; no per-lane record buffers or unbounded task spawning.
            let (tx, rx) = mpsc::channel(2);
            let primary_tx = tx.clone();
            let primary = async {
                let started = Instant::now();
                let result = read_lane(
                    &mut lanes.primary,
                    &manifests,
                    !selection,
                    false,
                    primary_tx,
                )
                .await?;
                Ok::<_, anyhow::Error>((result, started.elapsed()))
            };
            let secondary = async {
                let started = Instant::now();
                let result = if let Some(stream) = lanes.secondary.as_mut() {
                    match timeout(
                        SECONDARY_BUDGET,
                        read_lane(stream, &manifests, selection, true, tx),
                    )
                    .await
                    {
                        Ok(result) => result?,
                        Err(_) => false,
                    }
                } else {
                    drop(tx);
                    true
                };
                Ok::<_, anyhow::Error>((result, started.elapsed()))
            };
            let ((primary_ok, primary_time), (secondary_ok, secondary_time), ()) = tokio::try_join!(
                primary,
                secondary,
                collect(&mut window, rx, first, &mut missing)
            )?;
            ensure!(primary_ok, "Window primary incomplete");
            if !secondary_ok {
                retire(&mut lanes, &mut stats.secondary_paths);
            }

            let repair_started = Instant::now();
            for (offset, &bits) in missing[..count].iter().enumerate() {
                let seq = first + offset as u32;
                if bits != 0 {
                    ensure!(
                        active && bits & !selection == 0 && !secondary_ok,
                        "Unexpected missing primary or completed secondary"
                    );
                    ensure!(
                        window.request_repair(seq as usize, Clock::now())? == bits,
                        "Window missing bitmap mismatch"
                    );
                }
                #[cfg(test)]
                let bits = if first == 1 && offset == 0 && fault == Fault::BadRepairMask {
                    bits | 1
                } else {
                    bits
                };
                lanes.control_tx.write_all(&request(seq, bits)).await?;
                #[cfg(test)]
                if first == 1 && offset == 0 && fault == Fault::RepeatedRepair {
                    lanes.control_tx.write_all(&request(seq, bits)).await?;
                }
            }
            if config.mode.adaptive() {
                let report = adaptive::timing(primary_time, secondary_time);
                #[cfg(test)]
                let report = if first == 1 && fault == Fault::BadTiming {
                    [0; 16]
                } else {
                    report
                };
                lanes.control_tx.write_all(&report).await?;
            }
            let mut state = [0; 1];
            lanes.control_rx.read_exact(&mut state).await?;
            ensure!(
                state[0] <= 1 && (state[0] == 0 || lanes.secondary.is_some()),
                "Invalid window retirement state"
            );
            if state[0] == 0 {
                retire(&mut lanes, &mut stats.secondary_paths);
            }
            for (offset, &bits) in missing[..count].iter().enumerate() {
                let seq = first + offset as u32;
                if bits != 0 {
                    stats.recovery.repaired_records += 1;
                }
                for index in 0..manifests[offset].length.div_ceil(FRAGMENT) {
                    if bits & (1u64 << index) != 0 {
                        let fragment = read_fragment(
                            &mut lanes.primary,
                            seq,
                            index,
                            manifests[offset].length,
                            false,
                        )
                        .await?
                        .context("Missing primary repair")?;
                        ensure!(
                            window.insert(
                                seq as usize,
                                EPOCH,
                                index,
                                &fragment.bytes,
                                Clock::now()
                            )? == Insertion::Accepted,
                            "Unexpected repair replay"
                        );
                        stats.recovery.repaired_bytes += fragment.bytes.len() as u64;
                    }
                }
            }
            if missing[..count].iter().any(|&bits| bits != 0) {
                stats.repair_us += repair_started.elapsed().as_micros() as u64;
            }
            for &expected in &manifests {
                let seq = expected.sequence as u32;
                let committed = window
                    .commit_next(Clock::now(), |m, payload| {
                        ensure!(m == expected, "Unexpected commit manifest");
                        sink.apply(m, payload)
                    })?
                    .context("Incomplete window commit")?;
                ensure!(
                    committed.sequence == seq as usize,
                    "Window commit order mismatch"
                );
                ensure!(
                    Clock::now() < deadline,
                    "Window validation exceeded batch deadline"
                );
                published.fetch_add(1, Ordering::Release);
                #[cfg(test)]
                if seq == 1 && fault == Fault::LostAck {
                    primary_connection
                        .close(9u32.into(), b"fixture window primary lost before ACK");
                    anyhow::bail!("Fixture window intentionally lost ACK");
                }
                stats.codec_records += usize::from(config.mode.compact());
                lanes.control_tx.write_all(&ack(seq)).await?;
            }
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Window receiver batch deadline")??;
        stats.primary_paths.sample(primary_connection);
        stats.secondary_paths.sample(&lanes.secondary_connection);
        first += count as u32;
    }
    timeout(IO, async {
        let mut raw = [0; 6];
        lanes.control_rx.read_exact(&mut raw).await?;
        let active = raw[5] == 1;
        ensure!(
            raw == batch_header(first, 0, active) && (!active || lanes.secondary.is_some()),
            "Invalid window End"
        );
        if !active {
            retire(&mut lanes, &mut stats.secondary_paths);
        }
        lanes.primary.read_to_end(0).await?;
        if let Some(secondary) = lanes.secondary.as_mut() {
            secondary.read_to_end(0).await?;
        }
        window.finish((first - 1) as usize, Clock::now())?;
        lanes.control_tx.write_all(&ack(first)).await?;
        lanes.control_tx.finish()?;
        lanes.control_rx.read_to_end(0).await?;
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Window receiver End deadline")??;
    stats.primary_paths.sample(primary_connection);
    stats.secondary_paths.sample(&lanes.secondary_connection);
    Ok(stats)
}
