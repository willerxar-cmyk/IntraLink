//! Steady dual-stream refill followed by a locally injected retirement.
//! Generated-only, independent test ALPN; not independent NICs or product media.
use super::*;

#[path = "recovery_v15_async_striped.rs"]
mod async_striped;

const STEADY: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-steady-striped/1",
    id: 0x1526,
    lanes: 2,
    records: LAST,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loss {
    None,
    Fin,
    Reset,
    PartialPayload,
    BadRetirement,
    SilentRepair,
}

#[derive(Clone, Copy, Debug)]
struct Plan {
    at: usize,
    loss: Loss,
}

impl Plan {
    fn loses(self, sequence: usize) -> bool {
        self.loss != Loss::None && self.at == sequence
    }
}

#[derive(Default, Debug)]
struct Metrics {
    stats: Stats,
    dual_records: usize,
    dual_refills: usize,
    primary_refills: usize,
    large_secondary: usize,
    small_secondary: usize,
}

fn binding(session: [u8; 16]) -> [u8; 32] {
    let mut raw = [0; 32];
    raw[..8].copy_from_slice(b"IL15CBN1");
    raw[8..24].copy_from_slice(&session);
    raw[24..28].copy_from_slice(&STEADY.id.to_be_bytes());
    raw[28..32].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    raw
}

async fn bind_secondary(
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
        "Wrong steady stream"
    );
    let expected = binding(session);
    let mut actual = [0; 32];
    if initiator {
        tx.write_all(&expected).await?;
        rx.read_exact(&mut actual).await?;
    } else {
        rx.read_exact(&mut actual).await?;
        ensure!(actual == expected, "Wrong steady lane binding");
        tx.write_all(&expected).await?;
    }
    ensure!(actual == expected, "Wrong steady lane echo");
    guard.armed = false;
    Ok((tx, rx))
}

fn retire_bytes(session: [u8; 16], sequence: usize) -> Result<[u8; 52]> {
    let mut raw = [0; 52];
    raw[..8].copy_from_slice(b"IL15RET1");
    raw[8..24].copy_from_slice(&session);
    raw[24..28].copy_from_slice(&STEADY.id.to_be_bytes());
    raw[28..32].copy_from_slice(&u32::try_from(sequence)?.to_be_bytes());
    raw[32..36].copy_from_slice(&1u32.to_be_bytes());
    raw[36..40].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    Ok(raw)
}

fn assignment(sequence: usize, retired: bool) -> u64 {
    if sequence == 1 || retired {
        0
    } else if sequence.is_multiple_of(2) {
        1
    } else {
        2
    }
}

fn piece(data: &[u8], index: usize) -> &[u8] {
    if index == 0 { &data[..F] } else { &data[F..] }
}
fn extent(index: usize) -> usize {
    if index == 0 { F } else { TAIL }
}

fn count_dual(metrics: &mut Metrics, mask: u64, sequence: usize) {
    metrics.dual_records += 1;
    if sequence > INITIAL_LAST {
        metrics.dual_refills += 1;
    }
    if mask == 1 {
        metrics.large_secondary += 1;
    } else {
        metrics.small_secondary += 1;
    }
}

// The first-byte read distinguishes a boundary FIN/reset from a partial
// header/payload. Only an authenticated secondary boundary failure repairs.
async fn read_piece(
    rx: &mut RecvStream,
    wire: WireContext,
    sequence: usize,
    index: usize,
    scratch: &mut [u8],
    allow_loss: bool,
) -> Result<bool> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    match rx.read_exact(&mut raw[..1]).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0))
        | Err(ReadExactError::ReadError(ReadError::Reset(_)))
            if allow_loss =>
        {
            return Ok(false);
        }
        Err(error) => return Err(error.into()),
    }
    rx.read_exact(&mut raw[1..]).await?;
    let length = extent(index);
    ensure!(
        wire.decode_fragment(&raw)?
            == FragmentHeader {
                sequence,
                epoch: 1,
                index,
                length
            },
        "Wrong steady fragment header"
    );
    rx.read_exact(&mut scratch[..length]).await?;
    Ok(true)
}

