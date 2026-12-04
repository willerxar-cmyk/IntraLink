//! Local-only edge indicator shown on a controlled CLIENT monitor.
//! Marked with `WDA_EXCLUDEFROMCAPTURE` so the person sitting in front of the
//! CLIENT sees the side icon clearly while the BASE stream never captures it.
use crate::physical::PhysicalDpi;
use anyhow::{Result, ensure};
use intralink_core::physical_edge::PhysicalScreen;
use std::{
    ffi::c_void,
    ptr::NonNull,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, POINT, SIZE},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP,
            HDC, HGDIOBJ, SelectObject,
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
            SetWindowDisplayAffinity, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
            WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::w,
};

const BADGE_W: usize = 44;
const BADGE_H: usize = 132;
const PULSE_INTERVAL: Duration = Duration::from_millis(120);

fn premul(alpha: u32, r: u32, g: u32, b: u32) -> u32 {
    let a = alpha.min(255);
    let pr = (r.min(255) * a) / 255;
    let pg = (g.min(255) * a) / 255;
    let pb = (b.min(255) * a) / 255;
    (a << 24) | (pr << 16) | (pg << 8) | pb
}

fn mini_glyph(ch: char) -> [u8; 7] {
    match ch {
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        _ => [0; 7],
    }
}

fn render_badge(pixels: &mut [u32], pulse: f32) {
    assert_eq!(pixels.len(), BADGE_W * BADGE_H);
    pixels.fill(0);

    let bg = premul(228, 16, 25, 35);
    let border = premul(245, 99, 221, 194);
    let radius = 12isize;

    for y in 0..BADGE_H {
        for x in 0..BADGE_W {
            let mut inside = true;
            let mut on_left_accent = x < 4;
            if x < radius as usize && y < radius as usize {
                let dx = radius - 1 - x as isize;
                let dy = radius - 1 - y as isize;
                inside = dx * dx + dy * dy <= radius * radius;
                on_left_accent = inside && dx * dx + dy * dy >= (radius - 4) * (radius - 4);
            } else if x < radius as usize && y >= BADGE_H - radius as usize {
                let dx = radius - 1 - x as isize;
                let dy = y as isize - (BADGE_H as isize - radius);
                inside = dx * dx + dy * dy <= radius * radius;
                on_left_accent = inside && dx * dx + dy * dy >= (radius - 4) * (radius - 4);
            }
            if inside {
                pixels[y * BADGE_W + x] = if on_left_accent { border } else { bg };
            }
        }
    }

    // Pulsing live dot near top
    let glow = 0.55 + 0.45 * pulse.clamp(0.0, 1.0);
    let dot_r = (99.0 * glow + 40.0 * (1.0 - glow)) as u32;
    let dot_g = (228.0 * glow + 150.0 * (1.0 - glow)) as u32;
    let dot_b = (194.0 * glow + 135.0 * (1.0 - glow)) as u32;
    let dot_color = premul(255, dot_r, dot_g, dot_b);
    let halo_color = premul((95.0 * glow) as u32, 99, 221, 194);
    let (cx, cy) = (23isize, 20isize);
    for y in 10..31usize {
        for x in 13..34usize {
            let dx = x as isize - cx;
            let dy = y as isize - cy;
            let d2 = dx * dx + dy * dy;
            if d2 <= 20 {
                pixels[y * BADGE_W + x] = dot_color;
            } else if d2 <= 49 {
                pixels[y * BADGE_W + x] = halo_color;
            }
        }
    }

    // Crisp pointer arrow icon in the middle-upper section
    let ink = premul(255, 239, 245, 250);
    let arrow: [&str; 14] = [
        "X...........",
        "XX..........",
        "XXX.........",
        "XXXX........",
        "XXXXX.......",
        "XXXXXX......",
        "XXXXXXX.....",
        "XXXXXXXX....",
        "XXXXXXXXX...",
        "XXXXX.......",
        "XX.XXX......",
        "X...XXX.....",
        ".....XXX....",
        "......XX....",
    ];
    for (ry, row) in arrow.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if ch == 'X' {
                let px = 17 + rx;
                let py = 38 + ry;
                if px < BADGE_W && py < BADGE_H {
                    pixels[py * BADGE_W + px] = ink;
                }
            }
        }
    }

    // Stacked "CTRL" label along the lower section
    let muted_ink = premul(245, 190, 212, 228);
    for (idx, ch) in ['C', 'T', 'R', 'L'].into_iter().enumerate() {
        let base_y = 62 + idx * 15;
        let base_x = 19;
        for (gy, mask) in mini_glyph(ch).into_iter().enumerate() {
            for gx in 0..5 {
                if mask & (1 << (4 - gx)) != 0 {
                    for sy in 0..2 {
                        for sx in 0..2 {
                            let px = base_x + gx * 2 + sx;
                            let py = base_y + gy * 2 + sy;
                            if px < BADGE_W && py < BADGE_H {
                                pixels[py * BADGE_W + px] = muted_ink;
                            }
                        }
                    }
                }
            }
        }
    }
}

struct BadgeSurface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: NonNull<u32>,
}

