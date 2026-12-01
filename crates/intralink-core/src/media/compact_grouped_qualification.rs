//! Local generated RGB classifier experiments; keep the production codec unchanged.
use super::*;

type Classifier = fn(&[[u8; 3]], &mut Palette) -> usize;

// AXIS == 3 compares complete RGB triples. Other monomorphizations are
// only selected for a pair whose other channels are exactly equal.
#[inline(never)]
fn classify_groups<const AXIS: usize>(pixels: &[[u8; 3]], palette: &mut Palette) -> usize {
    let first = palette.colors[0];
    let second = palette.colors[1];
    let (groups, tail) = pixels.as_chunks::<32>();
    let (output, _) = palette.indices.as_chunks_mut::<32>();
    let mut processed = 0;
    for (group, indices) in groups.iter().zip(output.iter_mut()) {
        let mut valid = true;
        for i in 0..32 {
            let pixel = group[i];
            let (is_second, is_member) = if AXIS == 3 {
                let one = pixel == second;
                (one, (pixel == first) | one)
            } else {
                let matches_shared = (pixel[(AXIS + 1) % 3] == first[(AXIS + 1) % 3])
                    & (pixel[(AXIS + 2) % 3] == first[(AXIS + 2) % 3]);
                let one = pixel[AXIS % 3] == second[AXIS % 3];
                (
                    one & matches_shared,
                    ((pixel[AXIS % 3] == first[AXIS % 3]) | one) & matches_shared,
                )
            };
            indices[i] = u8::from(is_second);
            valid &= is_member;
        }
        if !valid {
            return processed;
        }
        processed += group.len();
    }
    // Match the original partial-group behavior and speculative indices.
    let mut valid = true;
    for (&pixel, index) in tail.iter().zip(&mut palette.indices[processed..]) {
        let is_second = pixel == second;
        valid &= (pixel == first) | is_second;
        *index = u8::from(is_second);
    }
    if valid {
        processed + tail.len()
    } else {
        processed
    }
}

#[inline(never)]
fn fixed_groups(pixels: &[[u8; 3]], palette: &mut Palette) -> usize {
    classify_groups::<3>(pixels, palette)
}

#[inline(never)]
fn channel_groups(pixels: &[[u8; 3]], palette: &mut Palette) -> usize {
    let [first, second] = [palette.colors[0], palette.colors[1]];
    match std::array::from_fn::<_, 3, _>(|i| first[i] != second[i]) {
        [true, false, false] => classify_groups::<0>(pixels, palette),
        [false, true, false] => classify_groups::<1>(pixels, palette),
        [false, false, true] => classify_groups::<2>(pixels, palette),
        _ => fixed_groups(pixels, palette),
    }
}

fn build_with(rgb: &[u8], classify: Classifier) -> Option<Palette> {
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        return Palette::build_legacy(rgb);
    };
    let (pixels, _) = rgb.as_chunks::<3>();
    let mut palette = init_two_color_palette(pixels.len(), first, second);
    let processed = classify(pixels, &mut palette);
    for (i, &color) in pixels.iter().enumerate().skip(processed) {
        let index = match palette.colors[..palette.count]
            .iter()
            .position(|entry| *entry == color)
        {
            Some(index) => index,
            None if palette.count < MAX_COLORS => {
                let index = palette.count;
                palette.colors[index] = color;
                palette.count += 1;
                index
            }
            None => return None,
        };
        palette.indices[i] = index as u8;
    }
    Some(palette)
}

#[inline(never)]
fn build_fixed(rgb: &[u8]) -> Option<Palette> {
    build_with(rgb, fixed_groups)
}

#[inline(never)]
fn build_channel(rgb: &[u8]) -> Option<Palette> {
    build_with(rgb, channel_groups)
}

fn encode_fixed_groups(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with(rgb, out, budget, build_fixed)
}

fn encode_channel_groups(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
    encode_with(rgb, out, budget, build_channel)
}

fn classifier_arms() -> [Classifier; 4] {
    [
        classify_two_color_prefix,
        classify_two_color_prefix,
        fixed_groups,
        channel_groups,
    ]
}

fn grouped_encoder_arms() -> [Encoder; 4] {
    [
        shared_resume,
        shared_resume,
        encode_fixed_groups,
        encode_channel_groups,
    ]
}

// axis=0..2 selects one varying channel; 3 uses an arbitrary RGB pair.
// Prefix starts with the ordered pair, including in late-color tests.
fn pair(tile: usize, axis: usize) -> ([u8; 3], [u8; 3]) {
    let first = color(tile * 257);
    let mut second = first;
    if axis < 3 {
        second[axis] ^= 0xD3;
    } else {
        for (channel, mask) in second.iter_mut().zip([0x21, 0xA5, 0x7E]) {
            *channel ^= mask;
        }
    }
    (first, second)
}

