//! Test-only local palette table cache experiment. No production state or format changes.
use super::*;

#[derive(Default)]
struct PaletteTable {
    key: Option<[u32; 2]>,
    table: [[u32; 4]; 16],
}

impl PaletteTable {
    // Returns true only when rebuilding the expansion table.
    fn update(&mut self, colors: [u32; 2]) -> bool {
        if self.key == Some(colors) {
            return false;
        }
        self.key = Some(colors);
        self.table = std::array::from_fn(|n| std::array::from_fn(|i| colors[(n >> (3 - i)) & 1]));
        true
    }
}

#[test]
fn ordered_palette_table_reuses_only_exact_pairs() {
    let mut cache = PaletteTable::default();
    let first = [0x12_3456, 0xab_cdef];
    let swapped = [first[1], first[0]];
    let changed = [first[0], 0x00_0000];
    for (colors, rebuilt) in [
        (first, true),
        (first, false),
        (swapped, true),
        (swapped, false),
        (changed, true),
        (changed, false),
        (first, true),
    ] {
        assert_eq!(cache.update(colors), rebuilt);
        assert_eq!(cache.key, Some(colors));
        for nibble in 0..16usize {
            let expected = [
                colors[(nibble >> 3) & 1],
                colors[(nibble >> 2) & 1],
                colors[(nibble >> 1) & 1],
                colors[nibble & 1],
            ];
            assert_eq!(cache.table[nibble], expected);
        }
    }
}

// Both alternatives use the same full-record validation and application caller.
type CacheDirect = fn(Tile, &[u8], &mut [u32], usize, &mut PaletteTable) -> bool;

#[inline(never)]
fn uncached_rows(
    tile: Tile,
    data: &[u8],
    pixels: &mut [u32],
    stride: usize,
    _cache: &mut PaletteTable,
) -> bool {
    compact::try_decode_one_bit_rows(tile, data, pixels, stride)
}

#[inline(never)]
fn cached_rows(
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
    for (row, packed) in pixels.chunks_mut(stride).zip(data[7..].chunks_exact(4)) {
        let (groups, _) = row[..TILE_EDGE].as_chunks_mut::<8>();
        for (&byte, group) in packed.iter().zip(groups) {
            group[..4].copy_from_slice(&cache.table[usize::from(byte >> 4)]);
            group[4..].copy_from_slice(&cache.table[usize::from(byte & 15)]);
        }
    }
    true
}

