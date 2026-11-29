//! Opt-in repair protocol inside the generated-record stripe fixture.
//! One authenticated control lane, one logical credit, one bounded repair.
use super::*;

const SECONDARY_BUDGET: Duration = Duration::from_millis(750);
const ACK: u8 = 0;
const REPAIR: u8 = 1;

// The control stream explicitly announces retirement. It is one-way:
// once the secondary is retired, no subsequent record can reactivate it.
fn header(sequence: u32, total: usize, secondary: bool) -> [u8; 9] {
    let mut out = [0; 9];
    out[..8].copy_from_slice(&record_header(sequence, total));
    out[8] = u8::from(secondary);
    out
}

async fn read_header(
    rx: &mut RecvStream,
    sequence: u32,
    total: usize,
    available: bool,
) -> Result<bool> {
    let mut raw = [0; 9];
    rx.read_exact(&mut raw).await?;
    ensure!(raw[8] <= 1, "Invalid repair lane state");
    let active = raw[8] == 1;
    ensure!(
        raw == header(sequence, total, active),
        "Invalid repair record"
    );
    ensure!(
        !active || available,
        "Retired stripe lane cannot reactivate"
    );
    Ok(active)
}

fn response(sequence: u32, kind: u8) -> [u8; 5] {
    let mut out = [0; 5];
    out[..4].copy_from_slice(&sequence.to_be_bytes());
    out[4] = kind;
    out
}

async fn read_response(rx: &mut RecvStream, sequence: u32) -> Result<u8> {
    let mut raw = [0; 5];
    rx.read_exact(&mut raw).await?;
    ensure!(
        raw[4] <= REPAIR && raw == response(sequence, raw[4]),
        "Invalid repair receipt"
    );
    Ok(raw[4])
}

pub(super) struct Lanes<T> {
    pub control_tx: SendStream,
    pub control_rx: RecvStream,
    pub primary: T,
    pub secondary: Option<T>,
    #[cfg(test)]
    pub primary_connection: Connection,
    pub secondary_connection: Connection,
}
impl<T> Lanes<T> {
    fn retire(&mut self) {
        if self.secondary.take().is_some() {
            self.secondary_connection
                .close(0u32.into(), b"fixture secondary retired");
        }
    }
}

#[derive(Default)]
pub(super) struct Recovery {
    pub repaired_records: usize,
    pub primary_only_records: usize,
    pub repaired_bytes: u64,
}
impl Recovery {
    fn repaired(&mut self, bytes: usize) {
        self.repaired_records += 1;
        self.repaired_bytes += bytes as u64;
    }
}

// Transport failure or deadline can request repair. A fully received malformed
// header is a protocol violation, not an excuse to silently replace data.
async fn read_secondary(
    rx: &mut RecvStream,
    sequence: u32,
    total: usize,
    destination: &mut [u8],
) -> Result<bool> {
    let result = timeout(SECONDARY_BUDGET, async {
        let mut raw = [0; 13];
        if rx.read_exact(&mut raw).await.is_err() {
            return Ok(false);
        }
        ensure!(
            raw == piece_header(sequence, total, 1, destination.len()),
            "Invalid secondary stripe sequence, lane or extent"
        );
        Ok(rx.read_exact(destination).await.is_ok())
    })
    .await;
    match result {
        Ok(result) => result,
        Err(_) => Ok(false),
    }
}

