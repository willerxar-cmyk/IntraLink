//! Explicit local launch and route review for the native X11 BASE.
use super::{Args, Control, Entry, OnlineBase, PadEvent, TICK, Target, Window};
use crate::{
    desktop::{
        device_picker::{self, Kind},
        require_graphical_terminal,
    },
    local::prompt_password,
};
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol, profile_limits::ReceiverLimits, workspace::MAX_DEVICES,
};
use intralink_transport::desktop::ViewMode;
use intralink_vault::{Direction, SessionKind, SessionVault};
use std::{collections::BTreeSet, path::Path};
use tokio::time::sleep;

impl Args {
    pub(crate) async fn run(self, path: &Path) -> Result<()> {
        ensure!(
            (self.choose && self.device.is_empty())
                || (!self.choose && (1..=MAX_DEVICES).contains(&self.device.len())),
            "Select 1-8 paired CLIENTs"
        );
        ensure!(
            self.device.iter().collect::<BTreeSet<_>>().len() == self.device.len(),
            "Duplicate CLIENT selection"
        );
        let edges = self.tailnet_edges || self.native_edges;
        ensure!(
            !edges || self.choose || self.device.len() >= 2,
            "Remote edge preview requires at least two selected CLIENTs"
        );
        require_graphical_terminal()?;
        ensure!(
            self.bound_display,
            "Linux control-desktop requires explicit --bound-display"
        );
        ensure!(
            usize::from(self.online_relay.is_some())
                + usize::from(self.input_port.is_some())
                + usize::from(self.tailnet)
                == 1,
            "Select exactly one LAN, relay or Tailnet route"
        );
        let tailnet_status = if self.tailnet {
            Some(crate::desktop::tailnet::Status::read().await?)
        } else {
            None
        };
        let shared_route = if let Some(status) = &tailnet_status {
            Some(crate::desktop::shared_route::SharedRoute::Tailnet {
                address: std::net::SocketAddrV4::new(status.local, 0),
                edges: self.tailnet_edges,
            })
        } else {
            self.online_relay
                .map(|r| if self.native_peer { r.native_peer() } else { r })
                .map(|r| {
                    if self.native_edges {
                        crate::desktop::shared_route::SharedRoute::NativeEdges(r)
                    } else {
                        crate::desktop::shared_route::SharedRoute::Relay(r)
                    }
                })
        };
        let limits = ReceiverLimits::new(self.max_height, self.max_fps)
            .context("Receiver limits require 540/720/1080 and 1-60 FPS")?;
        let mode = ViewMode::new(self.codec.into(), ViewProtocol::Bounded)
            .with_limits(limits)
            .with_display_binding();
        // Check the actual local X11 boundary before vault unlock or GUI selection.
        intralink_input_x11::observe_primary()?;
        let vault = SessionVault::lock(path, SessionKind::Screen)?;
        let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
        let password = prompt_password()?;
        let profile = vault.load(password.as_bytes())?;
        drop(password);
        ensure!(
            profile.role().can_initiate(),
            "Profile cannot initiate sessions"
        );
        let names = if self.choose {
            device_picker::choose(
                &profile,
                Kind::Control {
                    native: shared_route
                        .as_ref()
                        .is_some_and(crate::desktop::shared_route::SharedRoute::native_peer),
                },
            )
            .await?
            .0
        } else {
            self.device
        };
        ensure!(
            (1..=MAX_DEVICES).contains(&names.len()),
            "Select 1-8 paired CLIENTs"
        );
        ensure!(
            !edges || names.len() >= 2,
            "Remote edge preview requires at least two selected CLIENTs"
        );
        let mut entries = Vec::with_capacity(names.len());
        let mut identities = BTreeSet::new();
        for name in names {
            let peer = profile.peer(&name, Direction::Outbound)?;
            let identity = peer.identity()?;
            ensure!(identities.insert(identity), "Duplicate CLIENT identity");
            let (route, input) = crate::desktop::shared_route::selected_routes(
                peer,
                shared_route.as_ref(),
                self.input_port,
            )?;
            if let Some(status) = &tailnet_status {
                status.peer(route.as_ref().context("Tailnet address route missing")?)?;
            }
            let address_label = crate::desktop::shared_route::address_label;
            if shared_route.is_some() {
                println!(
                    "ONLINE CLIENT: {name} ({identity}) / {}",
                    address_label(route.as_ref())
                );
            } else {
                println!(
                    "CLIENT: {name} ({identity}) / screen {} / input {}",
                    address_label(route.as_ref()),
                    address_label(input.as_ref())
                );
            }
            entries.push(Entry::new(
                Target {
                    name,
                    identity,
                    route,
                    mode,
                },
                input,
            ));
        }
        let secret = profile.secret_key();
        drop(profile);
        if let Some(shared) = &shared_route {
            crate::local::approve(&format!(
                "ONLINE BASE: {} selected CLIENT(s) via {shared}. The network operator may see connection metadata; QUIC authentication and encryption remain end-to-end. No alternate route or LAN fallback. Each CLIENT must approve its capabilities locally. F12 releases; Escape closes.",
                entries.len()
            ))?;
        }
        println!(
            "Choose each capability locally. CLIENT must approve separately. ARM INPUT, enter content. F12 releases; Escape closes. No global input."
        );
        let mut window = Window::open_visual()?;
        let mut control = Control::new(entries)?;
        control.spatial.set_path(path);
        control.present(&mut window).await?;
        let online = if let Some(relay) = shared_route {
            window.set_title("IntraLink | ONLINE / Screen + Input / SAFE")?;
            let Some(online) = OnlineBase::register(relay, &secret, || {
                let poll = window.poll()?;
                Ok(!poll.closed
                    && !poll
                        .events
                        .iter()
                        .any(|event| matches!(event, PadEvent::Local)))
            })
            .await?
            else {
                return Ok(());
            };
            for entry in &mut control.entries {
                online.attach(&mut entry.screen, &mut entry.input);
            }
            control.reset_presentation();
            Some(online)
        } else {
            None
        };
        let run = async {
            loop {
                if !control.tick(&mut window, &secret).await? {
                    break;
                }
                sleep(TICK).await;
            }
            Ok::<(), anyhow::Error>(())
        }
        .await;
        let cleanup = control.shutdown(&mut window, run.is_err()).await;
        if let Some(online) = online {
            online.endpoint.close().await;
        }
        run.and(cleanup)
    }
}