#[test]
fn cached_palette_rows_preserve_exact_pixels_and_neighbor_sentinels() {
    let mut cache = PaletteTable::default();
    let stride = TILE_EDGE + 11;
    for height in 1..=TILE_EDGE {
        for colors in [
            [0x12_3456u32, 0xab_cdef],
            [0x12_3456, 0xab_cdef],
            [0xab_cdef, 0x12_3456],
            [0x00_0000, 0xff_ffff],
        ] {
            let tile = Tile {
                x: 0,
                y: 0,
                width: TILE_EDGE,
                height,
            };
            for pattern in 0u8..=255 {
                let mut data = vec![2];
                for color in colors {
                    data.extend_from_slice(&color.to_be_bytes()[1..]);
                }
                data.extend((0..height * 4).map(|i| pattern.wrapping_add(i as u8)));
                assert_eq!(
                    compact::validate(compact::PALETTE, &data, TILE_EDGE * height),
                    Some(data.len())
                );
                let mut canvas = vec![u32::MAX; stride * height + 5];
                let mut expected = canvas.clone();
                if height >= 8 {
                    for row in 0..height {
                        for x in 0..TILE_EDGE {
                            let byte = data[7 + row * 4 + x / 8];
                            expected[row * stride + x] =
                                colors[usize::from((byte >> (7 - x % 8)) & 1)];
                        }
                    }
                }
                let before = cache.key;
                assert_eq!(
                    cached_rows(tile, &data, &mut canvas, stride, &mut cache),
                    height >= 8
                );
                assert_eq!(canvas, expected);
                if height < 8 {
                    assert_eq!(cache.key, before);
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
        let mut pixels = vec![u32::MAX; stride * height];
        let before = cache.key;
        assert!(!cached_rows(tile, &data, &mut pixels, stride, &mut cache));
        assert!(pixels.iter().all(|&p| p == u32::MAX));
        assert_eq!(cache.key, before);
    }
}

#[inline(never)]
fn apply_cache_experiment(
    cfg: VideoConfig,
    data: &[u8],
    pixels: &mut [u32],
    direct: CacheDirect,
) -> Result<(), DeltaError> {
    if !cfg.mode().supports_tiles() {
        return Err(DeltaError::Mode);
    }
    let grid = Grid::new(cfg);
    if pixels.len() != grid.pixels() {
        return Err(DeltaError::Dimensions);
    }
    let compact_enabled = cfg.mode().supports_compact();
    walk(grid, compact_enabled, TILE_TAG, data, |_, _, _| {})?;
    if compact_enabled && data[1..3] == (grid.count as u16).to_be_bytes() {
        apply_cache_rows::<true>(grid, compact_enabled, data, pixels, direct)
    } else {
        apply_cache_rows::<false>(grid, compact_enabled, data, pixels, direct)
    }
}

#[inline(never)]
fn apply_cache_rows<const REUSE: bool>(
    grid: Grid,
    compact_enabled: bool,
    data: &[u8],
    pixels: &mut [u32],
    direct: CacheDirect,
) -> Result<(), DeltaError> {
    let mut cache = PaletteTable::default();
    let mut scratch = [0u32; TILE_EDGE * TILE_EDGE];
    walk(
        grid,
        compact_enabled,
        TILE_TAG,
        data,
        |tile, mode, colors| {
            if REUSE && mode == compact::PALETTE && tile.width == TILE_EDGE {
                let start = tile.y * grid.width + tile.x;
                let end = start + (tile.height - 1) * grid.width + tile.width;
                let target = &mut pixels[start..end];
                if compact::try_decode_repeated_palette_rows(colors, target, grid.width)
                    || direct(tile, colors, target, grid.width, &mut cache)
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
        },
    )
}

fn apply_uncached(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_cache_experiment(cfg, data, pixels, uncached_rows)
}

fn apply_cached(cfg: VideoConfig, data: &[u8], pixels: &mut [u32]) -> Result<(), DeltaError> {
    apply_cache_experiment(cfg, data, pixels, cached_rows)
}

fn cache_arms() -> [Apply; 4] {
    [apply_uncached, apply_uncached, apply_cached, apply_cached]
}

#[test]
fn palette_cache_canvas_preserves_changes_swaps_and_atomic_failure() {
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
    let mut actual = prior.clone();
    apply_delta(cfg, &data, &mut actual).unwrap();
    exact_pixels(&current, &actual);
    for arm in [apply_uncached as Apply, apply_cached] {
        let mut canvas = prior.clone();
        arm(cfg, &data, &mut canvas).unwrap();
        assert_eq!(canvas, actual);
        let mut malformed = data.clone();
        malformed.push(0);
        for record in [&data[..data.len() - 1], &malformed] {
            let mut canvas = prior.clone();
            assert_eq!(arm(cfg, record, &mut canvas), Err(DeltaError::Malformed));
            assert_eq!(canvas, prior);
        }
    }
}

fn inspect_cache_opportunities(scene: Scene, frames: usize) {
    let cfg = config();
    let grid = Grid::new(cfg);
    let mut previous = vec![0; grid.pixels() * 3];
    let mut current = previous.clone();
    let mut data = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut eligible = 0;
    let mut rebuilds = 0;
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
                let repeated = packed
                    .chunks_exact(4)
                    .enumerate()
                    .all(|(i, row)| row == &packed[(i % 2) * 4..(i % 2 + 1) * 4]);
                if !repeated {
                    eligible += 1;
                    rebuilds +=
                        usize::from(cache.update([rgb32(&payload[1..4]), rgb32(&payload[4..7])]));
                }
            })
            .unwrap();
        }
        std::mem::swap(&mut previous, &mut current);
    }
    assert!(rebuilds <= eligible);
    println!(
        "COMPACT_PALETTE_CACHE scene={scene:?} frames={frames} eligible={eligible} rebuilds={rebuilds} hits={} cache_bytes={}",
        eligible - rebuilds,
        std::mem::size_of::<PaletteTable>()
    );
}

#[test]
#[ignore = "explicit local generated palette-table cache comparison"]
fn compact_palette_table_cache_ab() {
    const FRAMES: usize = 32;
    const TRIALS: usize = 3;
    for scene in [Scene::DenseVariedPalette, Scene::DensePalette, Scene::Mixed] {
        inspect_cache_opportunities(scene, FRAMES);
        pipeline_comparison_with("palette_cache", scene, FRAMES, TRIALS, cache_arms());
    }
    for colors in [2, 3, 16] {
        comparison_with(
            "palette_cache_control",
            Scene::DenseVariedPalette,
            Some(colors),
            FRAMES,
            TRIALS,
            cache_arms(),
        );
    }
}

#[path = "palette_cache_diagnosis.rs"]
mod palette_cache_diagnosis;
