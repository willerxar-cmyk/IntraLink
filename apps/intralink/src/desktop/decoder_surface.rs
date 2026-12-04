//! Ordered workspace decode into immutable presentation surfaces.
use super::decoder::Decoder;
use anyhow::Result;
use intralink_core::{
    adaptive::{ViewProtocol, is_keyframe},
    desktop::VideoConfig,
    media::TILE_TAG,
};

impl Decoder {
    /// Ordered presentation path. Use region-aware recycling only when the
    /// previous decoded configuration is exact and the payload is a tile delta.
    pub(super) fn decode_surface(
        &mut self,
        config: VideoConfig,
        data: &[u8],
        surface: &mut intralink_core::presentation::PresentationSurface,
        sequence: usize,
        protocol: ViewProtocol,
    ) -> Result<()> {
        if data.first() == Some(&TILE_TAG) && self.can_apply_tiles(config) {
            surface.update_tiles(sequence, config, data)?;
            return Ok(());
        }
        let dimensions = (config.width() as usize, config.height() as usize);
        let decode =
            |pixels: &mut Vec<u32>| self.decode_into_protocol(config, data, pixels, protocol);
        if protocol.is_adaptive() && is_keyframe(config.mode(), data) {
            surface.update_keyframe(sequence, dimensions, decode)
        } else {
            surface.update(sequence, dimensions, decode)
        }
    }
}
