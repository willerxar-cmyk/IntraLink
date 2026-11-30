//! Owned bounded workers for the generated asynchronous QUIC fixture.
use super::*;

pub(super) async fn send_worker(
    conn: Connection,
    mut stream: SendStream,
    wire: WireContext,
    mut jobs: mpsc::Receiver<Work>,
    deadline: Instant,
    fault: Fault,
    state: Arc<FaultState>,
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
        if state.retired.load(Ordering::Acquire) {
            // The controller will close this bounded queue upon the exact
            // retirement request. Never write another secondary fragment.
            continue;
        }
        timeout_at(j.expiry.min(deadline), async {
            ensure!(
                work.data.len() == extent(j.index()),
                "Wrong local secondary extent"
            );
            let boundary_fault = match fault {
                Fault::FinAt(at) | Fault::ResetAt(at) => j.sequence == at,
                #[cfg(test)]
                Fault::PartialPayloadAt(at) | Fault::PartialHeaderAt(at) => j.sequence == at,
                _ => false,
            };
            if boundary_fault {
                state.wait_previous_pair(j.sequence).await;
                state.injected.store(true, Ordering::Release);
                match fault {
                    Fault::FinAt(_) => stream.finish()?,
                    Fault::ResetAt(_) => stream.reset(19u32.into())?,
                    #[cfg(test)]
                    Fault::PartialPayloadAt(_) => {
                        let header = wire.encode_fragment(FragmentHeader {
                            sequence: j.sequence,
                            epoch: 1,
                            index: j.index(),
                            length: work.data.len(),
                        })?;
                        stream.write_all(&header).await?;
                        stream.write_all(&work.data[..1]).await?;
                        stream.finish()?;
                    }
                    #[cfg(test)]
                    Fault::PartialHeaderAt(_) => {
                        let header = wire.encode_fragment(FragmentHeader {
                            sequence: j.sequence,
                            epoch: 1,
                            index: j.index(),
                            length: work.data.len(),
                        })?;
                        stream.write_all(&header[..1]).await?;
                        stream.finish()?;
                    }
                    _ => unreachable!(),
                }
                state.boundary_loss.store(
                    matches!(fault, Fault::FinAt(_) | Fault::ResetAt(_)),
                    Ordering::Release,
                );
                state.retired.store(true, Ordering::Release);
                return Ok(());
            }
            #[cfg(test)]
            if j.sequence == 9 && matches!(fault, Fault::WrongSequence | Fault::Stall) {
                state.injected.store(true, Ordering::Release);
            }
            #[cfg(test)]
            if j.sequence == 9 && fault == Fault::Stall {
                std::future::pending::<()>().await;
            }
            #[cfg(test)]
            let sequence = if j.sequence == 9 && fault == Fault::WrongSequence {
                j.sequence - 1
            } else {
                j.sequence
            };
            #[cfg(not(test))]
            let sequence = j.sequence;
            fragment(&mut stream, wire, sequence, j.index(), &work.data).await
        })
        .await
        .context("Secondary write deadline")??;
    }
    timeout_at(deadline, async {
        if !state.retired.load(Ordering::Acquire) {
            stream.finish()?;
        }
        if !matches!(fault, Fault::ResetAt(_)) || !state.retired.load(Ordering::Acquire) {
            ensure!(
                stream.stopped().await?.is_none(),
                "Secondary FIN acknowledgement"
            );
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    guard.armed = false;
    Ok(())
}

pub(super) async fn receive_worker(
    conn: Connection,
    mut stream: RecvStream,
    wire: WireContext,
    mut jobs: mpsc::Receiver<Job>,
    events: mpsc::Sender<Event>,
    config: ReceiveConfig,
) -> Result<()> {
    let ReceiveConfig {
        deadline,
        budget,
        recover,
        action,
        action_reached,
    } = config;
    let mut retired = false;
    let mut guard = Guard {
        conn: &conn,
        armed: true,
    };
    while let Some(job) = timeout_at(deadline, jobs.recv())
        .await
        .context("Secondary receive job deadline")?
    {
        if retired {
            continue;
        }
        timeout_at(job.expiry.min(deadline), async {
            if action.at() == Some(job.sequence) {
                // At a record boundary, before consuming even the first header byte.
                match action {
                    ReceiverAction::StopAt(_) => stream.stop(STOP_CODE.into())?,
                    #[cfg(test)]
                    ReceiverAction::WrongStopAt(_) => stream.stop(0u32.into())?,
                    #[cfg(test)]
                    ReceiverAction::FalseRetirementAt(_) => {}
                    ReceiverAction::None => unreachable!(),
                }
                action_reached.store(true, Ordering::Release);
                retired = true;
                events
                    .send(Event::BoundaryLoss(job))
                    .await
                    .context("Secondary event owner stopped")?;
                return Ok::<_, anyhow::Error>(());
            }
            let mut work = Work::zeroed(job, &budget)?;
            let present = read_piece(
                &mut stream,
                wire,
                job.sequence,
                job.index(),
                &mut work.data,
                recover,
            )
            .await?;
            let event = if present {
                Event::Fragment(work)
            } else {
                drop(work);
                retired = true;
                Event::BoundaryLoss(job)
            };
            events
                .send(event)
                .await
                .context("Secondary event owner stopped")?;
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Secondary receive/event deadline")??;
    }
    if !retired {
        timeout_at(deadline, expect_fin(&mut stream)).await??;
    }
    guard.armed = false;
    Ok(())
}

pub(super) async fn join_worker(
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
pub(super) async fn abort_workers(
    workers: &mut JoinSet<Result<()>>,
    proof: &mut Proof,
) -> Result<()> {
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

pub(super) async fn queue<T>(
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
