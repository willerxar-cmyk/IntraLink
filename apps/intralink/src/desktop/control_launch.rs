//! Foreground Windows BASE launch, preserving the CLI and guided authorization boundaries.
use super::*;
use crate::desktop::{
    device_picker::{self, Kind},
    guided_control,
};
use intralink_transport::online::RelayRoute;
use intralink_vault::{Direction, SessionKind, SessionVault};
use std::path::Path;

pub(crate) async fn run(
    path: &Path,
    device: Vec<String>,
    choose: bool,
    input_port: Option<u16>,
    mode: ViewMode,
    relay: Option<intralink_transport::online::RelayRoute>,
    tailnet_mode: super::super::tailnet::Mode,
) -> Result<()> {
    run_inner(
        path,
        (device, choose),
        input_port,
        mode,
        relay,
        tailnet_mode,
        None,
    )
    .await
}

pub(in crate::desktop) async fn run_graphical(
    path: &Path,
    unlock: guided_control::Unlock,
    input_port: Option<u16>,
    relay: Option<RelayRoute>,
    edges: bool,
) -> Result<()> {
    ensure!(
        !edges || relay.as_ref().is_some_and(RelayRoute::is_native),
        "Spatial KVM requires native direct routing"
    );
    run_inner(
        path,
        (Vec::new(), true),
        input_port,
        guided_control::view_mode(),
        relay,
        if edges {
            super::super::tailnet::Mode::NativeEdges
        } else {
            super::super::tailnet::Mode::Disabled
        },
        Some(unlock),
    )
    .await
}

