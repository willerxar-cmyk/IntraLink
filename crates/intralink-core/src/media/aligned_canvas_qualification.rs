//! Owned aligned canvas for generated local codec qualification only.
use super::*;

const ALIGNMENT: usize = 64;
const PAD_WORDS: usize = ALIGNMENT / std::mem::size_of::<u32>() - 1;
const GUARD: u32 = 0xA5A5_A5A5;

// A normal Vec owns the allocation. The exposed slice is a bounded,
// aligned subrange; no custom allocator or unsafe conversion is needed.
pub(super) struct AlignedCanvas {
    storage: Vec<u32>,
    start: usize,
    len: usize,
}

impl AlignedCanvas {
    fn reserve_aligned(len: usize) -> Option<(Vec<u32>, usize, usize)> {
        let words = len.checked_add(PAD_WORDS)?;
        let mut storage = Vec::new();
        storage.try_reserve_exact(words).ok()?;
        let misalignment = storage.as_ptr() as usize % ALIGNMENT;
        let start = ((ALIGNMENT - misalignment) % ALIGNMENT) / std::mem::size_of::<u32>();
        Some((storage, start, words))
    }

    pub(super) fn try_new(len: usize, value: u32) -> Option<Self> {
        let (mut storage, start, words) = Self::reserve_aligned(len)?;
        // Initialize each word once: leading guard, useful pixels, trailing guard.
        // Exact reservation ensures these safe operations cannot reallocate.
        storage.resize(start, GUARD);
        storage.resize(start + len, value);
        storage.resize(words, GUARD);
        let canvas = Self {
            storage,
            start,
            len,
        };
        canvas.check();
        Some(canvas)
    }

    pub(super) fn try_from_pixels(pixels: &[u32]) -> Option<Self> {
        let len = pixels.len();
        let (mut storage, start, words) = Self::reserve_aligned(len)?;
        storage.resize(start, GUARD);
        storage.extend_from_slice(pixels);
        storage.resize(words, GUARD);
        let canvas = Self {
            storage,
            start,
            len,
        };
        canvas.check();
        Some(canvas)
    }

    pub(super) fn as_slice(&self) -> &[u32] {
        &self.storage[self.start..self.start + self.len]
    }

    pub(super) fn as_mut_slice(&mut self) -> &mut [u32] {
        &mut self.storage[self.start..self.start + self.len]
    }

    pub(super) fn capacity(&self) -> usize {
        self.storage.capacity()
    }

    #[cfg(test)]
    fn try_resize(&mut self, len: usize, value: u32) -> Option<()> {
        // Preserve the old buffer on overflow or allocation failure.
        if len > self.storage.len() - self.start {
            let mut replacement = Self::try_new(len, value)?;
            replacement.as_mut_slice()[..self.len].copy_from_slice(self.as_slice());
            *self = replacement;
        } else {
            let end = self.start + len;
            if len > self.len {
                self.storage[self.start + self.len..end].fill(value);
            }
            self.storage[end..].fill(GUARD);
            self.len = len;
        }
        self.check();
        Some(())
    }

