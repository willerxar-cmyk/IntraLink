//! Native presentation for the focused X11 controller. Draw only into our
//! owned pixmap/window. No capture, XTEST, global events or native grabs.
use crate::{
    capture::PixelFormat,
    geometry::{self, DisplayObservation},
};
use anyhow::{Context, Result, ensure};
use intralink_core::overview::Rect;
use std::time::{Duration, Instant};
use xcb::{Connection, x};

pub(crate) const WIDTH: u16 = 960;
pub(crate) const HEIGHT: u16 = 540;
const REFRESH: Duration = Duration::from_millis(250);
const MAX_STRIP: usize = 256 * 1024;

pub(super) struct VisualFrame {
    pixmap: x::Pixmap,
    format: PixelFormat,
    observed: DisplayObservation,
    last_check: Instant,
    ready: bool,
    pixels: Vec<[u8; 4]>,
    request_limit: usize,
    origin: (i16, i16),
}
impl VisualFrame {
    pub fn open(
        conn: &Connection,
        window: x::Window,
        screen: &x::Screen,
        observed: DisplayObservation,
        origin: (i16, i16),
    ) -> Result<Self> {
        let format = PixelFormat::read(conn.get_setup(), screen)?;
        let pixmap = conn.generate_id();
        let limit = (conn.get_maximum_request_length() as usize)
            .saturating_mul(4)
            .saturating_sub(64)
            .min(MAX_STRIP);
        let rows = limit / (usize::from(WIDTH) * 4);
        ensure!(rows > 0, "X11 native image request limit too small");
        conn.send_and_check_request(&x::CreatePixmap {
            depth: format.depth,
            pid: pixmap,
            drawable: x::Drawable::Window(window),
            width: WIDTH,
            height: HEIGHT,
        })?;
        Ok(Self {
            pixmap,
            format,
            observed,
            last_check: Instant::now(),
            ready: false,
            pixels: vec![[0; 4]; usize::from(WIDTH) * usize::from(HEIGHT)],
            request_limit: limit,
            origin,
        })
    }

    /// The local display must remain the same approved native X11 root.
    pub fn verify(&mut self, conn: &Connection, root: x::Window) -> Result<()> {
        if self.last_check.elapsed() >= REFRESH {
            ensure!(
                geometry::read(conn, root)? == self.observed,
                "Local X11 controller geometry changed"
            );
            self.last_check = Instant::now();
        }
        Ok(())
    }

    /// Copy a complete checked image from the offscreen pixmap. A partially
    /// uploaded image is never presented as a valid control surface.
    pub fn present(
        &mut self,
        conn: &Connection,
        window: x::Window,
        gc: x::Gcontext,
        pixels: &[u32],
        size: (usize, usize),
    ) -> Result<()> {
        let factor = match size {
            (960, 540) => 1,
            (1920, 1080) => 2,
            _ => anyhow::bail!("Unsupported X11 control canvas dimensions"),
        };
        ensure!(pixels.len() == size.0 * size.1, "Malformed control canvas");
        self.upload(conn, gc, pixels, factor, full_region())?;
        self.repaint(conn, window, gc)
    }

    /// Update a decorative rectangle of the existing complete native-size
    /// canvas. No change of geometry, focus, or input authority. An
    /// unsuccessful upload invalidates the pixmap instead of repainting it.
    pub fn present_region(
        &mut self,
        conn: &Connection,
        window: x::Window,
        gc: x::Gcontext,
        pixels: &[u32],
        region: Rect,
    ) -> Result<()> {
        ensure!(
            self.ready,
            "Present a complete X11 canvas before partial updates"
        );
        ensure!(
            pixels.len() == usize::from(WIDTH) * usize::from(HEIGHT),
            "Malformed native control canvas"
        );
        ensure!(
            valid_region(region),
            "X11 control update lies outside the canvas"
        );
        self.upload(conn, gc, pixels, 1, region)?;
        self.copy_region(conn, window, gc, region)
    }

