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

fn comparison(scene: Scene, colors: Option<usize>, frames: usize, trials: usize) {
    let cfg = if colors.is_some() {
        VideoConfig::new(540, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact)
    } else {
        config()
    };
    let grid = Grid::new(cfg);
    let arms: [Direct; 4] = [
        reference,
        reference,
        direct_one_bit_rows,
        direct_one_bit_rows,
    ];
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
                apply_candidate(
                    cfg,
                    black_box(&data),
                    black_box(&mut canvas),
                    black_box(arms[arm]),
                )
                .unwrap();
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
            "COMPACT_DIRECT_CANVAS_TRIAL scene={scene:?} colors={colors:?} height={} trial={trial} frames={frames} bytes={bytes} ms={ms:?} checked_pixels={}",
            cfg.height(),
            frames * grid.pixels() * 5
        );
    }
    let medians = totals.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    });
    println!(
        "COMPACT_DIRECT_CANVAS_AB scene={scene:?} colors={colors:?} frames={frames} reference_a_ms={:.3} reference_b_ms={:.3} direct_a_ms={:.3} direct_b_ms={:.3} exact_pixels=true",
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
    }
}
