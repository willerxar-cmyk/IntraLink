//! Independent generated RGB tile mixtures. Only local qualification code.
use super::*;

#[derive(Clone, Copy)]
enum Mix {
    Binary,
    BinaryHeavy,
    TwoBitHeavy,
    FourBitHeavy,
    Balanced,
    Partial,
}

const MIXES: [Mix; 6] = [
    Mix::Binary,
    Mix::BinaryHeavy,
    Mix::TwoBitHeavy,
    Mix::FourBitHeavy,
    Mix::Balanced,
    Mix::Partial,
];

impl Mix {
    fn label(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::BinaryHeavy => "binary_heavy",
            Self::TwoBitHeavy => "two_bit_heavy",
            Self::FourBitHeavy => "four_bit_heavy",
            Self::Balanced => "balanced",
            Self::Partial => "partial",
        }
    }

    fn geometry(self, seed: usize) -> (usize, usize) {
        let counts: &[usize] = match self {
            Self::Binary => &[2],
            Self::BinaryHeavy => &[2, 2, 3, 2, 4, 2, 2, 8],
            Self::TwoBitHeavy => &[3, 4, 3, 4, 2, 3, 16, 4],
            Self::FourBitHeavy => &[5, 8, 9, 16, 2, 4, 8, 16],
            Self::Balanced | Self::Partial => &[2, 3, 4, 5, 8, 9, 16],
        };
        let lengths: &[usize] = match self {
            Self::Partial => &[17, 31, 32, 33, 63, 95, 96, 97, 127],
            _ => &[32, 95, 96, 97, 255, 256, 511, 1024],
        };
        let count = counts[varied(seed, 19) % counts.len()];
        let n = lengths[varied(seed ^ 0x53A9, 73) % lengths.len()];
        (n, count)
    }
}

