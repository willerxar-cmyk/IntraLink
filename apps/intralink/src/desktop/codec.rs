//! Reusable RGB canvases, JPEG or lossless keyframes and ordered Rust tile updates.
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) use super::decoder::Decoder;
use anyhow::{Context, Result, ensure};
use image::RgbaImage;
use intralink_core::{
    adaptive::config_at_height,
    desktop::{MAX_FRAME_BYTES, VideoConfig},
    media::{self, Delta},
};
#[cfg(test)]
use intralink_core::{
    adaptive::{ViewProtocol, is_keyframe},
    media::{JPEG_TAG, LOSSLESS_KEYFRAME_TAG, TILE_TAG},
};
use intralink_transport::desktop::Capture;

pub const MAX_SOURCE_PIXELS: u64 = 33_177_600;
// Bound the extra work and wire size of a lossless keyframe attempt. This
// policy favors exact desktop UI content, not necessarily the smallest JPEG.
const LOSSLESS_ATTEMPT_BUDGET: usize = 128 * 1024;
const MIN_DELTA_BUDGET: usize = 32 * 1024;

pub fn validate_source_size(width: u32, height: u32) -> Result<()> {
    ensure!(
        width > 0 && height > 0 && u64::from(width) * u64::from(height) <= MAX_SOURCE_PIXELS,
        "Unsupported source dimensions"
    );
    Ok(())
}

/// Keep two bounded output-size canvases rather than a second native screenshot.
pub struct Encoder {
    config: VideoConfig,
    jpeg_quality: u8,
    resizer: super::resize::CanvasResizer,
    jpeg: super::jpeg_parallel::JpegWorkspace,
    motion: Option<intralink_core::portable_motion::MotionPolicy>,
    scratch: Arc<Vec<u8>>,
    previous: Arc<Vec<u8>>,
    has_previous: bool,
    lossy_base: bool,
    lossy_recovery_tried: bool,
    last_keyframe_size: usize,
    deltas_since_keyframe: u16,
}

#[derive(Debug, Default)]
pub(super) struct EncodeStages {
    pub(super) resize: Duration,
    pub(super) tiles: Duration,
    pub(super) jpeg: Duration,
}

impl Encoder {
    pub fn new(config: VideoConfig) -> Self {
        let size = (config.width() * config.height() * 3) as usize;
        Self {
            config,
            jpeg_quality: config.quality(),
            resizer: super::resize::CanvasResizer::default(),
            jpeg: super::jpeg_parallel::JpegWorkspace::default(),
            motion: None,
            scratch: Arc::new(vec![0; size]),
            previous: Arc::new(vec![0; size]),
            has_previous: false,
            lossy_base: false,
            lossy_recovery_tried: false,
            last_keyframe_size: 0,
            deltas_since_keyframe: 0,
        }
    }

    /// Enable soft payload-aware dense-motion adaptation (~24 Mbps target) with
    /// automatic lossless Compact base recovery once sparse UI activity resumes.
    pub fn with_motion_policy(mut self, enabled: bool) -> Self {
        self.motion =
            enabled.then(|| intralink_core::portable_motion::MotionPolicy::new(self.config));
        self
    }

    /// JPEG quality may change without altering the negotiated canvas or tile state.
    pub fn set_jpeg_quality(&mut self, quality: u8) -> Result<()> {
        ensure!(
            (intralink_core::quality::MIN_JPEG_QUALITY..=self.config.quality()).contains(&quality),
            "JPEG quality outside the locally approved range"
        );
        self.jpeg_quality = quality;
        Ok(())
    }

    /// A resolution transition invalidates the previous tile base. Reuse the
    /// bounded canvases; the next changed capture must be a complete keyframe.
    pub fn reconfigure(&mut self, config: VideoConfig) -> Result<()> {
        let ceiling = if config.height() >= self.config.height() {
            config
        } else {
            self.config
        };
        ensure!(
            config_at_height(ceiling, self.config.height() as u16) == Some(self.config)
                && config_at_height(ceiling, config.height() as u16) == Some(config),
            "Only the approved canvas geometry may change"
        );
        if self.config != config {
            let size = (config.width() * config.height() * 3) as usize;
            let scratch =
                Arc::get_mut(&mut self.scratch).context("Encoder scratch still shared")?;
            let previous =
                Arc::get_mut(&mut self.previous).context("Encoder previous canvas still shared")?;
            scratch.resize(size, 0);
            previous.resize(size, 0);
            self.config = config;
            if self.motion.is_some() {
                self.motion = Some(intralink_core::portable_motion::MotionPolicy::new(config));
            }
            self.has_previous = false;
            self.lossy_base = false;
            self.lossy_recovery_tried = false;
            self.last_keyframe_size = 0;
            self.deltas_since_keyframe = 0;
        }
        Ok(())
    }

