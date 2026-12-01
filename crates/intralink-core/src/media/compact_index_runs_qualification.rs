//! Local generated-data experiments for exact capped run counting over palette indices.
use super::*;

type Counter = fn(&[u8], Option<&Palette>, usize, usize) -> usize;

// The existing selection stops as soon as a run count cannot strictly beat
// the smallest representation or cannot fit the budget.
fn cutoff(size: usize, budget: usize) -> usize {
    size.saturating_sub(2)
        .div_ceil(4)
        .max(1)
        .min(budget.saturating_sub(2) / 4 + 1)
}

#[inline(never)]
fn rgb_count(rgb: &[u8], _palette: Option<&Palette>, size: usize, budget: usize) -> usize {
    let mut runs = 0;
    for_runs(rgb, |_, _| {
        runs += 1;
        let len = 2 + 4 * runs;
        len < size && len <= budget
    });
    runs
}

#[inline(never)]
fn count_indices(indices: &[u8], cap: usize) -> usize {
    let Some((&first, rest)) = indices.split_first() else {
        return 0;
    };
    let mut previous = first;
    let mut run_len = 1usize;
    let mut runs = 1usize;
    if runs >= cap {
        return runs;
    }
    for &index in rest {
        if index == previous && run_len < 256 {
            run_len += 1;
        } else {
            runs += 1;
            if runs >= cap {
                return runs;
            }
            previous = index;
            run_len = 1;
        }
    }
    runs
}

#[inline(never)]
fn index_count(rgb: &[u8], palette: Option<&Palette>, size: usize, budget: usize) -> usize {
    match palette {
        Some(p) => count_indices(&p.indices[..p.pixels], cutoff(size, budget)),
        None => rgb_count(rgb, None, size, budget),
    }
}

// Binary indices carry one bit per byte. Adjacent XOR popcounts give a
// conservative lower bound on run count, before mandatory 256-pixel splits.
// If that lower bound proves the cutoff reached, the original count is
// exactly the cutoff. Otherwise use the exact capped scalar count.
#[inline(never)]
fn binary_count(rgb: &[u8], palette: Option<&Palette>, size: usize, budget: usize) -> usize {
    let Some(palette) = palette else {
        return rgb_count(rgb, None, size, budget);
    };
    let indices = &palette.indices[..palette.pixels];
    let cap = cutoff(size, budget);
    if palette.count == 2 && indices.len() >= 256 {
        if cap == 1 {
            return 1;
        }
        let (left, _) = indices[..indices.len() - 1].as_chunks::<8>();
        let (right, _) = indices[1..].as_chunks::<8>();
        let mut lower = 1usize;
        for (a, b) in left.iter().zip(right) {
            lower += (u64::from_ne_bytes(*a) ^ u64::from_ne_bytes(*b)).count_ones() as usize;
            if lower >= cap {
                return cap;
            }
        }
    }
    count_indices(indices, cap)
}

