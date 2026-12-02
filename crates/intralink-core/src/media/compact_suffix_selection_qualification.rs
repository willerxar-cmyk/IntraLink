//! Generated local RGB qualification of palette suffix selection.
//! The reference encoder, runtime, and payload format are unchanged.
use super::*;

// A verified binary prefix requires no further lookup. On incomplete prefixes,
// use the already classified indices and choose how to classify the suffix.
#[inline(never)]
fn suffix_builder<const MIN_SUFFIX: usize>(rgb: &[u8]) -> Option<Palette> {
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        return table_general(rgb.as_chunks::<3>().0);
    };
    let (pixels, _) = rgb.as_chunks::<3>();
    let mut palette = init_two_color_palette(pixels.len(), first, second);
    let done = classify_two_color_prefix(pixels, &mut palette);
    let remaining = &pixels[done..];
    if remaining.is_empty() {
        return Some(palette);
    }

    if remaining.len() >= MIN_SUFFIX {
        // Preserve the first-occurrence order, including a pair established
        // by the probe even when the first complete group was inconclusive.
        let mut lookup = [EMPTY; SLOTS];
        for (index, &color) in palette.colors[..palette.count].iter().enumerate() {
            let packed = key(color);
            let (slot, found) = find_slot(&lookup, packed);
            debug_assert!(found.is_none());
            lookup[slot] = packed | ((index as u32) << 24);
        }
        for (&color, dst) in remaining.iter().zip(&mut palette.indices[done..]) {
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
            *dst = index as u8;
        }
    } else {
        for (&color, dst) in remaining.iter().zip(&mut palette.indices[done..]) {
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
            *dst = index as u8;
        }
    }
    Some(palette)
}

fn reference(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    if rgb.len() / 3 < 256 {
        static_reference(rgb, out, budget)
    } else {
        static_encode_impl::<2>(rgb, out, budget, large_builder)
    }
}

fn alternative<const MIN_SUFFIX: usize>(
    rgb: &[u8],
    out: &mut Vec<u8>,
    budget: usize,
) -> Option<u8> {
    if rgb.len() / 3 < 256 {
        static_reference(rgb, out, budget)
    } else {
        static_encode_impl::<2>(rgb, out, budget, suffix_builder::<MIN_SUFFIX>)
    }
}

const ARMS: [Encoder; 4] = [reference, reference, alternative::<128>, alternative::<512>];

fn tile(n: usize, prefix: usize, count: usize, seed: usize, period: usize) -> Vec<u8> {
    (0..n)
        .flat_map(|i| {
            let idx = if i < prefix {
                if i < 2 {
                    i
                } else {
                    varied(seed, i / period) % count.min(2)
                }
            } else if i - prefix < count.saturating_sub(2) {
                i - prefix + 2
            } else {
                varied(seed, i / period) % count
            };
            color(seed * 257 + idx)
        })
        .collect()
}

#[test]
fn suffix_tables_preserve_palette_order_and_exact_payloads() {
    let mut checked = 0usize;
    for n in [
        1usize, 2, 31, 32, 95, 96, 255, 256, 257, 511, 512, 767, 1023, 1024,
    ] {
        for prefix in [0, 1, 16, 17, 31, 32, 127, n / 2, n.saturating_sub(1), n] {
            for count in [2, 3, 4, 8, 16, 17, 257] {
                for seed in [0, 31] {
                    let rgb = tile(n, prefix, count, seed, 1);
                    let expected_palette = large_builder(&rgb);
                    assert_palette(&suffix_builder::<128>(&rgb), &expected_palette);
                    assert_palette(&suffix_builder::<512>(&rgb), &expected_palette);
                    let mut full = Vec::new();
                    let mode = reference(&rgb, &mut full, MAX_PIXELS * 3);
                    assert!(mode.is_some());
                    for budget in [
                        0,
                        7,
                        full.len().saturating_sub(1),
                        full.len(),
                        MAX_PIXELS * 3,
                    ] {
                        let mut expected = vec![0xA5];
                        let result = encode(&rgb, &mut expected, budget);
                        for method in ARMS {
                            let mut actual = vec![0xA5];
                            assert_eq!(method(&rgb, &mut actual, budget), result);
                            assert_eq!(actual, expected);
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    println!("SUFFIX_PAYLOAD_CHECK cases={checked}");
}

#[test]
#[ignore = "explicit generated local palette suffix benchmark"]
fn compact_palette_suffix_tile_matrix() {
    for (name, n, prefix, count, period) in [
        ("binary", 1024, 1024, 2, 1),
        ("binary_small", 256, 256, 2, 1),
        ("general4", 1024, 0, 4, 1),
        ("general16", 1024, 0, 16, 1),
        ("general17", 1024, 0, 17, 1),
        ("early32_4", 1024, 32, 4, 1),
        ("early32_16", 1024, 32, 16, 1),
        ("middle512_4", 1024, 512, 4, 1),
        ("middle512_16", 1024, 512, 16, 1),
        ("late896_16", 1024, 896, 16, 1),
        ("late1008_16", 1024, 1008, 16, 1),
        ("early32_17", 1024, 32, 17, 1),
        ("runs", 1024, 512, 4, 64),
    ] {
        let tiles: Vec<_> = (0..128)
            .map(|seed| tile(n, prefix, count, seed, period))
            .collect();
        compare("suffix", name, count, &tiles, 64, ARMS);
    }
}

#[test]
#[ignore = "explicit generated local palette suffix image benchmark"]
fn compact_palette_suffix_image_matrix() {
    use super::super::super::super::image_qualification::{Pattern, image_matrix_with_methods};
    for (width, height, pattern) in [
        (960, 540, Pattern::Colors(2)),
        (960, 540, Pattern::Late),
        (1920, 1080, Pattern::Mixed),
        (1920, 1080, Pattern::Diverse),
        (1920, 1080, Pattern::Late),
    ] {
        image_matrix_with_methods(width, height, pattern, ARMS, "suffix");
    }
}

#[path = "compact_run_aware_suffix_qualification.rs"]
mod run_aware_suffix_qualification;
