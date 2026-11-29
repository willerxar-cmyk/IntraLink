//! Shared read-only Host engine, reachable only after local screen review.
//! The CLI and the guided CLIENT both use the same capture and QUIC loop.
use super::*;

pub(super) struct ApprovedShare {
    pub(super) peer: iroh::EndpointId,
    pub(super) secret: iroh::SecretKey,
    pub(super) local: SocketAddr,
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
        local,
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
    } = options;
    display.verify()?;
    ensure!(
        !pipeline || (fixed_quality && protocol == ViewProtocol::Fixed),
        "Pipeline requires fixed quality and fixed geometry"
    );
    backend.validate()?;
    ensure!(local.port() != 0, "Specify a nonzero listening port");
    if guided {
        ensure!(
            !pipeline && protocol == ViewProtocol::Bounded,
            "Guided sharing is read-only bounded v12"
        );
        super::guided_host::verify_local_route(local)?;
    }
    // Open and paint the stop window before the listener. Do not capture if the
    // indicator cannot be displayed. It remains local throughout the session.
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
    let binding = bind_view_with_protocol(secret, local, protocol);
    tokio::pin!(binding);
    let endpoint = loop {
        tokio::select! {
            biased;
            result=&mut binding=>break result?,
            _=tokio::time::sleep(Duration::from_millis(33))=>{
                indicator.update();
                if stop_state.stopped(&indicator,guided) { return Ok(Outcome::Cancelled); }
            }
        }
    };
    indicator.update();
    if stop_state.stopped(&indicator, guided) {
        endpoint.close().await;
        return Ok(Outcome::Cancelled);
    }
    if guided
        && let Err(error) =
            super::guided_host::verify_local_route(local).and_then(|()| display.verify())
    {
        endpoint.close().await;
        return Err(error);
    }
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let (stop, mut stop_rx) = oneshot::channel();
    let task = tokio::spawn(async move {
        let result = tokio::select! {
            biased;
            _ = &mut stop_rx => Ok(None),
            outcome = async {
                if pipeline { serve_view_pipelined(&endpoint, peer, config, source).await }
                else { serve_view_with_protocol(&endpoint, peer, config, source, protocol).await }
            } => outcome.map(Some),
        };
        endpoint.close().await;
        result
    });
    println!("Waiting at {local} for the approved peer (up to 120s). No capture has started.");
    if pipeline {
        let started = Instant::now();
        let local = host_pipeline::run(
            &display,
            backend,
            config,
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
        while !task.is_finished() && !stop_state.stopped(&indicator,guided) {
            if last_indicator_paint.elapsed() >= Duration::from_millis(100) {
                let banner = if active { &sharing } else { &waiting };
                indicator
                    .update_with_buffer(banner, 320, 64)
                    .map_err(|err| anyhow!("Sharing indicator failed: {err}"))?;
                last_indicator_paint = Instant::now();
            } else {
                indicator.update();
            }
            if stop_state.stopped(&indicator,guided) {
                break;
            }
            if guided && last_route_check.elapsed() >= Duration::from_secs(1) {
                super::guided_host::verify_local_route(local)?;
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
            if stop_state.stopped(&indicator,guided) {
                break;
            }
            if request.reply.is_closed() {
                break;
            }
            if !active {
                if guided { super::guided_host::verify_local_route(local)?; }
                indicator.set_title("IntraLink: SCREEN SHARING - ESC to stop");
                indicator
                    .update_with_buffer(&sharing, 320, 64)
                    .map_err(|err| anyhow!("Sharing indicator failed: {err}"))?;
                active = true;
                last_indicator_paint = Instant::now();
                println!(
                    "SCREEN SHARING ACTIVE. Focus the red window and press ESC, close it, or press Ctrl+C."
                );
                if stop_state.stopped(&indicator,guided) {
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
                if stop_state.stopped(&indicator,guided) || task.is_finished() || request.reply.is_closed() {break;}
                encoder = Some(codec::Encoder::new(selected));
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
                ensure!(!stop_state.stopped(&indicator,guided)
                    && !request.reply.is_closed() && !task.is_finished(), "Local sharing stopped");
                Ok(())
            });
            capture_time += capture_started.elapsed();
            if stop_state.stopped(&indicator,guided) || request.reply.is_closed() || task.is_finished() {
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
            display.verify()?;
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
            if stop_state.stopped(&indicator,guided) {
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
struct StopState {
    click: super::local_click::ReleaseClick<()>,
    latched: bool,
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
