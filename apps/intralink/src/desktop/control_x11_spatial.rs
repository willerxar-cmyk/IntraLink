//! Identity-bound local topology review in the existing native BASE window.
//! Layout/map mode is SAFE-only; it never owns an input lane or sends input.
use super::*;
use crate::topology_store::{Observed, Store};
use intralink_core::overview::Rect;
use intralink_input_x11::DisplayObservation;
use std::path::{Path, PathBuf};

#[path = "control_x11_spatial_edit.rs"]
mod edit;
pub(super) use edit::EditAction;
pub(super) use edit::Layout;
use edit::{BG, Draft, button, label};

const CHECK: Duration = Duration::from_millis(500);
const LAYOUT: Rect = overview::MODE;
const MAP: Rect = overview::FULLSCREEN;
const PHYSICAL: Rect = Rect {
    x: 424,
    y: 10,
    w: 116,
    h: 32,
};

#[derive(Clone, PartialEq, Eq)]
struct Snapshot {
    observed: DisplayObservation,
    bindings: Vec<DisplayBinding>,
}
impl Snapshot {
    fn new(bindings: Vec<DisplayBinding>) -> Result<Self> {
        Ok(Self {
            observed: intralink_input_x11::observe_primary()?,
            bindings,
        })
    }
}
struct Reviewed {
    snapshot: Snapshot,
    layout: Layout,
}
#[derive(Clone)]
pub(super) struct PhysicalReview {
    pub observed: DisplayObservation,
    pub layout: Layout,
    bindings: Vec<DisplayBinding>,
}
impl PhysicalReview {
    pub fn valid(&self, entries: &[Entry]) -> bool {
        entries.len() == self.bindings.len()
            && entries.iter().zip(&self.bindings).all(|(e, b)| {
                e.input.permits_spatial()
                    && e.input.status == Lane::Live
                    && e.target.mode.bound_display
                    && e.input.binding() == Some(*b)
            })
    }
}
struct Editing {
    snapshot: Snapshot,
    draft: Draft,
}

