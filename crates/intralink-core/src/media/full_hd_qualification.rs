//! Local generated Full HD qualification using the actual Compact frame API.
//! Not a capture, network, display, or real-time scheduling benchmark.
use super::*;
use crate::desktop::CodecMode;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
enum Scene {
    Ui,
    Mixed,
    DenseRuns,
    DensePalette,
    DenseVariedPalette,
    HighCardinality,
}

const SCENES: [Scene; 5] = [
    Scene::Ui,
    Scene::Mixed,
    Scene::DenseRuns,
    Scene::DensePalette,
    Scene::HighCardinality,
];

impl Scene {
    fn changed(self, grid: Grid) -> usize {
        match self {
            Self::Ui => 12,
            Self::Mixed => 240,
            Self::DenseRuns | Self::DensePalette | Self::DenseVariedPalette => grid.count,
            Self::HighCardinality => 96,
        }
    }

    fn color(self, phase: u8, ordinal: usize, pixel: usize) -> [u8; 3] {
        let kind = match self {
            Self::Ui => 0,
            Self::Mixed => ordinal % 4,
            Self::DenseRuns => 1,
            Self::DensePalette => 2,
            Self::DenseVariedPalette => 4,
            Self::HighCardinality => 3,
        };
        match kind {
            0 => [phase, 71, 149],
            1 => [phase, (pixel / 256) as u8 * 53, 149],
            2 => [phase, ((pixel + pixel / 32) % 2) as u8 * 211, 37],
            4 => {
                // Deterministic varied two-color pattern, independent of phase.
                let mut value = (ordinal as u32).wrapping_mul(0x9E37_79B9)
                    ^ (pixel as u32).wrapping_mul(0x85EB_CA6B);
                value ^= value >> 16;
                value = value.wrapping_mul(0x7FEB_352D);
                value ^= value >> 15;
                [phase, (value & 1) as u8 * 211, 37]
            }
            // Up to 1024 distinct colors in each full tile.
            _ => [phase, pixel as u8, (pixel >> 8) as u8],
        }
    }
}

fn config() -> VideoConfig {
    VideoConfig::new(1080, 60, 75, 120)
        .unwrap()
        .with_mode(CodecMode::Compact)
}

fn paint(grid: Grid, frame: &mut [u8], tile: Tile, phase: u8, scene: Scene, ordinal: usize) {
    for row in 0..tile.height {
        let start = ((tile.y + row) * grid.width + tile.x) * 3;
        let pixels = &mut frame[start..start + tile.width * 3];
        for (x, pixel) in pixels.chunks_exact_mut(3).enumerate() {
            pixel.copy_from_slice(&scene.color(phase, ordinal, row * tile.width + x));
        }
    }
}

fn generate(grid: Grid, prior: &[u8], frame: &mut [u8], scene: Scene, phase: u8) {
    frame.copy_from_slice(prior);
    let count = scene.changed(grid);
    for ordinal in 0..count {
        let index = if count == grid.count {
            ordinal
        } else if ordinal == 0 {
            grid.count - 1 // Always exercise the 24-pixel-high bottom edge.
        } else {
            (usize::from(phase) * 17 + ordinal) % (grid.count - 1)
        };
        paint(grid, frame, grid.tile(index), phase, scene, ordinal);
    }
}

fn exact_pixels(rgb: &[u8], canvas: &[u32]) {
    assert_eq!(rgb.len(), canvas.len() * 3);
    assert!(
        rgb.chunks_exact(3)
            .zip(canvas)
            .all(|(p, &actual)| actual == u32::from_be_bytes([0, p[0], p[1], p[2]])),
        "Full HD pixels differ from the generated source"
    );
}

#[derive(Default)]
struct Phases {
    source: Vec<Duration>,
    encode: Vec<Duration>,
    apply: Vec<Duration>,
    compare: Vec<Duration>,
    extra_validation: Vec<Duration>,
    wall: Vec<Duration>,
    payload_bytes: usize,
    max_payload: usize,
}

fn millis(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.0
}

fn summary(label: &str, samples: &[Duration]) {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let percentile = |p: usize| sorted[(p * sorted.len()).div_ceil(100) - 1];
    let total: Duration = samples.iter().sum();
    println!(
        "COMPACT_FHD_PHASE phase={label} samples={} total_ms={:.3} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3}",
        samples.len(),
        millis(total),
        millis(percentile(50)),
        millis(percentile(95)),
        millis(percentile(99)),
        millis(*sorted.last().unwrap()),
    );
}