impl BadgeSurface {
    fn new() -> Result<Self> {
        // SAFETY: allocates a private memory DC; never reads desktop pixels.
        let dc = unsafe { CreateCompatibleDC(None) };
        ensure!(!dc.is_invalid(), "Could not allocate badge memory DC");
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: BADGE_W as i32,
                biHeight: -(BADGE_H as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: top-down 32-bit DIB section owned until DeleteObject.
        let bitmap = match unsafe {
            CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        } {
            Ok(bitmap) => bitmap,
            Err(error) => {
                // SAFETY: DC has no custom selected GDI object.
                let _ = unsafe { DeleteDC(dc) };
                return Err(error.into());
            }
        };
        let Some(bits) = NonNull::new(bits.cast::<u32>()) else {
            // SAFETY: release owned unselected bitmap and DC on failure.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                let _ = DeleteDC(dc);
            }
            anyhow::bail!("Missing badge DIB allocation");
        };
        // SAFETY: selects owned bitmap into owned memory DC.
        let old = unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) };
        if old.is_invalid() {
            // SAFETY: clean up owned GDI handles when selection fails.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                let _ = DeleteDC(dc);
            }
            anyhow::bail!("Could not select badge DIB");
        }
        Ok(Self {
            dc,
            bitmap,
            old,
            bits,
        })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: exclusive mutable access to BADGE_W * BADGE_H 32-bit pixels.
        unsafe { std::slice::from_raw_parts_mut(self.bits.as_ptr(), BADGE_W * BADGE_H) }
    }
}

impl Drop for BadgeSurface {
    fn drop(&mut self) {
        // SAFETY: restore original GDI object before deleting owned bitmap and DC.
        unsafe {
            let _ = SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct ControlBadge {
    hwnd: HWND,
    surface: BadgeSurface,
    shown: bool,
    started: Option<Instant>,
    last_paint: Option<Instant>,
}

impl ControlBadge {
    pub fn new() -> Result<Self> {
        let _dpi = PhysicalDpi::enter()?;
        let surface = BadgeSurface::new()?;
        // SAFETY: click-through, no-activate, toolwindow layered popup owned by this thread.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("IntraLink local control badge"),
                WS_POPUP,
                0,
                0,
                BADGE_W as i32,
                BADGE_H as i32,
                None,
                None,
                None,
                None,
            )
        }?;
        // SAFETY: exclude this owned HWND from Windows Graphics Capture / BitBlt
        // so only the physical CLIENT monitor displays the badge, never the BASE.
        if let Err(error) = unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) } {
            // SAFETY: destroy the newly created owned popup if capture exclusion is unsupported.
            let _ = unsafe { DestroyWindow(hwnd) };
            return Err(error.into());
        }
        Ok(Self {
            hwnd,
            surface,
            shown: false,
            started: None,
            last_paint: None,
        })
    }

    pub fn set_controlling(
        &mut self,
        active: bool,
        screen: PhysicalScreen,
        now: Instant,
    ) -> Result<()> {
        if !active {
            self.hide();
            return Ok(());
        }
        if self.started.is_none() {
            self.started = Some(now);
            self.last_paint = None;
        }
        self.poll(screen, now)
    }

    pub fn poll(&mut self, screen: PhysicalScreen, now: Instant) -> Result<()> {
        let Some(started) = self.started else {
            return Ok(());
        };
        if self
            .last_paint
            .is_some_and(|last| now.saturating_duration_since(last) < PULSE_INTERVAL)
        {
            return Ok(());
        }
        let _dpi = PhysicalDpi::enter()?;
        let phase = (now.saturating_duration_since(started).as_secs_f32() * 2.4).sin() * 0.5 + 0.5;
        render_badge(self.surface.pixels(), phase);

        let (ox, oy) = screen.origin();
        let (sw, sh) = screen.size();
        let position = POINT {
            x: ox + i32::from(sw) - BADGE_W as i32,
            y: oy + (i32::from(sh) - BADGE_H as i32) / 2,
        };
        let size = SIZE {
            cx: BADGE_W as i32,
            cy: BADGE_H as i32,
        };
        let zero = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: updates the owned layered window from the private premultiplied DIB.
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&position),
                Some(&size),
                Some(self.surface.dc),
                Some(&zero),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }?;
        if !self.shown {
            // SAFETY: shows the click-through badge at the right screen edge without stealing focus.
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    position.x,
                    position.y,
                    size.cx,
                    size.cy,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            }?;
            self.shown = true;
        }
        self.last_paint = Some(now);
        Ok(())
    }

    pub fn hide(&mut self) {
        self.started = None;
        self.last_paint = None;
        if self.shown {
            // SAFETY: hides the owned popup without altering focus.
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }
}

impl Drop for ControlBadge {
    fn drop(&mut self) {
        self.hide();
        // SAFETY: destroys the owned popup before dropping BadgeSurface.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_raster_uses_valid_premultiplied_alpha_and_pulses() {
        let mut a = vec![0u32; BADGE_W * BADGE_H];
        let mut b = vec![0u32; BADGE_W * BADGE_H];
        render_badge(&mut a, 0.0);
        render_badge(&mut b, 1.0);
        assert_ne!(a, b);
        assert_eq!(a[0], 0, "Top-left outer corner is rounded transparent");
        assert_ne!(
            a[(BADGE_H / 2) * BADGE_W + BADGE_W - 2],
            0,
            "Right edge is anchored solid"
        );
        for &px in &a {
            let alpha = px >> 24;
            assert!(((px >> 16) & 255) <= alpha);
            assert!(((px >> 8) & 255) <= alpha);
            assert!((px & 255) <= alpha);
        }
    }
}
