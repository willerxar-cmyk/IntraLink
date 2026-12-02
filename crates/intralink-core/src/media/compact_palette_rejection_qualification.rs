//! Generated local RGB palette rejection experiments; no production edits.
use super::*;

const PREFIX: usize = MAX_COLORS + 1;

// A distinct projection for each of the first 17 RGB pixels proves that
// the tile cannot fit a 16-color palette. Projection collisions are only
// inconclusive; they never cause a false rejection.
fn channel_distinct<const CHANNEL: usize>(prefix: &[[u8; 3]; PREFIX]) -> bool {
    let mut seen = 0u64;
    for pixel in prefix {
        let bit = 1u64 << (pixel[CHANNEL] & 63);
        if seen & bit != 0 {
            return false;
        }
        seen |= bit;
    }
    true
}

fn distinct_channel_prefix(pixels: &[[u8; 3]]) -> bool {
    let Some(prefix) = pixels.first_chunk::<PREFIX>() else {
        return false;
    };
    channel_distinct::<0>(prefix) || channel_distinct::<1>(prefix) || channel_distinct::<2>(prefix)
}

#[inline]
fn intern(
    lookup: &mut [u32; SLOTS],
    colors: &mut [[u8; 3]; MAX_COLORS],
    count: &mut usize,
    color: [u8; 3],
) -> Option<u8> {
    let packed = key(color);
    let (slot, found) = find_slot(lookup, packed);
    if let Some(index) = found {
        return Some(index as u8);
    }
    if *count == MAX_COLORS {
        return None;
    }
    let index = *count;
    lookup[slot] = packed | ((index as u32) << 24);
    colors[index] = color;
    *count += 1;
    Some(index as u8)
}

// Use the exact same table and ordering throughout. Delay initialization
// of the full index array until the initial bounded prefix fits.
#[inline(never)]
fn staged_table(pixels: &[[u8; 3]]) -> Option<Palette> {
    let mut lookup = [EMPTY; SLOTS];
    let mut colors = [[0; 3]; MAX_COLORS];
    let mut count = 0;
    let (head, tail) = pixels.split_at(pixels.len().min(PREFIX));
    let mut prefix_indices = [0u8; PREFIX];
    for (&color, index) in head.iter().zip(&mut prefix_indices) {
        *index = intern(&mut lookup, &mut colors, &mut count, color)?;
    }
    let mut palette = Palette {
        colors,
        indices: [0; MAX_PIXELS],
        count,
        pixels: pixels.len(),
    };
    palette.indices[..head.len()].copy_from_slice(&prefix_indices[..head.len()]);
    for (&color, index) in tail.iter().zip(&mut palette.indices[head.len()..]) {
        *index = intern(&mut lookup, &mut palette.colors, &mut palette.count, color)?;
    }
    (palette.count >= 2).then_some(palette)
}

#[inline(never)]
fn rejection_builder<const STRATEGY: usize>(rgb: &[u8]) -> Option<Palette> {
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        let (pixels, _) = rgb.as_chunks::<3>();
        return match STRATEGY {
            0 => {
                if distinct_channel_prefix(pixels) {
                    None
                } else {
                    table_general(pixels)
                }
            }
            1 => staged_table(pixels),
            _ => unreachable!("local candidate"),
        };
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

fn candidate<const MIN: usize, const STRATEGY: usize>(
    rgb: &[u8],
    out: &mut Vec<u8>,
    budget: usize,
) -> Option<u8> {
    if rgb.len() / 3 < MIN {
        static_reference(rgb, out, budget)
    } else {
        static_encode(rgb, out, budget, rejection_builder::<STRATEGY>)
    }
}

fn arms<const MIN: usize>() -> [Encoder; 4] {
    [
        split::<MIN>,
        split::<MIN>,
        candidate::<MIN, 0>,
        candidate::<MIN, 1>,
    ]
}

#[derive(Clone, Copy)]
enum Geometry {
    Red,
    Green,
    Blue,
    Combined,
    Varied,
}

impl Geometry {
    fn label(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Combined => "combined",
            Self::Varied => "varied",
        }
    }

    fn color(self, seed: usize, index: usize) -> [u8; 3] {
        let s = seed as u8;
        match self {
            Self::Red => [(index as u8).wrapping_add(s), 71, 149],
            Self::Green => [71, (index as u8).wrapping_add(s), 149],
            Self::Blue => [71, 149, (index as u8).wrapping_add(s)],
            Self::Combined => [
                ((index % 8) as u8).wrapping_add(s),
                (index / 8 % 8) as u8,
                (index / 64) as u8,
            ],
            Self::Varied => color(seed * 257 + index),
        }
    }
}

const GEOMETRIES: [Geometry; 5] = [
    Geometry::Red,
    Geometry::Green,
    Geometry::Blue,
    Geometry::Combined,
    Geometry::Varied,
];

fn tiles(pixels: usize, count: usize, geometry: Geometry) -> Vec<Vec<u8>> {
    (0..128)
        .map(|seed| {
            (0..pixels)
                .flat_map(|i| {
                    let index = if i < count {
                        i
                    } else {
                        varied(seed, i) % count
                    };
                    geometry.color(seed, index)
                })
                .collect()
        })
        .collect()
}

