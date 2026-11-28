use super::*;

#[test]
#[ignore = "run only under a disposable authenticated Xvfb display"]
fn native_xvfb_focused_source_and_boundary() -> Result<()> {
    use intralink_core::input::Key;
    use xcb::xtest;

    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test must run on a dedicated Xvfb display"
    );
    let mut pad = Pad::open_display(&display)?;
    let bound = intralink_core::display_binding::DisplayBinding::new(
        [7; 32],
        12,
        intralink_core::display_geometry::Display {
            width: 1024,
            height: 768,
            scale: 100,
            rotation: 0,
        },
    )
    .unwrap();
    let eight: Vec<_> = (0..8)
        .map(|_| DeviceStatus {
            name: "Waiting client",
            state: crate::DeviceState::Connecting,
            binding: None,
        })
        .collect();
    pad.set_roster(&eight, true)?;
    assert_eq!(pad.roster.len(), 8);
    let mut rows = [
        DeviceStatus {
            name: "Generated client",
            state: crate::DeviceState::Connecting,
            binding: None,
        },
        DeviceStatus {
            name: "Waiting client",
            state: crate::DeviceState::Connecting,
            binding: None,
        },
    ];
    pad.set_roster(&rows, true)?;
    assert_eq!(pad.roster.len(), 2);
    let (driver, index) =
        Connection::connect_with_extensions(Some(&display), &[Extension::Test], &[])?;
    let root = driver
        .get_setup()
        .roots()
        .nth(index as usize)
        .context("Missing test root")?
        .root();
    let version = driver.wait_for_reply(driver.send_request(&xtest::GetVersion {
        major_version: 2,
        minor_version: 2,
    }))?;
    ensure!(
        (version.major_version(), version.minor_version()) >= (2, 2),
        "XTEST unavailable"
    );
    let inject = |kind, detail, x, y| -> Result<()> {
        driver.send_and_check_request(&xtest::FakeInput {
            r#type: kind,
            detail,
            time: 0,
            root,
            root_x: x,
            root_y: y,
            deviceid: 0,
        })?;
        Ok(())
    };
    driver.send_and_check_request(&x::SetInputFocus {
        revert_to: x::InputFocus::PointerRoot,
        focus: pad.window,
        time: x::CURRENT_TIME,
    })?;
    inject(6, 0, 200, 200)?;
    let initial = pad.poll()?;
    assert!(initial.ready && !initial.closed);
    assert!(pad.neutral()?);
    let key = Key::new(4).unwrap();
    let a = pad.keyboard.code(key)?;
    let f1_key = Key::new(58).unwrap();
    let f1 = pad.keyboard.code(f1_key)?;
    assert_eq!(pad.keyboard.key_for_code(f1), Some(f1_key));
    inject(2, f1, 0, 0)?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let held = pad.poll()?;
    assert!(!held.events.contains(&PadEvent::Select(0)));
    assert!(pad.keys.contains(&f1));
    rows[0].state = crate::DeviceState::Ready;
    rows[0].binding = Some(bound);
    pad.set_roster(&rows, true)?;
    inject(3, f1, 0, 0)?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let stale = pad.poll()?;
    assert!(!stale.events.contains(&PadEvent::Select(0)));
    assert!(pad.neutral()?);
    inject(2, f1, 0, 0)?;
    inject(3, f1, 0, 0)?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let select = pad.poll()?;
    assert!(
        select.events.contains(&PadEvent::Select(0)),
        "selection missing; ready={}, interrupted={}, closed={}, stop_reason={:?}",
        select.ready,
        select.interrupted,
        select.closed,
        select.stop_reason
    );
    assert!(
        !select
            .events
            .iter()
            .any(|e| matches!(e, PadEvent::Input(Event::Key { .. })))
    );
    assert!(pad.neutral()?);

    // A fast tap must preserve both transitions rather than collapse them
    // into an empty held-state snapshot.
    inject(2, a, 0, 0)?;
    inject(3, a, 0, 0)?;
    inject(4, 1, 0, 0)?;
    inject(5, 1, 0, 0)?;
    inject(4, 4, 0, 0)?;
    inject(5, 4, 0, 0)?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let events: Vec<_> = pad
        .poll()?
        .events
        .into_iter()
        .filter(|e| !matches!(e, PadEvent::Input(Event::Move { .. })))
        .collect();
    assert_eq!(
        events,
        vec![
            PadEvent::Input(Event::Key { key, down: true }),
            PadEvent::Input(Event::Key { key, down: false }),
            PadEvent::Input(Event::Button {
                button: Button::Left,
                down: true
            }),
            PadEvent::Input(Event::Button {
                button: Button::Left,
                down: false
            }),
            PadEvent::Input(Event::Wheel {
                horizontal: false,
                steps: 1
            }),
        ]
    );

    // Leaving and re-entering before the next poll cannot hide the
    // interruption or deliver an event from the same batch.
    inject(6, 0, 1000, 750)?;
    inject(6, 0, 200, 200)?;
    inject(2, a, 0, 0)?;
    inject(3, a, 0, 0)?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let interrupted = pad.poll()?;
    assert!(interrupted.interrupted && interrupted.events.is_empty());
    assert!(pad.neutral()?);
    driver.send_and_check_request(&x::UnmapWindow { window: pad.window })?;
    assert!(pad.poll()?.closed);
    println!(
        "NATIVE_X11_ROSTER_SOURCE_PASS eight generated cards; observed held selection blocked on readiness change; fresh release accepted; no physical desktop"
    );
    Ok(())
}

#[test]
fn normalized_pointer_rejects_outside_and_preserves_edges() {
    assert_eq!(normalized(0, 0, 800, 440), Some((0, 0)));
    assert_eq!(normalized(799, 439, 800, 440), Some((65535, 65535)));
    assert_eq!(normalized(-1, 0, 800, 440), None);
    assert_eq!(normalized(800, 0, 800, 440), None);
}

#[test]
#[ignore = "dedicated Xvfb visual controller only"]
fn native_xvfb_visual_pad_checked_pixels_and_resize() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb required"
    );
    let mut pad = Pad::open_visual()?;
    let w = usize::from(source_visual::WIDTH);
    let h = usize::from(source_visual::HEIGHT);
    let mut canvas = vec![0x112233; w * h * 4];
    // The source contains one deliberately distinct even-coordinate sample.
    canvas[40 * w * 2 + 20] = 0x45abdc;
    pad.present_visual(&canvas, (w * 2, h * 2))?;
    assert!(pad.present_visual(&canvas[..5], (w * 2, h * 2)).is_err());
    let (driver, index) = Connection::connect(Some(&display))?;
    let screen = driver
        .get_setup()
        .roots()
        .nth(index as usize)
        .context("Fixture screen")?;
    let format = crate::capture::PixelFormat::read(driver.get_setup(), screen)?;
    for (x, y, rgb) in [(10, 20, 0x45abdc), (11, 20, 0x112233), (0, 0, 0x112233)] {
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
    driver.send_and_check_request(&x::ConfigureWindow {
        window: pad.window,
        value_list: &[x::ConfigWindow::Width(800)],
    })?;
    let _ = pad
        .conn
        .wait_for_reply(pad.conn.send_request(&x::GetInputFocus {}))?;
    let poll = pad.poll()?;
    assert!(poll.closed && poll.events.is_empty());
    println!("NATIVE_X11_VISUAL_PIXMAP_PASS actual checked native pixel colors and resize stops");
    Ok(())
}
