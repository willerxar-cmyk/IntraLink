//! Shared bounded software decoder for desktop viewers and acceptance tests.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, Limits, codecs::jpeg::JpegDecoder};
use intralink_core::{
    adaptive::{ViewProtocol, config_at_height, is_keyframe},
    desktop::{MAX_FRAME_BYTES, VideoConfig},
    media::{self, JPEG_TAG, LOSSLESS_KEYFRAME_TAG, TILE_TAG},
};
use std::io::Cursor;

#[cfg(feature = "jpeg-parallel")]
#[path = "decoder_restart.rs"]
pub(super) mod restart;
#[cfg(feature = "jpeg-parallel")]
#[path = "jpeg_worker_budget.rs"]
pub(crate) mod worker_budget;

// The measured 540p path can be slower with extra workers. Keep the
// thumbnail/low-resource tier serial; benchmark mode can compare both.
#[cfg(feature = "jpeg-parallel")]
fn parallel_tier(config: VideoConfig) -> bool {
    config.height() >= 720
}

fn bounded_jpeg(data: &[u8], width: u32, height: u32) -> Result<JpegDecoder<Cursor<&[u8]>>> {
    ensure!(
        !data.is_empty() && data.len() <= MAX_FRAME_BYTES,
        "Invalid JPEG frame size"
    );
    let mut decoder = JpegDecoder::new(Cursor::new(data))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(32 * 1024 * 1024);
    decoder.set_limits(limits)?;
    ensure!(
        decoder.dimensions() == (width, height),
        "Unexpected frame dimensions"
    );
    Ok(decoder)
}

#[cfg(feature = "jpeg-parallel")]
fn decode_jpeg_rgb(data: &[u8], width: u32, height: u32, output: &mut [u8]) -> Result<()> {
    let decoder = bounded_jpeg(data, width, height)?;
    ensure!(
        decoder.color_type() == ColorType::Rgb8
            && decoder.total_bytes() == output.len() as u64
            && output.len() <= 32 * 1024 * 1024,
        "Invalid RGB restart strip allocation"
    );
    decoder.read_image(output)?;
    Ok(())
}

/// Local, per-frame stage timings. No content, identity or remote clock.
#[derive(Default, Debug, Clone, Copy)]
pub(super) struct JpegTiming {
    pub header_us: u64,
    #[cfg(any(feature = "jpeg-parallel", all(test, feature = "resource-monitor")))]
    pub inspect_us: u64,
    #[cfg(any(feature = "jpeg-parallel", all(test, feature = "resource-monitor")))]
    pub reconstruct_us: u64,
    pub scratch_us: u64,
    pub decode_us: u64,
    pub pack_us: u64,
    pub split: bool,
}

fn micros_since(start: std::time::Instant) -> u64 {
    start.elapsed().as_micros().min(u64::MAX as u128) as u64
}

/// Reuse the presentation allocation across frames; never decode repeat records.
pub(super) fn decode_jpeg(
    config: VideoConfig,
    data: &[u8],
    pixels: &mut Vec<u32>,
    scratch: &mut Vec<u8>,
    #[cfg(feature = "jpeg-parallel")] restart: Option<&mut restart::RestartDecoder>,
) -> Result<bool> {
    decode_jpeg_inner(
        config,
        data,
        pixels,
        scratch,
        #[cfg(feature = "jpeg-parallel")]
        restart,
        None,
    )
}

