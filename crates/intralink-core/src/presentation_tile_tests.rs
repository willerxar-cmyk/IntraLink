//! Region journal regression and controlled copy-on-write comparison.
use super::*;
use crate::{
    desktop::CodecMode,
    media::{self, TILE_TAG},
};

fn config(height: u16) -> VideoConfig {
    VideoConfig::new(height, 60, 75, 60)
        .unwrap()
        .with_mode(CodecMode::Compact)
}

fn solid_delta(indices: &[usize], value: u32) -> Vec<u8> {
    let mut out = vec![TILE_TAG];
    out.extend_from_slice(&(indices.len() as u16).to_be_bytes());
    for &index in indices {
        out.extend_from_slice(&(index as u16).to_be_bytes());
        out.extend_from_slice(&[1, (value >> 16) as u8, (value >> 8) as u8, value as u8]);
    }
    out
}

fn base(surface: &mut PresentationSurface, config: VideoConfig, seq: usize, value: u32) {
    surface
        .update_keyframe::<SurfaceError>(
            seq,
            (config.width() as usize, config.height() as usize),
            |p| {
                p.resize((config.width() * config.height()) as usize, value);
                p.fill(value);
                Ok(())
            },
        )
        .unwrap();
}

#[test]
fn retired_tiles_reuse_pointer_and_repair_only_tracked_history() {
    let config = config(540);
    let mut surface = PresentationSurface::default();
    base(&mut surface, config, 1, 7);
    let first = surface.snapshot_after(0).unwrap();
    let first_ptr = first.pixels().as_ptr();
    surface
        .update_tiles(2, config, &solid_delta(&[0], 11))
        .unwrap();
    let second = surface.snapshot_after(1).unwrap();
    assert_ne!(second.pixels().as_ptr(), first_ptr);
    assert_eq!(first.pixels()[0], 7);
    assert_eq!(second.pixels()[0], 11);
    drop(first);
    surface
        .update_tiles(4, config, &solid_delta(&[1], 17))
        .unwrap();
    let third = surface.snapshot_after(2).unwrap();
    assert_eq!(third.pixels().as_ptr(), first_ptr);
    assert_eq!((third.pixels()[0], third.pixels()[32]), (11, 17));
    assert_eq!(second.pixels()[32], 7);
    drop(second);
    drop(third);
    // Unique active surface accumulates changes relative to the spare.
    surface
        .update_tiles(5, config, &solid_delta(&[2], 19))
        .unwrap();
    surface
        .update_tiles(6, config, &solid_delta(&[3], 23))
        .unwrap();
    let old = surface.snapshot_after(0).unwrap();
    surface
        .update_tiles(7, config, &solid_delta(&[4], 29))
        .unwrap();
    let current = surface.snapshot_after(0).unwrap();
    for (x, value) in [(0, 11), (32, 17), (64, 19), (96, 23), (128, 29)] {
        assert_eq!(current.pixels()[x], value);
    }
    assert_eq!(old.pixels()[128], 7);
}

