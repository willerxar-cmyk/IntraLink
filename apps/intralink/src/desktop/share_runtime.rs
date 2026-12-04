//! Shared read-only Host engine, reachable only after local screen review.
//! The CLI and the guided CLIENT both use the same capture and QUIC loop.
use super::*;
use intralink_core::display_binding::DisplayBinding;
use intralink_transport::online::{RelayRoute, Scopes, dispatch_with_policy};

#[derive(Clone)]
pub(super) enum ShareRoute {
    Lan(SocketAddr),
    Native {
        origin: RelayRoute,
        binding: DisplayBinding,
    },
}

impl ShareRoute {
    fn is_native(&self) -> bool {
        matches!(self, Self::Native { .. })
    }
    fn verify(&self, display: &HostDisplay, guided: bool) -> Result<()> {
        match self {
            Self::Lan(local) => {
                ensure!(local.port() != 0, "LAN requires a nonzero listening port");
                if guided {
                    super::guided_host::verify_local_route(*local)?;
                }
            }
            Self::Native { origin, binding } => {
                ensure!(
                    guided && origin.is_native() && super::guided_host::native_available(),
                    "Native sharing requires a locally approved direct-only route and guarded build"
                );
                ensure!(
                    display.id() == binding.monitor()
                        && super::guided_host::native_geometry(display)? == binding.display(),
                    "Approved native display geometry changed"
                );
            }
        }
        Ok(())
    }
}

fn screen_scopes() -> Scopes {
    Scopes {
        screen: true,
        input: false,
    }
}

pub(super) struct ApprovedShare {
    pub(super) peer: iroh::EndpointId,
    pub(super) secret: iroh::SecretKey,
    pub(super) route: ShareRoute,
    pub(super) display: HostDisplay,
    pub(super) config: VideoConfig,
    pub(super) backend: CaptureBackend,
    pub(super) options: StreamOptions,
    pub(super) guided: bool,
}

