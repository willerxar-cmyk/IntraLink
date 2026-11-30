//! Exact local encoder qualification against the frozen 1083b11 implementation.
use super::{MAX_PIXELS, RAW, decode, encode, rgb32, validate};
use std::{hint::black_box, time::Instant};

// Kept independent of the production palette, packing, runs and selection.
mod frozen {
    use super::super::{RAW, TILE_EDGE};
    pub(super) const PALETTE: u8 = 2;
    pub(super) const RUNS: u8 = 3;
    const MAX_PIXELS: usize = TILE_EDGE * TILE_EDGE;
    const MAX_COLORS: usize = 16;

    struct Palette {
        colors: [[u8; 3]; MAX_COLORS],
        indices: [u8; MAX_PIXELS],
        count: usize,
        pixels: usize,
    }

    fn bits(count: usize) -> usize {
        match count {
            2 => 1,
            3..=4 => 2,
            _ => 4,
        }
    }

    impl Palette {
        fn build(rgb: &[u8]) -> Option<Self> {
            // Only probe long, alternating prefixes. Other palettes retain the
            // general builder. A later third color falls back without publishing.
            if rgb.len() >= 96 {
                let (pixels, _) = rgb.as_chunks::<3>();
                let first = pixels[0];
                let second = pixels[1];
                if first != second
                    && pixels[..8]
                        .iter()
                        .enumerate()
                        .all(|(i, color)| *color == if i % 2 == 0 { first } else { second })
                    && let Some(palette) = Self::build_two(pixels, first, second)
                {
                    return Some(palette);
                }
            }
            Self::build_general(rgb)
        }

        fn build_two(pixels: &[[u8; 3]], first: [u8; 3], second: [u8; 3]) -> Option<Self> {
            let mut palette = Self {
                colors: [[0; 3]; MAX_COLORS],
                indices: [0; MAX_PIXELS],
                count: 2,
                pixels: pixels.len(),
            };
            palette.colors[0] = first;
            palette.colors[1] = second;
            for (index, &color) in pixels.iter().enumerate() {
                if color == second {
                    palette.indices[index] = 1;
                } else if color != first {
                    return None;
                }
            }
            Some(palette)
        }

        fn build_general(rgb: &[u8]) -> Option<Self> {
            let mut palette = Self {
                colors: [[0; 3]; MAX_COLORS],
                indices: [0; MAX_PIXELS],
                count: 0,
                pixels: rgb.len() / 3,
            };
            for (i, pixel) in rgb.chunks_exact(3).enumerate() {
                let color = [pixel[0], pixel[1], pixel[2]];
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
            (palette.count >= 2).then_some(palette)
        }

        fn len(&self) -> usize {
            1 + self.count * 3 + (self.pixels * bits(self.count)).div_ceil(8)
        }

        fn write(&self, out: &mut Vec<u8>) {
            out.push(self.count as u8);
            for color in &self.colors[..self.count] {
                out.extend_from_slice(color);
            }
            let width = bits(self.count);
            let per_byte = 8 / width;
            for group in self.indices[..self.pixels].chunks(per_byte) {
                let mut byte = 0;
                for (i, index) in group.iter().enumerate() {
                    byte |= *index << (8 - width * (i + 1));
                }
                out.push(byte);
            }
        }
    }

    /// Each run is one length byte (length minus one) and three RGB bytes.
    /// Runs may cross row boundaries; split after 256 pixels.
    fn for_runs(rgb: &[u8], mut visit: impl FnMut(u8, &[u8]) -> bool) {
        let mut pixels = rgb.chunks_exact(3);
        let Some(mut color) = pixels.next() else {
            return;
        };
        let mut len_minus_one = 0u8;
        for pixel in pixels {
            if pixel == color && len_minus_one < u8::MAX {
                len_minus_one += 1;
            } else {
                if !visit(len_minus_one, color) {
                    return;
                }
                color = pixel;
                len_minus_one = 0;
            }
        }
        let _ = visit(len_minus_one, color);
    }

    // A palette requires at least two colors, a count byte, and one bit per
    // pixel. If a complete run encoding is strictly smaller than that lower
    // bound and RAW, the original selection cannot choose another encoding.
    // Store only a bounded winning prefix; abandon without writing on ties,
    // oversize or budget failure. Dense banded tiles avoid building a palette
    // and scanning their pixels again.
    const SHORT_RUNS: usize = (7 + MAX_PIXELS.div_ceil(8) - 3) / 4;

