//! Live replay of independently written bytes after both sessions are admitted.
use super::admission::connect_pair;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Replay {
    Admit,
    Fragment,
    SecondaryFragment,
    Receipt,
    Retirement,
    Repair,
}

fn released(p: &Proof) {
    assert!(!p.credit.complete && p.joined && p.authority_released && p.copies_released);
}

async fn send_initial(p: &mut RawPeer) -> Result<()> {
    p.write_primary(1).await?;
    read_eq(&mut p.rx, control(p.session, 3, 1, 0)).await
}

async fn recv_initial(p: &mut RawPeer) -> Result<()> {
    p.read_primary(1).await?;
    p.receipt(1).await
}

async fn send_secondary_pair(p: &mut RawPeer, later: u32) -> Result<()> {
    write_data(&mut p.secondary_tx, p.session, later, 1).await?;
    write_data(&mut p.secondary_tx, p.session, later - 1, 0).await
}

async fn recv_secondary_pair(p: &mut RawPeer, later: u32) -> Result<()> {
    read_data(&mut p.secondary_rx, p.session, later, 1).await?;
    read_data(&mut p.secondary_rx, p.session, later - 1, 0).await
}

async fn recv_full_window(p: &mut RawPeer) -> Result<()> {
    for seq in 2..=5 {
        p.read_primary(seq).await?;
        if seq % 2 == 1 {
            recv_secondary_pair(p, seq).await?;
        }
    }
    Ok(())
}

async fn replay_data(
    first: &mut RawPeer,
    second: &mut RawPeer,
    first_conn: &Connection,
    second_conn: &Connection,
    attack: Replay,
) -> Result<()> {
    send_initial(first).await?;
    send_initial(second).await?;
    // Save the exact bytes that are actually sent on the first connection.
    // The second connection is at the same sequence and lane, but has a
    // different exporter-bound context. Payload is intentionally identical.
    let admit = control(first.session, 2, 2, 1);
    let mut fragment = header(first.session, 2, 1).to_vec();
    fragment.extend(data(2, 1));
    first.tx.write_all(&admit).await?;
    first.tx.write_all(&fragment).await?;
    for seq in 3..=5 {
        first.write_primary(seq).await?;
    }
    let mut secondary_fragment = header(first.session, 3, 1).to_vec();
    secondary_fragment.extend(data(3, 1));
    first.secondary_tx.write_all(&secondary_fragment).await?;
    write_data(&mut first.secondary_tx, first.session, 2, 0).await?;
    send_secondary_pair(first, 5).await?;
    read_eq(&mut first.rx, control(first.session, 3, 2, 0)).await?;
    if attack == Replay::Admit {
        second.tx.write_all(&admit).await?;
    } else if attack == Replay::SecondaryFragment {
        for seq in 2..=5 {
            second.write_primary(seq).await?;
        }
        second.secondary_tx.write_all(&secondary_fragment).await?;
    } else {
        second
            .tx
            .write_all(&control(second.session, 2, 2, 1))
            .await?;
        second.tx.write_all(&fragment).await?;
    }
    // No receipt or other feedback may emerge for the replayed data.
    let mut b = [0; 1];
    ensure!(
        !matches!(second.rx.read(&mut b).await, Ok(Some(_))),
        "Cross-session data replay produced feedback"
    );
    second_conn.closed().await;
    // The first live connection must still advance after rejection.
    first.write_primary(6).await?;
    read_eq(&mut first.rx, control(first.session, 3, 3, 0)).await?;
    first.tx.reset(19u32.into())?;
    first_conn.closed().await;
    Ok(())
}

async fn replay_receipt(
    first: &mut RawPeer,
    second: &mut RawPeer,
    first_conn: &Connection,
    second_conn: &Connection,
) -> Result<()> {
    recv_initial(first).await?;
    recv_initial(second).await?;
    recv_full_window(first).await?;
    recv_full_window(second).await?;
    let receipt = control(first.session, 3, 2, 0);
    first.tx.write_all(&receipt).await?;
    first.read_primary(6).await?;
    second.tx.write_all(&receipt).await?;
    second_conn.closed().await;
    first.receipt(3).await?;
    first.read_primary(7).await?;
    first.tx.reset(19u32.into())?;
    first_conn.closed().await;
    Ok(())
}