pub(super) async fn run(vault: SessionVault, approval: ApprovedShare) -> Result<Outcome> {
    let ApprovedShare {
        peer,
        secret,
        route,
        display,
        config,
        backend,
        options,
        guided,
    } = approval;
    let StreamOptions {
        fixed_quality,
        protocol,
        pipeline,
        precise_pacing,
    } = options;
    options.validate(backend)?;
    display.verify()?;
    backend.validate()?;
    route.verify(&display, guided)?;
    if guided {
        ensure!(
            !pipeline && !precise_pacing && protocol == ViewProtocol::Bounded,
            "Guided sharing is read-only bounded v12/v13"
        );
    }
    if route.is_native() {
        ensure!(
            backend == CaptureBackend::Wgc && !pipeline,
            "Native guided sharing requires explicit Windows Graphics Capture"
        );
    }
    // Open and paint the stop window before the listener. Do not capture if the
    // indicator cannot be displayed. It remains local throughout the session.
    crate::desktop::app_shell::suspend();
    let mut indicator = Window::new(
        "IntraLink: Waiting - ESC to cancel",
        320,
        64,
        WindowOptions {
            topmost: true,
            ..WindowOptions::default()
        },
    )
    .map_err(|err| anyhow!("Cannot show local sharing indicator: {err}"))?;
    // Event polling is independent of media pacing; do not sleep twice per frame.
    indicator.set_target_fps(0);
    let waiting = if guided {
        banner(0x00846100, "WAITING FOR BASE")
    } else {
        vec![0x00ad7100; 320 * 64]
    };
    let sharing = if guided {
        banner(0x00b42335, "SCREEN SHARING")
    } else {
        vec![0x00c52d3b; 320 * 64]
    };
    let mut stop_state = StopState::default();
    indicator
        .update_with_buffer(&waiting, 320, 64)
        .map_err(|err| anyhow!("Sharing indicator failed: {err}"))?;
    // No listener exists before the visible indicator. During bind, the
    // owner can cancel. If bind and cancel race, close before serving.
    if stop_state.stopped_for(&indicator, guided, &route, precise_pacing) {
        return Ok(Outcome::Cancelled);
    }
    let binding = async {
        match &route {
            ShareRoute::Lan(local) => bind_view_with_protocol(secret, *local, protocol).await,
            ShareRoute::Native { origin, .. } => origin.bind(secret, screen_scopes()).await,
        }
    };
    tokio::pin!(binding);
    let endpoint = loop {
        tokio::select! {
            biased;
            result=&mut binding=>break result?,
            _=tokio::time::sleep(Duration::from_millis(33))=>{
                indicator.update();
                if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) { return Ok(Outcome::Cancelled); }
            }
        }
    };
    indicator.update();
    if stop_state.stopped_for(&indicator, guided, &route, precise_pacing) {
        endpoint.close().await;
        return Ok(Outcome::Cancelled);
    }
    if let Err(error) = route
        .verify(&display, guided)
        .and_then(|()| display.verify())
    {
        endpoint.close().await;
        return Err(error);
    }
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let (stop, mut stop_rx) = oneshot::channel();
    let network_route = route.clone();
    let task = tokio::spawn(async move {
        let mut waiter = if pipeline {
            super::session_pacer::AdaptiveWaiter::start_enabled(false).await
        } else {
            super::session_pacer::AdaptiveWaiter::start(backend).await
        };
        let result = tokio::select! {
            biased;
            _ = &mut stop_rx => Ok(None),
            outcome = async {
                match network_route {
                    ShareRoute::Lan(_) if pipeline => serve_view_pipelined(&endpoint, peer, config, source).await,
                    ShareRoute::Lan(_) => serve_view_with_protocol_and_waiter(&endpoint, peer, config, source, protocol, &mut waiter).await,
                    ShareRoute::Native { binding, .. } => {
                        let (mut incoming, router) = dispatch_with_policy(endpoint.clone(), peer, screen_scopes(), true);
                        let serve = async {
                            let connection = incoming.screen.take().context("Missing read-only lane")?
                                .await.context("Native screen admission ended")?;
                            intralink_transport::desktop::serve_bound_connection_with_waiter(connection, peer, config, source, binding, &mut waiter).await
                        };
                        // No detached router: any local stop, admission failure
                        // or media failure cancels both futures before close.
                        let (_, stats) = tokio::try_join!(router, serve)?;
                        Ok(stats)
                    }
                }
            } => outcome.map(Some),
        };
        let _ = waiter.close();
        endpoint.close().await;
        result
    });
    match &route {
        ShareRoute::Lan(local) => println!(
            "Waiting at {local} for the approved peer (up to 120s). No capture has started."
        ),
        ShareRoute::Native { .. } => println!(
            "Waiting for the approved direct P2P peer (up to 120s). No capture has started."
        ),
    }
    if pipeline {
        let started = Instant::now();
        let local = host_pipeline::run(
            &display,
            backend,
            host_pipeline::PipelineProfile {
                config,
                precise_pacing,
                stop_state,
            },
            &mut indicator,
            &mut requests,
            &task,
            stop,
        )
        .await;
        let result = task.await.context("Desktop network task failed")?;
        drop(indicator);
        drop(vault);
        println!("Sharing stopped; listener closed.");
        local?;
        return Ok(report(result?, started));
    }
    let mut encoder = None::<codec::Encoder>;
    let mut quality = None::<AdaptiveQuality>;
    let mut resolution = None::<AdaptiveResolution>;
    let mut selected_config = None::<VideoConfig>;
    let mut current_height = config.height() as u16;
    let mut active = false;
    let mut capture = None::<HostCapture>;
    let mut last_health_check = Instant::now();
    let mut last_route_check = Instant::now();
    let mut last_indicator_paint = Instant::now();
    let mut capture_time = Duration::ZERO;
    let mut encode_time = Duration::ZERO;
    let mut sampled = 0u64;
    let mut keyframes = 0u64;
    let mut lossless = 0u64;
    let mut tiles = 0u64;
    let started = Instant::now();
    let local_result = async {
        while !task.is_finished() && !stop_state.stopped_for(&indicator,guided,&route,precise_pacing) {
            if last_indicator_paint.elapsed() >= Duration::from_millis(100) {
                let banner = if active { &sharing } else { &waiting };
                indicator
                    .update_with_buffer(banner, 320, 64)
                    .map_err(|err| anyhow!("Sharing indicator failed: {err}"))?;
                last_indicator_paint = Instant::now();
            } else {
                indicator.update();
            }
            if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) {
                break;
            }
            if guided && last_route_check.elapsed() >= Duration::from_secs(1) {
                route.verify(&display, guided)?;
                last_route_check=Instant::now();
            }
            if last_health_check.elapsed() >= Duration::from_millis(250) {
                if guided || capture.is_some() { display.verify()?; }
                if let Some(source)=&capture { source.check_health()?; }
                last_health_check = Instant::now();
            }
            // Wake immediately for capture demand; otherwise pump the native
            // stop window on a bounded timer instead of polling every 1 ms.
            let request = match tokio::time::timeout(Duration::from_millis(8), requests.recv()).await {
                Ok(Some(request)) => request,
                Ok(None) => break,
                Err(_) => continue,
            };
            indicator.update();
            if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) {
                break;
            }
            if request.reply.is_closed() {
                break;
            }
            if !active {
                if guided { route.verify(&display, guided)?; }
                indicator.set_title("IntraLink: SCREEN SHARING - ESC to stop");
                indicator
                    .update_with_buffer(&sharing, 320, 64)
                    .map_err(|err| anyhow!("Sharing indicator failed: {err}"))?;
                active = true;
                last_indicator_paint = Instant::now();
                println!(
                    "SCREEN SHARING ACTIVE. Focus the red window and press ESC, close it, or press Ctrl+C."
                );
                if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) {
                    break;
                }
            }
            // Capture construction is reachable only after the transport has
            // authenticated the approved peer and matched the view request.
            let selected = request.desktop_config.context("Missing authenticated desktop profile")?;
            ensure!(
                if protocol == ViewProtocol::Bounded {
                    intralink_core::profile_limits::ReceiverLimits::within_approval(config, selected)
                } else {
                    selected == config.with_mode(selected.mode())
                },
                "Negotiation exceeded the approved media profile"
            );
            ensure!(
                if matches!(protocol, ViewProtocol::Negotiated | ViewProtocol::Bounded) {
                    intralink_core::capabilities::CodecCapabilities::through(config.mode()).contains(selected.mode())
                } else {
                    selected.mode() == config.mode()
                },
                "Selected codec exceeds local approval"
            );
            if let Some(previous) = selected_config {
                ensure!(previous == selected, "Media profile changed after negotiation");
            } else {
                // Allocate and initialize only after the authenticated selection.
                display.verify()?;
                indicator.update();
                if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) || task.is_finished() || request.reply.is_closed() {break;}
                encoder = Some(codec::Encoder::new(selected).with_motion_policy(!fixed_quality));
                quality = (!fixed_quality).then(|| AdaptiveQuality::new(selected));
                resolution = protocol.is_adaptive().then(|| AdaptiveResolution::new(selected));
                capture = Some(HostCapture::start(&display, backend, selected)?);
                selected_config = Some(selected);
                current_height = selected.height() as u16;
                println!("Selected software codec: {:?}, {}p, max {} FPS", selected.mode(), current_height, selected.fps());
                indicator.set_title(&format!("IntraLink: SCREEN SHARING - {:?} - {current_height}p - ESC to stop", selected.mode()));
            }
            let encoder = encoder.as_mut().context("Encoder missing")?;
            let source = capture.as_mut().context("Capture source missing")?;
            let capture_started = Instant::now();
            let observed = source.capture(&display, || {
                indicator.update();
                ensure!(!stop_state.stopped_for(&indicator,guided,&route,precise_pacing)
                    && !request.reply.is_closed() && !task.is_finished(), "Local sharing stopped");
                Ok(())
            });
            capture_time += capture_started.elapsed();
            if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) || request.reply.is_closed() || task.is_finished() {
                break;
            }
            let receipt_pressure = request.receipt_pressure;
            let mut local_encode_time = Duration::ZERO;
            let encoded = match observed? {
                Some(frame) => {
                    let encode_started = Instant::now();
                    let encoded = encoder.encode(&frame, request.buffer)?;
                    local_encode_time = encode_started.elapsed();
                    encode_time += local_encode_time;
                    sampled += 1;
                    source.recycle(frame);
                    encoded
                }
                None => Capture::NoUpdate(request.buffer),
            };
            if route.is_native() { route.verify(&display, guided)?; }
            else { display.verify()?; }
            source.check_health()?;
            if let Capture::Frame(data) = &encoded {
                match data.first().copied() {
                    Some(JPEG_TAG) => keyframes += 1,
                    Some(LOSSLESS_KEYFRAME_TAG) => lossless += 1,
                    Some(TILE_TAG) => tiles += 1,
                    _ => anyhow::bail!("Unknown locally encoded media record"),
                }
            }
            // Recheck local stop after synchronous OS capture/encoding, before
            // handing pixels to the independent transport task.
            indicator.update();
            if stop_state.stopped_for(&indicator,guided,&route,precise_pacing) {
                break;
            }
            let changed = matches!(&encoded, Capture::Frame(_));
            let encoded = match encoded {
                Capture::Frame(data) if protocol.is_adaptive() => Capture::AdaptiveFrame { height: current_height, data },
                other => other,
            };
            if request.reply.send(Ok(encoded)).is_err() {
                break;
            }
            if let Some(policy) = quality.as_mut()
                && let Some(next) = policy.observe(receipt_pressure, changed)
            {
                encoder.set_jpeg_quality(next)?;
                println!("Adaptive JPEG target: {next} (receipt pressure: {receipt_pressure:?}); next JPEG keyframe");
                indicator.set_title(&format!("IntraLink: SCREEN SHARING - {current_height}p - JPEG target {next} - ESC to stop"));
            }
            if let Some(policy) = resolution.as_mut()
                && let Some(next) = policy.observe(receipt_pressure, local_encode_time, changed)
            {
                source.retarget(next)?;
                encoder.reconfigure(next)?;
                current_height = next.height() as u16;
                println!("Adaptive resolution target: {current_height}p (next complete keyframe)");
                indicator.set_title(&format!("IntraLink: SCREEN SHARING - {current_height}p - ESC to stop"));
            }
        }
        Ok::<(), anyhow::Error>(())
    }.await;
    // Always signal cancellation before joining, including UI error paths.
    // A native capture call cannot itself be preempted by the window loop.
    if !task.is_finished() {
        let _ = stop.send(());
    }
    let capture_result = capture.as_mut().map_or(Ok(()), HostCapture::stop);
    if let Err(error) = &capture_result {
        eprintln!("Native capture shutdown: {error:#}");
    }
    let network_result = task.await.context("Desktop network task failed")?;
    drop(indicator);
    drop(vault);
    println!("Sharing stopped; listener closed.");
    if sampled > 0 {
        println!(
            "Local capture+encode samples: {sampled}; JPEG keyframes: {keyframes}; lossless keyframes: {lossless}; tile updates: {tiles}; total capture {:.3} ms; total resize/compare/encode {:.3} ms",
            capture_time.as_secs_f64() * 1000.0,
            encode_time.as_secs_f64() * 1000.0
        );
    }
    local_result?;
    capture_result?;
    Ok(report(network_result?, started))
}