fn run(scene: Scene, frames: usize) {
    assert!((1..=120).contains(&frames));
    let cfg = config();
    let grid = Grid::new(cfg);
    assert_eq!((grid.width, grid.height, grid.count), (1920, 1080, 2040));
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut encoded = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut canvas = Vec::with_capacity(grid.pixels());

    let start = Instant::now();
    assert!(encode_keyframe(cfg, &previous, &mut encoded, MAX_DELTA_BYTES).unwrap());
    let key_encode = start.elapsed();
    let key_bytes = encoded.len();
    let start = Instant::now();
    apply_keyframe(cfg, &encoded, &mut canvas).unwrap();
    let key_apply = start.elapsed();
    exact_pixels(&previous, &canvas);

    let mut phases = Phases::default();
    let start = Instant::now();
    for frame in 1..=frames {
        let wall = Instant::now();
        let clock = Instant::now();
        generate(grid, &previous, &mut current, scene, frame as u8);
        phases.source.push(clock.elapsed());

        let clock = Instant::now();
        assert_eq!(
            encode_delta(cfg, &previous, &current, &mut encoded, MAX_DELTA_BYTES),
            Ok(Delta::Encoded)
        );
        phases.encode.push(clock.elapsed());
        assert!(encoded.len() <= MAX_DELTA_BYTES);
        assert_eq!(
            usize::from(u16::from_be_bytes([encoded[1], encoded[2]])),
            scene.changed(grid)
        );
        phases.payload_bytes += encoded.len();
        phases.max_payload = phases.max_payload.max(encoded.len());

        // The public apply API includes validation, decoding and canvas writes.
        let clock = Instant::now();
        apply_delta(cfg, &encoded, &mut canvas).unwrap();
        phases.apply.push(clock.elapsed());

        let clock = Instant::now();
        exact_pixels(&current, &canvas);
        phases.compare.push(clock.elapsed());

        // Extra validation is measured separately after real apply/verification.
        // It is a warm-cache diagnostic, not another pipeline stage.
        let clock = Instant::now();
        walk(grid, true, TILE_TAG, &encoded, |_, _, _| {}).unwrap();
        phases.extra_validation.push(clock.elapsed());
        std::mem::swap(&mut previous, &mut current);
        phases.wall.push(wall.elapsed());
    }
    let elapsed = start.elapsed();
    let codec_time: Duration = phases.encode.iter().chain(&phases.apply).sum();
    let source_codec_time: Duration = codec_time + phases.source.iter().sum::<Duration>();
    let serial_fps = frames as f64 / source_codec_time.as_secs_f64();
    let observed_fps = frames as f64 / elapsed.as_secs_f64();
    println!(
        "COMPACT_FHD scene={scene:?} frames={frames} changed_tiles_per_frame={} checked_pixels={} payload_bytes={} max_payload={} keyframe_bytes={key_bytes} key_encode_ms={:.3} key_apply_ms={:.3} serial_source_codec_fps={serial_fps:.3} observed_loop_fps={observed_fps:.3} exact_pixels=true",
        scene.changed(grid),
        (frames + 1) * grid.pixels(),
        phases.payload_bytes,
        phases.max_payload,
        millis(key_encode),
        millis(key_apply),
    );
    for (name, samples) in [
        ("source", &phases.source),
        ("encode", &phases.encode),
        ("apply_including_validation", &phases.apply),
        ("compare", &phases.compare),
        ("extra_validation_warm_cache", &phases.extra_validation),
        ("wall_including_all_diagnostics", &phases.wall),
    ] {
        summary(name, samples);
    }
}

#[test]
fn compact_full_hd_generated_scenes_are_exact() {
    for scene in SCENES {
        run(scene, 2);
    }
}

#[test]
fn compact_full_hd_high_cardinality_respects_existing_budget() {
    let cfg = config();
    let grid = Grid::new(cfg);
    let prior = vec![0; grid.pixels() * 3];
    let mut current = prior.clone();
    for index in 0..grid.count {
        paint(
            grid,
            &mut current,
            grid.tile(index),
            1,
            Scene::HighCardinality,
            index,
        );
    }
    let mut output = vec![1, 2, 3];
    assert_eq!(
        encode_delta(cfg, &prior, &current, &mut output, MAX_DELTA_BYTES),
        Ok(Delta::KeyframeRequired)
    );
    assert!(output.is_empty());
    assert!(!encode_keyframe(cfg, &current, &mut output, MAX_DELTA_BYTES).unwrap());
    assert!(output.is_empty());
    println!("COMPACT_FHD_BUDGET full_high_cardinality=not_encoded max_bytes={MAX_DELTA_BYTES}");
}

