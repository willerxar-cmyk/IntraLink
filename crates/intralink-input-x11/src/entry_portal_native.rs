//! Small click-through shaped X11 ring. No compositor, screen capture,
//! focus manipulation, pointer movement, or global input selection.
use super::{DURATION_MS, Phase, PortalStyle};
use crate::geometry::{self, DisplayObservation};
use anyhow::{Context, Result, ensure};
use xcb::{Connection, Extension, shape, x};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
impl Bounds {
    fn intersects(self, b: Self) -> bool {
        self.left < b.right && b.left < self.right && self.top < b.bottom && b.top < self.bottom
    }
    fn ring(center: (i32, i32), radius: i32, size: (u16, u16)) -> Self {
        Self {
            left: (center.0 - radius).max(0),
            top: (center.1 - radius).max(0),
            right: (center.0 + radius + 1).min(i32::from(size.0)),
            bottom: (center.1 + radius + 1).min(i32::from(size.1)),
        }
    }
    fn width(self) -> u16 {
        (self.right - self.left) as u16
    }
    fn height(self) -> u16 {
        (self.bottom - self.top) as u16
    }
}
fn radius(style: PortalStyle, phase: Phase, age: u64) -> (i32, i32) {
    let (small, large, thickness) = match style {
        PortalStyle::Full => (12, 43, 3),
        PortalStyle::Reduced => (9, 25, 2),
        PortalStyle::Off => (0, 0, 0),
    };
    let step = ((large - small) as u64 * age.min(DURATION_MS) / DURATION_MS) as i32;
    (
        match phase {
            Phase::Arrival => small + step,
            Phase::Departure => large - step,
        },
        thickness,
    )
}
fn ring_rectangles(
    bounds: Bounds,
    center: (i32, i32),
    outer: i32,
    thickness: i32,
) -> Vec<x::Rectangle> {
    let inner = (outer - thickness).max(0);
    let mut result = Vec::with_capacity(4 * outer as usize + 2);
    for y in bounds.top..bounds.bottom {
        let dy = y - center.1;
        let mut start = None;
        for px in bounds.left..=bounds.right {
            let dx = px - center.0;
            let distance = dx * dx + dy * dy;
            let inside =
                px < bounds.right && distance <= outer * outer && distance >= inner * inner;
            match (inside, start) {
                (true, None) => start = Some(px),
                (false, Some(left)) => {
                    result.push(x::Rectangle {
                        x: (left - bounds.left) as i16,
                        y: (y - bounds.top) as i16,
                        width: (px - left) as u16,
                        height: 1,
                    });
                    start = None;
                }
                _ => {}
            }
        }
    }
    result
}

