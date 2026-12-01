//! Diagnostic controls for the held one-entry palette-table cache.
//! Isolate cache lookup from expansion code generation with a shared kernel.
use super::*;

#[inline(never)]
fn expand_shared(table: &[[u32; 4]; 16], packed: &[u8], pixels: &mut [u32], stride: usize) {
    for (row, packed_row) in pixels.chunks_mut(stride).zip(packed.chunks_exact(4)) {
        let (groups, _) = row[..TILE_EDGE].as_chunks_mut::<8>();
        for (&byte, group) in packed_row.iter().zip(groups) {
            group[..4].copy_from_slice(&table[usize::from(byte >> 4)]);
            group[4..].copy_from_slice(&table[usize::from(byte & 15)]);
        }
    }
}

#[inline(never)]
fn shared_uncached_rows(
    tile: Tile,
    data: &[u8],
    pixels: &mut [u32],
    stride: usize,
    _cache: &mut PaletteTable,
) -> bool {
    if tile.width != TILE_EDGE || tile.height < 8 || data[0] != 2 {
        return false;
    }
    let colors = [rgb32(&data[1..4]), rgb32(&data[4..7])];
    let table = std::array::from_fn(|n| std::array::from_fn(|i| colors[(n >> (3 - i)) & 1]));
    expand_shared(&table, &data[7..], pixels, stride);
    true
}

#[inline(never)]
fn shared_cached_rows(
    tile: Tile,
    data: &[u8],
    pixels: &mut [u32],
    stride: usize,
    cache: &mut PaletteTable,
) -> bool {
    if tile.width != TILE_EDGE || tile.height < 8 || data[0] != 2 {
        return false;
    }
    let colors = [rgb32(&data[1..4]), rgb32(&data[4..7])];
    cache.update(colors);
    expand_shared(&cache.table, &data[7..], pixels, stride);
    true
}

fn shared_uncached(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_cache_experiment(cfg, data, pixels, shared_uncached_rows)
}

fn shared_cached(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_cache_experiment(cfg, data, pixels, shared_cached_rows)
}

#[test]
fn shared_palette_kernel_is_exact_for_all_bytes_and_cache_misses() {
    let stride = TILE_EDGE + 11;
    let mut cache = PaletteTable::default();
    for height in 1..=TILE_EDGE {
        let tile = Tile {
            x: 0,
            y: 0,
            width: TILE_EDGE,
            height,
        };
        for byte in 0u8..=255 {
            // Unique adjacent ordered pairs, followed by an exact reuse and a swap.
            let colors = [
                u32::from(byte) | 0x123400,
                u32::from(byte) | 0xabcdef00 & 0xffffff,
            ];
            for pair in [colors, colors, [colors[1], colors[0]]] {
                let mut data = vec![2];
                for color in pair {
                    data.extend_from_slice(&color.to_be_bytes()[1..]);
                }
                data.extend((0..height * 4).map(|i| byte.wrapping_add(i as u8)));
                let prior = vec![u32::MAX; stride * height + 5];
                let mut expected = prior.clone();
                if height >= 8 {
                    for y in 0..height {
                        for x in 0..TILE_EDGE {
                            expected[y * stride + x] =
                                pair[usize::from((data[7 + y * 4 + x / 8] >> (7 - x % 8)) & 1)];
                        }
                    }
                }
                for method in [shared_uncached_rows as CacheDirect, shared_cached_rows] {
                    let mut actual = prior.clone();
                    assert_eq!(
                        method(tile, &data, &mut actual, stride, &mut cache),
                        height >= 8
                    );
                    assert_eq!(actual, expected);
                }
            }
        }
    }
    for (width, height, data) in [
        (31, 32, vec![2]),
        (32, 7, vec![2]),
        (32, 32, vec![3]),
        (32, 32, vec![16]),
    ] {
        let tile = Tile {
            x: 0,
            y: 0,
            width,
            height,
        };
        for method in [shared_uncached_rows as CacheDirect, shared_cached_rows] {
            let mut actual = vec![u32::MAX; stride * height];
            let key = cache.key;
            assert!(!method(tile, &data, &mut actual, stride, &mut cache));
            assert!(actual.iter().all(|&p| p == u32::MAX));
            assert_eq!(cache.key, key);
        }
    }
}

