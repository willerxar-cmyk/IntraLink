use super::*;

#[tokio::test]
async fn sliding_fin_repairs_exact_gaps_and_continues_primary_only() -> Result<()> {
    let result = laboratory(Fault::SecondaryFin).await?;
    result.sender?;
    result.receiver?;
    assert_eq!(result.sent, result.received);
    assert_eq!(result.sent.receipts, (1..=LAST).collect::<Vec<_>>());
    assert_eq!(
        result.sent.repairs,
        vec![(2, 0b100), (4, 0b110), (5, 0b110)]
    );
    assert_eq!(
        (result.sent.peak_records, result.sent.peak_bytes),
        (4, 4 * LENGTH)
    );
    assert!(
        result.sent.later_completed_first
            && result.sent.retired
            && result.sent.zero_credit
            && result.sent.complete
    );
    assert_eq!(result.sent.primary_only, 1);
    Ok(())
}

#[tokio::test]
async fn sliding_reset_repairs_every_missing_secondary_fragment() -> Result<()> {
    let result = laboratory(Fault::SecondaryReset).await?;
    result.sender?;
    result.receiver?;
    assert_eq!(result.sent, result.received);
    assert_eq!(
        result.sent.repairs,
        vec![(2, 0b110), (3, 0b110), (4, 0b110), (5, 0b110)]
    );
    assert!(result.sent.retired && result.sent.zero_credit && result.sent.complete);
    Ok(())
}

#[tokio::test]
async fn primary_failure_is_terminal_without_secondary_repair() -> Result<()> {
    let result = laboratory(Fault::PrimaryReset).await?;
    assert!(result.sender.is_err() && result.receiver.is_err());
    assert!(result.sent.repairs.is_empty() && result.received.repairs.is_empty());
    assert!(!result.sent.complete && !result.received.complete);
    Ok(())
}

#[tokio::test]
async fn invalid_ordered_receipt_fails_sender_closed() -> Result<()> {
    let result = laboratory(Fault::InvalidReceipt).await?;
    assert!(result.sender.is_err());
    assert!(!result.sent.complete);
    assert!(result.sent.zero_credit || result.sent.receipts == vec![1]);
    Ok(())
}

#[test]
fn sliding_context_is_fresh_and_not_a_negotiated_session() -> Result<()> {
    let first = Binding::fresh()?;
    let second = Binding::fresh()?;
    assert_ne!(first.session, [0; 16]);
    assert_ne!(first.session, second.session);
    assert_ne!(first.hello(0), first.hello(1));
    assert_ne!(first.hello(0), second.hello(0));
    Ok(())
}