    pub fn encode(&mut self, frame: &RgbaImage, jpeg: Vec<u8>) -> Result<Capture> {
        self.encode_inner(frame, jpeg, None)
    }

    /// Local diagnostic only. Production encoding does not sample the clock.
    pub(super) fn encode_profiled(
        &mut self,
        frame: &RgbaImage,
        jpeg: Vec<u8>,
    ) -> Result<(Capture, EncodeStages)> {
        let mut stages = EncodeStages::default();
        let capture = self.encode_inner(frame, jpeg, Some(&mut stages))?;
        Ok((capture, stages))
    }

    pub(super) fn jpeg_workers(&self) -> usize {
        self.jpeg.count()
    }

    fn encode_inner(
        &mut self,
        frame: &RgbaImage,
        mut jpeg: Vec<u8>,
        mut stages: Option<&mut EncodeStages>,
    ) -> Result<Capture> {
        let resize_start = stages.as_ref().map(|_| Instant::now());
        validate_source_size(frame.width(), frame.height())?;
        let (width, height) = (self.config.width(), self.config.height());
        let scratch = Arc::get_mut(&mut self.scratch).context("Encoder scratch still shared")?;
        self.resizer.fill_rgb(frame, scratch, (width, height))?;
        if let (Some(stages), Some(start)) = (stages.as_deref_mut(), resize_start) {
            stages.resize = start.elapsed();
        }
        let tile_start = stages.as_ref().map(|_| Instant::now());
        jpeg.clear();
        if self.has_previous && self.scratch == self.previous {
            if let (Some(stages), Some(start)) = (stages.as_deref_mut(), tile_start) {
                stages.tiles = start.elapsed();
            }
            return Ok(Capture::Repeat(jpeg));
        }
        let dense = self.has_previous
            && self.motion.is_some()
            && intralink_core::portable_motion::MotionPolicy::dense(
                &self.previous,
                &self.scratch,
                width as usize,
                height as usize,
            );
        if self.motion.is_some()
            && self.lossy_base
            && !self.lossy_recovery_tried
            && !dense
            && self.config.mode().supports_compact()
        {
            self.lossy_recovery_tried = true;
            if media::encode_keyframe(
                self.config,
                &self.scratch,
                &mut jpeg,
                LOSSLESS_ATTEMPT_BUDGET,
            )
            .map_err(|err| anyhow::anyhow!("Lossless keyframe encoder failed: {err:?}"))?
            {
                if let (Some(stages), Some(start)) = (stages.as_deref_mut(), tile_start) {
                    stages.tiles = start.elapsed();
                }
                ensure!(
                    jpeg.len() > 1 && jpeg.len() <= MAX_FRAME_BYTES,
                    "Encoded frame exceeds wire limit; select lower quality or resolution"
                );
                self.last_keyframe_size = jpeg.len();
                self.deltas_since_keyframe = 0;
                self.lossy_base = false;
                if let Some(policy) = &mut self.motion {
                    policy.committed(false, jpeg.len(), false);
                }
                std::mem::swap(&mut self.scratch, &mut self.previous);
                self.has_previous = true;
                return Ok(Capture::Frame(jpeg));
            }
            jpeg.clear();
        }
        let prefer_jpeg = self
            .motion
            .as_ref()
            .is_some_and(|policy| policy.prefer_jpeg(dense));
        // Hybrid is explicitly selected by both peers. Refresh after a bounded
        // number of changed records; static screens still use repeat records.
        let mut exact_possible = !dense;
        let delta = if !prefer_jpeg
            && self.config.mode().supports_tiles()
            && self.has_previous
            && self.deltas_since_keyframe < 120
        {
            let raw_budget = self
                .last_keyframe_size
                .clamp(MIN_DELTA_BUDGET, media::MAX_DELTA_BYTES);
            let budget = self
                .motion
                .as_ref()
                .map_or(raw_budget, |policy| policy.delta_budget(raw_budget, dense));
            let delta = media::encode_delta(
                self.config,
                &self.previous,
                &self.scratch,
                &mut jpeg,
                budget,
            )
            .map_err(|err| anyhow::anyhow!("Tile encoder failed: {err:?}"))?;
            // A complete Compact keyframe contains every changed tile plus
            // the unchanged tiles, with the same per-tile representation.
            // If that subset already exceeds the keyframe budget, a second
            // lossless attempt is provably impossible.
            exact_possible =
                !dense && (delta != Delta::KeyframeRequired || budget < LOSSLESS_ATTEMPT_BUDGET);
            delta
        } else {
            Delta::KeyframeRequired
        };
        match delta {
            Delta::Unchanged => {
                if let (Some(stages), Some(start)) = (stages.as_deref_mut(), tile_start) {
                    stages.tiles = start.elapsed();
                }
                return Ok(Capture::Repeat(jpeg));
            }
            Delta::Encoded => {
                if let (Some(stages), Some(start)) = (stages.as_deref_mut(), tile_start) {
                    stages.tiles = start.elapsed();
                }
                self.deltas_since_keyframe += 1;
                if let Some(policy) = &mut self.motion {
                    policy.committed(false, jpeg.len(), dense);
                }
            }
            Delta::KeyframeRequired => {
                let exact = exact_possible
                    && self.config.mode().supports_compact()
                    && media::encode_keyframe(
                        self.config,
                        &self.scratch,
                        &mut jpeg,
                        LOSSLESS_ATTEMPT_BUDGET,
                    )
                    .map_err(|err| anyhow::anyhow!("Lossless keyframe encoder failed: {err:?}"))?;
                if let (Some(stages), Some(start)) = (stages.as_deref_mut(), tile_start) {
                    stages.tiles = start.elapsed();
                }
                if !exact {
                    let jpeg_start = stages.as_ref().map(|_| Instant::now());
                    let quality = self.motion.as_ref().map_or(self.jpeg_quality, |policy| {
                        policy.quality(self.jpeg_quality, dense)
                    });
                    if let Err(err) =
                        self.jpeg
                            .encode_shared(self.config, quality, &self.scratch, &mut jpeg)
                    {
                        if self.motion.is_some()
                            && quality > intralink_core::quality::MIN_JPEG_QUALITY
                        {
                            jpeg.clear();
                            self.jpeg.encode_shared(
                                self.config,
                                intralink_core::quality::MIN_JPEG_QUALITY,
                                &self.scratch,
                                &mut jpeg,
                            )?;
                        } else {
                            return Err(err);
                        }
                    }
                    if let (Some(stages), Some(start)) = (stages, jpeg_start) {
                        stages.jpeg = start.elapsed();
                    }
                }
                ensure!(
                    jpeg.len() > 1 && jpeg.len() <= MAX_FRAME_BYTES,
                    "Encoded frame exceeds wire limit; select lower quality or resolution"
                );
                self.last_keyframe_size = jpeg.len();
                self.deltas_since_keyframe = 0;
                self.lossy_base = !exact;
                if !exact {
                    self.lossy_recovery_tried = false;
                }
                if let Some(policy) = &mut self.motion {
                    policy.committed(!exact, jpeg.len(), dense);
                }
            }
        }
        std::mem::swap(&mut self.scratch, &mut self.previous);
        self.has_previous = true;
        Ok(Capture::Frame(jpeg))
    }
}