#[test]
fn shared_palette_caller_preserves_invalid_record_atomicity() {
    let cfg = config();
    let grid = Grid::new(cfg);
    let previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    for ordinal in 0..grid.count {
        paint(
            grid,
            &mut current,
            grid.tile(ordinal),
            (ordinal % 251) as u8,
            Scene::DenseVariedPalette,
            ordinal,
        );
    }
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    assert_eq!(
        encode_delta(cfg, &previous, &current, &mut data, MAX_DELTA_BYTES),
        Ok(Delta::Encoded)
    );
    let prior = vec![0; grid.pixels()];
    let mut expected = prior.clone();
    apply_delta(cfg, &data, &mut expected).unwrap();
    exact_pixels(&current, &expected);
    let mut malformed = data.clone();
    malformed.push(0);
    for method in [shared_uncached as Apply, shared_cached] {
        let mut actual = prior.clone();
        method(cfg, &data, &mut actual).unwrap();
        assert_eq!(actual, expected);
        for record in [&data[..data.len() - 1], &malformed] {
            let mut actual = prior.clone();
            assert_eq!(method(cfg, record, &mut actual), Err(DeltaError::Malformed));
            assert_eq!(actual, prior);
        }
    }
}

fn inspect_540p_cache(colors: usize, frames: usize) {
    let cfg = VideoConfig::new(540, 60, 75, 120)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut eligible = 0;
    let mut hits = 0;
    let mut swaps = 0;
    let mut rebuilds = 0;
    for frame in 1..=frames {
        generate_controls(grid, &mut current, colors, frame as u8);
        assert_eq!(
            encode_delta(cfg, &previous, &current, &mut data, MAX_DELTA_BYTES),
            Ok(Delta::Encoded)
        );
        if data[1..3] == (grid.count as u16).to_be_bytes() {
            let mut cache = PaletteTable::default();
            walk(grid, true, TILE_TAG, &data, |tile, mode, payload| {
                if mode != compact::PALETTE
                    || tile.width != TILE_EDGE
                    || tile.height < 8
                    || payload[0] != 2
                {
                    return;
                }
                let packed = &payload[7..];
                if packed
                    .chunks_exact(4)
                    .enumerate()
                    .all(|(i, row)| row == &packed[(i % 2) * 4..(i % 2 + 1) * 4])
                {
                    return;
                }
                eligible += 1;
                let key = [rgb32(&payload[1..4]), rgb32(&payload[4..7])];
                if cache.key == Some(key) {
                    hits += 1;
                } else {
                    if cache.key == Some([key[1], key[0]]) {
                        swaps += 1;
                    }
                    rebuilds += 1;
                }
                cache.update(key);
            })
            .unwrap();
        }
        std::mem::swap(&mut previous, &mut current);
    }
    assert_eq!(hits + rebuilds, eligible);
    assert!(swaps <= rebuilds);
    if colors != 2 {
        assert_eq!(eligible, 0);
    }
    println!(
        "COMPACT_CACHE_540P colors={colors} frames={frames} eligible={eligible} hits={hits} rebuilds={rebuilds} swapped_misses={swaps}"
    );
}

#[test]
#[ignore = "explicit generated palette-cache regression and shared-kernel diagnosis"]
fn compact_palette_cache_regression_matrix() {
    const FRAMES: usize = 32;
    const TRIALS: usize = 3;
    let layouts: [(&str, [Apply; 4]); 5] = [
        ("cache_original_aaaa", [apply_uncached; 4]),
        ("cache_original_aabb", cache_arms()),
        (
            "cache_original_bbaa",
            [apply_cached, apply_cached, apply_uncached, apply_uncached],
        ),
        (
            "cache_shared_aabb",
            [
                shared_uncached,
                shared_uncached,
                shared_cached,
                shared_cached,
            ],
        ),
        (
            "cache_shared_bbaa",
            [
                shared_cached,
                shared_cached,
                shared_uncached,
                shared_uncached,
            ],
        ),
    ];
    for colors in [2, 3, 16] {
        inspect_540p_cache(colors, FRAMES);
        for (suite, arms) in layouts {
            comparison_with(
                suite,
                Scene::DenseVariedPalette,
                Some(colors),
                FRAMES,
                TRIALS,
                arms,
            );
        }
    }
    for (suite, arms) in layouts {
        pipeline_comparison_with(suite, Scene::DenseVariedPalette, FRAMES, TRIALS, arms);
    }
}
