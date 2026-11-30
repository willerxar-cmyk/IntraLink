use super::*;

#[tokio::test]
async fn continuous_striped_fin_and_reset_repair_then_refill_without_draining() -> Result<()> {
    for scenario in [Scenario::Fin, Scenario::Reset] {
        let (a, b, sent, received) = exercise(scenario).await?;
        a?;
        b?;
        let expected = if scenario == Scenario::Fin {
            vec![(2, 2), (4, 2)]
        } else {
            vec![(2, 2), (3, 2), (4, 2), (5, 2)]
        };
        assert_eq!(received.out_of_order, scenario == Scenario::Fin);
        for stats in [&sent, &received] {
            assert_eq!(stats.credit.receipts, LAST);
            assert_eq!(
                (stats.credit.peak, stats.credit.peak_bytes),
                (WINDOW, WINDOW * LENGTH)
            );
            assert_eq!(stats.credit.refills_while_outstanding, LAST - INITIAL_LAST);
            assert_eq!(stats.primary_after_retirement, LAST - INITIAL_LAST);
            assert_eq!(stats.repairs, expected);
            assert_eq!(stats.repair_bytes, expected.len() * TAIL);
            assert!(stats.retired && stats.credit.complete);
        }
        println!(
            "CONTINUOUS_STRIPED_PASS scenario={scenario:?} receipts={LAST} peak_records={WINDOW} payload_credit={} refills={} repaired_bytes={} out_of_order={}",
            WINDOW * LENGTH,
            sent.credit.refills_while_outstanding,
            sent.repair_bytes,
            received.out_of_order
        );
    }
    Ok(())
}

#[tokio::test]
async fn continuous_striped_malformed_secondary_retirement_and_receipt_fail_closed() -> Result<()> {
    for scenario in [
        Scenario::PartialHeader,
        Scenario::BadRetirement,
        Scenario::InvalidReceipt,
        Scenario::SilentReceipt,
    ] {
        let (a, b, sent, received) = exercise(scenario).await?;
        assert!(a.is_err() && b.is_err(), "{scenario:?}: {a:?} {b:?}");
        assert!(!sent.credit.complete && !received.credit.complete);
        assert_eq!(sent.credit.receipts, 1);
        assert_eq!(sent.credit.peak, WINDOW);
        if matches!(scenario, Scenario::PartialHeader | Scenario::BadRetirement) {
            assert!(sent.repairs.is_empty() && received.repairs.is_empty());
        }
    }
    Ok(())
}
