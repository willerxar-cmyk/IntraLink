//! Generated aligned-run canvas experiment; no runtime changes.
use super::*;

// The entire record and tile geometry have already been validated.
// Prove row alignment before touching the canvas; arbitrary runs retain
// the contiguous scratch decoder.
#[inline(never)]
fn direct_aligned_runs(tile: Tile, data: &[u8], pixels: &mut [u32], stride: usize) -> bool {
    if tile.width != TILE_EDGE || tile.height < 8 {
        return false;
    }
    let (runs, _) = data[2..].as_chunks::<4>();
    if runs.len() > tile.height
        || !runs
            .iter()
            .all(|run| (usize::from(run[0]) + 1).is_multiple_of(TILE_EDGE))
    {
        return false;
    }
    let mut rows = pixels.chunks_mut(stride);
    for run in runs {
        let color = rgb32(&run[1..]);
        let count = (usize::from(run[0]) + 1) / TILE_EDGE;
        for row in rows.by_ref().take(count) {
            row[..TILE_EDGE].fill(color);
        }
    }
    true
}

fn aligned_runs(height: usize, rows_per_run: usize) -> Vec<u8> {
    let count = height.div_ceil(rows_per_run);
    let mut data = (count as u16).to_be_bytes().to_vec();
    let mut remaining = height;
    for run in 0..count {
        let rows = remaining.min(rows_per_run);
        data.extend_from_slice(&[(rows * TILE_EDGE - 1) as u8, 17, (run * 37) as u8, 91]);
        remaining -= rows;
    }
    data
}

#[test]
fn aligned_direct_runs_match_contiguous_decode_and_preserve_neighbors() {
    let stride = TILE_EDGE + 11;
    for height in 1..=TILE_EDGE {
        for rows_per_run in 1..=8 {
            let tile = Tile {
                x: 3,
                y: 2,
                width: TILE_EDGE,
                height,
            };
            let data = aligned_runs(height, rows_per_run);
            assert_eq!(
                compact::validate(compact::RUNS, &data, tile.width * tile.height),
                Some(data.len())
            );
            let mut decoded = vec![0; tile.width * tile.height];
            compact::decode(compact::RUNS, &data, &mut decoded);
            let mut canvas = vec![0xA5A5A5A5; stride * (height + 4)];
            let mut expected = canvas.clone();
            let start = tile.y * stride + tile.x;
            let end = start + (height - 1) * stride + tile.width;
            if height >= 8 {
                for (target, row) in expected[start..end]
                    .chunks_mut(stride)
                    .zip(decoded.chunks_exact(tile.width))
                {
                    target[..tile.width].copy_from_slice(row);
                }
            }
            assert_eq!(
                direct_aligned_runs(tile, &data, &mut canvas[start..end], stride),
                height >= 8
            );
            assert_eq!(
                canvas, expected,
                "height={height} rows_per_run={rows_per_run}"
            );
        }
    }
}

#[test]
fn aligned_direct_runs_reject_late_misalignment_without_writes() {
    // Every split of the final 32 pixels into two nonempty unaligned runs.
    let stride = TILE_EDGE + 11;
    for split in 1..TILE_EDGE {
        let tile = Tile {
            x: 0,
            y: 0,
            width: TILE_EDGE,
            height: 32,
        };
        let mut data = aligned_runs(31, 8);
        let count = u16::from_be_bytes([data[0], data[1]]) + 2;
        data[..2].copy_from_slice(&count.to_be_bytes());
        data.extend_from_slice(&[
            (split - 1) as u8,
            41,
            79,
            10,
            (TILE_EDGE - split - 1) as u8,
            91,
            23,
            45,
        ]);
        assert_eq!(
            compact::validate(compact::RUNS, &data, tile.width * tile.height),
            Some(data.len())
        );
        let mut canvas = vec![0xA5A5A5A5; stride * tile.height];
        let before = canvas.clone();
        assert!(!direct_aligned_runs(tile, &data, &mut canvas, stride));
        assert_eq!(canvas, before);
    }
    let mut data = vec![0, 0];
    let tile = Tile {
        x: 0,
        y: 0,
        width: TILE_EDGE - 1,
        height: 32,
    };
    let mut remaining = tile.width * tile.height;
    let mut count = 0u16;
    while remaining > 0 {
        let n = remaining.min(256);
        data.extend_from_slice(&[(n - 1) as u8, 17, 91, 233]);
        remaining -= n;
        count += 1;
    }
    data[..2].copy_from_slice(&count.to_be_bytes());
    assert_eq!(
        compact::validate(compact::RUNS, &data, tile.width * tile.height),
        Some(data.len())
    );
    let mut canvas = vec![0xA5A5A5A5; stride * tile.height];
    let before = canvas.clone();
    assert!(!direct_aligned_runs(tile, &data, &mut canvas, stride));
    assert_eq!(canvas, before);
}

