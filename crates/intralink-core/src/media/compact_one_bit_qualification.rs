//! Generated local one-bit palette experiments. No capture, I/O or transport.
use super::*;
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

type Expand = fn(&[u8], &[u32; MAX_COLORS], &mut [u32]);

#[inline(never)]
fn reference(packed: &[u8], colors: &[u32; MAX_COLORS], pixels: &mut [u32]) {
    unpack::<1, 8>(packed, colors, pixels);
}

#[inline(never)]
fn arithmetic(packed: &[u8], colors: &[u32; MAX_COLORS], pixels: &mut [u32]) {
    let first = colors[0];
    let difference = first ^ colors[1];
    let (groups, tail) = pixels.as_chunks_mut::<8>();
    let full = groups.len();
    let expand = |byte: u8, index: usize| {
        first ^ (difference & 0u32.wrapping_sub(u32::from((byte >> (7 - index)) & 1)))
    };
    for (&byte, group) in packed.iter().zip(groups) {
        *group = std::array::from_fn(|i| expand(byte, i));
    }
    if !tail.is_empty() {
        for (i, target) in tail.iter_mut().enumerate() {
            *target = expand(packed[full], i);
        }
    }
}

fn expected(packed: &[u8], colors: &[u32; MAX_COLORS], n: usize) -> Vec<u32> {
    (0..n)
        .map(|i| colors[usize::from((packed[i / 8] >> (7 - i % 8)) & 1)])
        .collect()
}

fn candidates() -> [Expand; 4] {
    [reference, reference, arithmetic, unpack_one_bit_nibbles]
}

#[test]
fn one_bit_palette_experiments_match_scalar_for_all_bytes_and_tails() {
    for pair in [
        [0, 0xFFFFFF],
        [0x123456, 0x654321],
        [0xAA00FF, 0xAA00FE],
        [0x7F0080, 0x80007F],
    ] {
        let mut colors = [0; MAX_COLORS];
        colors[..2].copy_from_slice(&pair);
        for byte in 0u8..=255 {
            for n in 1..=16 {
                let packed = [byte, byte.reverse_bits()];
                let expected = expected(&packed, &colors, n);
                for method in candidates() {
                    let mut pixels = vec![u32::MAX; n + 2];
                    method(&packed[..n.div_ceil(8)], &colors, &mut pixels[1..=n]);
                    assert_eq!(&pixels[1..=n], expected, "byte={byte} n={n}");
                    assert_eq!((pixels[0], pixels[n + 1]), (u32::MAX, u32::MAX));
                }
            }
        }
        for n in [
            31usize, 32, 33, 63, 64, 65, 127, 255, 256, 257, 511, 767, 1023, 1024,
        ] {
            let packed: Vec<u8> = (0..n.div_ceil(8))
                .map(|i| (i as u8).wrapping_mul(157).rotate_left(3))
                .collect();
            let expected = expected(&packed, &colors, n);
            for method in candidates() {
                let mut pixels = vec![u32::MAX; n];
                method(&packed, &colors, &mut pixels);
                assert_eq!(pixels, expected);
            }
        }
    }
}

struct Sample {
    packed: Vec<u8>,
    colors: [u32; MAX_COLORS],
    expected: Vec<u32>,
    output: Vec<u32>,
}

fn samples(kind: &str) -> Vec<Sample> {
    (0..64usize)
        .map(|tile| {
            let n = match kind {
                "edge" => 31 + tile * 13,
                "small" => 32 + tile % 8,
                _ => MAX_PIXELS,
            };
            let mut state = (tile as u32 + 1).wrapping_mul(0x9E37_79B9);
            let packed: Vec<u8> = (0..n.div_ceil(8))
                .map(|i| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    match kind {
                        "alternating" => {
                            if i % 8 < 4 {
                                0xAA
                            } else {
                                0x55
                            }
                        }
                        "runs" => {
                            if i % 64 < 32 {
                                0
                            } else {
                                255
                            }
                        }
                        _ => state as u8,
                    }
                })
                .collect();
            let mut colors = [0; MAX_COLORS];
            colors[0] = (tile as u32).wrapping_mul(0x10203) & 0xFFFFFF;
            colors[1] = colors[0] ^ 0xA576E3;
            let expected = expected(&packed, &colors, n);
            Sample {
                packed,
                colors,
                expected,
                output: vec![0; n],
            }
        })
        .collect()
}