#[cfg(test)]
#[path = "codec_network_tests.rs"]
mod network_tests;

#[cfg(all(test, feature = "resource-monitor"))]
#[path = "codec_bound_benchmark.rs"]
mod bound_benchmark;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_encoder_forces_keyframe_and_decoder_rejects_unnegotiated_geometry() -> Result<()> {
        let upper = VideoConfig::new(1080, 60, 75, 30)
            .unwrap()
            .with_mode(intralink_core::desktop::CodecMode::Compact);
        let lower = config_at_height(upper, 540).unwrap();
        let frame = RgbaImage::from_pixel(1920, 1080, image::Rgba([12, 34, 56, 255]));
        let mut encoder = Encoder::new(upper);
        let mut decoder = Decoder::default();
        let mut fixed = Decoder::default();
        let mut pixels = Vec::new();
        let mut fixed_pixels = Vec::new();
        let Capture::Frame(first) = encoder.encode(&frame, Vec::new())? else {
            anyhow::bail!("Missing initial keyframe");
        };
        decoder.decode_into_protocol(upper, &first, &mut pixels, ViewProtocol::Adaptive)?;
        fixed.decode_into(upper, &first, &mut fixed_pixels)?;
        assert_eq!(pixels.len(), 1920 * 1080);
        encoder.set_jpeg_quality(45)?;
        encoder.reconfigure(lower)?;
        let Capture::Frame(second) = encoder.encode(&frame, first)? else {
            anyhow::bail!("Missing transition keyframe");
        };
        assert!(is_keyframe(lower.mode(), &second));
        assert!(
            fixed
                .decode_into(lower, &second, &mut fixed_pixels)
                .is_err()
        );
        assert!(
            decoder
                .decode_into_protocol(lower, &[TILE_TAG, 1], &mut pixels, ViewProtocol::Adaptive)
                .is_err()
        );
        assert_eq!(pixels.len(), 1920 * 1080);
        decoder.decode_into_protocol(lower, &second, &mut pixels, ViewProtocol::Adaptive)?;
        assert_eq!(pixels.len(), 960 * 540);
        assert_eq!(pixels[0], 0x0c2238);
        encoder.reconfigure(upper)?;
        let Capture::Frame(third) = encoder.encode(&frame, second)? else {
            anyhow::bail!("Missing recovery keyframe");
        };
        decoder.decode_into_protocol(upper, &third, &mut pixels, ViewProtocol::Adaptive)?;
        assert_eq!(pixels.len(), 1920 * 1080);
        assert_eq!(pixels[0], 0x0c2238);
        Ok(())
    }
    use image::{RgbImage, Rgba, codecs::jpeg::JpegEncoder};
    use intralink_core::desktop::CodecMode;

    fn config() -> VideoConfig {
        VideoConfig::new(540, 15, 75, 30).unwrap()
    }

    fn changed(capture: Capture) -> Vec<u8> {
        match capture {
            Capture::Frame(data) => data,
            _ => panic!("Expected a changed frame"),
        }
    }

    #[test]
    fn codec_round_trip_and_letterbox() -> Result<()> {
        let config = config();
        let mut encoder = Encoder::new(config);
        let fixture = RgbaImage::from_pixel(120, 120, Rgba([230, 20, 30, 255]));
        let jpeg = changed(encoder.encode(&fixture, Vec::new())?);
        assert_eq!(&jpeg[..3], &[JPEG_TAG, 0xff, 0xd8]);
        let mut pixels = Vec::new();
        Decoder::default().decode_into(config, &jpeg, &mut pixels)?;
        assert_eq!(pixels.len(), (config.width() * config.height()) as usize);
        let center = pixels[(config.width() * (config.height() / 2) + config.width() / 2) as usize];
        assert!((center >> 16) & 255 > 200);
        assert!(pixels[0] < 0x101010);
        Ok(())
    }

    #[test]
    fn adaptive_jpeg_quality_preserves_1080p_wire_config_and_reduces_payload() -> Result<()> {
        let config = VideoConfig::new(1080, 60, 75, 30).unwrap();
        let mut encoder = Encoder::new(config);
        let mut decoder = Decoder::default();
        let fixture = |phase: u32| {
            RgbaImage::from_fn(config.width(), config.height(), |x, y| {
                Rgba([
                    ((x * 13 + y * 7 + phase) % 256) as u8,
                    ((x * 3 + y * 11 + phase) % 256) as u8,
                    ((x * 5 + y * 17 + phase) % 256) as u8,
                    255,
                ])
            })
        };
        let first = fixture(0);
        let high = changed(encoder.encode(&first, Vec::new())?);
        assert_eq!(high[0], JPEG_TAG);
        assert!(encoder.set_jpeg_quality(76).is_err());
        assert!(encoder.set_jpeg_quality(34).is_err());
        encoder.set_jpeg_quality(35)?;
        assert!(matches!(
            encoder.encode(&first, Vec::new())?,
            Capture::Repeat(_)
        ));
        let low = changed(encoder.encode(&fixture(1), Vec::new())?);
        assert_eq!(low[0], JPEG_TAG);
        assert!(
            low.len() < high.len(),
            "lower JPEG quality must reduce this fixture"
        );
        let mut pixels = Vec::new();
        decoder.decode_into(config, &high, &mut pixels)?;
        decoder.decode_into(config, &low, &mut pixels)?;
        assert_eq!(pixels.len(), (1920 * 1080) as usize);
        Ok(())
    }

    #[test]
    fn static_pixels_skip_encoding_and_change_triggers_new_jpeg() -> Result<()> {
        let config = config();
        let mut encoder = Encoder::new(config);
        let mut frame =
            RgbaImage::from_pixel(config.width(), config.height(), Rgba([0, 0, 0, 255]));
        let jpeg = changed(encoder.encode(&frame, Vec::new())?);
        let capacity = jpeg.capacity();
        let mut recycled = match encoder.encode(&frame, jpeg)? {
            Capture::Repeat(data) => data,
            _ => panic!("Unchanged screen must not encode"),
        };
        assert!(recycled.is_empty());
        assert_eq!(recycled.capacity(), capacity);
        frame.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        recycled = changed(encoder.encode(&frame, recycled)?);
        let mut pixels = Vec::new();
        Decoder::default().decode_into(config, &recycled, &mut pixels)?;
        let ptr = pixels.as_ptr();
        Decoder::default().decode_into(config, &recycled, &mut pixels)?;
        assert_eq!(pixels.as_ptr(), ptr);
        Ok(())
    }

    #[test]
    fn hybrid_uses_ordered_tiles_after_keyframe() -> Result<()> {
        let config = config().with_mode(CodecMode::Tiles);
        let mut encoder = Encoder::new(config);
        let mut decoder = Decoder::default();
        let mut frame =
            RgbaImage::from_pixel(config.width(), config.height(), Rgba([0, 0, 0, 255]));
        let key = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(key[0], JPEG_TAG);
        let mut pixels = Vec::new();
        decoder.decode_into(config, &key, &mut pixels)?;
        for value in [120, 240, 0] {
            for y in 0..32 {
                for x in 0..32 {
                    frame.put_pixel(x, y, Rgba([value, 0, 0, 255]));
                }
            }
            let patch = changed(encoder.encode(&frame, Vec::new())?);
            assert_eq!(patch.len(), 9);
            assert_eq!(patch[0], TILE_TAG);
            assert!(
                Decoder::default()
                    .decode_into(config, &patch, &mut Vec::new())
                    .is_err()
            );
            decoder.decode_into(config, &patch, &mut pixels)?;
            assert_eq!(pixels[0], u32::from(value) << 16);
            assert_eq!(pixels[32], 0);
        }
        Ok(())
    }

    #[test]
    fn compact_hybrid_decodes_palette_after_lossless_keyframe_and_rejects_mode_switch() -> Result<()>
    {
        let config = config().with_mode(CodecMode::Compact);
        let mut encoder = Encoder::new(config);
        let mut decoder = Decoder::default();
        let mut frame =
            RgbaImage::from_pixel(config.width(), config.height(), Rgba([0, 0, 0, 255]));
        let key = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(key[0], LOSSLESS_KEYFRAME_TAG);
        let mut pixels = Vec::new();
        decoder.decode_into(config, &key, &mut pixels)?;
        for y in 0..32 {
            for x in 0..32 {
                if (x + y) % 2 == 0 {
                    frame.put_pixel(x, y, Rgba([20, 40, 60, 255]));
                }
            }
        }
        let patch = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(patch.len(), 141);
        assert_eq!(patch[0], TILE_TAG);
        assert!(
            decoder
                .decode_into(config.with_mode(CodecMode::Tiles), &patch, &mut pixels)
                .is_err()
        );
        decoder.decode_into(config, &patch, &mut pixels)?;
        assert_eq!(pixels[0], 0x14283c);
        assert_eq!(pixels[1], 0);
        Ok(())
    }

    #[test]
    fn compact_exact_then_jpeg_then_exact_refresh() -> Result<()> {
        let config = config().with_mode(CodecMode::Compact);
        let mut encoder = Encoder::new(config);
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        let mut frame =
            RgbaImage::from_pixel(config.width(), config.height(), Rgba([17, 43, 199, 255]));
        let exact = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(exact[0], LOSSLESS_KEYFRAME_TAG);
        decoder.decode_into(config, &exact, &mut pixels)?;
        assert!(pixels.iter().all(|pixel| *pixel == 0x112bc7));
        // Deterministically force a high-entropy source beyond the tile budget.
        let mut state = 0x1234_5678u32;
        for pixel in frame.pixels_mut() {
            for channel in &mut pixel.0[..3] {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                *channel = (state >> 24) as u8;
            }
        }
        let jpeg = changed(encoder.encode(&frame, exact)?);
        assert_eq!(jpeg[0], JPEG_TAG);
        decoder.decode_into(config, &jpeg, &mut pixels)?;
        let frame = RgbaImage::from_pixel(config.width(), config.height(), Rgba([29, 31, 37, 255]));
        // Force a periodic refresh to check the exact base after a lossy frame.
        encoder.deltas_since_keyframe = 120;
        let exact = changed(encoder.encode(&frame, jpeg)?);
        assert_eq!(exact[0], LOSSLESS_KEYFRAME_TAG);
        decoder.decode_into(config, &exact, &mut pixels)?;
        assert!(pixels.iter().all(|pixel| *pixel == 0x1d1f25));
        Ok(())
    }

    #[test]
    fn malformed_oversized_and_wrong_dimensions_are_rejected() -> Result<()> {
        let config = config();
        let mut pixels = Vec::new();
        assert!(
            Decoder::default()
                .decode_into(config, b"not jpeg", &mut pixels)
                .is_err()
        );
        assert!(
            Decoder::default()
                .decode_into(config, &[JPEG_TAG, 1, 2, 3], &mut pixels)
                .is_err()
        );
        assert!(
            Decoder::default()
                .decode_into(config, &vec![0; MAX_FRAME_BYTES + 1], &mut pixels)
                .is_err()
        );
        assert!(validate_source_size(0, 10).is_err());
        assert!(validate_source_size(u32::MAX, u32::MAX).is_err());
        let mut wrong = vec![JPEG_TAG];
        JpegEncoder::new_with_quality(&mut wrong, 75)
            .encode_image(&RgbImage::new(config.width() + 1, config.height()))?;
        assert!(
            Decoder::default()
                .decode_into(config, &wrong, &mut pixels)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn motion_policy_bounds_dense_payloads_and_recovers_exact_compact_base() -> Result<()> {
        let config = VideoConfig::new(1080, 60, 75, 30)
            .unwrap()
            .with_mode(CodecMode::Compact);
        let mut encoder = Encoder::new(config).with_motion_policy(true);
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        let calm = RgbaImage::from_pixel(config.width(), config.height(), Rgba([18, 28, 42, 255]));
        let initial = changed(encoder.encode(&calm, Vec::new())?);
        assert_eq!(initial[0], LOSSLESS_KEYFRAME_TAG);
        decoder.decode_into(config, &initial, &mut pixels)?;

        let mut first_dense_len = 0usize;
        let mut last_dense_len = 0usize;
        for step in 0..8u32 {
            let dense = RgbaImage::from_fn(config.width(), config.height(), |x, y| {
                let p = step.wrapping_mul(37);
                Rgba([
                    ((x.wrapping_mul(13) ^ y.wrapping_mul(7)).wrapping_add(p) % 256) as u8,
                    ((x.wrapping_mul(5).wrapping_add(y.wrapping_mul(11))).wrapping_add(p * 3) % 256)
                        as u8,
                    ((x.wrapping_mul(17) ^ y.wrapping_mul(19)).wrapping_add(p * 5) % 256) as u8,
                    255,
                ])
            });
            let payload = changed(encoder.encode(&dense, Vec::new())?);
            assert_eq!(payload[0], JPEG_TAG);
            decoder.decode_into(config, &payload, &mut pixels)?;
            if step == 0 {
                first_dense_len = payload.len();
            }
            last_dense_len = payload.len();
        }
        assert!(
            last_dense_len < first_dense_len,
            "motion policy must reduce dense JPEG payload size ({last_dense_len} vs {first_dense_len})"
        );

        let settled =
            RgbaImage::from_pixel(config.width(), config.height(), Rgba([34, 55, 89, 255]));
        let recovered = changed(encoder.encode(&settled, Vec::new())?);
        assert_eq!(recovered[0], LOSSLESS_KEYFRAME_TAG);
        decoder.decode_into(config, &recovered, &mut pixels)?;
        assert!(pixels.iter().all(|&p| p == 0x223759));
        Ok(())
    }

    #[test]
    fn motion_policy_high_entropy_background_falls_back_to_tiles_without_keyframe_loop()
    -> Result<()> {
        let config = config().with_mode(CodecMode::Compact);
        let mut encoder = Encoder::new(config).with_motion_policy(true);
        let mut decoder = Decoder::default();
        let mut pixels = Vec::new();
        let mut state = 0x243f_6a88u32;
        let mut frame = RgbaImage::from_fn(config.width(), config.height(), |_, _| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            Rgba([
                (state >> 24) as u8,
                (state >> 16) as u8,
                (state >> 8) as u8,
                255,
            ])
        });
        let first = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(first[0], JPEG_TAG);
        decoder.decode_into(config, &first, &mut pixels)?;
        frame.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        let delta = changed(encoder.encode(&frame, Vec::new())?);
        assert_eq!(delta[0], TILE_TAG);
        decoder.decode_into(config, &delta, &mut pixels)?;
        Ok(())
    }
}
