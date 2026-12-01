//! Same-process comparison of exact before/after Compact module snapshots.
//! Copy this file, baseline compact.rs as before.rs and candidate compact.rs
//! as after.rs to a fresh scratch directory. Build with rustc --edition=2024
//! -O -D warnings. Generated RGB only; not a Cargo/link-layout proof.
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
const RAW: u8 = 0;
const TILE_EDGE: usize = 32;
const MAX_PIXELS: usize = TILE_EDGE * TILE_EDGE;
const BATCH: usize = 64;
const BATCHES: usize = 160;
type Encoder = fn(&[u8], &mut Vec<u8>, usize) -> Option<u8>;
fn rgb32(rgb: &[u8]) -> u32 {
    u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2])
}
#[cfg(any(before_direct_rows, after_direct_rows))]
mod compact_snapshot_geometry;
#[cfg(any(before_direct_rows, after_direct_rows))]
use compact_snapshot_geometry::{Tile, verify_direct_rows};

#[path = "after.rs"]
mod after;
#[path = "before.rs"]
mod before;
fn color(index: usize) -> [u8; 3] {
    let v = (index as u32)
        .wrapping_mul(0x0013_9e37)
        .wrapping_add(0x0001_0103);
    let b = v.to_le_bytes();
    [b[0], b[1], b[2]]
}
fn varied(tile: usize, pixel: usize) -> usize {
    let mut value =
        (tile as u32).wrapping_mul(0x9E37_79B9) ^ (pixel as u32).wrapping_mul(0x85EB_CA6B);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    value as usize
}
fn corpus(kind: &str, count: usize) -> Vec<Vec<u8>> {
    (0..128)
        .map(|tile| {
            let n = if kind == "small" {
                1 + tile % 95
            } else if tile % 17 == 0 {
                767
            } else {
                MAX_PIXELS
            };
            (0..n)
                .flat_map(|i| {
                    let index = match kind {
                        "varied" | "small" => varied(tile, i) % count,
                        "alternating" => (i + i / 32) % count,
                        "runs" => (i / 256) % count,
                        "mixed" => match tile % 4 {
                            0 => 0,
                            1 => i / 256,
                            2 => varied(tile, i) % 2,
                            _ => varied(tile, i) % count,
                        },
                        "late" => {
                            let suffix = count.saturating_sub(2);
                            if i >= n.saturating_sub(suffix) {
                                2 + i - (n - suffix)
                            } else {
                                varied(tile, i) % 2
                            }
                        }
                        "prefix" => {
                            if i < tile % 32 {
                                0
                            } else {
                                varied(tile, i) % 2
                            }
                        }
                        _ => unreachable!(),
                    };
                    color(tile * 257 + index)
                })
                .collect()
        })
        .collect()
}
fn main() {
    #[cfg(before_direct_rows)]
    verify_direct_rows(before::try_decode_one_bit_rows);
    #[cfg(after_direct_rows)]
    verify_direct_rows(after::try_decode_one_bit_rows);
    // These local decoder entry points are intentionally not timed here.
    let _ = before::try_decode_repeated_palette_rows;
    let _ = after::try_decode_repeated_palette_rows;
    assert_eq!(before::PALETTE, after::PALETTE);
    assert_eq!(before::RUNS, after::RUNS);
    let arms: [Encoder; 4] = [before::encode, before::encode, after::encode, after::encode];
    for (kind, count) in [
        ("varied", 2),
        ("alternating", 2),
        ("varied", 3),
        ("varied", 4),
        ("varied", 8),
        ("varied", 16),
        ("varied", 17),
        ("varied", 257),
        ("alternating", 3),
        ("alternating", 4),
        ("alternating", 8),
        ("alternating", 16),
        ("alternating", 17),
        ("alternating", 257),
        ("runs", 4),
        ("mixed", 257),
        ("late", 3),
        ("late", 16),
        ("late", 17),
        ("late", 257),
        ("prefix", 2),
        ("small", 2),
        ("small", 17),
    ] {
        let tiles = corpus(kind, count);
        let expected: Vec<_> = tiles
            .iter()
            .map(|rgb| {
                let mut out = Vec::new();
                let mode = before::encode(rgb, &mut out, MAX_PIXELS * 3);
                let mode = mode.unwrap();
                for budget in [0, out.len().saturating_sub(1), out.len(), out.len() + 1] {
                    let mut a = vec![0xA5];
                    let mut b = a.clone();
                    assert_eq!(
                        before::encode(rgb, &mut a, budget),
                        after::encode(rgb, &mut b, budget)
                    );
                    assert_eq!(a, b);
                }
                if mode != RAW {
                    let n = rgb.len() / 3;
                    let mut a = vec![0; n];
                    let mut b = a.clone();
                    assert_eq!(before::validate(mode, &out, n), Some(out.len()));
                    assert_eq!(after::validate(mode, &out, n), Some(out.len()));
                    before::decode(mode, &out, &mut a);
                    after::decode(mode, &out, &mut b);
                    assert_eq!(a, b);
                    assert!(b.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
                } else {
                    assert_eq!(out, rgb.as_slice());
                }
                (Some(mode), out)
            })
            .collect();
        let mut outputs: Vec<_> = (0..BATCH)
            .map(|_| (None, Vec::with_capacity(MAX_PIXELS * 3)))
            .collect();
        let mut times: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
        for trial in 0..4 {
            let mut elapsed = [Duration::ZERO; 4];
            for batch in 0..BATCHES {
                let offset = batch * BATCH % tiles.len();
                for step in 0..4 {
                    let arm = (step + trial + batch) % 4;
                    for (_, out) in &mut outputs {
                        out.clear();
                    }
                    let f = black_box(arms[arm]);
                    let clock = Instant::now();
                    for (rgb, (mode, out)) in tiles[offset..offset + BATCH].iter().zip(&mut outputs)
                    {
                        *mode = f(black_box(rgb), black_box(out), MAX_PIXELS * 3);
                    }
                    elapsed[arm] += clock.elapsed();
                    for (actual, reference) in outputs.iter().zip(&expected[offset..offset + BATCH])
                    {
                        assert_eq!(actual, reference);
                    }
                }
            }
            for (samples, time) in times.iter_mut().zip(elapsed) {
                samples.push(time.as_secs_f64() * 1000.);
            }
        }
        for (arm, samples) in times.iter_mut().enumerate() {
            println!("COMPACT_SNAPSHOT_TRIALS kind={kind} colors={count} arm={arm} ms={samples:?}");
            samples.sort_by(f64::total_cmp);
            println!(
                "COMPACT_SNAPSHOT_AB kind={kind} colors={count} arm={arm} tiles_per_trial={} median_ms={:.3} exact_bytes=true",
                BATCH * BATCHES,
                (samples[1] + samples[2]) / 2.
            );
        }
    }
    println!("COMPACT_SNAPSHOT_PASS cases=23 exact_bytes=true exact_pixels=true");
}
