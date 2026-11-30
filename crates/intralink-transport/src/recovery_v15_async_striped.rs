//! Independent secondary worker and cross-record reorder proof.
//! Test-only generated QUIC; separate opt-in retirement profile.
#[cfg(test)]
use super::wire::FragmentHeader;
use super::{
    SendWindow,
    fixture_common::*,
    receive::{Lane, ReceiveWindow},
    wire::{CONTROL_BYTES, Control, WireContext},
};
use crate::stripe_window::Insertion;
use anyhow::{Context, Result, ensure};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use std::collections::VecDeque;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use tokio::time::{Instant, timeout_at};
use tokio::{
    sync::{Notify, mpsc},
    task::JoinSet,
};

#[path = "recovery_v15_async_budget.rs"]
mod budget;
use budget::{ByteBudget, ByteLease};

// Queue capacity plus worker-held and controller-held copies. Excludes
// logical authority payloads, headers, allocator overhead and QUIC/OS memory.
const COPY_LIMIT: usize = (WINDOW + 2) * F;

#[cfg(test)]
const ASYNC: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-striped/1",
    id: 0x1527,
    lanes: 2,
    records: LAST,
};

#[cfg(test)]
const RECOVER: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-repair/1",
    id: 0x1529,
    lanes: 2,
    records: LAST,
};

#[cfg(test)]
const LONG: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-striped-long/1",
    id: 0x1528,
    lanes: 2,
    records: 1200,
};

#[cfg(test)]
const LONG_RECOVER: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-repair-long/1",
    id: 0x152a,
    lanes: 2,
    records: 1200,
};
#[cfg(feature = "wan-v15-fixture")]
const WAN_RECOVER: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-wan/1",
    id: 0x152b,
    lanes: 2,
    records: 1200,
};

fn recoverable(profile: SessionProfile) -> bool {
    matches!(profile.id, 0x1529..=0x152b)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None,
    #[cfg(test)]
    WrongSequence,
    #[cfg(test)]
    Stall,
    FinAt(usize),
    ResetAt(usize),
    #[cfg(test)]
    PartialPayloadAt(usize),
    #[cfg(test)]
    PartialHeaderAt(usize),
}

#[derive(Default)]
struct FaultState {
    injected: AtomicBool,
    retired: AtomicBool,
    boundary_loss: AtomicBool,
    acknowledged: AtomicUsize,
    receipt_changed: Notify,
}

impl FaultState {
    async fn wait_previous_pair(&self, sequence: usize) {
        while self.acknowledged.load(Ordering::Acquire) < sequence - 2 {
            self.receipt_changed.notified().await;
        }
    }

    fn acknowledged(&self, sequence: usize) {
        self.acknowledged.store(sequence, Ordering::Release);
        self.receipt_changed.notify_one();
    }
}

enum Event {
    Fragment(Work),
    BoundaryLoss(Job),
}

