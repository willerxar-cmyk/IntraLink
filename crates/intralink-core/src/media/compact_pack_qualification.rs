//! Generated-data qualification of alternative one-bit palette writers.
//! Independent scalar reference, experimental writers and integrated runtime.
use super::*;

type Writer = fn(&Palette, &mut Vec<u8>);

// With eight binary indices in the low bits of separate byte lanes,
// the diagonal products place the eight bits in the high byte.
fn pack_word(indices: [u8; 8]) -> u8 {
    (u64::from_le_bytes(indices).wrapping_mul(0x8040_2010_0804_0201) >> 56) as u8
}

fn pack_fixed([a, b, c, d, e, f, g, h]: [u8; 8]) -> u8 {
    (a << 7) | (b << 6) | (c << 5) | (d << 4) | (e << 3) | (f << 2) | (g << 1) | h
}

#[inline(never)]
fn reference(palette: &Palette, out: &mut Vec<u8>) {
    out.push(palette.count as u8);
    for color in &palette.colors[..palette.count] {
        out.extend_from_slice(color);
    }
    let width = bits(palette.count);
    let per_byte = 8 / width;
    for group in palette.indices[..palette.pixels].chunks(per_byte) {
        let mut byte = 0;
        for (i, index) in group.iter().enumerate() {
            byte |= *index << (8 - width * (i + 1));
        }
        out.push(byte);
    }
}

#[inline(never)]
fn runtime(palette: &Palette, out: &mut Vec<u8>) {
    palette.write(out);
}

#[inline(never)]
fn candidate<const WORD: bool>(palette: &Palette, out: &mut Vec<u8>) {
    if palette.count != 2 || palette.pixels < 256 {
        palette.write(out);
        return;
    }
    out.push(2);
    out.extend_from_slice(&palette.colors[0]);
    out.extend_from_slice(&palette.colors[1]);
    let (groups, tail) = palette.indices[..palette.pixels].as_chunks::<8>();
    let mut packed = [0; MAX_PIXELS.div_ceil(8)];
    for (byte, group) in packed.iter_mut().zip(groups) {
        *byte = if WORD {
            pack_word(*group)
        } else {
            pack_fixed(*group)
        };
    }
    let mut len = groups.len();
    if !tail.is_empty() {
        for (i, index) in tail.iter().enumerate() {
            packed[len] |= *index << (7 - i);
        }
        len += 1;
    }
    out.extend_from_slice(&packed[..len]);
}

fn writers() -> [Writer; 4] {
    [reference, reference, candidate::<false>, candidate::<true>]
}

#[test]
fn one_bit_word_packing_matches_all_byte_patterns() {
    for expected in 0..=u8::MAX {
        let indices = std::array::from_fn(|i| (expected >> (7 - i)) & 1);
        assert_eq!(pack_word(indices), expected);
        assert_eq!(pack_fixed(indices), expected);
        let mut actual = Vec::new();
        write_one_bit_word(&indices, &mut actual);
        assert_eq!(actual, [expected]);
    }
}

#[test]
fn one_bit_writers_preserve_all_lengths_and_palette_widths() {
    for pixels in 1..=MAX_PIXELS {
        for count in 2..=MAX_COLORS.min(pixels) {
            let mut palette = Palette {
                colors: std::array::from_fn(color),
                indices: [0; MAX_PIXELS],
                count,
                pixels,
            };
            for (i, index) in palette.indices[..pixels].iter_mut().enumerate() {
                *index = (varied(pixels, i) % count) as u8;
            }
            let mut expected = vec![0xA5];
            reference(&palette, &mut expected);
            for write in writers().into_iter().chain([runtime as Writer]) {
                let mut actual = vec![0xA5];
                write(&palette, &mut actual);
                assert_eq!(actual, expected, "pixels={pixels} count={count}");
            }
            assert_eq!(expected.len(), 1 + palette.len());
        }
    }
}

