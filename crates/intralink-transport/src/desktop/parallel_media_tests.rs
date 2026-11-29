use super::*;
use intralink_core::display_geometry::Display;
use std::future::ready;

fn profile() -> VideoConfig {
    VideoConfig::new(540, 60, 75, 10)
        .unwrap()
        .with_mode(CodecMode::Jpeg)
}

fn binding() -> DisplayBinding {
    DisplayBinding::new(
        [9; 32],
        7,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .unwrap()
}

fn mode() -> ViewMode {
    ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded)
        .with_display_binding()
        .with_parallel_media()
}

async fn endpoints() -> Result<(Endpoint, Endpoint, SocketAddr)> {
    let host = bind_parallel_bound_view(SecretKey::generate(), "127.0.0.1:0".parse()?).await?;
    let viewer = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
    let address = host
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing loopback")?;
    Ok((host, viewer, address))
}

#[test]
fn canonical_extent_is_bounded_and_odd_lengths_are_exact() {
    for total in [2, 3, 33, 196608, intralink_core::desktop::MAX_FRAME_BYTES] {
        let (first, wire) = extent(7, total).unwrap();
        assert_eq!(first, total.div_ceil(2));
        assert_eq!(&wire[..4], &7u32.to_be_bytes());
        assert_eq!(&wire[4..8], &(first as u32).to_be_bytes());
        assert_eq!(&wire[8..], &((total - first) as u32).to_be_bytes());
    }
    assert!(extent(0, 2).is_err());
    assert!(extent(1, 1).is_err());
    assert!(extent(1, intralink_core::desktop::MAX_FRAME_BYTES + 1).is_err());
}

#[tokio::test]
async fn authenticated_parallel_frames_and_skips_are_ordered() -> Result<()> {
    let (host, viewer, address) = endpoints().await?;
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let mut expected = vec![JPEG_TAG; 196609];
    for (i, byte) in expected.iter_mut().enumerate().skip(1) {
        *byte = (i % 251) as u8;
    }
    let producer = async {
        for index in 0..5 {
            let request = requests.recv().await.context("Missing capture demand")?;
            assert_eq!(request.desktop_config, Some(profile()));
            let mut data = request.buffer;
            let record = match index {
                0 | 3 => {
                    data.extend_from_slice(&expected);
                    Capture::AdaptiveFrame { height: 540, data }
                }
                1 => Capture::Repeat(data),
                2 => Capture::NoUpdate(data),
                _ => Capture::End,
            };
            ensure!(request.reply.send(Ok(record)).is_ok(), "Canceled capture");
        }
        Ok::<_, anyhow::Error>(())
    };
    let mut seen = Vec::new();
    let receiver = view_with_observations(
        &viewer,
        host.id(),
        std::slice::from_ref(&address),
        mode(),
        Vec::new,
        |frame| {
            assert_eq!(frame.binding, Some(binding()));
            assert_eq!(frame.payload, expected);
            seen.push(frame.sequence);
            ready(Ok(()))
        },
        |_| ViewPriority::Foreground,
    );
    let (sent, received, ()) = timeout(Duration::from_secs(20), async {
        tokio::try_join!(
            serve_parallel_bound_view(&host, viewer.id(), profile(), source, binding()),
            receiver,
            producer
        )
    })
    .await??;
    assert_eq!(sent, received);
    assert_eq!(seen, vec![1, 4]);
    assert_eq!((sent.frames, sent.repeats, sent.no_updates), (2, 1, 1));
    viewer.close().await;
    host.close().await;
    Ok(())
}

