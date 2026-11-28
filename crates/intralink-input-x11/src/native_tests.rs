use super::*;

#[test]
fn local_display_policy_and_geometry() {
    for name in [":0", ":0.0", ":123.1"] {
        assert!(local_display(name));
    }
    for name in ["", "localhost:10.0", "host:0", "unix:0", ":0.0.1", ":abc"] {
        assert!(!local_display(name));
    }
    let geometry = Geometry {
        width: 1920,
        height: 1080,
    };
    assert_eq!(geometry.point(0, 0), (0, 0));
    assert_eq!(geometry.point(u16::MAX, u16::MAX), (1919, 1079));
    assert_eq!(geometry.point(32768, 32768), (960, 540));
    assert_eq!(button_number(Button::Right), 3);
    assert_eq!(wheel_number(true, 1), 7);
}

#[test]
#[ignore = "run only under a disposable authenticated Xvfb display"]
fn native_xvfb_input_and_release() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test must run on a dedicated Xvfb display"
    );
    let mut native = NativeInput::open_display(&display, None, None)?;
    let key = Key::new(4).unwrap();
    let code = native.keyboard.code(key)?;
    native.conn.send_and_check_request(&x::SetInputFocus {
        revert_to: x::InputFocus::PointerRoot,
        focus: native.root,
        time: x::CURRENT_TIME,
    })?;
    let apply = |native: &mut NativeInput, sequence, event| {
        native
            .apply(Record { sequence, event })
            .with_context(|| format!("native test record {sequence}"))
    };
    apply(&mut native, 1, Event::Activate)?;
    apply(
        &mut native,
        2,
        Event::Move {
            x: u16::MAX,
            y: u16::MAX,
        },
    )?;
    let pointer = native
        .conn
        .wait_for_reply(native.conn.send_request(&x::QueryPointer {
            window: native.root,
        }))?;
    assert_eq!(
        (pointer.root_x(), pointer.root_y()),
        native.geometry.point(u16::MAX, u16::MAX)
    );
    apply(&mut native, 3, Event::Key { key, down: true })?;
    assert!(native.key_down(code)?);
    apply(
        &mut native,
        4,
        Event::Button {
            button: Button::Left,
            down: true,
        },
    )?;
    assert!(native.button_down(1)?);
    apply(&mut native, 5, Event::Deactivate)?;
    assert!(!native.key_down(code)? && !native.button_down(1)?);
    apply(&mut native, 6, Event::Activate)?;
    apply(&mut native, 7, Event::Key { key, down: true })?;
    native.conn.send_and_check_request(&x::UnmapWindow {
        window: native
            .indicator
            .as_ref()
            .expect("Fixture stop window")
            .window,
    })?;
    assert!(!native.poll()?);
    assert!(apply(&mut native, 8, Event::Move { x: 0, y: 0 }).is_err());
    native.release_all()?;
    assert!(!native.key_down(code)?);
    Ok(())
}
#[test]
#[ignore = "run only under a disposable authenticated Xvfb display"]
fn native_xvfb_bound_rechecks_approval_and_releases_on_invalidation() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test must run on a dedicated Xvfb display"
    );
    let approved = geometry::observe_on(&display)?;
    let mut stale = approved;
    stale.monitor ^= 1;
    assert!(NativeInput::open_display(&display, Some(stale), None).is_err());
    let mut native = NativeInput::open_display(&display, Some(approved), None)?;
    native.verify_bound()?;
    let key = Key::new(4).unwrap();
    let code = native.keyboard.code(key)?;
    native.conn.send_and_check_request(&x::SetInputFocus {
        revert_to: x::InputFocus::PointerRoot,
        focus: native.root,
        time: x::CURRENT_TIME,
    })?;
    native.apply(Record {
        sequence: 1,
        event: Event::Activate,
    })?;
    native.apply(Record {
        sequence: 2,
        event: Event::Key { key, down: true },
    })?;
    assert!(native.key_down(code)?);
    // A stop-window invalidation must still release the owned key in
    // bound mode; no new payload is accepted after consent disappears.
    native.conn.send_and_check_request(&x::UnmapWindow {
        window: native
            .indicator
            .as_ref()
            .expect("Fixture stop window")
            .window,
    })?;
    assert!(!native.poll()?);
    assert!(
        native
            .apply(Record {
                sequence: 3,
                event: Event::Move { x: 0, y: 0 }
            })
            .is_err()
    );
    native.release_all()?;
    assert!(!native.key_down(code)?);
    println!(
        "NATIVE_X11_BOUND_APPROVAL_PASS stale observation rejected; approved key released on stop"
    );
    Ok(())
}
#[test]
#[ignore = "run only under a disposable authenticated Xvfb display"]
fn native_xvfb_primary_change_invalidates_bound_session() -> Result<()> {
    use xcb::Xid;
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test must run on a dedicated Xvfb display"
    );
    let approved = geometry::observe_on(&display)?;
    let mut native = NativeInput::open_display(&display, Some(approved), None)?;
    let root = native.root;
    let primary = native
        .conn
        .wait_for_reply(
            native
                .conn
                .send_request(&randr::GetOutputPrimary { window: root }),
        )?
        .output();
    let resources = native.conn.wait_for_reply(
        native
            .conn
            .send_request(&randr::GetScreenResourcesCurrent { window: root }),
    )?;
    let output = *resources
        .outputs()
        .iter()
        .find(|o| o.resource_id() == approved.monitor)
        .context("Fixture output missing")?;
    let changed = if primary == output {
        randr::Output::none()
    } else {
        output
    };
    native
        .conn
        .send_and_check_request(&randr::SetOutputPrimary {
            window: root,
            output: changed,
        })?;
    let invalidated = native.verify_bound().is_err();
    // Restore the fixture's configuration before any other test.
    native
        .conn
        .send_and_check_request(&randr::SetOutputPrimary {
            window: root,
            output: primary,
        })?;
    assert!(invalidated);
    assert!(!native.poll()?);
    assert!(
        native
            .apply(Record {
                sequence: 1,
                event: Event::Activate
            })
            .is_err()
    );
    println!(
        "NATIVE_X11_PRIMARY_INVALIDATION_PASS actual RandR primary changed; no input after invalidation"
    );
    Ok(())
}
#[test]
#[ignore = "dedicated authenticated Xvfb display only"]
fn native_xvfb_accepted_input_cues_use_last_move_and_clear_on_end() -> Result<()> {
    use crate::entry_portal::Phase;
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb required"
    );
    let approved = geometry::observe_on(&display)?;
    let mut native = NativeInput::open_display(&display, Some(approved), None)?;
    native.enable_entry_portal(PortalStyle::Reduced);
    let events = [
        Event::Activate,
        Event::Move { x: 50000, y: 50000 },
        Event::Move { x: 60000, y: 60000 },
        Event::Deactivate,
        Event::Activate,
        Event::End,
    ];
    let expected = [
        None,
        Some((Phase::Arrival, 50000, 50000)),
        Some((Phase::Arrival, 50000, 50000)),
        Some((Phase::Departure, 60000, 60000)),
        None,
        None,
    ];
    for (i, (event, latest)) in events.into_iter().zip(expected).enumerate() {
        native.apply(Record {
            sequence: (i + 1).try_into()?,
            event,
        })?;
        assert_eq!(
            native
                .portal
                .as_ref()
                .context("Fixture visual worker")?
                .fixture_latest(),
            latest
        );
    }
    native.release_all()?;
    assert!(native.portal.is_none());
    println!(
        "NATIVE_X11_CUE_ACCEPTANCE_PASS native commit precedes visual mailbox; first move, last release, end/cleanup"
    );
    Ok(())
}
