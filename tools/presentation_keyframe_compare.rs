//! Standalone comparison. Copy into a scratch directory with exact
//! before.rs and after.rs presentation modules (see BUILD-VALIDATION.md).
#[path = "before.rs"]
mod before;
#[path = "after.rs"]
mod after;

use std::{hint::black_box, time::Instant};

macro_rules! workload {
    ($module:ident, $label:literal, $trial:expr) => {{
        let mut surface = $module::PresentationSurface::default();
        let extent = 1920 * 1080;
        surface
            .update_keyframe::<$module::SurfaceError>(1, (1920, 1080), |pixels| {
                pixels.resize(extent, 1);
                Ok(())
            })
            .unwrap();
        let start = Instant::now();
        let mut copied = 0usize;
        for sequence in 2..=121 {
            let held = surface.snapshot_after(sequence - 2).unwrap();
            surface
                .update_keyframe::<$module::SurfaceError>(sequence, (1920, 1080), |pixels| {
                    copied += pixels.len() * size_of::<u32>();
                    pixels.resize(extent, 0);
                    pixels.fill(sequence as u32);
                    black_box(&pixels[..]);
                    Ok(())
                })
                .unwrap();
            assert_eq!(held.pixels()[extent / 2], (sequence - 1) as u32);
            black_box(held.pixels());
        }
        let elapsed = start.elapsed();
        println!(
            "PRESENTATION_COPY_COMPARE version={} trial={} frames=120 old_canvas_bytes={} elapsed_ms={:.3} scope=generated_full_keyframe_surface_only",
            $label,
            $trial,
            copied,
            elapsed.as_secs_f64() * 1000.
        );
    }};
}

#[test]
#[ignore = "explicit isolated full-keyframe surface microbenchmark"]
fn compare() {
    for (i, new) in [false, true, true, false, false, true].into_iter().enumerate() {
        if new {
            workload!(after, "new", i + 1)
        } else {
            workload!(before, "old", i + 1)
        }
    }
}
