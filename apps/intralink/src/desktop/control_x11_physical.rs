//! Explicit fullscreen X11 physical-edge preview. The owned surface is
//! required throughout; core pointer displacement is not raw mouse motion.
//! Reuse pinned input lanes and the same topology/ACK ownership barriers.
use super::*;
use intralink_core::{
    input::Event,
    physical_edge::{EdgeDetector, PhysicalScreen},
    screen_topology::{Topology, Transfer},
    virtual_pointer::{Motion, VirtualPointer},
};
use spatial::PhysicalReview;
#[path = "control_x11_physical_panel.rs"]
mod panel;
use panel::{ArmGesture, Panel};

const SESSION: Duration = Duration::from_secs(300);
const ARM: Duration = Duration::from_secs(60);
const MOTION_GAP: Duration = Duration::from_millis(100);

fn slot(entries: &[Entry], id: u8) -> Result<&Slot> {
    let index = usize::from(id)
        .checked_sub(1)
        .context("BASE has no input lane")?;
    entries
        .get(index)
        .and_then(|e| e.input.slot.as_ref())
        .context("Missing reviewed input lane")
}
fn parent_open(parent: &mut Window) -> Result<bool> {
    Ok(!parent.poll()?.closed)
}
fn motions_only(poll: &Poll) -> bool {
    poll.ready
        && !poll.interrupted
        && !poll.closed
        && poll
            .events
            .iter()
            .all(|e| matches!(e, PadEvent::Input(Event::Move { .. })))
}
fn normal_event(event: PadEvent) -> bool {
    matches!(
        event,
        PadEvent::Input(
            Event::Move { .. } | Event::Key { .. } | Event::Button { .. } | Event::Wheel { .. }
        )
    )
}

struct Barrier<'a> {
    review: &'a PhysicalReview,
    entries: &'a [Entry],
    parent: &'a mut Window,
    window: &'a mut Window,
    point: (i32, i32),
}
impl Barrier<'_> {
    fn check(&mut self) -> Result<()> {
        ensure!(
            self.review.valid(self.entries) && parent_open(self.parent)?,
            "Reviewed input or parent ended"
        );
        self.window.verify_physical_observation()?;
        let poll = self.window.poll()?;
        let screen = self.window.physical_screen()?;
        ensure!(
            motions_only(&poll)
                && self.window.physical_position() == Some(self.point)
                && self.window.neutral()?
                && poll.events.iter().all(|e| match e {
                    PadEvent::Input(Event::Move { x, y }) =>
                        screen.from_normalized(*x, *y) == self.point,
                    _ => false,
                }),
            "Physical source changed during handoff"
        );
        Ok(())
    }
    async fn ack(&mut self, id: u8, event: Event) -> Result<()> {
        self.check()?;
        let slot = slot(self.entries, id)?;
        let (tx, mut rx) = oneshot::channel();
        slot.pulse()?;
        slot.queue(event, Some(tx))?;
        let deadline = tokio::time::Instant::now() + INTERACTIVE_BUDGET;
        loop {
            self.check()?;
            slot.pulse()?;
            tokio::select! {
                result=&mut rx=>{
                    result.context("Physical handoff ACK lost")?;
                    self.check()?;
                    return Ok(())
                }
                _=tokio::time::sleep_until(deadline)=>anyhow::bail!("Physical handoff ACK deadline"),
                _=sleep(TICK)=>{}
            }
        }
    }
}

