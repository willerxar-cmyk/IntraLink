//! Read-only RandR observation for an explicit native-pixel input/3 session.
//! The X11 root coordinate system is not a toolkit's logical/UI scale.
//! Only verified one-to-one scanout geometry is admitted; no DPI guesses.
use anyhow::{Context, Result, ensure};
use intralink_core::display_geometry::Display;
use xcb::{Connection, Extension, Xid, randr, render, x};

/// A snapshot of the single output covering the root. XIDs and timestamps
/// describe the current X server/session, not a persistent hardware identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayObservation {
    pub monitor: u32,
    pub display: Display,
    pub explicit_primary: bool,
    /// RandR output-reported millimeters, absent when the server does not
    /// supply both dimensions. Not an effective OS or toolkit scale.
    pub millimeters: Option<(u32, u32)>,
    root: u32,
    crtc: u32,
    mode: u32,
    monitor_atom: u32,
    primary_output: u32,
    monitor_primary: bool,
    timestamp: u32,
    config_timestamp: u32,
}

impl DisplayObservation {
    pub fn describe(self) -> String {
        let d = self.display;
        let primary = if self.explicit_primary {
            "declared primary"
        } else {
            "sole active output"
        };
        let size = self.millimeters.map_or_else(
            || "not reported".to_owned(),
            |(w, h)| format!("{w} x {h} mm (output-reported)"),
        );
        format!(
            "RandR output {} ({primary})\nRoot pixels: {}x{}; clockwise rotation: {} degrees\nNative root-to-mode coordinate scale: {}% (verified identity transform; toolkit DPI/scale not asserted)\nPhysical size: {size}",
            self.monitor, d.width, d.height, d.rotation, d.scale
        )
    }
}

fn clockwise(rotation_bits: u32) -> Result<u16> {
    // RandR encodes counterclockwise rotations. The protocol's field is
    // clockwise and oriented dimensions already reflect the rotation.
    Ok(match rotation_bits {
        1 => 0,
        2 => 270,
        4 => 180,
        8 => 90,
        _ => anyhow::bail!("Reflected, mixed or unknown RandR orientation"),
    })
}

fn identity(t: &render::Transform) -> bool {
    let unit = 1 << 16; // RandR Render FIXED: signed 16.16
    [
        t.matrix11, t.matrix12, t.matrix13, t.matrix21, t.matrix22, t.matrix23, t.matrix31,
        t.matrix32, t.matrix33,
    ] == [unit, 0, 0, 0, unit, 0, 0, 0, unit]
}

fn native_display(
    root: (u16, u16),
    mode: (u16, u16),
    rotation_bits: u32,
    current_identity: bool,
    pending_identity: bool,
    panning: (u16, u16),
) -> Result<Display> {
    ensure!(
        current_identity && pending_identity,
        "Nonidentity RandR transform: native pixel binding unsupported"
    );
    ensure!(
        panning == (0, 0),
        "RandR panning is not supported by native pixel binding"
    );
    let rotation = clockwise(rotation_bits)?;
    let oriented = if matches!(rotation, 90 | 270) {
        (mode.1, mode.0)
    } else {
        mode
    };
    ensure!(
        root == oriented,
        "Scanout mode and oriented root dimensions disagree"
    );
    // This is the measured identity of the native pixel coordinate system,
    // NOT a claim of 96 DPI or 100% application UI scale.
    let d = Display {
        width: root.0,
        height: root.1,
        scale: 100,
        rotation,
    };
    ensure!(
        (500..=16384).contains(&d.width)
            && (160..=16384).contains(&d.height)
            && d.logical().is_some(),
        "Unsupported bound X11 dimensions"
    );
    Ok(d)
}

pub(crate) fn reject_xwayland(conn: &Connection) -> Result<()> {
    let extension =
        conn.wait_for_reply(conn.send_request(&x::QueryExtension { name: b"XWAYLAND" }))?;
    ensure!(
        !extension.present(),
        "XWayland native input/3 is not supported"
    );
    Ok(())
}

