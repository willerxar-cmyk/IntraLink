//! Ordered native X11 event admission and local-only click mapping.
use super::{
    canvas::{self, Action, Click},
    gate::TargetRegion,
};
use anyhow::Result;
use intralink_core::{
    input::{Button, Event},
    overview::{self, Rect},
};
use intralink_input_x11::{Pad, PadEvent, Poll};

pub(super) const SIZE: (usize, usize) = (overview::WIDTH, overview::HEIGHT);

/// The native pixmap samples the even pixels of the shared 2x canvas.
/// Project the exact set of displayed content pixels, not an approximate fit.
pub(super) fn project(rect: Rect) -> Option<Rect> {
    let x = rect.x.div_ceil(2);
    let y = rect.y.div_ceil(2);
    let right = (rect.x + rect.w).div_ceil(2);
    let bottom = (rect.y + rect.h).div_ceil(2);
    (right >= x + 2 && bottom >= y + 2 && right <= SIZE.0 && bottom <= SIZE.1).then_some(Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

pub(super) fn point(x: u16, y: u16) -> (usize, usize) {
    let scale = |value: u16, n: usize| (usize::from(value) * (n - 1) + 32767) / 65535;
    (scale(x, SIZE.0), scale(y, SIZE.1))
}
pub(super) fn position(pad: &Pad) -> Option<(usize, usize)> {
    pad.position().map(|(x, y)| point(x, y))
}
pub(super) fn chrome_point(p: (usize, usize)) -> Option<(usize, usize)> {
    canvas::map_window(SIZE, (p.0 as f32, p.1 as f32))
}

fn motion(event: &PadEvent) -> bool {
    matches!(event, PadEvent::Input(Event::Move { .. }))
}
pub(super) fn inside_motion(poll: &Poll, region: TargetRegion) -> bool {
    poll.ready
        && !poll.closed
        && !poll.interrupted
        && poll.events.iter().all(|event| match event {
            PadEvent::Input(Event::Move { x, y }) => {
                canvas::normalized(region.rect, point(*x, *y)).is_some()
            }
            _ => false,
        })
}

/// Validate the entire batch before queuing any event. A short exit and
/// re-entry into content, or a reserved local action, invalidates the batch.
pub(super) fn payload(poll: &Poll, region: TargetRegion) -> Option<Vec<Event>> {
    if !poll.ready || poll.closed || poll.interrupted {
        return None;
    }
    poll.events
        .iter()
        .map(|event| match *event {
            PadEvent::Input(Event::Move { x, y }) => {
                let (x, y) = canvas::normalized(region.rect, point(x, y))?;
                Some(Event::Move { x, y })
            }
            PadEvent::Input(
                event @ (Event::Key { .. } | Event::Button { .. } | Event::Wheel { .. }),
            ) => Some(event),
            _ => None,
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Gesture {
    click: Click,
    point: Option<(usize, usize)>,
    left: bool,
    primed: bool,
}
impl Gesture {
    /// All UI actions need an observed neutral state followed by a complete
    /// down/up on the same painted control. No mixed remote event batch.
    pub fn action(
        &mut self,
        poll: &Poll,
        pad: &Pad,
        hit: impl Fn((usize, usize)) -> Option<Action>,
    ) -> Result<Option<Action>> {
        if !poll.ready
            || poll.interrupted
            || poll.closed
            || poll.events.iter().any(|e| {
                !motion(e)
                    && !matches!(
                        e,
                        PadEvent::Input(Event::Button {
                            button: Button::Left,
                            ..
                        })
                    )
            })
        {
            *self = Self::default();
            return Ok(None);
        }
        if !self.primed {
            if poll.events.iter().all(motion) && pad.neutral()? {
                self.primed = true;
                self.point = position(pad);
                self.click.step(true, false, None);
            }
            return Ok(None);
        }
        let mut action = None;
        for event in &poll.events {
            match *event {
                PadEvent::Input(Event::Move { x, y }) => self.point = Some(point(x, y)),
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down,
                }) => self.left = down,
                _ => unreachable!("batch prechecked"),
            }
            if let Some(next) = self.click.step(true, self.left, self.point.and_then(&hit)) {
                if action.is_some() {
                    *self = Self::default();
                    return Ok(None);
                }
                action = Some(next);
            }
        }
        self.point = position(pad);
        if action.is_some() {
            let valid = pad.neutral()?;
            *self = Self::default();
            return Ok(action.filter(|_| valid));
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::display_geometry::Display;
    fn region() -> TargetRegion {
        TargetRegion {
            rect: Rect {
                x: 200,
                y: 140,
                w: 300,
                h: 200,
            },
            display: Display {
                width: 1920,
                height: 1080,
                scale: 100,
                rotation: 0,
            },
            video: None,
            video_epoch: 0,
            binding: None,
            window: SIZE,
        }
    }
    fn moved(x: usize, y: usize) -> PadEvent {
        let scale = |v: usize, n: usize| ((v * 65535 + (n - 1) / 2) / (n - 1)) as u16;
        PadEvent::Input(Event::Move {
            x: scale(x, SIZE.0),
            y: scale(y, SIZE.1),
        })
    }
    #[test]
    fn projection_matches_even_native_samples_and_endpoints() {
        let source = Rect {
            x: 201,
            y: 203,
            w: 511,
            h: 433,
        };
        let r = project(source).unwrap();
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                assert_eq!(r.contains(x, y), source.contains(x * 2, y * 2));
            }
        }
        for x in 0..SIZE.0 {
            let PadEvent::Input(Event::Move { x: n, y }) = moved(x, 0) else {
                unreachable!()
            };
            assert_eq!(point(n, y), (x, 0));
        }
        assert_eq!(canvas::normalized(r, (r.x, r.y)), Some((0, 0)));
        assert_eq!(
            canvas::normalized(r, (r.x + r.w - 1, r.y + r.h - 1)),
            Some((65535, 65535))
        );
    }
    #[test]
    fn ordered_batch_rejects_short_content_exit_and_local_actions() {
        let r = region();
        let mut p = Poll {
            ready: true,
            events: vec![
                moved(200, 140),
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down: true,
                }),
                moved(499, 339),
                PadEvent::Input(Event::Button {
                    button: Button::Left,
                    down: false,
                }),
            ],
            ..Poll::default()
        };
        assert_eq!(
            payload(&p, r).unwrap(),
            vec![
                Event::Move { x: 0, y: 0 },
                Event::Button {
                    button: Button::Left,
                    down: true
                },
                Event::Move { x: 65535, y: 65535 },
                Event::Button {
                    button: Button::Left,
                    down: false
                }
            ]
        );
        assert!(!inside_motion(&p, r));
        p.events.insert(2, moved(199, 140));
        assert!(payload(&p, r).is_none());
        p.events = vec![moved(200, 140), PadEvent::Local, moved(499, 339)];
        assert!(payload(&p, r).is_none());
        p.events = vec![moved(200, 140), moved(499, 339)];
        assert!(inside_motion(&p, r));
        p.interrupted = true;
        assert!(payload(&p, r).is_none());
    }
}
