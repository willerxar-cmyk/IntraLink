//! A receiver-controlled STOP_SENDING observation, distinct from local fault injection.
use super::*;

fn confirm_stop(code: Option<iroh::endpoint::VarInt>, state: &FaultState) -> Result<()> {
    ensure!(
        code == Some(STOP_CODE.into()),
        "Missing exact peer STOP_SENDING evidence"
    );
    state.peer_stopped.store(true, Ordering::Release);
    state.retired.store(true, Ordering::Release);
    Ok(())
}

pub(super) async fn observed_send_worker(
    conn: Connection,
    mut stream: SendStream,
    wire: WireContext,
    mut jobs: mpsc::Receiver<Work>,
    deadline: Instant,
    state: Arc<FaultState>,
) -> Result<()> {
    let mut guard = Guard {
        conn: &conn,
        armed: true,
    };
    let stopped = stream.stopped();
    tokio::pin!(stopped);
    // Keep ownership of the queue until the primary controller closes it.
    // Once STOP is observed, drop each pending copy without writing again.
    timeout_at(deadline, async {
        loop {
            let job = if state.peer_stopped.load(Ordering::Acquire) {
                jobs.recv().await
            } else {
                tokio::select! {
                    biased;
                    result = &mut stopped => {
                        confirm_stop(result?, &state)?;
                        continue;
                    }
                    work = jobs.recv() => work,
                }
            };
            let Some(work) = job else { break; };
            if state.peer_stopped.load(Ordering::Acquire) { continue; }
            let j = work.job;
            ensure!(work.data.len() == extent(j.index()), "Wrong observed worker extent");
            timeout_at(j.expiry.min(deadline), async {
                tokio::select! {
                    biased;
                    result = &mut stopped => confirm_stop(result?, &state),
                    result = fragment(&mut stream, wire, j.sequence, j.index(), &work.data) => {
                        match result {
                            Ok(()) => Ok(()),
                            Err(error) => {
                                // A failed write is not evidence by itself.
                                // Accept only the exact independently observed QUIC stop code.
                                if error.downcast_ref::<iroh::endpoint::WriteError>()
                                    .is_some_and(|e| matches!(e, iroh::endpoint::WriteError::Stopped(code) if *code == STOP_CODE.into()))
                                {
                                    confirm_stop((&mut stopped).await?, &state)
                                } else {
                                    Err(error)
                                }
                            }
                        }
                    }
                }
            }).await.context("Observed secondary write deadline")??;
        }
        if !state.peer_stopped.load(Ordering::Acquire) {
            // A retirement request may reach the controller just before STOP
            // reaches this worker. Join must independently observe the code.
            let finish = stream.finish();
            match (&mut stopped).await? {
                Some(code) => confirm_stop(Some(code), &state)?,
                None => finish?,
            }
        }
        Ok::<_, anyhow::Error>(())
    }).await.context("Observed secondary worker deadline")??;
    guard.armed = false;
    Ok(())
}