struct ReceiveConfig {
    deadline: Instant,
    budget: ByteBudget,
    recover: bool,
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
    retired_at: Option<usize>,
    retired_before: usize,
    repair_bytes: usize,
    repaired: usize,
    primary_refills_after_retirement: usize,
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

#[path = "recovery_v15_async_workers.rs"]
mod worker;
use worker::{abort_workers, join_worker, queue, receive_worker, send_worker};

fn retirement_bytes(
    session: [u8; 16],
    profile: SessionProfile,
    oldest: usize,
) -> Result<[u8; CONTROL_BYTES]> {
    let mut raw = [0; CONTROL_BYTES];
    raw[..8].copy_from_slice(b"IL15RET1");
    raw[8..24].copy_from_slice(&session);
    raw[24..28].copy_from_slice(&profile.id.to_be_bytes());
    raw[28..32].copy_from_slice(&u32::try_from(oldest)?.to_be_bytes());
    raw[32..36].copy_from_slice(&1u32.to_be_bytes());
    raw[36..40].copy_from_slice(&SECONDARY_ID.to_be_bytes());
    Ok(raw)
}

async fn sender(peer: Peer<'_>, fault: Fault, proof: &mut Proof) -> Result<()> {
    let Peer {
        conn,
        local,
        remote,
        deadline,
        profile,
        ..
    } = peer;
    let mut window = SendWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let state = Arc::new(FaultState::default());
    let mut workers = JoinSet::new();
    let budget = ByteBudget::new(COPY_LIMIT);
    let last = profile.records;
    let result = timeout_at(deadline, async {
        peer.check()?;
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, true, profile).await?;
        let mut handshake = Guard { conn, armed: true };
        let (sec, mut reply) = secondary(conn, session, true, profile).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        expect_fin(&mut reply).await?;
        let (jobs, secondary_jobs) = mpsc::channel(WINDOW);
        let mut jobs = Some(jobs);
        workers.spawn(send_worker(
            conn.clone(),
            sec,
            wire,
            secondary_jobs,
            deadline,
            fault,
            Arc::clone(&state),
        ));
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut pending = None;
        let mut next = 1;
        for receipt in 1..=last {
            peer.check()?;
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= last && window.outstanding() < limit {
                let mask = assignment(next, window.secondary_retired());
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    proof.credit.refills_while_outstanding += 1;
                    if window.secondary_retired() {
                        proof.primary_refills_after_retirement += 1;
                    }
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
                        queue(
                            jobs.as_ref().context("Secondary jobs already closed")?,
                            work,
                            oldest(&deadlines, deadline),
                            proof,
                        )
                        .await?;
                    }
                }
                next += 1;
            }
            let expiry = oldest(&deadlines, deadline);
            timeout_at(expiry, async {
                loop {
                    let mut raw = [0; CONTROL_BYTES];
                    rx.read_exact(&mut raw).await?;
                    if raw == retirement_bytes(session, profile, receipt)? {
                        ensure!(
                            recoverable(profile) && !window.secondary_retired(),
                            "Unexpected or repeated asynchronous retirement"
                        );
                        drop(jobs.take().context("Missing secondary job owner")?);
                        join_worker(&mut workers, proof, expiry).await?;
                        ensure!(
                            state.boundary_loss.load(Ordering::Acquire) && budget.live() == 0,
                            "Retirement without local boundary loss or drained copies"
                        );
                        pending = None;
                        window.retire_secondary(Instant::now())?;
                        proof.retired_at = Some(receipt);
                        proof.retired_before = next;
                        tx.write_all(&raw).await?;
                        continue;
                    }
                    match wire.decode_control(&raw)? {
                        Control::Receipt { sequence, epoch } => {
                            ensure!(
                                sequence == receipt && epoch == 1,
                                "Wrong async ordered receipt"
                            );
                            break;
                        }
                        Control::Repair {
                            sequence,
                            epoch,
                            mask,
                        } => {
                            ensure!(
                                window.secondary_retired()
                                    && sequence == receipt
                                    && sequence < proof.retired_before
                                    && epoch == 1
                                    && mask == assignment(sequence, false)
                                    && mask != 0,
                                "Wrong asynchronous selective repair request"
                            );
                            let repair =
                                window.request_repair(sequence, epoch, mask, Instant::now())?;
                            for (index, data) in repair.fragments() {
                                ensure!(
                                    data.len() == extent(index),
                                    "Wrong asynchronous repair extent"
                                );
                                fragment(&mut tx, wire, sequence, index, data).await?;
                                proof.repair_bytes += data.len();
                            }
                            proof.repaired += 1;
                        }
                        _ => anyhow::bail!("Unexpected asynchronous feedback"),
                    }
                }
                Ok::<_, anyhow::Error>(())
            })
            .await
            .context("Async receipt or repair deadline")??;
            peer.check()?;
            window.acknowledge(receipt, 1, Instant::now())?;
            state.acknowledged(receipt);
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
        if let Some(jobs) = jobs.take() {
            drop(jobs);
            join_worker(&mut workers, proof, deadline).await?;
        }
        peer.check()?;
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
    proof.injected = state.injected.load(Ordering::Acquire);
    result
}

async fn receiver(peer: Peer<'_>, proof: &mut Proof) -> Result<()> {
    let Peer {
        conn,
        local,
        remote,
        deadline,
        profile,
        ..
    } = peer;
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let mut workers = JoinSet::new();
    let budget = ByteBudget::new(COPY_LIMIT);
    let last = profile.records;
    let result = timeout_at(deadline, async {
        peer.check()?;
        let (wire, session, mut tx, mut rx) =
            negotiate_profile(conn, local, remote, false, profile).await?;
        let mut handshake = Guard { conn, armed: true };
        let (mut reply, sec) = secondary(conn, session, false, profile).await?;
        let mut guard = Guard { conn, armed: true };
        handshake.armed = false;
        reply.finish()?;
        let (jobs, secondary_jobs) = mpsc::channel(WINDOW);
        let mut jobs = Some(jobs);
        let (events, mut ready) = mpsc::channel(WINDOW);
        workers.spawn(receive_worker(
            conn.clone(),
            sec,
            wire,
            secondary_jobs,
            events,
            ReceiveConfig {
                deadline,
                budget: budget.clone(),
                recover: recoverable(profile),
            },
        ));
        let mut deadlines = VecDeque::with_capacity(WINDOW);
        let mut complete = VecDeque::with_capacity(WINDOW);
        let mut pending = None;
        let mut scratch = vec![0; F];
        let mut next = 1;
        for receipt in 1..=last {
            peer.check()?;
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= last && window.outstanding() < limit {
                let mask = assignment(next, window.secondary_retired());
                if next > INITIAL_LAST && window.outstanding() > 0 {
                    proof.credit.refills_while_outstanding += 1;
                    if window.secondary_retired() {
                        proof.primary_refills_after_retirement += 1;
                    }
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
                        queue(
                            jobs.as_ref().context("Secondary jobs already closed")?,
                            j,
                            oldest(&deadlines, deadline),
                            proof,
                        )
                        .await?;
                    }
                }
                next += 1;
            }
            if receipt > 1 {
                while !window.secondary_retired() && !complete.contains(&receipt) {
                    let expiry = oldest(&deadlines, deadline);
                    let event = timeout_at(expiry, ready.recv())
                        .await
                        .context("Secondary event deadline")?
                        .context("Secondary worker ended early")?;
                    let work = match event {
                        Event::Fragment(work) => work,
                        Event::BoundaryLoss(j) => {
                            ensure!(
                                recoverable(profile)
                                    && j.sequence >= receipt
                                    && j.sequence < next
                                    && !complete.contains(&j.sequence),
                                "Unassigned asynchronous boundary loss"
                            );
                            drop(jobs.take().context("Missing secondary reader owner")?);
                            join_worker(&mut workers, proof, expiry).await?;
                            ensure!(
                                ready.recv().await.is_none() && budget.live() == 0,
                                "Events or copies survived retirement"
                            );
                            pending = None;
                            let request = retirement_bytes(session, profile, receipt)?;
                            timeout_at(expiry, async {
                                tx.write_all(&request).await?;
                                let mut echo = [0; CONTROL_BYTES];
                                rx.read_exact(&mut echo).await?;
                                ensure!(echo == request, "Wrong asynchronous retirement echo");
                                Ok::<_, anyhow::Error>(())
                            })
                            .await??;
                            window.retire_secondary(Instant::now())?;
                            proof.retired_at = Some(receipt);
                            proof.retired_before = next;
                            break;
                        }
                    };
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
                if let Some(index) = complete.iter().position(|&n| n == receipt) {
                    complete.remove(index);
                } else {
                    ensure!(window.secondary_retired(), "Missing secondary completion");
                    if receipt < proof.retired_before {
                        let mask = window.request_repair(receipt, Instant::now())?;
                        ensure!(
                            mask == assignment(receipt, false) && mask != 0,
                            "Wrong asynchronous missing secondary mask"
                        );
                        let index = if mask == 1 { 0 } else { 1 };
                        timeout_at(oldest(&deadlines, deadline), async {
                            send_control(
                                &mut tx,
                                wire,
                                Control::Repair {
                                    sequence: receipt,
                                    epoch: 1,
                                    mask,
                                },
                            )
                            .await?;
                            ensure!(
                                read_piece(&mut rx, wire, receipt, index, &mut scratch, false)
                                    .await?,
                                "Missing asynchronous repair fragment"
                            );
                            ensure!(
                                window.insert(
                                    Lane::Repair,
                                    receipt,
                                    1,
                                    index,
                                    &scratch[..extent(index)],
                                    Instant::now()
                                )? == Insertion::Accepted,
                                "Asynchronous repair replay"
                            );
                            Ok::<_, anyhow::Error>(())
                        })
                        .await??;
                        proof.repair_bytes += extent(index);
                        proof.repaired += 1;
                    }
                }
            }
            peer.check()?;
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
        if let Some(jobs) = jobs.take() {
            drop(jobs);
            join_worker(&mut workers, proof, deadline).await?;
        }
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
        peer.check()?;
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

#[cfg(test)]
#[path = "recovery_v15_async_striped_tests.rs"]
mod tests;
#[cfg(feature = "wan-v15-fixture")]
#[path = "recovery_v15_async_wan.rs"]
pub mod wan;