#[test]
#[ignore = "explicit local Full HD generated frame qualification"]
fn compact_full_hd_pipeline_release() {
    for scene in SCENES {
        run(scene, 120);
    }
}

// Frozen pre-change canvas application, including both validation passes.
// Decode each compressed tile into contiguous scratch before copying its rows.
fn reference_apply(config: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    let grid = Grid::new(config);
    assert_eq!(pixels.len(), grid.pixels());
    walk(grid, true, TILE_TAG, data, |_, _, _| {})?;
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(grid, true, TILE_TAG, data, |tile, mode, colors| {
        if matches!(mode, compact::PALETTE | compact::RUNS) {
            compact::decode(mode, colors, &mut scratch[..tile.width * tile.height]);
            for row in 0..tile.height {
                let start = (tile.y + row) * grid.width + tile.x;
                let offset = row * tile.width;
                pixels[start..start + tile.width]
                    .copy_from_slice(&scratch[offset..offset + tile.width]);
            }
            return;
        }
        for row in 0..tile.height {
            let start = (tile.y + row) * grid.width + tile.x;
            let target = &mut pixels[start..start + tile.width];
            if mode == SOLID {
                target.fill(rgb32(colors));
            } else {
                let offset = row * tile.width * 3;
                for (pixel, color) in target
                    .iter_mut()
                    .zip(colors[offset..offset + tile.width * 3].chunks_exact(3))
                {
                    *pixel = rgb32(color);
                }
            }
        }
    })
}