async fn reach_stop_boundary(p: &mut RawPeer) -> Result<()> {
    recv_initial(p).await?;
    let mut next = 2;
    for oldest in 2..=8 {
        while next < oldest + 4 {
            p.read_primary(next).await?;
            if next == 9 {
                p.secondary_rx.stop(RAW_STOP.into())?;
            } else if next < 9 && next % 2 == 1 {
                recv_secondary_pair(p, next).await?;
            }
            next += 1;
        }
        if oldest < 8 {
            p.receipt(oldest).await?;
        }
    }
    ensure!(next == 12, "Independent replay STOP boundary");
    Ok(())
}

async fn recv_primary_only(p: &mut RawPeer, seq: u32) -> Result<()> {
    read_eq(&mut p.rx, control(p.session, 2, seq, 0)).await?;
    read_data(&mut p.rx, p.session, seq, 0).await?;
    read_data(&mut p.rx, p.session, seq, 1).await
}

async fn replay_retirement(
    first: &mut RawPeer,
    second: &mut RawPeer,
    first_conn: &Connection,
    second_conn: &Connection,
    attack: Replay,
) -> Result<()> {
    reach_stop_boundary(first).await?;
    reach_stop_boundary(second).await?;
    let stale = retirement(first.session, 8);
    first.tx.write_all(&stale).await?;
    read_eq(&mut first.rx, stale).await?;
    let stale_repair = control(first.session, 4, 8, 1);
    first.tx.write_all(&stale_repair).await?;
    read_data(&mut first.rx, first.session, 8, 0).await?;
    first.receipt(8).await?;
    recv_primary_only(first, 12).await?;
    // Both sessions are at the same full-credit boundary and have sent
    // STOP. In the repair case, the second is validly retired first.
    // The only mismatched field of the replay is the exporter context.
    if attack == Replay::Repair {
        let own_retirement = retirement(second.session, 8);
        second.tx.write_all(&own_retirement).await?;
        read_eq(&mut second.rx, own_retirement).await?;
        second.tx.write_all(&stale_repair).await?;
    } else {
        second.tx.write_all(&stale).await?;
    }
    second_conn.closed().await;
    first.tx.write_all(&control(first.session, 4, 9, 2)).await?;
    read_data(&mut first.rx, first.session, 9, 1).await?;
    first.receipt(9).await?;
    recv_primary_only(first, 13).await?;
    first.tx.reset(19u32.into())?;
    first_conn.closed().await;
    Ok(())
}

