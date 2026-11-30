use super::*;

#[tokio::test]
async fn steady_dual_lane_refills_and_late_retirement_at_two_positions() -> Result<()> {
    for plan in [
        Plan {
            at: 0,
            loss: Loss::None,
        },
        Plan {
            at: 8,
            loss: Loss::Fin,
        },
        Plan {
            at: 15,
            loss: Loss::Reset,
        },
    ] {
        let (a, b, sent, received) = exercise(plan).await?;
        a?;
        b?;
        for m in [&sent, &received] {
            assert_eq!(m.stats.credit.receipts, LAST);
            assert_eq!(
                (m.stats.credit.peak, m.stats.credit.peak_bytes),
                (WINDOW, WINDOW * LENGTH)
            );
            assert_eq!(
                m.stats.credit.refills_while_outstanding,
                LAST - INITIAL_LAST
            );
            assert!(m.stats.credit.complete);
            assert!(m.large_secondary > 0 && m.small_secondary > 0);
            if plan.loss == Loss::None {
                assert_eq!(m.dual_records, LAST - 1);
                assert_eq!(m.dual_refills, LAST - INITIAL_LAST);
                assert_eq!(m.primary_refills, 0);
                assert!(!m.stats.retired && m.stats.repairs.is_empty());
            } else {
                let mask = assignment(plan.at, false);
                assert_eq!(m.dual_records, plan.at - 2);
                assert_eq!(m.dual_refills, plan.at - INITIAL_LAST - 1);
                assert_eq!(m.primary_refills, LAST - plan.at);
                assert_eq!(m.stats.repairs, vec![(plan.at, mask)]);
                assert_eq!(m.stats.repair_bytes, if mask == 1 { F } else { TAIL });
                assert!(m.stats.retired);
            }
        }
        println!(
            "STEADY_STRIPED_PASS plan={plan:?} receipts={LAST} dual_records={} dual_refills={} primary_refills={} repaired_bytes={} peak_payload={}",
            sent.dual_records,
            sent.dual_refills,
            sent.primary_refills,
            sent.stats.repair_bytes,
            sent.stats.credit.peak_bytes
        );
    }
    Ok(())
}

#[tokio::test]
async fn steady_late_partial_payload_bad_retirement_and_silent_repair_are_terminal() -> Result<()> {
    for loss in [
        Loss::PartialPayload,
        Loss::BadRetirement,
        Loss::SilentRepair,
    ] {
        let plan = Plan { at: 12, loss };
        let (a, b, sent, received) = exercise(plan).await?;
        assert!(a.is_err() && b.is_err(), "{plan:?}: {a:?} {b:?}");
        assert!(!sent.stats.credit.complete && !received.stats.credit.complete);
        assert!(sent.dual_refills > 0 && received.dual_refills > 0);
        assert!(sent.stats.repairs.is_empty() && received.stats.repairs.is_empty());
    }
    Ok(())
}
