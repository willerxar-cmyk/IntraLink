//! Optional local visual worker. No native input, capture, network or grant.
//! A latest-only atomic mailbox prevents drawing from delaying input ACKs.
use crate::geometry::DisplayObservation;
use intralink_core::{
    input::Event,
    input_cue::{ArrivalGate, CueAction},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use xcb::x;

#[path = "entry_portal_native.rs"]
mod native;
pub(super) const DURATION_MS: u64 = 220;
const FRAME_MS: u64 = 16;
const LEASE_MS: u64 = 350;
const PAYLOAD_BITS: u32 = 34;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortalStyle {
    #[default]
    Off,
    Full,
    Reduced,
}
impl PortalStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Full => "FULL",
            Self::Reduced => "REDUCED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Arrival,
    Departure,
}

struct Shared {
    start: Instant,
    pulse: AtomicU64,
    message: AtomicU64,
    live: AtomicBool,
}
impl Shared {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    fn permitted(&self) -> bool {
        self.live.load(Ordering::Acquire)
            && self
                .now()
                .saturating_sub(self.pulse.load(Ordering::Acquire))
                <= LEASE_MS
    }
}
fn encode(ms: u64, action: CueAction) -> Option<u64> {
    let (tag, x, y) = match action {
        CueAction::None => return None,
        CueAction::Hide => (0, 0, 0),
        CueAction::Arrive(x, y) => (1, x, y),
        CueAction::Released(x, y) => (2, x, y),
    };
    Some(
        (ms.min((1u64 << 30) - 1) << PAYLOAD_BITS)
            | (tag << 32)
            | (u64::from(x) << 16)
            | u64::from(y),
    )
}
fn decode(value: u64) -> Option<(u64, Phase, u16, u16)> {
    let phase = match (value >> 32) & 3 {
        1 => Phase::Arrival,
        2 => Phase::Departure,
        _ => return None,
    };
    Some((
        value >> PAYLOAD_BITS,
        phase,
        (value >> 16) as u16,
        value as u16,
    ))
}

/// Only constructed for an explicitly approved bound native input session.
/// Drop revokes the worker immediately, without waiting for X server I/O.
pub(crate) struct Portal {
    shared: Arc<Shared>,
    gate: ArrivalGate,
}
impl Portal {
    pub(crate) fn start(
        style: PortalStyle,
        display: String,
        observed: DisplayObservation,
        stop: x::Window,
    ) -> Option<Self> {
        if style == PortalStyle::Off {
            return None;
        }
        let shared = Arc::new(Shared {
            start: Instant::now(),
            pulse: AtomicU64::new(0),
            message: AtomicU64::new(0),
            live: AtomicBool::new(true),
        });
        let worker = shared.clone();
        match thread::Builder::new()
            .name("intralink-x11-entry-cue".into())
            .spawn(move || {
                let result = render(&worker, style, &display, observed, stop);
                worker.live.store(false, Ordering::Release);
                if let Err(error) = result {
                    eprintln!("Optional X11 entry cue disabled: {error:#}");
                }
            }) {
            Ok(_) => Some(Self {
                shared,
                gate: ArrivalGate::default(),
            }),
            Err(error) => {
                eprintln!("Optional X11 cue worker unavailable: {error}");
                None
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn fixture_latest(&self) -> Option<(Phase, u16, u16)> {
        decode(self.shared.message.load(Ordering::Acquire)).map(|(_, phase, x, y)| (phase, x, y))
    }

    pub(crate) fn pulse(&self) {
        self.shared
            .pulse
            .store(self.shared.now(), Ordering::Release);
    }
    /// The ordered native state has already committed this record. This
    /// method performs no X11 I/O, allocation or wait.
    pub(crate) fn accepted(&mut self, event: Event) {
        let action = self.gate.accepted(event);
        if let Some(message) = encode(self.shared.now(), action) {
            self.shared.message.store(message, Ordering::Release);
        }
    }
}
impl Drop for Portal {
    fn drop(&mut self) {
        self.shared.live.store(false, Ordering::Release);
    }
}

fn render(
    shared: &Shared,
    style: PortalStyle,
    display: &str,
    observed: DisplayObservation,
    stop: x::Window,
) -> anyhow::Result<()> {
    let mut surface = native::Surface::open(display, observed, stop)?;
    let mut previous = 0;
    while shared.permitted() {
        let message = shared.message.load(Ordering::Acquire);
        let changed = message != previous;
        previous = message;
        if let Some((started, phase, x, y)) = decode(message) {
            let age = shared.now().saturating_sub(started);
            if age < DURATION_MS {
                if changed {
                    surface.verify()?;
                }
                // Never replay an expired effect. Check revocation again
                // immediately before mapping/updating the visual surface.
                if shared.permitted() && shared.message.load(Ordering::Acquire) == message {
                    surface.frame(style, phase, (x, y), age, || {
                        shared.permitted()
                            && shared.now().saturating_sub(started) < DURATION_MS
                            && shared.message.load(Ordering::Acquire) == message
                    })?;
                } else {
                    surface.hide()?;
                }
            } else {
                surface.hide()?;
            }
        } else {
            surface.hide()?;
        }
        thread::sleep(Duration::from_millis(FRAME_MS));
    }
    surface.hide()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_message_roundtrips_coordinates_and_never_queues() {
        assert_eq!(encode(7, CueAction::None), None);
        let a = encode(13, CueAction::Arrive(0, 65535)).unwrap();
        assert_eq!(decode(a), Some((13, Phase::Arrival, 0, 65535)));
        let b = encode(14, CueAction::Released(65535, 0)).unwrap();
        assert_eq!(decode(b), Some((14, Phase::Departure, 65535, 0)));
        assert_eq!(decode(encode(15, CueAction::Hide).unwrap()), None);
    }
    #[test]
    fn lease_is_not_renewed_by_visual_messages() {
        let shared = Shared {
            start: Instant::now() - Duration::from_millis(LEASE_MS + 1),
            pulse: AtomicU64::new(0),
            message: AtomicU64::new(0),
            live: AtomicBool::new(true),
        };
        shared.message.store(
            encode(shared.now(), CueAction::Arrive(5, 6)).unwrap(),
            Ordering::Release,
        );
        assert!(!shared.permitted());
        shared.pulse.store(shared.now(), Ordering::Release);
        assert!(shared.permitted());
        shared.live.store(false, Ordering::Release);
        assert!(!shared.permitted());
    }
}