async fn check_replay(attack: Replay) -> Result<()> {
    let deadline = Instant::now() + SESSION;
    let host = crate::bind_for_protocol(
        SecretKey::generate(),
        "127.0.0.1:0".parse()?,
        Some(RAW_ALPN),
    )
    .await?;
    let client =
        crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?;
    let result = async {
        let (first_out, first_in) = connect_pair(&client, &host, deadline).await?;
        let (second_out, second_in) = connect_pair(&client, &host, deadline).await?;
        let mut first_proof = Proof::default();
        let mut second_proof = Proof::default();
        let data = matches!(attack, Replay::Admit | Replay::Fragment | Replay::SecondaryFragment);
        let (actual_first, actual_second, raw_first, raw_second) = if data {
            (&first_in, &second_in, &first_out, &second_out)
        } else {
            (&first_out, &second_out, &first_in, &second_in)
        };
        let (local, remote) = if data {
            (host.id(), client.id())
        } else {
            (client.id(), host.id())
        };
        let peer = |conn| Peer {
            conn,
            local,
            remote,
            deadline,
            profile: OBSERVE_STOP,
            admission: None,
        };
        let raw = async {
            let mut first = negotiate_raw(raw_first, remote, local, data).await?;
            let mut second = negotiate_raw(raw_second, remote, local, data).await?;
            ensure!(
                first.session != second.session,
                "Distinct live connections reused exporter context"
            );
            match attack {
                Replay::Admit | Replay::Fragment | Replay::SecondaryFragment => {
                    replay_data(&mut first, &mut second, raw_first, raw_second, attack).await
                }
                Replay::Receipt => {
                    replay_receipt(&mut first, &mut second, raw_first, raw_second).await
                }
                Replay::Retirement | Replay::Repair => {
                    replay_retirement(&mut first, &mut second, raw_first, raw_second, attack).await
                }
            }
        };
        let (first_result, second_result, raw_result) = if data {
            tokio::join!(
                receiver(peer(actual_first), ReceiverAction::None, &mut first_proof),
                receiver(peer(actual_second), ReceiverAction::None, &mut second_proof),
                timeout_at(deadline + LIFE, raw)
            )
        } else {
            tokio::join!(
                sender(peer(actual_first), Fault::None, &mut first_proof),
                sender(peer(actual_second), Fault::None, &mut second_proof),
                timeout_at(deadline + LIFE, raw)
            )
        };
        raw_result.context("Live admitted replay peer did not finish")??;
        let error = second_result.expect_err("Cross-session replay was accepted");
        let message = format!("{error:#}");
        if attack == Replay::SecondaryFragment {
            // The lane worker owns the decoder and closes the connection
            // on a bad header; the primary controller sees cancellation.
            assert!(
                message.contains("Invalid v15 wire envelope")
                    || message.contains("connection lost")
                    || message.contains("Secondary worker ended early")
                    || message.contains("Lane queue closed"),
                "{attack:?}: {error:#}"
            );
            assert!(second_proof.jobs > 0 && second_proof.credit.peak >= 2);
        } else {
            assert!(message.contains("Invalid v15 wire envelope"), "{attack:?}: {error:#}");
        }
        let first_error = first_result.expect_err("Healthy session missed deliberate reset");
        assert!(
            format!("{first_error:#}").contains("stream reset by peer"),
            "{attack:?}: {first_error:#}"
        );
        released(&first_proof);
        released(&second_proof);
        assert!(second_proof.credit.peak >= 1);
        if attack == Replay::Repair {
            assert_eq!(second_proof.retired_at, Some(8));
            assert!(second_proof.peer_stop_observed);
        } else {
            assert_eq!(second_proof.retired_at, None);
        }
        assert_eq!(second_proof.repaired, 0);
        assert_eq!(second_proof.repair_bytes, 0);
        if matches!(attack, Replay::Retirement | Replay::Repair) {
            assert_eq!(second_proof.credit.receipts, 7);
            assert_eq!(first_proof.credit.receipts, 9);
            assert_eq!(first_proof.retired_at, Some(8));
            assert_eq!(first_proof.repaired, 2);
            assert_eq!(first_proof.repair_bytes, 32785);
            assert!(first_proof.peer_stop_observed);
        } else {
            assert_eq!(second_proof.credit.receipts, 1);
            assert_eq!(first_proof.credit.receipts, 3);
            assert_eq!(first_proof.retired_at, None);
            assert_eq!(first_proof.repaired, 0);
        }
        println!(
            "ASYNC_RAW_ADMITTED_REPLAY_REJECT {attack:?} same_pins=true distinct_contexts=true rejected_receipts={} surviving_receipts={} surviving_repairs={} released=true reason={error:#}",
            second_proof.credit.receipts, first_proof.credit.receipts, first_proof.repaired
        );
        Ok::<_, anyhow::Error>(())
    }.await;
    timeout_at(Instant::now() + LIFE, client.close()).await?;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}

#[tokio::test]
async fn async_striped_independent_rejects_live_admitted_data_replay() -> Result<()> {
    check_replay(Replay::Admit).await?;
    check_replay(Replay::Fragment).await?;
    check_replay(Replay::SecondaryFragment).await
}

#[tokio::test]
async fn async_striped_independent_rejects_live_admitted_feedback_replay() -> Result<()> {
    check_replay(Replay::Receipt).await?;
    check_replay(Replay::Retirement).await?;
    check_replay(Replay::Repair).await
}
