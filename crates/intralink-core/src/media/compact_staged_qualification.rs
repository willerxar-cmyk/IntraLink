//! Balanced generated-data experiments for palette construction.
use super::super::*;
use super::{color, corpus, frozen, varied};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

type Builder = fn(&[u8]) -> Option<Palette>;

#[inline(never)]
fn original(rgb: &[u8]) -> Option<Palette> {
    Palette::build_legacy(rgb)
}

// The restart experiment shares the production classifier but deliberately
// discards the validated prefix on a late third color.
#[inline(never)]
fn restart(rgb: &[u8]) -> Option<Palette> {
    if let Some((first, second)) = probe_two_color_pair(rgb) {
        let (pixels, _) = rgb.as_chunks::<3>();
        let mut palette = init_two_color_palette(pixels.len(), first, second);
        if classify_two_color_prefix(pixels, &mut palette) == pixels.len() {
            return Some(palette);
        }
    }
    Palette::build_legacy(rgb)
}

#[inline(never)]
fn resume(rgb: &[u8]) -> Option<Palette> {
    build_staged_palette(rgb)
}

#[inline(never)]
fn encode_with(rgb: &[u8], out: &mut Vec<u8>, budget: usize, build: Builder) -> Option<u8> {
    debug_assert!(!rgb.is_empty() && rgb.len() <= MAX_PIXELS * 3 && rgb.len().is_multiple_of(3));
    // Avoid probing alternating or textured prefixes. This only selects
    // whether to try the fast path, never the encoding itself.
    let repeated_prefix = rgb.get(..12).is_some_and(|prefix| {
        prefix[..3] == prefix[3..6] && prefix[..3] == prefix[6..9] && prefix[..3] == prefix[9..12]
    });
    if repeated_prefix && short_runs(rgb, out, budget) {
        return Some(RUNS);
    }
    let palette = build(rgb);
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
        PALETTE => palette.as_ref()?.write(out),
        _ => out.extend_from_slice(rgb),
    }
    Some(mode)
}

fn methods() -> [Builder; 4] {
    [original, original, restart, resume]
}

fn exact(rgb: &[u8]) {
    let mut payload = Vec::new();
    let mode = frozen::encode(rgb, &mut payload, MAX_PIXELS * 3).unwrap();
    for budget in [
        0,
        7,
        18,
        19,
        134,
        135,
        136,
        payload.len().saturating_sub(1),
        payload.len(),
        payload.len() + 1,
        MAX_PIXELS * 3,
    ] {
        let mut reference = vec![0xA5];
        let expected = frozen::encode(rgb, &mut reference, budget);
        let mut actual = vec![0xA5];
        let mode = encode(rgb, &mut actual, budget);
        assert_eq!((mode, &actual), (expected, &reference));
        for build in methods() {
            let mut out = vec![0xA5];
            let got = encode_with(rgb, &mut out, budget, build);
            assert_eq!(
                (got, &out),
                (expected, &reference),
                "n={} budget={budget}",
                rgb.len() / 3
            );
        }
    }
    if mode == RAW {
        assert_eq!(payload, rgb);
    } else {
        let mut pixels = vec![0; rgb.len() / 3];
        assert_eq!(validate(mode, &payload, pixels.len()), Some(payload.len()));
        decode(mode, &payload, &mut pixels);
        assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
    }
}

