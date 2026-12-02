//! Measure independent local RGB image encoding and reconstruction together.
//! This is an offline generated-image benchmark, not an application pipeline.
use super::super::decode_qualification::expand;
use super::*;

type LocalDecoder = fn(u8, &[u8], &mut [u32]);

fn reference(mode: u8, data: &[u8], output: &mut [u32]) {
    decode(mode, data, output);
}

fn measured_palette_alternative(mode: u8, data: &[u8], output: &mut [u32]) {
    if mode != PALETTE {
        reference(mode, data, output);
    } else {
        match data[0] {
            2 => reference(mode, data, output),
            3 | 4 => expand::<true>(data, output),
            _ => expand::<false>(data, output),
        }
    }
}

// Both variants validate before expanding each independently generated tile.
// Only the RAW path changes; compressed paths keep the same scratch copy.
fn reconstruct<const DIRECT_RAW: bool>(
    image: &LocalImage,
    output: &[TileResult],
    canvas: &mut [u32],
    method: LocalDecoder,
) {
    let mut scratch = [0u32; MAX_PIXELS];
    assert_eq!(canvas.len(), image.width * image.height);
    assert_eq!(output.len(), image.tiles.len());
    for (tile, (mode, data)) in image.tiles.iter().zip(output) {
        let mode = mode.unwrap();
        let target = &mut scratch[..tile.width * tile.height];
        if mode == RAW {
            assert_eq!(data.len(), target.len() * 3);
            if DIRECT_RAW {
                for (row, src) in data.chunks_exact(tile.width * 3).enumerate() {
                    let start = (tile.y + row) * image.width + tile.x;
                    let dst = &mut canvas[start..start + tile.width];
                    for (pixel, bytes) in dst.iter_mut().zip(src.chunks_exact(3)) {
                        *pixel = rgb32(bytes);
                    }
                }
                continue;
            }
            for (pixel, bytes) in target.iter_mut().zip(data.chunks_exact(3)) {
                *pixel = rgb32(bytes);
            }
        } else {
            assert_eq!(validate(mode, data, target.len()), Some(data.len()));
            method(mode, data, target);
        }
        for (row, source) in target.chunks_exact(tile.width).enumerate() {
            let start = (tile.y + row) * image.width + tile.x;
            canvas[start..start + tile.width].copy_from_slice(source);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Times {
    encode: u128,
    reconstruct: u128,
    pair: u128,
}

fn verify_image(
    image: &LocalImage,
    actual: &[TileResult],
    expected: &[TileResult],
    canvas: &[u32],
) {
    assert_eq!(actual, expected);
    assert_eq!(canvas, image.rgb);
}

pub(in super::super) fn compare_local_roundtrip(
    width: usize,
    height: usize,
    pattern: Pattern,
    encoders: [Encoder; 4],
    trials: usize,
) {
    compare_roundtrip(width, height, pattern, encoders, trials, false);
}

pub(in super::super) fn compare_incremental_local_roundtrip(
    width: usize,
    height: usize,
    pattern: Pattern,
    encoders: [Encoder; 4],
    trials: usize,
) {
    compare_roundtrip(width, height, pattern, encoders, trials, true);
}

type LocalReconstructor = fn(&LocalImage, &[TileResult], &mut [u32], LocalDecoder);

fn compare_roundtrip(
    width: usize,
    height: usize,
    pattern: Pattern,
    encoders: [Encoder; 4],
    trials: usize,
    incremental: bool,
) {
    let methods: [LocalDecoder; 4] = if incremental {
        [measured_palette_alternative; 4]
    } else {
        [
            reference,
            reference,
            reference,
            measured_palette_alternative,
        ]
    };
    let reconstructors: [LocalReconstructor; 4] = [
        reconstruct::<false>,
        reconstruct::<false>,
        reconstruct::<false>,
        if incremental {
            reconstruct::<true>
        } else {
            reconstruct::<false>
        },
    ];
    let label = match pattern {
        Pattern::Colors(n) => format!("Colors{n}"),
        Pattern::Mixed => "Mixed".to_owned(),
        Pattern::Late => "Late16".to_owned(),
        Pattern::Diverse => "Diverse".to_owned(),
    };
    let mut guarded = vec![0xA5A5_A5A5; width * height + 2];
    let mut fingerprint = 0xCBF2_9CE4_8422_2325u64;
    let mut checked_pixels = 0u64;
    let mut checked_bytes = 0u64;
    let mut capacities_sum = 0u64;
    for trial in 0..trials {
        let mut positions = [[0usize; 4]; 4];
        for image_index in 0..4 {
            let phase = 8192 + trial * 4 + image_index;
            let image = LocalImage::generated(width, height, pattern, phase);
            let mut expected = buffers(&image);
            encode_image(&image, &mut expected, encode);
            for (mode, data) in &expected {
                hash_bytes(&mut fingerprint, &[mode.unwrap()]);
                hash_bytes(&mut fingerprint, &(data.len() as u64).to_le_bytes());
                hash_bytes(&mut fingerprint, data);
            }
            let mut actual = buffers(&image);
            let capacities: Vec<_> = actual.iter().map(|(_, data)| data.capacity()).collect();
            capacities_sum += capacities.iter().map(|&n| n as u64).sum::<u64>();
            let mut times = [Times::default(); 4];
            for (position, counts) in positions.iter_mut().enumerate() {
                let arm = (position + trial + image_index) % 4;
                counts[arm] += 1;
                reset(&mut actual);
                guarded.fill(0xA5A5_A5A5);
                let encoder = black_box(encoders[arm]);
                let decoder = black_box(methods[arm]);
                let clock = Instant::now();
                encode_image(black_box(&image), black_box(&mut actual), encoder);
                let after_encode = clock.elapsed();
                black_box(reconstructors[arm])(
                    black_box(&image),
                    black_box(&actual),
                    black_box(&mut guarded[1..1 + width * height]),
                    decoder,
                );
                let total = clock.elapsed();
                times[arm] = Times {
                    encode: after_encode.as_nanos(),
                    reconstruct: (total - after_encode).as_nanos(),
                    pair: total.as_nanos(),
                };
                verify_image(&image, &actual, &expected, &guarded[1..1 + width * height]);
                assert_eq!(guarded[0], 0xA5A5_A5A5);
                assert_eq!(guarded[width * height + 1], 0xA5A5_A5A5);
                assert!(
                    actual
                        .iter()
                        .zip(&capacities)
                        .all(|((_, data), capacity)| data.capacity() == *capacity)
                );
                checked_pixels += (width * height) as u64;
                checked_bytes += actual
                    .iter()
                    .map(|(_, data)| data.len() as u64)
                    .sum::<u64>();
            }
            for (arm, measured) in times.iter().enumerate() {
                println!(
                    "COMPACT_LOCAL_ROUNDTRIP_SAMPLE width={width} height={height} pattern={label} trial={trial} image={image_index} arm={arm} encode_ns={} reconstruct_ns={} pair_ns={}",
                    measured.encode, measured.reconstruct, measured.pair
                );
            }
        }
        assert_eq!(positions, [[1; 4]; 4]);
    }
    assert_eq!(checked_pixels, (width * height * 16 * trials) as u64);
    println!(
        "COMPACT_LOCAL_ROUNDTRIP_CHECK width={width} height={height} pattern={label} trials={trials} bytes={checked_bytes} pixels={checked_pixels} output_capacity_sum={capacities_sum} fingerprint={fingerprint:016x} exact_bytes=true exact_pixels=true guards=true capacity_stable=true"
    );
}
