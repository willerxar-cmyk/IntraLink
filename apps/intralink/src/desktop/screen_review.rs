//! Fully local read-only screen review. No socket, clipboard, vault mutation,
//! input forwarding or automatic trust is introduced here.
use super::{
    pairing::{
        ACCENT, APPROVE, Action, BG, CANCEL, INK, MUTED, PRIMARY, ReviewInput, SURFACE, VERIFIED,
        button, hit, label, position, present,
    },
    workspace::Target,
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    overview::{self, HEIGHT, Rect, WIDTH},
    profile_limits::ReceiverLimits,
    workspace::MAX_DEVICES,
};
use intralink_transport::online::RelayRoute;
use minifb::{Key, MouseButton};
use std::time::{Duration, Instant};

const PER_PAGE: usize = 4;
const CARD: u32 = 0x223245;

#[derive(Debug, PartialEq, Eq)]
enum Page {
    Origin(String),
    Peers(Vec<PeerReview>),
}

#[derive(Debug, PartialEq, Eq)]
struct PeerReview {
    label: String,
    identity: String,
    route: String,
}

fn pages(targets: &[Target], native: Option<&RelayRoute>) -> Result<Vec<Page>> {
    ensure!(
        (1..=MAX_DEVICES).contains(&targets.len()),
        "Select 1-8 paired CLIENTs"
    );
    let mut result = Vec::new();
    if let Some(route) = native {
        ensure!(route.is_native(), "Native route must be explicit");
        let origin = route.to_string();
        ensure!(
            origin.len() <= 512 && origin.is_ascii(),
            "Origin is too long for review"
        );
        // Re-apply the graphical renderer's exact character bounds, so a
        // future caller cannot hide any part of a reviewed origin.
        ensure!(
            super::pairing_form::rendezvous(&origin)? == *route,
            "Unreviewable origin"
        );
        result.push(Page::Origin(origin));
    }
    let records = targets
        .iter()
        .map(|target| {
            ensure!(
                target.name.len() <= 48 && target.name.is_ascii(),
                "Invalid paired label"
            );
            ensure!(
                target.mode.protocol == ViewProtocol::Bounded
                    && target.mode.limits == ReceiverLimits::MAX,
                "Guided screen review requires the displayed bounded receiver ceiling"
            );
            let route = if native.is_some() {
                ensure!(
                    target.route.is_none() && target.mode.bound_display,
                    "Native screen review cannot contain an address fallback"
                );
                "DIRECT P2P / IDENTITY ONLY".to_owned()
            } else {
                ensure!(
                    !target.mode.bound_display,
                    "Local guided viewer requires v12"
                );
                let route = target
                    .route
                    .as_ref()
                    .context("Missing saved local address")?;
                let ip = route.host().parse::<std::net::Ipv4Addr>()?;
                ensure!(ip.is_private(), "Choose a saved private IPv4 route");
                format!("{ip}:{}", route.port())
            };
            Ok(PeerReview {
                label: target.name.clone(),
                identity: target.identity.to_string(),
                route,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut iter = records.into_iter();
    loop {
        let group = iter.by_ref().take(PER_PAGE).collect::<Vec<_>>();
        if group.is_empty() {
            break;
        }
        result.push(Page::Peers(group));
    }
    Ok(result)
}

fn render(canvas: &mut [u32], page: &Page, number: usize, total: usize, remaining: u64) {
    label(
        canvas,
        48,
        20,
        "INTRALINK / READ-ONLY SCREEN ACCESS",
        2,
        ACCENT,
    );
    label(
        canvas,
        48,
        49,
        &format!("REVIEW {} / {}", number + 1, total),
        3,
        INK,
    );
    label(
        canvas,
        48,
        85,
        "NO KEYBOARD OR MOUSE CONTROL / EACH CLIENT MUST APPROVE",
        2,
        MUTED,
    );
    match page {
        Page::Origin(origin) => {
            label(
                canvas,
                48,
                124,
                "TRUSTED HTTPS RENDEZVOUS / DIRECT P2P ONLY",
                2,
                INK,
            );
            // Exact canonical URL, DNS/hex case is immaterial. No paths,
            // credentials, query parameters or hidden truncated suffixes.
            for (index, row) in origin.as_bytes().chunks(72).enumerate() {
                let row = std::str::from_utf8(row).expect("validated ASCII origin");
                label(canvas, 48, 155 + index * 18, row, 2, INK);
            }
            label(
                canvas,
                48,
                308,
                "THIS SERVICE SEES PUBLIC IDS AND ENCRYPTED CONNECTION METADATA",
                1,
                MUTED,
            );
            label(
                canvas,
                48,
                329,
                "NO RELAY FALLBACK / NO AUTOMATIC RECONNECT",
                2,
                ACCENT,
            );
        }
        Page::Peers(peers) => {
            for (index, peer) in peers.iter().enumerate() {
                let y = 112 + index * 65;
                overview::fill(
                    canvas,
                    Rect {
                        x: 48,
                        y,
                        w: 864,
                        h: 60,
                    },
                    CARD,
                );
                label(canvas, 60, y + 6, &peer.label, 2, INK);
                label(canvas, 60, y + 24, &peer.identity, 2, INK);
                label(canvas, 60, y + 43, &peer.route, 1, MUTED);
            }
        }
    }
    label(
        canvas,
        48,
        382,
        &format!("RECEIVER CEILING 1080P / 60 FPS     REVIEW {remaining} S LEFT"),
        1,
        MUTED,
    );
}

/// Share the original review's separate verification and confirmation gate.
pub(super) fn approve_screen_page(
    deadline: Instant,
    action_label: &str,
    render_content: impl FnMut(&mut [u32], u64),
) -> Result<()> {
    approve_local_page(
        "IntraLink | Review screen access",
        deadline,
        action_label,
        render_content,
    )
}

fn render_local_page(
    canvas: &mut [u32],
    remaining: u64,
    verified: bool,
    action_label: &str,
    mut render_content: impl FnMut(&mut [u32], u64),
) {
    canvas.fill(BG);
    render_content(canvas, remaining);
    overview::fill(canvas, VERIFIED, SURFACE);
    overview::fill(
        canvas,
        Rect {
            x: 64,
            y: 411,
            w: 24,
            h: 24,
        },
        if verified { ACCENT } else { 0x425266 },
    );
    if verified {
        label(canvas, 70, 416, "X", 2, BG);
    }
    label(canvas, 102, 416, "I REVIEWED THE DISPLAYED DETAILS", 2, INK);
    label(
        canvas,
        48,
        452,
        "SPACE VERIFY / ENTER CONTINUE / ESC CANCEL",
        1,
        MUTED,
    );
    button(canvas, CANCEL, "CANCEL", SURFACE);
    button(
        canvas,
        APPROVE,
        action_label,
        if verified { PRIMARY } else { 0x35404e },
    );
}

/// The same separate verification/confirmation gate for local vault
/// management. Merely presenting metadata cannot authorize a change.
pub(super) fn approve_local_page(
    title: &str,
    deadline: Instant,
    action_label: &str,
    mut render_content: impl FnMut(&mut [u32], u64),
) -> Result<()> {
    super::require_graphical_environment()?;
    let mut window = super::app_shell::acquire(title)?;
    let mut canvas = vec![0; WIDTH * HEIGHT];
    let mut input = ReviewInput::default();
    let mut painted = None;
    while window.is_open() && !window.escape_pressed(true) {
        let remaining = deadline.saturating_duration_since(Instant::now()).as_secs();
        ensure!(remaining > 0, "Local review expired; no action authorized");
        let state = (remaining, input.verified);
        if painted != Some(state) {
            render_local_page(
                &mut canvas,
                remaining,
                input.verified,
                action_label,
                &mut render_content,
            );
            painted = Some(state);
        }
        present(&mut window, &canvas)?;
        if !window.is_open() || window.escape_pressed(true) {
            break;
        }
        let at = position(&window).and_then(|(x, y)| hit(x, y));
        match input.step(
            window.is_active(),
            window.get_mouse_down(MouseButton::Left),
            at,
            window.is_key_down(Key::Space),
            window.is_key_down(Key::Enter),
        ) {
            Some(Action::Approve) => {
                ensure!(
                    Instant::now() < deadline,
                    "Local review expired; no action authorized"
                );
                return Ok(());
            }
            Some(Action::Cancel) => break,
            _ => {}
        }
    }
    Err(window.closed_or_canceled("Local review canceled; no action authorized"))
}

pub(super) fn approve(targets: &[Target], native: Option<&RelayRoute>) -> Result<()> {
    let pages = pages(targets, native)?;
    let deadline = Instant::now() + Duration::from_secs(300);
    for (index, page) in pages.iter().enumerate() {
        approve_screen_page(
            deadline,
            if index + 1 == pages.len() {
                "START VIEWING"
            } else {
                "NEXT REVIEW"
            },
            |canvas, remaining| render(canvas, page, index, pages.len(), remaining),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::desktop::CodecMode;
    use intralink_transport::desktop::ViewMode;
    use intralink_vault::Route;

    fn target(index: u8, native: bool) -> Target {
        let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded);
        Target {
            name: format!("client-{index}"),
            identity: iroh::SecretKey::from_bytes(&[index; 32]).public(),
            route: (!native).then(|| Route::new("192.168.1.4", 45100).unwrap()),
            mode: if native {
                mode.with_display_binding()
            } else {
                mode
            },
        }
    }

    #[test]
    fn review_contains_every_pinned_identity_and_complete_origin() -> Result<()> {
        let targets = (1..=8).map(|i| target(i, true)).collect::<Vec<_>>();
        let route = super::super::pairing_form::rendezvous("https://relay.example.org:8443")?;
        let pages = pages(&targets, Some(&route))?;
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0], Page::Origin(route.to_string()));
        let mut identities = Vec::new();
        for page in &pages[1..] {
            let Page::Peers(rows) = page else {
                panic!("Expected peer review")
            };
            assert_eq!(rows.len(), 4);
            identities.extend(rows.iter().map(|r| r.identity.clone()));
            assert!(rows.iter().all(|r| r.route == "DIRECT P2P / IDENTITY ONLY"));
        }
        assert_eq!(
            identities,
            targets
                .iter()
                .map(|t| t.identity.to_string())
                .collect::<Vec<_>>()
        );
        let mut canvas = vec![0; WIDTH * HEIGHT];
        for (index, page) in pages.iter().enumerate() {
            render(&mut canvas, page, index, pages.len(), 299);
            assert!(canvas[112 * WIDTH..382 * WIDTH].contains(&INK));
        }
        Ok(())
    }

    #[test]
    fn rejects_route_mixing_public_and_empty_selection() -> Result<()> {
        assert!(pages(&[], None).is_err());
        let route = super::super::pairing_form::rendezvous("https://relay.example.org")?;
        assert!(pages(&[target(1, false)], Some(&route)).is_err());
        assert!(pages(&[target(1, true)], None).is_err());
        let mut local = target(1, false);
        local.route = Some(Route::new("8.8.8.8", 45100)?);
        assert!(pages(&[local], None).is_err());
        let mut reduced = target(1, false);
        reduced.mode = reduced
            .mode
            .with_limits(ReceiverLimits::new(720, 30).unwrap());
        assert!(pages(&[reduced], None).is_err());
        assert_eq!(pages(&[target(1, false)], None)?.len(), 1);
        Ok(())
    }

    #[test]
    #[ignore = "requires native local graphical desktop; generated review only"]
    fn generated_screen_review_presents_native_pages() -> Result<()> {
        use minifb::{Window, WindowOptions};
        super::super::require_graphical_environment()?;
        let targets = (1..=8).map(|i| target(i, true)).collect::<Vec<_>>();
        let route = super::super::pairing_form::rendezvous("https://relay.example.org:8443")?;
        let pages = pages(&targets, Some(&route))?;
        let mut window = Window::new(
            "IntraLink | Generated screen review",
            WIDTH,
            HEIGHT,
            WindowOptions::default(),
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        window.set_target_fps(30);
        let mut canvas = vec![0; WIDTH * HEIGHT];
        for (index, page) in pages.iter().enumerate() {
            canvas.fill(0x101923);
            render(&mut canvas, page, index, pages.len(), 299);
            for _ in 0..8 {
                window
                    .update_with_buffer(&canvas, WIDTH, HEIGHT)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                ensure!(window.is_open(), "Generated review closed");
            }
        }
        println!("SCREEN_REVIEW_NATIVE_PASS pages=3 submissions=24 network=false");
        Ok(())
    }

    #[test]
    fn active_approve_button_contrasts_with_background_and_labels() -> Result<()> {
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

        let review_pages = pages(&[target(1, false)], None)?;
        let mut canvas = vec![0; WIDTH * HEIGHT];
        render_local_page(&mut canvas, 299, false, "START VIEWING", |buf, rem| {
            render(buf, &review_pages[0], 0, review_pages.len(), rem);
        });
        assert_eq!(canvas[APPROVE.y * WIDTH + APPROVE.x], 0x35404e);

        render_local_page(&mut canvas, 299, true, "START VIEWING", |buf, rem| {
            render(buf, &review_pages[0], 0, review_pages.len(), rem);
        });
        let fill = canvas[APPROVE.y * WIDTH + APPROVE.x];
        assert_eq!(fill, PRIMARY);
        assert_eq!(fill, 0x097668);
        let edge = contrast(fill, BG);
        let label = contrast(INK, fill);
        assert!(edge >= 3.0, "button {fill:#08x} edge {edge:.2}");
        assert!(label >= 4.5, "button {fill:#08x} label {label:.2}");
        Ok(())
    }
}
