//! Bound, demand-driven native X11 root capture. No xcap monitor fallback,
//! no XTEST, no cursor/global hook. Decode only checked native visual formats.
use crate::{
    ClientGrant, Lane,
    geometry::{self, DisplayObservation},
    native::require_local_x11,
};
use anyhow::{Context, Result, ensure};
use intralink_core::display_geometry::Display;
use xcb::{Connection, Extension, randr, x};

const MAX_PIXELS: u64 = 33_177_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PixelFormat {
    order: x::ImageOrder,
    shifts: [u32; 3],
    pub(crate) depth: u8,
    visual: x::Visualid,
}
impl PixelFormat {
    fn new(
        order: x::ImageOrder,
        depth: u8,
        visual: x::Visualid,
        masks: [u32; 3],
        bits: u8,
        pad: u8,
    ) -> Result<Self> {
        ensure!(
            matches!(depth, 24 | 32) && bits == 32 && pad == 32,
            "Unsupported X11 root pixmap format (requires 32bpp TrueColor)"
        );
        ensure!(
            masks[0] & masks[1] == 0 && masks[0] & masks[2] == 0 && masks[1] & masks[2] == 0,
            "Overlapping native channel masks"
        );
        let mut shifts = [0; 3];
        for (i, mask) in masks.into_iter().enumerate() {
            let shift = mask.trailing_zeros();
            ensure!(
                shift <= 24 && mask == 0xff_u32 << shift,
                "Unsupported native channel mask"
            );
            shifts[i] = shift;
        }
        Ok(Self {
            order,
            shifts,
            depth,
            visual,
        })
    }
    pub(crate) fn read(setup: &x::Setup, screen: &x::Screen) -> Result<Self> {
        let depth = screen.root_depth();
        let visual = screen
            .allowed_depths()
            .find(|d| d.depth() == depth)
            .context("Missing root depth")?;
        let visual = visual
            .visuals()
            .iter()
            .find(|v| v.visual_id() == screen.root_visual())
            .context("Missing root visual")?;
        ensure!(
            visual.class() == x::VisualClass::TrueColor,
            "X11 root is not TrueColor"
        );
        let format = setup
            .pixmap_formats()
            .iter()
            .find(|f| f.depth() == depth)
            .context("Missing root pixmap format")?;
        Self::new(
            setup.image_byte_order(),
            depth,
            screen.root_visual(),
            [visual.red_mask(), visual.green_mask(), visual.blue_mask()],
            format.bits_per_pixel(),
            format.scanline_pad(),
        )
    }
    pub(crate) fn encode_rgb(self, rgb: u32) -> [u8; 4] {
        let [r, g, b] = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255];
        let pixel = (r << self.shifts[0]) | (g << self.shifts[1]) | (b << self.shifts[2]);
        match self.order {
            x::ImageOrder::LsbFirst => pixel.to_le_bytes(),
            x::ImageOrder::MsbFirst => pixel.to_be_bytes(),
        }
    }
    /// Pack one already-validated source row into the native 32-bit visual.
    /// Select the common RGB mask/byte order once per row. The fourth
    /// byte is always zero, even if the input canvas carries alpha.
    pub(crate) fn encode_row(self, source: &[u32], factor: usize, out: &mut [[u8; 4]]) {
        debug_assert!(matches!(factor, 1 | 2));
        debug_assert_eq!(source.len(), out.len() * factor);
        match (self.shifts, self.order) {
            ([16, 8, 0], x::ImageOrder::LsbFirst) => {
                for (dest, &rgb) in out.iter_mut().zip(source.iter().step_by(factor)) {
                    *dest = (rgb & 0x00ff_ffff).to_le_bytes();
                }
            }
            ([16, 8, 0], x::ImageOrder::MsbFirst) => {
                for (dest, &rgb) in out.iter_mut().zip(source.iter().step_by(factor)) {
                    *dest = (rgb & 0x00ff_ffff).to_be_bytes();
                }
            }
            _ => {
                for (dest, &rgb) in out.iter_mut().zip(source.iter().step_by(factor)) {
                    *dest = self.encode_rgb(rgb);
                }
            }
        }
    }
    fn decode(self, bytes: &[u8], size: (u16, u16), out: &mut Vec<u8>) -> Result<()> {
        let expected = byte_count(size)?;
        ensure!(
            bytes.len() == expected,
            "Unexpected X11 image stride or payload size"
        );
        out.resize(expected, 0);
        for (source, dest) in bytes.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
            let p: [u8; 4] = source.try_into().expect("exact four bytes");
            let value = match self.order {
                x::ImageOrder::LsbFirst => u32::from_le_bytes(p),
                x::ImageOrder::MsbFirst => u32::from_be_bytes(p),
            };
            for (i, shift) in self.shifts.into_iter().enumerate() {
                dest[i] = (value >> shift) as u8;
            }
            dest[3] = 255;
        }
        Ok(())
    }
}
fn byte_count((w, h): (u16, u16)) -> Result<usize> {
    let pixels = u64::from(w) * u64::from(h);
    ensure!(
        w > 0 && h > 0 && pixels <= MAX_PIXELS,
        "Unsupported bound X11 capture size"
    );
    Ok((pixels * 4) as usize)
}