async fn run_inner(
    path: &Path,
    selection: (Vec<String>, bool),
    input_port: Option<u16>,
    mode: ViewMode,
    relay: Option<RelayRoute>,
    tailnet_mode: super::super::tailnet::Mode,
    unlock: Option<guided_control::Unlock>,
) -> Result<()> {
    let guided = unlock.is_some();
    let (device, choose) = selection;
    let tailnet = tailnet_mode.enabled();
    let edges = tailnet_mode.edges();
    if mode.parallel_media {
        ensure!(
            mode.bound_display
                && mode.codec == intralink_core::desktop::CodecMode::Jpeg
                && relay.is_none()
                && !tailnet,
            "Parallel media requires direct bound JPEG"
        );
        println!(
            "Explicit direct LAN v14 parallel JPEG screen; input/3 unchanged. No protocol fallback."
        );
    }
    ensure!(
        !edges || tailnet || relay.as_ref().is_some_and(|r| r.is_native()),
        "Remote KVM needs Tailnet or native direct mode"
    );
    ensure!(
        (choose && device.is_empty())
            || (!choose && (1..=intralink_core::workspace::MAX_DEVICES).contains(&device.len())),
        "Select 1-8 paired CLIENTs"
    );
    ensure!(
        device.iter().collect::<BTreeSet<_>>().len() == device.len(),
        "Duplicate CLIENT selection"
    );
    ensure!(
        !edges || choose || device.len() >= 2,
        "Remote edge preview requires at least two selected CLIENTs"
    );
    guided_control::require_environment(guided)?;
    ensure!(
        usize::from(relay.is_some()) + usize::from(input_port.is_some()) + usize::from(tailnet)
            == 1,
        "Select exactly one LAN, relay or Tailnet route"
    );
    ensure!(
        relay.is_none() && !tailnet || mode.bound_display,
        "Online preview requires bound display"
    );
    ensure!(
        input_port.is_none_or(|p| p != 0),
        "Input port must be nonzero"
    );
    let tailnet_status = if tailnet {
        Some(super::super::tailnet::Status::read().await?)
    } else {
        None
    };
    let shared_route = if let Some(status) = &tailnet_status {
        Some(super::super::shared_route::SharedRoute::Tailnet {
            address: std::net::SocketAddrV4::new(status.local, 0),
            edges,
        })
    } else {
        relay.map(|r| {
            if edges {
                super::super::shared_route::SharedRoute::NativeEdges(r)
            } else {
                super::super::shared_route::SharedRoute::Relay(r)
            }
        })
    };
    // Fixed nonblocking order. These leases also serialize the legacy
    // separate desktop commands and forbid any profile mutation.
    let screen_vault = SessionVault::lock(path, SessionKind::Screen)?;
    let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
    let profile = guided_control::load(&screen_vault, unlock)?;
    ensure!(
        profile.role().can_initiate(),
        "Profile cannot initiate sessions"
    );
    let names = if guided {
        device_picker::choose_graphical_control(&profile, shared_route.is_some()).await?
    } else if choose {
        let (names, _) = device_picker::choose(
            &profile,
            Kind::Control {
                native: shared_route
                    .as_ref()
                    .is_some_and(crate::desktop::shared_route::SharedRoute::native_peer),
            },
        )
        .await?;
        names
    } else {
        device
    };
    ensure!(
        (1..=intralink_core::workspace::MAX_DEVICES).contains(&names.len()),
        "Select 1-8 paired CLIENTs"
    );
    ensure!(
        !edges || names.len() >= 2,
        "Remote edge preview requires at least two selected CLIENTs"
    );
    let mut targets = Vec::new();
    let mut identities = BTreeSet::new();
    for name in names {
        let peer = profile.peer(&name, Direction::Outbound)?;
        let (route, input_route) = if guided {
            guided_control::selected_routes(peer, shared_route.as_ref(), input_port)?
        } else {
            super::super::shared_route::selected_routes(peer, shared_route.as_ref(), input_port)?
        };
        if let Some(status) = &tailnet_status {
            status.peer(route.as_ref().context("Tailnet address route missing")?)?;
        }
        let identity = peer.identity()?;
        ensure!(identities.insert(identity), "Duplicate CLIENT identity");
        targets.push((
            Target {
                name,
                identity,
                route,
                mode,
            },
            input_route,
        ));
    }
    let secret = profile.secret_key();
    drop(profile);
    if guided {
        guided_control::review_base(
            targets
                .iter()
                .map(|(target, input)| (target, input.as_ref())),
            shared_route.as_ref(),
        )?;
    } else if let Some(shared) = &shared_route {
        for (target, _) in &targets {
            println!(
                "ONLINE CLIENT: {} ({}) / {}",
                target.name,
                target.identity,
                super::super::shared_route::address_label(target.route.as_ref())
            );
        }
        crate::local::approve(&format!(
            "ONLINE BASE: {} selected CLIENT(s) via {shared}. The network operator may see connection metadata; QUIC peer authentication and encryption remain end-to-end. No alternate route or LAN fallback. Each CLIENT must approve its capabilities locally. F12 releases; Escape closes.",
            targets.len()
        ))?;
    }
    crate::desktop::app_shell::suspend();
    if targets.len() > 1 {
        return multi::run(path, targets, &secret, shared_route).await;
    }
    let (target, input_route) = targets.pop().context("Missing selected CLIENT")?;
    if shared_route.is_none() {
        println!(
            "CLIENT: {} ({})\nScreen route: {}\nInput route: {}\nStarts SAFE; click each capability separately. CLIENT must approve both. F12 releases; Escape closes.",
            target.name,
            target.identity,
            super::super::shared_route::address_label(target.route.as_ref()),
            super::super::shared_route::address_label(input_route.as_ref())
        );
    }
    let mut window = Window::new(
        if shared_route.is_some() {
            "IntraLink | ONLINE / Screen + Input / SAFE"
        } else {
            "IntraLink | Screen + Input / SAFE"
        },
        1280,
        720,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("Unified control window: {e}"))?;
    window.set_target_fps(0);
    let mut viewer = Viewer::new();
    viewer.bound_mode = mode.bound_display;
    // Paint and establish a fresh visible UI before any listener connection.
    let chrome = viewer.chrome(&window);
    viewer.canvas.chrome(&target.name, chrome);
    viewer.canvas.placeholder(Lane::Idle, None);
    window
        .update_with_buffer(&viewer.canvas.pixels, canvas::WIDTH, canvas::HEIGHT)
        .map_err(|e| anyhow::anyhow!("Unified window: {e}"))?;
    viewer.last_chrome = Some(chrome);
    // The shared relay registration is owner-approved and outbound only.
    // Keep the visible BASE responsive while registering.
    let online = if let Some(route) = shared_route {
        let Some(online) = OnlineBase::register(route, &secret, || {
            window.update();
            Ok(window.is_open()
                && intralink_input_win::indicator_visible(window.get_window_handle() as usize)
                && !stop_key(&window))
        })
        .await?
        else {
            return Ok(());
        };
        online.attach(&mut viewer.screen, &mut viewer.input);
        Some(online)
    } else {
        None
    };
    let result = async {
        loop {
            if !viewer
                .tick(&mut window, &target, input_route.as_ref(), &secret)
                .await?
            {
                break;
            }
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    // Cancel both producers before waiting on either cleanup. In particular
    // input must not stay active while video decoding or shutdown stalls.
    viewer.screen.stop();
    viewer.disarm(&mut window).await;
    let cleanup = if viewer.unsafe_input {
        viewer.input.close(true).await;
        Err(crate::desktop::session_notice::InputUnconfirmed.into())
    } else {
        viewer.input.end(&mut window).await
    };
    viewer.screen.close().await;
    if let Some(online) = online {
        online.endpoint.close().await;
    }
    crate::desktop::session_notice::finish_control(result, cleanup)
}