fn canvas_pair(config: VideoConfig, scene: Scene, frames: usize, trial: usize) -> [f64; 2] {
    use std::hint::black_box;
    let grid = Grid::new(config);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut encoded = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut surfaces = [vec![0; grid.pixels()], vec![0; grid.pixels()]];
    let mut elapsed = [Duration::ZERO; 2];
    let mut bytes = 0usize;
    for frame in 1..=frames {
        generate(grid, &previous, &mut current, scene, frame as u8);
        assert_eq!(
            encode_delta(config, &previous, &current, &mut encoded, MAX_DELTA_BYTES),
            Ok(Delta::Encoded)
        );
        bytes += encoded.len();
        // Alternate implementation order per frame and trial.
        for fast in [
            (frame + trial).is_multiple_of(2),
            !(frame + trial).is_multiple_of(2),
        ] {
            let canvas = &mut surfaces[usize::from(fast)];
            let clock = Instant::now();
            let result = if fast {
                apply_delta(config, black_box(&encoded), black_box(canvas))
            } else {
                reference_apply(config, black_box(&encoded), black_box(canvas))
            };
            elapsed[usize::from(fast)] += clock.elapsed();
            result.unwrap();
            exact_pixels(&current, canvas);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    let times = elapsed.map(millis);
    println!(
        "COMPACT_CANVAS_TRIAL scene={scene:?} height={} trial={trial} frames={frames} bytes={bytes} checked_pixels={} reference_ms={:.3} optimized_ms={:.3}",
        config.height(),
        frames * grid.pixels() * 2,
        times[0],
        times[1]
    );
    times
}

#[test]
fn compact_canvas_application_preserves_full_and_partial_rows() {
    for height in [540, 720, 1080] {
        let config = VideoConfig::new(height, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact);
        for scene in [Scene::DenseRuns, Scene::DensePalette, Scene::Mixed] {
            canvas_pair(config, scene, 2, 0);
            let grid = Grid::new(config);
            let prior = vec![0; grid.pixels() * 3];
            let mut rgb = prior.clone();
            generate(grid, &prior, &mut rgb, scene, 1);
            let mut data = Vec::new();
            assert!(encode_keyframe(config, &rgb, &mut data, MAX_DELTA_BYTES).unwrap());
            let mut canvas = vec![u32::MAX; grid.pixels()];
            apply_keyframe(config, &data, &mut canvas).unwrap();
            exact_pixels(&rgb, &canvas);
        }
    }
}

#[test]
#[ignore = "explicit same-input local canvas application comparison"]
fn compact_canvas_apply_ab() {
    const FRAMES: usize = 60;
    for scene in SCENES {
        let trials: [[f64; 2]; 3] =
            std::array::from_fn(|trial| canvas_pair(config(), scene, FRAMES, trial));
        let medians: [f64; 2] = std::array::from_fn(|index| {
            let mut values = trials.map(|trial| trial[index]);
            values.sort_by(f64::total_cmp);
            values[1]
        });
        println!(
            "COMPACT_CANVAS_AB scene={scene:?} frames={FRAMES} reference_ms={:.3} optimized_ms={:.3} exact_pixels=true",
            medians[0], medians[1]
        );
    }
}

#[test]
fn compact_repeated_palette_rows_and_late_different_rows_preserve_canvas() {
    // All supported packed index widths, full tiles and clipped bottom edges.
    // A changed final row must fall back rather than copying the early pattern.
    for height in [540, 720, 1080] {
        let config = VideoConfig::new(height, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact);
        let grid = Grid::new(config);
        let mut previous = vec![0; grid.pixels() * 3];
        let mut canvas = vec![0; grid.pixels()];
        let mut data = Vec::new();
        for count in [2, 3, 5, 16] {
            for different_last in [false, true] {
                let mut current = previous.clone();
                for index in [0, grid.count - 1] {
                    let tile = grid.tile(index);
                    for row in 0..tile.height {
                        for x in 0..tile.width {
                            let shift = usize::from(different_last && row + 1 == tile.height);
                            let color = ((x + row % 2 + shift) % count) as u8;
                            let start = ((tile.y + row) * grid.width + tile.x + x) * 3;
                            current[start..start + 3].copy_from_slice(&[color, count as u8, 193]);
                        }
                    }
                }
                assert_eq!(
                    encode_delta(config, &previous, &current, &mut data, MAX_DELTA_BYTES),
                    Ok(Delta::Encoded)
                );
                assert_eq!(u16::from_be_bytes([data[1], data[2]]), 2);
                walk(grid, true, TILE_TAG, &data, |_, mode, _| {
                    assert_eq!(mode, compact::PALETTE);
                })
                .unwrap();
                apply_delta(config, &data, &mut canvas).unwrap();
                exact_pixels(&current, &canvas);
                // Complete-grid coverage must exercise the row-reuse path
                // for this same tile pattern, including a different last row.
                assert!(encode_keyframe(config, &current, &mut data, MAX_DELTA_BYTES).unwrap());
                canvas.fill(u32::MAX);
                apply_keyframe(config, &data, &mut canvas).unwrap();
                exact_pixels(&current, &canvas);
                previous = current;
            }
        }
    }
}

// Generation is outside all codec timers. Keep only a fixed-size batch
// of RGB frames, with continuous previous-frame and canvas ownership.
const PREPARED_BATCH: usize = 4;
const ISOLATED_SCENES: [Scene; 6] = [
    Scene::Ui,
    Scene::Mixed,
    Scene::DenseRuns,
    Scene::DensePalette,
    Scene::DenseVariedPalette,
    Scene::HighCardinality,
];

#[derive(Debug, PartialEq, Eq)]
struct CorpusEvidence {
    payload_bytes: usize,
    fingerprint: u64,
    frames: usize,
}

impl CorpusEvidence {
    fn new() -> Self {
        Self {
            payload_bytes: 0,
            fingerprint: 0xcbf2_9ce4_8422_2325,
            frames: 0,
        }
    }

    fn record(&mut self, payload: &[u8]) {
        self.payload_bytes += payload.len();
        self.frames += 1;
        // A reproducible diagnostic fingerprint, not a cryptographic proof.
        for byte in (payload.len() as u64).to_le_bytes().iter().chain(payload) {
            self.fingerprint =
                (self.fingerprint ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

fn isolated_phase(scene: Scene, trial: usize, label: &str, samples: &[Duration]) {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let percentile = |p: usize| sorted[(p * sorted.len()).div_ceil(100) - 1];
    let total: Duration = samples.iter().sum();
    println!(
        "COMPACT_ISOLATED_PHASE scene={scene:?} trial={trial} phase={label} samples={} total_ms={:.3} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3}",
        samples.len(),
        millis(total),
        millis(percentile(50)),
        millis(percentile(95)),
        millis(percentile(99)),
        millis(*sorted.last().unwrap()),
    );
}

fn run_prepared(scene: Scene, frames: usize, batch_size: usize, trial: usize) -> CorpusEvidence {
    use std::hint::black_box;

    assert!((1..=120).contains(&frames));
    assert!((1..=PREPARED_BATCH).contains(&batch_size));
    let cfg = config();
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut batch = vec![previous.clone(); batch_size];
    let mut canvas = Vec::with_capacity(grid.pixels());
    let mut encoded = Vec::with_capacity(MAX_DELTA_BYTES);
    assert!(encode_keyframe(cfg, &previous, &mut encoded, MAX_DELTA_BYTES).unwrap());
    apply_keyframe(cfg, &encoded, &mut canvas).unwrap();
    exact_pixels(&previous, &canvas);

    let mut source = Duration::ZERO;
    let mut encode = Vec::with_capacity(frames);
    let mut apply = Vec::with_capacity(frames);
    let mut codec = Vec::with_capacity(frames);
    let mut compare = Vec::with_capacity(frames);
    let mut evidence = CorpusEvidence::new();
    let start = Instant::now();
    for offset in (0..frames).step_by(batch_size) {
        let n = batch_size.min(frames - offset);
        let prepare = Instant::now();
        for i in 0..n {
            let (earlier, later) = batch.split_at_mut(i);
            let prior = if i == 0 { &previous } else { &earlier[i - 1] };
            generate(grid, prior, &mut later[0], scene, (offset + i + 1) as u8);
        }
        source += prepare.elapsed();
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
                scene.changed(grid)
            );
            let clock = Instant::now();
            apply_delta(cfg, black_box(&encoded), black_box(&mut canvas)).unwrap();
            let apply_time = clock.elapsed();
            encode.push(encode_time);
            apply.push(apply_time);
            codec.push(encode_time + apply_time);

            let clock = Instant::now();
            exact_pixels(current, &canvas);
            compare.push(clock.elapsed());
            evidence.record(&encoded);
        }
        std::mem::swap(&mut previous, &mut batch[n - 1]);
    }

    assert_eq!(evidence.frames, frames);
    let elapsed = start.elapsed();
    let codec_time: Duration = codec.iter().sum();
    let budget = Duration::from_secs_f64(1.0 / 60.0);
    let within_budget = codec.iter().filter(|&&t| t <= budget).count();
    let storage_bytes = previous.capacity()
        + batch.iter().map(Vec::capacity).sum::<usize>()
        + canvas.capacity() * std::mem::size_of::<u32>()
        + encoded.capacity();
    println!(
        "COMPACT_ISOLATED scene={scene:?} trial={trial} frames={frames} batch={batch_size} checked_pixels={} payload_bytes={} fingerprint={:016x} allocated_buffers_bytes={storage_bytes} prepare_ms={:.3} codec_ms={:.3} codec_fps={:.3} wall_ms={:.3} within_60_budget={within_budget} exact_pixels=true",
        (frames + 1) * grid.pixels(),
        evidence.payload_bytes,
        evidence.fingerprint,
        millis(source),
        millis(codec_time),
        frames as f64 / codec_time.as_secs_f64(),
        millis(elapsed),
    );
    for (label, samples) in [
        ("encode", &encode),
        ("apply", &apply),
        ("codec", &codec),
        ("compare", &compare),
    ] {
        isolated_phase(scene, trial, label, samples);
    }
    evidence
}

#[test]
fn compact_prepared_batches_preserve_sequence_and_payload() {
    // Includes a partial final batch. Compare against one-frame preparation
    // using the same source sequence and exact reconstructed pixels.
    for scene in ISOLATED_SCENES {
        let one = run_prepared(scene, 5, 1, 0);
        let batched = run_prepared(scene, 5, PREPARED_BATCH, 0);
        assert_eq!(one, batched, "scene={scene:?}");
    }
}

#[test]
#[ignore = "explicit local codec-only qualification with bounded prepared frames"]
fn compact_prepared_codec_release() {
    for scene in ISOLATED_SCENES {
        let first = run_prepared(scene, 120, PREPARED_BATCH, 0);
        for trial in 1..3 {
            assert_eq!(first, run_prepared(scene, 120, PREPARED_BATCH, trial));
        }
    }
}

#[path = "one_bit_canvas_qualification.rs"]
mod one_bit_canvas_qualification;

#[path = "endurance_qualification.rs"]
mod endurance_qualification;

#[path = "packed_palette_qualification.rs"]
mod packed_palette_qualification;

#[path = "decoder_buffer_qualification.rs"]
mod decoder_buffer_qualification;
