//! Compare exact baseline and candidate Compact palette validation+decode.
//! Build with rustc --edition=2024 -O -D warnings in a fresh directory
//! containing before.rs and after.rs copied from the qualified revisions.
use std::{hint::black_box, time::Instant};
const RAW: u8 = 0;
const TILE_EDGE: usize = 32;
fn rgb32(rgb: &[u8]) -> u32 {
    u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2])
}
#[cfg(any(before_direct_rows, after_direct_rows))]
mod compact_snapshot_geometry;
#[cfg(any(before_direct_rows, after_direct_rows))]
use compact_snapshot_geometry::{Tile, verify_direct_rows};

#[path = "after.rs"]
mod after;
#[path = "before.rs"]
mod before;
fn main() {
    #[cfg(before_repeated_rows)]
    let _ = before::try_decode_repeated_palette_rows;
    #[cfg(after_repeated_rows)]
    let _ = after::try_decode_repeated_palette_rows;
    #[cfg(before_direct_rows)]
    verify_direct_rows(before::try_decode_one_bit_rows);
    #[cfg(after_direct_rows)]
    verify_direct_rows(after::try_decode_one_bit_rows);
    for count in [2usize, 3, 4, 5, 8, 16] {
        let rgb: Vec<u8> = (0..1024)
            .flat_map(|i| {
                let color = i % count;
                [color as u8, (color * 7) as u8, (color * 13) as u8]
            })
            .collect();
        let mut encoded = Vec::new();
        let mut new = Vec::new();
        let mode = before::encode(&rgb, &mut encoded, 3072).unwrap();
        assert_eq!(mode, before::PALETTE);
        assert_eq!(after::encode(&rgb, &mut new, 3072), Some(mode));
        assert_eq!(new, encoded);
        let expected: Vec<_> = rgb.chunks_exact(3).map(rgb32).collect();
        for (i, optimized) in [false, true, true, false, false, true]
            .into_iter()
            .enumerate()
        {
            let mut pixels = [0u32; 1024];
            let start = Instant::now();
            for _ in 0..30_000 {
                let data = black_box(&encoded);
                if optimized {
                    assert_eq!(after::validate(mode, data, 1024), Some(data.len()));
                    after::decode(mode, data, &mut pixels);
                } else {
                    assert_eq!(before::validate(mode, data, 1024), Some(data.len()));
                    before::decode(mode, data, &mut pixels);
                }
                black_box(&pixels);
            }
            assert_eq!(&pixels[..], &expected);
            println!(
                "PALETTE_COMPARE colors={count} optimized={optimized} trial={} tiles=30000 elapsed_ms={:.3} bytes_exact=true pixels_exact=true",
                i + 1,
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
}
