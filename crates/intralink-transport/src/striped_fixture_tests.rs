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
