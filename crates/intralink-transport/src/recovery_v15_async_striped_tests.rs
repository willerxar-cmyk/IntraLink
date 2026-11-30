use super::*;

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
