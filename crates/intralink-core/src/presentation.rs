//! Immutable, bounded presentation snapshots of an ordered decoded canvas.
use crate::{
    desktop::VideoConfig,
    media::{DeltaError, DirtyTiles, ValidatedDelta},
};
use std::{fmt, sync::Arc};

const MAX_WIDTH: usize = 1920;
const MAX_HEIGHT: usize = 1080;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceError {
    InvalidMetadata,
    InvalidPixelCount,
    InvalidDelta(DeltaError),
    Invalidated,
}

impl fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetadata => f.write_str("Invalid or out-of-order presentation metadata"),
            Self::InvalidPixelCount => {
                f.write_str("Decoded pixel count does not match the surface")
            }
            Self::InvalidDelta(error) => {
                write!(f, "Invalid absolute tile delta: {error:?}")
            }
            Self::Invalidated => {
                f.write_str("Presentation surface was invalidated by a decode failure")
            }
        }
    }
}

impl std::error::Error for SurfaceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Metadata {
    sequence: usize,
    dimensions: (usize, usize),
}

/// A snapshot may outlive the surface lock; its pixels never change.
#[derive(Debug)]
pub struct Snapshot {
    metadata: Metadata,
    pixels: Arc<Vec<u32>>,
}

impl Snapshot {
    pub fn sequence(&self) -> usize {
        self.metadata.sequence
    }
    pub fn dimensions(&self) -> (usize, usize) {
        self.metadata.dimensions
    }
    pub fn pixels(&self) -> &[u32] {
        self.pixels.as_slice()
    }
}

/// One ordered decoder owns this surface. The presenter may hold one transient
/// snapshot while drawing. Copy-on-write occurs only if such a snapshot still
/// shares the current canvas when the next update begins.
#[derive(Debug, Default)]
pub struct PresentationSurface {
    metadata: Option<Metadata>,
    pixels: Arc<Vec<u32>>,
    // At most one retired allocation; never writable while a snapshot owns it.
    spare: Option<Arc<Vec<u32>>>,
    // Some only if every difference from the spare is tracked at this geometry.
    spare_dirty: Option<DirtyTiles>,
    invalidated: bool,
}

