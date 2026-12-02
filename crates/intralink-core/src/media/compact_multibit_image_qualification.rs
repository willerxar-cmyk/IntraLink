//! Local generated image corpus. Independent tile payloads, not a frame
//! protocol, network, capture, or display benchmark.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Pattern {
    Colors(usize),
    Mixed,
    Late,
    Diverse,
}

impl Pattern {
    fn count(self, ordinal: usize) -> usize {
        match self {
            Self::Colors(count) => count,
            Self::Mixed => [2, 3, 4, 8, 16, 17][ordinal % 6],
            Self::Late => 16,
            Self::Diverse => [2, 3, 4, 8, 16, 17, 257][ordinal % 7],
        }
    }
}

struct ImageTile {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

struct LocalImage {
    width: usize,
    height: usize,
    rgb: Vec<u32>,
    tiles: Vec<ImageTile>,
}

impl LocalImage {
    fn generated(width: usize, height: usize, pattern: Pattern, phase: usize) -> Self {
        let mut rgb = vec![0; width * height];
        let mut tiles = Vec::with_capacity(width.div_ceil(32) * height.div_ceil(32));
        for y in (0..height).step_by(32) {
            for x in (0..width).step_by(32) {
                let w = (width - x).min(32);
                let h = (height - y).min(32);
                let ordinal = tiles.len();
                let count = pattern.count(ordinal);
                let mut packed = Vec::with_capacity(w * h * 3);
                for row in 0..h {
                    for column in 0..w {
                        let pixel = row * w + column;
                        let index = if matches!(pattern, Pattern::Late) {
                            if pixel >= (w * h).saturating_sub(14) {
                                2 + pixel - (w * h).saturating_sub(14)
                            } else {
                                varied(ordinal ^ phase, pixel) % 2
                            }
                        } else if matches!(pattern, Pattern::Diverse) && ordinal % 3 != 0 {
                            // Independently vary first-occurrence ordering.
                            varied(ordinal.wrapping_mul(131) ^ phase, pixel) % count
                        } else {
                            // Establish the requested distinct colors where
                            // the tile geometry has enough pixels.
                            if pixel < count {
                                pixel
                            } else {
                                varied(ordinal ^ phase, pixel) % count
                            }
                        };
                        let c = if matches!(pattern, Pattern::Diverse) && ordinal % 5 == 0 {
                            // Different channel layout, including colors
                            // that are only distinct in the combined key.
                            [
                                (index % 8) as u8,
                                (index / 8 % 8) as u8,
                                ((index / 64) as u8).wrapping_add(phase as u8),
                            ]
                        } else {
                            color(
                                ordinal
                                    .wrapping_mul(257)
                                    .wrapping_add(phase * 31)
                                    .wrapping_add(index),
                            )
                        };
                        packed.extend_from_slice(&c);
                        rgb[(y + row) * width + x + column] = rgb32(&c);
                    }
                }
                tiles.push(ImageTile {
                    x,
                    y,
                    width: w,
                    height: h,
                    rgb: packed,
                });
            }
        }
        assert_eq!(
            tiles.iter().map(|t| t.width * t.height).sum::<usize>(),
            width * height
        );
        Self {
            width,
            height,
            rgb,
            tiles,
        }
    }
}

type TileResult = (Option<u8>, Vec<u8>);

fn buffers(image: &LocalImage) -> Vec<TileResult> {
    image
        .tiles
        .iter()
        .map(|tile| (None, Vec::with_capacity(tile.rgb.len())))
        .collect()
}

fn encode_image(image: &LocalImage, output: &mut [TileResult], method: Encoder) {
    assert_eq!(output.len(), image.tiles.len());
    for (tile, (mode, data)) in image.tiles.iter().zip(output) {
        assert!(data.is_empty());
        *mode = method(black_box(&tile.rgb), data, tile.rgb.len());
        assert!(mode.is_some());
    }
}

fn reset(output: &mut [TileResult]) {
    for (mode, data) in output {
        *mode = None;
        data.clear();
    }
}

fn check_image(image: &LocalImage, output: &[TileResult], canvas: &mut [u32]) {
    let mut scratch = [0u32; MAX_PIXELS];
    assert_eq!(canvas.len(), image.width * image.height);
    canvas.fill(0xA5A5_A5A5);
    for (tile, (mode, data)) in image.tiles.iter().zip(output) {
        let mode = mode.unwrap();
        let target = &mut scratch[..tile.width * tile.height];
        if mode == RAW {
            assert_eq!(data, &tile.rgb);
            for (pixel, bytes) in target.iter_mut().zip(data.chunks_exact(3)) {
                *pixel = rgb32(bytes);
            }
        } else {
            assert_eq!(validate(mode, data, target.len()), Some(data.len()));
            decode(mode, data, target);
        }
        for (row, source) in target.chunks_exact(tile.width).enumerate() {
            let start = (tile.y + row) * image.width + tile.x;
            canvas[start..start + tile.width].copy_from_slice(source);
        }
    }
    assert_eq!(canvas, image.rgb);
}

const METHODS: [Encoder; 4] = [current, current, scratch, direct];

#[test]
fn multibit_generated_images_preserve_reference_bytes_and_raster() {
    for (width, height) in [(1, 1), (31, 33), (97, 79), (960, 540), (1920, 1080)] {
        for pattern in [
            Pattern::Colors(3),
            Pattern::Colors(16),
            Pattern::Mixed,
            Pattern::Late,
        ] {
            let image = LocalImage::generated(width, height, pattern, 71);
            let mut expected = buffers(&image);
            encode_image(&image, &mut expected, encode);
            let mut actual = buffers(&image);
            let mut canvas = vec![0; width * height];
            for method in METHODS {
                reset(&mut actual);
                encode_image(&image, &mut actual, method);
                assert_eq!(actual, expected);
                check_image(&image, &actual, &mut canvas);
            }
        }
    }
}

fn image_matrix(width: usize, height: usize, pattern: Pattern) {
    image_matrix_with_methods(width, height, pattern, METHODS, "");
}

// Deterministic non-cryptographic evidence over the ordered reference
// records. Hashing is outside every measured interval.
fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01B3);
    }
}

