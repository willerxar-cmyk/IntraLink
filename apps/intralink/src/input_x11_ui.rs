//! Foreground Linux BASE using ordered X11 window events and shared QUIC workers.
use crate::{
    input_slots::{
        Slot, load_canvas_target, load_targets, start_bound_slot, start_canvas_slot, start_slot,
    },
    local::approve,
};
use anyhow::{Context, Result, ensure};
use intralink_core::display_binding::DisplayBinding;
use intralink_core::input::{Event, Focus};
use intralink_input_x11::{DeviceState, DeviceStatus, Pad, PadEvent, Poll};
use intralink_transport::{bind_workspace_controller, input_queue::INTERACTIVE_BUDGET};
use std::{path::Path, time::Duration};
use tokio::{sync::oneshot, time::sleep};

const POLL: Duration = Duration::from_millis(8);

fn motion_only(poll: &Poll) -> bool {
    poll.events
        .iter()
        .all(|event| matches!(event, PadEvent::Input(Event::Move { .. })))
}

async fn confirmed(slot: &Slot, event: Event, pad: &mut Pad) -> Result<()> {
    let (ack, mut accepted) = oneshot::channel();
    slot.pulse()?;
    slot.queue(event, Some(ack))?;
    let deadline = tokio::time::Instant::now() + INTERACTIVE_BUDGET;
    loop {
        let poll = pad.poll()?;
        ensure!(
            poll.ready && !poll.interrupted && !poll.closed && motion_only(&poll),
            "Input pad lost focus or received input during switch"
        );
        slot.pulse()?;
        tokio::select! {
            biased;
            result = &mut accepted => {
                result.context("Input switch not acknowledged")?;
                // Drain once more after the ACK. A short key/button event or
                // boundary transition arriving during the wait cannot be
                // treated as input for the newly selected host.
                let final_poll = pad.poll()?;
                ensure!(final_poll.ready && !final_poll.interrupted && !final_poll.closed && motion_only(&final_poll),
                    "Local input changed during switch confirmation");
                return Ok(());
            },
            _ = tokio::time::sleep_until(deadline) => anyhow::bail!("Input switch deadline exceeded"),
            _ = sleep(POLL) => {}
        }
    }
}

async fn switch(
    focus: &mut Focus,
    target: Option<usize>,
    slots: &[Slot],
    pad: &mut Pad,
) -> Result<()> {
    if focus.active() == target {
        if let Some(index) = target {
            let (x, y) = pad
                .position()
                .context("Pointer is outside the approved window")?;
            slots[index].pulse()?;
            slots[index].queue(Event::Move { x, y }, None)?;
        }
        return Ok(());
    }
    if let Some(index) = target {
        ensure!(
            slots.get(index).is_some_and(Slot::connected),
            "Target input host unavailable"
        );
    }
    if let Some(previous) = focus.begin(target)? {
        confirmed(&slots[previous], Event::Deactivate, pad).await?;
    }
    let next = focus.released()?;
    if let Some(index) = next {
        ensure!(
            pad.neutral()?,
            "Release local keys and buttons before activating"
        );
        confirmed(&slots[index], Event::Activate, pad).await?;
        ensure!(pad.neutral()?, "Local input changed during activation");
        let (x, y) = pad
            .position()
            .context("Pointer is outside the approved window")?;
        confirmed(&slots[index], Event::Move { x, y }, pad).await?;
        ensure!(pad.neutral()?, "Local input changed at initial Move ACK");
    }
    focus.activated(next)?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Ignore,
    Local,
    Select(usize),
    Forward(Vec<Event>),
    Disconnect,
}

