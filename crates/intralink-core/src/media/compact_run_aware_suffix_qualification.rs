//! Compare run-aware suffix construction on generated local RGB tiles.
//! This qualification does not change the published encoder or its format.
use super::*;

const MIN_TABLE: usize = 128;
const SAMPLE: usize = 32;
const MIN_CHANGES: usize = 8;

// This bounded probe selects only a lookup implementation. It never rejects
// a color or changes the first-occurrence ordering of the resulting palette.
fn dense_sample(pixels: &[[u8; 3]]) -> bool {
    let mut changes = 0;
    for pair in pixels[..pixels.len().min(SAMPLE)].windows(2) {
        changes += usize::from(pair[0] != pair[1]);
        if changes >= MIN_CHANGES {
            return true;
        }
    }
    false
}

#[inline(never)]
fn finish_table(palette: &mut Palette, done: usize, remaining: &[[u8; 3]]) -> Option<()> {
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
    Some(())
}

#[inline(never)]
fn finish_linear<const CACHE: bool>(
    palette: &mut Palette,
    done: usize,
    remaining: &[[u8; 3]],
) -> Option<()> {
    // The initial cached entry is an already established, exact palette color.
    let mut last_color = palette.colors[0];
    let mut last_index = 0u8;
    for (&color, dst) in remaining.iter().zip(&mut palette.indices[done..]) {
        if CACHE && color == last_color {
            *dst = last_index;
            continue;
        }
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
        if CACHE {
            last_color = color;
            last_index = *dst;
        }
    }
    Some(())
}

#[inline(never)]
fn gated_builder<const CACHE: bool>(rgb: &[u8]) -> Option<Palette> {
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
    if remaining.len() < MIN_TABLE {
        finish_linear::<false>(&mut palette, done, remaining)?;
    } else if dense_sample(remaining) {
        finish_table(&mut palette, done, remaining)?;
    } else {
        finish_linear::<CACHE>(&mut palette, done, remaining)?;
    }
    Some(palette)
}

fn gated<const CACHE: bool>(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    // Keep the exact existing entry point for the 256-pixel control and
    // all smaller tiles rather than paying an additional selection cost.
    if rgb.len() / 3 <= 256 {
        reference(rgb, out, budget)
    } else {
        static_encode_impl::<2>(rgb, out, budget, gated_builder::<CACHE>)
    }
}

const ARMS: [Encoder; 4] = [reference, reference, alternative::<128>, gated::<true>];

#[test]
fn run_aware_suffix_preserves_palette_payload_and_budget() {
    let mut comparisons = 0usize;
    for n in [32usize, 127, 128, 255, 256, 257, 511, 512, 1023, 1024] {
        for prefix in [0, 16, 31, 32, n / 2, n.saturating_sub(128), n - 1, n] {
            for count in [2, 3, 4, 8, 16, 17, 257] {
                for period in [1, 3, 8, 31, 64, 256] {
                    let rgb = tile(n, prefix, count, 31, period);
                    let expected_palette = large_builder(&rgb);
                    assert_palette(&gated_builder::<false>(&rgb), &expected_palette);
                    assert_palette(&gated_builder::<true>(&rgb), &expected_palette);
                    let mut full = Vec::new();
                    assert!(reference(&rgb, &mut full, MAX_PIXELS * 3).is_some());
                    for budget in [
                        0,
                        7,
                        full.len().saturating_sub(1),
                        full.len(),
                        MAX_PIXELS * 3,
                    ] {
                        let mut expected = vec![0xA5];
                        let result = encode(&rgb, &mut expected, budget);
                        for method in [gated::<false> as Encoder, gated::<true>, alternative::<128>]
                        {
                            let mut actual = vec![0xA5];
                            assert_eq!(method(&rgb, &mut actual, budget), result);
                            assert_eq!(actual, expected);
                            comparisons += 1;
                        }
                    }
                }
            }
        }
    }
    println!("RUN_AWARE_SUFFIX_CHECK comparisons={comparisons}");
}

#[test]
fn bounded_sample_distinguishes_dense_and_repeated_prefixes() {
    for len in 0..=SAMPLE + 1 {
        let repeated = vec![[9, 8, 7]; len];
        let alternating: Vec<_> = (0..len).map(|i| [(i % 2) as u8, 8, 7]).collect();
        assert!(!dense_sample(&repeated));
        assert_eq!(dense_sample(&alternating), len > MIN_CHANGES);
    }
    let mut late = vec![[1, 2, 3]; 128];
    late[32..].fill([3, 2, 1]);
    assert!(!dense_sample(&late));
}

#[test]
#[ignore = "explicit generated local run-aware palette suffix benchmark"]
fn compact_run_aware_suffix_tile_matrix() {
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
        ("runs16", 1024, 512, 16, 64),
        ("short_runs4", 1024, 32, 4, 8),
        ("short_runs16", 1024, 32, 16, 8),
    ] {
        let tiles: Vec<_> = (0..128)
            .map(|seed| tile(n, prefix, count, seed, period))
            .collect();
        compare("run_aware_suffix", name, count, &tiles, 64, ARMS);
    }
}

#[test]
#[ignore = "explicit generated local run-aware suffix image benchmark"]
fn compact_run_aware_suffix_image_matrix() {
    use super::super::super::super::super::image_qualification::{
        Pattern, image_matrix_with_methods,
    };
    for (width, height, pattern) in [
        (960, 540, Pattern::Colors(2)),
        (960, 540, Pattern::Late),
        (1920, 1080, Pattern::Mixed),
        (1920, 1080, Pattern::Diverse),
        (1920, 1080, Pattern::Late),
    ] {
        image_matrix_with_methods(width, height, pattern, ARMS, "run_aware_suffix");
    }
}