    fn short_runs(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> bool {
        let strict_limit = rgb.len().min(7 + (rgb.len() / 3).div_ceil(8));
        let mut encoded = [[0u8; 4]; SHORT_RUNS];
        let mut count = 0usize;
        let mut complete = true;
        for_runs(rgb, |length, color| {
            let next = count + 1;
            let size = 2 + 4 * next;
            if size >= strict_limit || size > budget || next > SHORT_RUNS {
                complete = false;
                return false;
            }
            encoded[count] = [length, color[0], color[1], color[2]];
            count = next;
            true
        });
        if !complete || count == 0 {
            return false;
        }
        out.extend_from_slice(&(count as u16).to_be_bytes());
        for run in &encoded[..count] {
            out.extend_from_slice(run);
        }
        true
    }

    /// Append only the smallest encoding and only if the entire payload fits.
    /// Input is one nonuniform, tightly packed tile from a validated grid.
    pub(super) fn encode(rgb: &[u8], out: &mut Vec<u8>, budget: usize) -> Option<u8> {
        debug_assert!(
            !rgb.is_empty() && rgb.len() <= MAX_PIXELS * 3 && rgb.len().is_multiple_of(3)
        );
        // Avoid probing alternating or textured prefixes. This only selects
        // whether to try the fast path, never the encoding itself.
        let repeated_prefix = rgb.get(..12).is_some_and(|prefix| {
            prefix[..3] == prefix[3..6]
                && prefix[..3] == prefix[6..9]
                && prefix[..3] == prefix[9..12]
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

    // Isolated microphases overlap with encode; do not sum them as a frame timer.
    pub(super) fn phase_profile(tiles: &[Vec<u8>], count: usize) {
        use std::{hint::black_box, time::Instant};
        let start = Instant::now();
        for i in 0..count {
            let _ = black_box(Palette::build(black_box(&tiles[i % tiles.len()])));
        }
        let build = start.elapsed();
        let palettes: Vec<_> = tiles
            .iter()
            .map(|rgb| Palette::build(rgb).unwrap())
            .collect();
        let mut out = Vec::with_capacity(MAX_PIXELS * 3);
        let start = Instant::now();
        for i in 0..count {
            out.clear();
            palettes[i % palettes.len()].write(&mut out);
            black_box(&out);
        }
        let write = start.elapsed();
        let start = Instant::now();
        for i in 0..count {
            let rgb = black_box(&tiles[i % tiles.len()]);
            let limit = palettes[i % palettes.len()].len();
            let mut runs = 0;
            for_runs(rgb, |_, _| {
                runs += 1;
                2 + 4 * runs < limit
            });
            black_box(runs);
        }
        let runs = start.elapsed();
        println!(
            "COMPACT_VARIED_PHASE tiles={count} build_ms={:.3} write_ms={:.3} runs_ms={:.3}",
            build.as_secs_f64() * 1000.0,
            write.as_secs_f64() * 1000.0,
            runs.as_secs_f64() * 1000.0
        );
    }
}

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

fn assert_exact(rgb: &[u8]) {
    let mut bytes = Vec::new();
    let mode = frozen::encode(rgb, &mut bytes, MAX_PIXELS * 3).unwrap();
    for budget in [
        0,
        1,
        6,
        7,
        18,
        19,
        134,
        135,
        136,
        bytes.len().saturating_sub(1),
        bytes.len(),
        bytes.len() + 1,
        MAX_PIXELS * 3,
    ] {
        let mut old = vec![0xA5];
        let mut new = old.clone();
        let a = frozen::encode(rgb, &mut old, budget);
        let b = encode(rgb, &mut new, budget);
        assert_eq!(
            (a, &old),
            (b, &new),
            "pixels={} budget={budget}",
            rgb.len() / 3
        );
        if a.is_none() {
            assert_eq!(new, [0xA5]);
        }
    }
    if mode == RAW {
        assert_eq!(bytes, rgb);
    } else {
        let mut pixels = vec![0; rgb.len() / 3];
        assert_eq!(validate(mode, &bytes, pixels.len()), Some(bytes.len()));
        decode(mode, &bytes, &mut pixels);
        assert!(pixels.iter().copied().eq(rgb.chunks_exact(3).map(rgb32)));
    }
}

#[test]
fn varied_palette_preserves_frozen_mode_bytes_and_exact_pixels() {
    for n in [
        1, 2, 7, 8, 15, 17, 31, 32, 63, 64, 127, 255, 257, 511, 767, 1023, 1024,
    ] {
        for seed in 0..12 {
            for colors in [2, 3, 4, 8, 16, 17, 257] {
                let rgb: Vec<u8> = (0..n)
                    .flat_map(|i| color(seed * 257 + varied(seed, i) % colors))
                    .collect();
                assert_exact(&rgb);
            }
        }
        for prefix in [0, 1, 7, 8, 15, 31, n / 2, n - 1] {
            for late in [2, 3, 4, 8, 16, 17, 257] {
                let rgb: Vec<u8> = (0..n)
                    .flat_map(|i| {
                        color(if i < prefix {
                            0
                        } else if i == n - 1 {
                            late - 1
                        } else {
                            varied(prefix, i) % 2
                        })
                    })
                    .collect();
                assert_exact(&rgb);
            }
        }
    }
}

#[test]
fn palette_group_boundaries_and_late_cardinality_match_frozen_encoder() {
    for n in [32, 33, 63, 64, 65, 127, 255, 256, 257, 511, 767, 1023, 1024] {
        for channel in 0..3 {
            let first = [17, 91, 233];
            let mut second = first;
            second[channel] ^= 0x80;
            for late in [15, 16, 31, 32, 33, n / 2, n - 1, n] {
                if late > n {
                    continue;
                }
                let mut third = first;
                third[(channel + 1) % 3] ^= 0x01;
                let rgb: Vec<u8> = (0..n)
                    .flat_map(|i| {
                        if i == late {
                            third
                        } else if varied(channel, i) & 1 == 0 {
                            first
                        } else {
                            second
                        }
                    })
                    .collect();
                assert_exact(&rgb);
            }
        }
        for colors in [3, 4, 8, 16, 17, 257] {
            if n < colors + 16 {
                continue;
            }
            // Keep a long varied two-color prefix, then introduce every
            // remaining color exactly once near the end of the tile.
            let prefix = n - (colors - 2);
            let rgb: Vec<u8> = (0..n)
                .flat_map(|i| {
                    color(if i < prefix {
                        varied(n, i) % 2
                    } else {
                        i - prefix + 2
                    })
                })
                .collect();
            assert_exact(&rgb);
        }
    }
}

fn corpus(kind: &str, colors: usize) -> Vec<Vec<u8>> {
    (0..128)
        .map(|tile| {
            let n = if tile % 17 == 0 { 767 } else { MAX_PIXELS };
            (0..n)
                .flat_map(|i| {
                    let index = match kind {
                        "varied" => varied(tile, i) % colors,
                        "alternating" => (i + i / 32) % colors,
                        "runs" => (i / 256) % colors,
                        "mixed" => match tile % 4 {
                            0 => 0,
                            1 => i / 256,
                            2 => varied(tile, i) % 2,
                            _ => varied(tile, i) % colors,
                        },
                        _ => unreachable!(),
                    };
                    color(tile * 257 + index)
                })
                .collect()
        })
        .collect()
}

#[test]
#[ignore = "explicit same-process local encoder A/B"]
fn compact_varied_encoder_ab() {
    const TILES: usize = 30_600;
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
    ] {
        let tiles = corpus(kind, colors);
        for rgb in &tiles {
            assert_exact(rgb);
        }
        if kind == "varied" && colors == 2 {
            frozen::phase_profile(&tiles, TILES);
        }
        let mut times = [Vec::with_capacity(3), Vec::with_capacity(3)];
        let mut expected_bytes = None;
        for trial in 0..3 {
            for fast in [trial % 2 == 1, trial % 2 != 1] {
                let mut out = Vec::with_capacity(MAX_PIXELS * 3);
                let mut bytes = 0;
                let start = Instant::now();
                for i in 0..TILES {
                    let rgb = black_box(&tiles[i % tiles.len()]);
                    out.clear();
                    let mode = if fast {
                        encode(rgb, &mut out, MAX_PIXELS * 3)
                    } else {
                        frozen::encode(rgb, &mut out, MAX_PIXELS * 3)
                    };
                    assert!(black_box(mode).is_some());
                    bytes += black_box(&out).len();
                }
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(*expected_bytes.get_or_insert(bytes), bytes);
                times[usize::from(fast)].push(ms);
                println!(
                    "COMPACT_VARIED_TRIAL kind={kind} colors={colors} fast={fast} trial={trial} bytes={bytes} ms={ms:.3}"
                );
            }
        }
        for values in &mut times {
            values.sort_by(f64::total_cmp);
        }
        println!(
            "COMPACT_VARIED_AB kind={kind} colors={colors} tiles={TILES} reference_ms={:.3} current_ms={:.3} exact_bytes=true",
            times[0][1], times[1][1]
        );
    }
}

#[path = "compact_staged_qualification.rs"]
mod staged_qualification;
