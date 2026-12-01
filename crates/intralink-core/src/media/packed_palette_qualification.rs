//! Generated local-only packed two-color encoder qualification.
//! The actual production encoder and wire format remain unchanged.
use super::*;
use std::hint::black_box;

type TileEncode = fn(&[u8], &mut Vec<u8>, usize) -> Option<u8>;
const MAX_TILE_PIXELS: usize = TILE_EDGE * TILE_EDGE;
const PACKED_BYTES: usize = MAX_TILE_PIXELS.div_ceil(8);

// Fast path for a large, exactly two-color, high-transition tile.
// The full membership check precedes any output. A lower bound on RUNS
// length proves that the original strictly-smaller selection keeps PALETTE.
// Uncertain cases (including long runs, small tiles and budget failures)
// fall back without changing output or color ordering.
#[inline(never)]
fn try_pack_palette(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> bool {
    let (pixels, remainder) = rgb.as_chunks::<3>();
    let n = pixels.len();
    let palette_len = 7 + n.div_ceil(8);
    if !(256..=MAX_TILE_PIXELS).contains(&n) || !remainder.is_empty() || palette_len > budget {
        return false;
    }
    let first = pixels[0];
    let Some(second) = pixels[1..8].iter().copied().find(|&p| p != first) else {
        return false;
    };
    if !pixels[2..16].iter().all(|&p| p == first || p == second) {
        return false;
    }

    let (groups, tail) = pixels.as_chunks::<8>();
    let mut packed = [0u8; PACKED_BYTES];
    for (byte, group) in packed.iter_mut().zip(groups) {
        let mut valid = true;
        let lanes = group.map(|p| {
            let one = p == second;
            valid &= (p == first) | one;
            u8::from(one)
        });
        if !valid {
            return false;
        }
        *byte = (u64::from_le_bytes(lanes).wrapping_mul(0x8040_2010_0804_0201) >> 56) as u8;
    }
    let mut len = groups.len();
    if !tail.is_empty() {
        for (i, &pixel) in tail.iter().enumerate() {
            if pixel == second {
                packed[len] |= 1 << (7 - i);
            } else if pixel != first {
                return false;
            }
        }
        len += 1;
    }

    // Count only true transitions in complete bytes; omitting the partial
    // tail and the 256-pixel run splits is conservative. PALETTE wins ties.
    let minimum_runs = (palette_len - 2).div_ceil(4);
    let mut runs = 1usize;
    let mut previous_bit = None;
    for &byte in &packed[..groups.len()] {
        runs += ((byte ^ (byte >> 1)) & 0x7F).count_ones() as usize;
        runs += usize::from(previous_bit.is_some_and(|bit| bit != byte >> 7));
        previous_bit = Some(byte & 1);
        if runs >= minimum_runs {
            break;
        }
    }
    if runs < minimum_runs {
        return false;
    }

    out.push(2);
    out.extend_from_slice(&first);
    out.extend_from_slice(&second);
    out.extend_from_slice(&packed[..len]);
    true
}

#[inline(never)]
fn encode_packed(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    if try_pack_palette(rgb, out, budget) {
        Some(compact::PALETTE)
    } else {
        compact::encode(rgb, out, budget)
    }
}

// Frozen frame traversal with the tile encoder as the only variable.
// Outside timing, every encoded frame is checked against the actual public API.
#[inline(never)]
fn encode_tiles_with(
    config: VideoConfig,
    previous: Option<&[u8]>,
    current: &[u8],
    output: &mut Vec<u8>,
    budget: usize,
    tile_encode: TileEncode,
) -> Result<Delta, DeltaError> {
    output.clear();
    let keyframe = previous.is_none();
    if !config.mode().supports_tiles() || (keyframe && !config.mode().supports_compact()) {
        return Err(DeltaError::Mode);
    }
    let grid = Grid::new(config);
    if current.len() != grid.pixels() * 3
        || previous.is_some_and(|frame| frame.len() != current.len())
    {
        return Err(DeltaError::Dimensions);
    }
    let budget = budget.min(MAX_DELTA_BYTES).min(MAX_FRAME_BYTES);
    if previous == Some(current) {
        return Ok(Delta::Unchanged);
    }
    // Each entry needs at least 6 bytes. Avoid scanning impossible keyframes.
    if budget < HEADER || (keyframe && budget < HEADER + grid.count * (ENTRY + 3)) {
        return Ok(Delta::KeyframeRequired);
    }
    let tag = if keyframe {
        LOSSLESS_KEYFRAME_TAG
    } else {
        TILE_TAG
    };
    output.extend_from_slice(&[tag, 0, 0]);
    let mut count = 0u16;
    let mut packed = [0u8; TILE_EDGE * TILE_EDGE * 3];
    for index in 0..grid.count {
        let tile = grid.tile(index);
        if previous.is_some_and(|frame| {
            (0..tile.height).all(|row| grid.row(frame, tile, row) == grid.row(current, tile, row))
        }) {
            continue;
        }
        // Test the first row's color, then compare entire subsequent rows.
        // Slice equality allows optimized byte comparisons on uniform regions
        // without rescanning RGB triples or allocating a reference row.
        let first_row = grid.row(current, tile, 0);
        let color = &first_row[..3];
        let solid = first_row.chunks_exact(3).all(|pixel| pixel == color)
            && (1..tile.height).all(|row| grid.row(current, tile, row) == first_row);
        if output.len() + ENTRY > budget {
            output.clear();
            return Ok(Delta::KeyframeRequired);
        }
        let mode_offset = output.len() + 2;
        output.extend_from_slice(&(index as u16).to_be_bytes());
        output.push(RAW);
        let remaining = budget - output.len();
        let mode = if solid && remaining >= 3 {
            output.extend_from_slice(color);
            Some(SOLID)
        } else if !solid && config.mode().supports_compact() {
            let row_bytes = tile.width * 3;
            let size = row_bytes * tile.height;
            for row in 0..tile.height {
                packed[row * row_bytes..(row + 1) * row_bytes]
                    .copy_from_slice(grid.row(current, tile, row));
            }
            tile_encode(&packed[..size], output, remaining)
        } else if !solid && tile.width * tile.height * 3 <= remaining {
            for row in 0..tile.height {
                output.extend_from_slice(grid.row(current, tile, row));
            }
            Some(RAW)
        } else {
            None
        };
        let Some(mode) = mode else {
            output.clear();
            return Ok(Delta::KeyframeRequired);
        };
        output[mode_offset] = mode;
        count += 1;
    }
    output[1..HEADER].copy_from_slice(&count.to_be_bytes());
    Ok(Delta::Encoded)
}

fn rgb_pattern(n: usize, colors: usize, kind: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_add(1);
    (0..n)
        .flat_map(|i| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let color = match kind {
                0 => i % colors,
                1 => (state as usize) % colors,
                2 => (i / 256) % colors,
                3 => (i / 9) % colors,
                _ => {
                    if i + 1 == n {
                        colors - 1
                    } else {
                        i % 2
                    }
                }
            } as u8;
            [
                color,
                color.wrapping_mul(71).wrapping_add(seed as u8),
                color ^ 0xA5,
            ]
        })
        .collect()
}