pub(crate) fn read(conn: &Connection, root: x::Window) -> Result<DisplayObservation> {
    let root_size = conn.wait_for_reply(conn.send_request(&x::GetGeometry {
        drawable: x::Drawable::Window(root),
    }))?;
    let size = (root_size.width(), root_size.height());
    let resources =
        conn.wait_for_reply(conn.send_request(&randr::GetScreenResourcesCurrent { window: root }))?;
    ensure!(
        !resources.crtcs().is_empty()
            && resources.crtcs().len() <= 64
            && resources.outputs().len() <= 64
            && resources.modes().len() <= 4096,
        "Unsupported RandR resource count"
    );
    let epoch = resources.config_timestamp();
    let monitors_reply = conn.wait_for_reply(conn.send_request(&randr::GetMonitors {
        window: root,
        get_active: true,
    }))?;
    let mut monitors = monitors_reply.monitors();
    let monitor = monitors.next().context("No active RandR monitor")?;
    ensure!(
        monitors.next().is_none()
            && (monitor.x(), monitor.y()) == (0, 0)
            && (monitor.width(), monitor.height()) == size,
        "Bound X11 requires a single active monitor covering the root"
    );
    let outputs = monitor.outputs();
    ensure!(
        outputs.len() == 1
            && outputs[0].resource_id() != 0
            && resources.outputs().contains(&outputs[0]),
        "Bound X11 requires one unambiguous monitor output (no clones or logical grouping)"
    );
    let output = outputs[0];
    let primary = conn
        .wait_for_reply(conn.send_request(&randr::GetOutputPrimary { window: root }))?
        .output();
    let explicit_primary = primary.resource_id() != 0 || monitor.primary();
    ensure!(
        primary.resource_id() == 0 || primary == output,
        "Declared RandR primary does not match active output"
    );
    let info = conn.wait_for_reply(conn.send_request(&randr::GetOutputInfo {
        output,
        config_timestamp: epoch,
    }))?;
    ensure!(
        info.status() == randr::SetConfig::Success
            && info.connection() == randr::Connection::Connected
            && info.crtc().resource_id() != 0
            && resources.crtcs().contains(&info.crtc()),
        "RandR output disconnected, stale or missing CRTC"
    );
    let crtc = info.crtc();
    let scanout = conn.wait_for_reply(conn.send_request(&randr::GetCrtcInfo {
        crtc,
        config_timestamp: epoch,
    }))?;
    ensure!(
        scanout.status() == randr::SetConfig::Success
            && (scanout.x(), scanout.y()) == (0, 0)
            && (scanout.width(), scanout.height()) == size
            && scanout.outputs() == [output]
            && scanout.mode().resource_id() != 0,
        "CRTC does not exactly cover the approved root/output"
    );
    // A manual logical monitor may conceal another active CRTC. Check all
    // current scanout resources, including CRTCs not listed by GetMonitors.
    for &other in resources.crtcs().iter().filter(|&&id| id != crtc) {
        let reply = conn.wait_for_reply(conn.send_request(&randr::GetCrtcInfo {
            crtc: other,
            config_timestamp: epoch,
        }))?;
        ensure!(
            reply.status() == randr::SetConfig::Success
                && reply.mode().resource_id() == 0
                && reply.outputs().is_empty(),
            "Another active RandR CRTC is not supported"
        );
    }
    let mode_id = scanout.mode().resource_id();
    let mode = resources
        .modes()
        .iter()
        .find(|m| m.id == mode_id)
        .context("Missing active RandR mode")?;
    let transform = conn.wait_for_reply(conn.send_request(&randr::GetCrtcTransform { crtc }))?;
    let panning = conn.wait_for_reply(conn.send_request(&randr::GetPanning { crtc }))?;
    ensure!(
        panning.status() == randr::SetConfig::Success,
        "Unable to verify RandR panning"
    );
    let d = native_display(
        size,
        (mode.width, mode.height),
        scanout.rotation().bits(),
        identity(&transform.current_transform()),
        identity(&transform.pending_transform()),
        (panning.width(), panning.height()),
    )?;
    // Reject an observation assembled across a configuration change.
    let after =
        conn.wait_for_reply(conn.send_request(&randr::GetScreenResourcesCurrent { window: root }))?;
    let after_primary = conn
        .wait_for_reply(conn.send_request(&randr::GetOutputPrimary { window: root }))?
        .output();
    let after_root = conn.wait_for_reply(conn.send_request(&x::GetGeometry {
        drawable: x::Drawable::Window(root),
    }))?;
    ensure!(
        after.config_timestamp() == epoch
            && after.timestamp() == resources.timestamp()
            && after_primary == primary
            && (after_root.width(), after_root.height()) == size,
        "RandR configuration changed during observation; review again"
    );
    Ok(DisplayObservation {
        monitor: output.resource_id(),
        display: d,
        explicit_primary,
        millimeters: (info.mm_width() > 0 && info.mm_height() > 0)
            .then_some((info.mm_width(), info.mm_height())),
        root: root.resource_id(),
        crtc: crtc.resource_id(),
        mode: mode_id,
        monitor_atom: monitor.name().resource_id(),
        primary_output: primary.resource_id(),
        monitor_primary: monitor.primary(),
        timestamp: resources.timestamp(),
        config_timestamp: epoch,
    })
}

