//! One-demand media pump; optional local observations cannot grant credit.
use super::*;

pub(super) struct Session<'a> {
    pub connection: &'a Connection,
    pub admission: Option<&'a crate::native_peer::DirectAdmission>,
    pub config: SessionProfile,
    pub deadline: Instant,
    pub binding: Option<BoundSession<'a>>,
}

pub(super) async fn stream<W: PacerWait>(
    session: Session<'_>,
    tx: &mut iroh::endpoint::SendStream,
    receipt_rx: &mut mpsc::Receiver<receipts::Receipt>,
    source: &mpsc::Sender<CaptureRequest>,
    waiter: &mut W,
    parallel: &mut Option<parallel_media::Sender>,
    mut monitor: Option<&mut telemetry::Monitor>,
) -> Result<(Stats, CreditWindow)> {
    let Session {
        connection,
        admission,
        config,
        deadline,
        binding,
    } = session;

    let mut pacer = config.pacer();
    let mut media_state = config.media_guard();
    let mut stats = Stats::default();
    let mut buffer = Vec::new();
    let mut credit = CreditWindow::with_limit(binding.map_or(Default::default(), |b| b.limit));
    let adaptive = monitor.as_ref().is_some_and(|m| m.adaptive_enabled());
    while stats.records() < config.max_frames() && Instant::now() < deadline {
        crate::native_peer::check(admission, connection)?;
        receipts::drain(&mut credit, receipt_rx, monitor.as_deref_mut())?;
        let allowed = |credit: &CreditWindow, monitor: Option<&telemetry::Monitor>| {
            credit.has_credit() && monitor.is_none_or(|m| m.allows(credit))
        };
        let credit_wait = !allowed(&credit, monitor.as_deref());
        while !allowed(&credit, monitor.as_deref()) {
            let wait_started = monitor.as_ref().map(|_| Instant::now());
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            // No further capture while the bounded receipt window is full.
            // A deadline or invalid receipt closes the session fail-closed.
            let received = timeout(IO_LIMIT.min(remaining), receipt_rx.recv())
                .await
                .context("Desktop receipt window stalled")?
                .context("Desktop receipt stream closed")?;
            if let (Some(monitor), Some(started)) = (monitor.as_deref_mut(), wait_started) {
                monitor.waited(started);
            }
            receipts::acknowledge(&mut credit, received, monitor.as_deref_mut())?;
            receipts::drain(&mut credit, receipt_rx, monitor.as_deref_mut())?;
        }
        // A full window remains a pressure observation, but a newer
        // background receipt overrides quality adaptation.
        if !allowed(&credit, monitor.as_deref()) {
            break;
        }
        let receipt_pressure = if adaptive {
            // Deliberate admission throttling must not train codec quality.
            ReceiptPressure::Neutral
        } else {
            receipts::pressure(&credit, credit_wait)
        };
        let started = Instant::now();
        let remaining = deadline.saturating_duration_since(started);
        if remaining.is_zero() {
            break;
        }
        crate::native_peer::check(admission, connection)?;
        let (reply, response) = oneshot::channel();
        let frame = timeout(remaining.min(IO_LIMIT), async {
            source
                .send(CaptureRequest {
                    buffer,
                    reply,
                    receipt_pressure,
                    desktop_config: config.desktop_config(),
                    issued_at: started.into_std(),
                    permit: None,
                })
                .await
                .map_err(|_| anyhow::anyhow!("Local capture source stopped"))?;
            response.await.context("Local capture response dropped")?
        })
        .await
        .context("Local capture timed out")??;
        let captured = monitor.as_ref().map(|_| Instant::now());
        if Instant::now() >= deadline {
            break;
        }
        crate::native_peer::check(admission, connection)?;
        let (header, data, height) = match frame {
            Capture::End => break,
            Capture::Repeat(data) => {
                ensure!(stats.frames > 0 && data.is_empty(), "Invalid local repeat");
                (REPEAT, data, None)
            }
            Capture::NoUpdate(data) => {
                ensure!(
                    stats.frames > 0 && data.is_empty(),
                    "Invalid local no-update"
                );
                (NO_UPDATE, data, None)
            }
            Capture::Frame(data) => (
                frame_header(data.len()).context("Invalid local frame length")?,
                data,
                None,
            ),
            Capture::AdaptiveFrame { height, data } => (
                frame_header(data.len()).context("Invalid local frame length")?,
                data,
                Some(height),
            ),
        };
        let observation = parse_length(header).context("Invalid local record")?;
        if matches!(observation, Record::Frame(_)) {
            media_state.accept(height, &data)?;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let writing = monitor.as_ref().map(|_| Instant::now());
        timeout(IO_LIMIT.min(remaining), async {
            tx.write_all(&header).await?;
            if matches!(observation, Record::Frame(_)) {
                if let Some(height) = height {
                    tx.write_all(&height.to_be_bytes()).await?;
                }
                if let Some(lane) = parallel.as_mut() {
                    lane.write(tx, stats.records() + 1, &data).await?;
                } else {
                    tx.write_all(&data).await?;
                }
            }
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Desktop transfer timed out")??;
        ensure!(credit.record_sent(), "Frame credit exhausted");
        if let (Some(monitor), Some(captured), Some(writing)) =
            (monitor.as_deref_mut(), captured, writing)
        {
            monitor.sent(
                started,
                captured,
                writing,
                Instant::now(),
                data.len(),
                &credit,
            )?;
            if (stats.records() + 1).is_multiple_of(8) {
                monitor.sample_path(connection);
            }
        }
        match observation {
            Record::Repeat => stats.repeats += 1,
            Record::NoUpdate => stats.no_updates += 1,
            Record::Frame(_) => {
                stats.frames += 1;
                stats.media_bytes += data.len() as u64;
            }
            Record::End => bail!("Unexpected local end"),
        }
        buffer = data;
        buffer.clear();
        // Apply any newly available priority before choosing cadence.
        receipts::drain(&mut credit, receipt_rx, monitor.as_deref_mut())?;
        // No-update can reduce polling demand, but does not verify unchanged pixels.
        let interval =
            pacer.with_priority(!matches!(observation, Record::Frame(_)), credit.priority());
        let delay = interval
            .saturating_sub(started.elapsed())
            .min(deadline.saturating_duration_since(Instant::now()));
        if !delay.is_zero() {
            let due = Instant::now() + delay;
            timeout(IO_LIMIT, waiter.wait(delay))
                .await
                .context("Media pacing wait timed out")??;
            ensure!(Instant::now() >= due, "Media pacing wait returned early");
        }
    }
    Ok((stats, credit))
}