#[test]
fn packed_palette_fast_path_wins_only_after_exact_membership_and_run_bound() {
    let rgb = rgb_pattern(1024, 2, 0, 7);
    let mut out = vec![99];
    assert_eq!(PACKED_BYTES, 128);
    assert!(try_pack_palette(&rgb, &mut out, 135));
    let mut reference = vec![99];
    assert_eq!(
        compact::encode(&rgb, &mut reference, 135),
        Some(compact::PALETTE)
    );
    assert_eq!(out, reference);
    let mut run = rgb_pattern(1024, 2, 2, 9);
    for input in [&run[..], &rgb[..255 * 3]] {
        let mut rejected = vec![99];
        assert!(!try_pack_palette(input, &mut rejected, MAX_DELTA_BYTES));
        assert_eq!(rejected, [99]);
    }
    run = rgb.clone();
    run[(1024 - 1) * 3..].copy_from_slice(&[77, 88, 99]);
    let mut rejected = vec![99];
    assert!(!try_pack_palette(&run, &mut rejected, MAX_DELTA_BYTES));
    assert_eq!(rejected, [99]);
    assert!(!try_pack_palette(&rgb, &mut rejected, 134));
    assert_eq!(rejected, [99]);
}

#[test]
fn packed_palette_preserves_run_selection_at_the_exact_tie() {
    // 280 pixels: PALETTE length = 42; ten runs also occupy 42.
    // The first run is short so the ordered pair can be probed.
    for (count, winning_mode) in [(9usize, compact::RUNS), (10, compact::PALETTE)] {
        let mut rgb = vec![1, 5, 7];
        let mut remaining = 279;
        for i in 1..count {
            let n = if i + 1 == count { remaining } else { 31 };
            remaining -= n;
            let color = if i.is_multiple_of(2) {
                [1, 5, 7]
            } else {
                [2, 6, 8]
            };
            for _ in 0..n {
                rgb.extend_from_slice(&color);
            }
        }
        assert_eq!(rgb.len(), 280 * 3);
        let mut a = vec![99];
        let mut b = a.clone();
        assert_eq!(compact::encode(&rgb, &mut a, 42), Some(winning_mode));
        assert_eq!(encode_packed(&rgb, &mut b, 42), Some(winning_mode));
        assert_eq!(a, b);
        let mut direct = vec![99];
        assert_eq!(try_pack_palette(&rgb, &mut direct, 42), count == 10);
    }
}

