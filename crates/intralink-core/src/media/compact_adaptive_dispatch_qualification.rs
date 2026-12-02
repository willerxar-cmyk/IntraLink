//! Local generated tile selection cost and size-threshold qualification.
use super::*;

// Keep the selection logic identical to the shared reference, but allow the
// builder call to be specialized at compile time. No protocol/runtime edits.
#[inline(never)]
fn static_encode_impl<const STRATEGY: u8>(
    rgb: &[u8],
    out: &mut Vec<u8>,
    budget: usize,
    build: impl Fn(&[u8]) -> Option<Palette>,
) -> Option<u8> {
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
    let proven = palette.as_ref().filter(|p| p.pixels >= 256).and_then(|p| {
        let indices = &p.indices[..p.pixels];
        if p.count == 2 {
            qualification_binary_run_cutoff(indices, size, budget)
        } else if STRATEGY != 0 {
            multicolor_cutoff_qualification::prove::<STRATEGY>(indices, size, budget)
        } else {
            None
        }
    });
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

fn static_encode(
    rgb: &[u8],
    out: &mut Vec<u8>,
    budget: usize,
    build: impl Fn(&[u8]) -> Option<Palette>,
) -> Option<u8> {
    static_encode_impl::<0>(rgb, out, budget, build)
}

#[inline(never)]
fn large_builder(rgb: &[u8]) -> Option<Palette> {
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        let (pixels, _) = rgb.as_chunks::<3>();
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

fn static_reference(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    static_encode(rgb, out, budget, Palette::build)
}
fn static_adaptive(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    static_encode(rgb, out, budget, adaptive::<false>)
}
fn split<const MIN_PIXELS: usize>(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    if rgb.len() / 3 < MIN_PIXELS {
        static_reference(rgb, out, budget)
    } else {
        static_encode(rgb, out, budget, large_builder)
    }
}

const CALL_ARMS: [Encoder; 4] = [
    reference_encoder,
    static_reference,
    static_adaptive,
    split::<256>,
];
const SIZE_ARMS: [Encoder; 4] = [static_reference, split::<96>, split::<256>, split::<512>];

fn size_tiles(pixels: usize, count: usize) -> Vec<Vec<u8>> {
    (0..128)
        .map(|seed| {
            (0..pixels)
                .flat_map(|i| {
                    let index = if i < count {
                        i
                    } else {
                        varied(seed, i) % count
                    };
                    color(seed * 257 + index)
                })
                .collect()
        })
        .collect()
}

#[test]
fn adaptive_dispatch_and_size_thresholds_preserve_local_tile_bytes() {
    for n in [
        1, 2, 31, 32, 33, 95, 96, 97, 127, 255, 256, 257, 511, 512, 513, 767, 1023, 1024,
    ] {
        for count in [1, 2, 3, 4, 8, 16, 17, 257] {
            for rgb in size_tiles(n, count).into_iter().take(4) {
                let mut full = Vec::new();
                let mode = encode(&rgb, &mut full, MAX_PIXELS * 3).unwrap();
                for budget in [
                    0,
                    1,
                    7,
                    full.len().saturating_sub(1),
                    full.len(),
                    MAX_PIXELS * 3,
                ] {
                    let mut expected = vec![0xA5];
                    let result = encode(&rgb, &mut expected, budget);
                    for method in CALL_ARMS.into_iter().chain(SIZE_ARMS) {
                        let mut actual = vec![0xA5];
                        assert_eq!(method(&rgb, &mut actual, budget), result);
                        assert_eq!(actual, expected);
                    }
                }
                if mode == RAW {
                    assert_eq!(full, rgb);
                } else {
                    let mut decoded = vec![0; n];
                    assert_eq!(validate(mode, &full, n), Some(full.len()));
                    decode(mode, &full, &mut decoded);
                    assert!(decoded.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
                }
            }
        }
    }
    for (kind, count) in CASES
        .into_iter()
        .chain([("prefix", 2), ("late", 17), ("small", 2)])
    {
        let tiles = if matches!(kind, "prefix" | "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        for rgb in tiles {
            let mut expected = Vec::new();
            let result = encode(&rgb, &mut expected, MAX_PIXELS * 3);
            for method in CALL_ARMS.into_iter().chain(SIZE_ARMS) {
                let mut actual = Vec::new();
                assert_eq!(method(&rgb, &mut actual, MAX_PIXELS * 3), result);
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
#[ignore = "explicit local generated tile dispatch and size-threshold comparison"]
fn compact_adaptive_dispatch_size_matrix() {
    for n in [32, 95, 96, 255, 256, 512, 1024] {
        let kind = format!("size{n}");
        for count in [2, 4, 16, 17] {
            let tiles = size_tiles(n, count);
            compare("dispatch_size", &kind, count, &tiles, 32, CALL_ARMS);
            compare("threshold_size", &kind, count, &tiles, 32, SIZE_ARMS);
        }
    }
    for (kind, count) in [
        ("prefix", 2),
        ("late", 3),
        ("late", 16),
        ("small", 2),
        ("small", 4),
        ("varied", 2),
        ("varied", 257),
        ("runs", 4),
        ("mixed", 257),
    ] {
        let tiles = if matches!(kind, "prefix" | "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        compare("dispatch_control", kind, count, &tiles, 64, CALL_ARMS);
        compare("threshold_control", kind, count, &tiles, 64, SIZE_ARMS);
    }
}

#[path = "compact_palette_rejection_qualification.rs"]
mod rejection_qualification;

#[path = "compact_multicolor_cutoff_qualification.rs"]
mod multicolor_cutoff_qualification;

#[path = "compact_suffix_selection_qualification.rs"]
mod suffix_selection_qualification;
