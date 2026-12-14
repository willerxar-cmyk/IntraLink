use super::*;
use intralink_core::presentation::PresentationSurface;
use minifb::{ScaleMode, Window, WindowOptions};

fn display(w: u16, h: u16) -> Display {
    Display {
        width: w,
        height: h,
        scale: 100,
        rotation: 0,
    }
}
fn state() -> Chrome {
    Chrome {
        screen: Lane::Live,
        input: Lane::Live,
        state: InputState::Safe,
        verified: false,
        bound_mode: false,
        workspace: false,
        verify_pending: false,
        verify_allowed: true,
        arm_allowed: false,
        stale: false,
        display: Some(display(1080, 1920)),
    }
}

#[test]
fn displayed_video_content_excludes_both_letterboxes_and_maps_endpoints() {
    for (frame, d) in [
        ((960, 540), display(1080, 1920)),
        ((1920, 1080), display(1920, 1080)),
        ((1280, 720), display(1281, 1024)),
        ((960, 540), display(3440, 1440)),
    ] {
        let image = image_rect(frame).unwrap();
        let region = video_region(frame, d).unwrap();
        assert_eq!(normalized(region, (region.x, region.y)), Some((0, 0)));
        assert_eq!(
            normalized(region, (region.x + region.w - 1, region.y + region.h - 1)),
            Some((65535, 65535))
        );
        assert!(normalized(region, (region.x - 1, region.y)).is_none());
        assert!(normalized(region, (region.x, region.y - 1)).is_none());
        assert!(normalized(region, (region.x + region.w, region.y)).is_none());
        assert!(normalized(region, (region.x, region.y + region.h)).is_none());
        let (w, h) = fitted(
            (u32::from(d.width), u32::from(d.height)),
            (frame.0 as u32, frame.1 as u32),
        );
        let left = (frame.0 - w as usize) / 2;
        let top = (frame.1 - h as usize) / 2;
        for x in image.x..image.x + image.w {
            let sx = (x - image.x) * frame.0 / image.w;
            assert_eq!(
                (region.x..region.x + region.w).contains(&x),
                (left..left + w as usize).contains(&sx)
            );
        }
        for y in image.y..image.y + image.h {
            let sy = (y - image.y) * frame.1 / image.h;
            assert_eq!(
                (region.y..region.y + region.h).contains(&y),
                (top..top + h as usize).contains(&sy)
            );
        }
        assert!(region.y >= BODY_TOP * 2 && region.y + region.h <= BODY_BOTTOM * 2);
    }
    assert!(map_window((1280, 1000), (640.0, 100.0)).is_none());
    assert_eq!(map_window((1280, 720), (0.0, 0.0)), Some((0, 0)));
    assert_eq!(map_window((1280, 1000), (640.0, 500.0)), Some((960, 540)));
}

#[test]
fn local_controls_require_fresh_complete_clicks_and_arming_is_separate() {
    let mut chrome = state();
    let arm = Some((ARM.x * 2, ARM.y * 2));
    let verify = Some((VERIFY.x * 2, VERIFY.y * 2));
    assert_eq!(chrome.hit(arm), None);
    assert_eq!(chrome.hit(verify), Some(Action::Verify));
    chrome.verify_pending = true;
    assert_eq!(chrome.hit(arm), None);
    chrome.verified = true;
    chrome.arm_allowed = true;
    assert_eq!(chrome.hit(arm), Some(Action::Arm));
    assert_eq!(chrome.hit(Some((BODY.x, BODY.y))), None);
    let mut click = Click::default();
    assert_eq!(click.step(true, true, Some(Action::Arm)), None);
    assert_eq!(click.step(true, false, Some(Action::Arm)), None);
    assert_eq!(click.step(true, true, Some(Action::Arm)), None);
    assert_eq!(click.step(false, false, Some(Action::Arm)), None);
    assert_eq!(click.step(true, false, Some(Action::Arm)), None);
    assert_eq!(click.step(true, true, Some(Action::Arm)), None);
    assert_eq!(click.step(true, false, Some(Action::Verify)), None);
    assert_eq!(click.step(true, true, Some(Action::Arm)), None);
    assert_eq!(
        click.step(true, false, Some(Action::Arm)),
        Some(Action::Arm)
    );
}

#[test]
fn rendering_preserves_chrome_and_reuses_mapping_without_stale_screen_pixels() -> Result<()> {
    let mut surface = PresentationSurface::default();
    surface.update::<anyhow::Error>(1, (960, 540), |pixels| {
        pixels.resize(960 * 540, 0xff1234);
        Ok(())
    })?;
    let first = surface.snapshot_after(0).unwrap();
    let mut canvas = Canvas::new();
    canvas.chrome("Generated CLIENT", state());
    let toolbar = canvas.pixels[..BODY_TOP * 2 * WIDTH].to_vec();
    canvas.frame(&first)?;
    assert_eq!(canvas.pixels[..BODY_TOP * 2 * WIDTH], toolbar);
    let rect = image_rect(first.dimensions()).unwrap();
    assert_eq!(canvas.pixels[rect.y * WIDTH + rect.x], 0xff1234);
    let mapping = canvas.xmap.as_ptr();
    drop(first);
    surface.update::<anyhow::Error>(2, (960, 540), |pixels| {
        pixels.fill(0x3412ff);
        Ok(())
    })?;
    canvas.frame(&surface.snapshot_after(1).unwrap())?;
    assert_eq!(canvas.xmap.as_ptr(), mapping);
    canvas.placeholder(Lane::Ended, Some(display(1080, 1920)));
    assert!(
        canvas.pixels[BODY_TOP * 2 * WIDTH..BODY_BOTTOM * 2 * WIDTH]
            .iter()
            .all(|p| *p != 0xff1234 && *p != 0x3412ff)
    );
    assert!(canvas.image.is_none());
    Ok(())
}

