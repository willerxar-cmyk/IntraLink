//! Explicit local launch and route review for the native X11 BASE.
use super::{Args, Control, Entry, OnlineBase, PadEvent, TICK, Target, Window};
use crate::{
    desktop::{
        device_picker::{self, Kind},
        require_graphical_terminal,
    },
    input_slots::input_route,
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
            self.online_relay.is_none() || !self.choose && self.device.len() == 1,
            "Online preview requires one explicit paired CLIENT"
        );
        require_graphical_terminal()?;
        ensure!(
            self.bound_display,
            "Linux control-desktop requires explicit --bound-display"
        );
        ensure!(
            self.online_relay.is_some() != self.input_port.is_some(),
            "Select exactly one online or LAN route"
        );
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
            device_picker::choose(&profile, Kind::Control).await?.0
        } else {
            self.device
        };
        ensure!(
            (1..=MAX_DEVICES).contains(&names.len()),
            "Select 1-8 paired CLIENTs"
        );
        let mut entries = Vec::with_capacity(names.len());
        let mut identities = BTreeSet::new();
        for name in names {
            let peer = profile.peer(&name, Direction::Outbound)?;
            let identity = peer.identity()?;
            ensure!(identities.insert(identity), "Duplicate CLIENT identity");
            let route = peer.route().context("Missing saved screen route")?.clone();
            ensure!(
                self.input_port.is_none_or(|p| route.port() != p),
                "Use a distinct input listener port"
            );
            let input = input_route(&route, self.input_port)?;
            if let Some(relay) = &self.online_relay {
                crate::local::approve(&format!(
                    "ONLINE BASE: {name} ({identity}) via {relay}. The selected relay sees endpoint identity and connection metadata; QUIC authentication and encryption remain end-to-end. No LAN fallback. The CLIENT must approve each capability locally. F12 releases; Escape closes."
                ))?;
            } else {
                println!(
                    "CLIENT: {name} ({identity}) / screen {}:{} / input {}:{}",
                    route.host(),
                    route.port(),
                    input.host(),
                    input.port()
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
        println!(
            "Choose each capability locally. CLIENT must approve separately. ARM INPUT, enter content. F12 releases; Escape closes. No global input."
        );
        let mut window = Window::open_visual()?;
        let mut control = Control::new(entries)?;
        control.spatial.set_path(path);
        control.present(&mut window).await?;
        let online = if let Some(relay) = self.online_relay {
            window.set_title("IntraLink | ONLINE / Screen + Input / SAFE")?;
            let registration = relay.bind(
                secret.clone(),
                intralink_transport::online::Scopes::default(),
            );
            tokio::pin!(registration);
            let endpoint = loop {
                tokio::select! {
                    result=&mut registration=>break result?,
                    _=sleep(TICK)=>{
                        let poll=window.poll()?;
                        if poll.closed || poll.events.iter().any(|event| matches!(event, PadEvent::Local)) { return Ok(()); }
                    }
                }
            };
            let online = OnlineBase {
                endpoint,
                relay: relay.clone(),
            };
            let entry = &mut control.entries[0];
            entry.screen.online = Some(online.clone());
            entry.input.online = Some(online.clone());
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
