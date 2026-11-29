//! Multi-CLIENT foreground workspace. Only the selected, presented slot
//! can arm input; changing selection always follows acknowledged release.
//! Each slot retains independently pinned media and input workers.
use super::*;
use crate::desktop::overview::{CardState, Overview};
use intralink_core::{overview, workspace::MAX_DEVICES};
use std::path::Path;

const OVERVIEW_REFRESH: Duration = Duration::from_millis(100);

#[path = "control_topology.rs"]
mod topology;
use topology::Panel;

struct Selection {
    count: usize,
    selected: usize,
    overview: bool,
}
impl Selection {
    fn new(count: usize) -> Option<Self> {
        (2..=MAX_DEVICES).contains(&count).then_some(Self {
            count,
            selected: 0,
            overview: true,
        })
    }
    fn open(&mut self, state: InputState, uncertain: bool) -> bool {
        if state != InputState::Safe || uncertain {
            return false;
        }
        self.overview = true;
        true
    }
    fn choose(&mut self, next: usize, state: InputState, uncertain: bool) -> bool {
        if !self.overview || next >= self.count || state != InputState::Safe || uncertain {
            return false;
        }
        self.selected = next;
        self.overview = false;
        true
    }
}

struct Entry {
    target: Target,
    route: Option<Route>,
    viewer: Viewer,
}
impl Entry {
    fn new(target: Target, route: Option<Route>, canvas: Canvas) -> Self {
        let mut viewer = Viewer::with_canvas(canvas);
        viewer.bound_mode = target.mode.bound_display;
        viewer.workspace = true;
        Self {
            target,
            route,
            viewer,
        }
    }
    fn priority(&self, priority: ViewPriority) {
        if let Some(worker) = &self.viewer.screen.worker {
            worker.set_priority(priority);
        }
    }
    async fn reap_passive(&mut self) {
        // Passive slots never own input. Do not drive their UI or gates.
        self.viewer.input.reap().await;
        self.viewer.screen.reap().await;
    }
}

fn render(overview: &mut Overview, entries: &mut [Entry], selected: usize) {
    overview.begin_control();
    for (index, entry) in entries.iter_mut().enumerate() {
        let screen = &mut entry.viewer.screen;
        let (invalid, busy, snapshot) = if screen.status.open() {
            match screen
                .worker
                .as_ref()
                .filter(|worker| !worker.task.is_finished())
            {
                Some(worker) => match worker.surface.try_lock() {
                    Ok(surface) => (surface.is_invalidated(), false, surface.snapshot_after(0)),
                    Err(TryLockError::WouldBlock) => (false, true, None),
                    Err(TryLockError::Poisoned(_)) => (true, false, None),
                },
                None => (false, false, None),
            }
        } else {
            (false, false, None)
        };
        if invalid {
            screen.stop();
        }
        if snapshot.is_some() && !invalid {
            screen.status = Lane::Live;
        }
        let state = if !screen.status.open() {
            if screen.status == Lane::Stopping {
                CardState::Closing
            } else {
                CardState::Inactive
            }
        } else if let Some(frame) = snapshot.as_ref().filter(|_| !invalid) {
            CardState::Live(frame)
        } else if busy {
            CardState::Retain
        } else {
            CardState::Waiting
        };
        let screen_label = if screen.stale() {
            "STALE"
        } else {
            screen.status.label()
        };
        overview.control_card(
            index,
            &entry.target.name,
            index == selected,
            state,
            (screen_label, entry.viewer.input.status.label()),
        );
    }
}

fn card_hit(
    layout: overview::Layout,
    point: Option<(usize, usize)>,
    selected: usize,
) -> Option<Action> {
    let (x, y) = point?;
    match layout.hit(x / 2, y / 2)? {
        overview::Action::Focus(index) | overview::Action::Toggle(index) => {
            Some(Action::Select(index))
        }
        overview::Action::Back => Some(Action::Select(selected)),
        _ => None,
    }
}

fn present_slot(entry: &mut Entry, window: &mut Window) -> Result<()> {
    let viewer = &mut entry.viewer;
    // Reuse one composite allocation, never retain the previous slot's
    // pixels, coordinate map, click gesture, or manual match confirmation.
    viewer.clear_frame();
    viewer.gate.clear();
    viewer.snapshot = Snapshot::default();
    viewer.click = Click::default();
    viewer.open_overview = false;
    viewer.last_chrome = None;
    viewer
        .canvas
        .placeholder(viewer.screen.status, viewer.input.display());
    viewer.refresh_media()?;
    let chrome = viewer.chrome(window);
    viewer.canvas.chrome(&entry.target.name, chrome);
    window
        .update_with_buffer(&viewer.canvas.pixels, canvas::WIDTH, canvas::HEIGHT)
        .map_err(|e| anyhow::anyhow!("Control workspace: {e}"))?;
    viewer.last_chrome = Some(chrome);
    viewer.painted_region = viewer.desired_region(window);
    viewer.last_present = Instant::now();
    Ok(())
}