fn paired_pixels(n: usize, seed: usize, axis: usize, alternating: bool) -> Vec<[u8; 3]> {
    let (first, second) = pair(seed, axis);
    (0..n)
        .map(|i| {
            if i == 0 {
                first
            } else if i == 1
                || (if alternating {
                    i % 2
                } else {
                    varied(seed, i) % 2
                }) == 1
            {
                second
            } else {
                first
            }
        })
        .collect()
}

#[test]
fn grouped_classifier_retains_exact_prefix_and_tail_semantics() {
    // Check every possible tail length and every late third-color boundary.
    for n in 1..=MAX_PIXELS {
        for axis in 0..4 {
            let original = paired_pixels(n, n ^ axis, axis, false);
            let (first, second) = pair(n ^ axis, axis);
            for late in [None, Some(n / 2), Some(n - 1)] {
                let mut pixels = original.clone();
                if let Some(index) = late {
                    let mut third = first;
                    third[(axis + 1) % 3] ^= 1;
                    if third == second {
                        third[(axis + 2) % 3] ^= 1;
                    }
                    pixels[index] = third;
                }
                let mut expected = init_two_color_palette(n, first, second);
                expected.indices.fill(0xA5);
                let processed = classify_two_color_prefix(&pixels, &mut expected);
                for method in [fixed_groups as Classifier, channel_groups] {
                    let mut actual = init_two_color_palette(n, first, second);
                    actual.indices.fill(0xA5);
                    assert_eq!(
                        method(&pixels, &mut actual),
                        processed,
                        "n={n} axis={axis} late={late:?}"
                    );
                    assert_eq!(actual.indices, expected.indices);
                }
            }
        }
    }
}

