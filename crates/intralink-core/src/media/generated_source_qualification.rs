//! Local generated RGB source preparation only; keep the canonical endurance unchanged.
use super::*;

type Generator = fn(Grid, &[u8], &mut [u8], Workload, usize) -> usize;

// Full-width checkerboard and run tiles have reusable rows. Edge geometries
// and all other patterns retain the canonical painter.
fn paint_dense_rows(
    grid: Grid,
    current: &mut [u8],
    tile: Tile,
    phase: u8,
    scene: Scene,
    pattern: usize,
) {
    if tile.width != TILE_EDGE {
        paint(grid, current, tile, phase, scene, pattern);
        return;
    }
    match scene {
        Scene::DensePalette => {
            let rows: [[u8; TILE_EDGE * 3]; 2] = std::array::from_fn(|r| {
                let mut row = [0; TILE_EDGE * 3];
                for (x, pixel) in row.chunks_exact_mut(3).enumerate() {
                    pixel.copy_from_slice(&scene.color(phase, pattern, r * TILE_EDGE + x));
                }
                row
            });
            for y in 0..tile.height {
                let start = ((tile.y + y) * grid.width + tile.x) * 3;
                current[start..start + TILE_EDGE * 3].copy_from_slice(&rows[y % 2]);
            }
        }
        Scene::DenseRuns => {
            let rows: [[u8; TILE_EDGE * 3]; 4] = std::array::from_fn(|band| {
                let mut row = [0; TILE_EDGE * 3];
                let color = scene.color(phase, pattern, band * 256);
                for pixel in row.chunks_exact_mut(3) {
                    pixel.copy_from_slice(&color);
                }
                row
            });
            for y in 0..tile.height {
                let start = ((tile.y + y) * grid.width + tile.x) * 3;
                current[start..start + TILE_EDGE * 3].copy_from_slice(&rows[y / 8]);
            }
        }
        Scene::DenseVariedPalette => {
            let seed = (pattern as u32).wrapping_mul(0x9E37_79B9);
            for y in 0..tile.height {
                let start = ((tile.y + y) * grid.width + tile.x) * 3;
                for (x, pixel) in current[start..start + TILE_EDGE * 3]
                    .chunks_exact_mut(3)
                    .enumerate()
                {
                    let mut v = seed ^ ((y * TILE_EDGE + x) as u32).wrapping_mul(0x85EB_CA6B);
                    v ^= v >> 16;
                    v = v.wrapping_mul(0x7FEB_352D);
                    v ^= v >> 15;
                    pixel.copy_from_slice(&[phase, (v & 1) as u8 * 211, 37]);
                }
            }
        }
        _ => paint(grid, current, tile, phase, scene, pattern),
    }
}

#[inline(never)]
fn generate_dense(
    grid: Grid,
    prior: &[u8],
    current: &mut [u8],
    workload: Workload,
    frame: usize,
) -> usize {
    let scene = workload.scene(frame);
    let count = scene.changed(grid);
    if count != grid.count {
        // Sparse updates must preserve every unchanged pixel.
        return generate_long(grid, prior, current, workload, frame);
    }
    // Every pixel is overwritten, including partial edge tiles. The previous
    // frame is read only for the phase; copying it would be redundant.
    for ordinal in 0..count {
        let tile = grid.tile(ordinal);
        let first = (tile.y * grid.width + tile.x) * 3;
        let phase = prior[first].wrapping_add(1);
        let pattern = if matches!(scene, Scene::DenseVariedPalette) {
            ordinal ^ frame.wrapping_mul(0x9E37)
        } else {
            ordinal
        };
        paint_dense_rows(grid, current, tile, phase, scene, pattern);
    }
    count
}

// Prefer repeated rows only. The varied specialization is retained as a
// separate measured negative/control arm rather than replacing the reference.
#[inline(never)]
fn generate_repeated_rows(
    grid: Grid,
    prior: &[u8],
    current: &mut [u8],
    workload: Workload,
    frame: usize,
) -> usize {
    if matches!(
        workload.scene(frame),
        Scene::DensePalette | Scene::DenseRuns
    ) {
        generate_dense(grid, prior, current, workload, frame)
    } else {
        generate_long(grid, prior, current, workload, frame)
    }
}