fn choose_slot(
    entries: &mut [Entry],
    selection: &mut Selection,
    next: usize,
    window: &mut Window,
) -> Result<()> {
    let selected = selection.selected;
    ensure!(
        selection.choose(
            next,
            entries[selected].viewer.gate.state(),
            entries[selected].viewer.unsafe_input
        ),
        "Unsafe device selection"
    );
    ensure!(
        entries
            .iter()
            .all(|entry| entry.viewer.gate.state() == InputState::Safe),
        "Unexpected input owner"
    );
    if selected != next {
        let canvas = std::mem::replace(&mut entries[selected].viewer.canvas, Canvas::empty());
        entries[next].viewer.canvas = canvas;
    }
    entries[next].priority(ViewPriority::Foreground);
    present_slot(&mut entries[next], window)
}

pub(super) async fn run(
    path: &Path,
    targets: Vec<(Target, Option<Route>)>,
    secret: &SecretKey,
    relay: Option<crate::desktop::shared_route::SharedRoute>,
) -> Result<()> {
    let mut selection = Selection::new(targets.len()).context("Invalid workspace size")?;
    let mut overview = Overview::new(targets.len()).context("Invalid overview layout")?;
    let mut entries: Vec<_> = targets
        .into_iter()
        .enumerate()
        .map(|(i, (target, route))| {
            Entry::new(
                target,
                route,
                if i == 0 {
                    Canvas::new()
                } else {
                    Canvas::empty()
                },
            )
        })
        .collect();
    if relay.is_none() {
        for e in &entries {
            println!(
                "CLIENT: {} ({})\nScreen route: {}\nInput route: {}",
                e.target.name,
                e.target.identity,
                super::super::shared_route::address_label(e.target.route.as_ref()),
                super::super::shared_route::address_label(e.route.as_ref())
            );
        }
    }
    println!(
        "Each CLIENT must approve each capability separately. Select a card, start its lanes, then ARM INPUT. F12 releases; Devices returns to the SAFE workspace."
    );
    let mut window = Window::new(
        if relay.is_some() {
            "IntraLink | ONLINE workspace / SAFE"
        } else {
            "IntraLink | Control workspace / SAFE"
        },
        1280,
        720,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("Control workspace: {e}"))?;
    window.set_target_fps(0);
    let mut click = Click::default();
    let mut last_render = None;
    let mut panel = Panel::default();
    let mut last_toolbar = None;
    let online = if let Some(relay) = relay {
        render(&mut overview, &mut entries, selection.selected);
        window
            .update_with_buffer(overview.pixels(), overview::WIDTH, overview::HEIGHT)
            .map_err(|e| anyhow::anyhow!("Online workspace: {e}"))?;
        let Some(online) = OnlineBase::register(relay, secret, || {
            window.update();
            Ok(window.is_open()
                && intralink_input_win::indicator_visible(window.get_window_handle() as usize)
                && !stop_key(&window))
        })
        .await?
        else {
            return Ok(());
        };
        for entry in &mut entries {
            online.attach(&mut entry.viewer.screen, &mut entry.viewer.input);
        }
        Some(online)
    } else {
        None
    };
    let result = async {
        loop {
            // A failed release, unknown ownership, or canceled activation
            // invalidates the entire workspace. No automatic promotion.
            ensure!(
                !entries.iter().any(|e| e.viewer.unsafe_input),
                crate::desktop::session_notice::InputUnconfirmed
            );
            let selected = selection.selected;
            if selection.overview || entries[selected].viewer.gate.state() == InputState::Safe {
                for (i, entry) in entries.iter_mut().enumerate() {
                    if selection.overview || i != selected {
                        ensure!(
                            entry.viewer.gate.state() == InputState::Safe,
                            "Passive input owner"
                        );
                        entry.reap_passive().await;
                    }
                }
            }
            if selection.overview {
                let toolbar = panel.sync(&entries);
                if last_toolbar != Some(toolbar) {
                    last_render = None;
                    click = Click::default();
                    overview.clear();
                }
                if last_render.is_none_or(|t: Instant| t.elapsed() >= OVERVIEW_REFRESH) {
                    if toolbar.map {
                        overview.begin_control();
                    } else {
                        render(&mut overview, &mut entries, selected);
                    }
                    panel.paint(&mut overview, &entries, selected, toolbar);
                    last_toolbar = Some(toolbar);
                    window
                        .update_with_buffer(overview.pixels(), overview::WIDTH, overview::HEIGHT)
                        .map_err(|e| anyhow::anyhow!("Control overview: {e}"))?;
                    last_render = Some(Instant::now());
                } else {
                    window.update();
                }
                if !window.is_open() || window.is_key_down(Key::Escape) {
                    break;
                }
                let local = window.is_active()
                    && !stop_key(&window)
                    && window.get_keys().is_empty()
                    && !window.get_mouse_down(MouseButton::Right)
                    && !window.get_mouse_down(MouseButton::Middle);
                let current = panel.sync(&entries);
                let hit = (last_toolbar == Some(current))
                    .then(|| panel.hit(overview.layout, pointer(&window), selected, current))
                    .flatten();
                if let Some(action) = click.step(
                    local && last_toolbar == Some(current),
                    window.get_mouse_down(MouseButton::Left),
                    hit,
                ) {
                    match action {
                        Action::Select(next) => {
                            choose_slot(&mut entries, &mut selection, next, &mut window)?
                        }
                        Action::Layout => panel.edit(path, secret, &entries, &mut window),
                        Action::Map => panel.toggle_map(),
                        Action::Physical => {
                            panel
                                .physical(&mut entries, &mut overview, &mut window)
                                .await?
                        }
                        _ => {}
                    }
                    overview.clear();
                    click = Click::default();
                    last_render = None;
                    last_toolbar = None;
                }
            } else {
                let entry = &mut entries[selected];
                if !entry
                    .viewer
                    .tick(&mut window, &entry.target, entry.route.as_ref(), secret)
                    .await?
                {
                    break;
                }
                if entry.viewer.open_overview {
                    ensure!(
                        selection.open(entry.viewer.gate.state(), entry.viewer.unsafe_input),
                        "Input release required before selecting another CLIENT"
                    );
                    entry.priority(ViewPriority::Background);
                    entry.viewer.open_overview = false;
                    overview.clear();
                    click = Click::default();
                    last_render = None;
                }
            }
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    let cleanup = shutdown(
        &mut entries,
        selection.selected,
        &mut window,
        result.is_err(),
    )
    .await;
    if let Some(online) = online {
        online.endpoint.close().await;
    }
    crate::desktop::session_notice::finish_control(result, cleanup)
}

/// Release the sole active owner before waiting for any unrelated lane.
/// Never serialize passive End ACKs ahead of an active Deactivate.
async fn shutdown(
    entries: &mut [Entry],
    selected: usize,
    window: &mut Window,
    failed: bool,
) -> Result<()> {
    let mut uncertain = failed
        || entries.iter().enumerate().any(|(i, e)| {
            e.viewer.unsafe_input || (i != selected && e.viewer.gate.state() != InputState::Safe)
        });
    for entry in entries.iter_mut() {
        entry.viewer.screen.stop();
    }
    if !uncertain {
        let owner = &mut entries[selected].viewer;
        owner.disarm(window).await;
        uncertain = owner.unsafe_input;
    }
    if uncertain {
        // Abort every worker before awaiting any individual cleanup.
        for entry in entries.iter_mut() {
            entry.viewer.input.cancel();
        }
    }
    for entry in entries.iter_mut() {
        if uncertain {
            entry.viewer.input.close(true).await;
        } else if let Err(error) = entry.viewer.input.end(window).await {
            eprintln!("Input cleanup: {error:#}");
            uncertain = true;
        }
    }
    for entry in entries.iter_mut() {
        entry.viewer.screen.close().await;
    }
    ensure!(!uncertain, crate::desktop::session_notice::InputUnconfirmed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_requires_safe_acknowledged_release_and_never_promotes_on_failure() {
        assert!(Selection::new(1).is_none());
        assert!(Selection::new(9).is_none());
        let mut s = Selection::new(8).unwrap();
        assert!(s.choose(0, InputState::Safe, false));
        assert!(!s.choose(1, InputState::Safe, false));
        for state in [InputState::Waiting, InputState::Active] {
            assert!(!s.open(state, false));
        }
        assert!(!s.open(InputState::Safe, true));
        assert!(s.open(InputState::Safe, false));
        assert!(!s.choose(7, InputState::Safe, true));
        assert!(!s.choose(8, InputState::Safe, false));
        assert_eq!(s.selected, 0);
        assert!(s.choose(7, InputState::Safe, false));
        assert_eq!(s.selected, 7);
        assert!(!s.overview);
    }

    #[test]
    fn eight_cards_select_only_their_own_slot_and_toolbar_has_no_remote_authority() {
        let layout = overview::Layout::new(8).unwrap();
        for i in 0..8 {
            let c = layout.card(i).unwrap();
            for r in [c.preview, c.toggle] {
                assert_eq!(
                    card_hit(layout, Some((r.x * 2, r.y * 2)), 0),
                    Some(Action::Select(i))
                );
            }
        }
        assert_eq!(
            card_hit(
                layout,
                Some((overview::BACK.x * 2, overview::BACK.y * 2)),
                5
            ),
            Some(Action::Select(5))
        );
        assert_eq!(
            card_hit(
                layout,
                Some((overview::MODE.x * 2, overview::MODE.y * 2)),
                0
            ),
            None
        );
        assert_eq!(card_hit(layout, None, 0), None);
    }
}

#[cfg(test)]
#[path = "control_workspace_native_tests.rs"]
mod native_tests;
