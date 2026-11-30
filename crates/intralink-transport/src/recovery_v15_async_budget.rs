//! Test-only live copied-payload accounting across asynchronous ownership.
use anyhow::{Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, Debug)]
pub(super) struct ByteBudget {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    limit: usize,
    live: AtomicUsize,
    peak: AtomicUsize,
}

pub(super) struct ByteLease {
    inner: Arc<Inner>,
    bytes: usize,
}

impl ByteBudget {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            inner: Arc::new(Inner {
                limit,
                live: AtomicUsize::new(0),
                peak: AtomicUsize::new(0),
            }),
        }
    }

    /// Reserve before allocating a copied fragment, not after enqueue.
    pub(super) fn reserve(&self, bytes: usize) -> Result<ByteLease> {
        ensure!(bytes != 0, "Empty copied payload reservation");
        let previous = self
            .inner
            .live
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |live| {
                live.checked_add(bytes)
                    .filter(|&next| next <= self.inner.limit)
            })
            .map_err(|_| anyhow::anyhow!("Copied payload budget exceeded"))?;
        self.inner
            .peak
            .fetch_max(previous + bytes, Ordering::AcqRel);
        Ok(ByteLease {
            inner: Arc::clone(&self.inner),
            bytes,
        })
    }

    pub(super) fn live(&self) -> usize {
        self.inner.live.load(Ordering::Acquire)
    }

    pub(super) fn peak(&self) -> usize {
        self.inner.peak.load(Ordering::Acquire)
    }
}

impl Drop for ByteLease {
    fn drop(&mut self) {
        let previous = self.inner.live.fetch_sub(self.bytes, Ordering::AcqRel);
        debug_assert!(previous >= self.bytes);
    }
}
