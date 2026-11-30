//! Ordered receiver controller; shares bounded authority and worker framing.
use super::*;

pub(super) async fn receiver(
    peer: Peer<'_>,
    action: ReceiverAction,
    proof: &mut Proof,
) -> Result<()> {
    let Peer {
        conn,
        local,
        remote,
        deadline,
        profile,
        ..
    } = peer;
    ensure!(
        action == ReceiverAction::None || profile.id == OBSERVE_STOP.id,
        "Receiver action requires its independent profile"
    );
    if let Some(at) = action.at() {
        ensure!(
            (9..=profile.records - 5).contains(&at) && !at.is_multiple_of(2),
            "Receiver action must occur at an odd scheduled pair"
        );
    }
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let mut workers = JoinSet::new();
    let budget = ByteBudget::new(COPY_LIMIT);
    let action_reached = Arc::new(AtomicBool::new(false));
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
                recover: recoverable(profile) && profile.id != OBSERVE_STOP.id,
                action,
                action_reached: Arc::clone(&action_reached),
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
    proof.receiver_action_reached = action_reached.load(Ordering::Acquire);
    result
}