#[test]
fn packed_palette_preserves_canonical_bytes_and_budget_for_tiles() {
    for n in [
        31usize, 32, 255, 256, 257, 263, 511, 512, 767, 768, 1023, 1024,
    ] {
        for colors in [2, 3, 4, 8, 16, 17, 61] {
            for kind in 0..5 {
                for seed in [0, 7, 221] {
                    let rgb = rgb_pattern(n, colors, kind, seed);
                    let mut expected = Vec::new();
                    let mode = compact::encode(&rgb, &mut expected, MAX_DELTA_BYTES).unwrap();
                    for budget in [
                        0,
                        1,
                        7,
                        32,
                        expected.len() - 1,
                        expected.len(),
                        expected.len() + 1,
                        MAX_DELTA_BYTES,
                    ] {
                        let mut before = vec![0xA5, 0x5A];
                        let mut after = before.clone();
                        let a = compact::encode(&rgb, &mut before, budget);
                        let b = encode_packed(&rgb, &mut after, budget);
                        assert_eq!(
                            (b, &after),
                            (a, &before),
                            "n={n} colors={colors} kind={kind} seed={seed} budget={budget}"
                        );
                        if b.is_none() {
                            assert_eq!(after, [0xA5, 0x5A]);
                        } else if mode != RAW {
                            assert_eq!(
                                compact::validate(mode, &after[2..], n),
                                Some(after.len() - 2)
                            );
                            let mut canvas = vec![0u32; n];
                            compact::decode(mode, &after[2..], &mut canvas);
                            exact_pixels(&rgb, &canvas);
                        }
                    }
                }
            }
        }
    }
}

