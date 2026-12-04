//! Native Windows notification-area (System Tray) icon and context menu.
//! Closing the main IntraLink window hides it to the tray; left-clicking the
//! tray icon reopens IntraLink, and right-clicking offers Open or Quit.
use anyhow::{Result, ensure};
use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{
        Once,
        atomic::{AtomicU8, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateCompatibleDC,
            CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HGDIOBJ,
        },
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
                DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
                GetCursorPos, GetWindowLongPtrW, HICON, ICONINFO, MF_SEPARATOR, MF_STRING, MSG,
                PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassExW, SetForegroundWindow,
                SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
                TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL,
                WM_RBUTTONUP, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

const WM_TRAYICON: u32 = WM_APP + 0x42;
const CMD_OPEN: usize = 1001;
const CMD_EXIT: usize = 1002;
const ACTION_NONE: u8 = 0;
const ACTION_OPEN: u8 = 1;
const ACTION_EXIT: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Exit,
}

static REGISTER_CLASS: Once = Once::new();

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAYICON {
        // SAFETY: reads the AtomicU8 pointer stored in GWLP_USERDATA while SystemTray is alive.
        let slot_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const AtomicU8;
        if !slot_ptr.is_null() {
            // SAFETY: slot_ptr points to the heap-pinned AtomicU8 owned by SystemTray.
            let slot = unsafe { &*slot_ptr };
            let event = (lparam.0 as u32) & 0xffff;
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    slot.store(ACTION_OPEN, Ordering::Release);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    // SAFETY: creates a temporary Win32 popup menu, tracks one synchronous selection, and destroys it.
                    unsafe {
                        if let Ok(menu) = CreatePopupMenu() {
                            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, w!("Abrir IntraLink"));
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Fechar IntraLink"));
                            let mut pt = POINT::default();
                            let _ = GetCursorPos(&mut pt);
                            let _ = SetForegroundWindow(hwnd);
                            let cmd = TrackPopupMenu(
                                menu,
                                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                Some(0),
                                hwnd,
                                None,
                            );
                            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                            let _ = DestroyMenu(menu);
                            match cmd.0 as usize {
                                CMD_OPEN => slot.store(ACTION_OPEN, Ordering::Release),
                                CMD_EXIT => slot.store(ACTION_EXIT, Ordering::Release),
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        return LRESULT(0);
    }
    // SAFETY: delegates unhandled messages to the standard OS window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn build_tray_icon() -> Result<HICON> {
    const SIDE: usize = 32;
    // SAFETY: creates a temporary memory DC for icon bitmap allocation.
    let dc = unsafe { CreateCompatibleDC(None) };
    ensure!(!dc.is_invalid(), "Could not allocate tray icon DC");
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIDE as i32,
            biHeight: -(SIDE as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: allocates a 32x32 32-bit ARGB DIB section.
    let color_bmp =
        match unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) } {
            Ok(bmp) => bmp,
            Err(err) => {
                // SAFETY: deletes temporary DC on failure.
                let _ = unsafe { DeleteDC(dc) };
                return Err(err.into());
            }
        };
    // SAFETY: temporary DC is no longer needed once DIB section exists.
    let _ = unsafe { DeleteDC(dc) };

    let Some(ptr) = NonNull::new(bits.cast::<u32>()) else {
        // SAFETY: deletes owned DIB section if pointer is unexpectedly null.
        let _ = unsafe { DeleteObject(HGDIOBJ(color_bmp.0)) };
        anyhow::bail!("Missing tray icon bitmap bits");
    };
    // SAFETY: fills the owned 32x32 pixel slice before creating the HICON.
    let pixels = unsafe { std::slice::from_raw_parts_mut(ptr.as_ptr(), SIDE * SIDE) };
    paint_icon_pixels(pixels);

    let mask_bytes = [0u8; (SIDE * SIDE) / 8];
    // SAFETY: creates a 32x32 1bpp mask bitmap from stack-allocated zeroed bytes.
    let mask_bmp = unsafe {
        CreateBitmap(
            SIDE as i32,
            SIDE as i32,
            1,
            1,
            Some(mask_bytes.as_ptr().cast()),
        )
    };
    if mask_bmp.is_invalid() {
        // SAFETY: deletes color DIB on mask allocation failure.
        let _ = unsafe { DeleteObject(HGDIOBJ(color_bmp.0)) };
        anyhow::bail!("Could not create tray mask bitmap");
    }

    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    // SAFETY: creates an owned HICON copying both bitmaps.
    let icon_res = unsafe { CreateIconIndirect(&icon_info) };
    // SAFETY: CreateIconIndirect copies the bitmaps, so both temporary GDI bitmaps must be deleted now.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
    }
    Ok(icon_res?)
}