fn varied_sample(n: usize, count: usize, seed: usize) -> Sample {
    let mut palette = Palette {
        colors: std::array::from_fn(|i| color(seed.wrapping_mul(257).wrapping_add(i))),
        indices: [0; MAX_PIXELS],
        count,
        pixels: n,
    };
    for (i, slot) in palette.indices[..n].iter_mut().enumerate() {
        let index = match seed % 4 {
            0 => varied(seed, i) % count,
            1 => (i + seed) % count,
            2 => (i / 7 + seed) % count,
            _ => {
                if i % 13 == 0 {
                    varied(seed, i) % count
                } else {
                    0
                }
            }
        };
        *slot = index as u8;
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

// Compare already implemented methods in a mixed local corpus. Both policy
// decisions are timed, including fallback to the unchanged reference.
fn policy_all(data: &[u8], output: &mut [u32]) {
    match data[0] {
        2 => reference(data, output),
        3 | 4 => expand::<true>(data, output),
        _ => expand::<false>(data, output),
    }
}

fn policy_conservative(data: &[u8], output: &mut [u32]) {
    if output.len() < 96 {
        reference(data, output);
    } else {
        policy_all(data, output);
    }
}

const MIX_METHODS: [Decoder; 4] = [reference, reference, policy_all, policy_conservative];

fn check_mixed(input: &[Sample], output: &[Vec<u32>]) {
    assert_eq!(input.len(), output.len());
    for (sample, row) in input.iter().zip(output) {
        let n = sample.pixels.len();
        assert_eq!(&row[1..1 + n], sample.pixels);
        assert_eq!(row[0], GUARD);
        assert!(row[1 + n..].iter().all(|&p| p == GUARD));
    }
}

fn mixed_case(mix: Mix, trials: usize, batches: usize) {
    let orders = orders();
    assert!(batches > 0 && batches.is_multiple_of(orders.len()));
    let label = mix.label();
    let mut output: Vec<_> = (0..BATCH).map(|_| vec![GUARD; MAX_PIXELS + 2]).collect();
    let mut checked_pixels = 0u64;
    let mut checked_bytes = 0u64;
    let mut fingerprint = 0xCBF2_9CE4_8422_2325u64;
    let mut binary_tiles = 0u64;
    let mut two_bit_tiles = 0u64;
    let mut four_bit_tiles = 0u64;

    for trial in 0..trials {
        let input: Vec<_> = (0..2 * BATCH)
            .map(|i| {
                let seed = trial * 2 * BATCH + i + 4096;
                let (n, count) = mix.geometry(seed);
                varied_sample(n, count, seed)
            })
            .collect();
        for sample in &input {
            hash_bytes(
                &mut fingerprint,
                &(sample.pixels.len() as u64).to_le_bytes(),
            );
            hash_bytes(
                &mut fingerprint,
                &(sample.packed.len() as u64).to_le_bytes(),
            );
            hash_bytes(&mut fingerprint, &sample.packed);
            for &pixel in &sample.pixels {
                hash_bytes(&mut fingerprint, &pixel.to_le_bytes());
            }
        }
        for method in MIX_METHODS {
            for (sample, row) in input[..BATCH].iter().zip(&mut output) {
                row.fill(GUARD);
                method(&sample.packed, &mut row[1..1 + sample.pixels.len()]);
            }
            check_mixed(&input[..BATCH], &output);
        }

        let mut elapsed = [Duration::ZERO; ARMS];
        let mut position_counts = [[0usize; ARMS]; ARMS];
        let mut order_counts = [0usize; 24];
        for batch in 0..batches {
            let start = ((batch + trial) % 2) * BATCH;
            let input = &input[start..start + BATCH];
            let permutation = (batch + trial * 7) % orders.len();
            order_counts[permutation] += 1;
            for (position, arm) in orders[permutation].into_iter().enumerate() {
                position_counts[position][arm] += 1;
                let method = black_box(MIX_METHODS[arm]);
                for row in &mut output {
                    row.fill(GUARD);
                }
                let clock = Instant::now();
                for (sample, row) in input.iter().zip(&mut output) {
                    method(
                        black_box(&sample.packed),
                        black_box(&mut row[1..1 + sample.pixels.len()]),
                    );
                }
                elapsed[arm] += clock.elapsed();
                check_mixed(input, &output);
                for sample in input {
                    checked_pixels += sample.pixels.len() as u64;
                    checked_bytes += sample.packed.len() as u64;
                    match sample.packed[0] {
                        2 => binary_tiles += 1,
                        3 | 4 => two_bit_tiles += 1,
                        _ => four_bit_tiles += 1,
                    }
                }
            }
        }
        assert_eq!(order_counts, [batches / orders.len(); 24]);
        assert_eq!(position_counts, [[batches / ARMS; ARMS]; ARMS]);
        println!(
            "COMPACT_MIXED_EXPANSION_TRIAL mix={label} trial={trial} tiles_per_arm={} a0_ns={} a1_ns={} all_ns={} conservative_ns={}",
            BATCH * batches,
            elapsed[0].as_nanos(),
            elapsed[1].as_nanos(),
            elapsed[2].as_nanos(),
            elapsed[3].as_nanos()
        );
    }
    assert_eq!(
        binary_tiles + two_bit_tiles + four_bit_tiles,
        (BATCH * batches * trials * ARMS) as u64
    );
    println!(
        "COMPACT_MIXED_EXPANSION_CHECK mix={label} trials={trials} batches={batches} bytes={checked_bytes} checked_pixels={checked_pixels} binary={binary_tiles} two_bit={two_bit_tiles} four_bit={four_bit_tiles} fingerprint={fingerprint:016x} exact_pixels=true guards=true balanced=true"
    );
}

#[test]
fn mixed_expansion_preserves_varied_generated_tiles_and_boundaries() {
    for mix in MIXES {
        mixed_case(mix, 1, 24);
    }
}

#[test]
#[ignore = "explicit generated independent mixed RGB tile expansion comparison"]
fn compact_mixed_expansion_matrix() {
    for mix in MIXES {
        mixed_case(mix, 12, 120);
    }
}
