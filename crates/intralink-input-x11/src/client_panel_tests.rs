//! Real native operations on a disposable authenticated Xvfb display only.
use super::*;
use crate::{NativeCapture, NativeInput};
use intralink_core::input::{Event, Record};
use xcb::xtest;

fn fixture() -> Result<(ClientPanel, Connection, x::Window)> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test requires the dedicated Xvfb display"
    );
    let observed = crate::observe_primary()?;
    let mut panel = ClientPanel::open(
        observed,
        ClientDetails {
            name: "GENERATED BASE".into(),
            identity: "0123456789abcdef0123456789abcdef0123456789abcdef".into(),
            screen_route: "GENERATED SCREEN".into(),
            input_route: "GENERATED INPUT".into(),
            profile: "540P / 30 FPS / GENERATED".into(),
        },
    )?;
    let (driver, index) =
        Connection::connect_with_extensions(Some(&display), &[xcb::Extension::Test], &[])?;
    let root = driver
        .get_setup()
        .roots()
        .nth(index as usize)
        .context("Missing Xvfb root")?
        .root();
    driver.send_and_check_request(&x::SetInputFocus {
        revert_to: x::InputFocus::PointerRoot,
        focus: panel.window,
        time: x::CURRENT_TIME,
    })?;
    sync(&mut panel)?;
    Ok((panel, driver, root))
}
fn sync(panel: &mut ClientPanel) -> Result<()> {
    let _ = panel
        .conn
        .wait_for_reply(panel.conn.send_request(&x::GetInputFocus {}))?;
    panel.poll()
}
fn click(panel: &mut ClientPanel, driver: &Connection, root: x::Window, rect: Rect) -> Result<()> {
    let p = driver.wait_for_reply(driver.send_request(&x::TranslateCoordinates {
        src_window: panel.window,
        dst_window: root,
        src_x: rect.x + 10,
        src_y: rect.y + 10,
    }))?;
    for (kind, detail) in [(6, 0), (4, 1), (5, 1)] {
        driver.send_and_check_request(&xtest::FakeInput {
            r#type: kind,
            detail,
            time: 0,
            root,
            root_x: p.dst_x(),
            root_y: p.dst_y(),
            deviceid: 0,
        })?;
    }
    sync(panel)
}

#[test]
#[ignore = "run only in a disposable authenticated Xvfb display"]
fn native_xvfb_combined_panel_and_capture_independent_grants() -> Result<()> {
    for input_first in [false, true] {
        let (mut panel, driver, root) = fixture()?;
        let observed = panel.observed;
        assert!(panel.grant(Lane::Screen).is_none() && panel.grant(Lane::Input).is_none());
        click(&mut panel, &driver, root, SCREEN)?;
        assert!(panel.selection().is_none() && panel.grant(Lane::Screen).is_none());
        click(&mut panel, &driver, root, INPUT)?;
        click(&mut panel, &driver, root, CONFIRM)?;
        assert_eq!(
            panel.selection(),
            Some(Selection {
                screen: true,
                input: true
            })
        );
        let screen = panel.grant(Lane::Screen).context("Missing screen grant")?;
        let input = panel.grant(Lane::Input).context("Missing input grant")?;
        assert!(NativeCapture::open(observed, input.clone()).is_err());
        assert!(NativeInput::open_bound_with_grant(observed, screen.clone()).is_err());
        let capture = NativeCapture::open(observed, screen.clone())?;
        let mut native = NativeInput::open_bound_with_grant(observed, input.clone())?;
        // A real generated colored X11 window, outside the local panel.
        let win: x::Window = driver.generate_id();
        let scr = driver
            .get_setup()
            .roots()
            .next()
            .context("Missing screen")?;
        let color = driver
            .wait_for_reply(driver.send_request(&x::AllocColor {
                cmap: scr.default_colormap(),
                red: 0x1111,
                green: 0x5555,
                blue: 0xbbbb,
            }))?
            .pixel();
        driver.send_and_check_request(&x::CreateWindow {
            depth: x::COPY_FROM_PARENT as u8,
            wid: win,
            parent: root,
            x: 800,
            y: 400,
            width: 100,
            height: 100,
            border_width: 0,
            class: x::WindowClass::InputOutput,
            visual: scr.root_visual(),
            value_list: &[x::Cw::BackPixel(color)],
        })?;
        driver.send_and_check_request(&x::MapWindow { window: win })?;
        sync(&mut panel)?;
        let mut rgba = Vec::new();
        capture.capture_rgba(&mut rgba)?;
        assert_eq!(
            rgba.len(),
            usize::from(observed.display.width) * usize::from(observed.display.height) * 4
        );
        let pixel = (450 * usize::from(observed.display.width) + 850) * 4;
        assert_eq!(&rgba[pixel..pixel + 4], &[0x11, 0x55, 0xbb, 255]);
        native.apply(Record {
            sequence: 1,
            event: Event::Activate,
        })?;
        if input_first {
            click(&mut panel, &driver, root, INPUT)?;
            assert!(!input.live() && screen.live());
            assert!(!native.poll()?);
            native.release_all()?;
            capture.capture_rgba(&mut rgba)?;
            click(&mut panel, &driver, root, INPUT)?;
            assert!(panel.grant(Lane::Input).is_none());
            click(&mut panel, &driver, root, SCREEN)?;
        } else {
            click(&mut panel, &driver, root, SCREEN)?;
            assert!(!screen.live() && input.live());
            assert!(capture.capture_rgba(&mut rgba).is_err());
            native.apply(Record {
                sequence: 2,
                event: Event::Move { x: 65535, y: 65535 },
            })?;
            native.apply(Record {
                sequence: 3,
                event: Event::Deactivate,
            })?;
            click(&mut panel, &driver, root, INPUT)?;
        }
        assert!(!screen.live() && !input.live());
        assert!(panel.grant(Lane::Screen).is_none() && panel.grant(Lane::Input).is_none());
        assert!(capture.capture_rgba(&mut rgba).is_err());
        native.release_all()?;
        driver.send_and_check_request(&x::DestroyWindow { window: win })?;
        panel.stop();
    }
    println!(
        "NATIVE_X11_COMBINED_PANEL_PASS real generated root pixels; separate approvals and both revocation orders; no physical desktop"
    );
    Ok(())
}

#[test]
#[ignore = "run only in a disposable authenticated Xvfb display"]
fn native_xvfb_panel_hidden_revokes_all_grants() -> Result<()> {
    let (mut panel, driver, root) = fixture()?;
    click(&mut panel, &driver, root, SCREEN)?;
    click(&mut panel, &driver, root, INPUT)?;
    click(&mut panel, &driver, root, CONFIRM)?;
    let screen = panel.grant(Lane::Screen).context("Missing screen grant")?;
    let input = panel.grant(Lane::Input).context("Missing input grant")?;
    driver.send_and_check_request(&x::UnmapWindow {
        window: panel.window,
    })?;
    sync(&mut panel)?;
    assert!(panel.closed() && !screen.live() && !input.live());
    println!("NATIVE_X11_COMBINED_HIDDEN_PASS local stop panel hidden; both grants revoked");
    Ok(())
}
