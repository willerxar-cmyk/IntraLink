//! One process-wide reservation, with independent stop tokens for an
//! explicitly selected combined app session. No additional vault writer.
use anyhow::{Context, Result, ensure};
use std::sync::Mutex;
use tokio::sync::watch;

struct SharedStops {
    screen: watch::Sender<bool>,
    canvas: watch::Sender<bool>,
}

struct Active {
    id: i64,
    running: bool,
    stop: watch::Sender<bool>,
    shared: Option<SharedStops>,
}

struct State {
    next: i64,
    active: Option<Active>,
}

#[derive(Clone, Copy)]
pub(crate) enum AppLane {
    Screen,
    Canvas,
}

pub(crate) struct Registry(Mutex<State>);
impl Registry {
    pub const fn new() -> Self {
        Self(Mutex::new(State {
            next: 1,
            active: None,
        }))
    }

    pub fn reserve(&self) -> Result<i64> {
        self.reserve_kind(false)
    }

    pub fn reserve_shared(&self) -> Result<i64> {
        self.reserve_kind(true)
    }

    fn reserve_kind(&self, shared: bool) -> Result<i64> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Session registry unavailable"))?;
        ensure!(state.active.is_none(), "Another session is active");
        let id = state.next;
        state.next = id.checked_add(1).context("Session identifiers exhausted")?;
        state.active = Some(Active {
            id,
            running: false,
            stop: watch::channel(false).0,
            shared: shared.then(|| SharedStops {
                screen: watch::channel(false).0,
                canvas: watch::channel(false).0,
            }),
        });
        Ok(id)
    }

    fn claim_kind(&self, id: i64, shared: bool) -> Result<(Lease<'_>, Option<LaneStops>)> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Session registry unavailable"))?;
        let active = state
            .active
            .as_mut()
            .context("Session canceled or not reserved")?;
        ensure!(
            active.id == id && !active.running && active.shared.is_some() == shared,
            "Invalid session reservation or capability kind"
        );
        active.running = true;
        let lanes = active.shared.as_ref().map(|lanes| LaneStops {
            screen: lanes.screen.subscribe(),
            canvas: lanes.canvas.subscribe(),
        });
        Ok((
            Lease {
                registry: self,
                id,
                stop: active.stop.subscribe(),
            },
            lanes,
        ))
    }

    pub fn claim(&self, id: i64) -> Result<Lease<'_>> {
        self.claim_kind(id, false).map(|(lease, _)| lease)
    }

    pub fn claim_shared(&self, id: i64) -> Result<SharedLease<'_>> {
        let (owner, lanes) = self.claim_kind(id, true)?;
        Ok(SharedLease {
            owner,
            lanes: lanes.context("Missing combined stop tokens")?,
        })
    }

    pub fn cancel(&self, id: i64) {
        if let Ok(mut state) = self.0.lock()
            && let Some(active) = state.active.as_ref()
            && active.id == id
        {
            if active.running {
                active.stop.send_replace(true);
                if let Some(lanes) = &active.shared {
                    lanes.screen.send_replace(true);
                    lanes.canvas.send_replace(true);
                }
            } else {
                state.active = None;
            }
        }
    }

    pub fn cancel_lane(&self, id: i64, lane: AppLane) {
        if let Ok(state) = self.0.lock()
            && let Some(active) = state.active.as_ref()
            && active.id == id
            && let Some(lanes) = &active.shared
        {
            match lane {
                AppLane::Screen => lanes.screen.send_replace(true),
                AppLane::Canvas => lanes.canvas.send_replace(true),
            };
        }
    }
}

pub(crate) struct Lease<'a> {
    registry: &'a Registry,
    id: i64,
    pub(super) stop: watch::Receiver<bool>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.registry.0.lock()
            && state.active.as_ref().is_some_and(|a| a.id == self.id)
        {
            state.active = None;
        }
    }
}

pub(crate) struct LaneStops {
    pub screen: watch::Receiver<bool>,
    pub canvas: watch::Receiver<bool>,
}

pub(crate) struct SharedLease<'a> {
    pub owner: Lease<'a>,
    pub lanes: LaneStops,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_reservations_are_typed_and_lane_stops_are_irreversible() -> Result<()> {
        let registry = Registry::new();
        let first = registry.reserve_shared()?;
        assert!(registry.reserve().is_err() && registry.claim(first).is_err());
        registry.cancel_lane(first, AppLane::Canvas);
        let shared = registry.claim_shared(first)?;
        assert!(!*shared.lanes.screen.borrow() && *shared.lanes.canvas.borrow());
        assert!(!*shared.owner.stop.borrow());
        assert!(registry.claim_shared(first).is_err());
        registry.cancel_lane(first, AppLane::Screen);
        assert!(*shared.lanes.screen.borrow());
        assert!(!*shared.owner.stop.borrow());
        assert!(registry.reserve().is_err());
        drop(shared);
        let next = registry.reserve_shared()?;
        registry.cancel_lane(first, AppLane::Canvas);
        let shared = registry.claim_shared(next)?;
        assert!(!*shared.lanes.canvas.borrow());
        registry.cancel(next);
        assert!(*shared.owner.stop.borrow());
        assert!(*shared.lanes.screen.borrow() && *shared.lanes.canvas.borrow());
        drop(shared);
        let single = registry.reserve()?;
        assert!(registry.claim_shared(single).is_err());
        registry.cancel_lane(single, AppLane::Screen);
        let lease = registry.claim(single)?;
        assert!(!*lease.stop.borrow());
        Ok(())
    }
}
