//! Local generated canvas experiments; all input is synthetic.
use super::*;

// The caller has already validated the full record and tile geometry.
// Reject before writing if this is not the selected one-bit shape.
#[inline(never)]
fn direct_one_bit_rows(tile: Tile, data: &[u8], pixels: &mut [u32], stride: usize) -> bool {
    if tile.width != TILE_EDGE || tile.height < 8 || data[0] != 2 {
        return false;
    }
    let colors = [rgb32(&data[1..4]), rgb32(&data[4..7])];
    let table: [[u32; 4]; 16] =
        std::array::from_fn(|n| std::array::from_fn(|i| colors[(n >> (3 - i)) & 1]));
    for (row, packed) in pixels.chunks_mut(stride).zip(data[7..].chunks_exact(4)) {
        let (groups, _) = row[..TILE_EDGE].as_chunks_mut::<8>();
        for (&byte, group) in packed.iter().zip(groups) {
            group[..4].copy_from_slice(&table[usize::from(byte >> 4)]);
            group[4..].copy_from_slice(&table[usize::from(byte & 15)]);
        }
    }
    true
}

#[test]
fn guarded_direct_rows_match_contiguous_decode_and_preserve_neighbors() {
    // All supported full-width tile heights, including partial bottom rows.
    for height in 1..=TILE_EDGE {
        let tile = Tile {
            x: 0,
            y: 0,
            width: TILE_EDGE,
            height,
        };
        let stride = TILE_EDGE + 11;
        let mut data = vec![2, 17, 91, 233, 89, 49, 3];
        data.extend((0..height * 4).map(|i| (i * 73 + height) as u8));
        assert_eq!(
            compact::validate(compact::PALETTE, &data, TILE_EDGE * height),
            Some(data.len())
        );
        let mut actual = vec![0xA5A5A5A5; stride * height + 5];
        let mut contiguous = vec![0; TILE_EDGE * height];
        compact::decode(compact::PALETTE, &data, &mut contiguous);
        let mut expected = actual.clone();
        if height >= 8 {
            for (row, source) in expected
                .chunks_mut(stride)
                .zip(contiguous.chunks_exact(TILE_EDGE))
            {
                row[..TILE_EDGE].copy_from_slice(source);
            }
        }
        assert_eq!(
            direct_one_bit_rows(tile, &data, &mut actual, stride),
            height >= 8
        );
        assert_eq!(actual, expected);
        let mut runtime = vec![0xA5A5A5A5; stride * height + 5];
        assert_eq!(
            compact::try_decode_one_bit_rows(tile, &data, &mut runtime, stride),
            height >= 8
        );
        assert_eq!(runtime, expected);
    }
}

type Direct = fn(Tile, &[u8], &mut [u32], usize) -> bool;

#[inline(never)]
fn reference(_tile: Tile, _data: &[u8], _pixels: &mut [u32], _stride: usize) -> bool {
    false
}

fn apply_candidate(
    cfg: VideoConfig,
    data: &[u8],
    pixels: &mut [u32],
    direct: Direct,
) -> Result<(), DeltaError> {
    let grid = Grid::new(cfg);
    assert_eq!(pixels.len(), grid.pixels());
    walk(grid, true, TILE_TAG, data, |_, _, _| {})?;
    let full = data[1..3] == (grid.count as u16).to_be_bytes();
    if full {
        apply_rows_candidate::<true>(grid, data, pixels, direct)
    } else {
        apply_rows_candidate::<false>(grid, data, pixels, direct)
    }
}