fn banner(color: u32, title: &str) -> Vec<u32> {
    let mut pixels = vec![color; 320 * 64];
    for (row, line) in [title, "CLICK HERE OR ESC TO STOP"].iter().enumerate() {
        let scale = 2;
        let x = (320usize.saturating_sub(line.len() * 12)) / 2;
        let y = 9 + row * 28;
        for (column, c) in line.chars().enumerate() {
            for (dy, mask) in super::overview::glyph(c).iter().enumerate() {
                for dx in 0..5 {
                    if mask & (1 << (4 - dx)) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = x + column * 12 + dx * scale + sx;
                            let py = y + dy * scale + sy;
                            if px < 320 && py < 64 {
                                pixels[py * 320 + px] = 0xffffff;
                            }
                        }
                    }
                }
            }
        }
    }
    pixels
}

#[derive(Default)]
pub(super) struct StopState {
    click: super::local_click::ReleaseClick<()>,
    latched: bool,
    native_pulse: Option<Instant>,
}
impl StopState {
    fn observe(
        &mut self,
        visible: bool,
        escape: bool,
        focused: bool,
        down: bool,
        inside: bool,
        guided: bool,
    ) -> bool {
        self.latched |= !visible || escape;
        if !self.latched && guided {
            self.latched |= self
                .click
                .step(focused, down, inside.then_some(()))
                .is_some();
        }
        self.latched
    }
    fn pulse_native(&mut self, now: Instant) {
        // A stalled local UI lease cannot resume a native session.
        self.latched |= self.native_pulse.replace(now).is_some_and(|previous| {
            now.checked_duration_since(previous)
                .is_none_or(|elapsed| elapsed > Duration::from_secs(1))
        });
    }
    pub(super) fn stopped_pipeline(&mut self, indicator: &Window, precise: bool) -> bool {
        if precise {
            self.pulse_native(Instant::now());
            #[cfg(all(target_os = "windows", feature = "input-preview"))]
            {
                self.latched |= !intralink_input_win::indicator_on_input_desktop(
                    indicator.get_window_handle() as usize,
                );
            }
            #[cfg(not(all(target_os = "windows", feature = "input-preview")))]
            {
                self.latched = true;
            }
        }
        self.stopped(indicator, false)
    }

