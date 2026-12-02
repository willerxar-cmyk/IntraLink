//! Bounded, generated-data endurance qualification through the public codec APIs.
//! Timed codec work excludes generation, diagnostics and pixel verification.
use super::*;
use std::hint::black_box;

const LONG_FRAMES: usize = 1200;
const WINDOW: usize = 60;

#[derive(Clone, Copy, Debug)]
enum Workload {
    Ui,
    Mixed,
    DenseRuns,
    DensePalette,
    DenseVariedPalette,
    HighCardinality,
    Transition,
}

const WORKLOADS: [Workload; 7] = [
    Workload::Ui,
    Workload::Mixed,
    Workload::DenseRuns,
    Workload::DensePalette,
    Workload::DenseVariedPalette,
    Workload::HighCardinality,
    Workload::Transition,
];

impl Workload {
    fn scene(self, frame: usize) -> Scene {
        match self {
            Self::Ui => Scene::Ui,
            Self::Mixed => Scene::Mixed,
            Self::DenseRuns => Scene::DenseRuns,
            Self::DensePalette => Scene::DensePalette,
            Self::DenseVariedPalette => Scene::DenseVariedPalette,
            Self::HighCardinality => Scene::HighCardinality,
            Self::Transition => ISOLATED_SCENES[((frame - 1) / WINDOW) % ISOLATED_SCENES.len()],
        }
    }
}

// Use the previous tile's red channel, not a truncated frame counter.
// Each selected tile therefore changes even across repeated 8-bit wraps.
// Vary the dense two-color pattern over time as well as over tile ordinal.
fn generate_long(
    grid: Grid,
    prior: &[u8],
    current: &mut [u8],
    workload: Workload,
    frame: usize,
) -> usize {
    current.copy_from_slice(prior);
    let scene = workload.scene(frame);
    let count = scene.changed(grid);
    for ordinal in 0..count {
        let index = if count == grid.count {
            ordinal
        } else if ordinal == 0 {
            grid.count - 1
        } else {
            (frame * 17 + ordinal) % (grid.count - 1)
        };
        let tile = grid.tile(index);
        let first = (tile.y * grid.width + tile.x) * 3;
        let phase = prior[first].wrapping_add(1);
        let pattern = if matches!(scene, Scene::DenseVariedPalette) {
            ordinal ^ frame.wrapping_mul(0x9E37)
        } else {
            ordinal
        };
        paint(grid, current, tile, phase, scene, pattern);
    }
    count
}

#[derive(Debug, PartialEq, Eq)]
struct Deadlines {
    within: usize,
    longest_miss: usize,
    complete_windows: usize,
    all_on_time_windows: usize,
    worst_window: Duration,
}

fn deadlines(samples: &[Duration], limit: Duration) -> Deadlines {
    let mut result = Deadlines {
        within: 0,
        longest_miss: 0,
        complete_windows: 0,
        all_on_time_windows: 0,
        worst_window: Duration::ZERO,
    };
    let mut streak = 0;
    for &sample in samples {
        if sample <= limit {
            result.within += 1;
            streak = 0;
        } else {
            streak += 1;
            result.longest_miss = result.longest_miss.max(streak);
        }
    }
    for window in samples.chunks_exact(WINDOW) {
        result.complete_windows += 1;
        if window.iter().all(|&sample| sample <= limit) {
            result.all_on_time_windows += 1;
        }
        let total: Duration = window.iter().sum();
        result.worst_window = result.worst_window.max(total);
    }
    result
}

// Pair timings by their original frame position, never by sorted percentiles.
fn missed_codec_frames(
    encode: &[Duration],
    apply: &[Duration],
    limit: Duration,
) -> Vec<(usize, Duration, Duration)> {
    assert_eq!(encode.len(), apply.len());
    encode
        .iter()
        .copied()
        .zip(apply.iter().copied())
        .enumerate()
        .filter_map(|(i, (encode, apply))| {
            (encode + apply > limit).then_some((i + 1, encode, apply))
        })
        .collect()
}

