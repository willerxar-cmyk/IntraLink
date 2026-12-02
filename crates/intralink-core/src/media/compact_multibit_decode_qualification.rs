//! Independent local generated palette expansion tests, not an application path.
use super::*;

type Decoder = fn(&[u8], &mut [u32]);

#[inline(never)]
fn reference(data: &[u8], output: &mut [u32]) {
    decode(PALETTE, data, output);
}

// Compare ordinary array expansion against per-tile lookup preparation.
// The input is always a locally generated and validated palette.
#[inline(never)]
pub(super) fn expand<const LOOKUP: bool>(data: &[u8], output: &mut [u32]) {
    let count = usize::from(data[0]);
    if count == 2 {
        reference(data, output);
        return;
    }
    let offset = 1 + count * 3;
    let packed = &data[offset..];
    let mut colors = [0u32; MAX_COLORS];
    for (dst, rgb) in colors[..count]
        .iter_mut()
        .zip(data[1..offset].chunks_exact(3))
    {
        *dst = rgb32(rgb);
    }
    match bits(count) {
        2 => {
            let (groups, tail) = output.as_chunks_mut::<4>();
            let full = groups.len();
            if LOOKUP {
                let pairs: [[u32; 2]; 16] =
                    std::array::from_fn(|i| [colors[i >> 2], colors[i & 3]]);
                for (&byte, group) in packed.iter().zip(groups) {
                    let [a, b] = pairs[usize::from(byte >> 4)];
                    let [c, d] = pairs[usize::from(byte & 15)];
                    *group = [a, b, c, d];
                }
            } else {
                for (&byte, group) in packed.iter().zip(groups) {
                    *group = [
                        colors[usize::from(byte >> 6)],
                        colors[usize::from((byte >> 4) & 3)],
                        colors[usize::from((byte >> 2) & 3)],
                        colors[usize::from(byte & 3)],
                    ];
                }
            }
            if !tail.is_empty() {
                let byte = packed[full];
                for (i, target) in tail.iter_mut().enumerate() {
                    *target = colors[usize::from((byte >> (6 - 2 * i)) & 3)];
                }
            }
        }
        4 => {
            let (groups, tail) = output.as_chunks_mut::<2>();
            let full = groups.len();
            if LOOKUP {
                let pairs: [[u32; 2]; 256] =
                    std::array::from_fn(|i| [colors[i >> 4], colors[i & 15]]);
                for (&byte, group) in packed.iter().zip(groups) {
                    *group = pairs[usize::from(byte)];
                }
            } else {
                for (&byte, group) in packed.iter().zip(groups) {
                    *group = [
                        colors[usize::from(byte >> 4)],
                        colors[usize::from(byte & 15)],
                    ];
                }
            }
            if let Some(target) = tail.first_mut() {
                *target = colors[usize::from(packed[full] >> 4)];
            }
        }
        _ => unreachable!("generated palette width"),
    }
}

const METHODS: [Decoder; 4] = [reference, reference, expand::<false>, expand::<true>];

struct Sample {
    packed: Vec<u8>,
    pixels: Vec<u32>,
}

fn generated(n: usize, count: usize, seed: usize) -> Sample {
    assert!((2..=MAX_COLORS).contains(&count) && count <= n && n <= MAX_PIXELS);
    let mut palette = Palette {
        colors: std::array::from_fn(|i| color(seed.wrapping_mul(257).wrapping_add(i))),
        indices: [0; MAX_PIXELS],
        count,
        pixels: n,
    };
    for (i, index) in palette.indices[..n].iter_mut().enumerate() {
        *index = (varied(seed, i) % count) as u8;
    }
    let pixels = palette.indices[..n]
        .iter()
        .map(|&i| rgb32(&palette.colors[usize::from(i)]))
        .collect();
    let mut packed = Vec::new();
    palette.write(&mut packed);
    assert_eq!(validate(PALETTE, &packed, n), Some(packed.len()));
    Sample { packed, pixels }
}

#[test]
fn multibit_local_expansions_preserve_all_lengths_and_guards() {
    const GUARD: u32 = 0xA5A5_A5A5;
    for n in 2..=MAX_PIXELS {
        for count in 2..=MAX_COLORS.min(n) {
            let sample = generated(n, count, n ^ count);
            let mut storage = vec![GUARD; n + 6];
            for method in METHODS {
                storage.fill(GUARD);
                method(&sample.packed, &mut storage[3..3 + n]);
                assert_eq!(&storage[3..3 + n], sample.pixels);
                assert!(
                    storage[..3]
                        .iter()
                        .chain(&storage[3 + n..])
                        .all(|&p| p == GUARD)
                );
            }
        }
    }
}

