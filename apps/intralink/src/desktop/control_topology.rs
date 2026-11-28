//! Shared, identity-bound spatial layout and explicit physical KVM phase.
//! No new listener, grant, hook or capture backend is introduced.
use super::*;
use crate::desktop::overview::text as draw_text;
use crate::input_ui::{
    desktop_edges::{self, SourceMode},
    topology_canvas::{self as spatial, Cards, LIVE_AREA, Projection},
    topology_editor,
    topology_store::{self, Config, Observed, Store},
};
use intralink_core::{display_geometry, overview::Rect, screen_topology::Topology};

const LAYOUT: Rect = Rect {
    x: 484,
    y: 10,
    w: 116,
    h: 32,
};
const MAP: Rect = Rect {
    x: 608,
    y: 10,
    w: 116,
    h: 32,
};
const PHYSICAL: Rect = Rect {
    x: 732,
    y: 10,
    w: 116,
    h: 32,
};
const BASE_CHECK: Duration = Duration::from_millis(500);

#[derive(Clone)]
struct Reviewed {
    observed: Observed,
    bindings: Vec<DisplayBinding>,
    config: Config,
    topology: Topology,
    projection: Projection,
}

impl Reviewed {
    fn new(observed: Observed, bindings: Vec<DisplayBinding>, config: Config) -> Result<Self> {
        ensure!(
            config.placements.len() == bindings.len() + 1
                && config.placements[0].display == observed.display
                && config
                    .placements
                    .iter()
                    .skip(1)
                    .map(|p| p.display)
                    .eq(bindings.iter().map(|b| b.display())),
            "Reviewed geometry mismatch"
        );
        let topology =
            display_geometry::topology(&config.placements).context("Invalid reviewed topology")?;
        ensure!(
            topology.connected(),
            "All CLIENTs must have a shared-edge path to BASE"
        );
        let projection =
            Projection::new(&topology, LIVE_AREA).context("Topology cannot be presented")?;
        Ok(Self {
            observed,
            bindings,
            config,
            topology,
            projection,
        })
    }

    fn matches(&self, observed: Observed, bindings: &[DisplayBinding]) -> bool {
        self.observed == observed && self.bindings == bindings
    }

    fn hit(&self, at: (usize, usize)) -> Option<Action> {
        let sample = self.projection.sample(&self.topology, at)?;
        usize::from(sample.id).checked_sub(1).map(Action::Select)
    }
}

/// Geometry is never inferred from thumbnails, discovery, or the disk.
/// All selected slots must be currently pinned input/3 sessions and SAFE.
fn bindings(entries: &[Entry]) -> Option<Vec<DisplayBinding>> {
    entries
        .iter()
        .map(|entry| {
            let v = &entry.viewer;
            if !v.input.permits_spatial()
                || !v.bound_mode
                || v.unsafe_input
                || v.gate.state() != InputState::Safe
                || v.input.status != Lane::Live
            {
                return None;
            }
            let b = v.input.binding()?;
            (v.input.display() == Some(b.display())).then_some(b)
        })
        .collect()
}

