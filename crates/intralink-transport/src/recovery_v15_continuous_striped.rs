//! Continuous two-stream QUIC fixture. Generated records only; no product ALPN.
use super::*;
use iroh::endpoint::{ReadError, ReadExactError};

#[path = "recovery_v15_steady_striped.rs"]
mod steady;

const STRIPED: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-continuous-striped/1",
    id: 0x1525,
    lanes: 2,
    records: LAST,
};
const SECONDARY_ID: u32 = 4;
const TAIL: usize = LENGTH - F;
const INITIAL_LAST: usize = WINDOW + 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scenario {
    Fin,
    Reset,
    PartialHeader,
    BadRetirement,
    InvalidReceipt,
    SilentReceipt,
}

#[derive(Default, Debug)]
struct Stats {
    credit: Evidence,
    repairs: Vec<(usize, u64)>,
    repair_bytes: usize,
    retired: bool,
    out_of_order: bool,
    primary_after_retirement: usize,
}

fn secondary_binding(session: [u8; 16]) -> [u8; 32] {
    let mut raw = [0; 32];
    raw[..8].copy_from_slice(b"IL15CBN1");
    raw[8..24].copy_from_slice(&session);
    raw[24..28].copy_from_slice(&STRIPED.id.to_be_bytes());
    raw[28..32].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    raw
}

async fn secondary_stream(
    conn: &Connection,
    session: [u8; 16],
    initiator: bool,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = if initiator {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    let mut guard = Guard { conn, armed: true };
    ensure!(
        tx.id() == rx.id() && u64::from(tx.id()) == u64::from(SECONDARY_ID),
        "Wrong secondary stream identity"
    );
    let expected = secondary_binding(session);
    let mut got = [0; 32];
    if initiator {
        tx.write_all(&expected).await?;
        rx.read_exact(&mut got).await?;
    } else {
        rx.read_exact(&mut got).await?;
        ensure!(got == expected, "Wrong secondary binding");
        tx.write_all(&expected).await?;
    }
    ensure!(got == expected, "Wrong secondary binding echo");
    guard.armed = false;
    Ok((tx, rx))
}

fn retirement(session: [u8; 16]) -> [u8; 52] {
    let mut raw = [0; 52];
    raw[..8].copy_from_slice(b"IL15RET1");
    raw[8..24].copy_from_slice(&session);
    raw[24..28].copy_from_slice(&STRIPED.id.to_be_bytes());
    raw[28..32].copy_from_slice(&2u32.to_be_bytes());
    raw[32..36].copy_from_slice(&1u32.to_be_bytes());
    raw[36..40].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    raw
}

fn oldest(deadlines: &VecDeque<Instant>, session_end: Instant) -> Instant {
    deadlines
        .front()
        .copied()
        .unwrap_or(session_end)
        .min(session_end)
}

fn admit(
    window: &mut SendWindow,
    deadlines: &mut VecDeque<Instant>,
    sequence: usize,
    mask: u64,
    stats: &mut Stats,
) -> Result<()> {
    let now = Instant::now();
    let m = manifest(sequence);
    ensure!(
        window.admit(m.kind, payload(sequence), mask, now)? == m,
        "Wrong manifest"
    );
    deadlines.push_back(now + LIFE);
    peak(
        &mut stats.credit,
        window.outstanding(),
        window.retained_bytes(),
    )
}

async fn fragment(
    tx: &mut SendStream,
    wire: WireContext,
    sequence: usize,
    index: usize,
    bytes: &[u8],
) -> Result<()> {
    tx.write_all(&wire.encode_fragment(FragmentHeader {
        sequence,
        epoch: 1,
        index,
        length: bytes.len(),
    })?)
    .await?;
    tx.write_all(bytes).await?;
    Ok(())
}

async fn read_fragment(
    rx: &mut RecvStream,
    wire: WireContext,
    window: &mut ReceiveWindow,
    lane: Lane,
    sequence: usize,
    index: usize,
    scratch: &mut [u8],
) -> Result<()> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    rx.read_exact(&mut raw).await?;
    let length = if index == 0 { F } else { TAIL };
    ensure!(
        wire.decode_fragment(&raw)?
            == FragmentHeader {
                sequence,
                epoch: 1,
                index,
                length
            },
        "Wrong fragment identity or length"
    );
    rx.read_exact(&mut scratch[..length]).await?;
    ensure!(
        window.insert(lane, sequence, 1, index, &scratch[..length], Instant::now())?
            == Insertion::Accepted,
        "Fragment replay"
    );
    Ok(())
}