fn paint_icon_pixels(pixels: &mut [u32]) {
    pixels.fill(0);
    let bg = 0xff10_1923u32;
    let accent = 0xff63_ddc2u32;
    let ink = 0xffef_f5fau32;
    for y in 2..30usize {
        for x in 2..30usize {
            let corner = |cx: isize, cy: isize| {
                let dx = x as isize - cx;
                let dy = y as isize - cy;
                dx * dx + dy * dy
            };
            let d2 = if x < 8 && y < 8 {
                Some(corner(8, 8))
            } else if x >= 24 && y < 8 {
                Some(corner(23, 8))
            } else if x < 8 && y >= 24 {
                Some(corner(8, 23))
            } else if x >= 24 && y >= 24 {
                Some(corner(23, 23))
            } else {
                None
            };
            if let Some(d2) = d2 {
                if d2 > 36 {
                    continue;
                }
                pixels[y * 32 + x] = if d2 >= 20 { accent } else { bg };
            } else if x <= 3 || x >= 28 || y <= 3 || y >= 28 {
                pixels[y * 32 + x] = accent;
            } else {
                pixels[y * 32 + x] = bg;
            }
        }
    }
    // Crisp "IL" monogram inside the rounded badge
    for y in 9..23usize {
        for x in 9..13usize {
            pixels[y * 32 + x] = accent;
        }
        for x in 16..20usize {
            pixels[y * 32 + x] = ink;
        }
    }
    for y in 19..23usize {
        for x in 16..24usize {
            pixels[y * 32 + x] = ink;
        }
    }
}

pub struct SystemTray {
    hwnd: HWND,
    icon: HICON,
    nid: NOTIFYICONDATAW,
    action: Box<AtomicU8>,
}

impl SystemTray {
    pub fn new(tooltip: &str) -> Result<Self> {
        let class_name = w!("IntraLinkTrayHostWindow");
        REGISTER_CLASS.call_once(|| {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(tray_wnd_proc),
                lpszClassName: class_name,
                ..Default::default()
            };
            // SAFETY: registers the local window class once for this process.
            let _ = unsafe { RegisterClassExW(&wc) };
        });

        let action = Box::new(AtomicU8::new(ACTION_NONE));
        // SAFETY: creates a hidden 0x0 popup window to receive Shell_NotifyIconW callbacks.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                w!("IntraLink Tray Host"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }?;
        // SAFETY: stores the address of the heap-allocated AtomicU8 before notifications start.
        unsafe {
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*action as *const AtomicU8) as isize);
        }

        let icon = match build_tray_icon() {
            Ok(icon) => icon,
            Err(err) => {
                // SAFETY: cleans up hidden window if icon creation fails.
                let _ = unsafe { DestroyWindow(hwnd) };
                return Err(err);
            }
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: icon,
            ..Default::default()
        };
        let tip_cap = nid.szTip.len() - 1;
        for (dst, ch) in nid
            .szTip
            .iter_mut()
            .take(tip_cap)
            .zip(tooltip.encode_utf16())
        {
            *dst = ch;
        }

        // SAFETY: registers the notification icon for the owned hidden window.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        if !added.as_bool() {
            // SAFETY: destroys owned icon and window if tray registration is unavailable.
            unsafe {
                let _ = DestroyIcon(icon);
                let _ = DestroyWindow(hwnd);
            }
            anyhow::bail!("Notification area unavailable");
        }

        Ok(Self {
            hwnd,
            icon,
            nid,
            action,
        })
    }

    pub fn poll(&mut self) -> Option<TrayAction> {
        let mut msg = MSG::default();
        // SAFETY: pumps queued messages strictly for the owned hidden tray window.
        unsafe {
            while PeekMessageW(&mut msg, Some(self.hwnd), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        match self.action.swap(ACTION_NONE, Ordering::AcqRel) {
            ACTION_OPEN => Some(TrayAction::Open),
            ACTION_EXIT => Some(TrayAction::Exit),
            _ => None,
        }
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        // SAFETY: unregisters GWLP_USERDATA, removes the tray icon, and frees owned window and icon.
        unsafe {
            let _ = SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.nid);
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyIcon(self.icon);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_pixels_have_rounded_transparent_corners_and_monogram() {
        let mut pixels = vec![0u32; 32 * 32];
        paint_icon_pixels(&mut pixels);
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[31], 0);
        assert!(pixels.contains(&0xff63_ddc2));
        assert!(pixels.contains(&0xffef_f5fa));
    }
}