fn assert_grouped_bytes(rgb: &[u8]) {
    let mut full = Vec::new();
    let mode = encode(rgb, &mut full, MAX_PIXELS * 3).unwrap();
    for budget in [
        0,
        7,
        18,
        19,
        full.len().saturating_sub(1),
        full.len(),
        full.len() + 1,
        MAX_PIXELS * 3,
    ] {
        let mut expected = vec![0xA5, 0x5A];
        let reference = encode(rgb, &mut expected, budget);
        for encoder in grouped_encoder_arms() {
            let mut actual = vec![0xA5, 0x5A];
            let result = encoder(rgb, &mut actual, budget);
            assert_eq!((result, &actual), (reference, &expected));
            if result.is_none() {
                assert_eq!(actual, [0xA5, 0x5A]);
            }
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

#[test]
fn grouped_encoder_preserves_mode_bytes_budgets_and_late_colors() {
    for n in [
        1, 7, 31, 32, 33, 63, 64, 65, 255, 256, 257, 511, 767, 1023, 1024,
    ] {
        for axis in 0..4 {
            for alternating in [false, true] {
                let original = paired_pixels(n, n + axis, axis, alternating);
                for late in [None, Some(15), Some(31), Some(32), Some(n - 1)] {
                    let mut pixels = original.clone();
                    if let Some(i) = late.filter(|&i| i < n) {
                        let mut third = pixels[0];
                        third[(axis + 1) % 3] ^= 1;
                        pixels[i] = third;
                    }
                    let rgb = pixels.as_flattened();
                    assert_grouped_bytes(rgb);
                }
            }
        }
        for count in [3, 4, 8, 16, 17, 257] {
            let rgb: Vec<_> = (0..n).flat_map(|i| color(varied(n, i) % count)).collect();
            assert_grouped_bytes(&rgb);
        }
    }
}

fn pair_corpus(axis: usize, alternating: bool, late: bool) -> Vec<Vec<u8>> {
    (0..128)
        .map(|tile| {
            let n = if tile % 17 == 0 { 767 } else { MAX_PIXELS };
            let mut pixels = paired_pixels(n, tile, axis, alternating);
            if late {
                let mut third = pixels[0];
                third[(axis + 1) % 3] ^= 1;
                pixels[n - 3] = third;
            }
            pixels.as_flattened().to_vec()
        })
        .collect()
}

fn paired_phase_profile(label: &str, tiles: &[Vec<u8>]) {
    const BATCH: usize = 64;
    const BATCHES: usize = 64;
    const TRIALS: usize = 4;
    let pairs: Vec<_> = tiles
        .iter()
        .map(|rgb| probe_two_color_pair(rgb).unwrap())
        .collect();
    let expected: Vec<_> = tiles
        .iter()
        .zip(&pairs)
        .map(|(rgb, &(first, second))| {
            let (pixels, _) = rgb.as_chunks::<3>();
            let mut palette = init_two_color_palette(pixels.len(), first, second);
            let length = classify_two_color_prefix(pixels, &mut palette);
            (length, palette)
        })
        .collect();
    let mut outputs: Vec<_> = (0..BATCH)
        .map(|_| init_two_color_palette(0, [0; 3], [0; 3]))
        .collect();
    let mut accepted = [0usize; BATCH];
    let mut samples: [Vec<Duration>; 4] = std::array::from_fn(|_| Vec::new());
    let mut pack_samples = Vec::new();
    let mut run_samples = Vec::new();
    let mut checked = 0usize;
    let mut out = Vec::with_capacity(MAX_PIXELS * 3);
    for trial in 0..TRIALS {
        let mut elapsed = [Duration::ZERO; 4];
        let mut packing = Duration::ZERO;
        let mut runs = Duration::ZERO;
        for batch in 0..BATCHES {
            let offset = batch * BATCH % tiles.len();
            let input = &tiles[offset..offset + BATCH];
            let pairs = &pairs[offset..offset + BATCH];
            let expected = &expected[offset..offset + BATCH];
            for step in 0..4 {
                let arm = (trial + batch + step) % 4;
                for ((palette, rgb), &(first, second)) in outputs.iter_mut().zip(input).zip(pairs) {
                    *palette = init_two_color_palette(rgb.len() / 3, first, second);
                }
                let method = black_box(classifier_arms()[arm]);
                let clock = Instant::now();
                for ((rgb, palette), length) in input.iter().zip(&mut outputs).zip(&mut accepted) {
                    let (pixels, _) = rgb.as_chunks::<3>();
                    *length = method(black_box(pixels), black_box(palette));
                }
                elapsed[arm] += clock.elapsed();
                for ((length, actual), (wanted, reference)) in
                    accepted.iter().zip(&outputs).zip(expected)
                {
                    assert_eq!(*length, *wanted);
                    assert_eq!(actual.indices, reference.indices);
                    checked += *wanted;
                }
            }
            // Prebuilt reference palettes, not a sum of production phases.
            // Only complete two-color inputs are included in writer/run timing.
            let clock = Instant::now();
            for (length, palette) in expected {
                if *length == palette.pixels {
                    out.clear();
                    write_one_bit_word(black_box(&palette.indices[..*length]), &mut out);
                    black_box(&out);
                }
            }
            packing += clock.elapsed();
            let clock = Instant::now();
            for (rgb, (length, palette)) in input.iter().zip(expected) {
                if *length == palette.pixels {
                    let mut count = 0;
                    let limit = palette.len();
                    for_runs(black_box(rgb), |_, _| {
                        count += 1;
                        2 + 4 * count < limit
                    });
                    black_box(count);
                }
            }
            runs += clock.elapsed();
        }
        for (sample, time) in samples.iter_mut().zip(elapsed) {
            sample.push(time);
        }
        pack_samples.push(packing);
        run_samples.push(runs);
    }
    let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
    let median = |durations: &mut [Duration]| {
        durations.sort_unstable();
        (ms(durations[1]) + ms(durations[2])) / 2.0
    };
    for (arm, durations) in samples.iter_mut().enumerate() {
        println!(
            "COMPACT_GROUPED_PHASE_TRIALS kind={label} arm={arm} ms={:?}",
            durations.iter().copied().map(ms).collect::<Vec<_>>()
        );
        println!(
            "COMPACT_GROUPED_CLASSIFY kind={label} arm={arm} tiles_per_trial={} median_ms={:.3}",
            BATCH * BATCHES,
            median(durations)
        );
    }
    println!(
        "COMPACT_GROUPED_PHASE kind={label} tiles_per_trial={} complete_tiles={} write_ms={:.3} runs_ms={:.3} accepted_pixels={checked} exact_indices=true",
        BATCH * BATCHES,
        tiles
            .iter()
            .zip(&expected)
            .filter(|(rgb, (len, _))| rgb.len() / 3 == *len)
            .count(),
        median(&mut pack_samples),
        median(&mut run_samples)
    );
}

#[test]
#[ignore = "explicit balanced local RGB classifier and encoder experiments"]
fn compact_grouped_classifier_balanced_ab() {
    for (label, axis, alternating, late) in [
        ("red", 0, false, false),
        ("green", 1, false, false),
        ("blue", 2, false, false),
        ("all_channels", 3, false, false),
        ("alternating", 1, true, false),
        ("late_third", 1, false, true),
    ] {
        let tiles = pair_corpus(axis, alternating, late);
        paired_phase_profile(label, &tiles);
        compare(
            "grouped",
            label,
            if late { 3 } else { 2 },
            &tiles,
            64,
            grouped_encoder_arms(),
        );
    }
    for (kind, count) in [
        ("varied", 3),
        ("varied", 16),
        ("varied", 17),
        ("runs", 4),
        ("mixed", 257),
    ] {
        let tiles = corpus(kind, count);
        compare("grouped", kind, count, &tiles, 64, grouped_encoder_arms());
    }
}
