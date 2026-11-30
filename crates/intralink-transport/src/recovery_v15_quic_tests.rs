use super::*;

#[tokio::test]
async fn authenticated_generated_completion() -> Result<()> {
    let result = laboratory(Fault::None).await?;
    result.sender?;
    result.receiver?;
    assert_eq!(result.sent, result.received);
    assert_eq!(result.sent.records, RECORDS);
    assert!(result.sent.complete);
    assert!(!result.sent.retired);
    assert_eq!(result.sent.repaired_bytes, 0);
    assert_eq!(result.sent.primary_only, 0);
    Ok(())
}

#[tokio::test]
async fn actual_secondary_fin_repairs_only_missing_tail() -> Result<()> {
    let result = laboratory(Fault::SecondaryFin).await?;
    result.sender?;
    result.receiver?;
    assert_eq!(result.sent, result.received);
    assert_eq!(result.sent.records, RECORDS);
    assert_eq!(result.sent.repair_mask, 0b100);
    assert_eq!(result.sent.repaired_bytes, 17);
    assert_eq!(result.sent.primary_only, RECORDS - 1);
    assert!(result.sent.retired && result.sent.complete);
    Ok(())
}

#[tokio::test]
async fn actual_secondary_reset_repairs_assigned_fragments() -> Result<()> {
    let result = laboratory(Fault::SecondaryReset).await?;
    result.sender?;
    result.receiver?;
    assert_eq!(result.sent, result.received);
    assert_eq!(result.sent.repair_mask, 0b110);
    assert_eq!(result.sent.repaired_bytes, F + 17);
    assert_eq!(result.sent.primary_only, RECORDS - 1);
    assert!(result.sent.retired && result.sent.complete);
    Ok(())
}

#[tokio::test]
async fn primary_reset_never_repairs_or_publishes() -> Result<()> {
    let result = laboratory(Fault::PrimaryReset).await?;
    assert!(result.sender.is_err() && result.receiver.is_err());
    assert_eq!(result.sent, Progress::default());
    assert_eq!(result.received, Progress::default());
    Ok(())
}

#[tokio::test]
async fn exact_context_echo_and_codec_fail_closed() -> Result<()> {
    for fault in [
        Fault::WrongSession,
        Fault::WrongProfile,
        Fault::WrongEcho,
        Fault::WrongSecondaryBinding,
        Fault::WrongFragmentSession,
        Fault::WrongSecondaryFragmentSession,
        Fault::OversizedFragment,
        Fault::Corrupt,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        assert_eq!(result.sent.records, 0, "{fault:?}");
        assert_eq!(result.received.records, 0, "{fault:?}");
        assert!(
            !result.sent.complete && !result.received.complete,
            "{fault:?}"
        );
        assert!(
            !result.sent.retired && !result.received.retired,
            "{fault:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn exact_end_and_real_fin_are_required() -> Result<()> {
    for fault in [
        Fault::BadEnd,
        Fault::MissingFin,
        Fault::MissingSecondaryFin,
        Fault::ExtraPrimaryByte,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        assert_eq!(result.sent.records, RECORDS);
        assert_eq!(result.received.records, RECORDS);
        assert!(
            !result.sent.complete && !result.received.complete,
            "{fault:?}"
        );
        if fault == Fault::ExtraPrimaryByte {
            assert!(format!("{:#}", result.receiver.unwrap_err()).contains("Trailing byte"));
        } else if matches!(fault, Fault::MissingFin | Fault::MissingSecondaryFin) {
            assert!([&result.sender, &result.receiver].iter().any(|r| {
                r.as_ref()
                    .unwrap_err()
                    .chain()
                    .any(|e| e.is::<tokio::time::error::Elapsed>())
            }));
        }
    }
    for fault in [Fault::BadEndReceipt, Fault::MissingReceiptFin] {
        let result = laboratory(fault).await?;
        assert!(result.sender.is_err(), "{fault:?}");
        assert_eq!(result.sent.records, RECORDS);
        assert!(!result.sent.complete, "{fault:?}");
        if fault == Fault::MissingReceiptFin {
            assert!(result.receiver.is_err());
            assert!(!result.received.complete);
        }
        // A malicious receiver may consider itself done; the sender must not.
    }
    Ok(())
}

#[test]
fn fixed_profile_and_ordered_codec_self_check() -> Result<()> {
    let binding = Binding::fresh()?;
    assert_ne!(binding.session, [0; 16]);
    assert_ne!(binding.session, Binding::fresh()?.session);
    assert_ne!(binding.hello(0), binding.hello(1));
    let mut codec = Codec::default();
    let mut bytes: Vec<_> = (0..LENGTH).map(|i| generated(1, i)).collect();
    bytes[LENGTH - 1] ^= 1;
    assert!(codec.apply(manifest(1), &bytes).is_err());
    assert_eq!(codec.last, 0);
    bytes[LENGTH - 1] ^= 1;
    codec.apply(manifest(1), &bytes)?;
    assert!(codec.apply(manifest(1), &bytes).is_err());
    assert_eq!(codec.last, 1);
    Ok(())
}
