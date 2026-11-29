//! Standalone comparison of full-keyframe surface allocation ownership.
//! Copy exact baseline and candidate presentation modules as before.rs/after.rs.
#[path = "after.rs"]
mod after;
#[path = "before.rs"]
mod before;
use std::{hint::black_box, time::Instant};

macro_rules! workload {
    ($module:ident,$label:literal,$trial:expr) => {{
        let mut surface=$module::PresentationSurface::default();
        let extent=1920*1080;
        surface.update_keyframe::<$module::SurfaceError>(1,(1920,1080),|pixels|{
            pixels.resize(extent,1); Ok(())
        }).unwrap();
        let mut held=surface.snapshot_after(0).unwrap();
        let start=Instant::now();
        let mut empty=0usize;
        let mut reused=0usize;
        for sequence in 2..=241 {
            surface.update_keyframe::<$module::SurfaceError>(sequence,(1920,1080),|pixels|{
                if pixels.is_empty(){empty+=1;}
                else {assert_eq!(pixels.len(),extent);reused+=1;}
                pixels.resize(extent,0);
                pixels.fill(sequence as u32);
                black_box(&pixels[..]);
                Ok(())
            }).unwrap();
            assert_eq!(held.pixels()[extent/2],(sequence-1) as u32);
            black_box(held.pixels());
            held=surface.snapshot_after(sequence-1).unwrap();
        }
        assert_eq!(empty+reused,240);
        println!("RETIRED_CANVAS_COMPARE version={} trial={} frames=240 empty_at_entry={} initialized_reused={} elapsed_ms={:.3} scope=full_keyframe_surface_only",
            $label,$trial,empty,reused,start.elapsed().as_secs_f64()*1000.);
    }}
}
#[test]
#[ignore = "standalone generated full-keyframe allocation comparison"]
fn compare() {
    for (i, new) in [false, true, true, false, false, true]
        .into_iter()
        .enumerate()
    {
        if new {
            workload!(after, "new", i + 1)
        } else {
            workload!(before, "old", i + 1)
        }
    }
}