fn additional(kind: &str, count: usize) -> Vec<Vec<u8>> {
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
                        "late" => {
                            let suffix = count.saturating_sub(2);
                            if i >= n.saturating_sub(suffix) {
                                2 + i - (n - suffix)
                            } else {
                                varied(tile, i) % 2
                            }
                        }
                        "small" => varied(tile, i) % count,
                        "prefix" => {
                            if i < (tile % 32) {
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

#[test]
fn staged_palette_experiments_preserve_frozen_output_and_late_order() {
    for n in [
        1, 2, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 255, 256, 257, 511, 767, 1023, 1024,
    ] {
        for seed in 0..8 {
            for colors in [2, 3, 4, 8, 16, 17, 257] {
                let rgb: Vec<u8> = (0..n)
                    .flat_map(|i| color(seed * 257 + varied(seed, i) % colors))
                    .collect();
                exact(&rgb);
            }
            for boundary in [7, 15, 16, 31, 32, 33, n / 2, n - 1, n] {
                for channel in 0..3 {
                    let first = [17, 91, 233];
                    let mut second = first;
                    second[channel] ^= 0x80;
                    let mut third = first;
                    third[(channel + 1) % 3] ^= 1;
                    let rgb: Vec<u8> = (0..n)
                        .flat_map(|i| {
                            if i == boundary {
                                third
                            } else if varied(seed, i).is_multiple_of(2) {
                                first
                            } else {
                                second
                            }
                        })
                        .collect();
                    exact(&rgb);
                }
            }
        }
    }
    for (kind, count) in [
        ("late", 3),
        ("late", 16),
        ("late", 17),
        ("late", 257),
        ("prefix", 2),
        ("small", 2),
        ("small", 17),
    ] {
        for rgb in additional(kind, count) {
            exact(&rgb);
        }
    }
}

type Encoder = fn(&[u8], &mut Vec<u8>, usize) -> Option<u8>;

fn shared_original(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with(rgb, out, budget, original)
}

fn shared_restart(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with(rgb, out, budget, restart)
}

fn shared_resume(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with(rgb, out, budget, resume)
}

fn compare(
    suite: &str,
    kind: &str,
    count: usize,
    tiles: &[Vec<u8>],
    batches: usize,
    arms: [Encoder; 4],
) {
    const BATCH: usize = 64;
    let expected: Vec<_> = tiles
        .iter()
        .map(|rgb| {
            let mut out = Vec::new();
            let mode = frozen::encode(rgb, &mut out, MAX_PIXELS * 3);
            (mode, out)
        })
        .collect();
    let mut outputs: Vec<_> = (0..BATCH)
        .map(|_| (None, Vec::with_capacity(MAX_PIXELS * 3)))
        .collect();
    let mut times: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(4));
    let mut checked = 0usize;
    for trial in 0..4 {
        let mut elapsed = [Duration::ZERO; 4];
        for batch in 0..batches {
            let start_index = batch * BATCH % tiles.len();
            let input = &tiles[start_index..start_index + BATCH];
            let expected = &expected[start_index..start_index + BATCH];
            for step in 0..4 {
                let arm = (step + trial + batch) % 4;
                for (_, out) in &mut outputs {
                    out.clear();
                }
                let encoder = black_box(arms[arm]);
                let start = Instant::now();
                for (rgb, (mode, out)) in input.iter().zip(&mut outputs) {
                    *mode = encoder(black_box(rgb), black_box(out), MAX_PIXELS * 3);
                }
                elapsed[arm] += start.elapsed();
                for (result, reference) in outputs.iter().zip(expected) {
                    assert_eq!(black_box(result), reference);
                    checked += reference.1.len();
                }
            }
        }
        for (samples, time) in times.iter_mut().zip(elapsed) {
            samples.push(time.as_secs_f64() * 1000.0);
        }
    }
    for (arm, samples) in times.iter_mut().enumerate() {
        println!(
            "COMPACT_STAGED_TRIALS suite={suite} kind={kind} colors={count} arm={arm} ms={samples:?}"
        );
        samples.sort_by(f64::total_cmp);
        println!(
            "COMPACT_STAGED_AB suite={suite} kind={kind} colors={count} arm={arm} tiles_per_trial={} median_ms={:.3} exact_bytes=true",
            BATCH * batches,
            (samples[1] + samples[2]) / 2.0
        );
    }
    println!(
        "COMPACT_STAGED_CHECKED suite={suite} kind={kind} colors={count} output_bytes={checked}"
    );
}

fn matrix(suite: &str, arms: [Encoder; 4]) {
    for (kind, colors) in [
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
        let tiles = match kind {
            "late" | "prefix" | "small" => additional(kind, colors),
            _ => corpus(kind, colors),
        };
        compare(suite, kind, colors, &tiles, 160, arms);
    }
}

#[test]
#[ignore = "explicit balanced local palette encoder experiment"]
fn compact_staged_palette_balanced_ab() {
    matrix(
        "shared",
        [
            shared_original,
            shared_original,
            shared_restart,
            shared_resume,
        ],
    );
}

#[test]
#[ignore = "explicit actual encoder balanced comparison"]
fn compact_staged_runtime_balanced_ab() {
    let arms: [Encoder; 4] = [frozen::encode, frozen::encode, encode, encode];
    matrix("runtime", arms);
    // 24 MiB of independently generated RGB in rotation. Each arm sees
    // the same batch and reused output allocation; not a cold-cache proof.
    for count in [2, 16, 257] {
        let tiles: Vec<Vec<u8>> = (0..8192)
            .map(|tile| {
                (0..MAX_PIXELS)
                    .flat_map(|i| color(tile * 257 + varied(tile, i) % count))
                    .collect()
            })
            .collect();
        compare("runtime_wide", "varied", count, &tiles, 128, arms);
    }
}

#[path = "compact_pack_qualification.rs"]
mod pack_qualification;

#[path = "compact_grouped_qualification.rs"]
mod grouped_qualification;

#[path = "compact_index_runs_qualification.rs"]
mod index_runs_qualification;