pub(crate) fn observe_on(display: &str) -> Result<DisplayObservation> {
    let (conn, screen_num) =
        Connection::connect_with_extensions(Some(display), &[Extension::RandR], &[])?;
    reject_xwayland(&conn)?;
    let setup = conn.get_setup();
    ensure!(
        setup.roots().count() == 1,
        "Multiple X11 root screens are unsupported"
    );
    let root = setup
        .roots()
        .nth(screen_num as usize)
        .context("Missing X11 root")?
        .root();
    require_randr(&conn)?;
    read(&conn, root)
}

pub(crate) fn require_randr(conn: &Connection) -> Result<()> {
    let version = conn.wait_for_reply(conn.send_request(&randr::QueryVersion {
        major_version: 1,
        minor_version: 5,
    }))?;
    ensure!(
        (version.major_version(), version.minor_version()) >= (1, 5),
        "RandR 1.5 required"
    );
    Ok(())
}

/// Actual local X11 read-only metadata, with no window, XTEST or listener.
pub fn observe_primary() -> Result<DisplayObservation> {
    observe_on(&super::native::require_local_x11()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_pixel_policy_rejects_guessed_scale_and_reflection() -> Result<()> {
        for (bits, rotation, size) in [
            (1, 0, (1920, 1080)),
            (2, 270, (1080, 1920)),
            (4, 180, (1920, 1080)),
            (8, 90, (1080, 1920)),
        ] {
            let d = native_display(size, (1920, 1080), bits, true, true, (0, 0))?;
            assert_eq!(
                (d.width, d.height, d.rotation, d.scale),
                (size.0, size.1, rotation, 100)
            );
        }
        for bits in [0, 3, 16, 17, 32, 65] {
            assert!(native_display((1920, 1080), (1920, 1080), bits, true, true, (0, 0)).is_err());
        }
        for (current, pending, panning) in [
            (false, true, (0, 0)),
            (true, false, (0, 0)),
            (true, true, (1, 0)),
            (true, true, (0, 1)),
        ] {
            assert!(
                native_display((1920, 1080), (1920, 1080), 1, current, pending, panning).is_err()
            );
        }
        assert!(native_display((3840, 2160), (1920, 1080), 1, true, true, (0, 0)).is_err());
        assert!(native_display((20000, 1080), (20000, 1080), 1, true, true, (0, 0)).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "dedicated Xvfb server only; read-only RandR metadata"]
    fn native_xvfb_observes_actual_output_and_identity_transform() -> Result<()> {
        let display = std::env::var("DISPLAY")?;
        ensure!(
            std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
            "Native test must run on a dedicated Xvfb display"
        );
        let a = observe_on(&display)?;
        let b = observe_on(&display)?;
        assert_eq!(a, b);
        assert_ne!(a.monitor, 0);
        assert_eq!(
            (
                a.display.width,
                a.display.height,
                a.display.rotation,
                a.display.scale
            ),
            (1024, 768, 0, 100)
        );
        println!("NATIVE_X11_GEOMETRY_PASS {}", a.describe());
        Ok(())
    }
}
