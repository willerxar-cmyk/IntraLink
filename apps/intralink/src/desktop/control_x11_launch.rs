//! Explicit local launch and route review for the native X11 BASE.
use super::{Args, Control, Entry, OnlineBase, PadEvent, TICK, Target, Window};
use crate::desktop::{
    device_picker::{self, Kind},
    guided_control,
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
        self.run_inner(path, None).await
    }

    pub(in crate::desktop) async fn run_graphical(
        path: &Path,
        unlock: guided_control::Unlock,
        input_port: Option<u16>,
        relay: Option<intralink_transport::online::RelayRoute>,
        edges: bool,
    ) -> Result<()> {
        ensure!(
            !edges
                || relay
                    .as_ref()
                    .is_some_and(intralink_transport::online::RelayRoute::is_native),
            "Spatial KVM requires native direct routing"
        );
        let native_peer = relay.is_some();
        Self {
            device: Vec::new(),
            choose: true,
            input_port,
            online_relay: relay,
            tailnet: false,
            native_peer,
            tailnet_edges: false,
            native_edges: edges,
            bound_display: true,
            parallel_media: false,
            max_height: 1080,
            max_fps: 60,
            codec: crate::MediaMode::Compact,
        }
        .run_inner(path, Some(unlock))
        .await
    }

    async fn run_inner(self, path: &Path, unlock: Option<guided_control::Unlock>) -> Result<()> {
        let guided = unlock.is_some();
        ensure!(
            !self.parallel_media
                || (self.bound_display
                    && self.online_relay.is_none()
                    && !self.tailnet
                    && intralink_core::desktop::CodecMode::from(self.codec)
                        == intralink_core::desktop::CodecMode::Jpeg),
            "Parallel media requires --bound-display --codec jpeg on direct LAN"
        );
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
        guided_control::require_environment(guided)?;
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
        let mode = if guided {
            guided_control::view_mode()
        } else {
            ViewMode::new(self.codec.into(), ViewProtocol::Bounded)
                .with_limits(limits)
                .with_display_binding()
        };
        let mode = if self.parallel_media {
            println!(
                "Explicit direct LAN v14 parallel JPEG screen; input/3 unchanged. No protocol fallback."
            );
            mode.with_parallel_media()
        } else {
            mode
        };
        // Check the actual local X11 boundary before vault unlock or GUI selection.
        intralink_input_x11::observe_primary()?;
        let vault = SessionVault::lock(path, SessionKind::Screen)?;
        let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
        let profile = guided_control::load(&vault, unlock)?;
        ensure!(
            profile.role().can_initiate(),
            "Profile cannot initiate sessions"
        );
        let names = if guided {
            device_picker::choose_graphical_control(&profile, shared_route.is_some()).await?
        } else if self.choose {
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
            let (route, input) = if guided {
                guided_control::selected_routes(peer, shared_route.as_ref(), self.input_port)?
            } else {
                crate::desktop::shared_route::selected_routes(
                    peer,
                    shared_route.as_ref(),
                    self.input_port,
                )?
            };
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
        if guided {
            guided_control::review_base(
                entries
                    .iter()
                    .map(|entry| (&entry.target, entry.route.as_ref())),
                shared_route.as_ref(),
            )?;
        } else if let Some(shared) = &shared_route {
            crate::local::approve(&format!(
                "ONLINE BASE: {} selected CLIENT(s) via {shared}. The network operator may see connection metadata; QUIC authentication and encryption remain end-to-end. No alternate route or LAN fallback. Each CLIENT must approve its capabilities locally. F12 releases; Escape closes.",
                entries.len()
            ))?;
        }
        println!(
            "Choose each capability locally. CLIENT must approve separately. ARM INPUT, enter content. F12 releases; Escape closes. No global input."
        );
        crate::desktop::app_shell::suspend();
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
        crate::desktop::session_notice::finish_control(run, cleanup)
    }
}
