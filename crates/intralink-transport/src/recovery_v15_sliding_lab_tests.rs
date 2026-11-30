use super::*;

fn elapsed(result: &Result<()>) -> bool {
    result.as_ref().err().is_some_and(|error| {
        error
            .chain()
            .any(|cause| cause.is::<tokio::time::error::Elapsed>())
    })
}

#[tokio::test]
async fn absolute_deadline_cancels_actual_quic_write_backpressure() -> Result<()> {
    let started = Instant::now();
    let result = laboratory(Fault::Backpressure).await?;
    assert!(result.sender.is_err() && result.receiver.is_err());
    assert!(elapsed(&result.sender) || elapsed(&result.receiver));
    assert!(started.elapsed() < SESSION);
    for progress in [&result.sent, &result.received] {
        assert_eq!(
            (progress.peak_records, progress.peak_bytes),
            (4, 4 * LENGTH)
        );
        assert_eq!(progress.receipts, vec![1]);
        assert!(progress.repairs.is_empty() && !progress.retired && !progress.complete);
    }
    // The first F-byte write cannot fit in the unread 16-KiB stream window.
    assert_eq!(result.sent.primary_fragments, 0);
    Ok(())
}

#[tokio::test]
async fn partial_secondary_header_or_payload_never_authorizes_repair() -> Result<()> {
    for fault in [
        Fault::PartialSecondaryHeader,
        Fault::PartialSecondaryPayload,
    ] {
        let result = laboratory(fault).await?;
        assert!(result.sender.is_err() && result.receiver.is_err());
        for progress in [&result.sent, &result.received] {
            assert_eq!(progress.receipts, vec![1]);
            assert!(progress.repairs.is_empty() && !progress.retired && !progress.complete);
        }
    }
    Ok(())
}

#[tokio::test]
async fn malformed_negotiation_cannot_admit_any_record() -> Result<()> {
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
        Fault::WrongEcho,
        Fault::WrongSecondaryBinding,
        Fault::LostHandshakeAck,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        assert_eq!(result.sent, Progress::default(), "{fault:?}");
        assert_eq!(result.received, Progress::default(), "{fault:?}");
        if fault == Fault::LostHandshakeAck {
            assert!(elapsed(&result.sender) || elapsed(&result.receiver));
        }
    }
    Ok(())
}

#[tokio::test]
async fn retirement_must_be_exact_separate_and_echoed_with_four_outstanding() -> Result<()> {
    for fault in [
        Fault::BadRetirement,
        Fault::BadRetirementEcho,
        Fault::ReplayRetirement,
        Fault::RepairBeforeRetirement,
        Fault::LostRetirement,
        Fault::LostRetirementAck,
        Fault::PrimaryLossDuringRetirement,
        Fault::SecondarySilence,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        for progress in [&result.sent, &result.received] {
            assert_eq!(progress.receipts, vec![1], "{fault:?}");
            assert_eq!(
                (progress.peak_records, progress.peak_bytes),
                (4, 4 * LENGTH)
            );
            assert!(
                progress.repairs.is_empty() && !progress.complete,
                "{fault:?}"
            );
        }
        if matches!(
            fault,
            Fault::LostRetirement | Fault::LostRetirementAck | Fault::SecondarySilence
        ) {
            assert!(
                elapsed(&result.sender) || elapsed(&result.receiver),
                "{fault:?}"
            );
            assert!(!result.sent.retired && !result.received.retired);
        }
    }
    Ok(())
}

#[tokio::test]
async fn exact_end_and_actual_fin_remain_required_after_sliding_repair() -> Result<()> {
    for fault in [
        Fault::BadEnd,
        Fault::ExtraPrimaryByte,
        Fault::MissingFin,
        Fault::MissingReceiptFin,
    ] {
        let result = laboratory(fault).await?;
        assert!(
            result.sender.is_err() && result.receiver.is_err(),
            "{fault:?}"
        );
        assert!(
            !result.sent.complete && !result.received.complete,
            "{fault:?}"
        );
        assert_eq!(result.sent.receipts, (1..=LAST).collect::<Vec<_>>());
        if matches!(fault, Fault::MissingFin | Fault::MissingReceiptFin) {
            assert!(elapsed(&result.sender) || elapsed(&result.receiver));
        }
    }
    Ok(())
}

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
            assert!(negotiate(&a, cp, false, Fault::SecondaryFin).await.is_err());
            assert!(negotiate(&ar, hp, true, Fault::SecondaryFin).await.is_err());
            assert!(
                negotiate(
                    &a,
                    Pins {
                        remote: SecretKey::generate().public(),
                        ..cp
                    },
                    true,
                    Fault::SecondaryFin
                )
                .await
                .is_err()
            );
            let (aa, ab, ba, bb) = tokio::try_join!(
                negotiate(&a, cp, true, Fault::SecondaryFin),
                negotiate(&ar, hp, false, Fault::SecondaryFin),
                negotiate(&b, cp, true, Fault::SecondaryFin),
                negotiate(&br, hp, false, Fault::SecondaryFin),
            )?;
            assert_eq!(aa.0.session, ab.0.session);
            assert_eq!(ba.0.session, bb.0.session);
            assert_ne!(aa.0.session, ba.0.session);
            assert_ne!(aa.0.session, [0; 16]);
            // Hold the transcript constant to isolate the TLS connection binding.
            let mut transcript = aa.0.hello(0)[..208].to_vec();
            transcript[..8].copy_from_slice(b"IL15SES1");
            let mut exported = [0; 16];
            a.export_keying_material(
                &mut exported,
                b"intralink-test-v15-sliding-session",
                &transcript,
            )
            .map_err(|e| anyhow::anyhow!("Exporter: {e:?}"))?;
            assert_eq!(exported, aa.0.session);
            b.export_keying_material(
                &mut exported,
                b"intralink-test-v15-sliding-session",
                &transcript,
            )
            .map_err(|e| anyhow::anyhow!("Exporter: {e:?}"))?;
            assert_ne!(exported, aa.0.session);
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
                let rejected = accept_bound(incoming, current, 1).await;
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