fn prepare_review(
    path: &Path,
    secret: &SecretKey,
    entries: &[Entry],
) -> Result<(Observed, Vec<DisplayBinding>, Store)> {
    let initial = bindings(entries).context("Start all bound input sessions first")?;
    let observed = topology_store::observe_base()?;
    let store = Store::new(
        path,
        secret.public(),
        entries.iter().map(|e| e.target.identity).collect(),
        observed,
    )?
    .with_displays(initial.iter().map(|b| b.display()).collect())?;
    Ok((observed, initial, store))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Toolbar {
    pub(super) ready: bool,
    pub(super) reviewed: bool,
    pub map: bool,
    pub(super) physical_ready: bool,
}

#[derive(Default)]
pub(super) struct Panel {
    review: Option<Reviewed>,
    map: bool,
    checked_base: Option<Instant>,
    notice: Option<&'static str>,
}

impl Panel {
    pub fn sync(&mut self, entries: &[Entry]) -> Toolbar {
        let current = bindings(entries);
        if let Some(review) = self.review.as_ref() {
            let changed = current.as_deref() != Some(review.bindings.as_slice());
            let check_base = self
                .checked_base
                .is_none_or(|at| at.elapsed() >= BASE_CHECK);
            let base_changed = if check_base && !changed {
                self.checked_base = Some(Instant::now());
                topology_store::observe_base().ok() != Some(review.observed)
            } else {
                false
            };
            if changed || base_changed {
                self.review = None;
                self.map = false;
                self.notice = Some("DISPLAY OR SESSION CHANGED / REVIEW LAYOUT AGAIN");
            }
        }
        Toolbar {
            ready: current.is_some(),
            reviewed: self.review.is_some(),
            map: self.map,
            physical_ready: self.review.is_some()
                && entries.iter().all(|e| e.viewer.input.spatial_entry_ready()),
        }
    }

    pub fn edit(
        &mut self,
        path: &Path,
        secret: &SecretKey,
        entries: &[Entry],
        parent: &mut Window,
    ) {
        let result = (|| -> Result<Reviewed> {
            let (observed, initial, store) = prepare_review(path, secret, entries)?;
            let mut names = vec!["BASE"];
            names.extend(entries.iter().map(|e| e.target.name.as_str()));
            let parent_handle = parent.get_window_handle() as usize;
            let config = topology_editor::edit_checked(&store, &names, || {
                parent.update();
                ensure!(
                    parent.is_open() && intralink_input_win::indicator_visible(parent_handle),
                    "Control workspace closed or minimized"
                );
                ensure!(
                    bindings(entries).as_deref() == Some(initial.as_slice()),
                    "Authenticated input session changed during review"
                );
                Ok(())
            })?;
            ensure!(
                bindings(entries).as_deref() == Some(initial.as_slice())
                    && topology_store::observe_base()? == observed,
                "Layout session changed"
            );
            Reviewed::new(observed, initial, config)
        })();
        match result {
            Ok(review) => {
                self.install(review);
            }
            Err(e) => {
                eprintln!("Layout review: {e:#}");
                self.notice = Some(if self.review.is_some() {
                    "LAYOUT EDIT CANCELED / PREVIOUS REVIEW RETAINED"
                } else {
                    "LAYOUT NOT REVIEWED / SELECT LAYOUT TO RETRY"
                });
            }
        }
    }

    fn install(&mut self, review: Reviewed) {
        self.review = Some(review);
        self.checked_base = Some(Instant::now());
        self.map = true;
        self.notice = None;
    }

    // Explicit generated fixture: exercise the production store and current
    // authenticated workers without pretending a human operated the editor.
    #[cfg(test)]
    pub(super) fn review_fixture(
        &mut self,
        path: &Path,
        secret: &SecretKey,
        entries: &[Entry],
    ) -> Result<()> {
        let (observed, initial, store) = prepare_review(path, secret, entries)?;
        store.save(&store.defaults())?;
        let config = store.load()?.context("Missing saved fixture topology")?;
        self.install(Reviewed::new(observed, initial, config)?);
        Ok(())
    }

    pub fn toggle_map(&mut self) {
        if self.review.is_some() {
            self.map = !self.map;
        }
    }

    pub fn paint(
        &self,
        overview: &mut Overview,
        entries: &[Entry],
        selected: usize,
        state: Toolbar,
    ) {
        let pixels = overview.control_pixels();
        if state.map
            && let Some(review) = self.review.as_ref()
        {
            overview::fill(pixels, LIVE_AREA, 0x182638);
            let mut names = vec!["BASE"];
            names.extend(entries.iter().map(|e| e.target.name.as_str()));
            spatial::render_cards(
                pixels,
                &review.topology,
                review.projection,
                Cards {
                    names: &names,
                    placements: &review.config.placements,
                    confirmed: (1 << review.config.placements.len()) - 1,
                    selected: Some((selected + 1) as u8),
                    ready: ((1u16 << entries.len()) - 1) as u8,
                    active: None,
                    editing: false,
                },
            );
            overview::fill(
                pixels,
                Rect {
                    x: 0,
                    y: 480,
                    w: overview::WIDTH,
                    h: 60,
                },
                0x101923,
            );
            draw_text(
                pixels,
                (16, 493),
                "GEOMETRY MAP / CLICK A CLIENT TO OPEN ITS LIVE VIEW",
                2,
                75,
                0xeff5fa,
            );
            draw_text(
                pixels,
                (16, 518),
                "BASE AND GAPS NEVER GRANT INPUT / PHYSICAL KVM REQUIRES ARM EDGES",
                1,
                120,
                0xa8b9ca,
            );
        }
        let caption = self.notice.unwrap_or(
            if entries.iter().any(|e| !e.viewer.input.permits_spatial()) {
                "REMOTE CARDS / TAILNET EDGES NEED EXPLICIT OPT-IN"
            } else if !state.ready {
                "START BOUND INPUT ON ALL CLIENTS TO REVIEW LAYOUT"
            } else if state.reviewed && !state.physical_ready {
                "TAILNET KVM WAITING FOR RECENT ACK <= 200MS"
            } else if state.reviewed {
                "LAYOUT REVIEWED / KVM IS INPUT ONLY / SAFE"
            } else {
                "ALL INPUTS READY / REVIEW YOUR DISPLAY LAYOUT"
            },
        );
        overview::fill(
            pixels,
            Rect {
                x: 0,
                y: 28,
                w: 480,
                h: 22,
            },
            0x101923,
        );
        draw_text(pixels, (12, 34), caption, 1, 78, 0xa8b9ca);
        button(pixels, LAYOUT, "LAYOUT", state.ready);
        button(
            pixels,
            MAP,
            if state.map { "CARDS" } else { "MAP" },
            state.reviewed,
        );
        button(pixels, PHYSICAL, "KVM", state.physical_ready);
    }

    pub fn hit(
        &self,
        layout: overview::Layout,
        point: Option<(usize, usize)>,
        selected: usize,
        state: Toolbar,
    ) -> Option<Action> {
        let (x, y) = point?;
        let (x, y) = (x / 2, y / 2);
        if LAYOUT.contains(x, y) {
            return state.ready.then_some(Action::Layout);
        }
        if MAP.contains(x, y) {
            return state.reviewed.then_some(Action::Map);
        }
        if PHYSICAL.contains(x, y) {
            return state.physical_ready.then_some(Action::Physical);
        }
        if state.map {
            if overview::BACK.contains(x, y) {
                return Some(Action::Select(selected));
            }
            return self.review.as_ref()?.hit((x, y));
        }
        card_hit(layout, point, selected)
    }

    pub async fn physical(
        &mut self,
        entries: &mut [Entry],
        overview: &mut Overview,
        window: &mut Window,
    ) -> Result<()> {
        let review = self
            .review
            .clone()
            .context("Review physical topology first")?;
        let current = bindings(entries).context("Current input sessions unavailable")?;
        if !entries.iter().all(|e| e.viewer.input.spatial_entry_ready()) {
            self.notice = Some("TAILNET KVM NEEDS RECENT ACK <= 200MS / RETRY");
            return Ok(());
        }
        ensure!(
            review.matches(topology_store::observe_base()?, &current),
            "Display or session changed; review topology again"
        );
        // All visual gates are SAFE. The separate physical engine is now
        // the sole owner of the already-approved input lanes. Its explicit
        // ARM EDGES indicator still requires a fresh local click.
        overview.clear();
        overview.begin_control();
        let pixels = overview.control_pixels();
        pixels.fill(0x101923);
        draw_text(
            pixels,
            (24, 36),
            "INTRALINK / PHYSICAL KVM",
            3,
            48,
            0x63ddc2,
        );
        draw_text(
            pixels,
            (24, 140),
            "USE THE SEPARATE ARM EDGES INDICATOR",
            2,
            70,
            0xeff5fa,
        );
        draw_text(
            pixels,
            (24, 190),
            "VIDEO WORKERS REMAIN CONNECTED / VISUAL INPUT DISABLED",
            2,
            75,
            0xa8b9ca,
        );
        draw_text(
            pixels,
            (24, 238),
            "F12 OR ESC IN THE CONTROL PANEL / CLOSE OR MINIMIZE TO STOP",
            1,
            120,
            0xa8b9ca,
        );
        window
            .update_with_buffer(overview.pixels(), overview::WIDTH, overview::HEIGHT)
            .map_err(|e| anyhow::anyhow!("Physical workspace: {e}"))?;
        for entry in entries.iter() {
            entry.priority(ViewPriority::Background);
        }
        let tailnet_preview = entries.iter().any(|e| e.viewer.input.online.is_some());
        let slots: Vec<Slot> = entries
            .iter_mut()
            .map(|e| {
                e.viewer
                    .input
                    .slot
                    .take()
                    .expect("Validated bound input slot")
            })
            .collect();
        let result = desktop_edges::run(
            review.config,
            review.observed,
            &slots,
            SourceMode::CompactRaw,
            Some(window),
            tailnet_preview,
        )
        .await;
        // Restore ownership of the workers before returning either result.
        // On error, cancel every input worker before any further UI action.
        for (entry, slot) in entries.iter_mut().zip(slots) {
            entry.viewer.input.slot = Some(slot);
            if result.is_err() {
                entry.viewer.unsafe_input = true;
                entry.viewer.input.cancel();
            }
        }
        self.notice = Some("PHYSICAL KVM STOPPED / INPUT SAFE / RE-ARM EXPLICITLY");
        overview.clear();
        result
    }
}

fn button(pixels: &mut [u32], rect: Rect, label: &str, enabled: bool) {
    overview::fill(pixels, rect, if enabled { 0x08685c } else { 0x35404e });
    let n = label.len();
    draw_text(
        pixels,
        (rect.x + (rect.w - n * 12) / 2, rect.y + 9),
        label,
        2,
        n,
        0xeff5fa,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::display_geometry::Placement;
    use iroh::SecretKey;

    fn fixture() -> Result<Reviewed> {
        let d = Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        };
        let observed = Observed {
            monitor: 1,
            display: d,
        };
        let bindings = vec![
            DisplayBinding::new([1; 32], 7, d).unwrap(),
            DisplayBinding::new([2; 32], 8, d).unwrap(),
        ];
        let dir = tempfile::tempdir()?;
        let store = Store::new(
            &dir.path().join("vault"),
            SecretKey::generate().public(),
            vec![
                SecretKey::generate().public(),
                SecretKey::generate().public(),
            ],
            observed,
        )?
        .with_displays(vec![d, d])?;
        let mut config = store.defaults();
        config.placements = vec![
            Placement {
                id: 0,
                x: 0,
                y: 0,
                display: d,
            },
            Placement {
                id: 1,
                x: 1920,
                y: 300,
                display: d,
            },
            Placement {
                id: 2,
                x: -1920,
                y: 0,
                display: d,
            },
        ];
        store.save(&config)?;
        Reviewed::new(
            observed,
            bindings,
            store.load()?.context("Missing saved layout")?,
        )
    }

    #[test]
    fn persistent_map_selects_only_client_geometry_and_invalidates_new_approval() -> Result<()> {
        let r = fixture()?;
        for screen in r.topology.screens() {
            let rect = r.projection.rect(*screen);
            let expected = usize::from(screen.id).checked_sub(1).map(Action::Select);
            assert_eq!(r.hit((rect.x + rect.w / 2, rect.y + rect.h / 2)), expected);
        }
        assert_eq!(r.hit((0, 0)), None);
        let mut changed = r.bindings.clone();
        changed[0] = DisplayBinding::new([3; 32], 7, changed[0].display()).unwrap();
        assert!(!r.matches(r.observed, &changed));
        assert!(!r.matches(
            Observed {
                monitor: 2,
                ..r.observed
            },
            &r.bindings
        ));
        assert!(r.matches(r.observed, &r.bindings));
        // The geometric gap above the offset right-hand screen is inert.
        let a = r.projection.rect(r.topology.screens()[0]);
        let b = r.projection.rect(r.topology.screens()[1]);
        assert!(b.y > a.y);
        assert_eq!(r.hit((b.x + b.w / 2, a.y)), None);
        Ok(())
    }

    #[test]
    fn toolbar_does_not_grant_unreviewed_physical_mode() -> Result<()> {
        let panel = Panel::default();
        let layout = overview::Layout::new(2).unwrap();
        let at = |r: Rect| Some((r.x * 2, r.y * 2));
        let off = Toolbar {
            ready: false,
            reviewed: false,
            map: false,
            physical_ready: false,
        };
        assert_eq!(panel.hit(layout, at(LAYOUT), 0, off), None);
        assert_eq!(panel.hit(layout, at(PHYSICAL), 0, off), None);
        let ready = Toolbar { ready: true, ..off };
        assert_eq!(
            panel.hit(layout, at(LAYOUT), 0, ready),
            Some(Action::Layout)
        );
        assert_eq!(panel.hit(layout, at(PHYSICAL), 0, ready), None);
        assert_eq!(panel.hit(layout, at(MAP), 0, ready), None);
        Ok(())
    }
}
