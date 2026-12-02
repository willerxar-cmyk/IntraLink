//! Local generated RGB qualification of adaptive palette selection.
use super::*;

fn early_third(pixels: &[[u8; 3]]) -> bool {
    let first = pixels[0];
    let Some(second) = pixels.iter().copied().find(|&c| c != first) else {
        return false;
    };
    pixels.iter().any(|&c| c != first && c != second)
}

// The caller has already selected the general construction path.
// Initialize the palette once, without materializing a second large prefix.
#[inline(never)]
fn table_general(pixels: &[[u8; 3]]) -> Option<Palette> {
    let mut palette = Palette {
        colors: [[0; 3]; MAX_COLORS],
        indices: [0; MAX_PIXELS],
        count: 0,
        pixels: pixels.len(),
    };
    let mut lookup = [EMPTY; SLOTS];
    for (i, &color) in pixels.iter().enumerate() {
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

// B: large tiles lacking the normal two-color probe use the table.
// C: additionally require three distinct colors in the first 16 pixels.
// The successful probe and suffix use the unchanged reference classifier.
#[inline(never)]
fn adaptive<const EARLY: bool>(rgb: &[u8]) -> Option<Palette> {
    if rgb.len() < 256 * 3 {
        return Palette::build(rgb);
    }
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        let (pixels, _) = rgb.as_chunks::<3>();
        if EARLY && !early_third(&pixels[..16]) {
            return Palette::build_legacy(rgb);
        }
        return table_general(pixels);
    };
    let (pixels, _) = rgb.as_chunks::<3>();
    let mut palette = init_two_color_palette(pixels.len(), first, second);
    let processed = classify_two_color_prefix(pixels, &mut palette);
    // The pair is established in the verified first 16 pixels even if
    // the first complete group failed; its first-occurrence order is fixed.
    for (i, &color) in pixels.iter().enumerate().skip(processed) {
        let index = match palette.colors[..palette.count]
            .iter()
            .position(|entry| *entry == color)
        {
            Some(index) => index,
            None if palette.count < MAX_COLORS => {
                let index = palette.count;
                palette.colors[index] = color;
                palette.count += 1;
                index
            }
            None => return None,
        };
        palette.indices[i] = index as u8;
    }
    Some(palette)
}

fn broad(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_builder(rgb, out, budget, adaptive::<false>)
}
fn restricted(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_builder(rgb, out, budget, adaptive::<true>)
}

const BUILDERS: [Builder; 4] = [
    Palette::build,
    Palette::build,
    adaptive::<false>,
    adaptive::<true>,
];
const ENCODERS: [Encoder; 4] = [reference_encoder, reference_encoder, broad, restricted];

fn parity(rgb: &[u8]) {
    let reference = Palette::build(rgb);
    for builder in BUILDERS {
        assert_palette(&builder(rgb), &reference);
    }
    let mut full = Vec::new();
    let mode = encode(rgb, &mut full, MAX_PIXELS * 3).unwrap();
    for budget in [
        0,
        1,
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
    if mode == RAW {
        assert_eq!(full, rgb);
    } else {
        let mut pixels = vec![0; rgb.len() / 3];
        assert_eq!(validate(mode, &full, pixels.len()), Some(full.len()));
        decode(mode, &full, &mut pixels);
        assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
    }
}

#[test]
fn adaptive_palette_selection_preserves_all_thresholds_and_late_colors() {
    for n in [
        1, 2, 15, 16, 17, 31, 32, 33, 95, 96, 255, 256, 257, 511, 767, 1023, 1024,
    ] {
        for count in [1, 2, 3, 4, 5, 8, 16, 17] {
            for first_extra in [0, 7, 8, 15, 16, 31, n / 2, n - 1] {
                let rgb: Vec<_> = (0..n)
                    .flat_map(|i| {
                        let index = if i < first_extra {
                            (i / 3) % count.min(2)
                        } else {
                            (i - first_extra + 2) % count
                        };
                        color(index)
                    })
                    .collect();
                parity(&rgb);
            }
        }
    }
}

#[test]
fn adaptive_palette_selection_preserves_existing_local_corpora() {
    for (kind, count) in CASES.into_iter().chain([
        ("late", 3),
        ("late", 17),
        ("small", 2),
        ("varied", 257),
        ("prefix", 2),
    ]) {
        let tiles = if matches!(kind, "late" | "small" | "prefix") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        for rgb in tiles {
            parity(&rgb);
        }
    }
}

fn compare_adaptive_builders(kind: &str, count: usize, tiles: &[Vec<u8>]) {
    const BATCH: usize = 64;
    const BATCHES: usize = 64;
    let reference: Vec<_> = tiles.iter().map(|rgb| Palette::build(rgb)).collect();
    let mut outputs: Vec<Option<Palette>> = (0..BATCH).map(|_| None).collect();
    let mut times: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
    let mut checked = 0usize;
    for trial in 0..4 {
        let mut elapsed = [Duration::ZERO; 4];
        for batch in 0..BATCHES {
            let start = batch * BATCH % tiles.len();
            let input = &tiles[start..start + BATCH];
            let expected = &reference[start..start + BATCH];
            for step in 0..4 {
                let arm = (step + trial + batch) % 4;
                let build = black_box(BUILDERS[arm]);
                let clock = Instant::now();
                for (rgb, out) in input.iter().zip(&mut outputs) {
                    *out = build(black_box(rgb));
                }
                elapsed[arm] += clock.elapsed();
                for (actual, expected) in outputs.iter().zip(expected) {
                    assert_palette(actual, expected);
                }
                checked += input.iter().map(|rgb| rgb.len() / 3).sum::<usize>();
            }
        }
        for (samples, total) in times.iter_mut().zip(elapsed) {
            samples.push(total.as_secs_f64() * 1000.0);
        }
    }
    let eligible = tiles
        .iter()
        .filter(|rgb| rgb.len() >= 256 * 3 && probe_two_color_pair(rgb).is_none())
        .count();
    let early = tiles
        .iter()
        .filter(|rgb| {
            rgb.len() >= 256 * 3
                && probe_two_color_pair(rgb).is_none()
                && early_third(&rgb.as_chunks::<3>().0[..16])
        })
        .count();
    println!(
        "COMPACT_ADAPTIVE_ROUTE kind={kind} colors={count} tiles={} broad={eligible} restricted={early}",
        tiles.len()
    );
    for (arm, samples) in times.iter_mut().enumerate() {
        println!("COMPACT_ADAPTIVE_TRIALS kind={kind} colors={count} arm={arm} ms={samples:?}");
        samples.sort_by(f64::total_cmp);
        println!(
            "COMPACT_ADAPTIVE_BUILD kind={kind} colors={count} arm={arm} tiles_per_trial={} median_ms={:.3}",
            BATCH * BATCHES,
            (samples[1] + samples[2]) / 2.0
        );
    }
    println!(
        "COMPACT_ADAPTIVE_CHECK kind={kind} colors={count} pixels={checked} exact_palette=true"
    );
}

#[test]
#[ignore = "explicit generated local adaptive palette builder comparison"]
fn compact_adaptive_palette_balanced_ab() {
    for (kind, count) in CASES.into_iter().chain([
        ("late", 3),
        ("late", 17),
        ("small", 2),
        ("varied", 257),
        ("prefix", 2),
    ]) {
        let tiles = if matches!(kind, "late" | "small" | "prefix") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        compare_adaptive_builders(kind, count, &tiles);
        compare("adaptive_shared_encoder", kind, count, &tiles, 64, ENCODERS);
    }
}

#[path = "compact_adaptive_dispatch_qualification.rs"]
mod dispatch_qualification;