pub(super) async fn send(
    mut lanes: Lanes<SendStream>,
    config: Config,
    fault: Fault,
    acknowledged: &AtomicUsize,
) -> Result<Recovery> {
    let mut stats = Recovery::default();
    let mut payload = vec![0; config.bytes];
    for sequence in 1..=u32::from(config.records) {
        for (i, value) in payload.iter_mut().enumerate() {
            *value = byte(sequence, i);
        }
        let (left, right) = payload.split_at(config.split());
        let active = lanes.secondary.is_some();
        let current_fault = if sequence == 1 { fault } else { Fault::None };
        timeout(IO, async {
            lanes
                .control_tx
                .write_all(&header(sequence, config.bytes, active))
                .await?;
            // Explicit generated-only fault mode: close the actual secondary
            // connection partway through a live session, not a fake read.
            if active
                && config.mode == Mode::RepairCutover
                && sequence == (u32::from(config.records) / 2).max(1)
            {
                lanes.retire();
            }
            #[cfg(test)]
            if active
                && sequence == 1
                && matches!(fault, Fault::PrimaryDuringRepair | Fault::RepeatedRepair)
            {
                lanes.retire();
            }
            if let Some(secondary) = lanes.secondary.as_mut() {
                let (primary, secondary) = tokio::join!(
                    write_piece(
                        &mut lanes.primary,
                        sequence,
                        config.bytes,
                        0,
                        left,
                        Fault::None
                    ),
                    timeout(SECONDARY_BUDGET, async {
                        #[cfg(test)]
                        if current_fault == Fault::Delayed {
                            tokio::time::sleep(SECONDARY_BUDGET * 2).await;
                        }
                        write_piece(secondary, sequence, config.bytes, 1, right, current_fault)
                            .await
                    }),
                );
                primary?;
                if !matches!(secondary, Ok(Ok(()))) {
                    // A partial write must never be reused on the next record.
                    lanes.retire();
                }
            } else {
                write_piece(
                    &mut lanes.primary,
                    sequence,
                    config.bytes,
                    0,
                    left,
                    Fault::None,
                )
                .await?;
                if !active {
                    write_piece(
                        &mut lanes.primary,
                        sequence,
                        config.bytes,
                        1,
                        right,
                        Fault::None,
                    )
                    .await?;
                    stats.primary_only_records += 1;
                }
            }

            let reply = read_response(&mut lanes.control_rx, sequence).await?;
            if reply == REPAIR {
                ensure!(active, "Repair requested after secondary retirement");
                lanes.retire();
                #[cfg(test)]
                if current_fault == Fault::PrimaryDuringRepair {
                    lanes
                        .primary_connection
                        .close(9u32.into(), b"fixture primary lost during repair");
                }
                // Only the missing half is retransmitted. The original
                // primary half and logical credit remain owned by this record.
                write_piece(
                    &mut lanes.primary,
                    sequence,
                    config.bytes,
                    1,
                    right,
                    Fault::None,
                )
                .await?;
                ensure!(
                    read_response(&mut lanes.control_rx, sequence).await? == ACK,
                    "Repeated repair request"
                );
                stats.repaired(right.len());
            }
            acknowledged.fetch_add(1, Ordering::Release);
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Repair sender record/receipt deadline")??;
    }
    timeout(IO, async {
        lanes.primary.finish()?;
        if let Some(secondary) = lanes.secondary.as_mut() {
            secondary.finish()?;
        }
        let end = u32::from(config.records) + 1;
        lanes
            .control_tx
            .write_all(&header(end, 0, lanes.secondary.is_some()))
            .await?;
        ensure!(
            read_response(&mut lanes.control_rx, end).await? == ACK,
            "Invalid repair End ACK"
        );
        lanes.control_rx.read_to_end(0).await?;
        lanes.control_tx.finish()?;
        ensure!(
            lanes.control_tx.stopped().await?.is_none(),
            "Repair control stream reset"
        );
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Repair sender End deadline")??;
    Ok(stats)
}

pub(super) async fn receive(
    mut lanes: Lanes<RecvStream>,
    config: Config,
    #[cfg(test)] fault: Fault,
    published: &AtomicUsize,
) -> Result<Recovery> {
    let mut stats = Recovery::default();
    let mut payload = vec![0; config.bytes];
    for sequence in 1..=u32::from(config.records) {
        timeout(IO, async {
            let active = read_header(
                &mut lanes.control_rx,
                sequence,
                config.bytes,
                lanes.secondary.is_some(),
            )
            .await?;
            let (left, right) = payload.split_at_mut(config.split());
            if active {
                let secondary = lanes
                    .secondary
                    .as_mut()
                    .context("Missing active stripe lane")?;
                let ((), complete) = tokio::try_join!(
                    read_piece(&mut lanes.primary, sequence, config.bytes, 0, left),
                    read_secondary(secondary, sequence, config.bytes, right)
                )?;
                if !complete {
                    lanes.retire();
                    lanes
                        .control_tx
                        .write_all(&response(sequence, REPAIR))
                        .await?;
                    #[cfg(test)]
                    if sequence == 1 && fault == Fault::RepeatedRepair {
                        lanes
                            .control_tx
                            .write_all(&response(sequence, REPAIR))
                            .await?;
                        lanes.primary_connection.closed().await;
                        anyhow::bail!("Repeated repair fixture unexpectedly remained active");
                    }
                    // Overwrite the entire missing range, including any
                    // partially received bytes, from the authenticated primary.
                    read_piece(&mut lanes.primary, sequence, config.bytes, 1, right).await?;
                    stats.repaired(right.len());
                }
            } else {
                lanes.retire();
                read_piece(&mut lanes.primary, sequence, config.bytes, 0, left).await?;
                read_piece(&mut lanes.primary, sequence, config.bytes, 1, right).await?;
                stats.primary_only_records += 1;
            }
            ensure!(
                payload
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == byte(sequence, i)),
                "Reconstructed repair bytes differ"
            );
            published.fetch_add(1, Ordering::Release);
            #[cfg(test)]
            if sequence == 1 && fault == Fault::LostAck {
                lanes
                    .primary_connection
                    .close(9u32.into(), b"fixture primary lost before ACK");
            }
            lanes.control_tx.write_all(&response(sequence, ACK)).await?;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Repair receiver record/reassembly deadline")??;
    }
    timeout(IO, async {
        let end = u32::from(config.records) + 1;
        let active = read_header(&mut lanes.control_rx, end, 0, lanes.secondary.is_some()).await?;
        if !active {
            lanes.retire();
        }
        lanes.primary.read_to_end(0).await?;
        if let Some(secondary) = lanes.secondary.as_mut() {
            secondary.read_to_end(0).await?;
        }
        lanes.control_tx.write_all(&response(end, ACK)).await?;
        lanes.control_tx.finish()?;
        lanes.control_rx.read_to_end(0).await?;
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Repair receiver End deadline")??;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn striped_fixture_real_secondary_cutover_recovers_exact_records() -> Result<()> {
        let config = Config::new(Mode::RepairCutover, 8, 8193)?;
        let (sent, received) = run_loopback(config).await?;
        for summary in [sent, received] {
            assert_eq!(summary.records, 8);
            assert_eq!(summary.repaired_records, 1);
            assert_eq!(summary.repaired_bytes, 4096);
            assert_eq!(summary.primary_only_records, 4);
        }
        Ok(())
    }

    #[tokio::test]
    async fn striped_fixture_truncated_and_delayed_secondary_are_repaired_once() -> Result<()> {
        let config = Config::new(Mode::Repair, 4, 8193)?;
        for fault in [Fault::Truncated, Fault::Delayed] {
            let published = AtomicUsize::new(0);
            let acknowledged = AtomicUsize::new(0);
            let (sent, received) = loopback(config, fault, &published, &acknowledged).await?;
            assert_eq!(published.load(Ordering::Acquire), 4);
            assert_eq!(acknowledged.load(Ordering::Acquire), 4);
            for summary in [sent, received] {
                assert_eq!(summary.repaired_records, 1);
                assert_eq!(summary.repaired_bytes, 4096);
                assert_eq!(summary.primary_only_records, 3);
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn striped_fixture_repair_never_hides_protocol_or_content_violation() -> Result<()> {
        let config = Config::new(Mode::Repair, 3, 8193)?;
        for fault in [
            Fault::WrongGroup,
            Fault::WrongPeer,
            Fault::WrongRecord,
            Fault::Corrupt,
        ] {
            let published = AtomicUsize::new(0);
            let acknowledged = AtomicUsize::new(0);
            assert!(
                loopback(config, fault, &published, &acknowledged)
                    .await
                    .is_err()
            );
            assert_eq!(published.load(Ordering::Acquire), 0);
            assert_eq!(acknowledged.load(Ordering::Acquire), 0);
        }
        Ok(())
    }

    #[tokio::test]
    async fn striped_fixture_repair_primary_failure_and_repeated_receipt_are_terminal() -> Result<()>
    {
        let config = Config::new(Mode::Repair, 4, 8193)?;
        for fault in [
            Fault::PrimaryDuringRepair,
            Fault::RepeatedRepair,
            Fault::LostAck,
        ] {
            let published = AtomicUsize::new(0);
            let acknowledged = AtomicUsize::new(0);
            assert!(
                loopback(config, fault, &published, &acknowledged)
                    .await
                    .is_err()
            );
            assert_eq!(acknowledged.load(Ordering::Acquire), 0);
            assert_eq!(
                published.load(Ordering::Acquire),
                usize::from(fault == Fault::LostAck)
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn striped_fixture_repair_normal_session_has_no_extra_bytes() -> Result<()> {
        let (sent, received) = run_loopback(Config::new(Mode::Repair, 12, 192 * 1024 + 1)?).await?;
        for summary in [sent, received] {
            assert_eq!(summary.repaired_records, 0);
            assert_eq!(summary.repaired_bytes, 0);
            assert_eq!(summary.primary_only_records, 0);
        }
        Ok(())
    }
}
