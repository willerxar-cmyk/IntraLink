//! Generated local palette-construction comparison. No production codec changes.
use super::*;

type Builder = fn(&[u8]) -> Option<Palette>;
const EMPTY: u32 = u32::MAX;
const SLOTS: usize = 32;
const KEY_MASK: u32 = 0x00FF_FFFF;

// Preserve the existing verified two-color prefix and first-occurrence
// ordering. The alternative lookup only handles the unclassified suffix.
fn prefix(rgb: &[u8]) -> (Palette, usize) {
    let (pixels, _) = rgb.as_chunks::<3>();
    if let Some((first, second)) = probe_two_color_pair(rgb) {
        let mut palette = init_two_color_palette(pixels.len(), first, second);
        let done = classify_two_color_prefix(pixels, &mut palette);
        (palette, done)
    } else {
        (
            Palette {
                colors: [[0; 3]; MAX_COLORS],
                indices: [0; MAX_PIXELS],
                count: 0,
                pixels: pixels.len(),
            },
            0,
        )
    }
}

fn key([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

#[inline(never)]
fn linear(rgb: &[u8]) -> Option<Palette> {
    let (mut palette, done) = prefix(rgb);
    if done == palette.pixels {
        return (palette.count >= 2).then_some(palette);
    }
    let mut keys = [EMPTY; MAX_COLORS];
    for (slot, &color) in keys.iter_mut().zip(&palette.colors[..palette.count]) {
        *slot = key(color);
    }
    let (pixels, _) = rgb.as_chunks::<3>();
    for (i, &color) in pixels.iter().enumerate().skip(done) {
        let packed = key(color);
        let index = if let Some(index) = keys.iter().position(|&entry| entry == packed) {
            index
        } else {
            if palette.count == MAX_COLORS {
                return None;
            }
            let index = palette.count;
            keys[index] = packed;
            palette.colors[index] = color;
            palette.count += 1;
            index
        };
        palette.indices[i] = index as u8;
    }
    (palette.count >= 2).then_some(palette)
}

fn bucket(value: u32) -> usize {
    ((value ^ (value >> 11)).wrapping_mul(0x9E37_79B9) >> 27) as usize
}

// At most 16 occupied entries in a 32-slot table. Each entry stores its
// exact 24-bit RGB key and original palette index. No approximate matching.
fn find_slot(table: &[u32; SLOTS], packed: u32) -> (usize, Option<usize>) {
    let start = bucket(packed);
    for offset in 0..=MAX_COLORS {
        let slot = (start + offset) % SLOTS;
        let entry = table[slot];
        if entry == EMPTY {
            return (slot, None);
        }
        if entry & KEY_MASK == packed {
            return (slot, Some((entry >> 24) as usize));
        }
    }
    unreachable!("bounded half-full local palette table")
}

#[inline(never)]
fn table(rgb: &[u8]) -> Option<Palette> {
    let (mut palette, done) = prefix(rgb);
    if done == palette.pixels {
        return (palette.count >= 2).then_some(palette);
    }
    let mut lookup = [EMPTY; SLOTS];
    for (index, &color) in palette.colors[..palette.count].iter().enumerate() {
        let packed = key(color);
        let (slot, found) = find_slot(&lookup, packed);
        assert!(found.is_none());
        lookup[slot] = packed | ((index as u32) << 24);
    }
    let (pixels, _) = rgb.as_chunks::<3>();
    for (i, &color) in pixels.iter().enumerate().skip(done) {
        let packed = key(color);
        let (slot, found) = find_slot(&lookup, packed);
        let index = if let Some(index) = found {
            index
        } else {
            if palette.count == MAX_COLORS {
                return None;
            }
            let index = palette.count;
            lookup[slot] = packed | ((index as u32) << 24);
            palette.colors[index] = color;
            palette.count += 1;
            index
        };
        palette.indices[i] = index as u8;
    }
    (palette.count >= 2).then_some(palette)
}

fn assert_palette(actual: &Option<Palette>, expected: &Option<Palette>) {
    match (actual, expected) {
        (None, None) => (),
        (Some(a), Some(b)) => {
            assert_eq!(a.count, b.count);
            assert_eq!(a.pixels, b.pixels);
            assert_eq!(a.colors[..a.count], b.colors[..b.count]);
            assert_eq!(a.indices[..a.pixels], b.indices[..b.pixels]);
        }
        _ => panic!("palette presence differs from reference"),
    }
}

#[inline(never)]
fn encode_with_builder(rgb: &[u8], out: &mut Vec<u8>, budget: usize, build: Builder) -> Option<u8> {
    debug_assert!(!rgb.is_empty() && rgb.len() <= MAX_PIXELS * 3 && rgb.len().is_multiple_of(3));
    // Avoid probing alternating or textured prefixes. This only selects
    // whether to try the fast path, never the encoding itself.
    let repeated_prefix = rgb.get(..12).is_some_and(|prefix| {
        prefix[..3] == prefix[3..6] && prefix[..3] == prefix[6..9] && prefix[..3] == prefix[9..12]
    });
    if repeated_prefix && short_runs(rgb, out, budget) {
        return Some(RUNS);
    }
    let palette = build(rgb);
    let mut mode = RAW;
    let mut size = rgb.len();
    if let Some(candidate) = &palette
        && candidate.len() < size
    {
        mode = PALETTE;
        size = candidate.len();
    }
    // Stop counting runs as soon as they cannot beat the best candidate.
    // In particular, alternating text pixels need not be scanned twice.
    let proven = palette
        .as_ref()
        .filter(|p| p.count == 2 && p.pixels >= 256)
        .and_then(|p| qualification_binary_run_cutoff(&p.indices[..p.pixels], size, budget));
    let runs = proven.unwrap_or_else(|| {
        let mut runs = 0usize;
        for_runs(rgb, |_, _| {
            runs += 1;
            let length = 2 + 4 * runs;
            length < size && length <= budget
        });
        runs
    });
    let runs_len = 2 + 4 * runs;
    if runs_len < size && runs_len <= budget {
        mode = RUNS;
        size = runs_len;
    }
    if size > budget {
        return None;
    }
    match mode {
        RUNS => {
            out.extend_from_slice(&(runs as u16).to_be_bytes());
            for_runs(rgb, |len, color| {
                out.push(len);
                out.extend_from_slice(color);
                true
            });
        }
        PALETTE => multibit_writer::<true>(palette.as_ref()?, out),
        _ => out.extend_from_slice(rgb),
    }
    Some(mode)
}

fn reference_encoder(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_builder(rgb, out, budget, Palette::build)
}
fn linear_encoder(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_builder(rgb, out, budget, linear)
}
fn table_encoder(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_builder(rgb, out, budget, table)
}

const BUILDERS: [Builder; 4] = [Palette::build, Palette::build, linear, table];
const ENCODERS: [Encoder; 4] = [
    reference_encoder,
    reference_encoder,
    linear_encoder,
    table_encoder,
];

fn verify(rgb: &[u8]) {
    let expected = Palette::build(rgb);
    for build in [linear as Builder, table] {
        assert_palette(&build(rgb), &expected);
    }
    let mut full = Vec::new();
    let mode = encode(rgb, &mut full, MAX_PIXELS * 3).unwrap();
    for budget in [
        0,
        7,
        full.len().saturating_sub(1),
        full.len(),
        MAX_PIXELS * 3,
    ] {
        let mut expected = vec![0xA5];
        let result = encode(rgb, &mut expected, budget);
        for method in ENCODERS {
            let mut actual = vec![0xA5];
            assert_eq!(method(rgb, &mut actual, budget), result);
            assert_eq!(actual, expected);
        }
    }
    if mode != RAW {
        let mut pixels = vec![0; rgb.len() / 3];
        assert_eq!(validate(mode, &full, pixels.len()), Some(full.len()));
        decode(mode, &full, &mut pixels);
        assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
    }
}

#[test]
fn multicolor_builders_preserve_cardinality_order_and_boundaries() {
    for n in [
        1, 2, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64, 95, 96, 255, 256, 257, 767, 1023, 1024,
    ] {
        for count in 1..=17 {
            for seed in [0, 17, 257] {
                let rgb: Vec<_> = (0..n)
                    .flat_map(|i| {
                        color(
                            seed * 257
                                + if i < count {
                                    i
                                } else {
                                    varied(seed, i) % count
                                },
                        )
                    })
                    .collect();
                verify(&rgb);
            }
        }
    }
    for (kind, count) in CASES {
        let tiles = if matches!(kind, "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        for rgb in tiles {
            verify(&rgb);
        }
    }
}

#[test]
fn multicolor_table_preserves_exact_keys_for_repeated_local_colors() {
    // Deliberately grouped local colors exercise ordinary table collisions.
    let mut colors = Vec::new();
    for i in 0..4096 {
        let c = color(i);
        if bucket(key(c)) == 0 {
            colors.push(c);
            if colors.len() == 17 {
                break;
            }
        }
    }
    assert_eq!(colors.len(), 17);
    for count in 1..=17 {
        let rgb: Vec<_> = (0..MAX_PIXELS)
            .flat_map(|i| {
                colors[if i < count {
                    i
                } else {
                    varied(count, i) % count
                }]
            })
            .collect();
        verify(&rgb);
    }
    let rgb: Vec<_> = (0..MAX_PIXELS)
        .flat_map(|i| [[0, 0, 0], [255, 255, 255], [255, 0, 255], [0, 255, 255]][i % 4])
        .collect();
    verify(&rgb);
}

fn compare_builders(kind: &str, count: usize, tiles: &[Vec<u8>]) {
    const BATCH: usize = 64;
    const BATCHES: usize = 64;
    let expected: Vec<_> = tiles.iter().map(|rgb| Palette::build(rgb)).collect();
    let mut outputs: Vec<Option<Palette>> = (0..BATCH).map(|_| None).collect();
    let mut times: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
    let mut pixels = 0usize;
    for trial in 0..4 {
        let mut elapsed = [Duration::ZERO; 4];
        for batch in 0..BATCHES {
            let start_index = batch * BATCH % tiles.len();
            let input = &tiles[start_index..start_index + BATCH];
            let reference = &expected[start_index..start_index + BATCH];
            for step in 0..4 {
                let arm = (step + trial + batch) % 4;
                let build = black_box(BUILDERS[arm]);
                let start = Instant::now();
                for (rgb, out) in input.iter().zip(&mut outputs) {
                    *out = build(black_box(rgb));
                }
                elapsed[arm] += start.elapsed();
                for (result, expected) in outputs.iter().zip(reference) {
                    assert_palette(result, expected);
                }
                pixels += input.iter().map(|rgb| rgb.len() / 3).sum::<usize>();
            }
        }
        for (samples, elapsed) in times.iter_mut().zip(elapsed) {
            samples.push(elapsed.as_secs_f64() * 1000.0);
        }
    }
    for (arm, samples) in times.iter_mut().enumerate() {
        println!(
            "COMPACT_MULTICOLOR_BUILD_TRIALS kind={kind} colors={count} arm={arm} ms={samples:?}"
        );
        samples.sort_by(f64::total_cmp);
        println!(
            "COMPACT_MULTICOLOR_BUILD kind={kind} colors={count} arm={arm} tiles_per_trial={} median_ms={:.3}",
            BATCH * BATCHES,
            (samples[1] + samples[2]) / 2.0
        );
    }
    println!(
        "COMPACT_MULTICOLOR_BUILD_CHECK kind={kind} colors={count} pixels={pixels} exact_palette=true"
    );
}

#[test]
#[ignore = "explicit generated local multi-color palette builder and shared encoder comparison"]
fn compact_multicolor_builder_balanced_ab() {
    for (kind, count) in
        CASES
            .into_iter()
            .chain([("late", 3), ("late", 17), ("small", 2), ("varied", 257)])
    {
        let tiles = if matches!(kind, "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        compare_builders(kind, count, &tiles);
        compare(
            "multicolor_shared_encoder",
            kind,
            count,
            &tiles,
            64,
            ENCODERS,
        );
    }
}

#[path = "compact_adaptive_build_qualification.rs"]
mod adaptive_build_qualification;
