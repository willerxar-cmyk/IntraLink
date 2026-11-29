use super::*;
use intralink_core::{
    desktop::{CodecMode, VideoConfig},
    media::{self, Delta, MAX_DELTA_BYTES},
};

const FRAGMENT: usize = MAX_FRAME_BYTES / 64;
const LIFE: Duration = Duration::from_millis(100);

fn window() -> Window {
    Window::new(3, 3 * MAX_FRAME_BYTES, FRAGMENT, LIFE).unwrap()
}

fn manifest(sequence: usize, length: usize) -> Manifest {
    Manifest {
        sequence,
        epoch: 1,
        length,
        kind: if sequence == 1 {
            FrameKind::Keyframe
        } else {
            FrameKind::Delta { base: sequence - 1 }
        },
    }
}

#[test]
fn striped_fixture_window_reorders_repairs_deduplicates_and_releases_once() -> Result<()> {
    let now = Instant::now();
    let mut w = window();
    let first = vec![3; FRAGMENT + 1];
    let second = vec![7; 9];
    w.reserve(manifest(1, first.len()), now)?;
    w.reserve(manifest(2, second.len()), now)?;
    assert_eq!(w.reserved_bytes(), first.len() + second.len());
    assert_eq!(w.insert(2, 1, 0, &second, now)?, Insertion::Accepted);
    assert_eq!(
        w.insert(1, 1, 1, &first[FRAGMENT..], now)?,
        Insertion::Accepted
    );
    assert_eq!(
        w.insert(1, 1, 1, &first[FRAGMENT..], now)?,
        Insertion::Duplicate
    );
    assert!(w.commit_next(now, |_, _| panic!("missing base"))?.is_none());
    assert_eq!(w.request_repair(1, now)?, 1);
    w.insert(1, 1, 0, &first[..FRAGMENT], now)?;
    assert_eq!(
        w.commit_next(now, |m, data| {
            assert_eq!(m.sequence, 1);
            assert_eq!(data, first);
            Ok(())
        })?,
        Some(manifest(1, first.len()))
    );
    assert_eq!(
        w.insert(1, 1, 0, &first[..FRAGMENT], now)?,
        Insertion::Stale
    );
    assert_eq!(w.reserved_bytes(), second.len());
    assert_eq!(
        w.commit_next(now, |m, data| {
            assert_eq!(m.sequence, 2);
            assert_eq!(data, second);
            Ok(())
        })?,
        Some(manifest(2, second.len()))
    );
    assert_eq!(w.reserved_bytes(), 0);
    assert_eq!(w.outstanding(), 0);
    assert!(
        w.commit_next(now, |_, _| panic!("duplicate receipt"))?
            .is_none()
    );
    w.finish(2, now)?;
    assert!(w.reserve(manifest(3, 1), now).is_err());
    Ok(())
}

#[test]
fn striped_fixture_window_global_credits_and_full_bitmap() -> Result<()> {
    let now = Instant::now();
    assert!(Window::new(9, MAX_FRAME_BYTES, FRAGMENT, LIFE).is_err());
    assert!(Window::new(1, MAX_FRAME_BYTES + 1, FRAGMENT, LIFE).is_err());
    assert!(Window::new(1, MAX_FRAME_BYTES, FRAGMENT - 1, LIFE).is_err());
    let mut w = Window::new(1, MAX_FRAME_BYTES, FRAGMENT, LIFE)?;
    w.reserve(manifest(1, MAX_FRAME_BYTES), now)?;
    let fragment = vec![42; FRAGMENT];
    for i in (1..64).rev() {
        w.insert(1, 1, i, &fragment, now)?;
    }
    assert_eq!(w.request_repair(1, now)?, 1);
    w.insert(1, 1, 0, &fragment, now)?;
    assert!(
        w.commit_next(now, |_, data| {
            assert_eq!(data.len(), MAX_FRAME_BYTES);
            assert!(data.iter().all(|&b| b == 42));
            Ok(())
        })?
        .is_some()
    );
    w.reserve(manifest(2, 1), now)?;
    assert!(w.reserve(manifest(3, 1), now).is_err());
    assert_eq!(w.reserved_bytes(), 0);
    let mut w = Window::new(2, 4, FRAGMENT, LIFE)?;
    w.reserve(manifest(1, 3), now)?;
    assert!(w.reserve(manifest(2, 2), now).is_err());
    assert_eq!(w.outstanding(), 0);
    Ok(())
}

