//! Explicit fullscreen foreground source. Core X11 pointer displacement,
//! not raw motion. Recenter/return is confined to the owned visible surface.
use super::*;
use intralink_core::physical_edge::PhysicalScreen;

impl Pad {
    /// Open the exact reviewed single-output root as an ordinary managed
    /// fullscreen window. No global hook/grab, forced focus or override-redirect.
    pub fn open_physical(observed: DisplayObservation) -> Result<Self> {
        let name = require_local_x11()?;
        Self::open_mode(&name, Some(observed), true)
    }

    pub fn physical_screen(&self) -> Result<PhysicalScreen> {
        let d = self.physical.context("Not a physical KVM surface")?.display;
        PhysicalScreen::new(0, 0, d.width, d.height).context("Invalid physical screen")
    }

    pub fn verify_physical_surface(&self) -> Result<()> {
        let observed = self.physical.context("Not a physical KVM surface")?;
        let geometry = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::GetGeometry {
                drawable: x::Drawable::Window(self.window),
            }))?;
        let origin =
            self.conn
                .wait_for_reply(self.conn.send_request(&x::TranslateCoordinates {
                    src_window: self.window,
                    dst_window: self.root,
                    src_x: 0,
                    src_y: 0,
                }))?;
        ensure!(
            geometry.root() == self.root
                && geometry.width() == observed.display.width
                && geometry.height() == observed.display.height
                && geometry.border_width() == 0
                && origin.same_screen()
                && (origin.dst_x(), origin.dst_y()) == (0, 0),
            "Physical KVM requires a window covering exactly the approved root"
        );
        Ok(())
    }

    pub fn verify_physical_observation(&self) -> Result<()> {
        self.verify_physical_surface()?;
        ensure!(
            geometry::read(&self.conn, self.root)?
                == self.physical.context("Missing physical observation")?,
            "Approved physical display changed"
        );
        Ok(())
    }

    pub fn physical_position(&self) -> Option<(i32, i32)> {
        let (x, y) = self.position()?;
        Some(self.physical_screen().ok()?.from_normalized(x, y))
    }

    pub fn physical_canvas_point(&self, position: (i32, i32)) -> Option<(usize, usize)> {
        let (w, h) = self.physical_screen().ok()?.size();
        let x = position.0 - i32::from((w - source_visual::WIDTH) / 2);
        let y = position.1 - i32::from((h - source_visual::HEIGHT) / 2);
        (x >= 0
            && y >= 0
            && x < i32::from(source_visual::WIDTH)
            && y < i32::from(source_visual::HEIGHT))
        .then_some((x as usize, y as usize))
    }

    /// Recenter or return only after caller's ACK boundary. An intervening
    /// native input transition or mismatched pointer sample stops the session.
    /// No warp outside this window, no warp while any key/button is held.
    pub fn warp_physical_neutral(&mut self, position: (i32, i32)) -> Result<()> {
        let screen = self.physical_screen()?;
        ensure!(
            screen.offset(position).is_some(),
            "Warp outside approved physical surface"
        );
        let old = self
            .physical_position()
            .context("No current physical pointer")?;
        let poll = self.poll()?;
        ensure!(
            poll.ready
                && !poll.interrupted
                && !poll.closed
                && poll.events.iter().all(|e| match e {
                    PadEvent::Input(Event::Move { x, y }) => screen.from_normalized(*x, *y) == old,
                    _ => false,
                })
                && self.physical_position() == Some(old)
                && self.neutral()?,
            "Local pointer/input changed before physical warp"
        );
        self.verify_physical_observation()?;
        let pointer = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::QueryPointer {
                window: self.window,
            }))?;
        ensure!(
            pointer.same_screen()
                && (i32::from(pointer.win_x()), i32::from(pointer.win_y())) == old
                && (pointer.root_x(), pointer.root_y()) == (pointer.win_x(), pointer.win_y())
                && pointer.mask().bits() & 0x1f00 == 0,
            "Physical pointer changed before warp"
        );
        // The source-window condition limits the server-side request to the
        // owned window. No relative root warp and no native input injection.
        self.conn.send_and_check_request(&x::WarpPointer {
            src_window: self.window,
            dst_window: self.window,
            src_x: 0,
            src_y: 0,
            src_width: screen.size().0,
            src_height: screen.size().1,
            dst_x: position.0.try_into()?,
            dst_y: position.1.try_into()?,
        })?;
        let _ = self
            .conn
            .wait_for_reply(self.conn.send_request(&x::GetInputFocus {}))?;
        let after = self.poll()?;
        ensure!(
            after.ready
                && !after.interrupted
                && !after.closed
                && self.neutral()?
                && self.physical_position() == Some(position)
                && after.events.iter().all(|event| match event {
                    PadEvent::Input(Event::Move { x, y }) =>
                        screen.from_normalized(*x, *y) == position,
                    _ => false,
                }),
            "Physical warp not isolated/confirmed; stop"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xcb::xtest;

    #[test]
    #[ignore = "requires dedicated authenticated Xvfb display; native test warp only there"]
    fn native_xvfb_physical_surface_neutral_warp_and_focus_guard() -> Result<()> {
        let name = std::env::var("DISPLAY")?;
        ensure!(
            std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(name.as_str()),
            "Dedicated Xvfb required"
        );
        let observed = geometry::observe_primary()?;
        let mut pad = Pad::open_physical(observed)?;
        let pixels = vec![0x123456; 960 * 540];
        let mut pixels = pixels;
        use intralink_core::overview::Rect;
        let patch = Rect {
            x: 13,
            y: 19,
            w: 7,
            h: 5,
        };
        assert!(pad.present_physical_region(&pixels, patch).is_err());
        pad.present_visual(&pixels, (960, 540))?;
        for y in patch.y..patch.y + patch.h {
            pixels[y * 960 + patch.x..y * 960 + patch.x + patch.w].fill(0x45abdc);
        }
        pad.present_physical_region(&pixels, patch)?;
        assert!(
            pad.present_physical_region(
                &pixels,
                Rect {
                    x: 959,
                    y: 539,
                    w: 2,
                    h: 1
                }
            )
            .is_err()
        );
        assert!(pad.present_physical_region(&pixels[..5], patch).is_err());
        let (driver, index) =
            Connection::connect_with_extensions(Some(&name), &[Extension::Test], &[])?;
        let root = driver
            .get_setup()
            .roots()
            .nth(index as usize)
            .context("Missing test root")?
            .root();
        let screen = driver
            .get_setup()
            .roots()
            .nth(index as usize)
            .context("Missing fixture screen")?;
        let format = crate::capture::PixelFormat::read(driver.get_setup(), screen)?;
        // The window includes the centered physical-canvas offset (32,114).
        // Verify the exact patch, its untouched neighbor, and repaint persistence.
        for repaint in [false, true] {
            if repaint {
                pad.paint()?;
            }
            for (x, y, rgb) in [
                (45, 133, 0x45abdc),
                (51, 137, 0x45abdc),
                (44, 133, 0x123456),
                (52, 137, 0x123456),
            ] {
                let image = driver.wait_for_reply(driver.send_request(&x::GetImage {
                    format: x::ImageFormat::ZPixmap,
                    drawable: x::Drawable::Window(pad.window),
                    x,
                    y,
                    width: 1,
                    height: 1,
                    plane_mask: u32::MAX,
                }))?;
                assert_eq!(image.data(), &format.encode_rgb(rgb));
            }
        }
        driver.send_and_check_request(&x::SetInputFocus {
            revert_to: x::InputFocus::PointerRoot,
            focus: pad.window,
            time: x::CURRENT_TIME,
        })?;
        driver.send_and_check_request(&xtest::FakeInput {
            r#type: 6,
            detail: 0,
            time: 0,
            root,
            root_x: 200,
            root_y: 200,
            deviceid: 0,
        })?;
        let _ = pad
            .conn
            .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
        assert!(pad.poll()?.ready && pad.neutral()?);
        assert_eq!(pad.physical_position(), Some((200, 200)));
        assert_eq!(pad.physical_canvas_point((32, 114)), Some((0, 0)));
        pad.warp_physical_neutral((512, 384))?;
        assert_eq!(pad.physical_position(), Some((512, 384)));
        assert!(pad.warp_physical_neutral((-1, 0)).is_err());
        let key = pad
            .keyboard
            .code(intralink_core::input::Key::new(4).unwrap())?;
        for kind in [2, 3] {
            driver.send_and_check_request(&xtest::FakeInput {
                r#type: kind,
                detail: key,
                time: 0,
                root,
                root_x: 0,
                root_y: 0,
                deviceid: 0,
            })?;
            let _ = pad
                .conn
                .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
            pad.poll()?;
            if kind == 2 {
                assert!(pad.warp_physical_neutral((200, 200)).is_err());
            }
        }
        driver.send_and_check_request(&x::SetInputFocus {
            revert_to: x::InputFocus::PointerRoot,
            focus: root,
            time: x::CURRENT_TIME,
        })?;
        assert!(pad.warp_physical_neutral((200, 200)).is_err());
        println!(
            "NATIVE_X11_PHYSICAL_SURFACE_PASS exact fullscreen geometry, scoped neutral warp and focus/held guards"
        );
        Ok(())
    }
}
