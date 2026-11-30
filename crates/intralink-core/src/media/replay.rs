//! A completely validated absolute tile delta and its bounded change set.
//! A plan borrows the immutable input; no caller can forge a validated mask.
use super::*;

// Largest supported desktop canvas: 60 columns by 34 rows of 32px tiles.
const WORDS: usize = (1920usize.div_ceil(TILE_EDGE) * 1080usize.div_ceil(TILE_EDGE)).div_ceil(64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DirtyTiles([u64; WORDS]);

impl DirtyTiles {
    fn insert(&mut self, index: usize) {
        self.0[index / 64] |= 1 << (index % 64);
    }

    pub(crate) fn union(&mut self, other: Self) {
        for (left, right) in self.0.iter_mut().zip(other.0) {
            *left |= right;
        }
    }

    /// A released spare is known to differ only in these tiles. Copy the
    /// current absolute pixels, not historical compressed payloads.
    pub(crate) fn synchronize(self, config: VideoConfig, current: &[u32], spare: &mut [u32]) {
        let grid = Grid::new(config);
        debug_assert_eq!(current.len(), grid.pixels());
        debug_assert_eq!(spare.len(), grid.pixels());
        // Many dirty regions make a contiguous copy preferable.
        if self
            .0
            .iter()
            .map(|x| x.count_ones() as usize)
            .sum::<usize>()
            > grid.count / 2
        {
            spare.copy_from_slice(current);
            return;
        }
        for (word, bits) in self.0.into_iter().enumerate() {
            let mut remaining = bits;
            while remaining != 0 {
                let bit = remaining.trailing_zeros() as usize;
                remaining &= remaining - 1;
                let index = word * 64 + bit;
                debug_assert!(index < grid.count);
                let tile = grid.tile(index);
                for row in tile.y..tile.y + tile.height {
                    let start = row * grid.width + tile.x;
                    spare[start..start + tile.width]
                        .copy_from_slice(&current[start..start + tile.width]);
                }
            }
        }
    }
}

pub(crate) struct ValidatedDelta<'a> {
    config: VideoConfig,
    data: &'a [u8],
    dirty: Option<DirtyTiles>,
}

impl<'a> ValidatedDelta<'a> {
    pub(crate) fn new(config: VideoConfig, data: &'a [u8]) -> Result<Self, DeltaError> {
        let mut dirty = DirtyTiles([0; WORDS]);
        let columns = (config.width() as usize).div_ceil(TILE_EDGE);
        validate(config, data, |tile, _, _| {
            dirty.insert(tile.y / TILE_EDGE * columns + tile.x / TILE_EDGE);
        })?;
        Ok(Self {
            config,
            data,
            dirty: Some(dirty),
        })
    }

    pub(crate) fn new_without_dirty(
        config: VideoConfig,
        data: &'a [u8],
    ) -> Result<Self, DeltaError> {
        validate(config, data, |_, _, _| {})?;
        Ok(Self {
            config,
            data,
            dirty: None,
        })
    }

    pub(crate) fn dirty(&self) -> Option<DirtyTiles> {
        self.dirty
    }

    pub(crate) fn apply(&self, pixels: &mut [u32]) -> Result<(), DeltaError> {
        let grid = Grid::new(self.config);
        if pixels.len() != grid.pixels() {
            return Err(DeltaError::Dimensions);
        }
        apply_validated(
            grid,
            self.config.mode().supports_compact(),
            TILE_TAG,
            self.data,
            pixels,
        )
    }
}

fn validate(
    config: VideoConfig,
    data: &[u8],
    visit: impl FnMut(Tile, u8, &[u8]),
) -> Result<(), DeltaError> {
    if !config.mode().supports_tiles() {
        return Err(DeltaError::Mode);
    }
    let grid = Grid::new(config);
    walk(
        grid,
        config.mode().supports_compact(),
        TILE_TAG,
        data,
        visit,
    )?;
    Ok(())
}
