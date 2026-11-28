//! Native presentation for the focused X11 controller. Draw only into our
//! owned pixmap/window. No capture, XTEST, global events or native grabs.
use crate::{
    capture::PixelFormat,
    geometry::{self, DisplayObservation},
};
use anyhow::{Context, Result, ensure};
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
    bytes: Vec<u8>,
    rows: usize,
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
            bytes: vec![0; usize::from(WIDTH) * usize::from(HEIGHT) * 4],
            rows,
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
        self.ready = false;
        let width = usize::from(WIDTH);
        for y in 0..usize::from(HEIGHT) {
            let row = &pixels[y * factor * size.0..(y * factor + 1) * size.0];
            for (x, p) in self.bytes[y * width * 4..(y + 1) * width * 4]
                .chunks_exact_mut(4)
                .enumerate()
            {
                p.copy_from_slice(&self.format.encode_rgb(row[x * factor]));
            }
        }
        let mut cookies = Vec::with_capacity(usize::from(HEIGHT).div_ceil(self.rows));
        for y in (0..usize::from(HEIGHT)).step_by(self.rows) {
            let rows = self.rows.min(usize::from(HEIGHT) - y);
            cookies.push(conn.send_request_checked(&x::PutImage {
                format: x::ImageFormat::ZPixmap,
                drawable: x::Drawable::Pixmap(self.pixmap),
                gc,
                width: WIDTH,
                height: rows as u16,
                dst_x: 0,
                dst_y: y as i16,
                left_pad: 0,
                depth: self.format.depth,
                data: &self.bytes[y * width * 4..(y + rows) * width * 4],
            }));
        }
        for cookie in cookies {
            conn.check_request(cookie)
                .context("X11 control image upload")?;
        }
        self.ready = true;
        self.repaint(conn, window, gc)
    }
    pub fn repaint(&self, conn: &Connection, window: x::Window, gc: x::Gcontext) -> Result<()> {
        if self.ready {
            conn.send_and_check_request(&x::CopyArea {
                src_drawable: x::Drawable::Pixmap(self.pixmap),
                dst_drawable: x::Drawable::Window(window),
                gc,
                src_x: 0,
                src_y: 0,
                dst_x: self.origin.0,
                dst_y: self.origin.1,
                width: WIDTH,
                height: HEIGHT,
            })?;
        }
        Ok(())
    }
    pub fn close(&self, conn: &Connection) {
        let _ = conn.send_and_check_request(&x::FreePixmap {
            pixmap: self.pixmap,
        });
    }
}