    pub(super) fn check(&self) {
        assert_eq!(self.as_slice().as_ptr() as usize % ALIGNMENT, 0);
        assert!(self.storage[..self.start].iter().all(|&p| p == GUARD));
        assert!(
            self.storage[self.start + self.len..]
                .iter()
                .all(|&p| p == GUARD)
        );
        assert!(self.storage.len() >= self.start + self.len);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum AlignedKeyframeError {
    Codec(DeltaError),
    Allocation,
}

// Generated-data qualification only. Keep the existing public Vec API
// unchanged. Validate the complete keyframe before allocating or mutating;
// a valid same-size keyframe overwrites the already aligned surface.
pub(super) fn apply_aligned_keyframe(
    cfg: VideoConfig,
    data: &[u8],
    canvas: &mut Option<AlignedCanvas>,
) -> Result<(), AlignedKeyframeError> {
    if !cfg.mode().supports_compact() {
        return Err(AlignedKeyframeError::Codec(DeltaError::Mode));
    }
    let grid = Grid::new(cfg);
    walk(grid, true, LOSSLESS_KEYFRAME_TAG, data, |_, _, _| {})
        .map_err(AlignedKeyframeError::Codec)?;
    if let Some(target) = canvas.as_mut()
        && target.len == grid.pixels()
    {
        apply_validated(
            grid,
            true,
            LOSSLESS_KEYFRAME_TAG,
            data,
            target.as_mut_slice(),
        )
        .map_err(AlignedKeyframeError::Codec)?;
        target.check();
    } else {
        // A complete keyframe never needs to copy obsolete pixels.
        let mut replacement =
            AlignedCanvas::try_new(grid.pixels(), 0).ok_or(AlignedKeyframeError::Allocation)?;
        apply_validated(
            grid,
            true,
            LOSSLESS_KEYFRAME_TAG,
            data,
            replacement.as_mut_slice(),
        )
        .map_err(AlignedKeyframeError::Codec)?;
        replacement.check();
        *canvas = Some(replacement);
    }
    Ok(())
}

fn generated_keyframe(cfg: VideoConfig, phase: u8, scene: Scene) -> (Vec<u8>, Vec<u8>) {
    let grid = Grid::new(cfg);
    let initial = vec![0; grid.pixels() * 3];
    let mut rgb = initial.clone();
    generate(grid, &initial, &mut rgb, scene, phase);
    let mut encoded = Vec::with_capacity(MAX_DELTA_BYTES);
    assert!(encode_keyframe(cfg, &rgb, &mut encoded, MAX_DELTA_BYTES).unwrap());
    (rgb, encoded)
}

#[test]
fn direct_aligned_keyframes_preserve_pixels_allocation_and_geometry() {
    let small = VideoConfig::new(540, 60, 75, 120)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let mut actual = None;
    let mut reference = Vec::new();
    for cfg in [small, config(), config(), small, small] {
        let old = actual
            .as_ref()
            .map(|c: &AlignedCanvas| (c.len, c.as_slice().as_ptr(), c.capacity()));
        let (rgb, encoded) = generated_keyframe(cfg, 91, Scene::DensePalette);
        apply_keyframe(cfg, &encoded, &mut reference).unwrap();
        apply_aligned_keyframe(cfg, &encoded, &mut actual).unwrap();
        let target = actual.as_ref().unwrap();
        exact_pixels(&rgb, target.as_slice());
        assert_eq!(target.as_slice(), reference);
        target.check();
        if let Some((len, ptr, cap)) = old
            && len == target.len
        {
            assert_eq!(target.as_slice().as_ptr(), ptr);
            assert_eq!(target.capacity(), cap);
        }
    }
}

#[test]
fn direct_aligned_keyframe_rejection_preserves_prior_canvas() {
    let cfg = VideoConfig::new(540, 60, 75, 120)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let (_, encoded) = generated_keyframe(cfg, 7, Scene::DensePalette);
    let mut actual = None;
    // A rejected empty record must not allocate the initial canvas.
    assert!(apply_aligned_keyframe(cfg, &[], &mut actual).is_err());
    assert!(actual.is_none());
    apply_aligned_keyframe(cfg, &encoded, &mut actual).unwrap();
    let target = actual.as_ref().unwrap();
    let before = target.as_slice().to_vec();
    let ptr = target.as_slice().as_ptr();
    let capacity = target.capacity();
    // Ordinary local malformed-record tests: truncation and wrong geometry.
    for (geometry, record) in [
        (cfg, &encoded[..encoded.len() - 1]),
        (config(), encoded.as_slice()),
    ] {
        let mut reference = before.clone();
        let expected = apply_keyframe(geometry, record, &mut reference);
        assert!(expected.is_err());
        assert_eq!(
            apply_aligned_keyframe(geometry, record, &mut actual),
            expected.map_err(AlignedKeyframeError::Codec)
        );
        let target = actual.as_ref().unwrap();
        assert_eq!(target.as_slice(), before);
        assert_eq!(target.as_slice().as_ptr(), ptr);
        assert_eq!(target.capacity(), capacity);
        target.check();
    }
}

#[test]
fn direct_aligned_endurance_preserves_corpus() {
    for workload in WORKLOADS {
        assert_eq!(
            run_long_with_canvas(workload, 5, PREPARED_BATCH, CanvasMode::CopyAligned),
            run_long_with_canvas(workload, 5, PREPARED_BATCH, CanvasMode::DirectAligned)
        );
    }
}

#[test]
#[ignore = "explicit local generated direct aligned canvas endurance"]
fn compact_generated_direct_aligned_endurance_release() {
    for workload in WORKLOADS {
        run_long_with_canvas(
            workload,
            LONG_FRAMES,
            PREPARED_BATCH,
            CanvasMode::DirectAligned,
        );
    }
}

#[test]
#[ignore = "explicit generated initial keyframe timing, rotated same-binary arms"]
fn compact_aligned_keyframe_initialization_matrix() {
    let cfg = config();
    let modes = [
        CanvasMode::Plain,
        CanvasMode::CopyAligned,
        CanvasMode::DirectAligned,
    ];
    for scene in [
        Scene::Ui,
        Scene::DensePalette,
        Scene::DenseVariedPalette,
        Scene::DenseRuns,
    ] {
        let (rgb, encoded) = generated_keyframe(cfg, 71, scene);
        let mut samples: [Vec<Duration>; 3] = std::array::from_fn(|_| Vec::with_capacity(24));
        for round in 0..24 {
            for step in 0..3 {
                let arm = (round + step) % 3;
                let start = Instant::now();
                let canvas =
                    EnduranceCanvas::decode_initial_keyframe(cfg, black_box(&encoded), modes[arm]);
                samples[arm].push(start.elapsed());
                exact_pixels(&rgb, canvas.as_slice());
                canvas.check();
                if arm != 0 {
                    assert_eq!(canvas.as_slice().as_ptr() as usize % ALIGNMENT, 0);
                }
            }
        }
        for (mode, times) in modes.into_iter().zip(&mut samples) {
            times.sort_unstable();
            let total: Duration = times.iter().sum();
            println!(
                "COMPACT_KEYFRAME_INIT scene={scene:?} mode={mode:?} samples={} total_ms={:.3} median_ms={:.3} max_ms={:.3} checked_pixels={} exact_pixels=true",
                times.len(),
                millis(total),
                (millis(times[11]) + millis(times[12])) / 2.0,
                millis(*times.last().unwrap()),
                times.len() * Grid::new(cfg).pixels()
            );
        }
    }
}

#[test]
fn aligned_canvas_preserves_exact_resize_history_and_guards() {
    for len in [0, 1, 15, 16, 17, 63, 64, 65, 1023, 1024] {
        let source: Vec<u32> = (0..len as u32).map(|n| n ^ 0x37).collect();
        let mut actual = AlignedCanvas::try_from_pixels(&source).unwrap();
        let mut expected = source;
        for wanted in [len + 1, len + 32, len / 2, 0, 16, 31, 128, 7] {
            actual.try_resize(wanted, 0x31).unwrap();
            expected.resize(wanted, 0x31);
            assert_eq!(actual.as_slice(), expected);
            actual.check();
            assert!(actual.try_resize(usize::MAX, 0).is_none());
            assert_eq!(actual.as_slice(), expected);
            actual.check();
        }
    }
    assert!(AlignedCanvas::try_new(usize::MAX, 0).is_none());
}

#[test]
fn aligned_canvas_long_geometry_and_mutation_are_exact() {
    let n = Grid::new(config()).pixels();
    let mut canvas = AlignedCanvas::try_new(n, 0).unwrap();
    assert!(canvas.capacity() >= n + PAD_WORDS);
    canvas.as_mut_slice()[0] = 17;
    canvas.as_mut_slice()[n - 1] = 91;
    canvas.check();
    assert_eq!(canvas.as_slice()[0], 17);
    assert_eq!(canvas.as_slice()[n - 1], 91);
    canvas.try_resize(n + 17, 23).unwrap();
    assert_eq!(canvas.as_slice()[0], 17);
    assert_eq!(canvas.as_slice()[n - 1], 91);
    assert!(canvas.as_slice()[n..].iter().all(|&p| p == 23));
    canvas.try_resize(n, 0).unwrap();
    canvas.check();
}

#[test]
fn aligned_canvas_endurance_preserves_corpus() {
    for workload in WORKLOADS {
        assert_eq!(
            run_long_with_canvas(workload, 5, PREPARED_BATCH, CanvasMode::Plain),
            run_long_with_canvas(workload, 5, PREPARED_BATCH, CanvasMode::CopyAligned)
        );
    }
}

#[test]
#[ignore = "explicit generated local endurance with owned aligned canvas"]
fn compact_generated_aligned_endurance_release() {
    for workload in WORKLOADS {
        run_long_with_canvas(
            workload,
            LONG_FRAMES,
            PREPARED_BATCH,
            CanvasMode::CopyAligned,
        );
    }
}

#[path = "aligned_initialization_qualification.rs"]
mod aligned_initialization_qualification;
