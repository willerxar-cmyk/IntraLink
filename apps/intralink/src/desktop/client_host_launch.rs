//! Local Windows CLIENT launch and approval.
use super::*;

impl Args {
    pub(crate) async fn run(self, path: &Path) -> Result<()> {
        self.run_inner(path, None).await
    }

    pub(in crate::desktop) async fn run_graphical(
        path: &Path,
        unlock: super::super::guided_control::Unlock,
        bind: Option<SocketAddr>,
        input_port: Option<u16>,
        relay: Option<intralink_transport::online::RelayRoute>,
    ) -> Result<()> {
        let native_peer = relay.is_some();
        Self {
            controller: String::new(),
            bind,
            input_port,
            online_relay: relay,
            tailnet: false,
            native_peer,
            bound_display: true,
            parallel_media: false,
            media_window: None,
            adaptive_media_window: false,
            precise_pacing: false,
            capture: CaptureBackend::Wgc,
            seconds: 3600,
            fps: 60,
            height: 1080,
            quality: 75,
            codec: crate::MediaMode::Compact,
            entry_portal: None,
            adaptive_resolution: false,
            negotiate_codec: false,
            negotiate_profile: true,
        }
        .run_inner(path, Some(unlock))
        .await
    }

    async fn run_inner(
        mut self,
        path: &Path,
        unlock: Option<super::super::guided_control::Unlock>,
    ) -> Result<()> {
        let guided = unlock.is_some();
        ensure!(
            !self.precise_pacing || cfg!(feature = "wgc-preview"),
            "Precise pacing requires Windows wgc-preview"
        );
        ensure!(
            self.parallel_media || (self.media_window.is_none() && !self.precise_pacing),
            "Local pacing/window options require parallel media"
        );
        let window = self
            .media_window
            .map(LocalCreditLimit::new)
            .unwrap_or(Some(LocalCreditLimit::MAX))
            .context("Invalid local media window")?;
        ensure!(
            !self.adaptive_media_window || (self.parallel_media && window.get() >= 2),
            "Adaptive media window requires parallel media and a maximum of at least two"
        );
        ensure!(
            !self.parallel_media
                || (self.bound_display
                    && self.online_relay.is_none()
                    && !self.tailnet
                    && intralink_core::desktop::CodecMode::from(self.codec)
                        == intralink_core::desktop::CodecMode::Jpeg),
            "Parallel media requires --bound-display --codec jpeg on direct LAN"
        );
        super::super::guided_control::require_environment(guided)?;
        let tailnet = if self.tailnet {
            Some(
                super::super::tailnet::Status::read()
                    .await?
                    .require_local(self.bind.context("Missing Tailscale bind")?)?,
            )
        } else {
            None
        };
        let shared_route = tailnet
            .map(super::super::shared_route::SharedRoute::tailnet_client)
            .or_else(|| {
                self.online_relay
                    .clone()
                    .map(|r| if self.native_peer { r.native_peer() } else { r })
                    .map(super::super::shared_route::SharedRoute::Relay)
            });
        let (screen_address, input_address) = match (&self.online_relay, self.bind, self.input_port)
        {
            (Some(_), None, None) if self.bound_display => (None, None),
            (None, Some(_), None) if tailnet.is_some() => (None, None),
            (None, Some(screen), Some(port)) => (Some(screen), Some(addresses(screen, port)?)),
            _ => anyhow::bail!("Select explicit private LAN ports or bound online relay"),
        };
        self.capture.validate()?;
        ensure!(
            self.capture != CaptureBackend::Auto,
            "Choose a concrete capture backend; use the separate calibration command for Auto"
        );
        let config = VideoConfig::new(self.height, self.fps, self.quality, u64::from(self.seconds))
            .context("Invalid approved video profile (height 540/720/1080)")?
            .with_mode(self.codec.into());
        let protocol = super::super::view_protocol(
            self.adaptive_resolution,
            self.negotiate_codec,
            self.negotiate_profile || self.bound_display,
        );
        // One unlock, same exact inbound grant. Retain both capability lanes
        // through all workers and cleanup. No duplicate listener per profile.
        let screen_vault = SessionVault::lock(path, SessionKind::Screen)?;
        let _input_vault = SessionVault::lock(path, SessionKind::Input)?;
        let profile = super::super::guided_control::load(&screen_vault, unlock)?;
        if guided {
            self.controller = super::super::guided_host::select_base(&profile)?.0;
        }
        ensure!(
            profile.role().can_receive(),
            "Profile cannot receive sessions"
        );
        let peer = profile
            .peer(&self.controller, Direction::Inbound)?
            .identity()?;
        let secret = profile.secret_key();
        drop(profile);
        // Intentionally one physical primary display for this initial
        // combined host. The legacy independent screen listener remains.
        let observed: Observed = observe_base()?;
        let physical = physical_primary()?;
        ensure!(
            physical.size() == (observed.display.width, observed.display.height),
            "Primary geometry mismatch"
        );
        let host_display = HostDisplay::select(observed.monitor)?;
        ensure!(
            host_display.size()
                == (
                    u32::from(observed.display.width),
                    u32::from(observed.display.height)
                ),
            "Primary capture geometry mismatch"
        );
        host_display.verify()?;
        let identity = host_display.identity();
        drop(host_display);
        let mut approved = Approved {
            media: ApprovedMedia {
                observed,
                binding: None,
                parallel_media: self.parallel_media,
                window,
                adaptive_window: self.adaptive_media_window,
                precise_pacing: self.precise_pacing,
                identity,
                config,
                backend: self.capture,
                protocol,
            },
            physical,
            screen_address,
            input_address,
            peer,
            portal: self.entry_portal.map(Into::into),
        };
        let identity = peer.to_string();
        let (screen_route, input_route) = if let Some(address) = tailnet {
            println!(
                "TAILNET: {address}; both independently approved lanes share this explicit UDP socket. No LAN or Iroh relay fallback. Review SCREEN and INPUT locally."
            );
            (format!("TAILNET {address}"), "SAME TAILNET SOCKET".into())
        } else if let Some(relay) = &self.online_relay {
            if self.native_peer {
                println!(
                    "NATIVE PEER: {relay} / rendezvous only before direct admission. Ephemeral IPv4/IPv6 UDP sockets; no Tailscale daemon. Loss of direct path closes the lane."
                );
                (
                    if guided {
                        "NATIVE P2P / REVIEWED HTTPS ORIGIN".into()
                    } else {
                        "NATIVE P2P (see terminal)".into()
                    },
                    "DIRECT IP REQUIRED".into(),
                )
            } else {
                println!(
                    "ONLINE RELAY: {relay} / no LAN fallback. The relay sees endpoint identity and connection metadata; end-to-end QUIC is still pinned and encrypted. Review local SCREEN and INPUT independently."
                );
                (format!("ONLINE {relay}"), format!("ONLINE {relay}"))
            }
        } else {
            (
                screen_address.context("Missing screen route")?.to_string(),
                input_address.context("Missing input route")?.to_string(),
            )
        };
        let description = format!(
            "{}P / {} FPS / {} SEC / {:?} / {:?} / {:?}{}{}",
            config.height(),
            config.fps(),
            config.seconds(),
            config.mode(),
            protocol,
            self.capture,
            if self.parallel_media {
                " / PARALLEL V14 JPEG + INPUT3"
            } else if self.bound_display {
                " / BOUND V13 + INPUT3"
            } else {
                ""
            },
            if self.parallel_media {
                format!(
                    " / WIN {}{}{}",
                    window.get(),
                    if self.adaptive_media_window {
                        " AUTO (2-MAX)"
                    } else {
                        ""
                    },
                    if self.precise_pacing {
                        " / PRECISE"
                    } else {
                        ""
                    }
                )
            } else {
                String::new()
            }
        );
        let details = Details {
            name: &self.controller,
            identity: &identity,
            display: observed.display,
            screen_route: &screen_route,
            input_route: &input_route,
            profile: &description,
        };
        if guided {
            if let Some(address) = screen_address {
                super::super::guided_host::verify_local_route(address)?;
            }
            if let Some(origin) = self.online_relay.as_ref() {
                super::super::guided_host::review_origin(
                    origin,
                    std::time::Instant::now() + Duration::from_secs(300),
                    "INTRALINK / CLIENT CONTROL",
                )?;
            }
        }
        crate::desktop::app_shell::suspend();
        let mut dashboard = Dashboard::open()?;
        println!(
            "BASE: {} ({peer})\nPrimary monitor: {} / {}x{}\nReview the separate permissions in the visible dashboard. No listener is open.",
            self.controller, observed.monitor, observed.display.width, observed.display.height
        );
        let Some(selection) = review(&mut dashboard, &details).await? else {
            return Ok(());
        };
        approved.verify_primary()?;
        if guided && let Some(address) = screen_address {
            super::super::guided_host::verify_local_route(address)?;
        }
        if self.bound_display {
            // Generate a fresh public random group identifier only after
            // explicit local approval. No key or binding is persisted.
            let nonce = *SecretKey::generate().public().as_bytes();
            approved.media.binding = Some(
                DisplayBinding::new(nonce, observed.monitor, observed.display)
                    .context("Invalid approved display binding")?,
            );
        }
        // Show the locked, stop-only phase BEFORE any listener opens.
        dashboard.paint(
            &details,
            Phase::Live {
                screen: if selection.screen {
                    Status::Waiting
                } else {
                    Status::Off
                },
                input: if selection.input {
                    Status::Waiting
                } else {
                    Status::Off
                },
            },
        )?;
        ensure!(
            !dashboard.closed(),
            "Local dashboard closed before starting"
        );
        let mut live = Live {
            screen: None,
            input: None,
            input_cleanup: None,
            screen_end: Status::Off,
            input_end: Status::Off,
        };
        let mut relay_endpoint = None;
        let mut router = None;
        let result = async {
            if let Some(route) = &shared_route {
                let scopes = intralink_transport::online::Scopes {
                    screen: selection.screen,
                    input: selection.input,
                };
                let registration = route.bind(secret.clone(), scopes);
                tokio::pin!(registration);
                let phase = Phase::Live {
                    screen: if selection.screen {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                    input: if selection.input {
                        Status::Waiting
                    } else {
                        Status::Off
                    },
                };
                let endpoint = loop {
                    tokio::select! {
                        result=&mut registration=>break result?,
                        _=sleep(TICK)=>{
                            dashboard.paint(&details,phase)?;
                            if dashboard.closed()||dashboard.action(phase).is_some(){return Ok(());}
                        }
                    }
                };
                relay_endpoint = Some(endpoint.clone());
                dashboard.window.update();
                ensure!(
                    !dashboard.closed() && dashboard.visible(),
                    "Local CLIENT approval ended during registration"
                );
                approved.verify_primary()?;
                let (mut incoming, routing) = intralink_transport::online::dispatch_with_policy(
                    endpoint,
                    peer,
                    scopes,
                    route.native_peer(),
                );
                router = Some(tokio::spawn(routing));
                if let Some(connection) = incoming.screen.take() {
                    match ScreenLane::start_routed(
                        connection,
                        peer,
                        approved.media.clone(),
                        dashboard.handle(),
                    ) {
                        Ok(screen) => live.screen = Some(screen),
                        Err(error) => {
                            eprintln!("Online screen: {error:#}");
                            live.screen_end = Status::Failed;
                        }
                    }
                }
                if let Some(connection) = incoming.input.take() {
                    match InputLane::start_routed(connection, &approved) {
                        Ok(input) => live.input = Some(input),
                        Err(error) => {
                            eprintln!("Online input: {error:#}");
                            live.input_end = Status::Failed;
                        }
                    }
                }
                return live.run(&mut dashboard, &details, &approved, true).await;
            }
            if selection.screen {
                match ScreenLane::start(
                    secret.clone(),
                    approved
                        .screen_address
                        .context("Missing LAN screen route")?,
                    peer,
                    approved.media.clone(),
                    dashboard.handle(),
                )
                .await
                {
                    Ok(screen) => live.screen = Some(screen),
                    Err(e) => {
                        eprintln!("Screen listener: {e:#}");
                        live.screen_end = Status::Failed;
                    }
                }
            }
            dashboard.window.update();
            if dashboard.closed() {
                return Ok(());
            }
            approved.verify_primary()?;
            if selection.input {
                match InputLane::start(secret, &approved).await {
                    Ok(input) => live.input = Some(input),
                    Err(e) => {
                        eprintln!("Input listener: {e:#}");
                        live.input_end = Status::Failed;
                    }
                }
            }
            live.run(&mut dashboard, &details, &approved, false).await
        }
        .await;
        if let Some(task) = router.take() {
            task.abort();
            let _ = task.await;
        }
        let closed = live.close().await;
        if let Some(endpoint) = relay_endpoint {
            endpoint.close().await;
        }
        super::super::client_outcome::combine(result, closed)
    }
}
