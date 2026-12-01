//! Compact absolute tile encodings. No external codec, heap scratch or unsafe code.
use super::{RAW, TILE_EDGE, Tile, rgb32};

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

// The probe is only a cost decision. Full membership is checked before
// acceptance and the reference fallback always remains available.
fn probe_two_color_pair(rgb: &[u8]) -> Option<([u8; 3], [u8; 3])> {
    if rgb.len() < 96 {
        return None;
    }
    let (pixels, _) = rgb.as_chunks::<3>();
    let first = pixels[0];
    let second = pixels[1..8].iter().copied().find(|&p| p != first)?;
    pixels[2..16]
        .iter()
        .all(|&p| p == first || p == second)
        .then_some((first, second))
}

fn init_two_color_palette(pixels: usize, first: [u8; 3], second: [u8; 3]) -> Palette {
    let mut palette = Palette {
        colors: [[0; 3]; MAX_COLORS],
        indices: [0; MAX_PIXELS],
        count: 2,
        pixels,
    };
    palette.colors[0] = first;
    palette.colors[1] = second;
    palette
}

// Return the length of the exactly classified prefix. Failed groups are
// never accepted; any speculative indices there are overwritten on fallback.
#[inline(never)]
fn classify_two_color_prefix(pixels: &[[u8; 3]], palette: &mut Palette) -> usize {
    let first = palette.colors[0];
    let second = palette.colors[1];
    let mut processed = 0;
    for (group, indices) in pixels.chunks(32).zip(palette.indices.chunks_mut(32)) {
        let mut valid = true;
        for (&pixel, index) in group.iter().zip(indices) {
            let is_second = pixel == second;
            valid &= (pixel == first) | is_second;
            *index = u8::from(is_second);
        }
        if !valid {
            break;
        }
        processed += group.len();
    }
    processed
}

