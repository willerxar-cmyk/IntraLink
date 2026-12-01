//! Local generated canvas comparison with equal validation and tile traversal.
use super::*;
use std::hint::black_box;

type Decoder = fn(u8, &[u8], &mut [u32]);

fn apply_with_decoder(
    cfg: VideoConfig,
    data: &[u8],
    pixels: &mut [u32],
    decoder: Decoder,
) -> Result<(), DeltaError> {
    let grid = Grid::new(cfg);
    assert_eq!(pixels.len(), grid.pixels());
    walk(grid, true, TILE_TAG, data, |_, _, _| {})?;
    let full = data[1..3] == (grid.count as u16).to_be_bytes();
    if full {
        apply_rows_with::<true>(grid, data, pixels, decoder)
    } else {
        apply_rows_with::<false>(grid, data, pixels, decoder)
    }
}

#[inline(never)]
fn apply_rows_with<const REUSE: bool>(
    grid: Grid,
    data: &[u8],
    pixels: &mut [u32],
    decoder: Decoder,
) -> Result<(), DeltaError> {
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(grid, true, TILE_TAG, data, |tile, mode, colors| {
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
            decoder(mode, colors, &mut scratch[..tile.width * tile.height]);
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

fn generate_controls(grid: Grid, rgb: &mut [u8], colors: usize, phase: u8) {
    for (i, pixel) in rgb.chunks_exact_mut(3).enumerate() {
        let y = i / grid.width;
        let x = i % grid.width;
        // All rows vary, all tiles use the full requested palette.
        let index = (x + y * 7 + y / 3) % colors;
        pixel.copy_from_slice(&[phase, index as u8 * 13, 37]);
    }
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
    let reference = compact::one_bit_qualification::reference_decode;
    let methods: [Decoder; 3] = [reference, reference, compact::decode];
    let mut totals: [Vec<f64>; 3] = std::array::from_fn(|_| Vec::with_capacity(trials));
    for trial in 0..trials {
        let mut previous = vec![0; grid.pixels() * 3];
        let mut current = previous.clone();
        let mut prior_pixels = vec![0; grid.pixels()];
        let mut canvas = prior_pixels.clone();
        let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
        let mut elapsed = [Duration::ZERO; 3];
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
            // Restore the same verified prior state into the same allocation
            // outside every timer, avoiding different page placement per arm.
            for step in 0..3 {
                let index = (frame + trial + step) % 3;
                canvas.copy_from_slice(&prior_pixels);
                let clock = Instant::now();
                apply_with_decoder(
                    cfg,
                    black_box(&data),
                    black_box(&mut canvas),
                    black_box(methods[index]),
                )
                .unwrap();
                elapsed[index] += clock.elapsed();
                exact_pixels(&current, &canvas);
            }
            prior_pixels.copy_from_slice(&canvas);
            std::mem::swap(&mut previous, &mut current);
        }
        let ms = elapsed.map(millis);
        for (samples, time) in totals.iter_mut().zip(ms) {
            samples.push(time);
        }
        println!(
            "COMPACT_ONE_BIT_CANVAS_TRIAL scene={scene:?} colors={colors:?} height={} trial={trial} frames={frames} bytes={bytes} ms={ms:?} checked_pixels={}",
            cfg.height(),
            frames * grid.pixels() * 3
        );
    }
    let medians = totals.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    });
    println!(
        "COMPACT_ONE_BIT_CANVAS_AB scene={scene:?} colors={colors:?} height={} frames={frames} reference_a_ms={:.3} reference_b_ms={:.3} current_ms={:.3} exact_pixels=true",
        cfg.height(),
        medians[0],
        medians[1],
        medians[2]
    );
}

#[test]
fn compact_one_bit_canvas_generated_equivalence() {
    for scene in ISOLATED_SCENES {
        comparison(scene, None, 3, 1);
    }
    for count in [3, 4, 8, 16] {
        comparison(Scene::DenseVariedPalette, Some(count), 3, 1);
    }
}

#[test]
#[ignore = "explicit balanced generated canvas A/A and A/B"]
fn compact_one_bit_canvas_balanced_ab() {
    for scene in ISOLATED_SCENES {
        comparison(scene, None, 60, 3);
    }
    for count in [3, 4, 8, 16] {
        comparison(Scene::DenseVariedPalette, Some(count), 60, 3);
    }
}

#[path = "direct_canvas_qualification.rs"]
mod direct_canvas_qualification;