#[test]
fn held_generations_generic_updates_geometry_and_errors_are_safe() {
    let cfg = config(540);
    let dims = (cfg.width() as usize, cfg.height() as usize);
    let mut s = PresentationSurface::default();
    base(&mut s, cfg, 1, 1);
    let first = s.snapshot_after(0).unwrap();
    s.update_tiles(2, cfg, &solid_delta(&[0], 2)).unwrap();
    let second = s.snapshot_after(0).unwrap();
    s.update_tiles(3, cfg, &solid_delta(&[1], 3)).unwrap();
    let third = s.snapshot_after(0).unwrap();
    assert_eq!(first.pixels()[0], 1);
    assert_eq!(second.pixels()[32], 1);
    assert_eq!(third.pixels()[32], 3);
    assert_ne!(third.pixels().as_ptr(), first.pixels().as_ptr());
    drop(first);
    drop(second);
    s.update::<SurfaceError>(4, dims, |p| {
        p[100] = 42;
        Ok(())
    })
    .unwrap();
    assert!(s.spare_dirty.is_none());
    let generic = s.snapshot_after(0).unwrap();
    s.update_tiles(5, cfg, &solid_delta(&[0], 7)).unwrap();
    assert_eq!(s.snapshot_after(0).unwrap().pixels()[100], 42);
    assert_eq!(generic.pixels()[0], 2);
    base(&mut s, config(720), 6, 9);
    let resized = s.snapshot_after(0).unwrap();
    assert_eq!(
        s.update_tiles(7, cfg, &solid_delta(&[0], 1)),
        Err(SurfaceError::InvalidMetadata)
    );
    assert!(!s.is_invalidated());
    let mut malformed = solid_delta(&[0, 1], 88);
    malformed.pop();
    assert!(matches!(
        s.update_tiles(7, config(720), &malformed),
        Err(SurfaceError::InvalidDelta(_))
    ));
    assert!(s.is_invalidated() && s.snapshot_after(0).is_none());
    assert!(s.spare.is_none() && s.spare_dirty.is_none());
    assert!(resized.pixels().iter().all(|p| *p == 9));
    assert_eq!(
        s.update_tiles(8, config(720), &solid_delta(&[0], 3)),
        Err(SurfaceError::Invalidated)
    );
}

#[test]
fn long_mixed_snapshot_schedule_matches_scalar_delta_state() {
    let cfg = config(540);
    let mut s = PresentationSurface::default();
    base(&mut s, cfg, 1, 0);
    let mut expected = vec![0; (cfg.width() * cfg.height()) as usize];
    let mut held: Vec<(Snapshot, Vec<u32>)> = Vec::new();
    let count = (cfg.width() as usize).div_ceil(32) * (cfg.height() as usize).div_ceil(32);
    for n in 2..=75 {
        if n % 7 == 0 {
            held.clear();
        }
        if n % 3 != 0 {
            held.push((s.snapshot_after(0).unwrap(), expected.clone()));
        }
        let mut indices = vec![n * 37 % count, (n * 19 + 7) % count, count - 1];
        indices.sort_unstable();
        indices.dedup();
        let data = solid_delta(&indices, n as u32 * 0x010203);
        media::apply_delta(cfg, &data, &mut expected).unwrap();
        s.update_tiles(n * 2, cfg, &data).unwrap();
        assert_eq!(s.snapshot_after(0).unwrap().pixels(), expected);
        for (snapshot, pixels) in &held {
            assert_eq!(snapshot.pixels(), pixels);
        }
    }
}

const RECYCLING_DENSITIES: [usize; 7] = [1, 16, 128, 512, 1020, 1021, 2040];

fn recycling_records(tiles: usize, count: usize) -> Vec<Vec<u8>> {
    (0..count)
        .map(|n| {
            // 59 is coprime to 2040: unique tiles, including the partial last row.
            let mut indices: Vec<_> = (0..tiles)
                .map(|i| (2039 + n * 31 + i * 59) % 2040)
                .collect();
            indices.sort_unstable();
            solid_delta(&indices, (n as u32 + 1) * 0x010203)
        })
        .collect()
}

#[test]
fn unique_active_without_history_skips_mask_but_starts_history_when_shared() {
    let cfg = config(540);
    let mut surface = PresentationSurface::default();
    base(&mut surface, cfg, 1, 1);
    surface.update_tiles(2, cfg, &solid_delta(&[0], 2)).unwrap();
    surface.update_tiles(3, cfg, &solid_delta(&[1], 3)).unwrap();
    assert!(surface.spare_dirty.is_none());

    let held = surface.snapshot_after(0).unwrap();
    surface.update_tiles(4, cfg, &solid_delta(&[2], 4)).unwrap();
    assert!(surface.spare_dirty.is_some());
    assert_eq!(held.pixels()[0], 2);
    assert_eq!(surface.snapshot_after(0).unwrap().pixels()[64], 4);
}