#[test]
fn striped_fixture_window_invalid_inputs_fail_closed() -> Result<()> {
    let now = Instant::now();
    for (seq, epoch, index, bytes) in [
        (0, 1, 0, &[1][..]),
        (2, 1, 0, &[1][..]),
        (1, 2, 0, &[1][..]),
        (1, 1, 64, &[1][..]),
        (1, 1, 0, &[1, 2][..]),
    ] {
        let mut w = window();
        w.reserve(manifest(1, 1), now)?;
        assert!(w.insert(seq, epoch, index, bytes, now).is_err());
        assert_eq!(w.reserved_bytes(), 0);
        assert!(w.insert(1, 1, 0, &[1], now).is_err());
    }
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    w.insert(1, 1, 0, &[1], now)?;
    assert!(w.insert(1, 1, 0, &[2], now).is_err());
    assert_eq!(w.outstanding(), 0);
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    assert_eq!(w.request_repair(1, now)?, 1);
    assert!(w.request_repair(1, now).is_err());
    assert_eq!(w.reserved_bytes(), 0);
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    assert!(w.finish(1, now).is_err());
    let mut w = window();
    assert!(w.reserve(manifest(2, 1), now).is_err());
    Ok(())
}

#[test]
fn striped_fixture_window_absolute_deadline_and_cancel() -> Result<()> {
    let now = Instant::now();
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    w.reserve(manifest(2, 1), now + LIFE / 2)?;
    w.insert(2, 1, 0, &[2], now + LIFE / 2)?;
    assert_eq!(w.request_repair(1, now + LIFE / 2)?, 1);
    assert!(w.insert(1, 1, 0, &[1], now + LIFE).is_err());
    assert_eq!(w.reserved_bytes(), 0);
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    w.insert(1, 1, 0, &[1], now)?;
    assert!(
        w.commit_next(now + LIFE, |_, _| panic!("expired commit"))
            .is_err()
    );
    let mut w = window();
    w.reserve(manifest(1, 1), now)?;
    w.abort();
    assert_eq!(w.reserved_bytes(), 0);
    assert!(w.finish(1, now).is_err());
    Ok(())
}

