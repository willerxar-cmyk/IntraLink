use super::*;

#[test]
fn layout_is_bounded_and_odd_sizes_cover_exactly() -> Result<()> {
    assert!(Config::new(Mode::Streams, 1, 1).is_err());
    assert!(Config::new(Mode::Connections, 1201, 1024).is_err());
    assert!(Config::new(Mode::Single, 1, MAX_FRAME_BYTES + 1).is_err());
    assert!(Config::new(Mode::Connections, 1200, MAX_FRAME_BYTES).is_err());
    let config = Config::new(Mode::Connections, 3, 513)?;
    assert_eq!(config.split(), 257);
    assert_eq!(config.bytes - config.split(), 256);
    Ok(())
}

#[tokio::test]
async fn exact_reassembly_across_real_authenticated_streams_and_connections() -> Result<()> {
    for mode in [Mode::Single, Mode::Streams, Mode::Connections] {
        let (sent, received) = run_loopback(Config::new(mode, 12, 192 * 1024 + 1)?).await?;
        assert_eq!(sent.records, 12);
        assert_eq!(sent.bytes, received.bytes);
        assert_eq!(received.data_streams, mode.lanes());
        assert_eq!(
            received.connections,
            if mode == Mode::Connections { 2 } else { 1 }
        );
    }
    Ok(())
}

#[tokio::test]
async fn window_real_connections_reorder_and_repair_multiple_records() -> Result<()> {
    let bytes = window_wire::FRAGMENT * 3 + 17;
    for mode in [Mode::Window, Mode::WindowCutover] {
        let (sent, received) = run_loopback(Config::new(mode, 12, bytes)?).await?;
        for summary in [sent, received] {
            assert_eq!(summary.records, 12);
            assert_eq!(summary.window_peak_records, 4);
            assert_eq!(summary.window_peak_payload_bytes, 4 * bytes);
            assert_eq!(
                summary.repaired_records,
                if mode == Mode::WindowCutover { 4 } else { 0 }
            );
            assert_eq!(
                summary.repaired_bytes,
                if mode == Mode::WindowCutover {
                    4 * (window_wire::FRAGMENT + 17) as u64
                } else {
                    0
                }
            );
            assert_eq!(
                summary.primary_only_records,
                if mode == Mode::WindowCutover { 4 } else { 0 }
            );
        }
    }
    assert!(Config::new(Mode::Window, 1, window_wire::FRAGMENT).is_err());
    Ok(())
}