struct MotionBatch {
    payload: Vec<Event>,
    crossing: Option<Transfer>,
    last: (i32, i32),
}
fn translate(
    cursor: &mut VirtualPointer,
    topology: &Topology,
    source: (Display, PhysicalScreen),
    previous: (i32, i32),
    events: &[PadEvent],
    neutral: bool,
    now: Duration,
) -> Result<MotionBatch> {
    let (base, screen) = source;
    ensure!(
        events.iter().copied().all(normal_event),
        "Unsupported physical event"
    );
    let neutral = neutral
        && events
            .iter()
            .all(|e| matches!(e, PadEvent::Input(Event::Move { .. })));
    let mut result = MotionBatch {
        payload: Vec::with_capacity(events.len()),
        crossing: None,
        last: previous,
    };
    for event in events {
        match *event {
            PadEvent::Input(Event::Move { x, y }) => {
                let point = screen.from_normalized(x, y);
                let delta = (point.0 - result.last.0, point.1 - result.last.1);
                result.last = point;
                if delta == (0, 0) {
                    continue;
                }
                match cursor
                    .motion(topology, base, delta, neutral, now)
                    .context("Invalid physical motion")?
                {
                    Motion::Move { x, y } => result.payload.push(Event::Move { x, y }),
                    Motion::Cross(t) => {
                        result.crossing = Some(t);
                        break;
                    }
                }
            }
            PadEvent::Input(event) => result.payload.push(event),
            _ => unreachable!("prechecked physical batch"),
        }
    }
    Ok(result)
}
fn center(screen: PhysicalScreen) -> (i32, i32) {
    (
        i32::from(screen.size().0) / 2,
        i32::from(screen.size().1) / 2,
    )
}
fn recenter_needed(screen: PhysicalScreen, point: (i32, i32)) -> bool {
    let c = center(screen);
    point.0.abs_diff(c.0) > u32::from(screen.size().0) / 4
        || point.1.abs_diff(c.1) > u32::from(screen.size().1) / 4
}

