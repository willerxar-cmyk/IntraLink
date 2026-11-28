//! Pure local transition cue policy. Call only after accepted native input.
use crate::input::Event;

#[derive(Default)]
pub struct ArrivalGate {
    pending: bool,
    active: bool,
    last_position: Option<(u16, u16)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueAction {
    None,
    Hide,
    Arrive(u16, u16),
    Released(u16, u16),
}

impl ArrivalGate {
    /// Called only after the native input sink accepts the ordered record.
    /// Heartbeats do not consume an arrival; any other input cancels it.
    pub fn accepted(&mut self, event: Event) -> CueAction {
        match event {
            Event::Activate => {
                *self = Self {
                    active: true,
                    pending: true,
                    last_position: None,
                };
                CueAction::Hide
            }
            Event::Deactivate => {
                let at = self.last_position.take().filter(|_| self.active);
                *self = Self::default();
                at.map_or(CueAction::Hide, |(x, y)| CueAction::Released(x, y))
            }
            Event::End => {
                *self = Self::default();
                CueAction::Hide
            }
            Event::Heartbeat => CueAction::None,
            Event::Move { x, y } if self.active => {
                self.last_position = Some((x, y));
                if std::mem::take(&mut self.pending) {
                    CueAction::Arrive(x, y)
                } else {
                    CueAction::None
                }
            }
            _ => {
                self.pending = false;
                CueAction::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Key};
    #[test]
    fn accepted_transition_is_one_shot_and_non_motion_cancels_arrival() {
        let mut gate = ArrivalGate::default();
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Heartbeat), CueAction::None);
        assert_eq!(
            gate.accepted(Event::Key {
                key: Key::new(4).unwrap(),
                down: true
            }),
            CueAction::None
        );
        assert_eq!(gate.accepted(Event::Move { x: 1, y: 2 }), CueAction::None);
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Released(1, 2));
        assert_eq!(gate.accepted(Event::Activate), CueAction::Hide);
        assert_eq!(
            gate.accepted(Event::Move { x: 3, y: 4 }),
            CueAction::Arrive(3, 4)
        );
        assert_eq!(
            gate.accepted(Event::Button {
                button: Button::Left,
                down: true
            }),
            CueAction::None
        );
        assert_eq!(gate.accepted(Event::Move { x: 5, y: 6 }), CueAction::None);
        assert_eq!(gate.accepted(Event::Deactivate), CueAction::Released(5, 6));
        assert_eq!(gate.accepted(Event::End), CueAction::Hide);
        assert_eq!(gate.accepted(Event::Move { x: 7, y: 8 }), CueAction::None);
    }
}
