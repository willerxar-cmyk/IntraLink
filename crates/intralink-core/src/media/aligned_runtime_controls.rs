//! Matched controls against the frozen pre-aligned-run c458b67 canvas path.
//! Test-only: the runtime arm is the actual apply_delta of the current build.
use super::*;

fn apply_before_runs(
    config: VideoConfig,
    data: &[u8],
    pixels: &mut [u32],
) -> Result<(), DeltaError> {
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
    apply_validated_before_runs(
        grid,
        config.mode().supports_compact(),
        TILE_TAG,
        data,
        pixels,
    )
}

fn apply_validated_before_runs(
    grid: Grid,
    compact_enabled: bool,
    tag: u8,
    data: &[u8],
    pixels: &mut [u32],
) -> Result<(), DeltaError> {
    // Limit direct row application and reuse to complete-grid updates.
    // Sparse updates retain the original path, including its cost per tile.
    if compact_enabled
        && data
            .get(1..3)
            .is_some_and(|count| count == (grid.count as u16).to_be_bytes())
    {
        apply_rows_before_runs::<true>(grid, compact_enabled, tag, data, pixels)
    } else {
        apply_rows_before_runs::<false>(grid, compact_enabled, tag, data, pixels)
    }
}

fn apply_rows_before_runs<const REUSE: bool>(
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
            let target = &mut pixels[start..end];
            if compact::try_decode_repeated_palette_rows(colors, target, grid.width)
                || compact::try_decode_one_bit_rows(tile, colors, target, grid.width)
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

#[derive(Default, Debug, PartialEq, Eq)]
struct ModeCounts {
    entries: usize,
    palettes: usize,
    runs: usize,
    eligible: usize,
}

fn inspect_modes(scene: Scene, colors: Option<usize>, frames: usize) -> ModeCounts {
    let cfg = if colors.is_some() {
        VideoConfig::new(540, 60, 75, 120)
            .unwrap()
            .with_mode(CodecMode::Compact)
    } else {
        config()
    };
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut counts = ModeCounts::default();
    for frame in 1..=frames {
        if let Some(colors) = colors {
            generate_controls(grid, &mut current, colors, frame as u8);
        } else if matches!(scene, Scene::DenseVariedPalette) {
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
            encode_delta(cfg, &previous, &current, &mut data, MAX_DELTA_BYTES),
            Ok(Delta::Encoded)
        );
        let mut entries = 0;
        let mut eligible = 0;
        walk(grid, true, TILE_TAG, &data, |tile, mode, payload| {
            entries += 1;
            if mode == compact::PALETTE {
                counts.palettes += 1;
            } else if mode == compact::RUNS {
                counts.runs += 1;
                let (records, _) = payload[2..].as_chunks::<4>();
                if tile.width == TILE_EDGE
                    && tile.height >= 8
                    && records.len() <= tile.height
                    && records
                        .iter()
                        .all(|run| (usize::from(run[0]) + 1).is_multiple_of(TILE_EDGE))
                {
                    eligible += 1;
                }
            }
        })
        .unwrap();
        counts.entries += entries;
        if entries == grid.count {
            counts.eligible += eligible;
        }
        std::mem::swap(&mut previous, &mut current);
    }
    println!(
        "COMPACT_RUNTIME_CONTROL scene={scene:?} colors={colors:?} frames={frames} entries={} palettes={} runs={} eligible={}",
        counts.entries, counts.palettes, counts.runs, counts.eligible
    );
    counts
}

fn layouts() -> [(&'static str, [Apply; 4]); 3] {
    [
        ("runtime_control_aaaa", [apply_before_runs; 4]),
        (
            "runtime_control_aabb",
            [
                apply_before_runs,
                apply_before_runs,
                apply_delta,
                apply_delta,
            ],
        ),
        (
            "runtime_control_bbaa",
            [
                apply_delta,
                apply_delta,
                apply_before_runs,
                apply_before_runs,
            ],
        ),
    ]
}

#[test]
fn runtime_palette_controls_prove_no_aligned_run_invocations() {
    for colors in [Some(3), Some(16), None] {
        let count = inspect_modes(Scene::DenseVariedPalette, colors, 4);
        assert!(count.entries > 0);
        assert_eq!(count.palettes, count.entries);
        assert_eq!((count.runs, count.eligible), (0, 0));
    }
    let count = inspect_modes(Scene::DenseRuns, None, 4);
    assert!(count.entries > 0);
    assert_eq!(count.palettes, 0);
    assert_eq!((count.runs, count.eligible), (count.entries, count.entries));
    for (_, arms) in layouts() {
        for colors in [Some(3), Some(16)] {
            comparison_with(
                "runtime_control_smoke",
                Scene::DenseVariedPalette,
                colors,
                2,
                1,
                arms,
            );
        }
    }
}

#[test]
#[ignore = "explicit local generated balanced integrated palette controls"]
fn compact_runtime_palette_control_matrix() {
    const FRAMES: usize = 32;
    const TRIALS: usize = 3;
    for colors in [Some(3), Some(16), None] {
        let counts = inspect_modes(Scene::DenseVariedPalette, colors, FRAMES);
        assert_eq!(counts.palettes, counts.entries);
        assert_eq!((counts.runs, counts.eligible), (0, 0));
    }
    let counts = inspect_modes(Scene::DenseRuns, None, FRAMES);
    assert_eq!(
        (counts.runs, counts.eligible),
        (counts.entries, counts.entries)
    );
    for (suite, arms) in layouts() {
        for colors in [Some(3), Some(16)] {
            comparison_with(
                suite,
                Scene::DenseVariedPalette,
                colors,
                FRAMES,
                TRIALS,
                arms,
            );
        }
        pipeline_comparison_with(suite, Scene::DenseVariedPalette, FRAMES, TRIALS, arms);
        pipeline_comparison_with(suite, Scene::DenseRuns, FRAMES, TRIALS, arms);
    }
}