/// The revision identifies the exact local presentation. A pressed gesture
/// from an obsolete presentation must not authorize a different action.
#[derive(Default)]
pub(super) struct Panel {
    path: Option<PathBuf>,
    live: Option<Vec<DisplayBinding>>,
    reviewed: Option<Reviewed>,
    editing: Option<Editing>,
    map: bool,
    checked: Option<Instant>,
    notice: Option<&'static str>,
    revision: u64,
    painted: Option<u64>,
    physical_ready: bool,
}
fn bindings(entries: &[Entry]) -> Option<Vec<DisplayBinding>> {
    entries
        .iter()
        .map(|e| {
            if !e.input.permits_spatial()
                || e.input.status != Lane::Live
                || !e.target.mode.bound_display
            {
                return None;
            }
            let binding = e.input.binding()?;
            (e.input.display() == Some(binding.display())).then_some(binding)
        })
        .collect()
}
impl Panel {
    pub fn set_path(&mut self, path: &Path) {
        self.path = Some(path.to_path_buf());
    }
    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.painted = None;
    }
    fn invalidate(&mut self) {
        if self.reviewed.is_some() || self.editing.is_some() || self.map {
            self.reviewed = None;
            self.physical_ready = false;
            self.editing = None;
            self.map = false;
            self.notice = Some("DISPLAY OR SESSION CHANGED / REVIEW AGAIN");
            self.changed();
        }
    }
    fn sync_bindings(&mut self, live: Option<Vec<DisplayBinding>>) {
        if live != self.live {
            self.live = live;
            self.invalidate();
            self.changed();
        }
    }
    pub fn sync(&mut self, entries: &[Entry]) {
        self.sync_bindings(bindings(entries));
        let ready =
            self.reviewed.is_some() && entries.iter().all(|e| e.input.spatial_entry_ready());
        if ready != self.physical_ready {
            self.physical_ready = ready;
            self.changed();
        }
        if (self.editing.is_some() || self.reviewed.is_some())
            && self.checked.is_none_or(|t| t.elapsed() >= CHECK)
        {
            self.checked = Some(Instant::now());
            let observation = intralink_input_x11::observe_primary().ok();
            if self
                .reviewed
                .as_ref()
                .is_some_and(|r| Some(r.snapshot.observed) != observation)
                || self
                    .editing
                    .as_ref()
                    .is_some_and(|r| Some(r.snapshot.observed) != observation)
            {
                self.invalidate();
            }
        }
    }
    fn ready(&self) -> bool {
        self.path.is_some() && self.live.is_some()
    }
    pub fn current(&self) -> bool {
        self.painted == Some(self.revision)
    }
    pub fn mark_painted(&mut self) {
        self.painted = Some(self.revision);
    }
    pub fn physical_finished(&mut self, reason: &'static str) {
        self.notice = Some(reason);
        self.changed();
    }
    pub fn is_spatial(&self) -> bool {
        self.map || self.editing.is_some()
    }
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }
    #[cfg(test)]
    pub(super) fn fixture_rect(&self, id: u8) -> Option<Rect> {
        if let Some(edit) = &self.editing {
            return edit.draft.layout.rect(id);
        }
        self.reviewed.as_ref()?.layout.rect(id)
    }

    pub fn edit_event(&mut self, poll: &Poll, window: &Window) -> Result<Option<Action>> {
        if !self.current() {
            return Ok(None);
        }
        let Some(edit) = self.editing.as_mut() else {
            return Ok(None);
        };
        edit.draft.event(poll, window)
    }
    pub fn hit(
        &self,
        layout: overview::Layout,
        p: (usize, usize),
        selected: usize,
    ) -> Option<Action> {
        if !self.current() || self.editing() {
            return None;
        }
        if PHYSICAL.contains(p.0, p.1) {
            return self.physical_ready.then_some(Action::Physical);
        }
        if LAYOUT.contains(p.0, p.1) {
            return self.ready().then_some(Action::Layout);
        }
        if MAP.contains(p.0, p.1) {
            return self.reviewed.is_some().then_some(Action::Map);
        }
        if self.map {
            if overview::BACK.contains(p.0, p.1) {
                return Some(Action::Select(selected));
            }
            return self
                .reviewed
                .as_ref()?
                .layout
                .hit(p)
                .and_then(|id| usize::from(id).checked_sub(1))
                .map(Action::Select);
        }
        super::overview_action(layout, p, selected)
    }
    pub fn physical_review(&self, entries: &[Entry]) -> Result<PhysicalReview> {
        ensure!(
            self.current() && !self.editing(),
            "No current SAFE reviewed layout"
        );
        let review = self
            .reviewed
            .as_ref()
            .context("Review and save the layout first")?;
        let current = Snapshot::new(bindings(entries).context("A bound input lane ended")?)?;
        ensure!(
            entries.iter().all(|e| e.input.spatial_entry_ready()),
            "Tailnet KVM needs recent input ACKs within 200ms; retry with a stable route"
        );
        ensure!(
            current == review.snapshot,
            "Display or session changed; review again"
        );
        Ok(PhysicalReview {
            observed: review.snapshot.observed,
            layout: review.layout.clone(),
            bindings: review.snapshot.bindings.clone(),
        })
    }
    fn open_editor(&mut self, entries: &[Entry], secret: &SecretKey) -> Result<()> {
        let current = bindings(entries).context("Start every bound input lane first")?;
        let snapshot = Snapshot::new(current)?;
        let store = Store::new(
            self.path.as_deref().context("Missing topology path")?,
            secret.public(),
            entries.iter().map(|e| e.target.identity).collect(),
            Observed {
                monitor: snapshot.observed.monitor,
                display: snapshot.observed.display,
            },
        )?
        .with_displays(snapshot.bindings.iter().map(|b| b.display()).collect())?;
        let draft = Draft::open(store)?;
        self.editing = Some(Editing { snapshot, draft });
        self.checked = Some(Instant::now());
        Ok(())
    }
    fn save(&mut self, entries: &[Entry]) -> Result<()> {
        let edit = self.editing.as_ref().context("No local layout draft")?;
        let current = Snapshot::new(bindings(entries).context("A bound input lane ended")?)?;
        ensure!(
            edit.snapshot == current,
            "Session or local display changed during review"
        );
        ensure!(
            edit.draft.layout.connected(),
            "Connect every CLIENT to BASE"
        );
        edit.draft.store.save(&edit.draft.layout.config)?;
        let edit = self.editing.take().expect("Reviewed draft");
        self.reviewed = Some(Reviewed {
            snapshot: edit.snapshot,
            layout: edit.draft.layout,
        });
        self.map = true;
        self.physical_ready = entries.iter().all(|e| e.input.spatial_entry_ready());
        self.notice = Some("LAYOUT SAVED / SELECT A CLIENT / INPUT SAFE");
        Ok(())
    }
    pub fn action(&mut self, action: Action, entries: &[Entry], secret: &SecretKey) {
        self.sync(entries);
        if !self.current() {
            return;
        }
        let result = match action {
            Action::Layout if self.ready() => self.open_editor(entries, secret),
            Action::Map if self.reviewed.is_some() => {
                self.map = !self.map;
                Ok(())
            }
            Action::LayoutEdit(EditAction::Cancel) => {
                self.editing = None;
                Ok(())
            }
            Action::LayoutEdit(EditAction::Save) => self.save(entries),
            Action::LayoutEdit(a) => self
                .editing
                .as_mut()
                .context("No local layout draft")
                .and_then(|e| e.draft.edit(a)),
            _ => return,
        };
        if let Err(error) = result {
            eprintln!("Local layout: {error:#}");
            self.notice = Some("LAYOUT ACTION REJECTED / REVIEW AGAIN");
            if matches!(action, Action::LayoutEdit(EditAction::Save)) {
                // Fail closed: no new review or map authority from a failed save.
                self.invalidate();
            }
        }
        self.changed();
    }
    pub fn paint(&self, view: &mut Overview, entries: &[Entry], selected: usize) {
        let canvas = view.control_pixels();
        let names: Vec<_> = std::iter::once("BASE")
            .chain(entries.iter().map(|e| e.target.name.as_str()))
            .collect();
        if let Some(edit) = self.editing.as_ref() {
            edit.draft.paint(canvas, &names);
            return;
        }
        if self.map
            && let Some(review) = self.reviewed.as_ref()
        {
            canvas.fill(BG);
            label(canvas, (12, 11), "INTRALINK / DISPLAY MAP", 2, 0xeff5fa);
            label(
                canvas,
                (12, 33),
                "SELECT A CLIENT / INPUT SAFE",
                1,
                0xa8b9ca,
            );
            review
                .layout
                .paint(canvas, &names, Some((selected + 1) as u8), false);
            button(canvas, overview::BACK, "BACK", true);
            label(
                canvas,
                (16, 498),
                self.notice
                    .unwrap_or("REVIEWED GEOMETRY / NO INPUT AUTHORITY"),
                1,
                0x63ddc2,
            );
            label(
                canvas,
                (16, 515),
                "BASE AND GAPS ARE NOT CLIENTS / ARM INPUT SEPARATELY",
                1,
                0xa8b9ca,
            );
        }
        button(canvas, PHYSICAL, "KVM", self.physical_ready);
        button(canvas, LAYOUT, "LAYOUT", self.ready());
        button(
            canvas,
            MAP,
            if self.map { "CARDS" } else { "MAP" },
            self.reviewed.is_some(),
        );
        if !self.ready() {
            label(
                canvas,
                (12, 45),
                if entries.iter().any(|e| !e.input.permits_spatial()) {
                    "REMOTE CARDS / REMOTE EDGES NEED OPT-IN"
                } else {
                    "START EVERY INPUT/3 LANE TO ARRANGE"
                },
                1,
                0xffbd70,
            );
        } else if self.reviewed.is_some() && !self.physical_ready && !self.map {
            label(
                canvas,
                (12, 45),
                "REMOTE KVM WAITING FOR ACK <= 200MS",
                1,
                0xffbd70,
            );
        } else if !self.map
            && let Some(notice) = self.notice
        {
            label(canvas, (12, 45), notice, 1, 0x63ddc2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{topology_portal_mode::Mode, topology_store::Config};
    use intralink_core::display_geometry::{Display, Placement};
    #[test]
    fn equal_geometry_new_nonce_invalidates_the_painted_review() {
        let d = Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        };
        let first = DisplayBinding::new([1; 32], 42, d).unwrap();
        let next = DisplayBinding::new([2; 32], 42, d).unwrap();
        let mut panel = Panel::default();
        panel.sync_bindings(Some(vec![first]));
        panel.map = true;
        panel.mark_painted();
        panel.sync_bindings(Some(vec![first]));
        assert!(panel.current() && panel.map);
        panel.sync_bindings(Some(vec![next]));
        assert!(!panel.current() && !panel.map);
        assert_eq!(panel.live, Some(vec![next]));
    }
    #[test]
    fn map_selection_does_not_grant_input_and_invalidation_discards_review() {
        let display = Display {
            width: 1024,
            height: 768,
            scale: 100,
            rotation: 0,
        };
        let layout = Layout::new(Config {
            placements: vec![
                Placement {
                    id: 0,
                    x: 0,
                    y: 0,
                    display,
                },
                Placement {
                    id: 1,
                    x: 1024,
                    y: 200,
                    display,
                },
            ],
            portal: Mode::Full,
        })
        .unwrap();
        let base = layout.rect(0).unwrap();
        let client = layout.rect(1).unwrap();
        assert_eq!(layout.hit((base.x, base.y)), Some(0));
        assert_eq!(layout.hit((client.x, client.y)), Some(1));
        assert_eq!(layout.hit((client.x, base.y)), None);
        let mut panel = Panel::default();
        assert!(!panel.current());
        panel.mark_painted();
        assert!(panel.current());
        panel.map = true;
        panel.invalidate();
        assert!(!panel.current() && !panel.map);
        assert!(
            panel
                .hit(overview::Layout::new(2).unwrap(), (client.x, client.y), 0)
                .is_none()
        );
    }
}
