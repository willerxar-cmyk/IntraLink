//! Generated ordered codec plans; production encoder and decoder, no native IO.
use super::*;
use intralink_core::media::{LOSSLESS_KEYFRAME_TAG, TILE_TAG};

pub(super) const N: usize = 60;
const REPEAT_TAG: u8 = 255;
const MAX_PLAN_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Workload {
    Static,
    Local,
    Dense,
}

pub(super) const WORKLOADS: [Workload; 3] = [Workload::Static, Workload::Local, Workload::Dense];
pub(super) const MODES: [CodecMode; 3] = [CodecMode::Jpeg, CodecMode::Tiles, CodecMode::Compact];

/// Every record references one bounded dictionary entry. Fingerprints are
/// diagnostic integrity checks, never the peer authentication mechanism.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Entry(pub usize, pub u64, pub u64, pub u8);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PlanCard {
    pub workload: Workload,
    pub codec: u8,
    pub entries: Vec<Entry>,
    pub order: Vec<u8>,
}

impl PlanCard {
    pub(super) fn validate(&self, workload: Workload, mode: CodecMode) -> Result<()> {
        ensure!(
            self.workload == workload
                && self.codec == mode as u8
                && !self.entries.is_empty()
                && self.entries.len() <= N
                && self.order.len() == N,
            "Invalid codec plan cardinality"
        );
        for entry in &self.entries {
            let valid = match entry.3 {
                REPEAT_TAG => entry.0 == 0 && entry.1 == fingerprint(&[]),
                JPEG_TAG => entry.0 > 1,
                TILE_TAG => mode.supports_tiles() && entry.0 > 1,
                LOSSLESS_KEYFRAME_TAG => mode.supports_compact() && entry.0 > 1,
                _ => false,
            };
            ensure!(
                valid && entry.0 <= intralink_core::desktop::MAX_FRAME_BYTES,
                "Invalid codec plan extent/tag"
            );
        }
        let mut previous = None;
        for &index in &self.order {
            let entry = self
                .entries
                .get(usize::from(index))
                .context("Invalid plan reference")?;
            if previous.is_none() {
                ensure!(
                    matches!(entry.3, JPEG_TAG | LOSSLESS_KEYFRAME_TAG),
                    "Missing plan keyframe"
                );
            }
            if entry.3 == REPEAT_TAG {
                ensure!(
                    previous == Some(entry.2),
                    "Repeat changed decoded reference"
                );
            }
            previous = Some(entry.2);
        }
        Ok(())
    }
    pub(super) fn at(&self, index: usize) -> &Entry {
        &self.entries[usize::from(self.order[index])]
    }
    pub(super) fn counts(&self) -> [usize; 4] {
        let mut counts = [0; 4];
        for i in 0..N {
            counts[match self.at(i).3 {
                JPEG_TAG => 0,
                TILE_TAG => 1,
                LOSSLESS_KEYFRAME_TAG => 2,
                _ => 3,
            }] += 1;
        }
        counts
    }
    pub(super) fn bytes(&self) -> u64 {
        (0..N).map(|i| self.at(i).0 as u64).sum()
    }
}

pub(super) struct Plan {
    pub card: PlanCard,
    pub payloads: Vec<Vec<u8>>,
}

/// Full-canvas deterministic noncryptographic digest (all RGB32 pixels).
pub(super) fn pixel_digest(pixels: &[u32]) -> u64 {
    pixels.iter().fold(0xcbf29ce484222325u64, |h, &p| {
        (h ^ u64::from(p)).wrapping_mul(0x100000001b3)
    })
}