    fn upload(
        &mut self,
        conn: &Connection,
        gc: x::Gcontext,
        pixels: &[u32],
        factor: usize,
        region: Rect,
    ) -> Result<()> {
        let stride = usize::from(WIDTH) * factor;
        let rows_per_request = self.request_limit / (region.w * 4);
        ensure!(
            rows_per_request > 0,
            "X11 native image request limit too small"
        );
        self.ready = false;
        // The staging allocation is shared by full and partial uploads.
        // Pack only the actual dirty rows, not a second full-size image.
        for y in 0..region.h {
            let start = (region.y + y) * factor * stride + region.x * factor;
            let row = &pixels[start..start + region.w * factor];
            self.format.encode_row(
                row,
                factor,
                &mut self.pixels[y * region.w..(y + 1) * region.w],
            );
        }
        let mut cookies = Vec::with_capacity(region.h.div_ceil(rows_per_request));
        for y in (0..region.h).step_by(rows_per_request) {
            let rows = rows_per_request.min(region.h - y);
            cookies.push(conn.send_request_checked(&x::PutImage {
                format: x::ImageFormat::ZPixmap,
                drawable: x::Drawable::Pixmap(self.pixmap),
                gc,
                width: region.w as u16,
                height: rows as u16,
                dst_x: region.x as i16,
                dst_y: (region.y + y) as i16,
                left_pad: 0,
                depth: self.format.depth,
                data: self.pixels[y * region.w..(y + rows) * region.w].as_flattened(),
            }));
        }
        for cookie in cookies {
            conn.check_request(cookie)
                .context("X11 control image upload")?;
        }
        self.ready = true;
        Ok(())
    }
    pub fn repaint(&self, conn: &Connection, window: x::Window, gc: x::Gcontext) -> Result<()> {
        if self.ready {
            self.copy_region(conn, window, gc, full_region())?;
        }
        Ok(())
    }
    fn copy_region(
        &self,
        conn: &Connection,
        window: x::Window,
        gc: x::Gcontext,
        region: Rect,
    ) -> Result<()> {
        conn.send_and_check_request(&x::CopyArea {
            src_drawable: x::Drawable::Pixmap(self.pixmap),
            dst_drawable: x::Drawable::Window(window),
            gc,
            src_x: region.x as i16,
            src_y: region.y as i16,
            dst_x: self
                .origin
                .0
                .checked_add(region.x as i16)
                .context("Visual x overflow")?,
            dst_y: self
                .origin
                .1
                .checked_add(region.y as i16)
                .context("Visual y overflow")?,
            width: region.w as u16,
            height: region.h as u16,
        })?;
        Ok(())
    }
    pub fn close(&self, conn: &Connection) {
        let _ = conn.send_and_check_request(&x::FreePixmap {
            pixmap: self.pixmap,
        });
    }
}

fn full_region() -> Rect {
    Rect {
        x: 0,
        y: 0,
        w: usize::from(WIDTH),
        h: usize::from(HEIGHT),
    }
}

fn valid_region(region: Rect) -> bool {
    region.w > 0
        && region.h > 0
        && region
            .x
            .checked_add(region.w)
            .is_some_and(|end| end <= usize::from(WIDTH))
        && region
            .y
            .checked_add(region.h)
            .is_some_and(|end| end <= usize::from(HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_visual_regions_reject_empty_outside_and_overflow() {
        assert!(valid_region(full_region()));
        assert!(valid_region(Rect {
            x: 959,
            y: 539,
            w: 1,
            h: 1
        }));
        assert!(!valid_region(Rect {
            x: 959,
            y: 539,
            w: 2,
            h: 1
        }));
        assert!(!valid_region(Rect {
            x: 0,
            y: 0,
            w: 0,
            h: 1
        }));
        assert!(!valid_region(Rect {
            x: 0,
            y: usize::MAX,
            w: 1,
            h: 2
        }));
    }
}