pub(super) struct Surface {
    conn: Connection,
    root: x::Window,
    stop: x::Window,
    observed: DisplayObservation,
    window: x::Window,
    colors: [u32; 2],
    mapped: bool,
    bounds: Option<Bounds>,
    phase: Option<Phase>,
}
impl Surface {
    pub fn open(display: &str, observed: DisplayObservation, stop: x::Window) -> Result<Self> {
        let (conn, index) = Connection::connect_with_extensions(
            Some(display),
            &[Extension::RandR, Extension::Shape],
            &[],
        )?;
        geometry::reject_xwayland(&conn)?;
        geometry::require_randr(&conn)?;
        let version = conn.wait_for_reply(conn.send_request(&shape::QueryVersion {}))?;
        ensure!(
            (version.major_version(), version.minor_version()) >= (1, 1),
            "X11 SHAPE 1.1 input regions required"
        );
        let screen = conn
            .get_setup()
            .roots()
            .nth(index as usize)
            .context("Missing cue screen")?;
        let root = screen.root();
        ensure!(
            geometry::read(&conn, root)? == observed,
            "Approved cue geometry changed"
        );
        let mut colors = [0; 2];
        for (i, (r, g, b)) in [(0x63ff, 0xe0ff, 0xbeff), (0xffee, 0xbbdd, 0x77ff)]
            .into_iter()
            .enumerate()
        {
            colors[i] = conn
                .wait_for_reply(conn.send_request(&x::AllocColor {
                    cmap: screen.default_colormap(),
                    red: r,
                    green: g,
                    blue: b,
                }))?
                .pixel();
        }
        let window = conn.generate_id();
        // This is a decorative, input-empty surface, never a controller or
        // consent window. No window-manager focus/raise request is issued.
        conn.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: window,
            parent: root,
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            border_width: 0,
            class: x::WindowClass::InputOutput,
            visual: screen.root_visual(),
            value_list: &[x::Cw::BackPixel(colors[0]), x::Cw::OverrideRedirect(true)],
        })?;
        let mut surface = Self {
            conn,
            root,
            stop,
            observed,
            window,
            colors,
            mapped: false,
            bounds: None,
            phase: None,
        };
        surface.shape(shape::Sk::Input, &[])?;
        ensure!(
            surface
                .conn
                .wait_for_reply(surface.conn.send_request(&shape::GetRectangles {
                    window,
                    source_kind: shape::Sk::Input,
                }))?
                .rectangles()
                .is_empty(),
            "Cue input region is not empty"
        );
        surface.hide()?;
        Ok(surface)
    }
    fn shape(&self, kind: shape::Sk, rectangles: &[x::Rectangle]) -> Result<()> {
        self.conn.send_and_check_request(&shape::Rectangles {
            operation: shape::So::Set,
            destination_kind: kind,
            ordering: x::ClipOrdering::Unsorted,
            destination_window: self.window,
            x_offset: 0,
            y_offset: 0,
            rectangles,
        })?;
        Ok(())
    }
    pub fn verify(&self) -> Result<()> {
        ensure!(
            geometry::read(&self.conn, self.root)? == self.observed,
            "Cue display observation changed"
        );
        Ok(())
    }
    fn protected_bounds(&self) -> Result<Bounds> {
        let attrs = self.conn.wait_for_reply(
            self.conn
                .send_request(&x::GetWindowAttributes { window: self.stop }),
        )?;
        ensure!(
            attrs.map_state() == x::MapState::Viewable,
            "Stop window unavailable"
        );
        // Include the outermost WM frame (and its border), not just the
        // client content. If the ancestry is uncertain, never draw.
        let mut outer = self.stop;
        for _ in 0..16 {
            let tree = self
                .conn
                .wait_for_reply(self.conn.send_request(&x::QueryTree { window: outer }))?;
            ensure!(tree.root() == self.root, "Stop window on different root");
            if tree.parent() == self.root {
                let g = self
                    .conn
                    .wait_for_reply(self.conn.send_request(&x::GetGeometry {
                        drawable: x::Drawable::Window(outer),
                    }))?;
                let o =
                    self.conn
                        .wait_for_reply(self.conn.send_request(&x::TranslateCoordinates {
                            src_window: outer,
                            dst_window: self.root,
                            src_x: 0,
                            src_y: 0,
                        }))?;
                ensure!(o.same_screen(), "Stop window not on approved root");
                let padding = i32::from(g.border_width()) + 12;
                let left = i32::from(o.dst_x());
                let top = i32::from(o.dst_y());
                return Ok(Bounds {
                    left: left - padding,
                    top: top - padding,
                    right: left + i32::from(g.width()) + padding,
                    bottom: top + i32::from(g.height()) + padding,
                });
            }
            ensure!(
                tree.parent() != outer && tree.parent() != self.root,
                "Invalid stop ancestry"
            );
            outer = tree.parent();
        }
        anyhow::bail!("Stop window ancestry too deep")
    }
    pub fn frame(
        &mut self,
        style: PortalStyle,
        phase: Phase,
        position: (u16, u16),
        age: u64,
        current: impl Fn() -> bool,
    ) -> Result<()> {
        if !current() || style == PortalStyle::Off || age >= DURATION_MS {
            return self.hide();
        }
        let size = (self.observed.display.width, self.observed.display.height);
        let axis =
            |value: u16, n: u16| ((u32::from(value) * u32::from(n - 1) + 32767) / 65535) as i32;
        let center = (axis(position.0, size.0), axis(position.1, size.1));
        let (outer, thickness) = radius(style, phase, age);
        let bounds = Bounds::ring(center, outer, size);
        if bounds.intersects(self.protected_bounds()?) {
            return self.hide();
        }
        let rects = ring_rectangles(bounds, center, outer, thickness);
        if rects.is_empty() {
            return self.hide();
        }
        // Keep the visible footprint tightly clipped to this approved root.
        // The input shape is permanently empty, including during resize.
        if self.bounds != Some(bounds) {
            self.conn.send_and_check_request(&x::ConfigureWindow {
                window: self.window,
                value_list: &[
                    x::ConfigWindow::X(bounds.left),
                    x::ConfigWindow::Y(bounds.top),
                    x::ConfigWindow::Width(u32::from(bounds.width())),
                    x::ConfigWindow::Height(u32::from(bounds.height())),
                ],
            })?;
            self.bounds = Some(bounds);
        }
        self.shape(shape::Sk::Bounding, &rects)?;
        if self.phase != Some(phase) {
            self.conn
                .send_and_check_request(&x::ChangeWindowAttributes {
                    window: self.window,
                    value_list: &[x::Cw::BackPixel(
                        self.colors[usize::from(phase == Phase::Departure)],
                    )],
                })?;
            self.phase = Some(phase);
        }
        if !current() {
            return self.hide();
        }
        if !self.mapped {
            self.conn.send_and_check_request(&x::MapWindow {
                window: self.window,
            })?;
            self.mapped = true;
        }
        self.conn.send_and_check_request(&x::ClearArea {
            exposures: false,
            window: self.window,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        })?;
        if !current() {
            self.hide()?;
        }
        Ok(())
    }
    pub fn hide(&mut self) -> Result<()> {
        if self.mapped {
            self.conn.send_and_check_request(&x::UnmapWindow {
                window: self.window,
            })?;
            self.mapped = false;
        }
        Ok(())
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        let _ = self.conn.send_and_check_request(&x::DestroyWindow {
            window: self.window,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rings_expand_contract_and_clip_without_center_fill() {
        let size = (1024, 768);
        let (early, _) = radius(PortalStyle::Full, Phase::Arrival, 0);
        let (late, _) = radius(PortalStyle::Full, Phase::Arrival, 219);
        assert!(late > early);
        assert!(
            radius(PortalStyle::Full, Phase::Departure, 0).0
                > radius(PortalStyle::Full, Phase::Departure, 219).0
        );
        assert!(radius(PortalStyle::Reduced, Phase::Arrival, 219).0 < late);
        for center in [(0, 0), (1023, 767), (512, 384)] {
            let bounds = Bounds::ring(center, 43, size);
            let rects = ring_rectangles(bounds, center, 43, 3);
            assert!(!rects.is_empty() && rects.len() <= 174);
            for r in rects {
                assert!(
                    r.x >= 0
                        && r.y >= 0
                        && i32::from(r.x) + i32::from(r.width) <= i32::from(bounds.width())
                        && i32::from(r.y) < i32::from(bounds.height())
                );
                assert!(
                    !(bounds.top + i32::from(r.y) == center.1
                        && (bounds.left + i32::from(r.x)
                            ..bounds.left + i32::from(r.x) + i32::from(r.width))
                            .contains(&center.0))
                );
            }
        }
    }

    #[test]
    #[ignore = "dedicated authenticated Xvfb display only"]
    fn native_xvfb_entry_portal_shape_and_stop_exclusion() -> Result<()> {
        let name = std::env::var("DISPLAY")?;
        ensure!(
            std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(name.as_str()),
            "Dedicated Xvfb required"
        );
        let observed = geometry::observe_primary()?;
        let (conn, index) =
            Connection::connect_with_extensions(Some(&name), &[Extension::Test], &[])?;
        let screen = conn
            .get_setup()
            .roots()
            .nth(index as usize)
            .context("Missing fixture root")?;
        let root = screen.root();
        let stop: x::Window = conn.generate_id();
        conn.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: stop,
            parent: root,
            x: 16,
            y: 16,
            width: 160,
            height: 80,
            border_width: 1,
            class: x::WindowClass::InputOutput,
            visual: screen.root_visual(),
            value_list: &[x::Cw::BackPixel(screen.black_pixel())],
        })?;
        conn.send_and_check_request(&x::MapWindow { window: stop })?;
        conn.send_and_check_request(&x::SetInputFocus {
            revert_to: x::InputFocus::PointerRoot,
            focus: stop,
            time: x::CURRENT_TIME,
        })?;
        let under: x::Window = conn.generate_id();
        conn.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: under,
            parent: root,
            x: 450,
            y: 320,
            width: 150,
            height: 150,
            border_width: 0,
            class: x::WindowClass::InputOutput,
            visual: screen.root_visual(),
            value_list: &[
                x::Cw::BackPixel(screen.black_pixel()),
                x::Cw::EventMask(x::EventMask::BUTTON_PRESS | x::EventMask::BUTTON_RELEASE),
            ],
        })?;
        conn.send_and_check_request(&x::MapWindow { window: under })?;
        let mut surface = Surface::open(&name, observed, stop)?;
        surface.frame(
            PortalStyle::Full,
            Phase::Arrival,
            (32768, 32768),
            100,
            || true,
        )?;
        assert!(surface.mapped);
        let shape =
            surface
                .conn
                .wait_for_reply(surface.conn.send_request(&shape::GetRectangles {
                    window: surface.window,
                    source_kind: shape::Sk::Input,
                }))?;
        assert!(shape.rectangles().is_empty());
        let shape =
            surface
                .conn
                .wait_for_reply(surface.conn.send_request(&shape::GetRectangles {
                    window: surface.window,
                    source_kind: shape::Sk::Bounding,
                }))?;
        assert!(!shape.rectangles().is_empty());
        let bounds = surface.bounds.context("Missing native cue bounds")?;
        let first = shape.rectangles()[0];
        let point = (
            (bounds.left + i32::from(first.x)) as i16,
            (bounds.top + i32::from(first.y)) as i16,
        );
        conn.send_and_check_request(&xcb::xtest::FakeInput {
            r#type: 6,
            detail: 0,
            time: 0,
            root,
            root_x: point.0,
            root_y: point.1,
            deviceid: 0,
        })?;
        let pointer = conn.wait_for_reply(conn.send_request(&x::QueryPointer { window: root }))?;
        assert_eq!(
            pointer.child(),
            under,
            "Actual pointer over ring reaches underlying window"
        );
        for kind in [4, 5] {
            conn.send_and_check_request(&xcb::xtest::FakeInput {
                r#type: kind,
                detail: 1,
                time: 0,
                root,
                root_x: 0,
                root_y: 0,
                deviceid: 0,
            })?;
        }
        let _ = conn.wait_for_reply(conn.send_request(&x::GetInputFocus {}))?;
        let mut clicked = false;
        while let Some(event) = conn.poll_for_event()? {
            if let xcb::Event::X(x::Event::ButtonPress(e)) = event {
                clicked |= e.event() == under && e.detail() == 1;
            }
        }
        assert!(clicked, "Native pointer click passed through cue");
        assert_eq!(
            conn.wait_for_reply(conn.send_request(&x::GetInputFocus {}))?
                .focus(),
            stop
        );
        surface.frame(
            PortalStyle::Full,
            Phase::Departure,
            (4096, 4096),
            100,
            || true,
        )?;
        assert!(!surface.mapped, "Never cover the stop window");
        surface.frame(
            PortalStyle::Reduced,
            Phase::Departure,
            (65535, 65535),
            100,
            || true,
        )?;
        assert!(surface.mapped);
        surface.frame(
            PortalStyle::Reduced,
            Phase::Departure,
            (65535, 65535),
            DURATION_MS,
            || true,
        )?;
        assert!(!surface.mapped);
        surface.frame(
            PortalStyle::Full,
            Phase::Arrival,
            (65535, 65535),
            100,
            || false,
        )?;
        assert!(!surface.mapped, "Revoked frame cannot map");
        println!(
            "NATIVE_X11_ENTRY_PORTAL_PASS actual shaped input-empty ring, click through, focus, edge and protected stop bounds"
        );
        Ok(())
    }
}
