//! Independent secondary worker and cross-record reorder proof.
//! Test-only generated QUIC, no retirement/recovery on this separate profile.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::{sync::mpsc, task::JoinSet};

#[path = "recovery_v15_async_budget.rs"]
mod budget;
use budget::{ByteBudget, ByteLease};

// Queue capacity plus worker-held and controller-held copies. Excludes
// logical authority payloads, headers, allocator overhead and QUIC/OS memory.
const COPY_LIMIT: usize = (WINDOW + 2) * F;

const ASYNC: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-striped/1",
    id: 0x1527,
    lanes: 2,
    records: LAST,
};

const LONG: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-striped-long/1",
    id: 0x1528,
    lanes: 2,
    records: 1200,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None,
    WrongSequence,
    Stall,
}

#[derive(Default, Debug)]
struct Proof {
    credit: Evidence,
    jobs: usize,
    reordered: usize,
    queue_peak: usize,
    joined: bool,
    injected: bool,
    authority_released: bool,
    copy_peak: usize,
    copies_released: bool,
}

#[derive(Clone, Copy)]
struct Job {
    sequence: usize,
    expiry: Instant,
}
impl Job {
    fn index(self) -> usize {
        if self.sequence.is_multiple_of(2) {
            0
        } else {
            1
        }
    }
}
struct Work {
    job: Job,
    data: Box<[u8]>,
    // Drop the buffer before releasing its reservation.
    _lease: ByteLease,
}
impl Work {
    fn copy(job: Job, bytes: &[u8], budget: &ByteBudget) -> Result<Self> {
        let lease = budget.reserve(bytes.len())?;
        Ok(Self {
            job,
            data: bytes.to_vec().into_boxed_slice(),
            _lease: lease,
        })
    }

    fn zeroed(job: Job, budget: &ByteBudget) -> Result<Self> {
        let length = extent(job.index());
        let lease = budget.reserve(length)?;
        Ok(Self {
            job,
            data: vec![0; length].into_boxed_slice(),
            _lease: lease,
        })
    }
}

fn schedule(job: Job, pending: &mut Option<Job>, last: usize) -> Result<[Option<Job>; 2]> {
    if job.sequence == last {
        ensure!(pending.is_none(), "Unpaired record at final admission");
        Ok([Some(job), None])
    } else if job.sequence.is_multiple_of(2) {
        ensure!(
            pending.replace(job).is_none(),
            "Duplicate pending secondary job"
        );
        Ok([None, None])
    } else {
        let earlier = pending.take().context("Missing preceding secondary job")?;
        ensure!(
            earlier.sequence + 1 == job.sequence,
            "Nonadjacent secondary job"
        );
        // Later record's secondary fragment is intentionally delivered first.
        Ok([Some(job), Some(earlier)])
    }
}

