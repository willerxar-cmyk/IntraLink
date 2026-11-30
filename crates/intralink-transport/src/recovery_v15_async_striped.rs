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

// New profile: sender must observe the receiver's actual QUIC STOP_SENDING,
// never a local scripted sender fault or an application request alone.
const OBSERVE_STOP: SessionProfile = SessionProfile {
    alpn: b"intralink/test/recovery-v15-async-observed-stop/1",
    id: 0x152c,
    lanes: 2,
    records: 1200,
};
const STOP_CODE: u32 = 0x1530;

fn recoverable(profile: SessionProfile) -> bool {
    matches!(profile.id, 0x1529..=0x152c)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ReceiverAction {
    #[default]
    None,
    StopAt(usize),
    #[cfg(test)]
    FalseRetirementAt(usize),
    #[cfg(test)]
    WrongStopAt(usize),
}
impl ReceiverAction {
    fn at(self) -> Option<usize> {
        match self {
            Self::None => None,
            Self::StopAt(at) => Some(at),
            #[cfg(test)]
            Self::FalseRetirementAt(at) | Self::WrongStopAt(at) => Some(at),
        }
    }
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
    peer_stopped: AtomicBool,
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
    action: ReceiverAction,
    action_reached: Arc<AtomicBool>,
}

#[derive(Default, Debug)]
struct Proof {
    credit: Evidence,
    jobs: usize,
    reordered: usize,
    queue_peak: usize,
    joined: bool,
    injected: bool,
    peer_stop_observed: bool,
    receiver_action_reached: bool,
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
#[path = "recovery_v15_observed_stop.rs"]
mod observed_stop;
use observed_stop::observed_send_worker;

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
        if profile.id == OBSERVE_STOP.id {
            ensure!(
                fault == Fault::None,
                "Observed-stop sender cannot inject a loss"
            );
            workers.spawn(observed_send_worker(
                conn.clone(),
                sec,
                wire,
                secondary_jobs,
                deadline,
                Arc::clone(&state),
            ));
        } else {
            workers.spawn(send_worker(
                conn.clone(),
                sec,
                wire,
                secondary_jobs,
                deadline,
                fault,
                Arc::clone(&state),
            ));
        }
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
                        if profile.id == OBSERVE_STOP.id {
                            // This profile only permits retirement at the oldest
                            // member of a complete scheduled pair, with a full
                            // outstanding window. STOP alone does not grant a
                            // new assignment or authorize early retirement.
                            ensure!(
                                (8..=last - 6).contains(&receipt)
                                    && receipt.is_multiple_of(2)
                                    && next == receipt + WINDOW
                                    && window.outstanding() == WINDOW,
                                "Observed retirement outside admitted pair boundary"
                            );
                        }
                        drop(jobs.take().context("Missing secondary job owner")?);
                        join_worker(&mut workers, proof, expiry).await?;
                        ensure!(
                            (if profile.id == OBSERVE_STOP.id {
                                state.peer_stopped.load(Ordering::Acquire)
                            } else {
                                state.boundary_loss.load(Ordering::Acquire)
                            }) && budget.live() == 0,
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
        ensure!(
            profile.id != OBSERVE_STOP.id
                || state.peer_stopped.load(Ordering::Acquire) == window.secondary_retired(),
            "Observed secondary stop without matching retirement"
        );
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
    proof.peer_stop_observed = state.peer_stopped.load(Ordering::Acquire);
    result
}

#[path = "recovery_v15_async_receiver.rs"]
mod receiver_controller;
use receiver_controller::receiver;

#[cfg(test)]
#[path = "recovery_v15_async_striped_tests.rs"]
mod tests;
#[cfg(feature = "wan-v15-fixture")]
#[path = "recovery_v15_async_wan.rs"]
pub mod wan;

#[cfg(test)]
#[path = "recovery_v15_observed_adversary.rs"]
mod adversary;