#[test]
#[ignore = "explicit balanced local one-bit palette experiment"]
fn compact_one_bit_expand_balanced_ab() {
    // All four functions get every position in the order exactly once.
    // The identical reference/reference control measures ordering noise.
    const BATCHES: usize = 480;
    for kind in ["varied", "alternating", "runs", "edge", "small"] {
        let mut samples = samples(kind);
        let methods = candidates();
        let mut durations: [Vec<Duration>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
        let mut checks = 0usize;
        for trial in 0..4 {
            let mut elapsed = [Duration::ZERO; 4];
            for batch in 0..BATCHES {
                for step in 0..4 {
                    let method = (step + trial + batch) % 4;
                    for s in &mut samples {
                        s.output.fill(u32::MAX);
                    }
                    let start = Instant::now();
                    let expand = black_box(methods[method]);
                    for s in &mut samples {
                        expand(
                            black_box(&s.packed),
                            black_box(&s.colors),
                            black_box(&mut s.output),
                        );
                    }
                    elapsed[method] += start.elapsed();
                    for s in &samples {
                        assert_eq!(black_box(&s.output), &s.expected);
                        checks += s.output.len();
                    }
                }
            }
            for (times, time) in durations.iter_mut().zip(elapsed) {
                times.push(time);
            }
        }
        for (index, times) in durations.iter().enumerate() {
            let mut ms: Vec<_> = times.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
            println!("COMPACT_ONE_BIT_TRIALS kind={kind} method={index} ms={ms:?}");
            ms.sort_by(f64::total_cmp);
            println!(
                "COMPACT_ONE_BIT_AB kind={kind} method={index} tiles_per_trial={} median_ms={:.3} exact_pixels=true",
                BATCHES * samples.len(),
                (ms[1] + ms[2]) / 2.0
            );
        }
        println!("COMPACT_ONE_BIT_CHECKED kind={kind} pixels={checks}");
    }
}

// Frozen 784df7a contiguous tile decoder, including all controls.
pub(in crate::media) fn reference_decode(mode: u8, data: &[u8], pixels: &mut [u32]) {
    match mode {
        PALETTE => {
            let count = usize::from(data[0]);
            let width = bits(count);
            let offset = 1 + count * 3;
            let packed = &data[offset..];
            let mut colors = [0; MAX_COLORS];
            for (target, rgb) in colors[..count]
                .iter_mut()
                .zip(data[1..offset].chunks_exact(3))
            {
                *target = rgb32(rgb);
            }
            match width {
                1 => unpack::<1, 8>(packed, &colors, pixels),
                2 => unpack::<2, 4>(packed, &colors, pixels),
                4 => unpack::<4, 2>(packed, &colors, pixels),
                _ => unreachable!("validated palette width"),
            }
        }
        RUNS => {
            let mut offset = 0;
            for run in data[2..].chunks_exact(4) {
                let end = offset + usize::from(run[0]) + 1;
                pixels[offset..end].fill(rgb32(&run[1..4]));
                offset = end;
            }
        }
        _ => unreachable!("validated compact encoding"),
    }
}

#[test]
fn one_bit_runtime_decode_matches_scalar_across_guard_and_tails() {
    for n in [
        2usize, 7, 8, 15, 31, 32, 127, 255, 256, 257, 511, 767, 1023, 1024,
    ] {
        let colors = [0x123456u32, 0xFE0180];
        let mut palette = [0; MAX_COLORS];
        palette[..2].copy_from_slice(&colors);
        for byte in 0u8..=255 {
            let mut packed = vec![byte; n.div_ceil(8)];
            if !n.is_multiple_of(8) {
                *packed.last_mut().unwrap() &= 0xff << (8 - n % 8);
            }
            let mut data = vec![2, 0x12, 0x34, 0x56, 0xFE, 0x01, 0x80];
            data.extend_from_slice(&packed);
            assert_eq!(validate(PALETTE, &data, n), Some(data.len()));
            let expected = expected(&packed, &palette, n);
            let mut output = vec![u32::MAX; n + 2];
            decode(PALETTE, &data, &mut output[1..=n]);
            assert_eq!(&output[1..=n], &expected);
            assert_eq!((output[0], output[n + 1]), (u32::MAX, u32::MAX));
        }
    }
}