async fn secondary(
    conn: &Connection,
    session: [u8; 16],
    initiator: bool,
    profile: SessionProfile,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = if initiator {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    let mut guard = Guard { conn, armed: true };
    ensure!(
        tx.id() == rx.id() && u64::from(tx.id()) == u64::from(SECONDARY_ID),
        "Wrong async lane ID"
    );
    let mut expected = [0; 32];
    expected[..8].copy_from_slice(b"IL15CBN1");
    expected[8..24].copy_from_slice(&session);
    expected[24..28].copy_from_slice(&profile.id.to_be_bytes());
    expected[28..32].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    let mut got = [0; 32];
    if initiator {
        tx.write_all(&expected).await?;
        rx.read_exact(&mut got).await?;
    } else {
        rx.read_exact(&mut got).await?;
        ensure!(got == expected, "Wrong async secondary binding");
        tx.write_all(&expected).await?;
    }
    ensure!(got == expected, "Wrong async lane echo");
    guard.armed = false;
    Ok((tx, rx))
}

async fn send_worker(
    conn: Connection,
    mut stream: SendStream,
    wire: WireContext,
    mut jobs: mpsc::Receiver<Work>,
    deadline: Instant,
    fault: Fault,
    injected: Arc<AtomicBool>,
) -> Result<()> {
    let mut guard = Guard {
        conn: &conn,
        armed: true,
    };
    while let Some(work) = timeout_at(deadline, jobs.recv())
        .await
        .context("Secondary job deadline")?
    {
        let j = work.job;
        timeout_at(j.expiry.min(deadline), async {
            ensure!(
                work.data.len() == extent(j.index()),
                "Wrong local secondary extent"
            );
            if j.sequence == 9 && fault != Fault::None {
                injected.store(true, Ordering::Release);
            }
            if j.sequence == 9 && fault == Fault::Stall {
                std::future::pending::<()>().await;
            }
            let sequence = if j.sequence == 9 && fault == Fault::WrongSequence {
                j.sequence - 1
            } else {
                j.sequence
            };
            fragment(&mut stream, wire, sequence, j.index(), &work.data).await
        })
        .await
        .context("Secondary write deadline")??;
    }
    timeout_at(deadline, async {
        stream.finish()?;
        ensure!(
            stream.stopped().await?.is_none(),
            "Secondary FIN acknowledgement"
        );
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    guard.armed = false;
    Ok(())
}

async fn receive_worker(
    conn: Connection,
    mut stream: RecvStream,
    wire: WireContext,
    mut jobs: mpsc::Receiver<Job>,
    events: mpsc::Sender<Work>,
    deadline: Instant,
    budget: ByteBudget,
) -> Result<()> {
    let mut guard = Guard {
        conn: &conn,
        armed: true,
    };
    while let Some(job) = timeout_at(deadline, jobs.recv())
        .await
        .context("Secondary receive job deadline")?
    {
        timeout_at(job.expiry.min(deadline), async {
            let mut work = Work::zeroed(job, &budget)?;
            ensure!(
                read_piece(
                    &mut stream,
                    wire,
                    job.sequence,
                    job.index(),
                    &mut work.data,
                    false
                )
                .await?,
                "Unexpected secondary EOF"
            );
            events
                .send(work)
                .await
                .context("Secondary event owner stopped")?;
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Secondary receive/event deadline")??;
    }
    timeout_at(deadline, expect_fin(&mut stream)).await??;
    guard.armed = false;
    Ok(())
}

async fn join_worker(
    workers: &mut JoinSet<Result<()>>,
    proof: &mut Proof,
    deadline: Instant,
) -> Result<()> {
    timeout_at(deadline, workers.join_next())
        .await
        .context("Lane worker join deadline")?
        .context("Missing lane worker")???;
    ensure!(workers.is_empty(), "Unexpected extra lane worker");
    proof.joined = true;
    Ok(())
}
async fn abort_workers(workers: &mut JoinSet<Result<()>>, proof: &mut Proof) -> Result<()> {
    workers.abort_all();
    timeout_at(Instant::now() + LIFE, async {
        while workers.join_next().await.is_some() {}
    })
    .await
    .context("Canceled lane worker join deadline")?;
    ensure!(workers.is_empty(), "Leaked lane worker");
    proof.joined = true;
    Ok(())
}

async fn queue<T>(
    tx: &mpsc::Sender<T>,
    value: T,
    expiry: Instant,
    proof: &mut Proof,
) -> Result<()> {
    timeout_at(expiry, tx.send(value))
        .await
        .context("Lane queue deadline")?
        .map_err(|_| anyhow::anyhow!("Lane queue closed"))?;
    proof.queue_peak = proof.queue_peak.max(WINDOW - tx.capacity());
    ensure!(proof.queue_peak <= WINDOW, "Lane queue over capacity");
    proof.jobs += 1;
    Ok(())
}

async fn sender(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    fault: Fault,
    proof: &mut Proof,
    profile: SessionProfile,
) -> Result<()> {
    let mut window = SendWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let injected = Arc::new(AtomicBool::new(false));
    let mut workers = JoinSet::new();
    let budget = ByteBudget::new(COPY_LIMIT);
    let last = profile.records;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, true, profile).await?;
        let mut handshake = Guard { conn, armed: true };
        let (sec, mut reply) = secondary(conn, session, true, profile).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        expect_fin(&mut reply).await?;
        let (jobs, secondary_jobs) = mpsc::channel(WINDOW);
        workers.spawn(send_worker(
            conn.clone(),
            sec,
            wire,
            secondary_jobs,
            deadline,
            fault,
            Arc::clone(&injected),
        ));
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut pending = None;
        let mut next = 1;
        for receipt in 1..=last {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= last && window.outstanding() < limit {
                let mask = assignment(next, false);
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    proof.credit.refills_while_outstanding += 1;
                }
                let now = Instant::now();
                ensure!(
                    window.admit(manifest(next).kind, payload(next), mask, now)? == manifest(next),
                    "Async sender admission"
                );
                let expiry = now + LIFE;
                deadlines.push_back(expiry);
                peak(
                    &mut proof.credit,
                    window.outstanding(),
                    window.retained_bytes(),
                )?;
                timeout_at(oldest(&deadlines, deadline), async {
                    send_control(
                        &mut tx,
                        wire,
                        Control::Admit {
                            manifest: manifest(next),
                            secondary_mask: mask,
                        },
                    )
                    .await?;
                    let data = window.payload(next, 1, Instant::now())?;
                    for index in 0..2 {
                        if mask & (1 << index) == 0 {
                            fragment(&mut tx, wire, next, index, piece(data, index)).await?;
                        }
                    }
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .context("Primary admission/write deadline")??;
                if mask != 0 {
                    for j in schedule(
                        Job {
                            sequence: next,
                            expiry,
                        },
                        &mut pending,
                        last,
                    )?
                    .into_iter()
                    .flatten()
                    {
                        let data = piece(window.payload(j.sequence, 1, Instant::now())?, j.index());
                        let work = Work::copy(j, data, &budget)?;
                        queue(&jobs, work, oldest(&deadlines, deadline), proof).await?;
                    }
                }
                next += 1;
            }
            let actual = timeout_at(oldest(&deadlines, deadline), read_control(&mut rx, wire))
                .await
                .context("Async receipt deadline")??;
            ensure!(
                actual
                    == Control::Receipt {
                        sequence: receipt,
                        epoch: 1
                    },
                "Wrong async ordered receipt"
            );
            window.acknowledge(receipt, 1, Instant::now())?;
            deadlines.pop_front();
            proof.credit.receipts += 1;
        }
        ensure!(
            pending.is_none()
                && window.outstanding() == 0
                && window.retained_bytes() == 0
                && deadlines.is_empty(),
            "Undrained async sender"
        );
        drop(jobs);
        join_worker(&mut workers, proof, deadline).await?;
        send_control(&mut tx, wire, Control::End { last, epoch: 1 }).await?;
        tx.finish()?;
        ensure!(
            read_control(&mut rx, wire).await? == Control::EndReceipt { last, epoch: 1 },
            "Wrong async terminal receipt"
        );
        expect_fin(&mut rx).await?;
        ensure!(tx.stopped().await?.is_none(), "Primary FIN acknowledgement");
        window.finish(last, Instant::now())?;
        guard.armed = false;
        proof.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Async sender session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"async sender abort");
        abort_workers(&mut workers, proof).await?;
    }
    ensure!(
        window.is_closed() && window.outstanding() == 0 && window.retained_bytes() == 0,
        "Async sender retained authority"
    );
    proof.authority_released = true;
    proof.copy_peak = budget.peak();
    ensure!(budget.live() == 0, "Async copied payload leaked");
    proof.copies_released = true;
    proof.injected = injected.load(Ordering::Acquire);
    result
}

async fn receiver(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    proof: &mut Proof,
    profile: SessionProfile,
) -> Result<()> {
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let mut workers = JoinSet::new();
    let budget = ByteBudget::new(COPY_LIMIT);
    let last = profile.records;
    let result = timeout_at(deadline, async {
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, false, profile).await?;
        let mut handshake = Guard { conn, armed: true };
        let (mut reply, sec) = secondary(conn, session, false, profile).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        reply.finish()?;
        let (jobs, secondary_jobs) = mpsc::channel(WINDOW);
        let (events, mut ready) = mpsc::channel(WINDOW);
        workers.spawn(receive_worker(
            conn.clone(),
            sec,
            wire,
            secondary_jobs,
            events,
            deadline,
            budget.clone(),
        ));
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut complete = VecDeque::with_capacity(WINDOW);
        let mut pending = None;
        let mut scratch = vec![0; F];
        let mut next = 1;
        for receipt in 1..=last {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= last && window.outstanding() < limit {
                let mask = assignment(next, false);
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    proof.credit.refills_while_outstanding += 1;
                }
                timeout_at(oldest(&deadlines, deadline), async {
                    ensure!(
                        read_control(&mut rx, wire).await?
                            == Control::Admit {
                                manifest: manifest(next),
                                secondary_mask: mask
                            },
                        "Wrong async admission"
                    );
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .context("Primary admission deadline")??;
                let now = Instant::now();
                let expiry = now + LIFE;
                window.reserve(manifest(next), mask, now)?;
                deadlines.push_back(expiry);
                peak(
                    &mut proof.credit,
                    window.outstanding(),
                    window.reserved_bytes(),
                )?;
                timeout_at(oldest(&deadlines, deadline), async {
                    for index in 0..2 {
                        if mask & (1 << index) == 0 {
                            ensure!(
                                read_piece(&mut rx, wire, next, index, &mut scratch, false).await?,
                                "Missing primary fragment"
                            );
                            ensure!(
                                window.insert(
                                    Lane::Primary,
                                    next,
                                    1,
                                    index,
                                    &scratch[..extent(index)],
                                    Instant::now()
                                )? == Insertion::Accepted,
                                "Primary replay"
                            );
                        }
                    }
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .context("Primary fragment deadline")??;
                if mask != 0 {
                    for j in schedule(
                        Job {
                            sequence: next,
                            expiry,
                        },
                        &mut pending,
                        last,
                    )?
                    .into_iter()
                    .flatten()
                    {
                        queue(&jobs, j, oldest(&deadlines, deadline), proof).await?;
                    }
                }
                next += 1;
            }
            if receipt > 1 {
                while !complete.contains(&receipt) {
                    let work = timeout_at(oldest(&deadlines, deadline), ready.recv())
                        .await
                        .context("Secondary event deadline")?
                        .context("Secondary worker ended early")?;
                    let j = work.job;
                    ensure!(
                        j.sequence >= receipt
                            && j.sequence < next
                            && !complete.contains(&j.sequence),
                        "Unexpected or replayed secondary event"
                    );
                    ensure!(
                        window.insert(
                            Lane::Secondary,
                            j.sequence,
                            1,
                            j.index(),
                            &work.data,
                            Instant::now()
                        )? == Insertion::Accepted,
                        "Secondary replay"
                    );
                    if j.sequence != receipt {
                        proof.reordered += 1;
                        ensure!(
                            window
                                .commit_next(Instant::now(), |_, _| anyhow::bail!(
                                    "Premature reordered publication"
                                ))?
                                .is_none(),
                            "Reordered publication"
                        );
                    }
                    ensure!(
                        complete.len() < WINDOW,
                        "Completion metadata exceeds credit"
                    );
                    complete.push_back(j.sequence);
                }
                let index = complete
                    .iter()
                    .position(|&n| n == receipt)
                    .context("Missing secondary completion")?;
                complete.remove(index);
            }
            publish(&mut window, receipt)?;
            let expiry = deadlines.pop_front().context("Missing receiver deadline")?;
            timeout_at(
                expiry.min(deadline),
                send_control(
                    &mut tx,
                    wire,
                    Control::Receipt {
                        sequence: receipt,
                        epoch: 1,
                    },
                ),
            )
            .await??;
            proof.credit.receipts += 1;
        }
        ensure!(
            pending.is_none()
                && complete.is_empty()
                && window.outstanding() == 0
                && window.reserved_bytes() == 0
                && deadlines.is_empty(),
            "Undrained async receiver"
        );
        drop(jobs);
        join_worker(&mut workers, proof, deadline).await?;
        ensure!(
            ready.recv().await.is_none(),
            "Unexpected extra secondary event"
        );
        ensure!(
            read_control(&mut rx, wire).await? == Control::End { last, epoch: 1 },
            "Wrong async End"
        );
        expect_fin(&mut rx).await?;
        window.finish(last, 1, Instant::now())?;
        send_control(&mut tx, wire, Control::EndReceipt { last, epoch: 1 }).await?;
        tx.finish()?;
        ensure!(
            tx.stopped().await?.is_none(),
            "Feedback FIN acknowledgement"
        );
        guard.armed = false;
        proof.credit.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Async receiver session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"async receiver abort");
        abort_workers(&mut workers, proof).await?;
    }
    ensure!(
        window.is_closed() && window.outstanding() == 0 && window.reserved_bytes() == 0,
        "Async receiver retained authority"
    );
    proof.authority_released = true;
    proof.copy_peak = budget.peak();
    ensure!(budget.live() == 0, "Async copied payload leaked");
    proof.copies_released = true;
    result
}

async fn exercise(
    fault: Fault,
    profile: SessionProfile,
) -> Result<(Result<()>, Result<()>, Proof, Proof)> {
    ensure!(
        profile.records >= 4 && profile.records.is_multiple_of(2),
        "Invalid fixture record count"
    );
    let deadline = Instant::now() + SESSION;
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(
            SecretKey::generate(),
            "127.0.0.1:0".parse()?,
            Some(profile.alpn),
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
                                    profile.alpn,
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
            let mut sent = Proof::default();
            let mut received = Proof::default();
            let (a, b) = tokio::join!(
                sender(
                    &out,
                    client.id(),
                    host.id(),
                    deadline,
                    fault,
                    &mut sent,
                    profile
                ),
                receiver(
                    &inc,
                    host.id(),
                    client.id(),
                    deadline,
                    &mut received,
                    profile
                )
            );
            out.close(0u32.into(), b"async done");
            inc.close(0u32.into(), b"async done");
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

#[path = "recovery_v15_async_striped_tests.rs"]
mod tests;
