//! Bounded parallel decoding of the existing baseline 4:4:4 restart-row
//! JPEG representation. A peer is never trusted to have used our encoder.
//! Only a narrow, checked subset is split; other JPEGs retain the existing
//! full-image decoder. Each strip is decoded by the same bounded Image
//! decoder, and publication remains atomic.
use super::decode_jpeg_rgb;
use super::worker_budget::Permit;
use anyhow::{Context, Result, ensure};
use intralink_core::desktop::{MAX_FRAME_BYTES, VideoConfig};
use std::{ops::Range, thread};

const MCU: usize = 8;
const MAX_STRIPS: usize = 4;
const MAX_HEADER: usize = 4096;

struct Plan {
    height_offset: usize,
    restart: Range<usize>,
    entropy: usize,
    strip_height: usize,
    strips: Vec<Range<usize>>,
}

fn be16(data: &[u8]) -> usize {
    usize::from(u16::from_be_bytes([data[0], data[1]]))
}

impl Plan {
    fn inspect(data: &[u8], config: VideoConfig) -> Result<Option<Self>> {
        if !data.starts_with(&[0xff, 0xd8]) {
            return Ok(None);
        }
        let (width, height) = (config.width() as usize, config.height() as usize);
        let mut offset = 2;
        let mut height_offset = None;
        let mut restart = None;
        let mut interval = 0;
        let mut app = false;
        let mut dqt = 0;
        let mut dht = 0;
        let entropy = loop {
            if offset >= MAX_HEADER || offset + 4 > data.len() || data[offset] != 0xff {
                return Ok(None);
            }
            let marker = data[offset + 1];
            let length = be16(&data[offset + 2..offset + 4]);
            if length < 2 || offset + 2 + length > data.len() {
                return Ok(None);
            }
            let end = offset + 2 + length;
            let payload = &data[offset + 4..end];
            match marker {
                0xe0 if !app
                    && offset == 2
                    && payload.len() == 14
                    && payload.starts_with(b"JFIF\0")
                    && payload[12..] == [0, 0] =>
                {
                    app = true
                }
                0xdb if payload.len() == 65 && payload[0] <= 1 => {
                    let bit = 1 << payload[0];
                    if dqt & bit != 0 {
                        return Ok(None);
                    }
                    dqt |= bit;
                }
                0xc4 if payload.len() >= 17 && matches!(payload[0], 0 | 1 | 16 | 17) => {
                    let table = (payload[0] >> 4) * 2 + (payload[0] & 1);
                    let bit = 1 << table;
                    if dht & bit != 0
                        || payload[1..17]
                            .iter()
                            .map(|&n| usize::from(n))
                            .sum::<usize>()
                            != payload.len() - 17
                    {
                        return Ok(None);
                    }
                    dht |= bit;
                }
                0xc0 if height_offset.is_none()
                    && payload.len() == 15
                    && payload[0] == 8
                    && be16(&payload[1..3]) == height
                    && be16(&payload[3..5]) == width
                    && payload[5..] == [3, 0, 0x11, 0, 1, 0x11, 1, 2, 0x11, 1] =>
                {
                    height_offset = Some(offset + 5);
                }
                0xdd if restart.is_none() && payload.len() == 2 => {
                    interval = be16(payload);
                    restart = Some(offset..end);
                }
                0xda if payload == [3, 0, 0, 1, 0x11, 2, 0x11, 0, 63, 0] => break end,
                _ => return Ok(None),
            }
            offset = end;
        };
        let (Some(height_offset), Some(restart)) = (height_offset, restart) else {
            return Ok(None);
        };
        let columns = width / MCU;
        if !app
            || dqt != 3
            || dht != 15
            || entropy > MAX_HEADER
            || columns == 0
            || restart.start < height_offset + 2
            || restart.end > entropy
            || !width.is_multiple_of(MCU)
            || interval == 0
            || !interval.is_multiple_of(columns)
        {
            return Ok(None);
        }
        let strip_height = interval / columns * MCU;
        let count = height.div_ceil(strip_height);
        if !(2..=MAX_STRIPS).contains(&count) {
            return Ok(None);
        }
        // A complete scan must have exactly the expected ordered restart
        // markers, with byte stuffing, nonempty entropy and terminal EOI.
        let mut strips = Vec::with_capacity(count);
        let mut start = entropy;
        let mut offset = entropy;
        loop {
            let marker = data[offset..]
                .iter()
                .position(|&byte| byte == 0xff)
                .map(|i| offset + i)
                .context("Missing JPEG restart or EOI")?;
            let kind = *data.get(marker + 1).context("Truncated JPEG scan marker")?;
            match kind {
                0 => offset = marker + 2,
                0xd0..=0xd7 => {
                    ensure!(
                        strips.len() + 1 < count
                            && kind == 0xd0 + strips.len() as u8
                            && marker > start,
                        "Invalid JPEG restart sequence"
                    );
                    strips.push(start..marker);
                    start = marker + 2;
                    offset = start;
                }
                0xd9 => {
                    ensure!(
                        strips.len() + 1 == count && marker > start && marker + 2 == data.len(),
                        "Invalid JPEG restart count or end"
                    );
                    strips.push(start..marker);
                    break;
                }
                _ => anyhow::bail!("Unexpected marker in restart-row JPEG"),
            }
        }
        Ok(Some(Self {
            height_offset,
            restart,
            entropy,
            strip_height,
            strips,
        }))
    }

