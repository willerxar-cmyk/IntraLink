//! Ordered receive loop shared by direct and explicitly routed bound video.
use super::*;

pub(super) async fn view_media<F, Fut, B, P>(
    endpoint: &Endpoint,
    expected: EndpointId,
    target: (EndpointAddr, bool),
    mode: RequestedMode,
    mut take_buffer: B,
    mut display: F,
    mut observe: P,
) -> Result<Stats>
where
    F: FnMut(MediaFrame) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
    B: FnMut() -> Vec<u8>,
    P: FnMut(Record) -> ViewPriority,
{
    let (target, native) = target;
    ensure!(target.id == expected, "View target identity mismatch");
    let connection = timeout(HANDSHAKE_LIMIT, endpoint.connect(target, mode.alpn())).await??;
    let guard = ViewConnectionGuard(Some(&connection));
    ensure!(
        connection.remote_id() == expected,
        "Remote identity mismatch"
    );
    let admission = if native {
        Some(crate::native_peer::admit(&connection).await?)
    } else {
        None
    };
    let admission = admission.as_ref();
    let result = timeout(Duration::from_secs(MAX_SECONDS + 20), async {
        crate::native_peer::check(admission, &connection)?;
        let (mut tx, mut rx) = timeout(REQUEST_LIMIT, connection.open_bi()).await??;
        let config = handshake::viewer(&mut tx, &mut rx, mode).await?;
        let binding = if matches!(mode,RequestedMode::Desktop(v) if v.bound_display) {
            Some(handshake::read_binding(&mut tx, &mut rx).await?)
        } else {
            None
        };
        let mut parallel = if matches!(mode, RequestedMode::Desktop(v) if v.parallel_media) {
            ensure!(
                config
                    .desktop_config()
                    .is_some_and(|c| c.mode() == CodecMode::Jpeg),
                "Parallel media negotiated a non-JPEG profile"
            );
            Some(
                parallel_media::Receiver::accept(
                    &connection,
                    binding.context("Missing parallel media binding")?,
                )
                .await?,
            )
        } else {
            None
        };
        let mut media_state = config.media_guard();
        let mut stats = Stats::default();
        parallel_media::guard_streams(parallel.is_some(), &connection, async {
            timeout(Duration::from_secs(config.seconds() + 10), async {
                loop {
                    let mut header = [0; 4];
                    timeout(IO_LIMIT, rx.read_exact(&mut header)).await??;
                    let observation = parse_length(header).context("Oversized desktop record")?;
                    if observation != Record::End {
                        crate::native_peer::check(admission, &connection)?;
                    }
                    match observation {
                        Record::End => {
                            if let Some(lane) = parallel.take() {
                                lane.finish().await?;
                            }
                            timeout(IO_LIMIT, rx.read_to_end(0)).await??;
                            tx.finish()?;
                            return Ok::<Stats, anyhow::Error>(stats);
                        }
                        Record::Repeat => {
                            ensure!(
                                stats.frames > 0 && stats.records() < config.max_frames(),
                                "Invalid repeat record"
                            );
                            stats.repeats += 1;
                        }
                        Record::NoUpdate => {
                            ensure!(
                                stats.frames > 0 && stats.records() < config.max_frames(),
                                "Invalid no-update record"
                            );
                            stats.no_updates += 1;
                        }
                        Record::Frame(length) => {
                            ensure!(stats.records() < config.max_frames(), "Too many frames");
                            let height = if config.is_adaptive() {
                                let mut bytes = [0; 2];
                                timeout(IO_LIMIT, rx.read_exact(&mut bytes)).await??;
                                Some(u16::from_be_bytes(bytes))
                            } else {
                                None
                            };
                            let mut data = take_buffer();
                            prepare_payload(&mut data, length)?;
                            timeout(IO_LIMIT, async {
                                if let Some(lane) = &mut parallel {
                                    lane.read(&mut rx, stats.records() + 1, &mut data).await?;
                                } else {
                                    rx.read_exact(&mut data).await?;
                                }
                                Ok::<(), anyhow::Error>(())
                            })
                            .await??;
                            crate::native_peer::check(admission, &connection)?;
                            let frame_profile = media_state.accept(height, &data)?;
                            stats.frames += 1;
                            stats.media_bytes += length as u64;
                            timeout(
                                IO_LIMIT,
                                display(MediaFrame {
                                    profile: frame_profile,
                                    payload: data,
                                    sequence: stats.records(),
                                    binding,
                                }),
                            )
                            .await
                            .context("Local media consumer stalled")??;
                        }
                    }
                    crate::native_peer::check(admission, &connection)?;
                    let sequence = ack_with_priority(stats.records(), observe(observation))
                        .context("Frame sequence exhausted")?;
                    timeout(IO_LIMIT, tx.write_all(&sequence)).await??;
                }
            })
            .await
            .context("Negotiated desktop deadline exceeded")?
        })
        .await
    })
    .await;
    guard.finish(result.as_ref().is_ok_and(|r| r.is_ok()));
    result.context("Desktop session deadline exceeded")?
}