#[inline(never)]
fn apply_rows_candidate<const REUSE: bool>(
    grid: Grid,
    data: &[u8],
    pixels: &mut [u32],
    direct: Direct,
) -> Result<(), DeltaError> {
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(grid, true, TILE_TAG, data, |tile, mode, colors| {
        if REUSE && mode == compact::PALETTE && tile.width == TILE_EDGE {
            let start = tile.y * grid.width + tile.x;
            let end = start + (tile.height - 1) * grid.width + tile.width;
            let target = &mut pixels[start..end];
            if compact::try_decode_repeated_palette_rows(colors, target, grid.width)
                || direct(tile, colors, target, grid.width)
            {
                return;
            }
        }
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

// Frozen pre-integration application path; keep both validation passes
// and the same production compact decoder and repeated-row helper.
fn apply_before(config: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    if !config.mode().supports_tiles() {
        return Err(DeltaError::Mode);
    }
    let grid = Grid::new(config);
    if pixels.len() != grid.pixels() {
        return Err(DeltaError::Dimensions);
    }
    walk(
        grid,
        config.mode().supports_compact(),
        TILE_TAG,
        data,
        |_, _, _| {},
    )?;
    apply_validated_before(
        grid,
        config.mode().supports_compact(),
        TILE_TAG,
        data,
        pixels,
    )
}

fn apply_validated_before(
    grid: Grid,
    compact_enabled: bool,
    tag: u8,
    data: &[u8],
    pixels: &mut [u32],
) -> Result<(), DeltaError> {
    // Limit row reuse to complete-grid updates. Sparse updates retain
    // the original application path, including its cost per tile.
    if compact_enabled
        && data
            .get(1..3)
            .is_some_and(|count| count == (grid.count as u16).to_be_bytes())
    {
        apply_rows_before::<true>(grid, compact_enabled, tag, data, pixels)
    } else {
        apply_rows_before::<false>(grid, compact_enabled, tag, data, pixels)
    }
}

fn apply_rows_before<const REUSE: bool>(
    grid: Grid,
    compact_enabled: bool,
    tag: u8,
    data: &[u8],
    pixels: &mut [u32],
) -> Result<(), DeltaError> {
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(grid, compact_enabled, tag, data, |tile, mode, colors| {
        if REUSE && mode == compact::PALETTE && tile.width == TILE_EDGE {
            let start = tile.y * grid.width + tile.x;
            let end = start + (tile.height - 1) * grid.width + tile.width;
            if compact::try_decode_repeated_palette_rows(
                colors,
                &mut pixels[start..end],
                grid.width,
            ) {
                return;
            }
        }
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

type Apply = fn(VideoConfig, &[u8], &mut [u32]) -> Result<(), DeltaError>;

fn apply_reference(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_candidate(cfg, data, pixels, reference)
}

fn apply_direct(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_candidate(cfg, data, pixels, direct_one_bit_rows)
}

fn comparison(scene: Scene, colors: Option<usize>, frames: usize, trials: usize) {
    comparison_with(
        "candidate",
        scene,
        colors,
        frames,
        trials,
        [apply_reference, apply_reference, apply_direct, apply_direct],
    );
}

fn comparison_with(
    suite: &str,
    scene: Scene,
    colors: Option<usize>,
    frames: usize,
    trials: usize,
    arms: [Apply; 4],
) {
    let cfg = if colors.is_some() {
        VideoConfig::new(540, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact)
    } else {
        config()
    };
    let grid = Grid::new(cfg);
    let mut totals: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(trials));
    for trial in 0..trials {
        let mut previous = vec![0; grid.pixels() * 3];
        let mut current = previous.clone();
        let mut prior = vec![0; grid.pixels()];
        let mut canvas = prior.clone();
        let mut actual = prior.clone();
        let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
        let mut elapsed = [Duration::ZERO; 4];
        let mut bytes = 0;
        for frame in 1..=frames {
            if let Some(colors) = colors {
                generate_controls(grid, &mut current, colors, frame as u8);
            } else {
                generate(grid, &previous, &mut current, scene, frame as u8);
            }
            assert_eq!(
                encode_delta(cfg, &previous, &current, &mut data, MAX_DELTA_BYTES),
                Ok(Delta::Encoded)
            );
            bytes += data.len();
            apply_delta(cfg, &data, &mut actual).unwrap();
            exact_pixels(&current, &actual);
            for step in 0..4 {
                let arm = (frame + trial + step) % 4;
                canvas.copy_from_slice(&prior);
                let clock = Instant::now();
                black_box(arms[arm])(cfg, black_box(&data), black_box(&mut canvas)).unwrap();
                elapsed[arm] += clock.elapsed();
                assert_eq!(canvas, actual);
                exact_pixels(&current, &canvas);
            }
            prior.copy_from_slice(&actual);
            std::mem::swap(&mut previous, &mut current);
        }
        let ms = elapsed.map(millis);
        for (samples, time) in totals.iter_mut().zip(ms) {
            samples.push(time);
        }
        println!(
            "COMPACT_DIRECT_CANVAS_TRIAL suite={suite} scene={scene:?} colors={colors:?} height={} trial={trial} frames={frames} bytes={bytes} ms={ms:?} checked_pixels={}",
            cfg.height(),
            frames * grid.pixels() * 5
        );
    }
    let medians = totals.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    });
    println!(
        "COMPACT_DIRECT_CANVAS_AB suite={suite} scene={scene:?} colors={colors:?} frames={frames} reference_a_ms={:.3} reference_b_ms={:.3} direct_a_ms={:.3} direct_b_ms={:.3} exact_pixels=true",
        medians[0], medians[1], medians[2], medians[3]
    );
}

#[test]
fn guarded_direct_canvas_matches_actual_application() {
    for scene in ISOLATED_SCENES {
        comparison(scene, None, 3, 1);
    }
    for count in [2, 3, 4, 8, 16] {
        comparison(Scene::DenseVariedPalette, Some(count), 3, 1);
    }
}

#[test]
#[ignore = "explicit generated local direct canvas A/A/B/B experiment"]
fn compact_direct_canvas_balanced_ab() {
    for scene in ISOLATED_SCENES {
        comparison(scene, None, 60, 3);
    }
    for count in [2, 3, 4, 8, 16] {
        comparison(Scene::DenseVariedPalette, Some(count), 60, 3);
    }
}

#[test]
fn guarded_direct_rows_reject_other_widths_and_cardinalities_without_writes() {
    let stride = TILE_EDGE + 11;
    for (width, height, count) in [(31, 32, 2), (32, 32, 3), (32, 7, 2)] {
        let tile = Tile {
            x: 0,
            y: 0,
            width,
            height,
        };
        let rgb: Vec<u8> = (0..width * height)
            .flat_map(|i| [17, (i % count) as u8 * 41, 91])
            .collect();
        let mut data = Vec::new();
        assert_eq!(
            compact::encode(&rgb, &mut data, MAX_DELTA_BYTES),
            Some(compact::PALETTE)
        );
        assert_eq!(
            compact::validate(compact::PALETTE, &data, width * height),
            Some(data.len())
        );
        let mut canvas = vec![0xA5A5A5A5; stride * height];
        let before = canvas.clone();
        assert!(!direct_one_bit_rows(tile, &data, &mut canvas, stride));
        assert_eq!(canvas, before);
        assert!(!compact::try_decode_one_bit_rows(
            tile,
            &data,
            &mut canvas,
            stride
        ));
        assert_eq!(canvas, before);
    }
}

#[test]
fn guarded_direct_canvas_preserves_prior_state_on_invalid_record() {
    let cfg = config();
    let grid = Grid::new(cfg);
    let previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    generate(grid, &previous, &mut current, Scene::DenseVariedPalette, 1);
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    assert_eq!(
        encode_delta(cfg, &previous, &current, &mut data, MAX_DELTA_BYTES),
        Ok(Delta::Encoded)
    );
    assert_eq!(data[1..3], (grid.count as u16).to_be_bytes());
    let prior = vec![0xA5A5A5A5; grid.pixels()];
    let mut invalid = data.clone();
    invalid.push(0);
    for malformed in [&data[..data.len() - 1], invalid.as_slice()] {
        for arm in [reference as Direct, direct_one_bit_rows as Direct] {
            let mut canvas = prior.clone();
            assert_eq!(
                apply_candidate(cfg, malformed, &mut canvas, arm),
                Err(DeltaError::Malformed)
            );
            assert_eq!(canvas, prior);
        }
        let mut canvas = prior.clone();
        assert_eq!(
            apply_delta(cfg, malformed, &mut canvas),
            Err(DeltaError::Malformed)
        );
        assert_eq!(canvas, prior);
    }
}

#[test]
fn guarded_direct_runtime_keyframe_matches_pixels_and_preserves_old_canvas() {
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
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    assert!(encode_keyframe(cfg, &rgb, &mut data, MAX_DELTA_BYTES).unwrap());
    assert_eq!(data[0], LOSSLESS_KEYFRAME_TAG);
    let mut canvas = vec![0xA5A5A5A5; 17];
    apply_keyframe(cfg, &data, &mut canvas).unwrap();
    exact_pixels(&rgb, &canvas);
    let mut invalid = data.clone();
    invalid.push(0);
    for malformed in [&data[..data.len() - 1], invalid.as_slice()] {
        let prior = vec![0xA5A5A5A5; 17];
        let mut canvas = prior.clone();
        assert_eq!(
            apply_keyframe(cfg, malformed, &mut canvas),
            Err(DeltaError::Malformed)
        );
        assert_eq!(canvas, prior);
    }
}

#[test]
fn guarded_direct_runtime_matches_frozen_application() {
    for scene in ISOLATED_SCENES {
        comparison_with(
            "runtime",
            scene,
            None,
            3,
            1,
            [apply_before, apply_before, apply_delta, apply_delta],
        );
    }
    for count in [2, 3, 4, 8, 16] {
        comparison_with(
            "runtime",
            Scene::DenseVariedPalette,
            Some(count),
            3,
            1,
            [apply_before, apply_before, apply_delta, apply_delta],
        );
    }
}

#[test]
#[ignore = "explicit generated local integrated direct canvas A/A/B/B"]
fn compact_direct_canvas_runtime_balanced_ab() {
    for scene in ISOLATED_SCENES {
        comparison_with(
            "runtime",
            scene,
            None,
            60,
            3,
            [apply_before, apply_before, apply_delta, apply_delta],
        );
    }
    for count in [2, 3, 4, 8, 16] {
        comparison_with(
            "runtime",
            Scene::DenseVariedPalette,
            Some(count),
            60,
            3,
            [apply_before, apply_before, apply_delta, apply_delta],
        );
    }
}

fn pipeline_comparison(scene: Scene, frames: usize, trials: usize) {
    pipeline_comparison_with(
        "direct_canvas",
        scene,
        frames,
        trials,
        [apply_before, apply_before, apply_delta, apply_delta],
    );
}

fn pipeline_comparison_with(
    suite: &str,
    scene: Scene,
    frames: usize,
    trials: usize,
    arms: [Apply; 4],
) {
    assert!((1..=60).contains(&frames));
    let cfg = config();
    let grid = Grid::new(cfg);
    let limit = Duration::from_secs_f64(1.0 / 60.0);
    for trial in 0..trials {
        let mut previous = vec![0; grid.pixels() * 3];
        let mut current = previous.clone();
        let mut prior = vec![0; grid.pixels()];
        let mut canvas = prior.clone();
        let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
        let mut expected = Vec::with_capacity(MAX_DELTA_BYTES);
        let mut samples: [Vec<(Duration, Duration)>; 4] =
            std::array::from_fn(|_| Vec::with_capacity(frames));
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
            assert_eq!(
                encode_delta(cfg, &previous, &current, &mut expected, MAX_DELTA_BYTES),
                Ok(Delta::Encoded)
            );
            for step in 0..4 {
                let arm = (frame + trial + step) % 4;
                // Identical allocation and starting pixels in all arms. The
                // real encoder touches both RGB sources before application.
                // This models encoder-conditioned, not guaranteed cold cache.
                canvas.copy_from_slice(&prior);
                let clock = Instant::now();
                let result = encode_delta(
                    cfg,
                    black_box(&previous),
                    black_box(&current),
                    black_box(&mut data),
                    MAX_DELTA_BYTES,
                );
                let encode_time = clock.elapsed();
                assert_eq!(result, Ok(Delta::Encoded));
                let clock = Instant::now();
                let result = black_box(arms[arm])(cfg, black_box(&data), black_box(&mut canvas));
                let apply_time = clock.elapsed();
                assert_eq!(result, Ok(()));
                assert_eq!(data, expected);
                exact_pixels(&current, &canvas);
                samples[arm].push((encode_time, apply_time));
            }
            prior.copy_from_slice(&canvas);
            std::mem::swap(&mut previous, &mut current);
        }
        for (arm, pairs) in samples.iter().enumerate() {
            let encode_total: Duration = pairs.iter().map(|(encode, _)| *encode).sum();
            let apply_total: Duration = pairs.iter().map(|(_, apply)| *apply).sum();
            let mut codec: Vec<_> = pairs
                .iter()
                .map(|(encode, apply)| *encode + *apply)
                .collect();
            codec.sort_unstable();
            let p99 = codec[(codec.len() * 99).div_ceil(100) - 1];
            let within = codec.iter().filter(|&&sample| sample <= limit).count();
            println!(
                "COMPACT_DIRECT_PIPELINE scene={scene:?} suite={suite} trial={trial} arm={arm} frames={frames} encode_ms={:.3} apply_ms={:.3} codec_ms={:.3} codec_p99_ms={:.3} codec_max_ms={:.3} within={} exact_pixels=true checked_pixels={}",
                millis(encode_total),
                millis(apply_total),
                millis(encode_total + apply_total),
                millis(p99),
                millis(*codec.last().unwrap()),
                within,
                frames * grid.pixels(),
            );
        }
    }
}

#[test]
fn guarded_direct_pipeline_preserves_exact_payload_and_pixels() {
    for scene in ISOLATED_SCENES {
        pipeline_comparison(scene, 2, 1);
    }
}

#[test]
#[ignore = "explicit encoder-conditioned local full pipeline A/A/B/B"]
fn compact_direct_pipeline_balanced_ab() {
    for scene in ISOLATED_SCENES {
        pipeline_comparison(scene, 60, 3);
    }
}

#[path = "direct_runs_qualification.rs"]
mod direct_runs_qualification;

#[path = "aligned_runtime_controls.rs"]
mod aligned_runtime_controls;

#[path = "palette_cache_qualification.rs"]
mod palette_cache_qualification;