#[test]
fn striped_fixture_window_profile_barrier_and_reference() -> Result<()> {
    let now = Instant::now();
    let mut w = window();
    let first = manifest(1, 1);
    w.reserve(first, now)?;
    w.insert(1, 1, 0, &[1], now)?;
    w.commit_next(now, |_, _| Ok(()))?;
    w.advance_epoch(2, now)?;
    assert_eq!(w.insert(1, 1, 0, &[1], now)?, Insertion::Stale);
    assert!(
        w.reserve(
            Manifest {
                epoch: 2,
                ..manifest(2, 1)
            },
            now
        )
        .is_err()
    );
    let mut w = window();
    w.advance_epoch(2, now)?;
    w.reserve(Manifest { epoch: 2, ..first }, now)?;
    assert!(w.advance_epoch(3, now).is_err());
    let mut w = window();
    w.reserve(first, now)?;
    assert!(
        w.reserve(
            Manifest {
                kind: FrameKind::Delta { base: 0 },
                ..manifest(2, 1)
            },
            now
        )
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn striped_fixture_window_real_compact_codec_over_authenticated_streams() -> Result<()> {
    use crate::{bind_for_protocol, direct_target};
    use iroh::SecretKey;
    use tokio::time::timeout;
    const ALPN: &[u8] = b"intralink/fixture/window-test/1";
    let config = VideoConfig::new(540, 60, 80, 1)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let rgb = vec![32; config.width() as usize * config.height() as usize * 3];
    let mut changed = rgb.clone();
    changed[..3].copy_from_slice(&[80, 90, 100]);
    let mut key = Vec::new();
    let mut delta = Vec::new();
    assert!(media::encode_keyframe(config, &rgb, &mut key, MAX_DELTA_BYTES).unwrap());
    assert_eq!(
        media::encode_delta(config, &rgb, &changed, &mut delta, MAX_DELTA_BYTES).unwrap(),
        Delta::Encoded
    );
    assert!(key.len() <= FRAGMENT && delta.len() <= FRAGMENT);
    let mut expected = Vec::new();
    media::apply_keyframe(config, &key, &mut expected).unwrap();
    let before = expected.clone();
    media::apply_delta(config, &delta, &mut expected).unwrap();

    let host = bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(ALPN)).await?;
    let viewer = bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?;
    let addr = host
        .bound_sockets()
        .into_iter()
        .find(|addr| addr.is_ipv4())
        .unwrap();
    let run = timeout(Duration::from_secs(10), async {
        let (sender, receiver) = tokio::try_join!(
            async {
                let connection = host.accept().await.unwrap().await?;
                ensure!(connection.remote_id() == viewer.id(), "Unexpected peer");
                Ok::<_, anyhow::Error>(connection)
            },
            async {
                let connection = viewer
                    .connect(direct_target(host.id(), &[addr])?, ALPN)
                    .await?;
                ensure!(connection.remote_id() == host.id(), "Unexpected peer");
                Ok::<_, anyhow::Error>(connection)
            }
        )?;
        // The test sends a later actual codec payload first on its own
        // authenticated stream. Its predecessor is replayed on another.
        let mut w = Window::new(2, 2 * MAX_FRAME_BYTES, FRAGMENT, Duration::from_secs(5))?;
        let now = Instant::now();
        w.reserve(manifest(1, key.len()), now)?;
        w.reserve(manifest(2, delta.len()), now)?;
        let mut later = sender.open_uni().await?;
        later.write_all(&delta).await?;
        later.finish()?;
        let mut rx = receiver.accept_uni().await?;
        let data = rx.read_to_end(FRAGMENT).await?;
        w.insert(2, 1, 0, &data, Instant::now())?;
        assert!(
            w.commit_next(Instant::now(), |_, _| panic!("uncommitted base"))?
                .is_none()
        );
        assert_eq!(w.request_repair(1, Instant::now())?, 1);
        let mut repair = sender.open_uni().await?;
        repair.write_all(&key).await?;
        repair.finish()?;
        let mut rx = receiver.accept_uni().await?;
        let data = rx.read_to_end(FRAGMENT).await?;
        w.insert(1, 1, 0, &data, Instant::now())?;
        let mut pixels = Vec::new();
        assert!(
            w.commit_next(Instant::now(), |m, payload| {
                assert_eq!(m.kind, FrameKind::Keyframe);
                media::apply_keyframe(config, payload, &mut pixels)
                    .map_err(|e| anyhow::anyhow!("{e:?}"))
            })?
            .is_some()
        );
        assert_eq!(pixels, before);
        assert!(
            w.commit_next(Instant::now(), |m, payload| {
                assert_eq!(m.kind, FrameKind::Delta { base: 1 });
                media::apply_delta(config, payload, &mut pixels)
                    .map_err(|e| anyhow::anyhow!("{e:?}"))
            })?
            .is_some()
        );
        assert_eq!(pixels, expected);
        w.finish(2, Instant::now())?;
        sender.close(0u32.into(), b"test complete");
        Ok::<_, anyhow::Error>(())
    })
    .await;
    viewer.close().await;
    host.close().await;
    run??;
    Ok(())
}

#[test]
fn striped_fixture_window_rejects_malformed_codec_before_receipt() -> Result<()> {
    let now = Instant::now();
    let mut w = window();
    let config = VideoConfig::new(540, 60, 80, 1)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let mut pixels = vec![12; config.width() as usize * config.height() as usize];
    let before = pixels.clone();
    let bad = [media::LOSSLESS_KEYFRAME_TAG, 0, 0];
    w.reserve(manifest(1, bad.len()), now)?;
    w.reserve(manifest(2, 1), now)?;
    w.insert(1, 1, 0, &bad, now)?;
    w.insert(2, 1, 0, &[1], now)?;
    assert!(
        w.commit_next(now, |_, payload| {
            media::apply_keyframe(config, payload, &mut pixels)
                .map_err(|e| anyhow::anyhow!("{e:?}"))
        })
        .is_err()
    );
    assert_eq!(pixels, before);
    assert_eq!(w.reserved_bytes(), 0);
    assert!(
        w.commit_next(now, |_, _| panic!("closed after codec error"))
            .is_err()
    );
    Ok(())
}

#[test]
fn striped_fixture_window_detached_buffers_are_bounded_and_recycled_in_order() -> Result<()> {
    let now = Instant::now();
    let mut w = window();
    let first = manifest(1, FRAGMENT + 1);
    let second = manifest(2, 2);
    w.reserve_detached(first, now)?;
    w.reserve_detached(second, now)?;
    w.restore_complete(second, vec![8; 2], 1, now)?;
    assert!(
        w.commit_next_recycled(now, |_, _| panic!("base missing"))?
            .is_none()
    );
    let bytes = vec![7; first.length];
    let ptr = bytes.as_ptr();
    w.restore_complete(first, bytes, 3, now)?;
    let (m, recycled) = w
        .commit_next_recycled(now, |m, data| {
            assert_eq!(m, first);
            assert_eq!(data.as_ptr(), ptr);
            assert!(data.iter().all(|&b| b == 7));
            Ok(())
        })?
        .unwrap();
    assert_eq!(m, first);
    assert_eq!(recycled.as_ptr(), ptr);
    assert_eq!(w.outstanding(), 1);
    let third = manifest(3, FRAGMENT + 1);
    w.reserve_detached(third, now)?;
    w.restore_complete(third, recycled, 3, now)?;
    for expected in [second, third] {
        assert_eq!(
            w.commit_next_recycled(now, |m, _| {
                assert_eq!(m, expected);
                Ok(())
            })?
            .unwrap()
            .0,
            expected
        );
    }
    w.finish(3, now)?;
    let mut w = window();
    w.reserve_detached(first, now)?;
    assert!(
        w.restore_complete(first, vec![7; first.length], 1, now)
            .is_err()
    );
    assert_eq!(w.reserved_bytes(), 0);
    let mut w = window();
    w.reserve_detached(first, now)?;
    assert!(w.insert(1, 1, 0, &vec![1; FRAGMENT], now).is_err());
    assert_eq!(w.reserved_bytes(), 0);
    let mut w = window();
    w.reserve_detached(first, now)?;
    assert!(
        w.restore_complete(first, vec![7; first.length], 3, now + LIFE)
            .is_err()
    );
    assert_eq!(w.reserved_bytes(), 0);
    Ok(())
}
