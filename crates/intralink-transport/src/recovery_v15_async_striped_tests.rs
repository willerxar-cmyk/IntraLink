use super::*;

#[tokio::test]
async fn async_striped_workers_reorder_across_records_and_join() -> Result<()> {
    let (a, b, sent, received) = exercise(Fault::None).await?;
    a?;
    b?;
    for p in [&sent, &received] {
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
        let (a, b, sent, received) = exercise(fault).await?;
        assert!(a.is_err() && b.is_err(), "{fault:?}: {a:?} {b:?}");
        assert!(!sent.credit.complete && !received.credit.complete);
        assert!(sent.joined && received.joined);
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