/// Owns a read-only connection to exactly the locally approved X server and
/// root. Construct only after a pinned capture demand. No pixel read at open.
pub struct NativeCapture {
    conn: Connection,
    root: x::Window,
    format: PixelFormat,
    observed: DisplayObservation,
    grant: ClientGrant,
}
impl NativeCapture {
    pub fn open(observed: DisplayObservation, grant: ClientGrant) -> Result<Self> {
        grant.check(Lane::Screen, observed)?;
        let name = require_local_x11()?;
        let (conn, index) =
            Connection::connect_with_extensions(Some(&name), &[Extension::RandR], &[])?;
        geometry::reject_xwayland(&conn)?;
        geometry::require_randr(&conn)?;
        let setup = conn.get_setup();
        ensure!(setup.roots().count() == 1, "Multiple X11 roots unsupported");
        let screen = setup
            .roots()
            .nth(index as usize)
            .context("Missing X11 root")?;
        let root = screen.root();
        let format = PixelFormat::read(setup, screen)?;
        byte_count((observed.display.width, observed.display.height))?;
        conn.send_and_check_request(&randr::SelectInput {
            window: root,
            enable: randr::NotifyMask::SCREEN_CHANGE
                | randr::NotifyMask::CRTC_CHANGE
                | randr::NotifyMask::OUTPUT_CHANGE,
        })?;
        let result = Self {
            conn,
            root,
            format,
            observed,
            grant,
        };
        result.verify()?;
        Ok(result)
    }
    pub fn display(&self) -> Display {
        self.observed.display
    }
    pub fn verify(&self) -> Result<()> {
        self.grant.check(Lane::Screen, self.observed)?;
        self.grant.verify_window(&self.conn)?;
        for _ in 0..128 {
            let Some(event) = self.conn.poll_for_event()? else {
                ensure!(
                    geometry::read(&self.conn, self.root)? == self.observed,
                    "Bound X11 capture geometry changed"
                );
                self.grant.check(Lane::Screen, self.observed)?;
                return Ok(());
            };
            ensure!(
                !matches!(event, xcb::Event::RandR(_)),
                "RandR changed during bound capture"
            );
        }
        anyhow::bail!("Bound X11 capture event limit exceeded")
    }
    /// A checked reply from the approved root, with exact native visual and
    /// geometry validated before and after. Never publish a revoked sample.
    pub fn capture_rgba(&self, out: &mut Vec<u8>) -> Result<()> {
        self.verify()?;
        let size = (self.observed.display.width, self.observed.display.height);
        let reply = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::GetImage {
                format: x::ImageFormat::ZPixmap,
                drawable: x::Drawable::Window(self.root),
                x: 0,
                y: 0,
                width: size.0,
                height: size.1,
                plane_mask: u32::MAX,
            }))?;
        ensure!(
            reply.depth() == self.format.depth && reply.visual() == self.format.visual,
            "X11 root visual changed"
        );
        self.format.decode(reply.data(), size, out)?;
        self.verify()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visual_row_packing_matches_scalar_masks_endian_and_sampling() -> Result<()> {
        let source = [0xff12_3456, 0x009a_bcde, 0x80ff_0001, 0x1234_5678];
        for order in [x::ImageOrder::LsbFirst, x::ImageOrder::MsbFirst] {
            for masks in [
                [0xff0000, 0xff00, 0xff],
                [0xff, 0xff00, 0xff0000],
                [0xff000000, 0xff, 0xff0000],
            ] {
                let format = PixelFormat::new(order, 24, 0, masks, 32, 32)?;
                for factor in [1, 2] {
                    let mut row = vec![[0xff; 4]; source.len() / factor];
                    format.encode_row(&source, factor, &mut row);
                    let expected = source
                        .iter()
                        .step_by(factor)
                        .map(|&pixel| format.encode_rgb(pixel))
                        .collect::<Vec<_>>();
                    assert_eq!(row, expected);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn decode_checks_real_channel_masks_endian_and_size() -> Result<()> {
        let mut out = Vec::new();
        for (order, bytes) in [
            (x::ImageOrder::LsbFirst, [0x33, 0x22, 0x11, 0]),
            (x::ImageOrder::MsbFirst, [0, 0x11, 0x22, 0x33]),
        ] {
            let f = PixelFormat::new(order, 24, 0, [0xff0000, 0xff00, 0xff], 32, 32)?;
            f.decode(&bytes, (1, 1), &mut out)?;
            assert_eq!(out, [0x11, 0x22, 0x33, 255]);
            assert!(f.decode(&bytes[..3], (1, 1), &mut out).is_err());
            let swapped = PixelFormat::new(order, 24, 0, [0xff, 0xff00, 0xff0000], 32, 32)?;
            swapped.decode(&bytes, (1, 1), &mut out)?;
            assert_eq!(out, [0x33, 0x22, 0x11, 255]);
        }
        assert!(
            PixelFormat::new(
                x::ImageOrder::LsbFirst,
                24,
                0,
                [0xff, 0xff, 0xff0000],
                32,
                32
            )
            .is_err()
        );
        assert!(byte_count((16384, 16384)).is_err());
        Ok(())
    }
}