#[tokio::test]
async fn window_real_compact_codec_keyframe_deltas_and_cutover() -> Result<()> {
    for mode in [Mode::WindowCompact, Mode::WindowCompactCutover] {
        let (sent, received) =
            run_loopback(Config::new(mode, 8, window_wire::COMPACT_LIMIT)?).await?;
        assert_eq!(sent.bytes, received.bytes);
        assert!(sent.bytes < 8 * window_wire::COMPACT_LIMIT as u64);
        for summary in [sent, received] {
            assert_eq!(summary.window_codec_records, 8);
            assert_eq!(summary.window_peak_records, 4);
            if mode == Mode::WindowCompactCutover {
                assert_eq!(summary.repaired_records, 4);
                assert!(summary.repaired_bytes > 0);
                assert_eq!(summary.primary_only_records, 4);
            } else {
                assert_eq!(summary.repaired_records, 0);
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn window_secondary_deadline_repairs_and_primary_failure_is_terminal() -> Result<()> {
    let config = Config::new(Mode::Window, 8, window_wire::FRAGMENT * 3 + 17)?;
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(config, Fault::Delayed, &published, &acknowledged).await?;
    for summary in [sent, received] {
        assert_eq!(summary.repaired_records, 4);
        assert_eq!(summary.primary_only_records, 4);
        assert_eq!(
            summary.repaired_bytes,
            4 * (window_wire::FRAGMENT + 17) as u64
        );
    }
    assert_eq!(published.load(Ordering::Acquire), 8);
    assert_eq!(acknowledged.load(Ordering::Acquire), 8);
    for fault in [
        Fault::PrimaryDuringRepair,
        Fault::RepeatedRepair,
        Fault::LostAck,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err()
        );
        assert_eq!(acknowledged.load(Ordering::Acquire), 0);
        assert_eq!(
            published.load(Ordering::Acquire),
            usize::from(fault == Fault::LostAck)
        );
    }
    Ok(())
}

#[tokio::test]
async fn window_rejects_untrusted_peer_group_sequence_and_content() -> Result<()> {
    let config = Config::new(Mode::Window, 4, window_wire::FRAGMENT * 2 + 1)?;
    for fault in [
        Fault::WrongGroup,
        Fault::WrongPeer,
        Fault::WrongRecord,
        Fault::Corrupt,
        Fault::Truncated,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err()
        );
        assert_eq!(published.load(Ordering::Acquire), 0);
        assert_eq!(acknowledged.load(Ordering::Acquire), 0);
    }
    Ok(())
}

#[tokio::test]
async fn wrong_group_peer_sequence_truncation_and_corruption_never_commit() -> Result<()> {
    let config = Config::new(Mode::Connections, 3, 8193)?;
    for fault in [
        Fault::WrongGroup,
        Fault::WrongPeer,
        Fault::WrongRecord,
        Fault::Truncated,
        Fault::Corrupt,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err()
        );
        assert_eq!(published.load(Ordering::Acquire), 0);
        assert_eq!(acknowledged.load(Ordering::Acquire), 0);
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_adaptive_real_wire_preserves_exact_counts_and_compact() -> Result<()> {
    for mode in [
        Mode::WindowAdaptive,
        Mode::WindowAdaptiveCutover,
        Mode::WindowAdaptiveCompact,
        Mode::WindowAdaptiveCompactCutover,
    ] {
        let config = Config::new(
            mode,
            12,
            if mode.compact() {
                window_wire::COMPACT_LIMIT
            } else {
                8 * window_wire::FRAGMENT + 17
            },
        )?;
        let (sent, received) = run_loopback(config).await?;
        assert_eq!(sent.records, 12);
        assert_eq!(sent.bytes, received.bytes);
        assert_eq!(sent.adaptive_allocation, received.adaptive_allocation);
        for summary in [&sent, &received] {
            let allocation = summary
                .adaptive_allocation
                .as_ref()
                .context("Missing allocation")?;
            assert_eq!(
                allocation.primary_bytes + allocation.secondary_bytes,
                summary.bytes
            );
            assert!(allocation.secondary_bytes > 0);
            assert_eq!(summary.window_peak_records, 4);
            assert_eq!(
                summary.window_codec_records,
                if mode.compact() { 12 } else { 0 }
            );
            if mode.window_cutover() {
                assert_eq!(summary.repaired_records, 4);
                assert!(summary.repaired_bytes > 0);
                assert_eq!(summary.primary_only_records, 4);
                assert_eq!(allocation.batches.iter().sum::<usize>(), 2);
            } else {
                assert_eq!(summary.repaired_records, 0);
                assert_eq!(summary.primary_only_records, 0);
                assert_eq!(allocation.batches.iter().sum::<usize>(), 3);
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_adaptive_real_wire_shifts_load_toward_faster_lane() -> Result<()> {
    let config = Config::new(Mode::WindowAdaptive, 40, 4 * window_wire::FRAGMENT)?;
    for (fault, preferred, disfavored) in [(Fault::SlowSecondary, 0, 2), (Fault::SlowPrimary, 2, 0)]
    {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        let (sent, received) = loopback(config, fault, &published, &acknowledged).await?;
        assert_eq!(published.load(Ordering::Acquire), 40);
        assert_eq!(acknowledged.load(Ordering::Acquire), 40);
        assert_eq!(sent.adaptive_allocation, received.adaptive_allocation);
        let allocation = sent.adaptive_allocation.context("Missing allocation")?;
        assert_eq!(allocation.batches.iter().sum::<usize>(), 10);
        let confidence = sent
            .adaptive_confidence
            .context("Missing host confidence")?;
        assert!(confidence.valid >= 3);
        assert_eq!(confidence.valid + confidence.uncertain, 10);
        assert!(confidence.decisions > 0);
        assert!(received.adaptive_confidence.is_none());
        assert!(
            allocation.batches[preferred] > 0,
            "Allocation did not adapt: {allocation:?}"
        );
        assert_eq!(allocation.batches[disfavored], 0);
        assert!(allocation.changes > 0);
        assert_eq!(
            allocation.primary_bytes + allocation.secondary_bytes,
            sent.bytes
        );
        assert_eq!(sent.repaired_records, 0);
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_adaptive_rejects_invalid_assignment_echo_timing_and_repair() -> Result<()>
{
    let config = Config::new(Mode::WindowAdaptive, 8, 8 * window_wire::FRAGMENT)?;
    for fault in [
        Fault::BadShare,
        Fault::BadShareEcho,
        Fault::BadTiming,
        Fault::BadRepairMask,
        Fault::WrongGroup,
        Fault::WrongPeer,
        Fault::WrongRecord,
        Fault::Corrupt,
        Fault::PrimaryDuringRepair,
        Fault::RepeatedRepair,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err()
        );
        assert_eq!(published.load(Ordering::Acquire), 0);
        assert_eq!(acknowledged.load(Ordering::Acquire), 0);
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_adaptive_repair_after_share_change_and_lost_ack() -> Result<()> {
    let config = Config::new(Mode::WindowAdaptiveCutover, 64, 4 * window_wire::FRAGMENT)?;
    for (fault, expected) in [
        (Fault::SlowSecondary, 4 * window_wire::FRAGMENT as u64),
        (Fault::SlowPrimary, 4 * 3 * window_wire::FRAGMENT as u64),
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        let (sent, received) = loopback(config, fault, &published, &acknowledged).await?;
        assert_eq!(published.load(Ordering::Acquire), 64);
        assert_eq!(acknowledged.load(Ordering::Acquire), 64);
        assert_eq!(sent.adaptive_allocation, received.adaptive_allocation);
        for summary in [sent, received] {
            assert_eq!(summary.repaired_records, 4);
            assert_eq!(summary.repaired_bytes, expected);
            assert_eq!(summary.primary_only_records, 32);
        }
    }
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    assert!(
        loopback(config, Fault::LostAck, &published, &acknowledged)
            .await
            .is_err()
    );
    assert_eq!(published.load(Ordering::Acquire), 1);
    assert_eq!(acknowledged.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test]
async fn striped_fixture_sliding_real_quic_continuous_refill_and_compact() -> Result<()> {
    for mode in [Mode::WindowSliding, Mode::WindowSlidingCompact] {
        let config = Config::new(
            mode,
            16,
            if mode.compact() {
                window_wire::COMPACT_LIMIT
            } else {
                6 * window_wire::FRAGMENT + 17
            },
        )?;
        let (sent, received) = run_loopback(config).await?;
        for summary in [sent, received] {
            let stats = summary.sliding.context("Missing sliding metrics")?;
            assert_eq!(summary.records, 16);
            assert_eq!(summary.window_peak_records, 4);
            assert_eq!(stats.refills, 12);
            assert!(stats.reused >= 11);
            assert!(stats.peak_capacity <= 4 * config.bytes);
            assert_eq!(summary.repaired_bytes, 0);
            assert_eq!(
                summary.window_codec_records,
                if mode.compact() { 16 } else { 0 }
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_sliding_later_records_complete_before_base() -> Result<()> {
    let config = Config::new(Mode::WindowSlidingCompact, 12, window_wire::COMPACT_LIMIT)?;
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(config, Fault::SlowPrimary, &published, &acknowledged).await?;
    assert_eq!(published.load(Ordering::Acquire), 12);
    assert_eq!(acknowledged.load(Ordering::Acquire), 12);
    assert_eq!(sent.bytes, received.bytes);
    assert_eq!(received.window_codec_records, 12);
    let stats = received.sliding.context("Missing sliding statistics")?;
    assert!(stats.out_of_order > 0);
    assert_eq!(stats.refills, 8);
    Ok(())
}

#[tokio::test]
async fn striped_fixture_sliding_real_secondary_cutover_and_deadline() -> Result<()> {
    for mode in [
        Mode::WindowSlidingCutover,
        Mode::WindowSlidingCompactCutover,
    ] {
        let config = Config::new(
            mode,
            16,
            if mode.compact() {
                window_wire::COMPACT_LIMIT
            } else {
                6 * window_wire::FRAGMENT
            },
        )?;
        let (sent, received) = run_loopback(config).await?;
        for summary in [sent, received] {
            assert_eq!(summary.records, 16);
            assert_eq!(summary.primary_only_records, 8);
            assert!(summary.repaired_records >= 1 && summary.repaired_records <= 4);
            assert!(summary.repaired_bytes > 0);
            assert_eq!(
                summary.sliding.context("Missing sliding stats")?.refills,
                12
            );
        }
    }
    let config = Config::new(Mode::WindowSliding, 12, 4 * window_wire::FRAGMENT)?;
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(config, Fault::Delayed, &published, &acknowledged).await?;
    assert_eq!(published.load(Ordering::Acquire), 12);
    assert_eq!(acknowledged.load(Ordering::Acquire), 12);
    assert_eq!(sent.repaired_bytes, received.repaired_bytes);
    assert!(sent.repaired_bytes >= 2 * window_wire::FRAGMENT as u64);
    Ok(())
}

#[tokio::test]
async fn striped_fixture_sliding_invalid_wire_and_ambiguous_ack_fail_closed() -> Result<()> {
    let config = Config::new(Mode::WindowSliding, 8, 4 * window_wire::FRAGMENT)?;
    for fault in [
        Fault::WrongGroup,
        Fault::WrongPeer,
        Fault::WrongRecord,
        Fault::Corrupt,
        Fault::Truncated,
        Fault::BadAdmission,
        Fault::BadRecordBinding,
        Fault::BadSecondaryBinding,
        Fault::BadOrderedReceipt,
        Fault::ExtraPrimaryByte,
        Fault::BadRepairMask,
        Fault::PrimaryDuringRepair,
        Fault::RepeatedRepair,
        Fault::LostAck,
        Fault::BadEnd,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err(),
            "Unexpected success for fault"
        );
        assert_eq!(
            published.load(Ordering::Acquire),
            if fault == Fault::BadEnd {
                8
            } else {
                usize::from(matches!(fault, Fault::LostAck | Fault::BadOrderedReceipt))
            }
        );
        assert_eq!(
            acknowledged.load(Ordering::Acquire),
            if fault == Fault::BadEnd { 8 } else { 0 }
        );
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_sliding_partial_secondary_repairs_only_missing_fragment() -> Result<()> {
    let config = Config::new(Mode::WindowSliding, 1, 4 * window_wire::FRAGMENT)?;
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(
        config,
        Fault::SlidingSecondaryPartial,
        &published,
        &acknowledged,
    )
    .await?;
    assert_eq!(published.load(Ordering::Acquire), 1);
    assert_eq!(acknowledged.load(Ordering::Acquire), 1);
    for summary in [sent, received] {
        assert_eq!(summary.repaired_records, 1);
        assert_eq!(summary.repaired_bytes, window_wire::FRAGMENT as u64);
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_continuous_adaptive_all_modes_and_retirement() -> Result<()> {
    for mode in [
        Mode::WindowContinuousAdaptive,
        Mode::WindowContinuousAdaptiveCutover,
        Mode::WindowContinuousAdaptiveCompact,
        Mode::WindowContinuousAdaptiveCompactCutover,
    ] {
        let config = Config::new(
            mode,
            24,
            if mode.compact() {
                window_wire::COMPACT_LIMIT
            } else {
                4 * window_wire::FRAGMENT + 17
            },
        )?;
        let (sent, received) = run_loopback(config).await?;
        for summary in [&sent, &received] {
            let stats = summary
                .sliding
                .as_ref()
                .context("Missing continuous stats")?;
            let assignment = stats.assignment.as_ref().context("Missing assignment")?;
            assert_eq!(
                assignment.primary_bytes + assignment.secondary_bytes,
                summary.bytes
            );
            assert_eq!(stats.refills, 20);
            assert_eq!(stats.ack_samples, 24);
            assert!(
                stats.ack_p50_us <= stats.ack_p95_us
                    && stats.ack_p95_us <= stats.ack_p99_us
                    && stats.ack_p99_us <= stats.ack_max_us
            );
            assert_eq!(summary.window_peak_records, 4);
            assert_eq!(
                summary.window_codec_records,
                if mode.compact() { 24 } else { 0 }
            );
            if mode.window_cutover() {
                assert!(summary.repaired_records >= 1 && summary.repaired_records <= 4);
                assert_eq!(summary.primary_only_records, 12);
            } else {
                assert_eq!(summary.repaired_records, 0);
                assert_eq!(summary.primary_only_records, 0);
            }
            assert_eq!(
                assignment.records.iter().sum::<usize>() + summary.primary_only_records,
                24
            );
        }
        assert!(sent.sliding.as_ref().unwrap().confidence.is_some());
        assert!(received.sliding.as_ref().unwrap().confidence.is_none());
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_continuous_adaptive_inverts_real_wire_allocation() -> Result<()> {
    let config = Config::new(
        Mode::WindowContinuousAdaptive,
        144,
        4 * window_wire::FRAGMENT,
    )?;
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(
        config,
        Fault::SlidingReverseAsymmetry,
        &published,
        &acknowledged,
    )
    .await?;
    assert_eq!(published.load(Ordering::Acquire), 144);
    assert_eq!(acknowledged.load(Ordering::Acquire), 144);
    let host = sent.sliding.context("Missing host stats")?;
    let viewer = received.sliding.context("Missing viewer stats")?;
    assert_eq!(host.assignment, viewer.assignment);
    let assignment = host.assignment.context("Missing assignment")?;
    let confidence = host.confidence.context("Missing confidence")?;
    println!("Continuous inversion assignment={assignment:?} confidence={confidence:?}");
    assert!(
        assignment.records[0] > 0 && assignment.records[2] > 0,
        "Expected both allocation directions"
    );
    assert!(assignment.changes >= 3, "Expected low -> equal -> high");
    assert!(confidence.valid >= 9);
    assert!(confidence.valid + confidence.uncertain <= 144 / 4);
    assert_eq!(host.refills, 140);
    assert_eq!(sent.repaired_records, 0);
    assert_eq!(received.repaired_records, 0);
    Ok(())
}

#[tokio::test]
async fn striped_fixture_continuous_adaptive_repair_after_share_change() -> Result<()> {
    let config = Config::new(
        Mode::WindowContinuousAdaptiveCutover,
        64,
        4 * window_wire::FRAGMENT,
    )?;
    for (fault, favored) in [(Fault::SlowSecondary, 0), (Fault::SlowPrimary, 2)] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        let (sent, received) = loopback(config, fault, &published, &acknowledged).await?;
        assert_eq!(published.load(Ordering::Acquire), 64);
        assert_eq!(acknowledged.load(Ordering::Acquire), 64);
        let host = sent.sliding.context("Missing host stats")?;
        let viewer = received.sliding.context("Missing viewer stats")?;
        assert_eq!(host.assignment, viewer.assignment);
        let assignment = host.assignment.context("Missing assignment")?;
        assert!(
            assignment.records[favored] > 0,
            "No adaptation before cut: {assignment:?}"
        );
        assert_eq!(sent.primary_only_records, 32);
        assert_eq!(sent.repaired_bytes, received.repaired_bytes);
        assert!(sent.repaired_records >= 1 && sent.repaired_records <= 4);
        let expected_fragment_count = if favored == 0 { 1 } else { 3 };
        // The deliberately interrupted record has the selected share. Prior
        // in-flight records may also need their remaining fragments repaired.
        assert!(sent.repaired_bytes >= (expected_fragment_count * window_wire::FRAGMENT) as u64);
        assert_eq!(
            assignment.primary_bytes + assignment.secondary_bytes,
            sent.bytes
        );
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_continuous_adaptive_rejects_malformed_control() -> Result<()> {
    let config = Config::new(Mode::WindowContinuousAdaptive, 8, 4 * window_wire::FRAGMENT)?;
    for fault in [
        Fault::SlidingBadShare,
        Fault::BadTiming,
        Fault::BadAdmission,
        Fault::BadRecordBinding,
        Fault::BadSecondaryBinding,
        Fault::BadRepairMask,
        Fault::RepeatedRepair,
        Fault::WrongGroup,
        Fault::WrongPeer,
        Fault::LostAck,
    ] {
        let published = AtomicUsize::new(0);
        let acknowledged = AtomicUsize::new(0);
        assert!(
            loopback(config, fault, &published, &acknowledged)
                .await
                .is_err()
        );
        assert_eq!(
            published.load(Ordering::Acquire),
            usize::from(fault == Fault::LostAck)
        );
        assert_eq!(acknowledged.load(Ordering::Acquire), 0);
    }
    Ok(())
}

#[tokio::test]
async fn striped_fixture_continuous_adaptive_insufficient_lane_bytes_stay_equal() -> Result<()> {
    let config = Config::new(
        Mode::WindowContinuousAdaptive,
        32,
        window_wire::FRAGMENT + 1,
    )?;
    let (sent, received) = run_loopback(config).await?;
    let host = sent.sliding.context("Missing host stats")?;
    let viewer = received.sliding.context("Missing viewer stats")?;
    assert_eq!(host.assignment, viewer.assignment);
    let assignment = host.assignment.context("Missing assignment")?;
    let confidence = host.confidence.context("Missing confidence")?;
    assert_eq!(assignment.records, [0, 32, 0]);
    assert_eq!(confidence.valid, 0);
    assert_eq!(confidence.uncertain, 8);
    assert_eq!(confidence.decisions, 0);
    Ok(())
}