#[test]
fn multibit_local_expansions_cover_every_valid_packed_byte() {
    for count in 3..=MAX_COLORS {
        let width = bits(count);
        let group = 8 / width;
        let n = 32;
        for byte in 0..=u8::MAX {
            let mut sample = generated(n, count, usize::from(byte));
            let offset = 1 + count * 3;
            sample.packed[offset..].fill(byte);
            if validate(PALETTE, &sample.packed, n).is_none() {
                continue;
            }
            let colors: Vec<_> = sample.packed[1..offset]
                .chunks_exact(3)
                .map(rgb32)
                .collect();
            let expected: Vec<_> = (0..n)
                .map(|i| {
                    let shift = 8 - width * ((i % group) + 1);
                    colors[usize::from((byte >> shift) & ((1 << width) - 1))]
                })
                .collect();
            for method in METHODS {
                let mut output = vec![0; n];
                method(&sample.packed, &mut output);
                assert_eq!(output, expected);
            }
        }
    }
}

fn matrix(n: usize, count: usize) {
    const BATCH: usize = 64;
    const BATCHES: usize = 16;
    const TRIALS: usize = 4;
    const GUARD: u32 = 0xA5A5_A5A5;
    let input: Vec<_> = (0..128).map(|seed| generated(n, count, seed)).collect();
    let mut samples: [Vec<Duration>; 4] = std::array::from_fn(|_| Vec::with_capacity(TRIALS));
    let mut output: Vec<_> = (0..BATCH).map(|_| vec![GUARD; n + 2]).collect();
    let mut exact_pixels = 0usize;
    let mut payload_bytes = 0usize;
    for trial in 0..TRIALS {
        let mut elapsed = [Duration::ZERO; 4];
        let mut positions = [[0usize; 4]; 4];
        for batch in 0..BATCHES {
            let start = batch * BATCH % input.len();
            let batch_input = &input[start..start + BATCH];
            for (position, counts) in positions.iter_mut().enumerate() {
                let arm = (position + trial + batch) % 4;
                counts[arm] += 1;
                let method = black_box(METHODS[arm]);
                for row in &mut output {
                    row.fill(GUARD);
                }
                let start = Instant::now();
                for (sample, row) in batch_input.iter().zip(&mut output) {
                    method(black_box(&sample.packed), black_box(&mut row[1..1 + n]));
                }
                elapsed[arm] += start.elapsed();
                for (sample, row) in batch_input.iter().zip(&output) {
                    assert_eq!(&row[1..1 + n], sample.pixels);
                    assert_eq!((row[0], row[n + 1]), (GUARD, GUARD));
                    exact_pixels += n;
                    payload_bytes += sample.packed.len();
                }
            }
        }
        assert_eq!(positions, [[BATCHES / 4; 4]; 4]);
        for (arm, duration) in elapsed.into_iter().enumerate() {
            samples[arm].push(duration);
        }
    }
    for (arm, times) in samples.iter_mut().enumerate() {
        let raw: Vec<_> = times.iter().map(|v| v.as_secs_f64() * 1000.0).collect();
        println!("COMPACT_MULTIBIT_DECODE_TRIALS pixels={n} colors={count} arm={arm} ms={raw:?}");
        times.sort_unstable();
        println!(
            "COMPACT_MULTIBIT_DECODE pixels={n} colors={count} arm={arm} tiles_per_trial={} median_ms={:.6} max_trial_ms={:.6}",
            BATCH * BATCHES,
            (times[1].as_secs_f64() + times[2].as_secs_f64()) * 500.0,
            times[3].as_secs_f64() * 1000.0
        );
    }
    println!(
        "COMPACT_MULTIBIT_DECODE_CHECK pixels={n} colors={count} bytes={payload_bytes} checked_pixels={exact_pixels} exact_pixels=true guards=true"
    );
}

#[test]
#[ignore = "explicit independent generated local palette expansion matrix"]
fn compact_multibit_decode_matrix() {
    for n in [32, 96, 256, 1024] {
        for count in [2, 3, 4, 5, 8, 9, 16] {
            matrix(n, count);
        }
    }
}

#[path = "compact_multibit_decode_repeatability.rs"]
mod repeatability;