struct SenderIo<'a> {
    primary: &'a mut SendStream,
    feedback: &'a mut RecvStream,
    secondary: &'a mut SendStream,
    wire: WireContext,
    session: [u8; 16],
}
impl SenderIo<'_> {
    async fn transfer(
        &mut self,
        window: &mut SendWindow,
        sequence: usize,
        mask: u64,
        plan: Plan,
        metrics: &mut Metrics,
    ) -> Result<()> {
        let wire = self.wire;
        send_control(
            self.primary,
            wire,
            Control::Admit {
                manifest: manifest(sequence),
                secondary_mask: mask,
            },
        )
        .await?;
        if mask == 0 {
            let data = window.payload(sequence, 1, Instant::now())?;
            for index in 0..2 {
                fragment(self.primary, wire, sequence, index, piece(data, index)).await?;
            }
            if sequence > INITIAL_LAST && window.secondary_retired() {
                metrics.primary_refills += 1;
            }
            return Ok(());
        }
        let secondary_index = if mask == 1 { 0 } else { 1 };
        let primary_index = 1 - secondary_index;
        {
            let data = window.payload(sequence, 1, Instant::now())?;
            let primary = fragment(
                self.primary,
                wire,
                sequence,
                primary_index,
                piece(data, primary_index),
            );
            let secondary = async {
                if plan.loses(sequence) {
                    match plan.loss {
                        Loss::Reset => {
                            self.secondary.reset(19u32.into())?;
                        }
                        Loss::PartialPayload => {
                            let header = wire.encode_fragment(FragmentHeader {
                                sequence,
                                epoch: 1,
                                index: secondary_index,
                                length: extent(secondary_index),
                            })?;
                            self.secondary.write_all(&header).await?;
                            self.secondary
                                .write_all(&piece(data, secondary_index)[..1])
                                .await?;
                            self.secondary.finish()?;
                        }
                        _ => self.secondary.finish()?,
                    }
                } else {
                    fragment(
                        self.secondary,
                        wire,
                        sequence,
                        secondary_index,
                        piece(data, secondary_index),
                    )
                    .await?;
                }
                Ok::<_, anyhow::Error>(())
            };
            // Both lane writes are live in the same await, rather than
            // filling one entire lane before starting the other.
            tokio::try_join!(primary, secondary)?;
        }
        if !plan.loses(sequence) {
            count_dual(metrics, mask, sequence);
            return Ok(());
        }
        let expected = retire_bytes(self.session, sequence)?;
        let mut raw = [0; 52];
        self.feedback.read_exact(&mut raw).await?;
        ensure!(raw == expected, "Wrong steady retirement");
        self.primary.write_all(&expected).await?;
        window.retire_secondary(Instant::now())?;
        metrics.stats.retired = true;
        ensure!(
            read_control(self.feedback, wire).await?
                == Control::Repair {
                    sequence,
                    epoch: 1,
                    mask
                },
            "Wrong steady repair"
        );
        if plan.loss == Loss::SilentRepair {
            std::future::pending::<()>().await;
        }
        let repair = window.request_repair(sequence, 1, mask, Instant::now())?;
        for (index, data) in repair.fragments() {
            ensure!(
                index == secondary_index && data.len() == extent(index),
                "Nonselective steady repair"
            );
            fragment(self.primary, wire, sequence, index, data).await?;
            metrics.stats.repair_bytes += data.len();
        }
        metrics.stats.repairs.push((sequence, mask));
        if plan.loss != Loss::Reset {
            ensure!(
                self.secondary.stopped().await?.is_none(),
                "Secondary FIN acknowledgement"
            );
        }
        Ok(())
    }
}