#[test]
fn generated_dense_source_matches_exact_corpus_and_payloads() {
    for height in [540, 1080] {
        let cfg = VideoConfig::new(height, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact);
        let grid = Grid::new(cfg);
        for workload in WORKLOADS {
            let mut prior = vec![0; grid.pixels() * 3];
            let mut a = vec![0xA5; prior.len()];
            let mut b = vec![0x5A; prior.len()];
            let mut expected = Vec::new();
            let mut actual = Vec::new();
            let mut ca = vec![0; grid.pixels()];
            let mut cb = ca.clone();
            // Nonconsecutive generated frame identifiers exercise pattern and
            // phase wrap independently from frame history.
            for frame in [
                1, 60, 61, 120, 121, 180, 181, 240, 241, 255, 256, 257, 301, 361, 1200,
            ] {
                a.fill(0xA5);
                b.fill(0x5A);
                let count = generate_long(grid, &prior, &mut a, workload, frame);
                assert_eq!(generate_dense(grid, &prior, &mut b, workload, frame), count);
                assert_eq!(a, b, "{workload:?} {height} {frame}");
                b.fill(0x5A);
                assert_eq!(
                    generate_repeated_rows(grid, &prior, &mut b, workload, frame),
                    count
                );
                assert_eq!(a, b, "restricted {workload:?} {height} {frame}");
                assert_eq!(
                    encode_delta(cfg, &prior, &a, &mut expected, MAX_DELTA_BYTES),
                    Ok(Delta::Encoded)
                );
                assert_eq!(
                    encode_delta(cfg, &prior, &b, &mut actual, MAX_DELTA_BYTES),
                    Ok(Delta::Encoded)
                );
                assert_eq!(expected, actual);
                apply_delta(cfg, &expected, &mut ca).unwrap();
                apply_delta(cfg, &actual, &mut cb).unwrap();
                exact_pixels(&a, &ca);
                assert_eq!(ca, cb);
                prior.copy_from_slice(&a);
            }
        }
    }
}

#[test]
fn generated_dense_source_preserves_partial_tiles_and_phase_wrap() {
    for (width, height) in [(1usize, 1usize), (31, 33), (33, 31), (47, 65), (96, 79)] {
        let columns = width.div_ceil(TILE_EDGE);
        let grid = Grid {
            width,
            height,
            columns,
            count: columns * height.div_ceil(TILE_EDGE),
        };
        let mut prior = vec![255; grid.pixels() * 3];
        let mut a = vec![0xA5; prior.len()];
        let mut b = vec![0x5A; prior.len()];
        for workload in [
            Workload::DenseRuns,
            Workload::DensePalette,
            Workload::DenseVariedPalette,
        ] {
            for frame in [1, 256, 257, 1200] {
                assert_eq!(
                    generate_long(grid, &prior, &mut a, workload, frame),
                    grid.count
                );
                assert_eq!(
                    generate_dense(grid, &prior, &mut b, workload, frame),
                    grid.count
                );
                assert_eq!(a, b);
                assert!(b.chunks_exact(3).all(|p| p[0] == 0));
                prior.fill(255);
            }
        }
    }
}

#[test]
#[ignore = "explicit local generated RGB source-only crossover"]
fn compact_generated_source_crossover_matrix() {
    const ARMS: usize = 4;
    const FRAMES: usize = 16;
    const METHODS: [Generator; ARMS] = [
        generate_long,
        generate_long,
        generate_repeated_rows,
        generate_dense,
    ];
    let grid = Grid::new(config());
    for workload in WORKLOADS {
        for trial in 0..4 {
            let mut prior = vec![0; grid.pixels() * 3];
            let mut outputs: [Vec<u8>; ARMS] = std::array::from_fn(|_| vec![0xA5; prior.len()]);
            let mut times: [Vec<Duration>; ARMS] =
                std::array::from_fn(|_| Vec::with_capacity(FRAMES));
            let mut balance = [[[0usize; ARMS]; ARMS]; ARMS];
            for frame in 0..FRAMES {
                // For Transition, sample one full dense scene transition per
                // trial without altering the canonical frame-to-scene mapping.
                let id = frame + 1 + trial * WINDOW;
                let expected = workload.scene(id).changed(grid);
                for (position, at_position) in balance.iter_mut().enumerate() {
                    let arm = (position + frame % ARMS + trial) % ARMS;
                    let slot = (arm + frame / ARMS + trial) % ARMS;
                    at_position[arm][slot] += 1;
                    let method = black_box(METHODS[arm]);
                    let clock = Instant::now();
                    let count = method(
                        grid,
                        black_box(&prior),
                        black_box(&mut outputs[slot]),
                        workload,
                        id,
                    );
                    times[arm].push(clock.elapsed());
                    assert_eq!(count, expected);
                }
                for output in &outputs[1..] {
                    assert_eq!(output, &outputs[0]);
                }
                prior.copy_from_slice(&outputs[0]);
            }
            assert_eq!(balance, [[[1; ARMS]; ARMS]; ARMS]);
            for (arm, samples) in times.iter_mut().enumerate() {
                let total: Duration = samples.iter().sum();
                samples.sort_unstable();
                println!(
                    "COMPACT_GENERATED_SOURCE scene={workload:?} active_scene={:?} trial={trial} arm={arm} frames={FRAMES} total_ms={:.3} median_ms={:.3} max_ms={:.3} checked_pixels={} exact_rgb=true",
                    workload.scene(1 + trial * WINDOW),
                    millis(total),
                    (millis(samples[7]) + millis(samples[8])) / 2.0,
                    millis(*samples.last().unwrap()),
                    FRAMES * grid.pixels()
                );
            }
        }
    }
}
