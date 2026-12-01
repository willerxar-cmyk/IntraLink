//! Standalone Compact snapshot adapter for revisions with direct canvas rows.
//! Keep the tile shape identical to media.rs; never modify a frozen snapshot.
use super::TILE_EDGE;

#[derive(Clone, Copy)]
pub(super) struct Tile {
    pub(super) x: usize,
    pub(super) y: usize,
    pub(super) width: usize,
    pub(super) height: usize,
}

pub(super) fn verify_direct_rows(decode: fn(Tile, &[u8], &mut [u32], usize) -> bool) {
    let stride = TILE_EDGE + 11;
    const SENTINEL: u32 = 0xA5A5A5A5;
    let palette = [0x115BE9, 0x593103];
    for height in 1..=TILE_EDGE {
        let tile = Tile {
            x: 3,
            y: 2,
            width: TILE_EDGE,
            height,
        };
        let mut data = vec![2, 17, 91, 233, 89, 49, 3];
        data.extend((0..height * 4).map(|i| (i * 73 + height) as u8));
        let mut actual = vec![SENTINEL; stride * (height + 4)];
        let mut expected = actual.clone();
        let start = tile.y * stride + tile.x;
        let end = start + (height - 1) * stride + tile.width;
        if height >= 8 {
            for y in 0..height {
                for x in 0..tile.width {
                    let i = y * tile.width + x;
                    let index = (data[7 + i / 8] >> (7 - i % 8)) & 1;
                    expected[start + y * stride + x] = palette[usize::from(index)];
                }
            }
        }
        assert_eq!(
            decode(tile, &data, &mut actual[start..end], stride),
            height >= 8,
        );
        assert_eq!(actual, expected);
    }
    println!("COMPACT_SNAPSHOT_DIRECT_ROWS_PASS heights=32 exact_neighbors=true");
}