struct ReceiverIo<'a> {
    primary: &'a mut RecvStream,
    feedback: &'a mut SendStream,
    secondary: &'a mut RecvStream,
    wire: WireContext,
    session: [u8; 16],
    primary_scratch: Vec<u8>,
    secondary_scratch: Vec<u8>,
}
impl ReceiverIo<'_> {
    async fn transfer(
        &mut self,
        window: &mut ReceiveWindow,
        sequence: usize,
        mask: u64,
        plan: Plan,
        metrics: &mut Metrics,
    ) -> Result<()> {
        let wire = self.wire;
        if mask == 0 {
            for index in 0..2 {
                ensure!(
                    read_piece(
                        self.primary,
                        wire,
                        sequence,
                        index,
                        &mut self.primary_scratch,
                        false
                    )
                    .await?,
                    "Missing primary fragment"
                );
                ensure!(
                    window.insert(
                        Lane::Primary,
                        sequence,
                        1,
                        index,
                        &self.primary_scratch[..extent(index)],
                        Instant::now()
                    )? == Insertion::Accepted,
                    "Primary replay"
                );
            }
            if sequence > INITIAL_LAST && window.secondary_retired() {
                metrics.primary_refills += 1;
            }
            return Ok(());
        }
        let secondary_index = if mask == 1 { 0 } else { 1 };
        let primary_index = 1 - secondary_index;
        let (primary, secondary) = tokio::try_join!(
            read_piece(
                self.primary,
                wire,
                sequence,
                primary_index,
                &mut self.primary_scratch,
                false
            ),
            read_piece(
                self.secondary,
                wire,
                sequence,
                secondary_index,
                &mut self.secondary_scratch,
                true
            )
        )?;
        ensure!(primary, "Missing primary piece");
        ensure!(
            window.insert(
                Lane::Primary,
                sequence,
                1,
                primary_index,
                &self.primary_scratch[..extent(primary_index)],
                Instant::now()
            )? == Insertion::Accepted,
            "Primary replay"
        );
        if secondary {
            ensure!(
                window.insert(
                    Lane::Secondary,
                    sequence,
                    1,
                    secondary_index,
                    &self.secondary_scratch[..extent(secondary_index)],
                    Instant::now()
                )? == Insertion::Accepted,
                "Secondary replay"
            );
            count_dual(metrics, mask, sequence);
            return Ok(());
        }
        let expected = retire_bytes(self.session, sequence)?;
        let mut request = expected;
        if plan.loss == Loss::BadRetirement {
            request[36] ^= 1;
        }
        self.feedback.write_all(&request).await?;
        let mut echo = [0; 52];
        self.primary.read_exact(&mut echo).await?;
        ensure!(echo == expected, "Wrong steady retirement echo");
        window.retire_secondary(Instant::now())?;
        metrics.stats.retired = true;
        ensure!(
            window.request_repair(sequence, Instant::now())? == mask,
            "Wrong steady missing mask"
        );
        send_control(
            self.feedback,
            wire,
            Control::Repair {
                sequence,
                epoch: 1,
                mask,
            },
        )
        .await?;
        ensure!(
            read_piece(
                self.primary,
                wire,
                sequence,
                secondary_index,
                &mut self.primary_scratch,
                false
            )
            .await?,
            "Missing repair"
        );
        ensure!(
            window.insert(
                Lane::Repair,
                sequence,
                1,
                secondary_index,
                &self.primary_scratch[..extent(secondary_index)],
                Instant::now()
            )? == Insertion::Accepted,
            "Repair replay"
        );
        metrics.stats.repairs.push((sequence, mask));
        metrics.stats.repair_bytes += extent(secondary_index);
        Ok(())
    }
}

async fn sender(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    plan: Plan,
    metrics: &mut Metrics,
) -> Result<()> {
    let mut window = SendWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, true, STEADY).await?;
        let mut handshake = Guard { conn, armed: true };
        let (mut sec, mut reply) = bind_secondary(conn, session, true).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        expect_fin(&mut reply).await?;
        let mut io = SenderIo {
            primary: &mut tx,
            feedback: &mut rx,
            secondary: &mut sec,
            wire,
            session,
        };
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut next = 1;
        for receipt in 1..=LAST {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= LAST && window.outstanding() < limit {
                let mask = assignment(next, window.secondary_retired());
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    metrics.stats.credit.refills_while_outstanding += 1;
                }
                admit(&mut window, &mut deadlines, next, mask, &mut metrics.stats)?;
                timeout_at(
                    oldest(&deadlines, deadline),
                    io.transfer(&mut window, next, mask, plan, metrics),
                )
                .await
                .context("Steady send or repair deadline")??;
                next += 1;
            }
            let actual = timeout_at(
                oldest(&deadlines, deadline),
                read_control(io.feedback, wire),
            )
            .await
            .context("Steady receipt deadline")??;
            let Control::Receipt { sequence, epoch } = actual else {
                anyhow::bail!("Expected ordered receipt");
            };
            window.acknowledge(sequence, epoch, Instant::now())?;
            ensure!(
                sequence == receipt && epoch == 1,
                "Unexpected steady receipt"
            );
            deadlines.pop_front();
            metrics.stats.credit.receipts += 1;
        }
        ensure!(
            window.outstanding() == 0 && window.retained_bytes() == 0 && deadlines.is_empty(),
            "Undrained steady sender"
        );
        if !window.secondary_retired() {
            io.secondary.finish()?;
            ensure!(
                io.secondary.stopped().await?.is_none(),
                "Final secondary FIN acknowledgement"
            );
        }
        send_control(
            io.primary,
            wire,
            Control::End {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        io.primary.finish()?;
        ensure!(
            read_control(io.feedback, wire).await?
                == Control::EndReceipt {
                    last: LAST,
                    epoch: 1
                },
            "Steady EndReceipt"
        );
        expect_fin(io.feedback).await?;
        ensure!(
            io.primary.stopped().await?.is_none(),
            "Primary FIN acknowledgement"
        );
        window.finish(LAST, Instant::now())?;
        guard.armed = false;
        metrics.stats.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Steady sender session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"steady sender abort");
    }
    ensure!(
        window.is_closed() && window.retained_bytes() == 0,
        "Steady sender leak"
    );
    result
}

