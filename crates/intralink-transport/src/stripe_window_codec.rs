//! Fixed-profile generated RGB source and independent pixel oracle.
//! No native display, input, capture grant or external codec dependency.
use super::*;
use crate::stripe_window::{FrameKind, Manifest};
use intralink_core::{
    desktop::{CodecMode, VideoConfig},
    media::{self, Delta, MAX_DELTA_BYTES},
};

pub(super) const ENCODED_LIMIT: usize = MAX_DELTA_BYTES;

fn profile() -> VideoConfig {
    VideoConfig::new(540, 60, 80, 1)
        .expect("fixed diagnostic profile")
        .with_mode(CodecMode::Compact)
}

// The first quarter of the image changes on each record; palette patterns
// exercise multi-fragment lossless keyframes and absolute tile deltas.
fn color(config: VideoConfig, sequence: usize, index: usize) -> [u8; 3] {
    let width = config.width() as usize;
    let x = index % width;
    let y = index / width;
    let phase = if y < config.height() as usize / 4 {
        sequence
    } else {
        0
    };
    let shade = ((x + y + phase) % 16) as u8;
    [shade * 13, shade * 7, 255 - shade * 11]
}

pub(super) fn kind(compact: bool, sequence: usize) -> FrameKind {
    if compact && sequence > 1 {
        FrameKind::Delta { base: sequence - 1 }
    } else {
        FrameKind::Keyframe
    }
}

pub(super) struct Source {
    compact: bool,
    previous: Vec<u8>,
    scratch: Vec<u8>,
}

impl Source {
    pub fn new(compact: bool) -> Self {
        Self {
            compact,
            previous: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub fn encode(&mut self, sequence: u32, limit: usize) -> Result<(Manifest, Vec<u8>)> {
        self.encode_reusing(sequence, limit, Vec::new())
    }

    pub fn encode_reusing(
        &mut self,
        sequence: u32,
        limit: usize,
        mut payload: Vec<u8>,
    ) -> Result<(Manifest, Vec<u8>)> {
        let kind = kind(self.compact, sequence as usize);
        payload.clear();
        if payload.capacity() < limit {
            payload.reserve_exact(limit);
        }
        if self.compact {
            let config = profile();
            let pixels = config.width() as usize * config.height() as usize;
            self.scratch.resize(pixels * 3, 0);
            for (index, rgb) in self.scratch.chunks_exact_mut(3).enumerate() {
                rgb.copy_from_slice(&color(config, sequence as usize, index));
            }
            match kind {
                FrameKind::Keyframe => ensure!(
                    media::encode_keyframe(config, &self.scratch, &mut payload, limit)
                        .map_err(|error| anyhow::anyhow!("Compact keyframe: {error:?}"))?,
                    "Compact keyframe exceeds negotiated budget"
                ),
                FrameKind::Delta { .. } => ensure!(
                    media::encode_delta(config, &self.previous, &self.scratch, &mut payload, limit)
                        .map_err(|error| anyhow::anyhow!("Compact delta: {error:?}"))?
                        == Delta::Encoded,
                    "Compact delta exceeds negotiated budget or did not change"
                ),
            }
            std::mem::swap(&mut self.previous, &mut self.scratch);
        } else {
            payload.extend((0..limit).map(|i| byte(sequence, i)));
        }
        ensure!(
            !payload.is_empty() && payload.len() <= limit,
            "Invalid generated record extent"
        );
        Ok((
            Manifest {
                sequence: sequence as usize,
                epoch: 1,
                length: payload.len(),
                kind,
            },
            payload,
        ))
    }
}

pub(super) struct Sink {
    compact: bool,
    pixels: Vec<u32>,
    staging: Vec<u32>,
}

impl Sink {
    pub fn new(compact: bool) -> Self {
        Self {
            compact,
            pixels: Vec::new(),
            staging: Vec::new(),
        }
    }

    /// The codec writes into unpublished scratch. Compare against generated
    /// source pixels, not another decode of potentially corrupted wire bytes.
    pub fn apply(&mut self, manifest: Manifest, payload: &[u8]) -> Result<()> {
        if !self.compact {
            ensure!(
                payload
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == byte(manifest.sequence as u32, i)),
                "Reconstructed window payload differs"
            );
            return Ok(());
        }
        let config = profile();
        match manifest.kind {
            FrameKind::Keyframe => media::apply_keyframe(config, payload, &mut self.staging)
                .map_err(|error| anyhow::anyhow!("Compact keyframe decode: {error:?}"))?,
            FrameKind::Delta { .. } => {
                self.staging.clone_from(&self.pixels);
                media::apply_delta(config, payload, &mut self.staging)
                    .map_err(|error| anyhow::anyhow!("Compact delta decode: {error:?}"))?;
            }
        }
        ensure!(
            self.staging.len() == config.width() as usize * config.height() as usize
                && self.staging.iter().enumerate().all(|(index, &pixel)| {
                    let [r, g, b] = color(config, manifest.sequence, index);
                    pixel == (u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
                }),
            "Reconstructed Compact pixels differ"
        );
        std::mem::swap(&mut self.pixels, &mut self.staging);
        Ok(())
    }
}