#[tokio::test]
async fn wrong_identity_never_requests_parallel_capture() -> Result<()> {
    let (host, viewer, address) = endpoints().await?;
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let (sent, received) = timeout(Duration::from_secs(15), async {
        tokio::join!(
            serve_parallel_bound_view(
                &host,
                SecretKey::generate().public(),
                profile(),
                source,
                binding()
            ),
            view_with_observations(
                &viewer,
                host.id(),
                std::slice::from_ref(&address),
                mode(),
                Vec::new,
                |_| ready(Err(anyhow::anyhow!("Unapproved frame"))),
                |_| ViewPriority::Foreground
            )
        )
    })
    .await?;
    assert!(sent.is_err() && received.is_err());
    assert!(requests.recv().await.is_none());
    viewer.close().await;
    host.close().await;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Fault {
    Binding,
    Sequence,
    Offset,
    Length,
    Truncated,
    ExtraAtEnd,
    WrongCodec,
}

#[tokio::test]
async fn invalid_secondary_lane_is_terminal_before_affected_receipt() -> Result<()> {
    for fault in [
        Fault::Binding,
        Fault::Sequence,
        Fault::Offset,
        Fault::Length,
        Fault::Truncated,
        Fault::ExtraAtEnd,
        Fault::WrongCodec,
    ] {
        let (host, viewer, address) = endpoints().await?;
        let mut delivered = 0;
        let peer = async {
            let connection = host.accept().await.context("Missing connection")?.await?;
            let (mut tx, mut rx) = connection.accept_bi().await?;
            handshake::host(
                &mut tx,
                &mut rx,
                SessionProfile::Desktop(profile(), ViewProtocol::Bounded),
            )
            .await?;
            handshake::send_binding(&mut tx, &mut rx, binding()).await?;
            let mut lane = connection.open_uni().await?;
            let mut setup_bytes = setup(binding());
            if matches!(fault, Fault::Binding) {
                setup_bytes[8] ^= 1;
            }
            lane.write_all(&setup_bytes).await?;
            if matches!(fault, Fault::Binding) {
                assert!(
                    timeout(IO_LIMIT, rx.read_exact(&mut [0; 4]))
                        .await?
                        .is_err()
                );
                return Ok::<_, anyhow::Error>(());
            }
            let data = [
                if matches!(fault, Fault::WrongCodec) {
                    255
                } else {
                    JPEG_TAG
                },
                1,
                2,
                3,
                4,
            ];
            let (first, mut header) = extent(1, data.len())?;
            match fault {
                Fault::Sequence => header[3] ^= 1,
                Fault::Offset => header[7] ^= 1,
                Fault::Length => header[11] ^= 1,
                _ => {}
            }
            tx.write_all(&frame_header(data.len()).unwrap()).await?;
            tx.write_all(&540u16.to_be_bytes()).await?;
            tx.write_all(&data[..first]).await?;
            lane.write_all(&header).await?;
            if !matches!(fault, Fault::Truncated) {
                lane.write_all(&data[first..]).await?;
            }
            if matches!(fault, Fault::ExtraAtEnd) {
                let mut ack = [0; 4];
                timeout(IO_LIMIT, rx.read_exact(&mut ack)).await??;
                assert_eq!(ack, intralink_core::desktop::ack(1).unwrap());
                lane.write_all(&[99]).await?;
                lane.finish()?;
                tx.write_all(&[0; 4]).await?;
                tx.finish()?;
            } else {
                lane.finish()?;
            }
            // A failure must not be acknowledged as another accepted record.
            assert!(
                timeout(IO_LIMIT, rx.read_exact(&mut [0; 4]))
                    .await?
                    .is_err()
            );
            Ok(())
        };
        let result = timeout(Duration::from_secs(20), async {
            tokio::join!(
                peer,
                view_with_observations(
                    &viewer,
                    host.id(),
                    std::slice::from_ref(&address),
                    mode(),
                    Vec::new,
                    |_| {
                        delivered += 1;
                        ready(Ok(()))
                    },
                    |_| ViewPriority::Foreground
                )
            )
        })
        .await?;
        result.0?;
        assert!(result.1.is_err(), "{fault:?}");
        assert_eq!(
            delivered,
            usize::from(matches!(fault, Fault::ExtraAtEnd)),
            "{fault:?}"
        );
        viewer.close().await;
        host.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn parallel_rejects_unbound_codec_and_non_private_candidates_before_connect() -> Result<()> {
    assert!(
        bind_parallel_bound_view(SecretKey::generate(), "0.0.0.0:0".parse()?)
            .await
            .is_err()
    );
    assert!(
        bind_parallel_bound_view(SecretKey::generate(), "192.0.2.1:0".parse()?)
            .await
            .is_err()
    );
    let (host, viewer, address) = endpoints().await?;
    for (mode, candidates) in [
        (
            ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded).with_parallel_media(),
            vec![address],
        ),
        (
            ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
                .with_display_binding()
                .with_parallel_media(),
            vec![address],
        ),
        (mode(), vec!["192.0.2.1:45100".parse()?]),
        (mode(), vec![address, "[::1]:45100".parse()?]),
    ] {
        assert!(
            view_with_observations(
                &viewer,
                host.id(),
                &candidates,
                mode,
                Vec::new,
                |_| ready(Err(anyhow::anyhow!("Unexpected frame"))),
                |_| ViewPriority::Foreground
            )
            .await
            .is_err()
        );
    }
    viewer.close().await;
    host.close().await;
    Ok(())
}

#[tokio::test]
async fn parallel_endpoint_never_downgrades_to_v13() -> Result<()> {
    let (host, viewer, address) = endpoints().await?;
    let connect = viewer.connect(
        EndpointAddr::new(host.id()).with_ip_addr(address),
        display_binding::VIEW_ALPN,
    );
    let accept = async {
        if let Ok(Some(incoming)) = timeout(Duration::from_secs(2), host.accept()).await {
            assert!(incoming.await.is_err());
        }
    };
    let (result, ()) = tokio::join!(timeout(Duration::from_secs(4), connect), accept);
    assert!(!matches!(result, Ok(Ok(_))));
    viewer.close().await;
    host.close().await;
    Ok(())
}

async fn extra_stream(connection: &Connection, bidirectional: bool) -> Result<()> {
    if bidirectional {
        let (mut send, _receive) = connection.open_bi().await?;
        send.write_all(b"unexpected").await?;
        send.finish()?;
    } else {
        let mut send = connection.open_uni().await?;
        send.write_all(b"unexpected").await?;
        send.finish()?;
    }
    Ok(())
}

#[tokio::test]
async fn viewer_rejects_additional_peer_streams_without_publication() -> Result<()> {
    for bidirectional in [false, true] {
        let (host, viewer, address) = endpoints().await?;
        let peer = async {
            let connection = host.accept().await.context("Missing viewer")?.await?;
            let (mut tx, mut rx) = connection.accept_bi().await?;
            handshake::host(
                &mut tx,
                &mut rx,
                SessionProfile::Desktop(profile(), ViewProtocol::Bounded),
            )
            .await?;
            handshake::send_binding(&mut tx, &mut rx, binding()).await?;
            let _lane = Sender::open(&connection, binding()).await?;
            extra_stream(&connection, bidirectional).await?;
            timeout(IO_LIMIT, connection.closed()).await?;
            Ok::<(), anyhow::Error>(())
        };
        let mut delivered = 0;
        let receive = view_with_observations(
            &viewer,
            host.id(),
            std::slice::from_ref(&address),
            mode(),
            Vec::new,
            |_| {
                delivered += 1;
                ready(Ok(()))
            },
            |_| ViewPriority::Foreground,
        );
        let (peer, receive) = timeout(Duration::from_secs(15), async {
            tokio::join!(peer, receive)
        })
        .await?;
        peer?;
        let error = receive.unwrap_err();
        assert!(format!("{error:#}").contains("Unexpected v14"), "{error:#}");
        assert_eq!(delivered, 0);
        viewer.close().await;
        host.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn host_rejects_additional_peer_streams_and_cancels_capture() -> Result<()> {
    for bidirectional in [false, true] {
        let (host, viewer, address) = endpoints().await?;
        let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
        let peer = async {
            let connection = viewer
                .connect(
                    EndpointAddr::new(host.id()).with_ip_addr(address),
                    PARALLEL_VIEW_ALPN,
                )
                .await?;
            let (mut tx, mut rx) = connection.open_bi().await?;
            handshake::viewer(&mut tx, &mut rx, RequestedMode::Desktop(mode())).await?;
            assert_eq!(handshake::read_binding(&mut tx, &mut rx).await?, binding());
            let _lane = Receiver::accept(&connection, binding()).await?;
            // Keep the first capture demand outstanding; an unexpected stream
            // must cancel it rather than wait for a frame or admit more work.
            let request = timeout(IO_LIMIT, requests.recv())
                .await?
                .context("Missing capture demand")?;
            extra_stream(&connection, bidirectional).await?;
            timeout(IO_LIMIT, connection.closed()).await?;
            assert!(request.reply.is_closed());
            assert!(requests.recv().await.is_none());
            Ok::<(), anyhow::Error>(())
        };
        let (serve, peer) = timeout(Duration::from_secs(15), async {
            tokio::join!(
                serve_parallel_bound_view(&host, viewer.id(), profile(), source, binding()),
                peer
            )
        })
        .await?;
        peer?;
        let error = serve.unwrap_err();
        assert!(format!("{error:#}").contains("Unexpected v14"), "{error:#}");
        viewer.close().await;
        host.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn local_credit_cap_blocks_next_capture_until_ordered_receipt() -> Result<()> {
    use intralink_core::desktop::LocalCreditLimit;
    for cap in [1u8, 2, 4, 8] {
        let limit = LocalCreditLimit::new(cap).unwrap();
        let (host, viewer, address) = endpoints().await?;
        let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
        let (entered, first) = oneshot::channel();
        let (release, held) = oneshot::channel();
        let mut gate = Some((entered, held));
        let payload = vec![JPEG_TAG; 4097];
        let producer = async {
            for _ in 0..cap {
                let request = requests.recv().await.context("Missing reserved capture")?;
                let mut data = request.buffer;
                data.extend_from_slice(&payload);
                ensure!(
                    request
                        .reply
                        .send(Ok(Capture::AdaptiveFrame { height: 540, data }))
                        .is_ok(),
                    "Reserved capture canceled"
                );
            }
            first
                .await
                .context("Receiver did not hold the first record")?;
            // The viewer deliberately withholds its first receipt while every
            // locally allowed credit is used. No more capture is permitted.
            ensure!(
                timeout(Duration::from_millis(120), requests.recv())
                    .await
                    .is_err(),
                "Capture exceeded local window {cap}"
            );
            release
                .send(())
                .map_err(|_| anyhow::anyhow!("Viewer gate closed"))?;
            let request = requests.recv().await.context("Missing refilled capture")?;
            assert_eq!(
                request.receipt_pressure,
                if cap == 8 {
                    ReceiptPressure::High
                } else {
                    ReceiptPressure::Neutral
                }
            );
            let mut data = request.buffer;
            data.extend_from_slice(&payload);
            ensure!(
                request
                    .reply
                    .send(Ok(Capture::AdaptiveFrame { height: 540, data }))
                    .is_ok(),
                "Refilled capture canceled"
            );
            let end = requests.recv().await.context("Missing terminal demand")?;
            ensure!(end.reply.send(Ok(Capture::End)).is_ok(), "End canceled");
            Ok::<_, anyhow::Error>(())
        };
        let mut seen = 0;
        let receiver = view_with_observations(
            &viewer,
            host.id(),
            std::slice::from_ref(&address),
            mode(),
            Vec::new,
            |frame| {
                seen += 1;
                assert_eq!(frame.sequence, seen);
                assert_eq!(frame.payload, payload);
                let first = gate.take();
                async move {
                    if let Some((entered, held)) = first {
                        entered
                            .send(())
                            .map_err(|_| anyhow::anyhow!("Producer gate closed"))?;
                        held.await.context("Release canceled")?;
                    }
                    Ok(())
                }
            },
            |_| ViewPriority::Foreground,
        );
        let result = timeout(Duration::from_secs(20), async {
            tokio::try_join!(
                serve_parallel_bound_view_with_limit(
                    &host,
                    viewer.id(),
                    profile(),
                    source,
                    binding(),
                    limit
                ),
                receiver,
                producer
            )
        })
        .await;
        viewer.close().await;
        host.close().await;
        let (sent, received, ()) = result??;
        assert_eq!(sent, received);
        assert_eq!(sent.frames, usize::from(cap) + 1);
        assert_eq!(seen, sent.frames);
    }
    Ok(())
}

struct EarlyWait;
impl PacerWait for EarlyWait {
    async fn wait(&mut self, _delay: Duration) -> Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn parallel_local_waiter_cannot_issue_early_capture() -> Result<()> {
    use intralink_core::desktop::LocalCreditLimit;
    let (host, viewer, address) = endpoints().await?;
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let config = VideoConfig::new(540, 2, 75, 10).unwrap();
    let producer = async {
        let request = requests.recv().await.context("Missing capture demand")?;
        assert!(
            request
                .reply
                .send(Ok(Capture::AdaptiveFrame {
                    height: 540,
                    data: vec![JPEG_TAG; 257]
                }))
                .is_ok()
        );
        assert!(requests.recv().await.is_none());
        Ok::<_, anyhow::Error>(())
    };
    let mut waiter = EarlyWait;
    let result = timeout(Duration::from_secs(15), async {
        tokio::join!(
            serve_parallel_bound_view_with_waiter(
                &host,
                viewer.id(),
                config,
                source,
                binding(),
                LocalCreditLimit::MAX,
                &mut waiter
            ),
            view_with_observations(
                &viewer,
                host.id(),
                std::slice::from_ref(&address),
                mode(),
                Vec::new,
                |_| ready(Ok(())),
                |_| ViewPriority::Foreground
            ),
            producer
        )
    })
    .await;
    viewer.close().await;
    host.close().await;
    let (host, viewer, producer) = result?;
    producer?;
    assert!(format!("{:#}", host.unwrap_err()).contains("Media pacing wait returned early"));
    assert!(viewer.is_err());
    Ok(())
}
