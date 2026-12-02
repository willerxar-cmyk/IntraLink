//! Local generated palette packing comparison; the production codec remains unchanged.
use super::*;

// Keep the experimental proof self-contained. The released encoder need not
// expose a private optimization for this local qualification to compile.
#[inline(never)]
fn qualification_binary_run_cutoff(indices: &[u8], size: usize, budget: usize) -> Option<usize> {
    if indices.is_empty() {
        return None;
    }
    debug_assert!(indices.iter().all(|&index| index <= 1));
    let cap = size
        .saturating_sub(2)
        .div_ceil(4)
        .max(1)
        .min(budget.saturating_sub(2) / 4 + 1);
    if cap == 1 {
        return Some(1);
    }
    // Only a lower bound: incomplete groups and forced 256-pixel splits
    // may be omitted. Inconclusive cases fall back to exact RGB counting.
    let (left, _) = indices[..indices.len() - 1].as_chunks::<8>();
    let (right, _) = indices[1..].as_chunks::<8>();
    let mut lower = 1usize;
    for (a, b) in left.iter().zip(right) {
        lower += (u64::from_ne_bytes(*a) ^ u64::from_ne_bytes(*b)).count_ones() as usize;
        if lower >= cap {
            return Some(cap);
        }
    }
    None
}

#[test]
fn qualification_binary_cutoff_is_conservative_and_self_contained() {
    assert_eq!(qualification_binary_run_cutoff(&[], 32, 32), None);
    let mut checked = 0usize;
    let mut proven = 0usize;
    let mut inconclusive = 0usize;
    let mut verify = |indices: &[u8]| {
        let rgb: Vec<_> = indices.iter().flat_map(|&i| [i, i, i]).collect();
        for (size, budget) in [
            (1, 0),
            (7, 7),
            (15, 15),
            (32, 31),
            (135, 3072),
            (260, 3072),
            (520, 3072),
            (3072, 0),
            (3072, 3072),
        ] {
            let mut expected = 0;
            for_runs(&rgb, |_, _| {
                expected += 1;
                let length = 2 + 4 * expected;
                length < size && length <= budget
            });
            match qualification_binary_run_cutoff(indices, size, budget) {
                Some(count) => {
                    assert_eq!(count, expected);
                    proven += 1;
                }
                None => inconclusive += 1,
            }
            checked += 1;
        }
    };
    for pattern in 0..512usize {
        let indices: [u8; 9] = std::array::from_fn(|i| ((pattern >> i) & 1) as u8);
        for length in 1..=9 {
            verify(&indices[..length]);
        }
    }
    for length in 1..=MAX_PIXELS {
        for period in [1, 3, 31, 255, 256, 257, 1024] {
            let indices: Vec<_> = (0..length).map(|i| ((i / period) % 2) as u8).collect();
            verify(&indices);
        }
    }
    assert!(proven > 0 && inconclusive > 0);
    println!("BINARY_CUTOFF_CHECK cases={checked} proven={proven} inconclusive={inconclusive}");
}

fn pack_groups<const GROUP: usize>(
    indices: &[u8],
    packed: &mut [u8],
    pack: impl Fn([u8; GROUP]) -> u8,
) {
    let (groups, tail) = indices.as_chunks::<GROUP>();
    assert_eq!(packed.len(), indices.len().div_ceil(GROUP));
    for (byte, group) in packed.iter_mut().zip(groups) {
        *byte = pack(*group);
    }
    if !tail.is_empty() {
        let mut byte = 0;
        for (i, &index) in tail.iter().enumerate() {
            byte |= index << (8 - (8 / GROUP) * (i + 1));
        }
        packed[groups.len()] = byte;
    }
}

fn pack_multibit(palette: &Palette, destination: &mut [u8]) {
    let indices = &palette.indices[..palette.pixels];
    match bits(palette.count) {
        2 => pack_groups(indices, destination, |[a, b, c, d]| {
            (a << 6) | (b << 4) | (c << 2) | d
        }),
        4 => pack_groups(indices, destination, |[a, b]| (a << 4) | b),
        _ => unreachable!("eligible multi-bit palettes"),
    }
}

#[inline(never)]
fn multibit_writer<const DIRECT: bool>(palette: &Palette, out: &mut Vec<u8>) {
    if palette.count < 3 || palette.pixels < 256 {
        palette.write(out);
        return;
    }
    out.push(palette.count as u8);
    for color in &palette.colors[..palette.count] {
        out.extend_from_slice(color);
    }
    let len = (palette.pixels * bits(palette.count)).div_ceil(8);
    if DIRECT {
        let start = out.len();
        out.resize(start + len, 0);
        pack_multibit(palette, &mut out[start..]);
    } else {
        let mut scratch = [0u8; MAX_PIXELS / 2];
        pack_multibit(palette, &mut scratch[..len]);
        out.extend_from_slice(&scratch[..len]);
    }
}