#[inline(never)]
fn no_direct_runs(_tile: Tile, _data: &[u8], _pixels: &mut [u32], _stride: usize) -> bool {
    false
}

fn apply_with_runs(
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
        apply_rows_with_runs::<true>(grid, data, pixels, direct)
    } else {
        apply_rows_with_runs::<false>(grid, data, pixels, direct)
    }
}

#[inline(never)]
fn apply_rows_with_runs<const REUSE: bool>(
    grid: Grid,
    data: &[u8],
    pixels: &mut [u32],
    direct: Direct,
) -> Result<(), DeltaError> {
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(grid, true, TILE_TAG, data, |tile, mode, colors| {
        if REUSE && tile.width == TILE_EDGE {
            if mode == compact::PALETTE {
                let start = tile.y * grid.width + tile.x;
                let end = start + (tile.height - 1) * grid.width + tile.width;
                let target = &mut pixels[start..end];
                if compact::try_decode_repeated_palette_rows(colors, target, grid.width)
                    || compact::try_decode_one_bit_rows(tile, colors, target, grid.width)
                {
                    return;
                }
            } else if mode == compact::RUNS {
                let start = tile.y * grid.width + tile.x;
                let end = start + (tile.height - 1) * grid.width + tile.width;
                if direct(tile, colors, &mut pixels[start..end], grid.width) {
                    return;
                }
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

fn runs_reference(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_with_runs(cfg, data, pixels, no_direct_runs)
}

fn runs_candidate(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_with_runs(cfg, data, pixels, direct_aligned_runs)
}

fn runs_arms() -> [Apply; 4] {
    [
        runs_reference,
        runs_reference,
        runs_candidate,
        runs_candidate,
    ]
}

#[test]
fn aligned_direct_runs_generated_application_matches_actual() {
    for scene in ISOLATED_SCENES {
        comparison_with("aligned_runs", scene, None, 2, 1, runs_arms());
    }
}

#[test]
fn aligned_direct_runs_preserve_canvas_on_invalid_record() {
    let cfg = config();
    let grid = Grid::new(cfg);
    let previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    generate(grid, &previous, &mut current, Scene::DenseRuns, 1);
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
        for arm in [runs_reference as Apply, runs_candidate as Apply] {
            let mut canvas = prior.clone();
            assert_eq!(arm(cfg, malformed, &mut canvas), Err(DeltaError::Malformed));
            assert_eq!(canvas, prior);
        }
    }
}

#[test]
#[ignore = "explicit generated local aligned run canvas A/A/B/B"]
fn compact_aligned_runs_canvas_ab() {
    for scene in ISOLATED_SCENES {
        comparison_with("aligned_runs", scene, None, 30, 3, runs_arms());
    }
    for count in [2, 3, 4, 8, 16] {
        comparison_with(
            "aligned_runs",
            Scene::DenseVariedPalette,
            Some(count),
            30,
            3,
            runs_arms(),
        );
    }
}

#[test]
#[ignore = "explicit encoder-conditioned aligned run comparison"]
fn compact_aligned_runs_pipeline_ab() {
    for scene in ISOLATED_SCENES {
        pipeline_comparison_with("aligned_runs", scene, 30, 3, runs_arms());
    }
}