#[test]
fn endurance_miss_pairs_preserve_exact_frame_and_deadline() {
    let limit = Duration::from_secs_f64(1.0 / 60.0);
    let half = limit / 2;
    let rest = limit - half;
    let ns = Duration::from_nanos(1);
    let encode = [half, half, limit + ns, Duration::ZERO, half];
    let apply = [rest, rest + ns, Duration::ZERO, limit, rest - ns];
    assert_eq!(
        missed_codec_frames(&encode, &apply, limit),
        vec![(2, half, rest + ns), (3, limit + ns, Duration::ZERO)]
    );
    assert!(missed_codec_frames(&[], &[], limit).is_empty());
}

fn print_phase(workload: Workload, label: &str, samples: &[Duration]) {
    assert!(!samples.is_empty());
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let percentile = |per_mille: usize| sorted[(per_mille * sorted.len()).div_ceil(1000) - 1];
    let total: Duration = samples.iter().sum();
    println!(
        "COMPACT_ENDURANCE_PHASE scene={workload:?} phase={label} samples={} total_ms={:.3} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} p999_ms={:.3} max_ms={:.3}",
        samples.len(),
        millis(total),
        millis(percentile(500)),
        millis(percentile(950)),
        millis(percentile(990)),
        millis(percentile(999)),
        millis(*sorted.last().unwrap()),
    );
}

#[path = "aligned_canvas_qualification.rs"]
mod aligned_canvas_qualification;
use aligned_canvas_qualification::AlignedCanvas;

#[derive(Clone, Copy, Debug)]
enum CanvasMode {
    Plain,
    CopyAligned,
    DirectAligned,
}

enum EnduranceCanvas {
    Plain(Vec<u32>),
    Aligned(AlignedCanvas),
}

impl EnduranceCanvas {
    fn decode_initial_keyframe(cfg: VideoConfig, data: &[u8], mode: CanvasMode) -> Self {
        match mode {
            CanvasMode::DirectAligned => {
                let mut canvas = None;
                aligned_canvas_qualification::apply_aligned_keyframe(cfg, data, &mut canvas)
                    .expect("generated keyframe must be valid");
                Self::Aligned(canvas.expect("validated keyframe initializes canvas"))
            }
            CanvasMode::Plain | CanvasMode::CopyAligned => {
                let mut pixels = Vec::with_capacity(Grid::new(cfg).pixels());
                apply_keyframe(cfg, data, &mut pixels).unwrap();
                if matches!(mode, CanvasMode::CopyAligned) {
                    Self::Aligned(
                        AlignedCanvas::try_from_pixels(&pixels).expect("bounded local canvas"),
                    )
                } else {
                    Self::Plain(pixels)
                }
            }
        }
    }

    fn as_slice(&self) -> &[u32] {
        match self {
            Self::Plain(pixels) => pixels,
            Self::Aligned(pixels) => pixels.as_slice(),
        }
    }

    fn as_mut_slice(&mut self) -> &mut [u32] {
        match self {
            Self::Plain(pixels) => pixels,
            Self::Aligned(pixels) => pixels.as_mut_slice(),
        }
    }

    fn capacity(&self) -> usize {
        match self {
            Self::Plain(pixels) => pixels.capacity(),
            Self::Aligned(pixels) => pixels.capacity(),
        }
    }

    fn check(&self) {
        if let Self::Aligned(canvas) = self {
            canvas.check();
        }
    }
}

fn run_long(workload: Workload, frames: usize, batch_size: usize) -> CorpusEvidence {
    run_long_with_canvas(workload, frames, batch_size, CanvasMode::Plain)
}