// Same selection, writer and fallback as the current tile encoder; only
// the capped run count changes. No alternative code in the public runtime.
#[inline(never)]
fn encode_with_count(rgb: &[u8], out: &mut Vec<u8>, budget: usize, counter: Counter) -> Option<u8> {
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
    let runs = counter(rgb, palette.as_ref(), size, budget);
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

fn reference(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_count(rgb, out, budget, rgb_count)
}
fn scalar(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_count(rgb, out, budget, index_count)
}
fn binary(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with_count(rgb, out, budget, binary_count)
}
fn counters() -> [Counter; 4] {
    [rgb_count, rgb_count, index_count, binary_count]
}
fn encoders() -> [Encoder; 4] {
    [reference, reference, scalar, binary]
}

#[test]
fn index_runs_match_exact_cutoff_split_and_budget_semantics() {
    for n in 1..=MAX_PIXELS {
        for (colors, period) in [
            (2, 1),
            (2, 7),
            (2, 255),
            (2, 256),
            (2, 257),
            (2, 1024),
            (3, 17),
            (16, 31),
            (17, 1),
        ] {
            let rgb: Vec<u8> = (0..n).flat_map(|i| color((i / period) % colors)).collect();
            let palette = Palette::build(&rgb);
            let full = rgb_count(&rgb, palette.as_ref(), usize::MAX, usize::MAX);
            assert!(full >= 1);
            let run_len = 2 + 4 * full;
            let size = palette
                .as_ref()
                .map_or(rgb.len(), |p| p.len().min(rgb.len()));
            for (size, budget) in [
                (size, usize::MAX),
                (size, 0),
                (size, run_len - 1),
                (size, run_len),
                (run_len, run_len),
                (run_len + 1, run_len),
                (1, 1),
                (3, 5),
            ] {
                let expected = rgb_count(&rgb, palette.as_ref(), size, budget);
                for method in [index_count as Counter, binary_count] {
                    assert_eq!(
                        method(&rgb, palette.as_ref(), size, budget),
                        expected,
                        "n={n} colors={colors} period={period} size={size} budget={budget}"
                    );
                }
            }
        }
    }
}

#[test]
fn index_runs_preserve_public_tile_encoder_bytes_and_pixels() {
    for (kind, colors) in [
        ("varied", 2),
        ("alternating", 2),
        ("varied", 3),
        ("varied", 16),
        ("varied", 17),
        ("varied", 257),
        ("runs", 4),
        ("mixed", 257),
        ("late", 3),
        ("late", 16),
    ] {
        let tiles = if kind == "late" {
            additional(kind, colors)
        } else {
            corpus(kind, colors)
        };
        for rgb in tiles {
            let mut full = Vec::new();
            let mode = encode(&rgb, &mut full, MAX_PIXELS * 3).unwrap();
            for budget in [
                0,
                1,
                7,
                18,
                19,
                134,
                135,
                full.len().saturating_sub(1),
                full.len(),
                full.len() + 1,
                MAX_PIXELS * 3,
            ] {
                let mut expected = vec![0xA5, 0x5A];
                let reference = encode(&rgb, &mut expected, budget);
                for method in encoders() {
                    let mut actual = vec![0xA5, 0x5A];
                    let result = method(&rgb, &mut actual, budget);
                    assert_eq!((result, &actual), (reference, &expected));
                }
            }
            if mode == RAW {
                assert_eq!(full, rgb);
            } else {
                let mut pixels = vec![0; rgb.len() / 3];
                assert_eq!(validate(mode, &full, pixels.len()), Some(full.len()));
                decode(mode, &full, &mut pixels);
                assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
            }
        }
    }
}

fn count_profile(kind: &str, colors: usize, tiles: &[Vec<u8>]) {
    const BATCH: usize = 64;
    const BATCHES: usize = 64;
    let palettes: Vec<_> = tiles.iter().map(|rgb| Palette::build(rgb)).collect();
    let limits: Vec<_> = tiles
        .iter()
        .zip(&palettes)
        .map(|(rgb, p)| p.as_ref().map_or(rgb.len(), |p| p.len().min(rgb.len())))
        .collect();
    let expected: Vec<_> = tiles
        .iter()
        .zip(&palettes)
        .zip(&limits)
        .map(|((rgb, p), &size)| rgb_count(rgb, p.as_ref(), size, MAX_PIXELS * 3))
        .collect();
    let mut timings: [Vec<Duration>; 4] = std::array::from_fn(|_| Vec::new());
    let mut checked = 0;
    for trial in 0..4 {
        let mut elapsed = [Duration::ZERO; 4];
        let mut output = [0usize; BATCH];
        for batch in 0..BATCHES {
            let offset = batch * BATCH % tiles.len();
            for step in 0..4 {
                let arm = (step + batch + trial) % 4;
                let counter = black_box(counters()[arm]);
                let clock = Instant::now();
                for (i, target) in output.iter_mut().enumerate() {
                    let j = offset + i;
                    *target = counter(
                        black_box(&tiles[j]),
                        black_box(palettes[j].as_ref()),
                        black_box(limits[j]),
                        MAX_PIXELS * 3,
                    );
                }
                elapsed[arm] += clock.elapsed();
                assert_eq!(output, expected[offset..offset + BATCH]);
                checked += BATCH;
            }
        }
        for (samples, time) in timings.iter_mut().zip(elapsed) {
            samples.push(time);
        }
    }
    for (arm, samples) in timings.iter_mut().enumerate() {
        let ms = |t: Duration| t.as_secs_f64() * 1000.0;
        println!(
            "COMPACT_INDEX_RUNS_TRIALS kind={kind} colors={colors} arm={arm} ms={:?}",
            samples.iter().copied().map(ms).collect::<Vec<_>>()
        );
        samples.sort_unstable();
        println!(
            "COMPACT_INDEX_RUNS_COUNT kind={kind} colors={colors} arm={arm} tiles_per_trial={} median_ms={:.3}",
            BATCH * BATCHES,
            (ms(samples[1]) + ms(samples[2])) / 2.0
        );
    }
    println!(
        "COMPACT_INDEX_RUNS_CHECKED kind={kind} colors={colors} counts={checked} exact_counts=true"
    );
}

#[test]
#[ignore = "explicit local generated index run-count qualification"]
fn compact_index_run_count_balanced_ab() {
    for (kind, colors) in [
        ("varied", 2),
        ("alternating", 2),
        ("varied", 3),
        ("varied", 16),
        ("varied", 17),
        ("varied", 257),
        ("runs", 4),
        ("mixed", 257),
        ("late", 3),
        ("late", 16),
    ] {
        let tiles = if kind == "late" {
            additional(kind, colors)
        } else {
            corpus(kind, colors)
        };
        count_profile(kind, colors, &tiles);
        compare("index_runs", kind, colors, &tiles, 64, encoders());
    }
}