/// No event from an interrupted poll or a mixed selection/input batch may
/// escape. Keep ordered key and button transitions even within one poll.
fn decide(poll: Poll, active: bool) -> Decision {
    if poll.closed || (active && (!poll.ready || poll.interrupted)) {
        return Decision::Disconnect;
    }
    if !poll.ready || poll.interrupted {
        return Decision::Ignore;
    }
    if poll.events.contains(&PadEvent::Local) {
        return Decision::Local;
    }
    let selections: Vec<_> = poll
        .events
        .iter()
        .filter_map(|event| match event {
            PadEvent::Select(index) => Some(*index),
            _ => None,
        })
        .collect();
    if !selections.is_empty() {
        let mixed = selections.len() != 1 || poll.events.iter().any(|event|
            matches!(event, PadEvent::Input(input) if !matches!(input, Event::Move { .. })));
        return if mixed {
            if active {
                Decision::Disconnect
            } else {
                Decision::Ignore
            }
        } else {
            Decision::Select(selections[0])
        };
    }
    if active {
        Decision::Forward(
            poll.events
                .into_iter()
                .filter_map(|event| match event {
                    PadEvent::Input(input) => Some(input),
                    _ => None,
                })
                .collect(),
        )
    } else {
        Decision::Ignore
    }
}

fn selectable(
    presented: Option<(DeviceState, Option<DisplayBinding>)>,
    current: Option<DisplayBinding>,
    connected: bool,
    bound: bool,
) -> bool {
    connected
        && presented.is_some_and(|(state, binding)| {
            matches!(state, DeviceState::Ready | DeviceState::Active)
                && (!bound || binding.is_some() && binding == current)
        })
}