fn run_long_with_canvas(
    workload: Workload,
    frames: usize,
    batch_size: usize,
    mode: CanvasMode,
) -> CorpusEvidence {
    assert!((1..=LONG_FRAMES).contains(&frames));
    assert!((1..=PREPARED_BATCH).contains(&batch_size));
    let cfg = config();
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut batch = vec![previous.clone(); batch_size];
    let mut encoded = Vec::with_capacity(MAX_DELTA_BYTES);
    assert!(encode_keyframe(cfg, &previous, &mut encoded, MAX_DELTA_BYTES).unwrap());
    let mut canvas = EnduranceCanvas::decode_initial_keyframe(cfg, &encoded, mode);
    let aligned = !matches!(mode, CanvasMode::Plain);
    println!("COMPACT_ENDURANCE_INIT scene={workload:?} mode={mode:?}");
    exact_pixels(&previous, canvas.as_slice());
    canvas.check();
    println!(
        "COMPACT_ENDURANCE_ALLOCATION scene={workload:?} aligned={aligned} canvas_offset_mod64={} canvas_capacity_bytes={}",
        canvas.as_slice().as_ptr() as usize % 64,
        canvas.capacity() * std::mem::size_of::<u32>()
    );

    let mut source = Vec::with_capacity(frames);
    let mut encode = Vec::with_capacity(frames);
    let mut apply = Vec::with_capacity(frames);
    let mut codec = Vec::with_capacity(frames);
    let mut source_codec = Vec::with_capacity(frames);
    let mut compare = Vec::with_capacity(frames);
    let mut evidence = CorpusEvidence::new();
    let mut max_payload = 0;
    let mut total_changed = 0;
    let limit = Duration::from_secs_f64(1.0 / 60.0);
    let start = Instant::now();
    for offset in (0..frames).step_by(batch_size) {
        let n = batch_size.min(frames - offset);
        let mut changed = [0; PREPARED_BATCH];
        for (i, count) in changed[..n].iter_mut().enumerate() {
            let (earlier, later) = batch.split_at_mut(i);
            let prior = if i == 0 { &previous } else { &earlier[i - 1] };
            let clock = Instant::now();
            *count = generate_long(grid, prior, &mut later[0], workload, offset + i + 1);
            source.push(clock.elapsed());
        }
        for (i, current) in batch[..n].iter().enumerate() {
            let prior = if i == 0 { &previous } else { &batch[i - 1] };
            let clock = Instant::now();
            let result = encode_delta(
                cfg,
                black_box(prior),
                black_box(current),
                &mut encoded,
                MAX_DELTA_BYTES,
            );
            let encode_time = clock.elapsed();
            assert_eq!(result, Ok(Delta::Encoded));
            assert!(encoded.len() <= MAX_DELTA_BYTES);
            assert_eq!(
                usize::from(u16::from_be_bytes([encoded[1], encoded[2]])),
                changed[i]
            );
            total_changed += changed[i];
            max_payload = max_payload.max(encoded.len());

            let target = canvas.as_mut_slice();
            let clock = Instant::now();
            apply_delta(cfg, black_box(&encoded), black_box(target)).unwrap();
            let apply_time = clock.elapsed();
            encode.push(encode_time);
            apply.push(apply_time);
            codec.push(encode_time + apply_time);
            source_codec.push(source[offset + i] + encode_time + apply_time);

            let clock = Instant::now();
            exact_pixels(current, canvas.as_slice());
            compare.push(clock.elapsed());
            evidence.record(&encoded);
        }
        std::mem::swap(&mut previous, &mut batch[n - 1]);
        if (offset + n).is_multiple_of(240) {
            println!(
                "COMPACT_ENDURANCE_PROGRESS scene={workload:?} frames={} codec_on_time={} exact_pixels=true",
                offset + n,
                codec.iter().filter(|&&sample| sample <= limit).count()
            );
        }
    }
    let elapsed = start.elapsed();
    canvas.check();
    assert_eq!(evidence.frames, frames);
    let codec_time: Duration = codec.iter().sum();
    let source_codec_time: Duration = source_codec.iter().sum();
    let codec_deadlines = deadlines(&codec, limit);
    let source_deadlines = deadlines(&source_codec, limit);
    let buffer_capacity = previous.capacity()
        + batch.iter().map(Vec::capacity).sum::<usize>()
        + canvas.capacity() * std::mem::size_of::<u32>()
        + encoded.capacity();
    println!(
        "COMPACT_ENDURANCE scene={workload:?} frames={frames} batch={batch_size} checked_pixels={} changed_tiles={total_changed} payload_bytes={} max_payload={max_payload} fingerprint={:016x} buffer_capacity_bytes={buffer_capacity} codec_fps={:.3} source_codec_fps={:.3} wall_fps={:.3} wall_ms={:.3} codec_on_time={} source_codec_on_time={} longest_codec_miss={} complete_windows={} all_codec_on_time_windows={} worst_codec_window_ms={:.3} all_source_codec_on_time_windows={} worst_source_codec_window_ms={:.3} exact_pixels=true",
        (frames + 1) * grid.pixels(),
        evidence.payload_bytes,
        evidence.fingerprint,
        frames as f64 / codec_time.as_secs_f64(),
        frames as f64 / source_codec_time.as_secs_f64(),
        frames as f64 / elapsed.as_secs_f64(),
        millis(elapsed),
        codec_deadlines.within,
        source_deadlines.within,
        codec_deadlines.longest_miss,
        codec_deadlines.complete_windows,
        codec_deadlines.all_on_time_windows,
        millis(codec_deadlines.worst_window),
        source_deadlines.all_on_time_windows,
        millis(source_deadlines.worst_window),
    );
    // Report after all timed work. The exact same-frame phase pair is
    // retained in nanoseconds; independently sorted percentiles cannot
    // identify which phase contributed to a specific missed deadline.
    let misses = missed_codec_frames(&encode, &apply, limit);
    assert_eq!(misses.len(), frames - codec_deadlines.within);
    for (frame, encode, apply) in misses {
        println!(
            "COMPACT_ENDURANCE_MISS scene={workload:?} active_scene={:?} frame={frame} encode_ns={} apply_ns={} codec_ns={} source_ns={} compare_ns={} limit_ns={}",
            workload.scene(frame),
            encode.as_nanos(),
            apply.as_nanos(),
            (encode + apply).as_nanos(),
            source[frame - 1].as_nanos(),
            compare[frame - 1].as_nanos(),
            limit.as_nanos(),
        );
    }
    for (label, samples) in [
        ("source", &source),
        ("encode", &encode),
        ("apply", &apply),
        ("codec", &codec),
        ("source_codec", &source_codec),
        ("compare", &compare),
    ] {
        print_phase(workload, label, samples);
    }
    evidence
}