pub(super) fn scene(config: VideoConfig, workload: Workload, phase: usize) -> Result<RgbaImage> {
    let (w, h) = (config.width(), config.height());
    if workload == Workload::Dense {
        let mut image = host_calibration::dense_fixture((w, h))?;
        // Full-scene motion except the invariant marker. Same source for all codecs.
        for (x, y, p) in image.enumerate_pixels_mut() {
            if x.abs_diff(w / 2) >= w / 8 || y.abs_diff(h / 2) >= h / 8 {
                p[0] ^= (phase * 53) as u8;
                p[1] ^= (phase * 31) as u8;
            }
        }
        return Ok(image);
    }
    let mut pixels = vec![0; (w * h) as usize];
    visual_fixture::draw(&mut pixels, w as usize, h as usize, 0);
    // A palette-heavy document workload: retain the text/marker cards,
    // but replace the continuous chart texture with flat UI color bands.
    // This gives Compact a genuine independent lossless keyframe case.
    let x0 = 392 * w as usize / 960;
    let x1 = 920 * w as usize / 960;
    let y0 = 245 * h as usize / 540;
    let y1 = 449 * h as usize / 540;
    for (y, row) in pixels
        .chunks_exact_mut(w as usize)
        .enumerate()
        .take(y1)
        .skip(y0)
    {
        for (x, p) in row.iter_mut().enumerate().take(x1).skip(x0) {
            *p = match ((x - x0) / 64 + (y - y0) / 32) % 4 {
                0 => 0xe2e8f0,
                1 => 0xcbd5e1,
                2 => 0x94a3b8,
                _ => 0x475569,
            };
        }
    }
    let mut image = RgbaImage::from_fn(w, h, |x, y| {
        let p = pixels[(y * w + x) as usize];
        Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
    });
    if workload == Workload::Local {
        // Small high-contrast moving overlay in a stable generated document.
        let x0 = w / 16 + phase as u32 * 47;
        let y0 = h * 7 / 8;
        for y in y0..y0 + 24 {
            for x in x0..x0 + 32 {
                image.put_pixel(
                    x,
                    y,
                    Rgba(if (x + y) % 7 < 3 {
                        [245, 245, 245, 255]
                    } else {
                        [16, 32, 64, 255]
                    }),
                );
            }
        }
    }
    Ok(image)
}

fn error_metrics(image: &RgbaImage, pixels: &[u32]) -> Result<(f64, f64)> {
    ensure!(
        pixels.len() == (image.width() * image.height()) as usize,
        "Decoded extent mismatch"
    );
    let mut sum = 0u64;
    let mut squared = 0u64;
    for (source, &p) in image.as_raw().chunks_exact(4).zip(pixels) {
        for (i, shift) in [16, 8, 0].into_iter().enumerate() {
            let e = u64::from(source[i].abs_diff((p >> shift) as u8));
            sum += e;
            squared += e * e;
        }
    }
    let channels = (pixels.len() * 3) as f64;
    Ok((sum as f64 / channels, squared as f64 / channels))
}