#[inline(never)]
fn build_staged_palette(rgb: &[u8]) -> Option<Palette> {
    let Some((first, second)) = probe_two_color_pair(rgb) else {
        return Palette::build_legacy(rgb);
    };
    let (pixels, _) = rgb.as_chunks::<3>();
    let mut palette = init_two_color_palette(pixels.len(), first, second);
    let processed = classify_two_color_prefix(pixels, &mut palette);
    // The pair is established in the verified first 16 pixels even if
    // the first complete group failed; its first-occurrence order is fixed.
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

impl Palette {
    fn build(rgb: &[u8]) -> Option<Self> {
        build_staged_palette(rgb)
    }

    fn build_legacy(rgb: &[u8]) -> Option<Self> {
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
        if self.count == 2 && self.pixels >= 256 {
            write_one_bit_word(&self.indices[..self.pixels], out);
            return;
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

// Internal palette indices are binary in this path. Eight disjoint byte
// lanes gather into the high byte without cross-lane carries; little-endian
// loading preserves the existing MSB-first wire order on every platform.
#[inline(never)]
fn write_one_bit_word(indices: &[u8], out: &mut Vec<u8>) {
    let (groups, tail) = indices.as_chunks::<8>();
    let mut packed = [0; MAX_PIXELS.div_ceil(8)];
    for (byte, group) in packed.iter_mut().zip(groups) {
        *byte = (u64::from_le_bytes(*group).wrapping_mul(0x8040_2010_0804_0201) >> 56) as u8;
    }
    let mut len = groups.len();
    if !tail.is_empty() {
        for (i, index) in tail.iter().enumerate() {
            packed[len] |= *index << (7 - i);
        }
        len += 1;
    }
    out.extend_from_slice(&packed[..len]);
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
    debug_assert!(!rgb.is_empty() && rgb.len() <= MAX_PIXELS * 3 && rgb.len().is_multiple_of(3));
    // Avoid probing alternating or textured prefixes. This only selects
    // whether to try the fast path, never the encoding itself.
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

fn valid_packed_words(
    packed: &[u8],
    valid_word: impl Fn(u64) -> bool,
    valid_byte: impl Fn(u8) -> bool,
) -> bool {
    let (words, tail) = packed.as_chunks::<8>();
    words
        .iter()
        .all(|word| valid_word(u64::from_ne_bytes(*word)))
        && tail.iter().copied().all(valid_byte)
}

// The unused low bits are validated separately. Thus every packed index,
// including zero padding, can be checked in complete bytes. Full palettes
// cannot contain out-of-range indices at all.
fn valid_indices(packed: &[u8], count: usize) -> bool {
    match count {
        2 | 4 | 16 => true,
        3 => valid_packed_words(
            packed,
            |word| word & (word >> 1) & 0x5555_5555_5555_5555 == 0,
            |byte| byte & (byte >> 1) & 0x55 == 0,
        ),
        8 => valid_packed_words(
            packed,
            |word| word & 0x8888_8888_8888_8888 == 0,
            |byte| byte & 0x88 == 0,
        ),
        5..=7 | 9..=15 => {
            const LOW: u64 = 0x0f0f_0f0f_0f0f_0f0f;
            const TOP: u64 = 0x8080_8080_8080_8080;
            let bias = (0x80 - count as u64) * 0x0101_0101_0101_0101;
            // Each isolated nibble plus bias is at most 138, so no sum
            // carries across bytes. Its top bit is set iff index >= count.
            // Repeated byte masks work in either native byte order.
            valid_packed_words(
                packed,
                |word| (((word & LOW) + bias) | (((word >> 4) & LOW) + bias)) & TOP == 0,
                |byte| usize::from(byte >> 4) < count && usize::from(byte & 15) < count,
            )
        }
        _ => false,
    }
}

fn unpack<const WIDTH: usize, const GROUP: usize>(
    packed: &[u8],
    colors: &[u32; MAX_COLORS],
    pixels: &mut [u32],
) {
    debug_assert_eq!(WIDTH * GROUP, 8);
    // Expand complete bytes into fixed-size pixel arrays. The compiler can
    // unroll the constant shifts; only the final partial byte needs a loop.
    let (groups, tail) = pixels.as_chunks_mut::<GROUP>();
    let full_bytes = groups.len();
    let mask = (1 << WIDTH) - 1;
    for (&byte, group) in packed.iter().zip(groups) {
        *group = std::array::from_fn(|index| {
            let shift = 8 - WIDTH * (index + 1);
            colors[usize::from((byte >> shift) & mask)]
        });
    }
    if !tail.is_empty() {
        let byte = packed[full_bytes];
        for (index, target) in tail.iter_mut().enumerate() {
            let shift = 8 - WIDTH * (index + 1);
            *target = colors[usize::from((byte >> shift) & mask)];
        }
    }
}

// Four-pixel groups from a 256-byte stack table. Small tiles and the
// existing repeated-row path retain the generic expansion.
#[inline(never)]
fn unpack_one_bit_nibbles(packed: &[u8], colors: &[u32; MAX_COLORS], pixels: &mut [u32]) {
    let table: [[u32; 4]; 16] =
        std::array::from_fn(|n| std::array::from_fn(|i| colors[(n >> (3 - i)) & 1]));
    let (groups, tail) = pixels.as_chunks_mut::<8>();
    let full = groups.len();
    for (&byte, group) in packed.iter().zip(groups) {
        group[..4].copy_from_slice(&table[usize::from(byte >> 4)]);
        group[4..].copy_from_slice(&table[usize::from(byte & 15)]);
    }
    if !tail.is_empty() {
        for (i, target) in tail.iter_mut().enumerate() {
            *target = colors[usize::from((packed[full] >> (7 - i)) & 1)];
        }
    }
}

/// Validate a prefix without allocating; returns its exact consumed length.
/// The caller validates the complete record before writing to the canvas.
pub(super) fn validate(mode: u8, data: &[u8], pixels: usize) -> Option<usize> {
    if !(1..=MAX_PIXELS).contains(&pixels) {
        return None;
    }
    match mode {
        PALETTE => {
            let count = usize::from(*data.first()?);
            if !(2..=MAX_COLORS).contains(&count) || count > pixels {
                return None;
            }
            let width = bits(count);
            let offset = 1 + count * 3;
            let len = offset + (pixels * width).div_ceil(8);
            let packed = data.get(offset..len)?;
            if !valid_indices(packed, count) {
                return None;
            }
            let unused = (8 - (pixels * width) % 8) % 8;
            if unused != 0 && (*packed.last()? & ((1u8 << unused) - 1)) != 0 {
                return None;
            }
            Some(len)
        }
        RUNS => {
            let count = usize::from(u16::from_be_bytes([*data.first()?, *data.get(1)?]));
            if !(1..=pixels).contains(&count) {
                return None;
            }
            let len = 2 + count * 4;
            let runs = data.get(2..len)?;
            let mut covered = 0;
            for run in runs.chunks_exact(4) {
                covered += usize::from(run[0]) + 1;
                if covered > pixels {
                    return None;
                }
            }
            (covered == pixels).then_some(len)
        }
        _ => None,
    }
}

/// Decode a previously validated payload into its bounded contiguous tile.
/// No caller may use this function before whole-record validation succeeds.
pub(super) fn decode(mode: u8, data: &[u8], pixels: &mut [u32]) {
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
                1 if pixels.len() >= 256 => unpack_one_bit_nibbles(packed, &colors, pixels),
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

// The caller has already validated the full record and tile geometry.
// Expand eligible non-repeating one-bit tiles directly into canvas rows.
#[inline(never)]
pub(super) fn try_decode_one_bit_rows(
    tile: Tile,
    data: &[u8],
    pixels: &mut [u32],
    stride: usize,
) -> bool {
    if tile.width != TILE_EDGE || tile.height < 8 || data[0] != 2 {
        return false;
    }
    let colors = [rgb32(&data[1..4]), rgb32(&data[4..7])];
    let table: [[u32; 4]; 16] =
        std::array::from_fn(|n| std::array::from_fn(|i| colors[(n >> (3 - i)) & 1]));
    for (row, packed) in pixels.chunks_mut(stride).zip(data[7..].chunks_exact(4)) {
        let (groups, _) = row[..TILE_EDGE].as_chunks_mut::<8>();
        for (&byte, group) in packed.iter().zip(groups) {
            group[..4].copy_from_slice(&table[usize::from(byte >> 4)]);
            group[4..].copy_from_slice(&table[usize::from(byte & 15)]);
        }
    }
    true
}

// Only reuse rows after proving that every packed row repeats one of the
// first two rows in order. Other palettes retain the contiguous decoder.
// The caller has already validated the entire record and tile geometry.
pub(super) fn try_decode_repeated_palette_rows(
    data: &[u8],
    pixels: &mut [u32],
    stride: usize,
) -> bool {
    let count = usize::from(data[0]);
    let width = bits(count);
    let offset = 1 + count * 3;
    let packed = &data[offset..];
    let bytes_per_row = TILE_EDGE * width / 8;
    // Do not probe very short tiles, where reuse cannot save much work.
    if packed.len() < 8 * bytes_per_row {
        return false;
    }
    let first = &packed[..bytes_per_row];
    let second = &packed[bytes_per_row..2 * bytes_per_row];
    if !packed
        .chunks_exact(bytes_per_row)
        .enumerate()
        .all(|(i, row)| row == if i.is_multiple_of(2) { first } else { second })
    {
        return false;
    }
    let mut colors = [0; MAX_COLORS];
    for (target, rgb) in colors[..count]
        .iter_mut()
        .zip(data[1..offset].chunks_exact(3))
    {
        *target = rgb32(rgb);
    }
    let mut rows = [[0u32; TILE_EDGE]; 2];
    for (packed_row, row) in [first, second].into_iter().zip(&mut rows) {
        match width {
            1 => unpack::<1, 8>(packed_row, &colors, row),
            2 => unpack::<2, 4>(packed_row, &colors, row),
            4 => unpack::<4, 2>(packed_row, &colors, row),
            _ => unreachable!("validated palette width"),
        }
    }
    for (i, target) in pixels.chunks_mut(stride).enumerate() {
        target[..TILE_EDGE].copy_from_slice(&rows[i % 2]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_padding_and_invalid_index_are_rejected() {
        // Three pixels and three colors: 2-bit indices 0, 1, 2, then zero pad.
        let mut data = [3, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0b0001_1000];
        assert_eq!(validate(PALETTE, &data, 3), Some(data.len()));
        data[10] |= 1;
        assert_eq!(validate(PALETTE, &data, 3), None);
        data[10] = 0b0011_1000;
        assert_eq!(validate(PALETTE, &data, 3), None);
    }

    #[test]
    fn byte_validation_matches_scalar_reference_for_every_palette_and_tail() {
        for count in 2..=MAX_COLORS {
            let width = bits(count);
            let per_byte = 8 / width;
            for tail in 1..=per_byte {
                for byte in 0..=u8::MAX {
                    let n = count.div_ceil(per_byte) * per_byte + tail;
                    let unused = (8 - (n * width) % 8) % 8;
                    let expected_padding = unused == 0 || byte & ((1 << unused) - 1) == 0;
                    let valid = (0..tail).all(|i| {
                        usize::from((byte >> (8 - width * (i + 1))) & ((1 << width) - 1)) < count
                    }) && expected_padding;
                    let mut data = vec![count as u8];
                    for i in 0..count {
                        data.extend_from_slice(&[i as u8, (i * 7) as u8, 19]);
                    }
                    data.resize(data.len() + (n * width).div_ceil(8), 0);
                    *data.last_mut().unwrap() = byte;
                    assert_eq!(
                        validate(PALETTE, &data, n),
                        valid.then_some(data.len()),
                        "count={count} tail={tail} byte={byte}"
                    );
                    if valid {
                        let mut output = vec![0; n];
                        decode(PALETTE, &data, &mut output);
                        assert!(output[..n - tail].iter().all(|&p| p == 19));
                        for (i, pixel) in output[n - tail..].iter().enumerate() {
                            let index =
                                u32::from((byte >> (8 - width * (i + 1))) & ((1 << width) - 1));
                            assert_eq!(*pixel, (index << 16) | ((index * 7) << 8) | 19);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn runs_must_cover_the_exact_tile() {
        let mut data = [0, 2, 255, 1, 2, 3, 0, 4, 5, 6];
        assert_eq!(validate(RUNS, &data, 257), Some(data.len()));
        assert_eq!(validate(RUNS, &data, 256), None);
        assert_eq!(validate(RUNS, &data, 258), None);
        data[1] = 3;
        assert_eq!(validate(RUNS, &data, 257), None);
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    #[test]
    fn early_run_budget_rejection_preserves_exact_best_encoding() {
        for rgb in [
            (0..MAX_PIXELS)
                .flat_map(|i| [(i * 31) as u8, (i / 256) as u8, 91])
                .collect::<Vec<_>>(),
            (0..MAX_PIXELS)
                .flat_map(|i| [(i % 16) as u8, 21, 29])
                .collect(),
            (0..MAX_PIXELS)
                .flat_map(|i| [(i / 128) as u8, 70, 80])
                .collect(),
        ] {
            let mut full = Vec::new();
            let mode = encode(&rgb, &mut full, MAX_PIXELS * 3).unwrap();
            for budget in [
                0,
                1,
                5,
                16,
                32,
                64,
                128,
                256,
                full.len().saturating_sub(1),
                full.len(),
                full.len() + 1,
            ] {
                let mut out = vec![99];
                let result = encode(&rgb, &mut out, budget);
                if budget < full.len() {
                    assert_eq!(result, None);
                    assert_eq!(out, [99]);
                } else {
                    assert_eq!(result, Some(mode));
                    assert_eq!(&out[1..], full.as_slice());
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "compact_encode_qualification.rs"]
mod encode_qualification;

#[cfg(test)]
#[path = "compact_varied_qualification.rs"]
mod varied_qualification;

#[cfg(test)]
#[path = "compact_one_bit_qualification.rs"]
pub(super) mod one_bit_qualification;