#[test]
fn endurance_deadline_windows_and_streaks_are_exact() {
    let limit = Duration::from_secs_f64(1.0 / 60.0);
    let miss = limit + Duration::from_nanos(1);
    let mut samples = vec![limit; 2 * WINDOW + 2];
    samples[WINDOW - 1..WINDOW + 2].fill(miss);
    samples[2 * WINDOW] = miss;
    let result = deadlines(&samples, limit);
    assert_eq!(result.within, samples.len() - 4);
    assert_eq!(result.longest_miss, 3);
    assert_eq!(result.complete_windows, 2);
    assert_eq!(result.all_on_time_windows, 0);
    assert_eq!(
        result.worst_window,
        limit * WINDOW as u32 + Duration::from_nanos(2)
    );
    assert_eq!(deadlines(&[limit; WINDOW], limit).all_on_time_windows, 1);
}

#[test]
fn endurance_generator_wraps_without_unchanged_selected_tiles() {
    let grid = Grid::new(config());
    let prior = vec![255; grid.pixels() * 3];
    let mut current = prior.clone();
    for frame in [255, 256, 257, 511, 512, 1200] {
        let count = generate_long(
            grid,
            &prior,
            &mut current,
            Workload::DenseVariedPalette,
            frame,
        );
        assert_eq!(count, grid.count);
        assert!(current.chunks_exact(3).all(|p| p[0] == 0));
    }
    // A temporal transition must use the same scene sequence at block boundaries.
    assert!(matches!(Workload::Transition.scene(60), Scene::Ui));
    assert!(matches!(Workload::Transition.scene(61), Scene::Mixed));
    assert!(matches!(Workload::Transition.scene(121), Scene::DenseRuns));
    assert!(matches!(
        Workload::Transition.scene(241),
        Scene::DenseVariedPalette
    ));
    assert!(matches!(Workload::Transition.scene(361), Scene::Ui));
}

#[test]
fn endurance_batched_and_single_frames_have_identical_evidence() {
    for workload in WORKLOADS {
        assert_eq!(
            run_long(workload, 5, 1),
            run_long(workload, 5, PREPARED_BATCH)
        );
    }
}

#[test]
#[ignore = "explicit generated local 1200-frame endurance per scene"]
fn compact_generated_endurance_release() {
    for workload in WORKLOADS {
        run_long(workload, LONG_FRAMES, PREPARED_BATCH);
    }
}

#[path = "generated_source_qualification.rs"]
mod generated_source_qualification;