fn verify_rejection(rgb: &[u8]) {
    let reference = Palette::build(rgb);
    let (pixels, _) = rgb.as_chunks::<3>();
    if distinct_channel_prefix(pixels) {
        assert!(reference.is_none());
    }
    assert_palette(&staged_table(pixels), &reference);
    if pixels.len() >= 96 {
        for build in [rejection_builder::<0> as Builder, rejection_builder::<1>] {
            assert_palette(&build(rgb), &reference);
        }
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
        for method in arms::<96>().into_iter().chain(arms::<256>()) {
            let mut actual = vec![0xA5];
            assert_eq!(method(rgb, &mut actual, budget), result);
            assert_eq!(actual, expected);
        }
    }
    if mode == RAW {
        assert_eq!(full, rgb);
    } else {
        let mut output = vec![0; pixels.len()];
        assert_eq!(validate(mode, &full, pixels.len()), Some(full.len()));
        decode(mode, &full, &mut output);
        assert!(output.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
    }
}

#[test]
fn early_palette_rejection_preserves_local_generated_colors_and_bytes() {
    for n in [1, 15, 16, 17, 18, 31, 32, 95, 96, 255, 256, 257, 767, 1024] {
        for count in [1, 2, 3, 4, 16, 17, 18, 64, 257] {
            for geometry in GEOMETRIES {
                for rgb in tiles(n, count, geometry).into_iter().take(2) {
                    verify_rejection(&rgb);
                }
            }
        }
    }
    for (kind, count) in
        CASES
            .into_iter()
            .chain([("prefix", 2), ("late", 3), ("late", 17), ("small", 2)])
    {
        let input = if matches!(kind, "prefix" | "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        for rgb in input {
            verify_rejection(&rgb);
        }
    }
}

#[test]
fn channel_projection_is_conservative_across_rgb_layouts() {
    for geometry in GEOMETRIES {
        for rgb in tiles(64, 16, geometry) {
            assert!(!distinct_channel_prefix(rgb.as_chunks::<3>().0));
        }
    }
    for geometry in [Geometry::Red, Geometry::Green, Geometry::Blue] {
        for rgb in tiles(64, 17, geometry) {
            assert!(distinct_channel_prefix(rgb.as_chunks::<3>().0));
        }
    }
    // No channel individually has 17 distinct values, but the full keys do.
    for rgb in tiles(64, 17, Geometry::Combined) {
        assert!(!distinct_channel_prefix(rgb.as_chunks::<3>().0));
        assert!(staged_table(rgb.as_chunks::<3>().0).is_none());
    }
}

fn check_routes(kind: &str, count: usize, input: &[Vec<u8>]) {
    let mut proof = 0usize;
    let mut exact = 0usize;
    for rgb in input {
        let (pixels, _) = rgb.as_chunks::<3>();
        if distinct_channel_prefix(pixels) {
            proof += 1;
            assert!(Palette::build(rgb).is_none());
        }
        if pixels.len() >= PREFIX && Palette::build(&rgb[..PREFIX * 3]).is_none() {
            // A one-color prefix can also yield None; use exact distinct
            // colors to count only prefixes that exceed palette capacity.
            let mut colors = pixels[..PREFIX].to_vec();
            colors.sort_unstable();
            colors.dedup();
            if colors.len() > MAX_COLORS {
                exact += 1;
            }
        }
    }
    println!(
        "COMPACT_REJECTION_ROUTE kind={kind} colors={count} tiles={} projection_proofs={proof} exact_prefix_overflow={exact}",
        input.len()
    );
}

#[test]
#[ignore = "explicit local generated palette rejection comparison"]
fn compact_palette_rejection_matrix() {
    for n in [96, 255, 256, 1024] {
        for count in [2, 4, 16, 17, 257] {
            let kind = format!("size{n}");
            let input = tiles(n, count, Geometry::Varied);
            check_routes(&kind, count, &input);
            if n < 256 {
                compare("reject96", &kind, count, &input, 32, arms::<96>());
            } else {
                compare("reject256", &kind, count, &input, 32, arms::<256>());
            }
        }
    }
    for geometry in GEOMETRIES {
        for count in [16, 17] {
            let input = tiles(1024, count, geometry);
            let kind = geometry.label();
            check_routes(kind, count, &input);
            compare("reject_geometry", kind, count, &input, 32, arms::<256>());
        }
    }
    for (kind, count) in [
        ("varied", 2),
        ("varied", 257),
        ("prefix", 2),
        ("late", 16),
        ("late", 17),
        ("small", 2),
        ("small", 4),
        ("runs", 4),
        ("mixed", 257),
    ] {
        let input = if matches!(kind, "prefix" | "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        check_routes(kind, count, &input);
        compare("reject_control", kind, count, &input, 32, arms::<256>());
    }
}

#[path = "compact_combined_image_qualification.rs"]
mod combined_image_qualification;