async fn expect_fin(rx: &mut RecvStream) -> Result<()> {
    let mut raw = [0; 1];
    ensure!(
        rx.read(&mut raw).await?.is_none(),
        "Trailing byte before FIN"
    );
    Ok(())
}

async fn send_initial(
    streams: (&mut SendStream, &mut SendStream),
    wire: WireContext,
    window: &mut SendWindow,
    deadlines: &mut VecDeque<Instant>,
    stats: &mut Stats,
    scenario: Scenario,
    session_end: Instant,
) -> Result<()> {
    let (tx, secondary) = streams;
    for sequence in 2..=INITIAL_LAST {
        admit(window, deadlines, sequence, 2, stats)?;
        timeout_at(oldest(deadlines, session_end), async {
            send_control(
                tx,
                wire,
                Control::Admit {
                    manifest: manifest(sequence),
                    secondary_mask: 2,
                },
            )
            .await?;
            let data = window.payload(sequence, 1, Instant::now())?;
            fragment(tx, wire, sequence, 0, &data[..F]).await
        })
        .await
        .context("Initial striped primary deadline")??;
    }
    timeout_at(oldest(deadlines, session_end), async {
        if scenario == Scenario::Reset {
            secondary.reset(19u32.into())?;
        } else {
            // Complete 3 and 5 before 2. A clean FIN leaves exact tail gaps.
            for sequence in [3, 5] {
                let data = window.payload(sequence, 1, Instant::now())?;
                fragment(secondary, wire, sequence, 1, &data[F..]).await?;
            }
            if scenario == Scenario::PartialHeader {
                secondary.write_all(b"I").await?;
            }
            secondary.finish()?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Initial striped secondary deadline")??;
    Ok(())
}

async fn receive_initial(
    rx: &mut RecvStream,
    secondary: &mut RecvStream,
    wire: WireContext,
    window: &mut ReceiveWindow,
    deadlines: &mut VecDeque<Instant>,
    stats: &mut Stats,
    session_end: Instant,
) -> Result<[bool; WINDOW]> {
    let mut scratch = vec![0; F];
    for sequence in 2..=INITIAL_LAST {
        timeout_at(oldest(deadlines, session_end), async {
            ensure!(
                read_control(rx, wire).await?
                    == Control::Admit {
                        manifest: manifest(sequence),
                        secondary_mask: 2
                    },
                "Wrong striped admission"
            );
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Initial admission deadline")??;
        let now = Instant::now();
        window.reserve(manifest(sequence), 2, now)?;
        deadlines.push_back(now + LIFE);
        peak(
            &mut stats.credit,
            window.outstanding(),
            window.reserved_bytes(),
        )?;
        timeout_at(
            oldest(deadlines, session_end),
            read_fragment(rx, wire, window, Lane::Primary, sequence, 0, &mut scratch),
        )
        .await
        .context("Initial primary receive deadline")??;
    }
    let mut present = [false; WINDOW];
    timeout_at(oldest(deadlines, session_end), async {
        loop {
            let mut raw = [0; FRAGMENT_HEADER_BYTES];
            match secondary.read_exact(&mut raw[..1]).await {
                Ok(()) => {}
                Err(ReadExactError::FinishedEarly(0))
                | Err(ReadExactError::ReadError(ReadError::Reset(_))) => break,
                Err(error) => return Err(error.into()),
            }
            // Once any header byte arrived, partial header/payload is terminal.
            secondary.read_exact(&mut raw[1..]).await?;
            let h = wire.decode_fragment(&raw)?;
            ensure!(
                (2..=INITIAL_LAST).contains(&h.sequence)
                    && h.epoch == 1
                    && h.index == 1
                    && h.length == TAIL
                    && !present[h.sequence - 2],
                "Invalid secondary header or replay"
            );
            secondary.read_exact(&mut scratch[..TAIL]).await?;
            ensure!(
                window.insert(
                    Lane::Secondary,
                    h.sequence,
                    1,
                    1,
                    &scratch[..TAIL],
                    Instant::now()
                )? == Insertion::Accepted,
                "Invalid secondary insertion"
            );
            present[h.sequence - 2] = true;
        }
        stats.out_of_order = present[1] && !present[0];
        ensure!(
            window
                .commit_next(Instant::now(), |_, _| anyhow::bail!(
                    "Out-of-order publication"
                ))?
                .is_none(),
            "Older incomplete record was published"
        );
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Initial secondary receive deadline")??;
    Ok(present)
}

async fn sender_repair(
    tx: &mut SendStream,
    rx: &mut RecvStream,
    wire: WireContext,
    session: [u8; 16],
    window: &mut SendWindow,
    stats: &mut Stats,
    scenario: Scenario,
) -> Result<()> {
    let expected = retirement(session);
    let mut raw = [0; 52];
    rx.read_exact(&mut raw).await?;
    ensure!(raw == expected, "Invalid retirement");
    tx.write_all(&expected).await?;
    window.retire_secondary(Instant::now())?;
    stats.retired = true;
    let missing: &[usize] = if scenario == Scenario::Reset {
        &[2, 3, 4, 5]
    } else {
        &[2, 4]
    };
    for &sequence in missing {
        ensure!(
            read_control(rx, wire).await?
                == Control::Repair {
                    sequence,
                    epoch: 1,
                    mask: 2
                },
            "Noncanonical or unnecessary repair"
        );
        let repair = window.request_repair(sequence, 1, 2, Instant::now())?;
        for (index, data) in repair.fragments() {
            ensure!(index == 1 && data.len() == TAIL, "Nonselective repair");
            fragment(tx, wire, sequence, index, data).await?;
            stats.repair_bytes += data.len();
        }
        stats.repairs.push((sequence, 2));
    }
    Ok(())
}

async fn receiver_repair(
    streams: (&mut SendStream, &mut RecvStream),
    wire: WireContext,
    session: [u8; 16],
    window: &mut ReceiveWindow,
    stats: &mut Stats,
    present: [bool; WINDOW],
    scenario: Scenario,
) -> Result<()> {
    let (tx, rx) = streams;
    let expected = retirement(session);
    let mut request = expected;
    if scenario == Scenario::BadRetirement {
        request[36] ^= 1;
    }
    tx.write_all(&request).await?;
    let mut echo = [0; 52];
    rx.read_exact(&mut echo).await?;
    ensure!(echo == expected, "Invalid retirement echo");
    window.retire_secondary(Instant::now())?;
    stats.retired = true;
    let mut scratch = vec![0; F];
    for (offset, received) in present.into_iter().enumerate() {
        if received {
            continue;
        }
        let sequence = offset + 2;
        let mask = window.request_repair(sequence, Instant::now())?;
        ensure!(mask == 2, "Repair mask differs from missing assigned tail");
        send_control(
            tx,
            wire,
            Control::Repair {
                sequence,
                epoch: 1,
                mask,
            },
        )
        .await?;
        read_fragment(rx, wire, window, Lane::Repair, sequence, 1, &mut scratch).await?;
        stats.repairs.push((sequence, mask));
        stats.repair_bytes += TAIL;
    }
    Ok(())
}

fn publish(window: &mut ReceiveWindow, sequence: usize) -> Result<()> {
    ensure!(
        window.commit_next(Instant::now(), |m, data| {
            ensure!(
                m == manifest(sequence)
                    && data.len() == LENGTH
                    && data
                        .iter()
                        .enumerate()
                        .all(|(i, &b)| b == byte(sequence, i)),
                "Exact ordered codec fixture validation"
            );
            Ok(())
        })? == Some(manifest(sequence)),
        "Missing ordered publication"
    );
    Ok(())
}

async fn sender_striped(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    scenario: Scenario,
    stats: &mut Stats,
) -> Result<()> {
    let mut window = SendWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, true, STRIPED).await?;
        let mut handshake_guard = Guard { conn, armed: true };
        let (mut secondary, mut secondary_reply) = secondary_stream(conn, session, true).await?;
        let mut guard = Guard { conn, armed: true };
        handshake_guard.armed = false;
        expect_fin(&mut secondary_reply).await?;
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        admit(&mut window, &mut deadlines, 1, 0, stats)?;
        timeout_at(oldest(&deadlines, deadline), async {
            send_record(&mut tx, wire, &mut window, 1).await?;
            ensure!(
                read_control(&mut rx, wire).await?
                    == Control::Receipt {
                        sequence: 1,
                        epoch: 1
                    },
                "First keyframe receipt"
            );
            window.acknowledge(1, 1, Instant::now())
        })
        .await
        .context("Keyframe deadline")??;
        deadlines.pop_front();
        stats.credit.receipts = 1;
        send_initial(
            (&mut tx, &mut secondary),
            wire,
            &mut window,
            &mut deadlines,
            stats,
            scenario,
            deadline,
        )
        .await?;
        timeout_at(
            oldest(&deadlines, deadline),
            sender_repair(
                &mut tx,
                &mut rx,
                wire,
                session,
                &mut window,
                stats,
                scenario,
            ),
        )
        .await
        .context("Retirement/repair deadline")??;
        if scenario != Scenario::Reset {
            ensure!(
                timeout_at(oldest(&deadlines, deadline), secondary.stopped())
                    .await??
                    .is_none(),
                "Secondary FIN acknowledgement"
            );
        }
        let mut next = INITIAL_LAST + 1;
        for receipt in 2..=LAST {
            let actual = timeout_at(oldest(&deadlines, deadline), read_control(&mut rx, wire))
                .await
                .context("Receipt deadline")??;
            let Control::Receipt { sequence, epoch } = actual else {
                anyhow::bail!("Expected ordered receipt");
            };
            window.acknowledge(sequence, epoch, Instant::now())?;
            ensure!(sequence == receipt && epoch == 1, "Unexpected receipt");
            deadlines.pop_front();
            stats.credit.receipts += 1;
            if next <= LAST {
                ensure!(
                    window.secondary_retired() && window.outstanding() == WINDOW - 1,
                    "Refill must preserve occupied credit"
                );
                stats.credit.refills_while_outstanding += 1;
                admit(&mut window, &mut deadlines, next, 0, stats)?;
                timeout_at(
                    oldest(&deadlines, deadline),
                    send_record(&mut tx, wire, &mut window, next),
                )
                .await
                .context("Primary refill deadline")??;
                stats.primary_after_retirement += 1;
                next += 1;
            }
        }
        ensure!(
            window.outstanding() == 0 && window.retained_bytes() == 0 && deadlines.is_empty(),
            "Undrained sender"
        );
        send_control(
            &mut tx,
            wire,
            Control::End {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        tx.finish()?;
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::EndReceipt {
                    last: LAST,
                    epoch: 1
                },
            "EndReceipt"
        );
        expect_fin(&mut rx).await?;
        ensure!(tx.stopped().await?.is_none(), "Primary FIN acknowledgement");
        window.finish(LAST, Instant::now())?;
        guard.armed = false;
        stats.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Striped continuous sender session")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"striped continuous sender abort");
    }
    ensure!(
        window.is_closed() && window.retained_bytes() == 0,
        "Sender credit leak"
    );
    result
}

async fn receiver_striped(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    scenario: Scenario,
    stats: &mut Stats,
) -> Result<()> {
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, false, STRIPED).await?;
        let mut handshake_guard = Guard { conn, armed: true };
        let (mut secondary_reply, mut secondary) = secondary_stream(conn, session, false).await?;
        let mut guard = Guard { conn, armed: true };
        handshake_guard.armed = false;
        secondary_reply.finish()?;
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        receive_record(&mut rx, wire, &mut window, 1, &mut deadlines, deadline).await?;
        publish(&mut window, 1)?;
        timeout_at(
            oldest(&deadlines, deadline),
            send_control(
                &mut tx,
                wire,
                Control::Receipt {
                    sequence: 1,
                    epoch: 1,
                },
            ),
        )
        .await??;
        deadlines.pop_front();
        stats.credit.receipts = 1;
        let present = receive_initial(
            &mut rx,
            &mut secondary,
            wire,
            &mut window,
            &mut deadlines,
            stats,
            deadline,
        )
        .await?;
        timeout_at(
            oldest(&deadlines, deadline),
            receiver_repair(
                (&mut tx, &mut rx),
                wire,
                session,
                &mut window,
                stats,
                present,
                scenario,
            ),
        )
        .await
        .context("Retirement/repair deadline")??;
        let mut next = INITIAL_LAST + 1;
        for receipt in 2..=LAST {
            if receipt == 2 && scenario == Scenario::SilentReceipt {
                timeout_at(oldest(&deadlines, deadline), std::future::pending::<()>())
                    .await
                    .context("Injected receipt deadline")?;
            }
            publish(&mut window, receipt)?;
            let expiry = deadlines.pop_front().context("Missing admitted deadline")?;
            let ack = if receipt == 2 && scenario == Scenario::InvalidReceipt {
                3
            } else {
                receipt
            };
            timeout_at(
                expiry.min(deadline),
                send_control(
                    &mut tx,
                    wire,
                    Control::Receipt {
                        sequence: ack,
                        epoch: 1,
                    },
                ),
            )
            .await??;
            stats.credit.receipts += 1;
            if next <= LAST {
                ensure!(
                    window.secondary_retired() && window.outstanding() == WINDOW - 1,
                    "Refill must preserve occupied credit"
                );
                stats.credit.refills_while_outstanding += 1;
                receive_record(&mut rx, wire, &mut window, next, &mut deadlines, deadline).await?;
                peak(
                    &mut stats.credit,
                    window.outstanding(),
                    window.reserved_bytes(),
                )?;
                stats.primary_after_retirement += 1;
                next += 1;
            }
        }
        ensure!(
            window.outstanding() == 0 && window.reserved_bytes() == 0 && deadlines.is_empty(),
            "Undrained receiver"
        );
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::End {
                    last: LAST,
                    epoch: 1
                },
            "End"
        );
        expect_fin(&mut rx).await?;
        window.finish(LAST, 1, Instant::now())?;
        send_control(
            &mut tx,
            wire,
            Control::EndReceipt {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        tx.finish()?;
        ensure!(tx.stopped().await?.is_none(), "Receipt FIN acknowledgement");
        guard.armed = false;
        stats.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Striped continuous receiver session")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"striped continuous receiver abort");
    }
    ensure!(
        window.is_closed() && window.reserved_bytes() == 0,
        "Receiver credit leak"
    );
    result
}

async fn exercise(scenario: Scenario) -> Result<(Result<()>, Result<()>, Stats, Stats)> {
    let deadline = Instant::now() + SESSION;
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            Some(STRIPED.alpn),
        ),
    )
    .await??;
    let result = async {
        let client = timeout_at(
            deadline,
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None),
        )
        .await??;
        let result = async {
            let addr = address(&host)?;
            address(&client)?;
            let (out, inc) = timeout_at(deadline, async {
                tokio::try_join!(
                    async {
                        Ok::<_, anyhow::Error>(
                            client
                                .connect(
                                    EndpointAddr::new(host.id()).with_ip_addr(addr),
                                    STRIPED.alpn,
                                )
                                .await?,
                        )
                    },
                    async {
                        Ok::<_, anyhow::Error>(
                            host.accept().await.context("Listener closed")?.await?,
                        )
                    }
                )
            })
            .await??;
            let mut sent = Stats::default();
            let mut received = Stats::default();
            let (a, b) = tokio::join!(
                sender_striped(&out, client.id(), host.id(), deadline, scenario, &mut sent),
                receiver_striped(
                    &inc,
                    host.id(),
                    client.id(),
                    deadline,
                    scenario,
                    &mut received
                )
            );
            out.close(0u32.into(), b"striped continuous done");
            inc.close(0u32.into(), b"striped continuous done");
            Ok::<_, anyhow::Error>((a, b, sent, received))
        }
        .await;
        timeout_at(Instant::now() + LIFE, client.close()).await?;
        result
    }
    .await;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}

#[path = "recovery_v15_continuous_striped_tests.rs"]
mod tests;