pub(super) fn image_matrix_with_methods(
    width: usize,
    height: usize,
    pattern: Pattern,
    methods: [Encoder; 4],
    suite: &str,
) {
    const FRAMES: usize = 4;
    const TRIALS: usize = 4;
    let mut samples: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(TRIALS));
    let mut payload_bytes = 0usize;
    let mut checked_pixels = 0usize;
    let mut fingerprint = 0xCBF2_9CE4_8422_2325u64;
    let mut canvas = vec![0; width * height];
    for trial in 0..TRIALS {
        let mut elapsed = [Duration::ZERO; 4];
        let mut position_counts = [[0usize; 4]; 4];
        for frame in 0..FRAMES {
            let image = LocalImage::generated(width, height, pattern, trial * FRAMES + frame);
            let mut expected = buffers(&image);
            encode_image(&image, &mut expected, encode);
            for (mode, payload) in &expected {
                hash_bytes(&mut fingerprint, &[mode.unwrap()]);
                hash_bytes(&mut fingerprint, &(payload.len() as u64).to_le_bytes());
                hash_bytes(&mut fingerprint, payload);
            }
            let mut actual = buffers(&image);
            // Shared output allocation for all methods. Generation, clearing,
            // reference encoding and exact reconstruction are outside timing.
            let capacities: Vec<_> = actual.iter().map(|(_, v)| v.capacity()).collect();
            for (position, counts) in position_counts.iter_mut().enumerate() {
                let arm = (position + trial + frame) % 4;
                counts[arm] += 1;
                reset(&mut actual);
                let method = black_box(methods[arm]);
                let start = Instant::now();
                encode_image(black_box(&image), black_box(&mut actual), method);
                elapsed[arm] += start.elapsed();
                assert_eq!(actual, expected);
                check_image(&image, &actual, &mut canvas);
                assert!(
                    actual
                        .iter()
                        .zip(&capacities)
                        .all(|((_, v), cap)| v.capacity() == *cap)
                );
                payload_bytes += actual.iter().map(|(_, v)| v.len()).sum::<usize>();
                checked_pixels += width * height;
            }
        }
        assert_eq!(position_counts, [[1; 4]; 4]);
        for (times, total) in samples.iter_mut().zip(elapsed) {
            times.push(total.as_secs_f64() * 1000.0);
        }
    }
    let label = match pattern {
        Pattern::Colors(n) => format!("Colors{n}"),
        Pattern::Mixed => "Mixed".to_owned(),
        Pattern::Late => "Late16".to_owned(),
        Pattern::Diverse => "Diverse".to_owned(),
    };
    let prefix = if suite.is_empty() {
        String::new()
    } else {
        format!("suite={suite} ")
    };
    for (arm, times) in samples.iter_mut().enumerate() {
        println!(
            "COMPACT_MULTIBIT_IMAGE_TRIALS {prefix}width={width} height={height} pattern={label} arm={arm} ms={times:?}"
        );
        times.sort_by(f64::total_cmp);
        println!(
            "COMPACT_MULTIBIT_IMAGE {prefix}width={width} height={height} pattern={label} arm={arm} frames_per_trial={FRAMES} median_ms={:.3} max_trial_ms={:.3}",
            (times[1] + times[2]) / 2.0,
            times[3]
        );
    }
    println!(
        "COMPACT_MULTIBIT_IMAGE_CHECK {prefix}width={width} height={height} pattern={label} bytes={payload_bytes} pixels={checked_pixels} exact_bytes=true exact_pixels=true"
    );
    if !suite.is_empty() {
        println!(
            "COMPACT_COMBINED_IMAGE_ID suite={suite} width={width} height={height} pattern={label} fingerprint={fingerprint:016x}"
        );
    }
}

#[test]
#[ignore = "explicit local generated image tile-encoder qualification"]
fn compact_multibit_generated_image_matrix() {
    for count in [2, 3, 4, 5, 8, 9, 16, 17] {
        image_matrix(960, 540, Pattern::Colors(count));
    }
    for (width, height, pattern) in [
        (97, 79, Pattern::Colors(4)),
        (960, 540, Pattern::Late),
        (960, 540, Pattern::Mixed),
        (1920, 1080, Pattern::Colors(2)),
        (1920, 1080, Pattern::Colors(3)),
        (1920, 1080, Pattern::Colors(16)),
        (1920, 1080, Pattern::Mixed),
    ] {
        image_matrix(width, height, pattern);
    }
}

#[path = "compact_local_roundtrip_qualification.rs"]
mod local_roundtrip;

pub(super) use local_roundtrip::{compare_incremental_local_roundtrip, compare_local_roundtrip};