pub(super) async fn workspace(
    path: &Path,
    names: &[String],
    lan: bool,
    input_port: Option<u16>,
    bound_display: bool,
    canvas: Option<crate::input_command::NativeCanvasOptions>,
) -> Result<()> {
    let with_screen = canvas.as_ref().is_some_and(|options| options.with_screen);
    let canvas_origin = canvas.map(|options| options.origin);
    #[cfg(not(feature = "desktop-preview"))]
    ensure!(
        !with_screen,
        "Build desktop-preview to open a read-only app viewer"
    );
    #[cfg(feature = "desktop-preview")]
    let _screen_vault = if with_screen {
        Some(intralink_vault::SessionVault::lock(
            path,
            intralink_vault::SessionKind::Screen,
        )?)
    } else {
        None
    };
    ensure!(
        !bound_display || !lan,
        "Bound input uses paired private routes; no input/1 discovery"
    );
    let (_vault, secret, targets, canvas_peer) = if let Some(origin) = &canvas_origin {
        ensure!(
            origin.is_native()
                && names.len() == 1
                && !lan
                && input_port.is_none()
                && !bound_display,
            "Native canvas requires one paired identity and no physical display mode"
        );
        let (vault, secret, peer) = load_canvas_target(path, &names[0])?;
        println!(
            "Native app canvas: {} ({peer}); trusted rendezvous: {origin}",
            names[0]
        );
        (vault, secret, Vec::new(), Some(peer))
    } else {
        let (vault, secret, targets) = load_targets(path, names, lan, input_port).await?;
        (vault, secret, targets, None)
    };
    if with_screen {
        approve(
            "Separately open a read-only native screen window for this paired CLIENT? The CLIENT must also locally approve Android screen capture. The screen window is never an input surface; close it to stop only video.",
        )?;
    }
    approve(if canvas_origin.is_some() {
        "Open the native app-only X11 canvas pad? The peer must separately approve. F1 activates on key release; F12 releases; Escape closes. No physical display binding, system input or relay fallback. The pad is not the screen viewer."
    } else {
        "Open the focused local X11 input pad for these paired hosts? F1-F8 select on key release; F12 releases input; Escape closes. Leaving or obscuring the window disconnects an active host. No global hook or screen stream."
    })?;
    if bound_display {
        println!(
            "Bound input/3 only; review the authenticated display metadata before selecting a host. No video match or downgrade is implied."
        );
    }
    let mut pad = Pad::open()?;
    let endpoint = if let Some(origin) = &canvas_origin {
        let registration = origin.bind_native_canvas(secret, false);
        tokio::pin!(registration);
        loop {
            tokio::select! {
                biased;
                result = &mut registration => break result?,
                _ = sleep(POLL) => {
                    let poll = pad.poll()?;
                    if poll.closed || poll.stop_reason.is_some() {
                        return Ok(());
                    }
                }
            }
        }
    } else {
        bind_workspace_controller(secret).await?
    };
    #[cfg(feature = "desktop-preview")]
    let mut screen = if with_screen {
        let view = crate::desktop::app_canvas_view::AppCanvasView::open(
            &names[0],
            canvas_peer.context("Missing paired app peer")?,
            &endpoint,
            canvas_origin.clone().context("Missing native app origin")?,
        );
        match view {
            Ok(view) => Some(view),
            Err(error) => {
                endpoint.close().await;
                return Err(error);
            }
        }
    } else {
        None
    };
    let mut slots: Vec<_> = if let Some(origin) = canvas_origin {
        vec![start_canvas_slot(
            &endpoint,
            names[0].clone(),
            canvas_peer.context("Missing approved canvas peer")?,
            origin,
        )]
    } else {
        targets
            .into_iter()
            .map(|(name, identity, route, hints)| {
                if bound_display {
                    start_bound_slot(&endpoint, name, identity, route)
                } else {
                    start_slot(&endpoint, name, identity, route, hints)
                }
            })
            .collect()
    };
    for (index, slot) in slots.iter().enumerate() {
        println!("F{}: {}", index + 1, slot.name);
    }
    let mut focus = Focus::default();
    // Only a successfully drawn roster supplies the next fresh selection.
    let mut presented = Vec::<(DeviceState, Option<DisplayBinding>)>::new();
    let local = async {
        loop {
            #[cfg(feature = "desktop-preview")]
            if let Some(view) = screen.as_mut() {
                view.tick().await;
            }
            let active = focus.active();
            let poll = pad.poll()?;
            if let Some(reason) = poll.stop_reason {
                println!("Local X11 pad closed: {reason}");
            }
            match decide(poll, active.is_some()) {
                Decision::Disconnect => break,
                Decision::Ignore => {}
                Decision::Local => switch(&mut focus, None, &slots, &mut pad).await?,
                Decision::Select(index) => {
                    let available = slots.get(index).is_some_and(|slot| {
                        selectable(
                            presented.get(index).copied(),
                            slot.binding(),
                            slot.connected(),
                            bound_display,
                        )
                    });
                    if available && pad.neutral()? {
                        switch(&mut focus, Some(index), &slots, &mut pad).await?;
                    } else if active.is_some() {
                        // A mixed or non-neutral switch must not leave a host
                        // with potentially stale pressed state.
                        break;
                    } else {
                        println!("Target unavailable or local input held; select again.");
                    }
                }
                Decision::Forward(events) => {
                    let slot = &slots[active.context("Missing active input host")?];
                    slot.pulse()?;
                    for event in events {
                        slot.queue(event, None)?;
                    }
                }
            }
            if let Some(index) = focus.active() {
                ensure!(slots[index].connected(), "Active input host disconnected");
            }
            // Fixed small state vector; only repaint on a changed worker or
            // owner. Never allocate/render cards at the input event rate.
            let mut snapshot = [(DeviceState::Connecting, None); intralink_core::input::MAX_SLOTS];
            for (index, slot) in slots.iter().enumerate() {
                let binding = bound_display.then(|| slot.binding()).flatten();
                let state = if slot.connected() && (!bound_display || binding.is_some()) {
                    if focus.active() == Some(index) {
                        DeviceState::Active
                    } else {
                        DeviceState::Ready
                    }
                } else if slot.task.is_finished() {
                    DeviceState::Closed
                } else {
                    DeviceState::Connecting
                };
                snapshot[index] = (
                    state,
                    if matches!(state, DeviceState::Active | DeviceState::Ready) {
                        binding
                    } else {
                        None
                    },
                );
            }
            let current = &snapshot[..slots.len()];
            if current != presented.as_slice() {
                let rows: Vec<_> = slots
                    .iter()
                    .zip(current)
                    .map(|(slot, (state, binding))| DeviceStatus {
                        name: &slot.name,
                        state: *state,
                        binding: *binding,
                    })
                    .collect();
                pad.set_roster(&rows, bound_display)?;
                let ready = current
                    .iter()
                    .filter(|(s, _)| matches!(s, DeviceState::Ready | DeviceState::Active))
                    .count();
                let owner = focus
                    .active()
                    .map_or_else(|| "LOCAL SAFE".to_owned(), |i| format!("ACTIVE F{}", i + 1));
                let scope = if canvas_peer.is_some() {
                    "APP CANVAS"
                } else {
                    "INPUT"
                };
                pad.set_title(&format!(
                    "IntraLink {scope} | {owner} | {ready}/{} connected",
                    slots.len()
                ))?;
                presented.clear();
                presented.extend_from_slice(current);
            }
            sleep(POLL).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    focus.cancel();
    for slot in &slots {
        slot.task.abort();
    }
    for slot in &mut slots {
        let _ = (&mut slot.task).await;
    }
    #[cfg(feature = "desktop-preview")]
    if let Some(view) = screen {
        // Stop/drop the input surface first. The shared registration
        // remains owned by this command until the read-only lane ends.
        drop(pad);
        view.finish().await;
    }
    endpoint.close().await;
    local
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::input::Key;

    fn poll(events: Vec<PadEvent>) -> Poll {
        Poll {
            ready: true,
            events,
            ..Poll::default()
        }
    }

    #[test]
    fn selection_needs_a_current_presented_binding() {
        use intralink_core::display_geometry::Display;
        let d = Display {
            width: 1024,
            height: 768,
            scale: 100,
            rotation: 0,
        };
        let a = DisplayBinding::new([1; 32], 12, d);
        let b = DisplayBinding::new([2; 32], 12, d);
        let ready = Some((DeviceState::Ready, a));
        assert!(selectable(ready, a, true, true));
        assert!(!selectable(ready, b, true, true));
        assert!(!selectable(ready, None, true, true));
        assert!(!selectable(ready, a, false, true));
        assert!(!selectable(None, a, true, true));
        assert!(!selectable(
            Some((DeviceState::Closed, None)),
            a,
            true,
            true
        ));
        assert!(!selectable(
            Some((DeviceState::Ready, None)),
            None,
            true,
            true
        ));
        assert!(selectable(
            Some((DeviceState::Ready, None)),
            None,
            true,
            false
        ));
    }

    #[test]
    fn window_interruption_and_mixed_selection_fail_closed() {
        let key = Key::new(4).unwrap();
        let down = Event::Key { key, down: true };
        let up = Event::Key { key, down: false };
        assert_eq!(
            decide(poll(vec![PadEvent::Input(down), PadEvent::Input(up)]), true),
            Decision::Forward(vec![down, up])
        );
        assert_eq!(
            decide(poll(vec![PadEvent::Select(1), PadEvent::Input(down)]), true),
            Decision::Disconnect
        );
        assert_eq!(
            decide(
                poll(vec![PadEvent::Select(1), PadEvent::Input(down)]),
                false
            ),
            Decision::Ignore
        );
        assert_eq!(
            decide(
                Poll {
                    ready: true,
                    interrupted: true,
                    events: vec![PadEvent::Input(down)],
                    ..Poll::default()
                },
                true
            ),
            Decision::Disconnect
        );
        assert_eq!(
            decide(poll(vec![PadEvent::Local, PadEvent::Input(down)]), true),
            Decision::Local
        );
        assert_eq!(
            decide(poll(vec![PadEvent::Select(2)]), false),
            Decision::Select(2)
        );
    }
}