fn frame_layouts() -> [(&'static str, [TileEncode; 4]); 3] {
    [
        ("packed_aaaa", [compact::encode; 4]),
        (
            "packed_aabb",
            [
                compact::encode,
                compact::encode,
                encode_packed,
                encode_packed,
            ],
        ),
        (
            "packed_bbaa",
            [
                encode_packed,
                encode_packed,
                compact::encode,
                compact::encode,
            ],
        ),
    ]
}

fn frame_trial(scene: Scene, suite: &str, arms: [TileEncode; 4], frames: usize, trial: usize) {
    let cfg = config();
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut canvas: [Vec<u32>; 4] = std::array::from_fn(|_| vec![0; grid.pixels()]);
    let mut records: [Vec<u8>; 4] = std::array::from_fn(|_| Vec::with_capacity(MAX_DELTA_BYTES));
    let mut reference = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut encode: [Vec<Duration>; 4] = std::array::from_fn(|_| Vec::with_capacity(frames));
    let mut apply = encode.clone();
    let mut codec = encode.clone();
    let mut validation = Vec::with_capacity(frames);
    let mut bytes = 0usize;
    let mut checked = 0usize;
    for frame in 1..=frames {
        if matches!(scene, Scene::DenseVariedPalette) {
            for ordinal in 0..grid.count {
                paint(
                    grid,
                    &mut current,
                    grid.tile(ordinal),
                    frame as u8,
                    scene,
                    ordinal ^ frame.wrapping_mul(0x9E37),
                );
            }
        } else {
            generate(grid, &previous, &mut current, scene, frame as u8);
        }
        for arm in 0..4 {
            let clock = Instant::now();
            let result = encode_tiles_with(
                cfg,
                Some(black_box(&previous)),
                black_box(&current),
                &mut records[arm],
                MAX_DELTA_BYTES,
                arms[arm],
            );
            let et = clock.elapsed();
            assert_eq!(result, Ok(Delta::Encoded));
            let clock = Instant::now();
            apply_delta(cfg, black_box(&records[arm]), black_box(&mut canvas[arm])).unwrap();
            let at = clock.elapsed();
            encode[arm].push(et);
            apply[arm].push(at);
            codec[arm].push(et + at);
            exact_pixels(&current, &canvas[arm]);
            checked += grid.pixels();
        }
        assert_eq!(
            encode_delta(cfg, &previous, &current, &mut reference, MAX_DELTA_BYTES),
            Ok(Delta::Encoded)
        );
        for record in &records {
            assert_eq!(record, &reference);
        }
        bytes += reference.len();
        let clock = Instant::now();
        walk(grid, true, TILE_TAG, black_box(&reference), |_, _, _| {}).unwrap();
        validation.push(clock.elapsed());
        std::mem::swap(&mut previous, &mut current);
    }
    let deadline = Duration::from_nanos(16_666_667);
    for arm in 0..4 {
        let total = |values: &[Duration]| millis(values.iter().sum());
        let mut ordered = codec[arm].clone();
        ordered.sort_unstable();
        let p99 = ordered[(ordered.len() * 99).div_ceil(100) - 1];
        println!(
            "COMPACT_PACKED_PIPELINE scene={scene:?} suite={suite} trial={trial} arm={arm} frames={frames} encode_ms={:.3} apply_ms={:.3} codec_ms={:.3} codec_p99_ms={:.3} codec_max_ms={:.3} within={} payload_bytes={bytes} exact_bytes=true exact_pixels=true checked_pixels={}",
            total(&encode[arm]),
            total(&apply[arm]),
            total(&codec[arm]),
            millis(p99),
            millis(*ordered.last().unwrap()),
            codec[arm].iter().filter(|&&d| d <= deadline).count(),
            checked / 4
        );
    }
    println!(
        "COMPACT_PACKED_VALIDATION scene={scene:?} suite={suite} trial={trial} frames={frames} total_ms={:.3}",
        millis(validation.iter().sum())
    );
}

#[test]
fn packed_palette_frame_arms_match_public_api() {
    for scene in ISOLATED_SCENES {
        frame_trial(scene, "packed_smoke", frame_layouts()[1].1, 2, 0);
    }
    // Also exercise full keyframes and budget failure via the actual public API.
    let cfg = config();
    let grid = Grid::new(cfg);
    let mut rgb = vec![0; grid.pixels() * 3];
    for ordinal in 0..grid.count {
        paint(
            grid,
            &mut rgb,
            grid.tile(ordinal),
            1,
            Scene::DenseVariedPalette,
            ordinal,
        );
    }
    for budget in [MAX_DELTA_BYTES, 1024] {
        let mut a = Vec::new();
        let mut b = Vec::new();
        let expected = encode_keyframe(cfg, &rgb, &mut a, budget).unwrap();
        let actual = encode_tiles_with(cfg, None, &rgb, &mut b, budget, encode_packed).unwrap();
        assert_eq!(actual == Delta::Encoded, expected);
        assert_eq!(a, b);
        if expected {
            let mut pixels = Vec::new();
            apply_keyframe(cfg, &b, &mut pixels).unwrap();
            exact_pixels(&rgb, &pixels);
        }
    }
}

fn inspect_first_frame(scene: Scene) {
    let cfg = config();
    let grid = Grid::new(cfg);
    let prior = vec![0; grid.pixels() * 3];
    let mut current = prior.clone();
    generate(grid, &prior, &mut current, scene, 1);
    let mut packed = [0; MAX_TILE_PIXELS * 3];
    let mut payload = Vec::with_capacity(MAX_TILE_PIXELS * 3);
    let mut nonuniform = 0;
    let mut hits = 0;
    for index in 0..grid.count {
        let tile = grid.tile(index);
        if (0..tile.height).all(|row| grid.row(&prior, tile, row) == grid.row(&current, tile, row))
        {
            continue;
        }
        let bytes = tile.width * 3;
        for row in 0..tile.height {
            packed[row * bytes..(row + 1) * bytes].copy_from_slice(grid.row(&current, tile, row));
        }
        let rgb = &packed[..bytes * tile.height];
        if rgb.chunks_exact(3).all(|p| p == &rgb[..3]) {
            continue;
        }
        nonuniform += 1;
        payload.clear();
        if try_pack_palette(rgb, &mut payload, MAX_DELTA_BYTES) {
            hits += 1;
            let mut reference = Vec::new();
            assert_eq!(
                compact::encode(rgb, &mut reference, MAX_DELTA_BYTES),
                Some(compact::PALETTE)
            );
            assert_eq!(payload, reference);
        } else {
            assert!(payload.is_empty());
        }
    }
    println!(
        "COMPACT_PACKED_ELIGIBILITY scene={scene:?} first_frame_nonuniform={nonuniform} packed_wins={hits} scratch_bytes={PACKED_BYTES}"
    );
}

#[test]
#[ignore = "explicit generated packed two-color encoder comparison"]
fn compact_packed_palette_runtime_matrix() {
    const FRAMES: usize = 16;
    const TRIALS: usize = 3;
    for scene in [
        Scene::DenseVariedPalette,
        Scene::DensePalette,
        Scene::DenseRuns,
        Scene::HighCardinality,
        Scene::Mixed,
    ] {
        inspect_first_frame(scene);
    }
    for (suite, arms) in frame_layouts() {
        for scene in [
            Scene::DenseVariedPalette,
            Scene::DensePalette,
            Scene::DenseRuns,
            Scene::HighCardinality,
            Scene::Mixed,
        ] {
            for trial in 0..TRIALS {
                frame_trial(scene, suite, arms, FRAMES, trial);
            }
        }
    }
}