#[test]
fn malformed_unique_delta_invalidates_without_partial_pixels_or_history() {
    let cfg = config(540);
    let mut surface = PresentationSurface::default();
    base(&mut surface, cfg, 1, 7);
    let before = surface.pixels.as_ref().clone();
    let mut malformed = solid_delta(&[0], 9);
    malformed.pop();

    assert!(matches!(
        surface.update_tiles(2, cfg, &malformed),
        Err(SurfaceError::InvalidDelta(_))
    ));
    assert!(surface.is_invalidated());
    assert!(surface.spare.is_none() && surface.spare_dirty.is_none());
    assert_eq!(surface.pixels.as_ref(), before.as_slice());
}

fn recycling_trial(
    records: &[Vec<u8>],
    optimized: bool,
    hold_snapshot: bool,
) -> std::time::Duration {
    use std::{hint::black_box, time::Instant};
    let cfg = config(1080);
    let dimensions = (cfg.width() as usize, cfg.height() as usize);
    assert_eq!(dimensions, (1920, 1080));
    let mut expected = vec![0; dimensions.0 * dimensions.1];
    let mut s = PresentationSurface::default();
    base(&mut s, cfg, 1, 0);
    let original = s.pixels.as_ptr();
    let mut held = hold_snapshot.then(|| s.snapshot_after(0).unwrap());
    let mut elapsed = std::time::Duration::ZERO;
    for (i, data) in records.iter().enumerate() {
        let spare = s.spare.as_ref().map(|pixels| pixels.as_ptr());
        // Time only the update, including validation and any first-use allocation.
        let start = Instant::now();
        let result = if optimized {
            s.update_tiles(i + 2, cfg, black_box(data))
        } else {
            s.update::<SurfaceError>(i + 2, dimensions, |p| {
                media::apply_delta(cfg, black_box(data), p).map_err(SurfaceError::InvalidDelta)
            })
        };
        elapsed += start.elapsed();
        result.unwrap();
        // Compare the entire old canvas before advancing the reference; no history cache.
        if let Some(old) = &held {
            assert_eq!(old.pixels(), expected.as_slice());
            assert_eq!(old.sequence(), i + 1);
            assert_eq!(old.dimensions(), dimensions);
        }
        media::apply_delta(cfg, data, &mut expected).unwrap();
        let current = s.snapshot_after(i + 1).unwrap();
        assert_eq!(current.pixels(), expected.as_slice());
        assert_eq!(current.sequence(), i + 2);
        assert_eq!(current.dimensions(), dimensions);
        if !hold_snapshot {
            assert_eq!(current.pixels().as_ptr(), original);
        } else if optimized && i > 0 {
            assert_eq!(Some(current.pixels().as_ptr()), spare);
        }
        held = hold_snapshot.then_some(current);
    }
    elapsed
}

#[test]
fn tile_surface_recycling_density_regression() {
    for tiles in RECYCLING_DENSITIES {
        // Four updates exercise initial copy and repeated spare synchronization.
        let records = recycling_records(tiles, 4);
        for hold_snapshot in [false, true] {
            for optimized in [false, true] {
                recycling_trial(&records, optimized, hold_snapshot);
            }
        }
    }
}

#[test]
#[ignore = "opt-in generated 1080p density comparison; run with --release --ignored --nocapture"]
fn tile_surface_recycling_comparison() {
    const N: usize = 120;
    // At most 120 encoded records, two surface canvases and one reference canvas.
    // Snapshot rotation, generation, reference decode and exact checks are untimed.
    // Per-update clocks and intervening full checks affect cache state; this is not FPS.
    for tiles in RECYCLING_DENSITIES {
        let records = recycling_records(tiles, N);
        for hold_snapshot in [false, true] {
            for trial in 0..6 {
                let optimized = trial % 2 == 1;
                let elapsed = recycling_trial(&records, optimized, hold_snapshot);
                println!(
                    "TILE_SURFACE_COMPARE source=generated width=1920 height=1080 tiles_per_record={tiles} optimized={optimized} held_snapshots={} trial={} records={N} elapsed_ms={:.3} pixels_exact=all_records_and_held scope=surface_update_only elapsed=sum_per_update first_allocation=included",
                    usize::from(hold_snapshot),
                    trial + 1,
                    elapsed.as_secs_f64() * 1000.
                );
            }
        }
    }
}