    fn jpeg(
        &self,
        data: &[u8],
        range: &Range<usize>,
        height: usize,
        out: &mut Vec<u8>,
    ) -> Result<()> {
        let length = self.entropy - self.restart.len() + range.len() + 2;
        ensure!(
            length <= MAX_FRAME_BYTES,
            "Reconstructed JPEG strip too large"
        );
        out.clear();
        out.try_reserve_exact(length)?;
        out.extend_from_slice(&data[..self.height_offset]);
        out.extend_from_slice(&(height as u16).to_be_bytes());
        out.extend_from_slice(&data[self.height_offset + 2..self.restart.start]);
        out.extend_from_slice(&data[self.restart.end..self.entropy]);
        out.extend_from_slice(&data[range.clone()]);
        out.extend_from_slice(&[0xff, 0xd9]);
        ensure!(
            out.len() == length,
            "Reconstructed JPEG strip length mismatch"
        );
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct RestartDecoder {
    compressed: [Vec<u8>; MAX_STRIPS],
}

impl RestartDecoder {
    /// Returns false only for a different JPEG representation or insufficient
    /// local CPU budget. Recognized malformed scan/strip data returns an error.
    #[cfg(test)]
    pub(super) fn decode(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        scratch: &mut Vec<u8>,
    ) -> Result<bool> {
        self.decode_profiled(config, data, scratch, None)
    }

    pub(super) fn decode_profiled(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        scratch: &mut Vec<u8>,
        mut timing: Option<&mut super::JpegTiming>,
    ) -> Result<bool> {
        let started = timing.as_ref().map(|_| std::time::Instant::now());
        let plan = Plan::inspect(data, config)?;
        if let (Some(timing), Some(started)) = (timing.as_deref_mut(), started) {
            timing.inspect_us = super::micros_since(started);
        }
        let Some(plan) = plan else {
            return Ok(false);
        };
        let count = plan.strips.len();
        let Some(_permit) = Permit::acquire(count - 1) else {
            return Ok(false);
        };
        let (width, height) = (config.width() as usize, config.height() as usize);
        let length = width * height * 3;
        let started = timing.as_ref().map(|_| std::time::Instant::now());
        scratch.resize(length, 0);
        if let (Some(timing), Some(started)) = (timing.as_deref_mut(), started) {
            timing.scratch_us = super::micros_since(started);
        }
        let started = timing.as_ref().map(|_| std::time::Instant::now());
        let strip_bytes = width * plan.strip_height * 3;
        for (index, (range, compressed)) in plan.strips.iter().zip(&mut self.compressed).enumerate()
        {
            let h = (height - index * plan.strip_height).min(plan.strip_height);
            plan.jpeg(data, range, h, compressed)?;
        }
        if let (Some(timing), Some(started)) = (timing.as_deref_mut(), started) {
            timing.reconstruct_us = super::micros_since(started);
        }
        let started = timing.as_ref().map(|_| std::time::Instant::now());
        thread::scope(|scope| -> Result<()> {
            let mut outputs = scratch.chunks_mut(strip_bytes);
            let mut inputs = self.compressed[..count].iter();
            let first = outputs.next().context("Missing first JPEG strip")?;
            let first_data = inputs.next().context("Missing first JPEG data")?;
            let mut jobs = Vec::with_capacity(count - 1);
            let mut result = Ok(());
            for (rgb, input) in outputs.zip(inputs) {
                let h = rgb.len() / (width * 3);
                match thread::Builder::new().spawn_scoped(scope, move || {
                    decode_jpeg_rgb(input, width as u32, h as u32, rgb)
                }) {
                    Ok(job) => jobs.push(job),
                    Err(error) => {
                        result = Err(error).context("Start JPEG decode worker");
                        break;
                    }
                }
            }
            if result.is_ok() {
                let h = first.len() / (width * 3);
                result = decode_jpeg_rgb(first_data, width as u32, h as u32, first);
            }
            for job in jobs {
                let decoded = job
                    .join()
                    .map_err(|_| anyhow::anyhow!("JPEG decode worker panicked"))
                    .and_then(|r| r);
                if result.is_ok() {
                    result = decoded;
                }
            }
            result
        })?;
        if let (Some(timing), Some(started)) = (timing, started) {
            timing.decode_us = super::micros_since(started);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{jpeg::encode_rgb, jpeg_parallel::JpegWorkspace};
    use image::{ImageDecoder, codecs::jpeg::JpegDecoder};
    use std::io::Cursor;

    #[test]
    fn recognized_restart_rows_decode_exactly_and_reject_broken_markers() -> Result<()> {
        for height in [540, 720, 1080] {
            let config = VideoConfig::new(height, 60, 75, 30).unwrap();
            let mut rgb = vec![0; (config.width() * config.height() * 3) as usize];
            for (i, p) in rgb.chunks_exact_mut(3).enumerate() {
                p.copy_from_slice(&[(i % 251) as u8, (i / 17 % 251) as u8, (i / 997 % 251) as u8]);
            }
            let mut serial = Vec::new();
            encode_rgb(config, 75, &rgb, &mut serial)?;
            assert!(Plan::inspect(&serial[1..], config)?.is_none());
            for count in [2, 4] {
                let mut bytes = Vec::new();
                JpegWorkspace::with_workers(count).encode(config, 75, &rgb, &mut bytes)?;
                let data = &bytes[1..];
                let plan = Plan::inspect(data, config)?
                    .context("Generated restart JPEG not recognized")?;
                assert_eq!(plan.strips.len(), count);
                let mut expected = vec![0; rgb.len()];
                JpegDecoder::new(Cursor::new(data))?.read_image(&mut expected)?;
                // Check the split representation even on a single CPU CI runner.
                let mut reconstructed = Vec::new();
                let mut strip = Vec::new();
                for (i, range) in plan.strips.iter().enumerate() {
                    let h =
                        (config.height() as usize - i * plan.strip_height).min(plan.strip_height);
                    plan.jpeg(data, range, h, &mut strip)?;
                    let start = reconstructed.len();
                    reconstructed.resize(start + config.width() as usize * h * 3, 0);
                    decode_jpeg_rgb(
                        &strip,
                        config.width(),
                        h as u32,
                        &mut reconstructed[start..],
                    )?;
                }
                assert_eq!(reconstructed, expected);
                let mut actual = Vec::new();
                if RestartDecoder::default().decode(config, data, &mut actual)? {
                    assert_eq!(actual, expected);
                }
                let marker = plan.strips[0].end;
                let mut invalid = data.to_vec();
                invalid[marker + 1] = 0xd1;
                assert!(Plan::inspect(&invalid, config).is_err());
                assert!(Plan::inspect(&data[..data.len() - 1], config).is_err());
                let mut trailing = data.to_vec();
                trailing.push(0);
                assert!(Plan::inspect(&trailing, config).is_err());
                let mut receiver = super::super::Decoder::default();
                let mut pixels = Vec::new();
                receiver.decode_into(config, &bytes, &mut pixels)?;
                let original = pixels.clone();
                invalid.insert(0, intralink_core::media::JPEG_TAG);
                // Production enables this checked parallel path only at
                // 720p and above. The 540p tier retains its original decoder.
                if super::super::parallel_tier(config) {
                    assert!(receiver.decode_into(config, &invalid, &mut pixels).is_err());
                    assert_eq!(pixels, original);
                    assert!(
                        receiver
                            .decode_into(config, &bytes[..bytes.len() - 1], &mut pixels)
                            .is_err()
                    );
                    assert_eq!(pixels, original);
                }
                // Mutation of every header position must never panic,
                // including length, DRI order and geometry bytes.
                if height == 540 {
                    for offset in 0..plan.entropy {
                        let mut changed = data.to_vec();
                        changed[offset] ^= 0xff;
                        let _ = Plan::inspect(&changed, config);
                    }
                }
            }
        }
        Ok(())
    }
}
