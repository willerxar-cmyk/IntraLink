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
    for fault in [Fault::PrimaryReset, Fault::ConnectionLoss] {
        let result = laboratory(fault).await?;
        assert!(result.sender.is_err() && result.receiver.is_err());
        assert_eq!(result.sent, Progress::default());
        assert_eq!(result.received, Progress::default());
    }
    Ok(())
}

#[tokio::test]
async fn exact_context_echo_and_codec_fail_closed() -> Result<()> {
    for fault in [
        Fault::WrongSession,
        Fault::WrongProfile,
        Fault::WrongIdentity,
        Fault::WrongRole,
        Fault::OldHandshake,
        Fault::ZeroNonce,
        Fault::WrongNonceEcho,
        Fault::WrongConfirmation,
        Fault::ReplayHandshake,
        Fault::WrongPin,
        Fault::WrongSide,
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

#[tokio::test]
async fn retirement_is_a_separate_exact_exchange_before_repair() -> Result<()> {
    for fault in [
        Fault::BadRetirement,
        Fault::BadRetirementEcho,
        Fault::ReplayRetirement,
        Fault::RepairBeforeRetirement,
        Fault::PrimaryLossDuringRetirement,
        Fault::LostRetirementAck,
        Fault::LostHandshakeAck,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        for progress in [&result.sent, &result.received] {
            assert_eq!(progress.records, 0, "{fault:?}");
            assert_eq!(progress.repaired_bytes, 0, "{fault:?}");
            assert!(!progress.complete, "{fault:?}");
        }
        if matches!(fault, Fault::LostRetirementAck | Fault::LostHandshakeAck) {
            assert!(
                [&result.sender, &result.receiver].iter().any(|r| {
                    r.as_ref()
                        .unwrap_err()
                        .chain()
                        .any(|e| e.is::<tokio::time::error::Elapsed>())
                }),
                "{fault:?}"
            );
            assert!(!result.sent.retired && !result.received.retired);
        }
    }
    Ok(())
}

#[tokio::test]
async fn simultaneous_sessions_with_same_pins_reject_cross_session_lanes() -> Result<()> {
    let deadline = Instant::now() + SESSION;
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(ALPN)),
    )
    .await??;
    let result = async {
        let client = timeout_at(
            deadline,
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None),
        )
        .await??;
        let result = timeout_at(deadline, async {
            // Both connections remain live, with identical local identity approval.
            let (a, ar) = connect_pair(&host, &client).await?;
            let (b, br) = connect_pair(&host, &client).await?;
            ensure!(
                a.stable_id() != b.stable_id(),
                "Need two actual connections"
            );
            let cp = Pins {
                local: client.id(),
                remote: host.id(),
            };
            let hp = Pins {
                local: host.id(),
                remote: client.id(),
            };
            let (aa, ab, ba, bb) = tokio::try_join!(
                negotiate(&a, cp, true, Fault::None),
                negotiate(&ar, hp, false, Fault::None),
                negotiate(&b, cp, true, Fault::None),
                negotiate(&br, hp, false, Fault::None),
            )?;
            assert_eq!(aa.0.session, ab.0.session);
            assert_eq!(ba.0.session, bb.0.session);
            assert_ne!(aa.0.session, ba.0.session);
            assert_ne!(aa.0.session, [0; 16]);
            assert_ne!(&aa.0.hello(0)[80..112], &ba.0.hello(0)[80..112]);
            assert_ne!(&aa.0.hello(0)[112..144], &ba.0.hello(0)[112..144]);
            assert_ne!(aa.0.hello(0), aa.0.hello(1));
            assert!(ba.0.check_lane(&aa.0.hello(0), 0).is_err());
            assert!(aa.0.check_lane(&aa.0.hello(0), 1).is_err());
            let old = aa.0.wire.encode_control(Control::Receipt {
                sequence: 1,
                epoch: 1,
            })?;
            assert!(ba.0.wire.decode_control(&old).is_err());
            assert!(
                ba.0.check_retirement(&aa.0.retirement(manifest(1)), manifest(1))
                    .is_err()
            );
            // Send the authentic A transcript over B's actual secondary, then
            // the authentic B transcript over A's. No mutated synthetic nonce.
            for (out, incoming, stale, current) in [(&b, &br, aa.0, bb.0), (&a, &ar, ba.0, ab.0)] {
                let (mut tx, _rx) = out.open_bi().await?;
                tx.write_all(&stale.hello(1)).await?;
                let rejected = accept_bound(incoming, current, 1, Fault::None).await;
                assert!(rejected.is_err());
            }
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Concurrent sessions absolute deadline")
        .and_then(|r| r);
        timeout_at(Instant::now() + LIFE, client.close()).await?;
        result
    }
    .await;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}