// One common selection and palette construction surface. Only the writer
// changes between arms. The independently frozen encoder checks output
// bytes and modes outside the measured interval.
#[inline(never)]
fn encode_with_writer(rgb: &[u8], out: &mut Vec<u8>, budget: usize, write: Writer) -> Option<u8> {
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
    let mut runs = 0usize;
    for_runs(rgb, |_, _| {
        runs += 1;
        let length = 2 + 4 * runs;
        length < size && length <= budget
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

fn encode_reference(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_writer(rgb, out, budget, reference)
}

fn encode_fixed(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_writer(rgb, out, budget, candidate::<false>)
}

fn encode_word(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_writer(rgb, out, budget, candidate::<true>)
}

fn encode_runtime(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_writer(rgb, out, budget, runtime)
}

fn encoders() -> [Encoder; 4] {
    [
        encode_reference,
        encode_reference,
        encode_fixed,
        encode_word,
    ]
}

#[test]
fn one_bit_writer_candidates_preserve_modes_budgets_and_pixels() {
    for (kind, count) in [
        ("varied", 2),
        ("alternating", 2),
        ("varied", 3),
        ("varied", 4),
        ("varied", 8),
        ("varied", 16),
        ("varied", 17),
        ("varied", 257),
        ("runs", 4),
        ("mixed", 257),
        ("late", 3),
        ("late", 17),
        ("prefix", 2),
        ("small", 2),
        ("small", 17),
    ] {
        let tiles = match kind {
            "late" | "prefix" | "small" => additional(kind, count),
            _ => corpus(kind, count),
        };
        for rgb in tiles {
            let mut full = Vec::new();
            let mode = frozen::encode(&rgb, &mut full, MAX_PIXELS * 3).unwrap();
            let mut actual = Vec::new();
            assert_eq!(encode(&rgb, &mut actual, MAX_PIXELS * 3), Some(mode));
            assert_eq!(actual, full);
            for budget in [0, full.len().saturating_sub(1), full.len(), full.len() + 1] {
                let mut expected = vec![0xA5];
                let expected_mode = frozen::encode(&rgb, &mut expected, budget);
                for encoder in encoders()
                    .into_iter()
                    .chain([encode_runtime as Encoder, encode as Encoder])
                {
                    let mut out = vec![0xA5];
                    let result = encoder(&rgb, &mut out, budget);
                    assert_eq!((result, &out), (expected_mode, &expected));
                }
            }
            if mode != RAW {
                let mut pixels = vec![0; rgb.len() / 3];
                assert_eq!(validate(mode, &full, pixels.len()), Some(full.len()));
                decode(mode, &full, &mut pixels);
                assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
            } else {
                assert_eq!(full, rgb);
            }
        }
    }
}

fn compare_writers(kind: &str, count: usize, arms: [Writer; 4]) {
    const BATCH: usize = 64;
    const BATCHES: usize = 160;
    let tiles = if kind == "small" {
        additional(kind, count)
    } else {
        corpus(kind, count)
    };
    let palettes: Vec<_> = tiles.iter().filter_map(|rgb| Palette::build(rgb)).collect();
    assert!(!palettes.is_empty());
    let expected: Vec<_> = palettes
        .iter()
        .map(|palette| {
            let mut out = Vec::new();
            reference(palette, &mut out);
            out
        })
        .collect();
    let mut outputs: Vec<_> = (0..BATCH)
        .map(|_| Vec::with_capacity(MAX_PIXELS * 3))
        .collect();
    let mut times: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
    for trial in 0..4 {
        let mut elapsed = [Duration::ZERO; 4];
        for batch in 0..BATCHES {
            for step in 0..4 {
                let arm = (step + trial + batch) % 4;
                for out in &mut outputs {
                    out.clear();
                }
                let write = black_box(arms[arm]);
                let start = Instant::now();
                for (i, out) in outputs.iter_mut().enumerate() {
                    let palette = &palettes[(batch * BATCH + i) % palettes.len()];
                    write(black_box(palette), black_box(out));
                }
                elapsed[arm] += start.elapsed();
                for (i, out) in outputs.iter().enumerate() {
                    assert_eq!(
                        black_box(out),
                        &expected[(batch * BATCH + i) % palettes.len()]
                    );
                }
            }
        }
        for (samples, time) in times.iter_mut().zip(elapsed) {
            samples.push(time.as_secs_f64() * 1000.0);
        }
    }
    for (arm, samples) in times.iter_mut().enumerate() {
        println!("COMPACT_PACK_TRIALS kind={kind} colors={count} arm={arm} ms={samples:?}");
        samples.sort_by(f64::total_cmp);
        println!(
            "COMPACT_PACK_AB kind={kind} colors={count} arm={arm} tiles_per_trial={} median_ms={:.3} exact_bytes=true",
            BATCH * BATCHES,
            (samples[1] + samples[2]) / 2.0
        );
    }
}

#[test]
#[ignore = "explicit generated local palette writer and shared encoder experiment"]
fn compact_one_bit_writer_balanced_ab() {
    for (kind, count) in [
        ("varied", 2),
        ("alternating", 2),
        ("small", 2),
        ("varied", 3),
        ("varied", 4),
        ("varied", 8),
        ("varied", 16),
    ] {
        compare_writers(kind, count, writers());
    }
    matrix("pack_shared_encoder", encoders());
    // Rotating generated RGB corpus; not a cold-cache guarantee.
    for count in [2, 16, 257] {
        let tiles: Vec<Vec<u8>> = (0..4096)
            .map(|tile| {
                (0..MAX_PIXELS)
                    .flat_map(|i| color(tile * 257 + varied(tile, i) % count))
                    .collect()
            })
            .collect();
        compare("pack_wide_encoder", "varied", count, &tiles, 64, encoders());
    }
}

#[test]
#[ignore = "explicit integrated runtime writer and encoder comparison"]
fn compact_one_bit_runtime_balanced_ab() {
    for (kind, count) in [
        ("varied", 2),
        ("alternating", 2),
        ("small", 2),
        ("varied", 3),
        ("varied", 4),
        ("varied", 8),
        ("varied", 16),
    ] {
        compare_writers(kind, count, [reference, reference, runtime, runtime]);
    }
    matrix(
        "pack_runtime_encoder",
        [
            encode_reference,
            encode_reference,
            encode_runtime,
            encode_runtime,
        ],
    );
    // Actual public tile encoder, with an independent previous writer
    // using the same builder and mode selection in the comparison caller.
    matrix(
        "pack_actual_encoder",
        [encode_reference, encode_reference, encode, encode],
    );
}

#[path = "compact_multibit_qualification.rs"]
mod multibit_qualification;
