//! Offline generated RGB experiment: conservative multicolor run cutoff.
use super::*;

fn cutoff(size: usize, budget: usize) -> usize {
    size.saturating_sub(2)
        .div_ceil(4)
        .max(1)
        .min(budget.saturating_sub(2) / 4 + 1)
}

// Only a lower bound: exact 256-pixel splitting stays in the RGB fallback.
// Never accept a smaller count than the original strictly capped count.
#[inline(never)]
pub(super) fn prove<const STRATEGY: u8>(
    indices: &[u8],
    size: usize,
    budget: usize,
) -> Option<usize> {
    let cap = cutoff(size, budget);
    if cap == 1 {
        return Some(1);
    }
    let mut lower = 1usize;
    if STRATEGY == 1 {
        for adjacent in indices.windows(2) {
            lower += usize::from(adjacent[0] != adjacent[1]);
            if lower >= cap {
                return Some(cap);
            }
        }
    } else {
        // Each palette index is in 0..16. Fold the XOR nibble into bit zero
        // of each byte lane, then count changed lanes (not changed bits).
        let (left, _) = indices[..indices.len() - 1].as_chunks::<8>();
        let (right, _) = indices[1..].as_chunks::<8>();
        for (a, b) in left.iter().zip(right) {
            let diff = u64::from_ne_bytes(*a) ^ u64::from_ne_bytes(*b);
            let lanes = (diff | (diff >> 1) | (diff >> 2) | (diff >> 3)) & 0x0101_0101_0101_0101;
            lower += lanes.count_ones() as usize;
            if lower >= cap {
                return Some(cap);
            }
        }
    }
    None
}

fn candidate<const STRATEGY: u8>(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    if rgb.len() / 3 < 256 {
        static_reference(rgb, out, budget)
    } else {
        static_encode_impl::<STRATEGY>(rgb, out, budget, large_builder)
    }
}

const ARMS: [Encoder; 4] = [split::<256>, split::<256>, candidate::<1>, candidate::<2>];

#[test]
fn conservative_multicolor_proof_never_miscounts() {
    let mut checked = 0usize;
    for n in 1..=MAX_PIXELS {
        for (colors, period) in [
            (3, 1),
            (4, 7),
            (8, 17),
            (16, 255),
            (16, 256),
            (16, 257),
            (16, 1024),
        ] {
            let indices: Vec<_> = (0..n).map(|i| ((i / period) % colors) as u8).collect();
            let rgb: Vec<_> = indices
                .iter()
                .flat_map(|&i| color(usize::from(i)))
                .collect();
            for (size, budget) in [
                (1, 1),
                (7, 7),
                (32, 31),
                (135, 3072),
                (260, 3072),
                (520, 3072),
                (3072, 0),
                (3072, 15),
                (3072, 3072),
            ] {
                let mut expected = 0;
                for_runs(&rgb, |_, _| {
                    expected += 1;
                    let length = 2 + 4 * expected;
                    length < size && length <= budget
                });
                for proof in [
                    prove::<1>(&indices, size, budget),
                    prove::<2>(&indices, size, budget),
                ] {
                    if let Some(actual) = proof {
                        assert_eq!(actual, expected);
                    }
                    checked += 1;
                }
            }
        }
    }
    // Exhaust all distinct nibble pairs in every byte lane.
    for a in 0..16u8 {
        for b in 0..16u8 {
            for lane in 0..8 {
                let mut indices = [a; 9];
                indices[lane + 1..].fill(b);
                assert_eq!(prove::<2>(&indices, 10, 3072), (a != b).then_some(2));
            }
        }
    }
    println!("MULTICOLOR_PROOF_CHECK cases={checked} nibble_lane_pairs=2048");
}

#[test]
fn multicolor_run_candidates_preserve_payload_and_budget() {
    let mut checked = 0usize;
    for n in [
        1, 2, 31, 32, 95, 96, 255, 256, 257, 511, 512, 767, 1023, 1024,
    ] {
        for colors in [1, 2, 3, 4, 5, 8, 9, 16, 17, 257] {
            for period in [1, 3, 17, 255, 256, 257] {
                let rgb: Vec<_> = (0..n).flat_map(|i| color((i / period) % colors)).collect();
                let mut full = Vec::new();
                let mode = encode(&rgb, &mut full, MAX_PIXELS * 3);
                assert!(mode.is_some());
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
    println!("MULTICOLOR_PAYLOAD_CHECK cases={checked}");
}

#[test]
#[ignore = "explicit local generated RGB image encoder comparison"]
fn compact_multicolor_run_cutoff_image_matrix() {
    use super::super::super::super::image_qualification::{Pattern, image_matrix_with_methods};
    for (width, height, pattern) in [
        (960, 540, Pattern::Colors(2)),
        (960, 540, Pattern::Colors(4)),
        (960, 540, Pattern::Colors(16)),
        (960, 540, Pattern::Colors(17)),
        (97, 79, Pattern::Diverse),
        (1920, 1080, Pattern::Mixed),
        (1920, 1080, Pattern::Diverse),
    ] {
        image_matrix_with_methods(width, height, pattern, ARMS, "multicolor_cutoff");
    }
}

#[test]
fn incremental_local_roundtrip_preserves_partial_rasters() {
    use super::super::super::super::image_qualification::{
        Pattern, compare_incremental_local_roundtrip,
    };
    for (width, height, pattern) in [
        (1, 1, Pattern::Colors(17)),
        (31, 33, Pattern::Diverse),
        (97, 79, Pattern::Colors(17)),
        (97, 79, Pattern::Mixed),
    ] {
        compare_incremental_local_roundtrip(
            width,
            height,
            pattern,
            [split::<256>, split::<256>, candidate::<2>, candidate::<2>],
            1,
        );
    }
}

#[test]
#[ignore = "explicit offline generated RGB roundtrip comparison"]
fn compact_incremental_local_roundtrip_matrix() {
    use super::super::super::super::image_qualification::{
        Pattern, compare_incremental_local_roundtrip,
    };
    for (width, height, pattern) in [
        (960, 540, Pattern::Colors(2)),
        (960, 540, Pattern::Colors(4)),
        (960, 540, Pattern::Colors(16)),
        (960, 540, Pattern::Colors(17)),
        (960, 540, Pattern::Diverse),
        (1920, 1080, Pattern::Mixed),
        (1920, 1080, Pattern::Diverse),
        (1920, 1080, Pattern::Colors(17)),
    ] {
        compare_incremental_local_roundtrip(
            width,
            height,
            pattern,
            [split::<256>, split::<256>, candidate::<2>, candidate::<2>],
            4,
        );
    }
}
