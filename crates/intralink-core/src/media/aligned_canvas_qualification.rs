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
    pub(super) fn try_new(len: usize, value: u32) -> Option<Self> {
        let words = len.checked_add(PAD_WORDS)?;
        let mut storage = Vec::new();
        storage.try_reserve_exact(words).ok()?;
        storage.resize(words, GUARD);
        let misalignment = storage.as_ptr() as usize % ALIGNMENT;
        let start = ((ALIGNMENT - misalignment) % ALIGNMENT) / std::mem::size_of::<u32>();
        storage[start..start + len].fill(value);
        let canvas = Self {
            storage,
            start,
            len,
        };
        canvas.check();
        Some(canvas)
    }

    pub(super) fn try_from_pixels(pixels: &[u32]) -> Option<Self> {
        let mut canvas = Self::try_new(pixels.len(), 0)?;
        canvas.as_mut_slice().copy_from_slice(pixels);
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
            run_long_with_canvas(workload, 5, PREPARED_BATCH, false),
            run_long_with_canvas(workload, 5, PREPARED_BATCH, true)
        );
    }
}

#[test]
#[ignore = "explicit generated local endurance with owned aligned canvas"]
fn compact_generated_aligned_endurance_release() {
    for workload in WORKLOADS {
        run_long_with_canvas(workload, LONG_FRAMES, PREPARED_BATCH, true);
    }
}