fn decode_jpeg_inner(
    config: VideoConfig,
    data: &[u8],
    pixels: &mut Vec<u32>,
    scratch: &mut Vec<u8>,
    #[cfg(feature = "jpeg-parallel")] restart: Option<&mut restart::RestartDecoder>,
    mut timing: Option<&mut JpegTiming>,
) -> Result<bool> {
    ensure!(
        !data.is_empty() && data.len() <= MAX_FRAME_BYTES,
        "Invalid JPEG frame size"
    );
    // The narrow restart-row plan validates the complete envelope, exact
    // approved geometry, tables, ordered markers and strip extents. Each
    // reconstructed strip goes through the same bounded image decoder.
    // Avoid copying/parsing the whole compressed image before those checks.
    #[cfg(feature = "jpeg-parallel")]
    let split = match restart {
        Some(restart) => restart.decode_profiled(config, data, scratch, timing.as_deref_mut())?,
        None => false,
    };
    #[cfg(not(feature = "jpeg-parallel"))]
    let split = false;
    let count = (config.width() * config.height()) as usize;
    let channels = if split {
        ensure!(
            scratch.len() == count * 3,
            "Invalid decoded restart canvas extent"
        );
        3
    } else {
        // Unsupported JPEG representations or exhausted local worker budget
        // still use the original full-image validation and decode path.
        let start = timing.as_ref().map(|_| std::time::Instant::now());
        let decoder = bounded_jpeg(data, config.width(), config.height())?;
        let channels = match decoder.color_type() {
            ColorType::L8 => 1,
            ColorType::La8 => 2,
            ColorType::Rgb8 => 3,
            ColorType::Rgba8 => 4,
            _ => anyhow::bail!("Unsupported JPEG output format"),
        };
        let length = count * channels;
        ensure!(
            decoder.total_bytes() == length as u64 && length <= 32 * 1024 * 1024,
            "Invalid decoded JPEG allocation"
        );
        if let (Some(t), Some(start)) = (timing.as_deref_mut(), start) {
            t.header_us = micros_since(start);
        }
        let start = timing.as_ref().map(|_| std::time::Instant::now());
        scratch.resize(length, 0);
        if let (Some(t), Some(start)) = (timing.as_deref_mut(), start) {
            t.scratch_us = micros_since(start);
        }
        let start = timing.as_ref().map(|_| std::time::Instant::now());
        decoder.read_image(scratch)?;
        if let (Some(t), Some(start)) = (timing.as_deref_mut(), start) {
            t.decode_us = micros_since(start);
        }
        channels
    };
    let start = timing.as_ref().map(|_| std::time::Instant::now());
    // Publish only after every strip or the full image decoded successfully.
    // Keep the existing reused-canvas packing path; benchmarks showed that
    // replacing it wholesale with extend() regressed steady-state RGB.
    pack_pixels(scratch, channels, pixels);
    if let (Some(t), Some(start)) = (timing, start) {
        t.pack_us = micros_since(start);
        t.split = split;
    }
    Ok(split)
}

fn pack_pixels(scratch: &[u8], channels: usize, pixels: &mut Vec<u32>) {
    pixels.resize(scratch.len() / channels, 0);
    if channels <= 2 {
        for (source, target) in scratch.chunks_exact(channels).zip(pixels.iter_mut()) {
            *target = u32::from(source[0]) * 0x010101;
        }
    } else {
        for (source, target) in scratch.chunks_exact(channels).zip(pixels.iter_mut()) {
            *target =
                (u32::from(source[0]) << 16) | (u32::from(source[1]) << 8) | u32::from(source[2]);
        }
    }
}

/// Stateful decode: no encoded update may be skipped. A malformed update or
/// a delta before the first keyframe terminates the session.
#[derive(Default)]
pub struct Decoder {
    config: Option<VideoConfig>,
    jpeg_scratch: Vec<u8>,
    #[cfg(feature = "jpeg-parallel")]
    restart: restart::RestartDecoder,
}

impl Decoder {
    pub fn decode_into(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        pixels: &mut Vec<u32>,
    ) -> Result<()> {
        self.decode_into_protocol(config, data, pixels, ViewProtocol::Fixed)
    }

    pub(super) fn can_apply_tiles(&self, config: VideoConfig) -> bool {
        self.config == Some(config) && config.mode().supports_tiles()
    }

    pub fn decode_into_protocol(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        pixels: &mut Vec<u32>,
        protocol: ViewProtocol,
    ) -> Result<()> {
        self.decode_inner(config, data, pixels, protocol, None)
    }

    #[cfg(all(test, feature = "resource-monitor"))]
    pub(super) fn decode_into_profiled(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        pixels: &mut Vec<u32>,
        protocol: ViewProtocol,
    ) -> Result<JpegTiming> {
        let mut timing = JpegTiming::default();
        self.decode_inner(config, data, pixels, protocol, Some(&mut timing))?;
        Ok(timing)
    }