#[test]
fn real_mixed_compact_records_and_dense_dirty_mask_match_reference() {
    let cfg = config(540);
    let w = cfg.width() as usize;
    let h = cfg.height() as usize;
    let mut rgb = vec![0; w * h * 3];
    let mut s = PresentationSurface::default();
    base(&mut s, cfg, 1, 0);
    let mut old = s.snapshot_after(0).unwrap();
    let mut expected = vec![0; w * h];
    // First use every supported compact representation across a real encoded
    // record. Include the last partial row and full-grid solid changes.
    for step in 0..7 {
        let mut next = rgb.clone();
        if step == 3 || step == 4 {
            for p in next.chunks_exact_mut(3) {
                p.copy_from_slice(&[step as u8, 7, 9]);
            }
        } else {
            let x0 = (step * 71) % (w - 32);
            let y0 = if step == 6 { h - 20 } else { 32 + step * 37 };
            for y in y0..(y0 + 32).min(h) {
                for x in x0..x0 + 32 {
                    let v = match step % 3 {
                        0 => ((x + y) % 3) as u8,
                        1 => (x / 16) as u8,
                        _ => (x * 17 + y * 19) as u8,
                    };
                    next[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&[
                        v,
                        v ^ 91,
                        v ^ 17,
                    ]);
                }
            }
        }
        let mut data = Vec::new();
        assert_eq!(
            media::encode_delta(cfg, &rgb, &next, &mut data, media::MAX_DELTA_BYTES),
            Ok(media::Delta::Encoded)
        );
        let old_pixels = expected.clone();
        media::apply_delta(cfg, &data, &mut expected).unwrap();
        s.update_tiles(step + 2, cfg, &data).unwrap();
        assert_eq!(old.pixels(), old_pixels);
        old = s.snapshot_after(0).unwrap();
        assert_eq!(old.pixels(), expected);
        rgb = next;
    }
}

#[test]
fn eight_independent_surfaces_preserve_snapshots_across_density_boundaries() {
    let config = config(540);
    let width = config.width() as usize;
    let height = config.height() as usize;
    let count = width.div_ceil(32) * height.div_ceil(32);
    let mut states: Vec<_> = (0..8)
        .map(|slot| {
            let mut surface = PresentationSurface::default();
            let value = slot as u32 + 1;
            base(&mut surface, config, 1, value);
            let snapshot = surface.snapshot_after(0).unwrap();
            (surface, vec![value; width * height], snapshot)
        })
        .collect();
    for (step, density) in [1, 16, count / 2, count / 2 + 1, count, 1]
        .into_iter()
        .enumerate()
    {
        for (slot, (surface, reference, held)) in states.iter_mut().enumerate() {
            let before = reference.clone();
            let mut indices: Vec<_> = (0..density)
                .map(|i| (i + step * 23 + slot * 7) % count)
                .collect();
            indices.sort_unstable();
            let value = 0x10000 + (step as u32) * 256 + slot as u32;
            let data = solid_delta(&indices, value);
            media::apply_delta(config, &data, reference).unwrap();
            surface.update_tiles(2 + step, config, &data).unwrap();
            assert_eq!(held.pixels(), before.as_slice());
            let new = surface.snapshot_after(0).unwrap();
            assert_eq!(new.pixels(), reference.as_slice());
            *held = new;
        }
    }
}