struct Physical<'a> {
    review: &'a PhysicalReview,
    topology: Topology,
    screen: PhysicalScreen,
    started: Instant,
    armed: Option<Instant>,
    detector: EdgeDetector,
    owner: Option<VirtualPointer>,
    previous: Option<(i32, i32)>,
    last_poll: Option<Instant>,
    gesture: ArmGesture,
    panel: Panel,
    stop_reason: Option<&'static str>,
}
impl Physical<'_> {
    fn stop(&mut self, reason: &'static str) -> Result<bool> {
        self.stop_reason = Some(reason);
        Ok(false)
    }
    fn id(&self) -> u8 {
        self.owner.as_ref().map_or(0, VirtualPointer::id)
    }
    async fn transfer(
        &mut self,
        entries: &[Entry],
        parent: &mut Window,
        window: &mut Window,
        t: Transfer,
    ) -> Result<()> {
        let point = window
            .physical_position()
            .context("Missing physical pointer at handoff")?;
        let old = self.id();
        ensure!(t.target != old, "Physical transfer to current owner");
        {
            let mut barrier = Barrier {
                review: self.review,
                entries,
                parent,
                window,
                point,
            };
            if old != 0 {
                barrier.ack(old, Event::Deactivate).await?;
                self.owner = None;
            }
            if t.target != 0 {
                barrier.ack(t.target, Event::Activate).await?;
                barrier
                    .ack(t.target, Event::Move { x: t.x, y: t.y })
                    .await?;
            }
        }
        if t.target == 0 {
            let at = self.screen.from_normalized(t.x, t.y);
            window.warp_physical_neutral(at)?;
            self.previous = Some(at);
            self.detector.reset();
            self.armed = Some(Instant::now());
        } else {
            self.owner = Some(
                VirtualPointer::enter(&self.topology, t, self.started.elapsed())
                    .context("Invalid acknowledged entry")?,
            );
            let at = center(self.screen);
            window.warp_physical_neutral(at)?;
            self.previous = Some(at);
        }
        self.panel.transition(t);
        // The ACK barrier is deliberately allowed its own bounded budget.
        self.last_poll = Some(Instant::now());
        Ok(())
    }

    async fn step(
        &mut self,
        entries: &[Entry],
        parent: &mut Window,
        window: &mut Window,
        names: &[&str],
    ) -> Result<bool> {
        if self.started.elapsed() >= SESSION {
            return self.stop("KVM SESSION EXPIRED / INPUT SAFE");
        }
        if !parent_open(parent)? {
            return self.stop("PARENT WORKSPACE CLOSED / INPUT SAFE");
        }
        ensure!(
            self.review.valid(entries),
            "Reviewed input lane changed; stop physical KVM"
        );
        let poll = window.poll()?;
        if poll.closed {
            if let Some(reason) = poll.stop_reason {
                eprintln!("Physical X11 surface stopped: {reason}");
            }
            return self.stop("KVM SURFACE CLOSED / INPUT SAFE");
        }
        if poll
            .events
            .iter()
            .any(|e| matches!(e, PadEvent::Local | PadEvent::Select(_)))
        {
            return self.stop("KVM RELEASED LOCALLY / INPUT SAFE");
        }
        if self.armed.is_some() && (!poll.ready || poll.interrupted) {
            return self.stop("KVM LOST FOCUS OR VISIBILITY / INPUT SAFE");
        }
        if self.owner.is_some() && self.last_poll.is_some_and(|t| t.elapsed() > MOTION_GAP) {
            eprintln!("Physical X11 control exceeded local motion deadline");
            return self.stop("KVM PROCESSING DELAY / INPUT SAFE / RETRY");
        }
        self.last_poll = Some(Instant::now());
        if self.armed.is_none() {
            match self.gesture.action(&poll, window)? {
                Some(Action::Close) => return self.stop("KVM CLOSED LOCALLY / INPUT SAFE"),
                Some(Action::Arm) if entries.iter().all(|e| e.input.spatial_entry_ready()) => {
                    self.armed = Some(Instant::now());
                    self.detector.reset();
                }
                _ => {}
            }
        } else if let Some(cursor) = self.owner.as_mut() {
            let point = window
                .physical_position()
                .context("Missing physical pointer")?;
            let neutral = motions_only(&poll) && window.neutral()?;
            let batch = translate(
                cursor,
                &self.topology,
                (self.review.observed.display, self.screen),
                self.previous.context("Missing previous physical sample")?,
                &poll.events,
                neutral,
                self.started.elapsed(),
            )?;
            let current = slot(entries, cursor.id())?;
            current.pulse()?;
            for event in batch.payload {
                current.queue(event, None)?;
            }
            if let Some(transfer) = batch.crossing {
                self.transfer(entries, parent, window, transfer).await?;
            } else {
                ensure!(
                    batch.last == point,
                    "Physical sample sequence did not reach current pointer"
                );
                self.previous = Some(point);
                if neutral && recenter_needed(self.screen, point) {
                    let at = center(self.screen);
                    window.warp_physical_neutral(at)?;
                    self.previous = Some(at);
                }
            }
        } else {
            if self.armed.is_some_and(|t| t.elapsed() >= ARM) {
                return self.stop("KVM ARM EXPIRED / INPUT SAFE");
            }
            if !motions_only(&poll) || !window.neutral()? {
                // BASE is local-only. No held chord or wheel enters a CLIENT.
                self.detector.reset();
                return self.stop("LOCAL INPUT NOT NEUTRAL / INPUT SAFE");
            }
            let point = window.physical_position().context("Missing BASE pointer")?;
            let now = self.started.elapsed();
            // A briefly visited edge or corner followed by more movement
            // cannot authorize a transfer from the final pointer sample.
            let mut samples = poll
                .events
                .iter()
                .filter_map(|e| match e {
                    PadEvent::Input(Event::Move { x, y }) => {
                        Some(self.screen.from_normalized(*x, *y))
                    }
                    _ => None,
                })
                .peekable();
            let mut proposal = None;
            while let Some(at) = samples.next() {
                let next = self.detector.sample(
                    self.screen,
                    self.review.observed.display,
                    &self.topology,
                    at,
                    now,
                );
                if samples.peek().is_some() || at != point {
                    if next.is_some() {
                        self.detector.reset();
                    }
                } else {
                    proposal = next;
                }
            }
            if proposal.is_none() {
                proposal = self.detector.sample(
                    self.screen,
                    self.review.observed.display,
                    &self.topology,
                    point,
                    now,
                );
            }
            if let Some(proposal) = proposal {
                if !entries.iter().all(|e| e.input.spatial_entry_ready()) {
                    self.armed = None;
                    self.detector.reset();
                    return Ok(true);
                }
                self.transfer(entries, parent, window, proposal.transfer)
                    .await?;
            }
        }
        self.panel.draw(
            window,
            &self.review.layout,
            names,
            self.armed.is_some(),
            self.id(),
            SESSION.saturating_sub(self.started.elapsed()).as_secs(),
        )?;
        Ok(true)
    }
}