#[test]
#[ignore = "requires local native desktop; generated media and UI only, no network or input"]
fn native_unified_window_presents_screen_and_input_only_states() -> Result<()> {
    let mut window = Window::new(
        "IntraLink | Generated unified preview",
        1280,
        720,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    window.set_target_fps(30);
    let mut canvas = Canvas::new();
    let mut chrome = state();
    let mut surface = PresentationSurface::default();
    surface.update::<anyhow::Error>(1, (960, 540), |pixels| {
        pixels.resize(960 * 540, 0);
        for (y, row) in pixels.chunks_exact_mut(960).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                *p = ((x as u32 & 255) << 16) | ((y as u32 & 255) << 8) | 0x55;
            }
        }
        Ok(())
    })?;
    canvas.chrome("GENERATED CLIENT", chrome);
    canvas.frame(&surface.snapshot_after(0).unwrap())?;
    for _ in 0..8 {
        window
            .update_with_buffer(&canvas.pixels, WIDTH, HEIGHT)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        assert!(window.is_open());
    }
    chrome.screen = Lane::Ended;
    chrome.verified = false;
    chrome.verify_allowed = false;
    chrome.arm_allowed = true;
    canvas.chrome("GENERATED CLIENT", chrome);
    canvas.placeholder(Lane::Ended, chrome.display);
    for _ in 0..8 {
        window
            .update_with_buffer(&canvas.pixels, WIDTH, HEIGHT)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        assert!(window.is_open());
    }
    println!(
        "NATIVE_UNIFIED_CONTROL_PASS 16 generated 1920x1080 submissions; no capture, connection or input"
    );
    Ok(())
}

#[test]
fn guidance_distinguishes_idle_connecting_failure_and_screen_only() {
    let mut chrome = state();
    chrome.bound_mode = true;
    chrome.input = Lane::Idle;
    assert!(chrome.guidance().starts_with("SCREEN ONLY"));
    chrome.input = Lane::Connecting;
    assert!(chrome.guidance().starts_with("CONNECTING"));
    chrome.input = Lane::Failed;
    assert!(chrome.guidance().starts_with("INPUT FAILED"));
    chrome.input = Lane::Live;
    assert!(chrome.guidance().starts_with("BOUND VIDEO"));
    chrome.verified = true;
    chrome.arm_allowed = true;
    assert!(chrome.guidance().starts_with("READY"));
    chrome.stale = true;
    assert!(chrome.guidance().starts_with("LAST FRAME"));
    chrome.stale = false;
    chrome.state = InputState::Waiting;
    assert!(chrome.guidance().starts_with("ENTER REVIEWED"));
    chrome.state = InputState::Active;
    assert!(chrome.guidance().starts_with("F12"));
}

#[test]
fn bound_mode_cannot_manually_override_a_missing_or_mismatched_binding() {
    let mut chrome = state();
    chrome.bound_mode = true;
    chrome.verify_allowed = true;
    chrome.verified = false;
    chrome.arm_allowed = false;
    assert_eq!(chrome.hit(Some((VERIFY.x * 2, VERIFY.y * 2))), None);
    assert_eq!(chrome.hit(Some((ARM.x * 2, ARM.y * 2))), None);
    chrome.verified = true;
    chrome.arm_allowed = true;
    assert_eq!(chrome.hit(Some((VERIFY.x * 2, VERIFY.y * 2))), None);
    assert_eq!(chrome.hit(Some((ARM.x * 2, ARM.y * 2))), Some(Action::Arm));
}

#[test]
fn active_button_fills_contrast_with_toolbar_and_labels() {
    fn luminance(rgb: u32) -> f64 {
        let linear = |shift: u32| {
            let c = f64::from((rgb >> shift) & 255) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    for fill in [DANGER, BUTTON] {
        let edge = contrast(fill, BG);
        let label = contrast(INK, fill);
        assert!(edge >= 3.0, "button {fill:#08x} edge {edge:.2}");
        assert!(label >= 4.5, "button {fill:#08x} label {label:.2}");
    }

    let mut canvas = Canvas::new();
    let mut chrome = state();
    canvas.chrome("GENERATED CLIENT", chrome);
    assert_eq!(canvas.pixels[SCREEN.y * 2 * WIDTH + SCREEN.x * 2], DANGER);
    assert_eq!(canvas.pixels[SCREEN.y * 2 * WIDTH + SCREEN.x * 2], 0xb34153);
    assert_eq!(canvas.pixels[VERIFY.y * 2 * WIDTH + VERIFY.x * 2], BUTTON);
    assert_eq!(canvas.pixels[VERIFY.y * 2 * WIDTH + VERIFY.x * 2], 0x097668);
    assert_eq!(canvas.pixels[ARM.y * 2 * WIDTH + ARM.x * 2], 0x35404e);
    assert_eq!(canvas.pixels[CLOSE.y * 2 * WIDTH + CLOSE.x * 2], DANGER);

    chrome.screen = Lane::Idle;
    chrome.verified = true;
    chrome.arm_allowed = true;
    canvas.chrome("GENERATED CLIENT", chrome);
    assert_eq!(canvas.pixels[SCREEN.y * 2 * WIDTH + SCREEN.x * 2], BUTTON);
    assert_eq!(canvas.pixels[ARM.y * 2 * WIDTH + ARM.x * 2], BUTTON);
}