#[inline(never)]
fn encode_with_multibit_writer(
    rgb: &[u8],
    out: &mut Vec<u8>,
    budget: usize,
    write: Writer,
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
    let palette = Palette::build(rgb);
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
        PALETTE => write(palette.as_ref()?, out),
        _ => out.extend_from_slice(rgb),
    }
    Some(mode)
}

fn current(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_multibit_writer(rgb, out, budget, runtime)
}
fn scratch(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_multibit_writer(rgb, out, budget, multibit_writer::<false>)
}
fn direct(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_multibit_writer(rgb, out, budget, multibit_writer::<true>)
}

#[test]
fn multibit_fixed_groups_preserve_every_length_and_color_count() {
    for pixels in 2..=MAX_PIXELS {
        for count in 2..=MAX_COLORS.min(pixels) {
            let mut palette = Palette {
                colors: std::array::from_fn(color),
                indices: [0; MAX_PIXELS],
                count,
                pixels,
            };
            for (i, index) in palette.indices[..pixels].iter_mut().enumerate() {
                *index = (varied(pixels + count, i) % count) as u8;
            }
            let mut expected = vec![0xA5, 0x5A];
            palette.write(&mut expected);
            assert_eq!(expected.len(), palette.len() + 2);
            for writer in [multibit_writer::<false> as Writer, multibit_writer::<true>] {
                let mut actual = vec![0xA5, 0x5A];
                writer(&palette, &mut actual);
                assert_eq!(actual, expected, "pixels={pixels} count={count}");
                let data = &actual[2..];
                assert_eq!(validate(PALETTE, data, pixels), Some(data.len()));
                let mut decoded = vec![0; pixels];
                decode(PALETTE, data, &mut decoded);
                assert!(decoded.iter().zip(&palette.indices[..pixels]).all(
                    |(&pixel, &index)| pixel == rgb32(&palette.colors[usize::from(index)])
                ));
            }
        }
    }
}

#[test]
fn multibit_packing_matches_all_complete_bytes_and_partial_groups() {
    for byte in 0..=u8::MAX {
        let indices = [byte >> 6, (byte >> 4) & 3, (byte >> 2) & 3, byte & 3];
        for n in 1..=4 {
            let mut packed = [0xA5];
            pack_groups(&indices[..n], &mut packed, |[a, b, c, d]| {
                (a << 6) | (b << 4) | (c << 2) | d
            });
            assert_eq!(packed[0], byte & (0xffu8 << (8 - 2 * n)));
        }
        let indices = [byte >> 4, byte & 15];
        for n in 1..=2 {
            let mut packed = [0xA5];
            pack_groups(&indices[..n], &mut packed, |[a, b]| (a << 4) | b);
            assert_eq!(packed[0], byte & (0xffu8 << (8 - 4 * n)));
        }
    }
}

const CASES: [(&str, usize); 12] = [
    ("varied", 2),
    ("varied", 3),
    ("varied", 4),
    ("varied", 5),
    ("varied", 8),
    ("varied", 9),
    ("varied", 16),
    ("varied", 17),
    ("runs", 4),
    ("mixed", 257),
    ("late", 16),
    ("small", 4),
];

#[test]
fn multibit_shared_encoder_preserves_modes_bytes_and_budgets() {
    for (kind, count) in CASES {
        let tiles = if matches!(kind, "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        for rgb in tiles {
            let mut full = Vec::new();
            let mode = encode(&rgb, &mut full, MAX_PIXELS * 3).unwrap();
            assert_eq!(
                frozen::encode(&rgb, &mut Vec::new(), MAX_PIXELS * 3),
                Some(mode)
            );
            for budget in [
                0,
                1,
                full.len().saturating_sub(1),
                full.len(),
                full.len() + 1,
                MAX_PIXELS * 3,
            ] {
                let mut expected = vec![0xA5];
                let result = encode(&rgb, &mut expected, budget);
                for encoder in [current as Encoder, scratch, direct] {
                    let mut out = vec![0xA5];
                    assert_eq!(encoder(&rgb, &mut out, budget), result);
                    assert_eq!(out, expected);
                }
            }
        }
    }
}

#[test]
#[ignore = "explicit generated local multi-bit writer and shared tile encoder comparison"]
fn compact_multibit_writer_balanced_ab() {
    for (kind, count) in CASES {
        if matches!(kind, "varied" | "small") && count <= MAX_COLORS {
            compare_writers(
                kind,
                count,
                [
                    runtime,
                    runtime,
                    multibit_writer::<false>,
                    multibit_writer::<true>,
                ],
            );
        }
        let tiles = if matches!(kind, "late" | "small") {
            additional(kind, count)
        } else {
            corpus(kind, count)
        };
        compare(
            "multibit_shared_encoder",
            kind,
            count,
            &tiles,
            64,
            [current, current, scratch, direct],
        );
    }
}

#[path = "compact_multibit_image_qualification.rs"]
mod image_qualification;

#[path = "compact_multicolor_build_qualification.rs"]
mod multicolor_build_qualification;

#[path = "compact_multibit_decode_qualification.rs"]
mod decode_qualification;