pub(super) fn build(config: VideoConfig, workload: Workload) -> Result<Plan> {
    let scenes = (0..4)
        .map(|phase| scene(config, workload, phase))
        .collect::<Result<Vec<_>>>()?;
    let mut encoder = Encoder::new(config);
    let mut decoder = Decoder::default();
    let mut pixels = Vec::new();
    let mut plan = Plan {
        card: PlanCard {
            workload,
            codec: config.mode() as u8,
            entries: Vec::new(),
            order: Vec::with_capacity(N),
        },
        payloads: Vec::new(),
    };
    let mut encode_times = Vec::with_capacity(N);
    let mut decode_times = Vec::with_capacity(N);
    let mut last_digest = None;
    let mut last_mae = 0.0f64;
    let mut last_mse = 0.0f64;
    let mut max_mae = 0.0f64;
    let mut total_mse = 0.0;
    let mut exact = 0;
    let mut exact_chain = false;
    let mut cached: Vec<(usize, u64, f64, f64)> = Vec::new();
    let mut total_bytes = 0usize;
    for index in 0..N {
        let phase = if workload == Workload::Static {
            0
        } else {
            index % 4
        };
        let image = &scenes[phase];
        let start = Instant::now();
        let capture = encoder.encode(image, Vec::new())?;
        encode_times.push(micros(start.elapsed()));
        let (payload, tag, digest) = match capture {
            Capture::Repeat(data) => {
                ensure!(data.is_empty(), "Nonempty repeat");
                (
                    data,
                    REPEAT_TAG,
                    last_digest.context("Repeat before initial image")?,
                )
            }
            Capture::Frame(data) => {
                let tag = *data.first().context("Empty changed record")?;
                let start = Instant::now();
                decoder.decode_into_protocol(config, &data, &mut pixels, PROTOCOL)?;
                decode_times.push(micros(start.elapsed()));
                let digest = pixel_digest(&pixels);
                if workload == Workload::Dense {
                    host_calibration::verify_marker(config, &pixels)?;
                } else {
                    visual_fixture::verify_decoded(config, &pixels)?;
                }
                if let Some((_, _, mae, mse)) = cached
                    .iter()
                    .find(|(p, d, _, _)| *p == phase && *d == digest)
                {
                    last_mae = *mae;
                    last_mse = *mse;
                } else {
                    (last_mae, last_mse) = error_metrics(image, &pixels)?;
                    cached.push((phase, digest, last_mae, last_mse));
                }
                match tag {
                    JPEG_TAG => exact_chain = false,
                    LOSSLESS_KEYFRAME_TAG => exact_chain = true,
                    TILE_TAG => {}
                    _ => anyhow::bail!("Unknown codec plan tag"),
                }
                (data, tag, digest)
            }
            _ => anyhow::bail!("Unexpected generated capture"),
        };
        ensure!(
            !exact_chain || last_mse == 0.0,
            "Lossless reference chain differs"
        );
        last_digest = Some(digest);
        max_mae = max_mae.max(last_mae);
        total_mse += last_mse;
        exact += usize::from(last_mse == 0.0);
        let entry = Entry(payload.len(), fingerprint(&payload), digest, tag);
        let slot = if let Some(slot) = plan
            .card
            .entries
            .iter()
            .enumerate()
            .position(|(i, e)| *e == entry && plan.payloads[i] == payload)
        {
            slot
        } else {
            total_bytes = total_bytes
                .checked_add(payload.len())
                .context("Fixture dictionary overflow")?;
            ensure!(
                total_bytes <= MAX_PLAN_BYTES,
                "Generated fixture dictionary exceeds memory budget"
            );
            let slot = plan.card.entries.len();
            plan.card.entries.push(entry);
            plan.payloads.push(payload);
            slot
        };
        plan.card.order.push(u8::try_from(slot)?);
    }
    plan.card.validate(workload, config.mode())?;
    let mse = total_mse / N as f64;
    let psnr = if mse == 0.0 {
        String::from("exact")
    } else {
        format!("{:.3}", 10.0 * (255.0 * 255.0 / mse).log10())
    };
    println!(
        "CODEC_PLAN workload={workload:?} mode={:?} records={N} counts_jpeg_tile_lossless_repeat={:?} bytes={} dictionary_bytes={total_bytes} unique={} encode_us={:?} decode_us={:?} exact_records={exact} max_rgb_mae={max_mae:.5} psnr_db={psnr}",
        config.mode(),
        plan.card.counts(),
        plan.card.bytes(),
        plan.card.entries.len(),
        percentiles(&mut encode_times),
        percentiles(&mut decode_times)
    );
    Ok(plan)
}

#[test]
fn ordered_codec_plan_rejects_invalid_references_and_repeat_state() -> Result<()> {
    let config = VideoConfig::new(540, 60, 75, 60)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let mut plan = build(config, Workload::Static)?.card;
    assert_eq!(plan.counts()[3], N - 1);
    assert_eq!(plan.counts()[2], 1);
    plan.order[0] = plan.order[1];
    assert!(plan.validate(Workload::Static, CodecMode::Compact).is_err());
    plan.order[0] = 0;
    let repeat = usize::from(plan.order[1]);
    plan.entries[repeat].2 ^= 1;
    assert!(plan.validate(Workload::Static, CodecMode::Compact).is_err());
    Ok(())
}

#[test]
fn dense_source_reference_digests_for_external_temporal_codecs() -> Result<()> {
    let cfg = VideoConfig::new(1080, 60, 75, 60).unwrap();
    for phase in 0..4 {
        let image = scene(cfg, Workload::Dense, phase)?;
        let pixels: Vec<u32> = image
            .as_raw()
            .chunks_exact(4)
            .map(|p| (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2]))
            .collect();
        println!(
            "DENSE_SOURCE_PHASE phase={phase} digest={:016x}",
            pixel_digest(&pixels)
        );
    }
    Ok(())
}