    fn decode_inner(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        pixels: &mut Vec<u32>,
        protocol: ViewProtocol,
        timing: Option<&mut JpegTiming>,
    ) -> Result<()> {
        ensure!(
            !data.is_empty() && data.len() <= MAX_FRAME_BYTES,
            "Invalid media record size"
        );
        if let Some(previous) = self.config
            && previous != config
        {
            let ceiling = if config.height() >= previous.height() {
                config
            } else {
                previous
            };
            ensure!(
                protocol.is_adaptive()
                    && config_at_height(ceiling, previous.height() as u16) == Some(previous)
                    && config_at_height(ceiling, config.height() as u16) == Some(config)
                    && is_keyframe(config.mode(), data),
                "Media configuration changed without an adaptive keyframe"
            );
        }
        match data[0] {
            JPEG_TAG => {
                #[cfg(feature = "jpeg-parallel")]
                let restart = parallel_tier(config).then_some(&mut self.restart);
                if let Some(timing) = timing {
                    decode_jpeg_inner(
                        config,
                        &data[1..],
                        pixels,
                        &mut self.jpeg_scratch,
                        #[cfg(feature = "jpeg-parallel")]
                        restart,
                        Some(timing),
                    )?;
                } else {
                    decode_jpeg(
                        config,
                        &data[1..],
                        pixels,
                        &mut self.jpeg_scratch,
                        #[cfg(feature = "jpeg-parallel")]
                        restart,
                    )?;
                }
            }
            LOSSLESS_KEYFRAME_TAG => media::apply_keyframe(config, data, pixels)
                .map_err(|err| anyhow::anyhow!("Invalid lossless keyframe: {err:?}"))?,
            TILE_TAG => {
                ensure!(
                    self.can_apply_tiles(config),
                    "Unnegotiated tile update or missing keyframe"
                );
                media::apply_delta(config, data, pixels)
                    .map_err(|err| anyhow::anyhow!("Invalid tile update: {err:?}"))?;
            }
            _ => anyhow::bail!("Unknown media record type"),
        }
        self.config = Some(config);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, ImageReader};

    #[cfg(feature = "jpeg-parallel")]
    #[test]
    fn thumbnail_tier_avoids_extra_decode_workers() {
        for height in [540, 720, 1080] {
            let config = VideoConfig::new(height, 60, 75, 30).unwrap();
            assert_eq!(parallel_tier(config), height != 540);
        }
    }

    #[test]
    fn reused_jpeg_canvas_matches_reference_and_failure_is_atomic() -> Result<()> {
        let config = VideoConfig::new(540, 60, 75, 15).unwrap();
        let (w, h) = (config.width() as u16, config.height() as u16);
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        for color in [jpeg_encoder::ColorType::Rgb, jpeg_encoder::ColorType::Luma] {
            let channels = if color == jpeg_encoder::ColorType::Rgb {
                3
            } else {
                1
            };
            let source: Vec<u8> = (0..usize::from(w) * usize::from(h) * channels)
                .map(|i| (i * 7 + i / 97) as u8)
                .collect();
            let mut payload = vec![JPEG_TAG];
            jpeg_encoder::Encoder::new(&mut payload, 75).encode(&source, w, h, color)?;
            let reference = ImageReader::with_format(Cursor::new(&payload[1..]), ImageFormat::Jpeg)
                .decode()?
                .into_rgb8();
            decoder.decode_into(config, &payload, &mut pixels)?;
            for (rgb, &pixel) in reference.as_raw().chunks_exact(3).zip(&pixels) {
                assert_eq!(
                    pixel,
                    (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2])
                );
            }
            let address = decoder.jpeg_scratch.as_ptr();
            decoder.decode_into(config, &payload, &mut pixels)?;
            assert_eq!(decoder.jpeg_scratch.as_ptr(), address);
            let before = pixels.clone();
            assert!(
                decoder
                    .decode_into(config, &[JPEG_TAG, 0xff, 0xd8], &mut pixels)
                    .is_err()
            );
            assert_eq!(pixels, before);
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "jpeg-parallel"))]
#[path = "decoder_preflight_tests.rs"]
mod preflight_tests;
