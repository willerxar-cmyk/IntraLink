//! Repeated, balanced measurements of existing independent RGB tile decoders.
//! No production path changes; all inputs are generated locally.
use super::*;

const ARMS: usize = 4;
const BATCH: usize = 64;
const GUARD: u32 = 0xA5A5_A5A5;

fn orders() -> [[usize; ARMS]; 24] {
    let mut result = Vec::with_capacity(24);
    for a in 0..ARMS {
        for b in 0..ARMS {
            for c in 0..ARMS {
                for d in 0..ARMS {
                    let order = [a, b, c, d];
                    if (0..ARMS).all(|arm| order.contains(&arm)) {
                        result.push(order);
                    }
                }
            }
        }
    }
    result.try_into().unwrap()
}

fn hash_bytes(hash: &mut u64, data: &[u8]) {
    for &byte in data {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3);
    }
}

fn exact_batch(input: &[Sample], output: &[Vec<u32>], n: usize) {
    assert_eq!(input.len(), output.len());
    for (sample, row) in input.iter().zip(output) {
        assert_eq!(&row[1..1 + n], sample.pixels);
        assert_eq!((row[0], row[n + 1]), (GUARD, GUARD));
    }
}

fn repeat_case(n: usize, count: usize, trials: usize, batches: usize) {
    let orders = orders();
    assert!(batches > 0 && batches.is_multiple_of(orders.len()));
    let mut output: Vec<_> = (0..BATCH).map(|_| vec![GUARD; n + 2]).collect();
    let mut checked_pixels = 0u64;
    let mut checked_bytes = 0u64;
    let mut fingerprint = 0xCBF2_9CE4_8422_2325u64;

    for trial in 0..trials {
        // Independent generated colors and indices per trial, identical for
        // all four arms. Every permutation occurs equally often.
        let input: Vec<_> = (0..2 * BATCH)
            .map(|seed| generated(n, count, seed + trial * 2 * BATCH))
            .collect();
        for sample in &input {
            hash_bytes(
                &mut fingerprint,
                &(sample.packed.len() as u64).to_le_bytes(),
            );
            hash_bytes(&mut fingerprint, &sample.packed);
            for &pixel in &sample.pixels {
                hash_bytes(&mut fingerprint, &pixel.to_le_bytes());
            }
        }

        // One untimed warm-up per arm on the same data and buffers.
        for method in METHODS {
            for (sample, row) in input[..BATCH].iter().zip(&mut output) {
                row.fill(GUARD);
                method(&sample.packed, &mut row[1..1 + n]);
            }
            exact_batch(&input[..BATCH], &output, n);
        }

        let mut elapsed = [Duration::ZERO; ARMS];
        let mut position_counts = [[0usize; ARMS]; ARMS];
        let mut order_counts = [0usize; 24];
        for batch in 0..batches {
            let start = ((batch + trial) % 2) * BATCH;
            let batch_input = &input[start..start + BATCH];
            let permutation = (batch + trial * 7) % orders.len();
            order_counts[permutation] += 1;
            for (position, arm) in orders[permutation].into_iter().enumerate() {
                position_counts[position][arm] += 1;
                let method = black_box(METHODS[arm]);
                for row in &mut output {
                    row.fill(GUARD);
                }
                let clock = Instant::now();
                for (sample, row) in batch_input.iter().zip(&mut output) {
                    method(black_box(&sample.packed), black_box(&mut row[1..1 + n]));
                }
                elapsed[arm] += clock.elapsed();
                exact_batch(batch_input, &output, n);
                checked_pixels += (BATCH * n) as u64;
                checked_bytes += batch_input
                    .iter()
                    .map(|s| s.packed.len() as u64)
                    .sum::<u64>();
            }
        }
        assert_eq!(order_counts, [batches / orders.len(); 24]);
        assert_eq!(position_counts, [[batches / ARMS; ARMS]; ARMS]);
        println!(
            "COMPACT_DECODE_REPEAT_TRIAL pixels={n} colors={count} trial={trial} tiles_per_arm={} a0_ns={} a1_ns={} explicit_ns={} lookup_ns={}",
            BATCH * batches,
            elapsed[0].as_nanos(),
            elapsed[1].as_nanos(),
            elapsed[2].as_nanos(),
            elapsed[3].as_nanos()
        );
    }
    assert_eq!(checked_pixels, (n * BATCH * batches * trials * ARMS) as u64);
    println!(
        "COMPACT_DECODE_REPEAT_CHECK pixels={n} colors={count} trials={trials} batches={batches} bytes={checked_bytes} checked_pixels={checked_pixels} fingerprint={fingerprint:016x} exact_pixels=true guards=true balanced=true"
    );
}

#[test]
fn multibit_repeatability_schedule_and_smoke() {
    let orders = orders();
    let mut unique = orders;
    unique.sort_unstable();
    assert!(unique.windows(2).all(|pair| pair[0] != pair[1]));
    for position in 0..ARMS {
        for arm in 0..ARMS {
            assert_eq!(orders.iter().filter(|row| row[position] == arm).count(), 6);
        }
    }
    repeat_case(97, 3, 2, 24);
    repeat_case(255, 16, 2, 24);
}

#[test]
#[ignore = "explicit repeated independent generated RGB decoder measurements"]
fn compact_multibit_decode_repeatability_matrix() {
    for n in [32, 96, 256, 1024] {
        for count in [2, 3, 4, 8, 16] {
            repeat_case(n, count, 12, 120);
        }
    }
}

#[path = "compact_mixed_expansion_qualification.rs"]
mod mixed_qualification;
