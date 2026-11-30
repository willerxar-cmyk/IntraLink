//! Exact old/new preflight comparison on the real checked restart JPEG path.
use super::*;
use crate::desktop::{host_calibration, jpeg_parallel::JpegWorkspace};
use image::DynamicImage;
use intralink_core::media::JPEG_TAG;
use std::time::Instant;

fn fixture(config: VideoConfig, dense: bool) -> Result<Vec<u8>> {
    let (width, height) = (config.width(), config.height());
    let rgb = if dense {
        DynamicImage::ImageRgba8(host_calibration::dense_fixture((width, height))?)
            .into_rgb8()
            .into_raw()
    } else {
        let mut pixels = vec![0; (width * height) as usize];
        crate::desktop::visual_fixture::draw(&mut pixels, width as usize, height as usize, 0);
        pixels
            .into_iter()
            .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8])
            .collect()
    };
    let mut output = Vec::new();
    JpegWorkspace::with_workers(4).encode(config, config.quality(), &rgb, &mut output)?;
    assert_eq!(output[0], JPEG_TAG);
    Ok(output)
}

// Exact old ordering for the narrow RGB restart fixture: full image header
// validation/copy, scratch resize, checked split or bounded full decode.
fn baseline(
    config: VideoConfig,
    data: &[u8],
    pixels: &mut Vec<u32>,
    scratch: &mut Vec<u8>,
    restart: &mut restart::RestartDecoder,
) -> Result<(bool, u64)> {
    let started = Instant::now();
    let decoder = bounded_jpeg(data, config.width(), config.height())?;
    ensure!(
        decoder.color_type() == ColorType::Rgb8,
        "Expected generated RGB JPEG"
    );
    let length = (config.width() * config.height() * 3) as usize;
    ensure!(
        decoder.total_bytes() == length as u64 && length <= 32 * 1024 * 1024,
        "Invalid decoded JPEG allocation"
    );
    let preflight_us = micros_since(started);
    scratch.resize(length, 0);
    let split = restart.decode(config, data, scratch)?;
    if !split {
        decoder.read_image(scratch)?;
    }
    pack_pixels(scratch, 3, pixels);
    Ok((split, preflight_us))
}

#[test]
fn narrow_restart_preflight_exact_pixels_and_fault_atomicity() -> Result<()> {
    let config = VideoConfig::new(1080, 60, 75, 30).unwrap();
    let payload = fixture(config, true)?;
    let data = &payload[1..];
    let mut serial = Vec::new();
    decode_jpeg(config, data, &mut serial, &mut Vec::new(), None)?;
    let mut prior = Vec::new();
    let mut scratch = Vec::new();
    let mut restart = restart::RestartDecoder::default();
    let (old_split, _) = baseline(config, data, &mut prior, &mut scratch, &mut restart)?;
    assert_eq!(prior, serial);
    let mut timing = JpegTiming::default();
    let split = decode_jpeg_inner(
        config,
        data,
        &mut prior,
        &mut scratch,
        Some(&mut restart),
        Some(&mut timing),
    )?;
    assert_eq!(prior, serial);
    assert_eq!(timing.split, split);
    if old_split && split {
        assert_eq!(timing.header_us, 0);
    }
    let before = prior.clone();
    let marker = data
        .windows(2)
        .position(|p| p == [0xff, 0xd0])
        .expect("Generated restart marker");
    let mut malformed = data.to_vec();
    malformed[marker + 1] = 0xd1;
    assert!(
        decode_jpeg(
            config,
            &malformed,
            &mut prior,
            &mut scratch,
            Some(&mut restart)
        )
        .is_err()
    );
    assert_eq!(prior, before);
    assert!(
        decode_jpeg(
            config,
            &data[..data.len() - 1],
            &mut prior,
            &mut scratch,
            Some(&mut restart)
        )
        .is_err()
    );
    assert_eq!(prior, before);
    let sof = data.windows(2).position(|p| p == [0xff, 0xc0]).unwrap();
    malformed.copy_from_slice(data);
    malformed[sof + 5] ^= 1;
    assert!(
        decode_jpeg(
            config,
            &malformed,
            &mut prior,
            &mut scratch,
            Some(&mut restart)
        )
        .is_err()
    );
    assert_eq!(prior, before);
    Ok(())
}

#[test]
#[ignore = "explicit isolated generated 1080p real JPEG decode preflight comparison in Release"]
fn restart_preflight_comparison() -> Result<()> {
    const RUN: usize = 60;
    let config = VideoConfig::new(1080, 60, 75, 30).unwrap();
    for dense in [false, true] {
        let payload = fixture(config, dense)?;
        let data = &payload[1..];
        let mut expected = Vec::new();
        decode_jpeg(config, data, &mut expected, &mut Vec::new(), None)?;
        for (trial, optimized) in [false, true, true, false, false, true]
            .into_iter()
            .enumerate()
        {
            let mut pixels = Vec::new();
            let mut scratch = Vec::new();
            let mut restart = restart::RestartDecoder::default();
            let mut samples = Vec::with_capacity(RUN);
            let mut preflight = Vec::with_capacity(RUN);
            for _ in 0..RUN {
                let start = Instant::now();
                let (split, header) = if optimized {
                    let mut timing = JpegTiming::default();
                    let split = decode_jpeg_inner(
                        config,
                        data,
                        &mut pixels,
                        &mut scratch,
                        Some(&mut restart),
                        Some(&mut timing),
                    )?;
                    (split, timing.header_us)
                } else {
                    baseline(config, data, &mut pixels, &mut scratch, &mut restart)?
                };
                samples.push(micros_since(start));
                preflight.push(header);
                ensure!(split, "Isolated restart worker budget unavailable");
                ensure!(
                    pixels == expected,
                    "Preflight comparison decoded pixels differ"
                );
            }
            samples.sort_unstable();
            preflight.sort_unstable();
            println!(
                "RESTART_PREFLIGHT_COMPARE workload={} optimized={optimized} trial={} records={RUN} bytes={} p50_us={} p95_us={} full_header_p50_us={} pixels_exact=true",
                if dense { "dense" } else { "visual" },
                trial + 1,
                payload.len(),
                samples[RUN / 2 - 1],
                samples[(RUN * 95).div_ceil(100) - 1],
                preflight[RUN / 2 - 1]
            );
        }
    }
    Ok(())
}