async fn receiver(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    plan: Plan,
    metrics: &mut Metrics,
) -> Result<()> {
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, false, STEADY).await?;
        let mut handshake = Guard { conn, armed: true };
        let (mut reply, mut sec) = bind_secondary(conn, session, false).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        reply.finish()?;
        let mut io = ReceiverIo {
            primary: &mut rx,
            feedback: &mut tx,
            secondary: &mut sec,
            wire,
            session,
            primary_scratch: vec![0; F],
            secondary_scratch: vec![0; F],
        };
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut next = 1;
        for receipt in 1..=LAST {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= LAST && window.outstanding() < limit {
                let mask = assignment(next, window.secondary_retired());
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    metrics.stats.credit.refills_while_outstanding += 1;
                }
                timeout_at(oldest(&deadlines, deadline), async {
                    ensure!(
                        read_control(io.primary, wire).await?
                            == Control::Admit {
                                manifest: manifest(next),
                                secondary_mask: mask
                            },
                        "Wrong steady admission"
                    );
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .context("Steady admission deadline")??;
                let now = Instant::now();
                window.reserve(manifest(next), mask, now)?;
                deadlines.push_back(now + LIFE);
                peak(
                    &mut metrics.stats.credit,
                    window.outstanding(),
                    window.reserved_bytes(),
                )?;
                timeout_at(
                    oldest(&deadlines, deadline),
                    io.transfer(&mut window, next, mask, plan, metrics),
                )
                .await
                .context("Steady receive or repair deadline")??;
                next += 1;
            }
            publish(&mut window, receipt)?;
            let expiry = deadlines.pop_front().context("Missing admitted deadline")?;
            timeout_at(
                expiry.min(deadline),
                send_control(
                    io.feedback,
                    wire,
                    Control::Receipt {
                        sequence: receipt,
                        epoch: 1,
                    },
                ),
            )
            .await??;
            metrics.stats.credit.receipts += 1;
        }
        ensure!(
            window.outstanding() == 0 && window.reserved_bytes() == 0 && deadlines.is_empty(),
            "Undrained steady receiver"
        );
        if !window.secondary_retired() {
            expect_fin(io.secondary).await?;
        }
        ensure!(
            read_control(io.primary, wire).await?
                == Control::End {
                    last: LAST,
                    epoch: 1
                },
            "Steady End"
        );
        expect_fin(io.primary).await?;
        window.finish(LAST, 1, Instant::now())?;
        send_control(
            io.feedback,
            wire,
            Control::EndReceipt {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        io.feedback.finish()?;
        ensure!(
            io.feedback.stopped().await?.is_none(),
            "Feedback FIN acknowledgement"
        );
        guard.armed = false;
        metrics.stats.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Steady receiver session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"steady receiver abort");
    }
    ensure!(
        window.is_closed() && window.reserved_bytes() == 0,
        "Steady receiver leak"
    );
    result
}

async fn exercise(plan: Plan) -> Result<(Result<()>, Result<()>, Metrics, Metrics)> {
    let deadline = Instant::now() + SESSION;
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            Some(STEADY.alpn),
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
                                    STEADY.alpn,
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
            let mut sent = Metrics::default();
            let mut received = Metrics::default();
            let (a, b) = tokio::join!(
                sender(&out, client.id(), host.id(), deadline, plan, &mut sent),
                receiver(&inc, host.id(), client.id(), deadline, plan, &mut received)
            );
            out.close(0u32.into(), b"steady done");
            inc.close(0u32.into(), b"steady done");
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

#[path = "recovery_v15_steady_striped_tests.rs"]
mod tests;