impl PresentationSurface {
    /// Apply a fully validated, ordered record. Gaps are allowed for repeat
    /// records. An actual decode failure invalidates this stream until restart.
    pub fn update<E: From<SurfaceError>>(
        &mut self,
        sequence: usize,
        dimensions: (usize, usize),
        decode: impl FnOnce(&mut Vec<u32>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.update_inner(sequence, dimensions, false, decode)
    }

    /// Only a separately validated complete keyframe may change geometry.
    /// Its decoder must replace every pixel without reading the old canvas.
    pub fn update_keyframe<E: From<SurfaceError>>(
        &mut self,
        sequence: usize,
        dimensions: (usize, usize),
        decode: impl FnOnce(&mut Vec<u32>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.update_inner(sequence, dimensions, true, decode)
    }

    fn update_inner<E: From<SurfaceError>>(
        &mut self,
        sequence: usize,
        dimensions: (usize, usize),
        keyframe: bool,
        decode: impl FnOnce(&mut Vec<u32>) -> Result<(), E>,
    ) -> Result<(), E> {
        if self.invalidated {
            return Err(SurfaceError::Invalidated.into());
        }
        let (width, height) = dimensions;
        if sequence == 0
            || !(1..=MAX_WIDTH).contains(&width)
            || !(1..=MAX_HEIGHT).contains(&height)
            || self.metadata.is_some_and(|old| {
                sequence <= old.sequence || (!keyframe && dimensions != old.dimensions)
            })
        {
            return Err(SurfaceError::InvalidMetadata.into());
        }
        // Generic decoders and full keyframes have no bounded change-set proof.
        self.spare_dirty = None;
        if keyframe && Arc::strong_count(&self.pixels) != 1 {
            // Reclaim at most one previous allocation after its last external
            // snapshot is released. Do not copy, read or mutate held pixels.
            let reusable = self.spare.take().filter(|old| {
                Arc::strong_count(old) == 1 && old.capacity() <= MAX_WIDTH * MAX_HEIGHT
            });
            let replacement = reusable.unwrap_or_else(|| Arc::new(Vec::new()));
            let retired = std::mem::replace(&mut self.pixels, replacement);
            if retired.capacity() <= MAX_WIDTH * MAX_HEIGHT {
                self.spare = Some(retired);
            }
        }
        let pixels = Arc::make_mut(&mut self.pixels);
        self.metadata = None;
        // A partial failed decode is never made available to the presenter.
        self.invalidated = true;
        if let Err(error) = decode(pixels) {
            self.spare = None;
            return Err(error);
        }
        if pixels.len() != width * height {
            self.spare = None;
            return Err(SurfaceError::InvalidPixelCount.into());
        }
        self.metadata = Some(Metadata {
            sequence,
            dimensions,
        });
        self.invalidated = false;
        Ok(())
    }

    /// Apply an absolute tile record in order. Once the retired allocation is
    /// released, synchronize only the union of tiles changed since its base.
    /// Generic updates and geometry changes invalidate this proof.
    pub fn update_tiles(
        &mut self,
        sequence: usize,
        config: VideoConfig,
        data: &[u8],
    ) -> Result<(), SurfaceError> {
        if self.invalidated {
            return Err(SurfaceError::Invalidated);
        }
        let dimensions = (config.width() as usize, config.height() as usize);
        let Some(previous) = self.metadata else {
            return Err(SurfaceError::InvalidMetadata);
        };
        if sequence <= previous.sequence || previous.dimensions != dimensions {
            return Err(SurfaceError::InvalidMetadata);
        }
        self.metadata = None;
        self.invalidated = true;
        let result = self.apply_tiles(config, data);
        if let Err(error) = result {
            self.spare = None;
            self.spare_dirty = None;
            return Err(error);
        }
        self.metadata = Some(Metadata {
            sequence,
            dimensions,
        });
        self.invalidated = false;
        Ok(())
    }

    fn apply_tiles(&mut self, config: VideoConfig, data: &[u8]) -> Result<(), SurfaceError> {
        let active_shared = Arc::strong_count(&self.pixels) != 1;
        let needs_dirty = active_shared || self.spare_dirty.is_some();
        let delta = if needs_dirty {
            ValidatedDelta::new(config, data)
        } else {
            ValidatedDelta::new_without_dirty(config, data)
        }
        .map_err(SurfaceError::InvalidDelta)?;
        let extent = (config.width() * config.height()) as usize;
        if self.pixels.len() != extent {
            return Err(SurfaceError::InvalidPixelCount);
        }
        if active_shared {
            let dirty = delta
                .dirty()
                .expect("Shared active canvas requires dirty history");
            let changes = self.spare_dirty.take();
            let reusable = self.spare.take().filter(|old| {
                Arc::strong_count(old) == 1 && old.capacity() <= MAX_WIDTH * MAX_HEIGHT
            });
            let replacement = if let Some(mut spare) = reusable {
                let target = Arc::get_mut(&mut spare).expect("Released private spare");
                if let Some(changes) = changes.filter(|_| target.len() == extent) {
                    changes.synchronize(config, &self.pixels, target);
                } else {
                    target.clone_from(&self.pixels);
                }
                spare
            } else {
                Arc::new(self.pixels.as_ref().clone())
            };
            let retired = std::mem::replace(&mut self.pixels, replacement);
            if retired.capacity() <= MAX_WIDTH * MAX_HEIGHT {
                self.spare = Some(retired);
                self.spare_dirty = Some(dirty);
            }
        } else if let Some(changes) = &mut self.spare_dirty {
            changes.union(
                delta
                    .dirty()
                    .expect("Tracked spare history requires dirty history"),
            );
        }
        let pixels = Arc::get_mut(&mut self.pixels).expect("Private active canvas");
        delta.apply(pixels).map_err(SurfaceError::InvalidDelta)
    }

    pub fn is_invalidated(&self) -> bool {
        self.invalidated
    }

    /// Skip already-presented sequences without acquiring another Arc reference.
    pub fn snapshot_after(&self, sequence: usize) -> Option<Snapshot> {
        let metadata = self.metadata.filter(|meta| meta.sequence > sequence)?;
        Some(Snapshot {
            metadata,
            pixels: self.pixels.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(
        surface: &mut PresentationSurface,
        sequence: usize,
        value: u32,
    ) -> Result<(), SurfaceError> {
        surface.update(sequence, (2, 2), |pixels| {
            pixels.resize(4, 0);
            pixels.fill(value);
            Ok(())
        })
    }

    #[test]
    fn adaptive_keyframe_replaces_geometry_without_mutating_old_snapshot() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 7).unwrap();
        let old = surface.snapshot_after(0).unwrap();
        assert_eq!(
            surface
                .update::<SurfaceError>(2, (3, 2), |_| panic!("Geometry change without keyframe")),
            Err(SurfaceError::InvalidMetadata)
        );
        surface
            .update_keyframe::<SurfaceError>(2, (3, 2), |pixels| {
                pixels.resize(6, 9);
                Ok(())
            })
            .unwrap();
        let new = surface.snapshot_after(1).unwrap();
        assert_eq!(new.dimensions(), (3, 2));
        assert_eq!(new.pixels(), &[9; 6]);
        assert_eq!(old.pixels(), &[7; 4]);
        assert_eq!(
            surface.update_keyframe::<SurfaceError>(2, (2, 2), |_| panic!("Repeated sequence")),
            Err(SurfaceError::InvalidMetadata)
        );
    }

    #[test]
    fn same_geometry_keyframe_never_copies_a_held_snapshot() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 7).unwrap();
        let old = surface.snapshot_after(0).unwrap();
        surface
            .update_keyframe::<SurfaceError>(2, (2, 2), |pixels| {
                assert!(pixels.is_empty(), "Obsolete pixels were copied");
                pixels.resize(4, 9);
                Ok(())
            })
            .unwrap();
        assert_eq!(old.pixels(), &[7; 4]);
        assert_eq!(surface.snapshot_after(1).unwrap().pixels(), &[9; 4]);
        let failure = surface.update_keyframe::<SurfaceError>(3, (2, 2), |pixels| {
            pixels.resize(4, 11);
            Err(SurfaceError::InvalidPixelCount)
        });
        assert_eq!(failure, Err(SurfaceError::InvalidPixelCount));
        assert!(surface.is_invalidated() && surface.snapshot_after(0).is_none());
        assert_eq!(old.pixels(), &[7; 4]);
    }

    #[test]
    fn full_keyframes_recycle_one_released_snapshot_allocation() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 7).unwrap();
        let first = surface.snapshot_after(0).unwrap();
        let original = first.pixels().as_ptr();
        surface
            .update_keyframe::<SurfaceError>(2, (2, 2), |pixels| {
                assert!(pixels.is_empty());
                pixels.resize(4, 8);
                Ok(())
            })
            .unwrap();
        let second = surface.snapshot_after(1).unwrap();
        let second_ptr = second.pixels().as_ptr();
        assert_eq!(first.pixels(), &[7; 4]);
        drop(first);
        surface
            .update_keyframe::<SurfaceError>(3, (2, 2), |pixels| {
                assert_eq!(pixels.as_ptr(), original);
                pixels.resize(4, 0);
                pixels.fill(9);
                Ok(())
            })
            .unwrap();
        assert_eq!(second.pixels(), &[8; 4]);
        let third = surface.snapshot_after(2).unwrap();
        drop(second);
        surface
            .update_keyframe::<SurfaceError>(4, (2, 2), |pixels| {
                assert_eq!(pixels.as_ptr(), second_ptr);
                pixels.fill(10);
                Ok(())
            })
            .unwrap();
        assert_eq!(third.pixels(), &[9; 4]);
        assert_eq!(surface.snapshot_after(3).unwrap().pixels(), &[10; 4]);
    }

    #[test]
    fn multiple_held_snapshots_and_failed_keyframes_never_reuse_live_pixels() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 1).unwrap();
        let first = surface.snapshot_after(0).unwrap();
        surface
            .update_keyframe::<SurfaceError>(2, (2, 2), |pixels| {
                pixels.resize(4, 2);
                Ok(())
            })
            .unwrap();
        let second = surface.snapshot_after(1).unwrap();
        surface
            .update_keyframe::<SurfaceError>(3, (3, 2), |pixels| {
                assert!(pixels.is_empty());
                pixels.resize(6, 3);
                Ok(())
            })
            .unwrap();
        let third = surface.snapshot_after(2).unwrap();
        assert_eq!(first.pixels(), &[1; 4]);
        assert_eq!(second.pixels(), &[2; 4]);
        drop(second);
        let failure = surface.update_keyframe::<SurfaceError>(4, (3, 2), |pixels| {
            pixels.resize(6, 0);
            pixels.fill(4);
            Err(SurfaceError::InvalidPixelCount)
        });
        assert_eq!(failure, Err(SurfaceError::InvalidPixelCount));
        assert!(surface.spare.is_none());
        assert!(surface.is_invalidated());
        assert!(surface.snapshot_after(0).is_none());
        assert_eq!(third.pixels(), &[3; 6]);
        assert_eq!(first.pixels(), &[1; 4]);
    }

    #[test]
    fn unshared_full_keyframe_reuses_allocation() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 7).unwrap();
        let before = surface.snapshot_after(0).unwrap().pixels().as_ptr();
        surface
            .update_keyframe::<SurfaceError>(2, (2, 2), |pixels| {
                pixels.resize(4, 0);
                pixels.fill(9);
                Ok(())
            })
            .unwrap();
        let after = surface.snapshot_after(1).unwrap();
        assert_eq!(after.pixels().as_ptr(), before);
        assert_eq!(after.pixels(), &[9; 4]);
    }

    #[test]
    fn allocation_is_reused_when_no_snapshot_is_held() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 1).unwrap();
        let before = surface.snapshot_after(0).unwrap().pixels().as_ptr();
        fill(&mut surface, 2, 2).unwrap();
        let after = surface.snapshot_after(1).unwrap();
        assert_eq!(after.pixels().as_ptr(), before);
        assert_eq!(after.pixels(), &[2; 4]);
    }

    #[test]
    fn concurrent_presentation_keeps_immutable_pixels() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 10).unwrap();
        let old = surface.snapshot_after(0).unwrap();
        surface
            .update::<SurfaceError>(3, (2, 2), |pixels| {
                pixels[0] = 20;
                Ok(())
            })
            .unwrap();
        let new = surface.snapshot_after(1).unwrap();
        assert_eq!(old.pixels(), &[10; 4]);
        assert_eq!(new.pixels(), &[20, 10, 10, 10]);
        assert_eq!(new.sequence(), 3);
        assert_eq!(new.dimensions(), (2, 2));
        assert_ne!(old.pixels().as_ptr(), new.pixels().as_ptr());
    }

    #[test]
    fn unchanged_or_older_sequence_never_creates_a_snapshot() {
        let mut surface = PresentationSurface::default();
        assert!(surface.snapshot_after(0).is_none());
        fill(&mut surface, 1, 1).unwrap();
        assert!(surface.snapshot_after(1).is_none());
        assert!(surface.snapshot_after(2).is_none());
        assert_eq!(fill(&mut surface, 1, 2), Err(SurfaceError::InvalidMetadata));
        assert_eq!(surface.snapshot_after(0).unwrap().pixels(), &[1; 4]);
    }

    #[test]
    fn invalid_geometry_is_rejected_before_decoding() {
        let mut surface = PresentationSurface::default();
        for dimensions in [
            (0, 2),
            (2, 0),
            (1921, 1080),
            (1920, 1081),
            (usize::MAX, usize::MAX),
        ] {
            assert_eq!(
                surface.update::<SurfaceError>(1, dimensions, |_| panic!("Invalid geometry")),
                Err(SurfaceError::InvalidMetadata)
            );
        }
        fill(&mut surface, 1, 1).unwrap();
        assert_eq!(
            surface.update::<SurfaceError>(2, (4, 1), |_| panic!("Geometry changed")),
            Err(SurfaceError::InvalidMetadata)
        );
    }

    #[test]
    fn failed_decode_poisoning_preserves_old_snapshot_but_hides_partial_update() {
        let mut surface = PresentationSurface::default();
        fill(&mut surface, 1, 1).unwrap();
        let old = surface.snapshot_after(0).unwrap();
        let failure = surface.update(2, (2, 2), |pixels| {
            pixels[0] = 3;
            Err(SurfaceError::InvalidPixelCount)
        });
        assert_eq!(failure, Err(SurfaceError::InvalidPixelCount));
        assert!(surface.snapshot_after(0).is_none());
        assert!(surface.is_invalidated());
        assert_eq!(old.pixels(), &[1; 4]);
        assert_eq!(fill(&mut surface, 3, 3), Err(SurfaceError::Invalidated));
    }

    #[test]
    fn short_decode_cannot_be_published() {
        let mut surface = PresentationSurface::default();
        assert_eq!(
            surface.update::<SurfaceError>(1, (2, 2), |pixels| {
                pixels.push(1);
                Ok(())
            }),
            Err(SurfaceError::InvalidPixelCount)
        );
        assert!(surface.snapshot_after(0).is_none());
    }
}

#[cfg(test)]
#[path = "presentation_tile_tests.rs"]
mod tile_tests;
