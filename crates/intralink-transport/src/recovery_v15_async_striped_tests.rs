use super::*;
use iroh::{EndpointAddr, SecretKey};

async fn exercise(
    fault: Fault,
    profile: SessionProfile,
) -> Result<(Result<()>, Result<()>, Proof, Proof)> {
    exercise_receiver(fault, profile, ReceiverAction::None).await
}

async fn exercise_receiver(
    fault: Fault,
    profile: SessionProfile,
    action: ReceiverAction,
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
                    Peer {
                        conn: &out,
                        local: client.id(),
                        remote: host.id(),
                        deadline,
                        profile,
                        admission: None,
                    },
                    fault,
                    &mut sent
                ),
                receiver(
                    Peer {
                        conn: &inc,
                        local: host.id(),
                        remote: client.id(),
                        deadline,
                        profile,
                        admission: None,
                    },
                    action,
                    &mut received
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

#[tokio::test]
async fn async_striped_workers_reorder_across_records_and_join() -> Result<()> {
    let (a, b, sent, received) = exercise(Fault::None, ASYNC).await?;
    a?;
    b?;
    for p in [&sent, &received] {
        assert!(p.copies_released && (F..=COPY_LIMIT).contains(&p.copy_peak));
        assert_eq!(p.credit.receipts, LAST);
        assert_eq!(
            (p.credit.peak, p.credit.peak_bytes),
            (WINDOW, WINDOW * LENGTH)
        );
        assert_eq!(p.credit.refills_while_outstanding, LAST - INITIAL_LAST);
        assert_eq!(p.jobs, LAST - 1);
        assert!(p.credit.complete && p.joined && p.authority_released);
        assert!(!p.injected);
        assert!((1..=WINDOW).contains(&p.queue_peak));
    }
    assert_eq!(received.reordered, 11);
    println!(
        "ASYNC_STRIPED_PASS records={LAST} refills={} reordered={} jobs={} sender_queue_peak={} receiver_queue_peak={} joined=true",
        sent.credit.refills_while_outstanding,
        received.reordered,
        sent.jobs,
        sent.queue_peak,
        received.queue_peak
    );
    Ok(())
}

#[tokio::test]
async fn async_striped_worker_failure_and_silence_join_without_success() -> Result<()> {
    for fault in [Fault::WrongSequence, Fault::Stall] {
        let (a, b, sent, received) = exercise(fault, ASYNC).await?;
        assert!(a.is_err() && b.is_err(), "{fault:?}: {a:?} {b:?}");
        assert!(!sent.credit.complete && !received.credit.complete);
        assert!(sent.joined && received.joined);
        assert!(sent.copies_released && received.copies_released);
        assert!((F..=COPY_LIMIT).contains(&sent.copy_peak));
        assert!((F..=COPY_LIMIT).contains(&received.copy_peak));
        assert!(sent.injected, "Requested secondary fault was not injected");
        assert!(
            sent.authority_released && received.authority_released,
            "Authority not released"
        );
        assert!(sent.credit.receipts >= 5 && sent.credit.receipts < 9);
        assert!(received.credit.receipts >= 5 && received.credit.receipts < 9);
        println!(
            "ASYNC_STRIPED_TERMINAL fault={fault:?} sent_receipts={} received_receipts={} joined=true injected=true authority_released=true",
            sent.credit.receipts, received.credit.receipts
        );
    }
    Ok(())
}

#[test]
fn copied_payload_budget_is_checked_before_allocation_and_released_by_drop() -> Result<()> {
    let budget = ByteBudget::new(F + TAIL);
    let first = budget.reserve(F)?;
    let second = budget.reserve(TAIL)?;
    assert_eq!(budget.live(), F + TAIL);
    assert!(budget.reserve(1).is_err());
    assert!(budget.reserve(0).is_err());
    assert!(budget.reserve(usize::MAX).is_err());
    assert_eq!(budget.live(), F + TAIL);
    drop(first);
    assert_eq!(budget.live(), TAIL);
    drop(second);
    assert_eq!(budget.live(), 0);
    assert_eq!(budget.peak(), F + TAIL);
    Ok(())
}

#[tokio::test]
async fn async_striped_1200_records_bound_live_copies_and_keep_credit() -> Result<()> {
    let started = Instant::now();
    let (a, b, sent, received) = exercise(Fault::None, LONG).await?;
    a?;
    b?;
    for p in [&sent, &received] {
        assert_eq!(p.credit.receipts, LONG.records);
        assert_eq!(
            (p.credit.peak, p.credit.peak_bytes),
            (WINDOW, WINDOW * LENGTH)
        );
        assert_eq!(
            p.credit.refills_while_outstanding,
            LONG.records - INITIAL_LAST
        );
        assert_eq!(p.jobs, LONG.records - 1);
        assert!(p.joined && p.credit.complete && p.authority_released && p.copies_released);
        assert!((F..=COPY_LIMIT).contains(&p.copy_peak));
    }
    assert_eq!(received.reordered, (LONG.records - 2) / 2);
    println!(
        "ASYNC_STRIPED_LONG records={} refills={} reordered={} sender_copy_peak={} receiver_copy_peak={} copy_limit={} receiver_scratch={} logical_credit={} copies_released=true elapsed_ms={}",
        LONG.records,
        sent.credit.refills_while_outstanding,
        received.reordered,
        sent.copy_peak,
        received.copy_peak,
        COPY_LIMIT,
        F,
        WINDOW * LENGTH,
        started.elapsed().as_millis()
    );
    Ok(())
}

#[tokio::test]
async fn async_striped_boundary_fin_and_reset_repair_without_draining() -> Result<()> {
    for fault in [Fault::FinAt(9), Fault::ResetAt(15)] {
        let (a, b, sent, received) = exercise(fault, RECOVER).await?;
        a?;
        b?;
        let expected = if fault == Fault::FinAt(9) { 8 } else { 14 };
        assert!(sent.injected);
        for p in [&sent, &received] {
            assert_eq!(p.retired_at, Some(expected));
            assert_eq!(p.retired_before, expected + WINDOW);
            assert_eq!(p.repaired, WINDOW);
            assert_eq!(
                (p.credit.peak, p.credit.peak_bytes),
                (WINDOW, WINDOW * LENGTH)
            );
            assert!(p.jobs <= p.retired_before - 2);

            assert_eq!(p.repair_bytes, 2 * LENGTH);
            assert_eq!(p.credit.receipts, LAST);
            assert_eq!(p.credit.refills_while_outstanding, LAST - INITIAL_LAST);
            assert!(p.primary_refills_after_retirement > 0);
            assert!(p.joined && p.credit.complete && p.authority_released && p.copies_released);
            assert!((F..=COPY_LIMIT).contains(&p.copy_peak));
        }
        assert_eq!(sent.jobs, received.jobs);
        assert!(received.reordered > 0);
        assert_eq!(
            sent.primary_refills_after_retirement,
            received.primary_refills_after_retirement
        );
        println!(
            "ASYNC_RECOVERY fault={fault:?} retired_at={expected} repaired={} repair_bytes={} post_retire_refills={} receipts={} joined=true",
            sent.repaired,
            sent.repair_bytes,
            sent.primary_refills_after_retirement,
            sent.credit.receipts
        );
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_partial_payload_stays_terminal() -> Result<()> {
    let (a, b, sent, received) = exercise(Fault::PartialPayloadAt(9), RECOVER).await?;
    assert!(a.is_err() && b.is_err());
    assert!(sent.injected);
    for p in [&sent, &received] {
        assert!(p.joined && p.authority_released && p.copies_released);
        assert!(p.retired_at.is_none());
        assert_eq!(p.repaired, 0);
        assert!(!p.credit.complete);
        assert_eq!(p.credit.receipts, 7);
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_long_boundary_recovery_preserves_full_credit_and_exact_receipts()
-> Result<()> {
    for (fault, at) in [
        (Fault::FinAt(101), 101),
        (Fault::ResetAt(601), 601),
        (Fault::FinAt(1195), 1195),
    ] {
        let start = Instant::now();
        let (a, b, sent, received) = exercise(fault, LONG_RECOVER).await?;
        a?;
        b?;
        let retired = at - 1;
        for proof in [&sent, &received] {
            assert_eq!(proof.retired_at, Some(retired));
            assert_eq!(proof.retired_before, retired + WINDOW);
            assert_eq!(proof.repaired, WINDOW);
            assert_eq!(proof.repair_bytes, 2 * LENGTH);
            assert_eq!(proof.credit.receipts, LONG_RECOVER.records);
            assert_eq!(
                proof.credit.refills_while_outstanding,
                LONG_RECOVER.records - INITIAL_LAST
            );
            assert_eq!(
                proof.primary_refills_after_retirement,
                LONG_RECOVER.records - (retired + WINDOW) + 1
            );
            assert_eq!(
                (proof.credit.peak, proof.credit.peak_bytes),
                (WINDOW, WINDOW * LENGTH)
            );
            assert!(
                proof.joined
                    && proof.credit.complete
                    && proof.authority_released
                    && proof.copies_released
            );
            assert!((F..=COPY_LIMIT).contains(&proof.copy_peak));
        }
        assert!(sent.injected && received.reordered > 0);
        assert_eq!(sent.jobs, received.jobs);
        println!(
            "ASYNC_LONG_RECOVERY fault={fault:?} records={} retired_at={retired} repair_bytes={} post_retire_refills={} sender_copy_peak={} receiver_copy_peak={} elapsed_ms={}",
            sent.credit.receipts,
            sent.repair_bytes,
            sent.primary_refills_after_retirement,
            sent.copy_peak,
            received.copy_peak,
            start.elapsed().as_millis()
        );
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_long_partial_header_and_payload_remain_terminal() -> Result<()> {
    for fault in [Fault::PartialHeaderAt(101), Fault::PartialPayloadAt(101)] {
        let (a, b, sent, received) = exercise(fault, LONG_RECOVER).await?;
        assert!(a.is_err() && b.is_err(), "{fault:?}");
        assert!(sent.injected);
        for p in [&sent, &received] {
            assert!(p.joined && p.authority_released && p.copies_released);
            assert!(!p.credit.complete && p.retired_at.is_none());
            assert_eq!(p.repaired, 0);
            assert_eq!(p.credit.receipts, 99);
        }
        println!("ASYNC_LONG_TERMINAL fault={fault:?} receipts=99 joined=true released=true");
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_receiver_stop_is_independently_observed_over_quic() -> Result<()> {
    for at in [101, 601, 1195] {
        let start = Instant::now();
        let (a, b, sent, received) =
            exercise_receiver(Fault::None, OBSERVE_STOP, ReceiverAction::StopAt(at)).await?;
        a?;
        b?;
        assert!(sent.peer_stop_observed && received.receiver_action_reached);
        assert!(!sent.injected && !received.injected);
        for p in [&sent, &received] {
            assert!(p.credit.complete && p.joined && p.copies_released && p.authority_released);
            assert_eq!(p.credit.receipts, OBSERVE_STOP.records);
            assert_eq!(
                p.credit.refills_while_outstanding,
                OBSERVE_STOP.records - INITIAL_LAST
            );
            assert_eq!(
                (p.credit.peak, p.credit.peak_bytes),
                (WINDOW, WINDOW * LENGTH)
            );
            assert_eq!(p.retired_at, Some(at - 1));
            assert_eq!(p.retired_before, at - 1 + WINDOW);
            assert_eq!((p.repaired, p.repair_bytes), (WINDOW, 2 * LENGTH));
            assert!((F..=COPY_LIMIT).contains(&p.copy_peak));
        }
        println!(
            "ASYNC_OBSERVED_STOP at={at} receipts={} repair_bytes={} post_retire_refills={} elapsed_ms={}",
            sent.credit.receipts,
            sent.repair_bytes,
            sent.primary_refills_after_retirement,
            start.elapsed().as_millis()
        );
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_receiver_false_retirement_and_wrong_stop_are_terminal() -> Result<()> {
    for action in [
        ReceiverAction::FalseRetirementAt(101),
        ReceiverAction::WrongStopAt(101),
    ] {
        let (a, b, sent, received) = exercise_receiver(Fault::None, OBSERVE_STOP, action).await?;
        assert!(a.is_err() && b.is_err(), "{action:?}");
        assert!(received.receiver_action_reached);
        for p in [&sent, &received] {
            assert!(!p.credit.complete && p.joined && p.copies_released && p.authority_released);
            assert!(p.retired_at.is_none());
            assert_eq!(p.repaired, 0);
            assert!(!p.peer_stop_observed);
        }
        println!(
            "ASYNC_OBSERVED_REJECT action={action:?} sent_receipts={} received_receipts={} joined=true",
            sent.credit.receipts, received.credit.receipts
        );
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_observed_profile_clean_does_not_invent_retirement() -> Result<()> {
    let (a, b, sent, received) =
        exercise_receiver(Fault::None, OBSERVE_STOP, ReceiverAction::None).await?;
    a?;
    b?;
    for p in [&sent, &received] {
        assert!(p.credit.complete && p.joined && p.copies_released && p.authority_released);
        assert_eq!(p.credit.receipts, OBSERVE_STOP.records);
        assert!(!p.peer_stop_observed && !p.receiver_action_reached);
        assert_eq!(p.retired_at, None);
        assert_eq!(p.repaired, 0);
    }
    Ok(())
}
