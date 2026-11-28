use super::*;

/// Exercise production topology and relative pointer math; the native UI
/// is deliberately absent in this generated network-only test.
pub(super) fn spatial_events(right: bool) -> Result<Vec<Event>> {
    use intralink_core::{
        screen_topology::{Edge, Screen, Topology},
        virtual_pointer::{Motion, VirtualPointer},
    };
    let display = binding().display();
    let t = Topology::new(&[
        Screen {
            id: 0,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Screen {
            id: 1,
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Screen {
            id: 2,
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
    ])
    .context("Invalid spatial fixture topology")?;
    ensure!(t.connected(), "Fixture topology disconnected");
    let (edge, id, dx) = if right {
        (Edge::Right, 1, 64)
    } else {
        (Edge::Left, 2, -64)
    };
    let entry = t.cross(0, edge, 540).context("Missing shared edge")?;
    ensure!(entry.target == id, "Wrong spatial fixture destination");
    let mut pointer = VirtualPointer::enter(&t, entry, Duration::ZERO)
        .context("Invalid spatial fixture entry")?;
    let Some(Motion::Move { x, y }) =
        pointer.motion(&t, display, (dx, 0), true, Duration::from_millis(100))
    else {
        anyhow::bail!("Expected in-screen relative movement");
    };
    let Some(Motion::Cross(returned)) =
        pointer.motion(&t, display, (-dx * 2, 0), true, Duration::from_millis(200))
    else {
        anyhow::bail!("Expected return to BASE");
    };
    ensure!(
        returned.target == 0 && pointer.id() == id,
        "Crossing proposal must not commit ownership"
    );
    Ok(vec![
        Event::Activate,
        Event::Move {
            x: entry.x,
            y: entry.y,
        },
        Event::Move { x, y },
        Event::Deactivate,
    ])
}