pub(super) async fn run(
    review: &PhysicalReview,
    entries: &mut [Entry],
    parent: &mut Window,
) -> Result<&'static str> {
    ensure!(
        review.valid(entries) && intralink_input_x11::observe_primary()? == review.observed,
        "Review changed before physical admission"
    );
    let topology = intralink_core::display_geometry::topology(&review.layout.config.placements)
        .context("Invalid reviewed topology")?;
    ensure!(topology.connected(), "Physical topology disconnected");
    let mut window = Window::open_physical(review.observed)?;
    let screen = window.physical_screen()?;
    let mut state = Physical {
        review,
        topology,
        screen,
        started: Instant::now(),
        armed: None,
        detector: EdgeDetector::default(),
        owner: None,
        previous: None,
        last_poll: None,
        gesture: ArmGesture::default(),
        panel: Panel::new(),
        stop_reason: None,
    };
    let result = async {
        let names: Vec<_> = std::iter::once("BASE")
            .chain(entries.iter().map(|e| e.target.name.as_str()))
            .collect();
        state.panel.draw(
            &mut window,
            &review.layout,
            &names,
            false,
            0,
            SESSION.as_secs(),
        )?;
        while state.step(entries, parent, &mut window, &names).await? {
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    let owner = state.id();
    #[cfg(test)]
    state.panel.report_fixture();
    drop(window);
    // On uncertainty, abort every input worker before returning to the
    // ordinary viewer. Never promote a second owner or retry activation.
    if let Err(error) = result {
        for entry in entries.iter_mut() {
            entry.input.cancel();
        }
        return Err(error);
    }
    if owner != 0
        && let Err(error) = release(slot(entries, owner)?, parent, Event::Deactivate).await
    {
        for entry in entries.iter_mut() {
            entry.input.cancel();
        }
        return Err(error);
    }
    // The notice describes the SAFE state only after the release ACK or
    // when no remote owner existed. Failure still cancels every input lane.
    state
        .stop_reason
        .context("Physical KVM ended without a local stop reason")
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::{
        input::Button,
        screen_topology::{Edge, Screen},
    };
    fn screen() -> (Topology, Display, PhysicalScreen) {
        let display = Display {
            width: 1024,
            height: 768,
            scale: 100,
            rotation: 0,
        };
        let topology = Topology::new(&[
            Screen {
                id: 0,
                x: 0,
                y: 0,
                width: 1024,
                height: 768,
            },
            Screen {
                id: 1,
                x: 1024,
                y: 0,
                width: 1024,
                height: 768,
            },
            Screen {
                id: 2,
                x: 2048,
                y: 0,
                width: 1024,
                height: 768,
            },
        ])
        .unwrap();
        (
            topology,
            display,
            PhysicalScreen::new(0, 0, 1024, 768).unwrap(),
        )
    }
    fn movement(point: (i32, i32)) -> PadEvent {
        let axis = |p: i32, n: i32| {
            ((i64::from(p) * 65535 + i64::from(n - 1) / 2) / i64::from(n - 1)) as u16
        };
        PadEvent::Input(Event::Move {
            x: axis(point.0, 1024),
            y: axis(point.1, 768),
        })
    }
    #[test]
    fn ordered_physical_motion_does_not_replay_crossing_remainder() -> Result<()> {
        let (topology, display, screen) = screen();
        let entry = topology.cross(0, Edge::Right, 384).unwrap();
        let mut cursor = VirtualPointer::enter(&topology, entry, Duration::ZERO).unwrap();
        let at = center(screen);
        let events = [movement((at.0 - 16, at.1)), movement((at.0 + 32, at.1))];
        let result = translate(
            &mut cursor,
            &topology,
            (display, screen),
            at,
            &events,
            true,
            Duration::from_millis(100),
        )?;
        assert_eq!(result.crossing.unwrap().target, 0);
        assert!(result.payload.is_empty());
        assert_eq!(cursor.id(), 1);
        let mut cursor = VirtualPointer::enter(&topology, entry, Duration::ZERO).unwrap();
        let events = [
            PadEvent::Input(Event::Button {
                button: Button::Left,
                down: true,
            }),
            movement((at.0 - 16, at.1)),
        ];
        let result = translate(
            &mut cursor,
            &topology,
            (display, screen),
            at,
            &events,
            false,
            Duration::from_millis(100),
        )?;
        assert!(result.crossing.is_none());
        assert_eq!(
            result.payload[0],
            Event::Button {
                button: Button::Left,
                down: true
            }
        );
        assert!(matches!(result.payload[1], Event::Move { x: 0, .. }));
        assert!(
            translate(
                &mut cursor,
                &topology,
                (display, screen),
                at,
                &[PadEvent::Local],
                true,
                Duration::from_millis(100)
            )
            .is_err()
        );
        Ok(())
    }
}
