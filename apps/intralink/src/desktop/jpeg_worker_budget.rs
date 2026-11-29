//! Shared additional JPEG worker budget for desktop encode and decode.
//! Reservations never wait; persistent workers hold their reservation until
//! joined, and transient decode workers release theirs after each frame.
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

static EXTRA: AtomicUsize = AtomicUsize::new(0);
static CPUS: OnceLock<usize> = OnceLock::new();

pub(crate) struct Permit(usize);

impl Permit {
    pub(crate) fn acquire(count: usize) -> Option<Self> {
        let cpus = *CPUS.get_or_init(|| thread::available_parallelism().map_or(1, |n| n.get()));
        let budget = cpus.saturating_sub(1).min(12);
        EXTRA
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                used.checked_add(count).filter(|&next| next <= budget)
            })
            .ok()?;
        Some(Self(count))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        EXTRA.fetch_sub(self.0, Ordering::AcqRel);
    }
}