    fn stopped_for(
        &mut self,
        indicator: &Window,
        guided: bool,
        route: &ShareRoute,
        precise_pacing: bool,
    ) -> bool {
        if precise_pacing {
            return self.stopped_pipeline(indicator, true);
        }
        if route.is_native() {
            self.pulse_native(Instant::now());
            #[cfg(all(target_os = "windows", feature = "input-preview"))]
            {
                self.latched |= !intralink_input_win::indicator_on_input_desktop(
                    indicator.get_window_handle() as usize,
                );
            }
            #[cfg(not(all(target_os = "windows", feature = "input-preview")))]
            {
                self.latched = true;
            }
        }
        self.stopped(indicator, guided)
    }
    fn stopped(&mut self, indicator: &Window, guided: bool) -> bool {
        let visible = indicator.is_open();
        // The full Windows distribution has an existing read-only native
        // minimized/destroyed-window guard. Do not add a dependency on an
        // input-injection feature to the portable read-only build.
        #[cfg(all(target_os = "windows", feature = "input-preview"))]
        let visible = visible
            && (!guided
                || intralink_input_win::indicator_visible(indicator.get_window_handle() as usize));
        self.observe(
            visible,
            indicator.is_key_down(Key::Escape),
            indicator.is_active(),
            indicator.get_mouse_down(minifb::MouseButton::Left),
            indicator
                .get_mouse_pos(minifb::MouseMode::Discard)
                .is_some(),
            guided,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_state_requires_complete_click_and_latches_irreversibly() {
        let mut state = StopState::default();
        assert!(!state.observe(true, false, true, true, true, true)); // held at entry
        assert!(!state.observe(true, false, true, false, true, true));
        assert!(!state.observe(true, false, true, true, true, true));
        assert!(!state.observe(true, false, false, false, true, true)); // lost focus
        assert!(!state.observe(true, false, true, false, true, true));
        assert!(!state.observe(true, false, true, true, true, true));
        assert!(state.observe(true, false, true, false, true, true));
        assert!(state.observe(true, false, true, false, false, true));
        let mut legacy = StopState::default();
        assert!(!legacy.observe(true, false, true, false, true, false));
        assert!(!legacy.observe(true, false, true, true, true, false));
        assert!(!legacy.observe(true, false, true, false, true, false));
        assert!(legacy.observe(true, true, false, false, false, false));
        let mut hidden = StopState::default();
        assert!(hidden.observe(false, false, false, false, false, true));
        assert!(hidden.observe(true, false, true, false, false, true));
    }
    #[test]
    fn native_ui_lease_cannot_resume_after_expiry() {
        let start = Instant::now();
        let mut stop = StopState::default();
        stop.pulse_native(start);
        stop.pulse_native(start + Duration::from_millis(900));
        assert!(!stop.latched);
        stop.pulse_native(start + Duration::from_millis(1901));
        assert!(stop.latched);
        stop.pulse_native(start + Duration::from_millis(1902));
        assert!(stop.latched);
        let mut backwards = StopState::default();
        backwards.pulse_native(start + Duration::from_secs(1));
        backwards.pulse_native(start);
        assert!(backwards.latched);
    }

    #[cfg(all(
        target_os = "windows",
        feature = "input-preview",
        feature = "wgc-preview"
    ))]
    #[test]
    #[ignore = "requires actual interactive Windows desktop; no capture, vault or network"]
    fn native_share_guard_checks_actual_indicator_and_bound_primary() -> Result<()> {
        super::super::require_graphical_environment()?;
        let observed = crate::input_ui::topology_store::observe_base()?;
        let display = HostDisplay::select(observed.monitor)?;
        let binding = DisplayBinding::new([1; 32], display.id(), observed.display)
            .context("Invalid fixture geometry")?;
        let origin = super::super::pairing_form::rendezvous("https://relay.example.org:8443")?;
        let route = ShareRoute::Native {
            origin: origin.clone(),
            binding,
        };
        route.verify(&display, true)?;
        assert!(route.verify(&display, false).is_err());
        let wrong = DisplayBinding::new([2; 32], display.id() ^ 1, observed.display)
            .context("Invalid negative fixture geometry")?;
        assert!(
            ShareRoute::Native {
                origin: origin.clone(),
                binding: wrong
            }
            .verify(&display, true)
            .is_err()
        );
        let relay_only: RelayRoute = origin.to_string().parse()?;
        assert!(
            ShareRoute::Native {
                origin: relay_only,
                binding
            }
            .verify(&display, true)
            .is_err()
        );
        let mut window = Window::new(
            "IntraLink | Generated native authorization guard",
            320,
            64,
            WindowOptions {
                topmost: true,
                ..WindowOptions::default()
            },
        )
        .map_err(|error| anyhow!("{error}"))?;
        window.set_target_fps(30);
        let mut stop = StopState::default();
        let canvas = banner(0x00846100, "WAITING FOR BASE");
        for _ in 0..8 {
            window
                .update_with_buffer(&canvas, 320, 64)
                .map_err(|error| anyhow!("{error}"))?;
            ensure!(
                !stop.stopped_for(&window, true, &route, false),
                "Native local desktop unavailable"
            );
        }
        assert!(!intralink_input_win::indicator_on_input_desktop(0));
        println!(
            "GUIDED_NATIVE_GUARD_PASS submissions=8 invalid_handle=true wrong_monitor=true relay_only_rejected=true capture=false network=false"
        );
        Ok(())
    }

    #[cfg(all(
        target_os = "windows",
        feature = "input-preview",
        feature = "wgc-preview"
    ))]
    #[test]
    #[ignore = "requires actual interactive Windows desktop; owned stop indicator only"]
    fn native_precise_pipeline_guard_latches_expired_ui_lease() -> Result<()> {
        super::super::require_graphical_environment()?;
        let mut window = Window::new(
            "IntraLink | Generated precise pacing indicator",
            320,
            64,
            WindowOptions {
                topmost: true,
                ..WindowOptions::default()
            },
        )
        .map_err(|e| anyhow!("{e}"))?;
        window.set_target_fps(0);
        let canvas = banner(0x00846100, "WAITING FOR BASE");
        window
            .update_with_buffer(&canvas, 320, 64)
            .map_err(|e| anyhow!("{e}"))?;
        let mut stop = StopState::default();
        ensure!(
            !stop.stopped_pipeline(&window, true),
            "Interactive input desktop unavailable"
        );
        let prior = Instant::now()
            .checked_sub(Duration::from_secs(2))
            .context("Monotonic clock unavailable")?;
        stop.native_pulse = Some(prior);
        assert!(stop.stopped_pipeline(&window, true));
        assert!(stop.stopped_pipeline(&window, true));
        println!(
            "NATIVE_PRECISE_UI_GUARD_PASS visible_indicator=true expired_lease_latched=true capture=false network=false"
        );
        Ok(())
    }

    #[test]
    fn native_registration_is_screen_only() {
        let scopes = screen_scopes();
        assert!(scopes.screen);
        assert!(!scopes.input);
    }
    #[test]
    fn guided_indicator_has_visible_text_in_both_states() {
        for (color, title) in [
            (0x00846100, "WAITING FOR BASE"),
            (0x00b42335, "SCREEN SHARING"),
        ] {
            let image = banner(color, title);
            assert_eq!(image.len(), 320 * 64);
            assert!(image[..320 * 32].contains(&0xffffff));
            assert!(image[320 * 32..].contains(&0xffffff));
            assert!(image.iter().all(|&p| p == color || p == 0xffffff));
        }
    }
    #[test]
    #[ignore = "requires local native desktop; generated indicator only, no capture"]
    fn guided_stop_indicator_presents_native_waiting_and_sharing() -> Result<()> {
        super::super::require_graphical_environment()?;
        let mut window = Window::new(
            "IntraLink | Generated stop indicator test",
            320,
            64,
            WindowOptions {
                topmost: true,
                ..WindowOptions::default()
            },
        )
        .map_err(|e| anyhow!("{e}"))?;
        window.set_target_fps(30);
        let mut stop = StopState::default();
        for (color, title) in [
            (0x00846100, "WAITING FOR BASE"),
            (0x00b42335, "SCREEN SHARING"),
        ] {
            let canvas = banner(color, title);
            for _ in 0..8 {
                window
                    .update_with_buffer(&canvas, 320, 64)
                    .map_err(|e| anyhow!("{e}"))?;
                ensure!(!stop.stopped(&window, true), "Generated indicator closed");
            }
        }
        println!("GUIDED_HOST_INDICATOR_NATIVE_PASS waiting=8 sharing=8 capture=false");
        Ok(())
    }
}
