//! Read-only physical cursor and primary monitor metadata, using a scoped
//! per-monitor DPI context. No hooks, clipping, key state, or cursor warps.
use anyhow::{Result, ensure};
use intralink_core::physical_edge::PhysicalScreen;
use windows::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            SetThreadDpiAwarenessContext,
        },
        WindowsAndMessaging::{
            GetPhysicalCursorPos, GetSystemMetrics, MONITORINFOF_PRIMARY, SM_CMONITORS,
        },
    },
};

/// A DPI change is strictly scoped to a synchronous call on this thread.
/// Do not keep this guard across an await or transfer it to another thread.
pub(crate) struct PhysicalDpi(DPI_AWARENESS_CONTEXT);
impl PhysicalDpi {
    pub(crate) fn enter() -> Result<Self> {
        // SAFETY: changes only the calling thread's DPI context, restored by Drop.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // The DPI_UNAWARE pseudohandle is -1 and is valid here; only NULL
        // means failure for SetThreadDpiAwarenessContext.
        ensure!(!previous.0.is_null(), "Physical DPI context unavailable");
        Ok(Self(previous))
    }
}
impl Drop for PhysicalDpi {
    fn drop(&mut self) {
        // SAFETY: restore the valid context returned by the same thread's call.
        let restored = unsafe { SetThreadDpiAwarenessContext(self.0) };
        debug_assert!(
            !restored.0.is_null(),
            "Failed to restore thread DPI context"
        );
    }
}

/// Create or query native resources synchronously using physical DPI.
pub fn with_physical_dpi<T>(operation: impl FnOnce() -> Result<T>) -> Result<T> {
    let _dpi = PhysicalDpi::enter()?;
    operation()
}

/// Primary monitor physical pixel rectangle regardless of total monitor count.
pub fn primary_monitor_bounds() -> Result<PhysicalScreen> {
    let _dpi = PhysicalDpi::enter()?;
    // SAFETY: a value POINT and documented primary-monitor selection flag.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    ensure!(!monitor.is_invalid(), "No physical primary monitor");
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    ensure!(
        // SAFETY: monitor handle and initialized MONITORINFO are valid for this call.
        unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool(),
        "Physical monitor query failed"
    );
    ensure!(
        info.dwFlags & MONITORINFOF_PRIMARY != 0,
        "Expected primary monitor"
    );
    let rect = info.rcMonitor;
    let width = rect
        .right
        .checked_sub(rect.left)
        .ok_or_else(|| anyhow::anyhow!("Invalid physical width"))?
        .try_into()?;
    let height = rect
        .bottom
        .checked_sub(rect.top)
        .ok_or_else(|| anyhow::anyhow!("Invalid physical height"))?
        .try_into()?;
    PhysicalScreen::new(rect.left, rect.top, width, height)
        .ok_or_else(|| anyhow::anyhow!("Unsupported physical monitor geometry"))
}

/// For now refuse multi-monitor local desktops: an OS neighbor must never
/// be confused with a remote target at the same physical edge.
pub fn physical_primary() -> Result<PhysicalScreen> {
    let _dpi = PhysicalDpi::enter()?;
    // SAFETY: read-only system metrics, no window handles or borrowed pointers.
    ensure!(
        // SAFETY: read-only count of monitors on the current desktop.
        unsafe { GetSystemMetrics(SM_CMONITORS) } == 1,
        "Physical-edge preview requires exactly one local monitor"
    );
    primary_monitor_bounds()
}

/// Read-only visibility check for an existing, caller-owned UI indicator.
/// A minimized or destroyed indicator must stop the local diagnostic.
pub fn indicator_visible(handle: usize) -> bool {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{IsIconic, IsWindow, IsWindowVisible},
    };
    if handle == 0 {
        return false;
    }
    let hwnd = HWND(handle as *mut std::ffi::c_void);
    // SAFETY: these read-only APIs accept a window handle value; IsWindow
    // rejects an invalid handle before the other queries.
    unsafe {
        IsWindow(Some(hwnd)).as_bool()
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
    }
}

/// Fail closed if the caller-owned window is not on the desktop currently
/// receiving local input (for example the secure desktop while locked).
/// This is a sampled local guard, not an atomic OS/transport guarantee.
pub fn indicator_on_input_desktop(handle: usize) -> bool {
    use windows::Win32::{
        Foundation::{HANDLE, HWND},
        System::StationsAndDesktops::{GetThreadDesktop, GetUserObjectInformationW, UOI_IO},
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    };
    if !indicator_visible(handle) {
        return false;
    }
    let hwnd = HWND(handle as *mut std::ffi::c_void);
    // SAFETY: the read-only queries use the caller-owned window. The thread
    // desktop is borrowed; Windows forbids closing it. The BOOL output is
    // initialized and its exact writable size is provided to the OS.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, None);
        if thread == 0 {
            return false;
        }
        let Ok(desktop) = GetThreadDesktop(thread) else {
            return false;
        };
        let mut receiving = windows::core::BOOL(0);
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_IO,
            Some((&mut receiving as *mut windows::core::BOOL).cast()),
            std::mem::size_of::<windows::core::BOOL>() as u32,
            None,
        )
        .is_ok()
            && receiving.as_bool()
    }
}

pub fn physical_cursor() -> Result<(i32, i32)> {
    let mut point = POINT::default();
    // SAFETY: a writable initialized POINT, valid for the synchronous call.
    unsafe { GetPhysicalCursorPos(&mut point) }?;
    Ok((point.x, point.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the local Windows interactive desktop"]
    fn native_physical_monitor_and_cursor_can_be_read_without_input() -> Result<()> {
        use windows::Win32::UI::HiDpi::{
            AreDpiAwarenessContextsEqual, GetThreadDpiAwarenessContext,
        };
        // SAFETY: reads the calling thread's DPI context only.
        let before = unsafe { GetThreadDpiAwarenessContext() };
        let screen = physical_primary()?;
        let cursor = physical_cursor()?;
        // SAFETY: comparing two DPI contexts returned by the same thread.
        assert!(
            // SAFETY: query and compare DPI contexts on the same thread.
            unsafe { AreDpiAwarenessContextsEqual(before, GetThreadDpiAwarenessContext()) }
                .as_bool()
        );
        ensure!(
            screen.offset(cursor).is_some(),
            "Pointer not on the single interactive monitor"
        );
        println!(
            "NATIVE_PHYSICAL_READ_PASS size={:?}; DPI context restored; no pointer data logged",
            screen.size()
        );
        Ok(())
    }
}
