use super::rules::{PendingExclusionRelease, ReleaseState};
use super::{
    AppRef, DeskView, Desktop, Hiding, Move, Observed, Rect, Screen, WindowId, WindowTraits,
    screen_for,
};
use crate::runtime::action::AppId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Identity {
    pub pid: i32,
    pub started: (u64, u64),
    pub bundle_id: String,
    pub identifier: String,
    pub number: u32,
}

pub type TabChange = (Identity, Identity);

pub struct ParkedWindow {
    pub identity: Identity,
    pub parked: Rect,
    pub others: Vec<u32>,
}

#[derive(Debug)]
pub enum IdentityError {
    Window {
        number: Option<u32>,
        reason: &'static str,
    },
    Unanswered,
    Read(String),
}

impl From<String> for IdentityError {
    fn from(reason: String) -> Self {
        Self::Read(reason)
    }
}

impl From<IdentityError> for String {
    fn from(error: IdentityError) -> Self {
        match error {
            IdentityError::Window { reason, .. } => reason.into(),
            IdentityError::Unanswered => APP_NOT_ANSWERING.into(),
            IdentityError::Read(reason) => reason,
        }
    }
}

impl Identity {
    pub(crate) fn refusal(&self, reason: &'static str) -> IdentityError {
        IdentityError::Window {
            number: Some(self.number),
            reason,
        }
    }
}

pub type Topology = Vec<(u32, Rect)>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReleaseReport {
    pub released_ids: BTreeSet<WindowId>,
    pub blocked: Vec<PendingExclusionRelease>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    identity: Identity,
    #[serde(skip)]
    app_name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    app_ids: Vec<AppId>,
    #[serde(default, skip_serializing_if = "WindowTraits::is_unknown")]
    traits: WindowTraits,
    desk: String,
    display: String,
    original: Rect,
    original_area: Rect,
    activation: Rect,
    parked: Rect,
}

impl Identity {
    pub(crate) fn is_window_of(&self, other: &Identity) -> bool {
        (self.pid, self.started, self.number) == (other.pid, other.started, other.number)
    }
}

impl Entry {
    /// The record of this window waiting to leave exclusion, as Benches and
    /// the manager report it.
    fn pending(&self, state: ReleaseState, reason: Option<String>) -> PendingExclusionRelease {
        PendingExclusionRelease {
            bundle_id: self.identity.bundle_id.clone(),
            app_name: self.app_name.clone(),
            workspace: self.desk.clone(),
            state,
            reason,
        }
    }

    fn app(&self) -> AppRef<'_> {
        AppRef {
            bundle_id: Some(&self.identity.bundle_id),
            app_ids: &self.app_ids,
            name: &self.app_name,
            traits: &self.traits,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Visibility {
    #[default]
    Unchanged,
    Minimise,
    Restore,
}

impl Visibility {
    fn restore_for(hiding: Hiding) -> Self {
        match hiding {
            Hiding::Park => Self::Unchanged,
            Hiding::Minimise => Self::Restore,
        }
    }

    fn reversed(self) -> Self {
        match self {
            Self::Unchanged => Self::Unchanged,
            Self::Minimise => Self::Restore,
            Self::Restore => Self::Minimise,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Transition {
    identity: Identity,
    before: Rect,
    after: Rect,
    #[serde(skip)]
    id: WindowId,
    #[serde(skip)]
    visibility: Visibility,
}

#[derive(Default, Serialize, Deserialize)]
struct Journal {
    entries: Vec<Entry>,
    pending: Vec<Transition>,
}

const WAITING_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Isolation {
    path: Option<PathBuf>,
    journal: Journal,
    load_error: Option<String>,
    parked: BTreeMap<WindowId, Entry>,
    revealed: Option<WindowId>,
    held_back: BTreeSet<WindowId>,
    kept: BTreeSet<WindowId>,
    left: BTreeMap<WindowId, Identity>,
    waiting: Vec<Entry>,
    waiting_retry: Option<std::time::Instant>,
    only_unreachable: bool,
    topology: Option<Topology>,
    pending: bool,
    declined: Option<String>,
    skipped: BTreeMap<WindowId, String>,
    unanswered: BTreeSet<WindowId>,
    used: bool,
}

fn read(path: &Path) -> Result<Journal, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Journal::default()),
        Err(error) => return Err(error.to_string()),
    };
    let (version, journal) =
        serde_json::from_slice::<(u8, Journal)>(&bytes).map_err(|error| error.to_string())?;
    if version != 1 {
        return Err("Unknown Workspace recovery journal version.".into());
    }
    let valid_frame = |frame: Rect| {
        frame.width > 0
            && frame.height > 0
            && frame.x.checked_add(frame.width).is_some()
            && frame.y.checked_add(frame.height).is_some()
    };
    let mut identities = BTreeSet::new();
    let entries_valid = journal.entries.iter().all(|entry| {
        let id = &entry.identity;
        id.pid > 0
            && id.number > 0
            && !id.bundle_id.is_empty()
            && !entry.display.is_empty()
            && valid_frame(entry.original)
            && valid_frame(entry.activation)
            && valid_frame(entry.original_area)
            && valid_frame(entry.parked)
            && identities.insert(id)
    });
    if !entries_valid
        || !journal.pending.iter().all(|change| {
            identities.contains(&change.identity)
                && valid_frame(change.before)
                && valid_frame(change.after)
        })
    {
        return Err("The Workspace recovery journal is invalid.".into());
    }
    Ok(journal)
}

fn save(path: &Path, journal: &Journal) -> Result<(), String> {
    write_journal(path, journal, true)
}

fn save_switch(path: &Path, journal: &Journal) -> Result<(), String> {
    write_journal(path, journal, !journal.pending.is_empty())
}

fn write_journal(path: &Path, journal: &Journal, sync_folder: bool) -> Result<(), String> {
    let bytes = serde_json::to_vec(&(1, journal)).map_err(|error| error.to_string())?;
    crate::runtime::config::write_atomic(path, &bytes).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    if sync_folder && let Some(folder) = path.parent() {
        std::fs::File::open(folder)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| error.to_string())?;
    }
    #[cfg(not(unix))]
    let _ = sync_folder;
    Ok(())
}

pub(crate) fn admit(topology: &Topology, screens: &[Screen]) -> Result<Option<String>, String> {
    let matched = |screen: &Screen| {
        topology
            .iter()
            .filter(|(_, bounds)| fits(screen.work_area, *bounds))
            .count()
    };
    let usable: Vec<(u32, Rect)> = topology
        .iter()
        .copied()
        .filter(|(_, bounds)| {
            screens
                .iter()
                .filter(|screen| fits(screen.work_area, *bounds))
                .count()
                == 1
        })
        .collect();
    if usable.is_empty() {
        return Err(if cfg!(target_os = "macos") {
            "The display arrangement does not match the screens macOS reports.".into()
        } else {
            "The display arrangement does not match the connected displays.".into()
        });
    }
    let mut notes = Vec::new();
    let skipped: Vec<&str> = screens
        .iter()
        .filter(|screen| matched(screen) != 1)
        .map(|screen| screen.name.as_str())
        .collect();
    if !skipped.is_empty() {
        notes.push(format!(
            "Skipped {}: a mirrored or inactive display, so its windows stay where they are.",
            skipped.join(" and ")
        ));
    }
    let blocked: Vec<&str> = usable
        .iter()
        .filter(|&&(id, bounds)| {
            parking_frame(bounds, (id, bounds), topology)
                .is_none_or(|parked| !clear_of_others(parked, id, topology))
        })
        .filter_map(|&(_, bounds)| {
            screens
                .iter()
                .find(|screen| fits(screen.work_area, bounds))
                .map(|screen| screen.name.as_str())
        })
        .collect();
    if !blocked.is_empty() {
        notes.push(format!(
            "Other displays touch both bottom corners of {}, so a sliver of a hidden window may show.",
            blocked.join(" and ")
        ));
    }
    Ok((!notes.is_empty()).then(|| notes.join(" ")))
}

fn fits(frame: Rect, bounds: Rect) -> bool {
    frame.width > 0
        && frame.height > 0
        && frame.x >= bounds.x
        && frame.y >= bounds.y
        && i64::from(frame.x) + i64::from(frame.width)
            <= i64::from(bounds.x) + i64::from(bounds.width)
        && i64::from(frame.y) + i64::from(frame.height)
            <= i64::from(bounds.y) + i64::from(bounds.height)
}

fn offscreen(frame: Rect, topology: &Topology) -> bool {
    topology.iter().all(|(_, bounds)| {
        i64::from(frame.x) + i64::from(frame.width) <= i64::from(bounds.x)
            || i64::from(bounds.x) + i64::from(bounds.width) <= i64::from(frame.x)
            || i64::from(frame.y) + i64::from(frame.height) <= i64::from(bounds.y)
            || i64::from(bounds.y) + i64::from(bounds.height) <= i64::from(frame.y)
    })
}

const SLIVER: i64 = 64;

fn intersects(a: Rect, b: Rect) -> bool {
    i64::from(a.x) < i64::from(b.x) + i64::from(b.width)
        && i64::from(b.x) < i64::from(a.x) + i64::from(a.width)
        && i64::from(a.y) < i64::from(b.y) + i64::from(b.height)
        && i64::from(b.y) < i64::from(a.y) + i64::from(a.height)
}

fn clear_of_others(frame: Rect, display: u32, topology: &Topology) -> bool {
    topology
        .iter()
        .all(|&(id, bounds)| id == display || !intersects(frame, bounds))
}

fn blocked_area(frame: Rect, display: u32, topology: &Topology) -> i64 {
    topology
        .iter()
        .filter(|&&(id, _)| id != display)
        .map(|&(_, bounds)| {
            let wide = (i64::from(frame.x) + i64::from(frame.width))
                .min(i64::from(bounds.x) + i64::from(bounds.width))
                - i64::from(frame.x).max(i64::from(bounds.x));
            let high = (i64::from(frame.y) + i64::from(frame.height))
                .min(i64::from(bounds.y) + i64::from(bounds.height))
                - i64::from(frame.y).max(i64::from(bounds.y));
            wide.max(0) * high.max(0)
        })
        .sum()
}

fn corner_frames(frame: Rect, bounds: Rect) -> Vec<Rect> {
    let Some(y) = bounds
        .y
        .checked_add(bounds.height)
        .and_then(|y| y.checked_sub(1))
    else {
        return Vec::new();
    };
    let right = bounds
        .x
        .checked_add(bounds.width)
        .and_then(|x| x.checked_sub(1));
    let left = bounds
        .x
        .checked_sub(frame.width)
        .and_then(|x| x.checked_add(1));
    [right, left]
        .into_iter()
        .flatten()
        .map(|x| Rect { x, y, ..frame })
        .filter(|parked| {
            parked.x.checked_add(parked.width).is_some()
                && parked.y.checked_add(parked.height).is_some()
        })
        .collect()
}

fn corner_free(frame: Rect, (id, bounds): (u32, Rect), topology: &Topology) -> bool {
    corner_frames(frame, bounds)
        .iter()
        .any(|parked| clear_of_others(*parked, id, topology))
}

fn side_frames(frame: Rect, bounds: Rect) -> Vec<Rect> {
    let y = (i64::from(bounds.y) + i64::from(bounds.height) - i64::from(frame.height))
        .max(i64::from(bounds.y));
    corner_frames(frame, bounds)
        .into_iter()
        .filter_map(|corner| {
            let parked = Rect {
                y: i32::try_from(y).ok()?,
                ..corner
            };
            parked.y.checked_add(parked.height).map(|_| parked)
        })
        .collect()
}

fn parking_frame(frame: Rect, (id, bounds): (u32, Rect), topology: &Topology) -> Option<Rect> {
    let clear = |parked: &Rect| clear_of_others(*parked, id, topology);
    let corners = corner_frames(frame, bounds);
    corners
        .iter()
        .copied()
        .find(clear)
        .or_else(|| side_frames(frame, bounds).into_iter().find(clear))
        .or_else(|| {
            corners
                .into_iter()
                .min_by_key(|parked| blocked_area(*parked, id, topology))
        })
}

fn near_parking(frame: Rect, display: (u32, Rect), topology: &Topology, corner: bool) -> bool {
    let corner_y = i64::from(display.1.y) + i64::from(display.1.height) - 1;
    !corner_free(frame, display, topology)
        && parking_frame(frame, display, topology).is_some_and(|parked| {
            (corner || i64::from(parked.y) != corner_y)
                && (i64::from(parked.x) - i64::from(frame.x)).abs() <= SLIVER
                && (i64::from(parked.y) - i64::from(frame.y)).abs() <= SLIVER
        })
}

fn in_corner(frame: Rect, (id, bounds): (u32, Rect), topology: &Topology) -> bool {
    let (x, y) = (i64::from(frame.x), i64::from(frame.y));
    let (right, bottom) = (x + i64::from(frame.width), y + i64::from(frame.height));
    let left_edge = i64::from(bounds.x);
    let right_edge = left_edge + i64::from(bounds.width);
    let bottom_edge = i64::from(bounds.y) + i64::from(bounds.height);
    let bottom_right = (right_edge - SLIVER..right_edge).contains(&x) && right > right_edge;
    let bottom_left = (left_edge + 1..=left_edge + SLIVER).contains(&right) && x < left_edge;
    if !(bottom_right || bottom_left) {
        return false;
    }
    let in_bottom_corner = bottom > bottom_edge && y < bottom_edge && {
        let shown_width = right.min(right_edge) - x.max(left_edge);
        let shown_height = bottom_edge - y;
        let clamped_strip = y >= bottom_edge - i64::from(bounds.height) / 4
            && shown_width * shown_height <= SLIVER * SLIVER;
        shown_height <= SLIVER || clamped_strip
    };
    if in_bottom_corner {
        clear_of_others(frame, id, topology) || near_parking(frame, (id, bounds), topology, true)
    } else {
        near_parking(frame, (id, bounds), topology, false)
    }
}

pub(crate) fn hidden(frame: Rect, topology: &Topology) -> bool {
    offscreen(frame, topology)
        || topology
            .iter()
            .any(|&display| in_corner(frame, display, topology))
}

#[cfg(any(target_os = "macos", test))]
fn hidden_everywhere(frame: Rect, topology: Option<&Topology>) -> bool {
    topology.is_none_or(|topology| hidden(frame, topology))
}

fn parking_display(
    screens: &[Screen],
    topology: &Topology,
    display: &str,
    frame: Rect,
) -> Option<(u32, Rect)> {
    let screen = screens
        .iter()
        .find(|screen| screen.id == display)
        .unwrap_or_else(|| screen_for(screens, frame));
    topology
        .iter()
        .copied()
        .find(|&(_, bounds)| fits(screen.work_area, bounds))
}

fn restore_frame(entry: &Entry, screens: &[Screen]) -> Result<Rect, String> {
    if screens.is_empty() {
        return Err("No display is available for Workspace recovery.".into());
    }
    if let Some(screen) = screens.iter().find(|screen| screen.id == entry.display)
        && (screen.work_area == entry.original_area || fits(entry.original, screen.work_area))
    {
        return Ok(entry.original);
    }
    let area = screens
        .iter()
        .find(|screen| screen.id == entry.display)
        .unwrap_or_else(|| screen_for(screens, entry.original))
        .work_area;
    let width = entry.original.width.min(area.width);
    let height = entry.original.height.min(area.height);
    Ok(Rect {
        x: entry.original.x.clamp(area.x, area.x + area.width - width),
        y: entry
            .original
            .y
            .clamp(area.y, area.y + area.height - height),
        width,
        height,
    })
}

fn accepts_frame(frame: Rect, actual: Rect, topology: &Topology) -> bool {
    actual == frame
        || topology.iter().any(|&display| {
            in_corner(frame, display, topology) && in_corner(actual, display, topology)
        })
}

fn reached(frame: Rect, actual: Rect, topology: &Topology) -> bool {
    if accepts_frame(frame, actual, topology) {
        return true;
    }
    if hidden(frame, topology) || hidden(actual, topology) {
        return false;
    }
    if (actual.x, actual.y) == (frame.x, frame.y) {
        return true;
    }
    let (x, y) = frame.centre();
    let (actual_x, actual_y) = actual.centre();
    topology
        .iter()
        .any(|(_, bounds)| bounds.contains(x, y) && bounds.contains(actual_x, actual_y))
}

/// Moves the app window with this identity to `frame` and checks it arrived.
/// It compares only the app's identity, so callers without a live window ID
/// pass the identity alone.
fn move_verified(
    desktop: &mut dyn Desktop,
    identity: &Identity,
    frame: Rect,
    topology: &Topology,
) -> Result<Rect, String> {
    let resolved = desktop
        .resolve_isolation(identity)?
        .ok_or("The window closed during the Workspace switch.")?;
    move_from(desktop, identity, frame, topology, resolved)
}

fn move_from(
    desktop: &mut dyn Desktop,
    identity: &Identity,
    frame: Rect,
    topology: &Topology,
    (id, current): (WindowId, Rect),
) -> Result<Rect, String> {
    if accepts_frame(frame, current, topology) {
        return Ok(current);
    }
    let placement = desktop.place(&[Move { id, frame }]);
    match desktop.resolve_isolation(identity)? {
        Some((resolved, actual)) if resolved == id && reached(frame, actual, topology) => {
            placement?;
            Ok(actual)
        }
        _ => Err("A window did not reach its requested frame.".into()),
    }
}

fn place_batch(
    desktop: &mut dyn Desktop,
    batch: &mut [Transition],
    topology: &Topology,
) -> Result<(), String> {
    let moves: Vec<Move> = batch
        .iter()
        .filter(|change| !accepts_frame(change.after, change.before, topology))
        .map(|change| Move {
            id: change.id,
            frame: change.after,
        })
        .collect();
    let placement = if moves.is_empty() {
        Ok(())
    } else {
        desktop.place(&moves)
    };
    for change in batch {
        if accepts_frame(change.after, change.before, topology) {
            change.after = change.before;
            continue;
        }
        match desktop.resolve_isolation(&change.identity)? {
            Some((resolved, actual))
                if resolved == change.id && reached(change.after, actual, topology) =>
            {
                change.after = actual;
            }
            _ => return Err("A window did not reach its requested frame.".into()),
        }
    }
    placement
}

struct OneRead<'a>(&'a mut dyn Desktop);

impl<'a> OneRead<'a> {
    fn of(desktop: &'a mut dyn Desktop) -> Self {
        desktop.hold_reads(true);
        Self(desktop)
    }
}

impl Drop for OneRead<'_> {
    fn drop(&mut self) {
        self.0.hold_reads(false);
    }
}

fn set_all_minimised(
    desktop: &mut dyn Desktop,
    ids: &[WindowId],
    minimise: bool,
) -> Result<(), String> {
    let reading = OneRead::of(desktop);
    let desktop = &mut *reading.0;
    let mut left = Vec::with_capacity(ids.len());
    for &id in ids {
        if desktop.minimised(id)? != minimise {
            left.push(id);
        }
    }
    if left.is_empty() {
        return Ok(());
    }
    desktop.set_all_minimised(&left, minimise)?;
    for id in left {
        if desktop.minimised(id)? != minimise {
            return Err(if minimise {
                "A window did not minimise.".into()
            } else {
                "A minimised window did not come back.".into()
            });
        }
    }
    Ok(())
}

fn set_minimised(
    desktop: &mut dyn Desktop,
    identity: &Identity,
    minimise: bool,
) -> Result<(), String> {
    let (id, _) = desktop
        .resolve_isolation(identity)?
        .ok_or("The window closed during the Workspace switch.")?;
    set_all_minimised(desktop, &[id], minimise)
}

const MOVED_IN_PREFLIGHT: &str =
    "A Workspace window changed before the Workspace switch could start.";
const MOVED_BEFORE_CHANGE: &str = "A Workspace window changed before it could be moved.";

const APP_NOT_ANSWERING: &str = "The window's app isn't responding. Try again when it does.";

pub(crate) fn app_not_answering(error: &str) -> bool {
    error == APP_NOT_ANSWERING
}

pub(crate) fn window_moved(error: &str) -> bool {
    [MOVED_IN_PREFLIGHT, MOVED_BEFORE_CHANGE].contains(&error)
}

fn change_all(
    desktop: &mut dyn Desktop,
    changes: &mut [Transition],
    topology: &Topology,
    ids: &[WindowId],
) -> Result<(), String> {
    for visibility in [Visibility::Minimise, Visibility::Restore] {
        let ids: Vec<WindowId> = changes
            .iter()
            .zip(ids)
            .filter(|(change, _)| change.visibility == visibility)
            .map(|(_, &id)| id)
            .collect();
        set_all_minimised(desktop, &ids, visibility == Visibility::Minimise)?;
    }
    let reading = OneRead::of(desktop);
    let desktop = &mut *reading.0;
    let mut moves = Vec::new();
    for change in changes.iter() {
        if change.visibility == Visibility::Minimise {
            continue;
        }
        let (id, current) = desktop
            .resolve_isolation(&change.identity)?
            .ok_or("The window closed during the Workspace switch.")?;
        if !accepts_frame(change.after, current, topology) {
            moves.push(Move {
                id,
                frame: change.after,
            });
        }
    }
    // Moving them together saves a wait for each window. A window that
    // misses it, as when the window manager stalls, is moved again below.
    if moves.len() > 1 {
        let _ = desktop.place(&moves);
    }
    for change in changes {
        if change.visibility != Visibility::Minimise {
            change.after = move_verified(desktop, &change.identity, change.after, topology)?;
        }
    }
    Ok(())
}

fn change_verified(
    desktop: &mut dyn Desktop,
    change: &Transition,
    frame: Rect,
    visibility: Visibility,
    topology: &Topology,
) -> Result<Rect, String> {
    if visibility == Visibility::Restore {
        set_minimised(desktop, &change.identity, false)?;
    }
    if visibility == Visibility::Minimise {
        set_minimised(desktop, &change.identity, true)?;
        return Ok(frame);
    }
    move_verified(desktop, &change.identity, frame, topology)
}

fn restored_title_bar_in_reach(frame: Rect, expected: Rect, screens: &[Screen]) -> bool {
    if frame.x == expected.x && frame.y == expected.y && frame.width >= expected.width {
        return true;
    }
    let title_bar = Rect { height: 1, ..frame };
    let reach = i64::from(frame.width / 2).min(SLIVER);
    screens
        .iter()
        .any(|screen| screen.work_area.overlap(title_bar) >= reach)
}

fn window_in_view(desktop: &dyn Desktop, id: WindowId, frame: Rect, topology: &Topology) -> bool {
    match desktop.hiding() {
        Hiding::Park => !hidden(frame, topology),
        Hiding::Minimise => desktop.minimised(id) == Ok(false),
    }
}

fn preflight_window(
    desktop: &mut dyn Desktop,
    id: WindowId,
) -> Result<(Identity, Rect), IdentityError> {
    desktop.preflight_isolation(id)
}

pub(crate) struct Switch<'a> {
    pub selection_only: bool,
    pub topology: Topology,
    pub screens: &'a [Screen],
    pub view: &'a DeskView,
    pub windows: &'a [Observed],
    pub display: &'a str,
    pub transfers: &'a [Move],
    pub unparked_transfers: &'a [Observed],
}

impl Isolation {
    pub(crate) fn open(path: Result<PathBuf, String>) -> Self {
        match path.and_then(|path| read(&path).map(|journal| (path, journal))) {
            Ok((path, journal)) => {
                let pending = !journal.entries.is_empty() || !journal.pending.is_empty();
                Self {
                    path: Some(path),
                    pending,
                    used: pending,
                    journal,
                    ..Self::default()
                }
            }
            Err(error) => Self {
                load_error: Some(error),
                pending: true,
                ..Self::default()
            },
        }
    }

    pub(crate) fn count_for(&self, name: &str) -> usize {
        self.journal
            .entries
            .iter()
            .filter(|entry| entry.desk == name)
            .count()
    }

    pub(crate) fn rename_bytes(&self, old: &str, new: &str) -> Result<Option<Vec<u8>>, String> {
        if let Some(error) = &self.load_error {
            return Err(format!(
                "Could not read the Workspace recovery journal: {error}"
            ));
        }
        if !self.journal.entries.iter().any(|entry| entry.desk == old) || old == new {
            return Ok(None);
        }
        let mut journal = Journal {
            entries: self.journal.entries.clone(),
            pending: self.journal.pending.clone(),
        };
        for entry in &mut journal.entries {
            if entry.desk == old {
                entry.desk = new.into();
            }
        }
        serde_json::to_vec(&(1, journal))
            .map(Some)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn rename(&mut self, old: &str, new: &str) {
        for entry in self
            .journal
            .entries
            .iter_mut()
            .chain(self.parked.values_mut())
            .chain(self.waiting.iter_mut())
        {
            if entry.desk == old {
                entry.desk = new.into();
            }
        }
    }

    pub(crate) fn has_entries(&self) -> bool {
        self.pending || !self.parked.is_empty() || !self.waiting.is_empty()
    }

    pub(crate) fn only_unreachable_windows_left(&self) -> bool {
        self.pending && self.only_unreachable
    }

    pub(crate) fn needs_recovery(&self) -> bool {
        self.pending
    }

    pub(crate) fn used(&self) -> bool {
        self.used
    }

    pub(crate) fn parked_ids(&self) -> BTreeSet<WindowId> {
        self.parked.keys().copied().collect()
    }

    pub(crate) fn kept(&self) -> &BTreeSet<WindowId> {
        &self.kept
    }

    pub(crate) fn is_parked_native(&self, window: u64) -> bool {
        self.parked
            .values()
            .any(|entry| u64::from(entry.identity.number) == window)
    }

    fn follow_tabs(&mut self, desktop: &mut dyn Desktop) {
        let changes = desktop.tab_changes();
        if !changes.is_empty() && self.renumber(&changes, false) {
            desktop.tab_changes_saved();
        }
    }

    fn renumber(&mut self, changes: &[TabChange], even_if_unsaved: bool) -> bool {
        let now = |identity: &Identity| {
            changes
                .iter()
                .find(|(before, _)| before.is_window_of(identity))
                .map(|(_, now)| now.clone())
        };
        let renamed: BTreeSet<Identity> = self
            .journal
            .entries
            .iter()
            .filter_map(|entry| now(&entry.identity))
            .collect();
        if renamed.is_empty() {
            return true;
        }
        let follow = |entry: &Entry| match now(&entry.identity) {
            Some(identity) => Some(Entry {
                identity,
                ..entry.clone()
            }),
            None => (!renamed.contains(&entry.identity)).then(|| entry.clone()),
        };
        let journal = Journal {
            entries: self.journal.entries.iter().filter_map(follow).collect(),
            pending: self
                .journal
                .pending
                .iter()
                .filter_map(|change| match now(&change.identity) {
                    Some(identity) => Some(Transition {
                        identity,
                        ..change.clone()
                    }),
                    None => (!renamed.contains(&change.identity)).then(|| change.clone()),
                })
                .collect(),
        };
        let saved = self
            .path
            .as_ref()
            .is_some_and(|path| save(path, &journal).is_ok());
        if !saved && !even_if_unsaved {
            return false;
        }
        self.journal = journal;
        self.parked = self
            .parked
            .iter()
            .filter_map(|(&id, entry)| Some((id, follow(entry)?)))
            .collect();
        self.waiting = self.waiting.iter().filter_map(follow).collect();
        for identity in self.left.values_mut() {
            if let Some(now) = now(identity) {
                *identity = now;
            }
        }
        saved
    }

    fn find_changed_tabs(&mut self, desktop: &mut dyn Desktop) {
        let windows: Vec<ParkedWindow> = self
            .journal
            .entries
            .iter()
            .map(|entry| ParkedWindow {
                identity: entry.identity.clone(),
                parked: entry.parked,
                others: self
                    .journal
                    .entries
                    .iter()
                    .map(|other| &other.identity)
                    .filter(|other| other.pid == entry.identity.pid && **other != entry.identity)
                    .map(|other| other.number)
                    .collect(),
            })
            .collect();
        let changes = desktop.tabs_in_place_of(&windows);
        self.renumber(&changes, true);
    }

    pub(crate) fn forget_closed(
        &mut self,
        desktop: &mut dyn Desktop,
        known: &BTreeSet<WindowId>,
    ) -> bool {
        self.follow_tabs(desktop);
        let before = self.parked.len();
        self.parked.retain(|id, entry| {
            known.contains(id) || !matches!(desktop.resolve_isolation(&entry.identity), Ok(None))
        });
        self.parked.len() != before
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn parked_bundle(&self, bundle_id: &str) -> Option<&str> {
        self.parked
            .values()
            .map(|entry| entry.identity.bundle_id.as_str())
            .find(|id| id.eq_ignore_ascii_case(bundle_id.trim()))
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn repark_visible_app(
        &mut self,
        desktop: &mut dyn Desktop,
        bundle_id: &str,
        topology: &Topology,
    ) -> Result<(), String> {
        if desktop.hiding() == Hiding::Minimise {
            return Ok(());
        }
        let mut entries = self
            .parked
            .iter()
            .filter(|(id, _)| self.revealed != Some(**id))
            .map(|(_, entry)| entry)
            .filter(|entry| {
                entry
                    .identity
                    .bundle_id
                    .eq_ignore_ascii_case(bundle_id.trim())
            })
            .peekable();
        if entries.peek().is_none() {
            return Ok(());
        }
        let topology_changed =
            || "The display arrangement changed while opening the app.".to_owned();
        let result = (|| {
            for entry in entries {
                let before = match desktop.resolve_isolation(&entry.identity) {
                    Ok(Some((_, before))) => before,
                    Err(error) if desktop.isolation_window_visible(&entry.identity, topology) => {
                        return Err(error.into());
                    }
                    _ => continue,
                };
                if hidden(before, topology) {
                    continue;
                }
                if desktop.isolation_topology()? != *topology {
                    return Err(topology_changed());
                }
                let after = move_verified(desktop, &entry.identity, entry.parked, topology)?;
                if !hidden(after, topology) {
                    return Err("The app window could not return to its parked frame.".into());
                }
            }
            if desktop.isolation_topology()? != *topology {
                return Err(topology_changed());
            }
            Ok(())
        })();
        if result.is_err() {
            self.require_recovery();
        }
        result
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn reveal_early(
        &mut self,
        desktop: &mut dyn Desktop,
        id: WindowId,
        observed: Option<&Topology>,
    ) -> bool {
        let Some(entry) = self.parked.get(&id) else {
            return false;
        };
        if self.pending
            || self.declined.is_some()
            || hidden_everywhere(entry.activation, observed)
            || desktop.isolation_topology().ok().as_ref() != observed
        {
            return false;
        }
        self.revealed = Some(id);
        let _ = desktop.place(&[Move {
            id,
            frame: entry.activation,
        }]);
        true
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn finish_reveal(&mut self, desktop: &mut dyn Desktop) -> bool {
        let Some(id) = self.revealed.take() else {
            return false;
        };
        let Some(entry) = self.parked.get(&id) else {
            return false;
        };
        if !self.pending {
            let hidden_again = desktop.isolation_topology().is_ok_and(|topology| {
                move_verified(desktop, &entry.identity, entry.parked, &topology)
                    .is_ok_and(|frame| hidden(frame, &topology))
            });
            if hidden_again {
                return false;
            }
        }
        self.require_recovery();
        true
    }

    pub(crate) fn take_returned(
        &mut self,
        desktop: &dyn Desktop,
        topology: &Topology,
        view: &DeskView,
        windows: &[Observed],
    ) -> BTreeSet<WindowId> {
        let mut in_view = BTreeSet::new();
        if self.kept.is_empty() {
            return in_view;
        }
        let stale = desktop.stale();
        let Self {
            kept,
            parked,
            held_back,
            ..
        } = self;
        kept.retain(|id| {
            if !parked.contains_key(id) {
                return false;
            }
            let listed = windows.iter().any(|window| window.id == *id);
            let Some(frame) = (listed && !stale.contains(id))
                .then(|| desktop.live_frame(*id).ok())
                .flatten()
            else {
                return true;
            };
            let shown = view.members.get(id).is_some_and(|desk| {
                view.displays
                    .get(desk)
                    .is_some_and(|display| view.selected.get(display) == Some(desk))
            });
            if shown {
                held_back.insert(*id);
                return true;
            }
            if desktop.hiding() == Hiding::Park && !hidden(frame, topology) {
                in_view.insert(*id);
            }
            false
        });
        parked.retain(|id, _| !in_view.contains(id));
        in_view
    }

    pub(crate) fn retry_waiting(
        &mut self,
        desktop: &mut dyn Desktop,
        screens: &[Screen],
        topology: &Topology,
    ) -> BTreeMap<WindowId, Rect> {
        let mut returned = BTreeMap::new();
        let now = std::time::Instant::now();
        if self.pending
            || self.waiting.is_empty()
            || self.waiting_retry.is_some_and(|retry| now < retry)
        {
            return returned;
        }
        self.waiting_retry = Some(now + WAITING_RETRY);
        let parks = desktop.hiding() == Hiding::Park;
        let mut waiting = Vec::new();
        for entry in &self.waiting {
            let back = match desktop.resolve_for_recovery(&entry.identity) {
                Ok(None) => true,
                Ok(Some((id, frame))) if window_in_view(desktop, id, frame, topology) => true,
                Ok(Some((id, _))) => restore_frame(entry, screens).is_ok_and(|frame| {
                    if !parks && set_minimised(desktop, &entry.identity, false).is_err() {
                        return false;
                    }
                    let _ = desktop.place(&[Move { id, frame }]);
                    desktop
                        .resolve_for_recovery(&entry.identity)
                        .is_ok_and(|found| {
                            found.is_none_or(|(id, frame)| {
                                let in_view = window_in_view(desktop, id, frame, topology);
                                if in_view {
                                    returned.insert(id, frame);
                                }
                                in_view
                            })
                        })
                }),
                Err(_) => false,
            };
            if !back {
                waiting.push(entry.clone());
            }
        }
        if waiting.len() == self.waiting.len() {
            return returned;
        }
        let journal = Journal {
            entries: self.parked.values().chain(&waiting).cloned().collect(),
            pending: Vec::new(),
        };
        if let Some(path) = &self.path
            && save(path, &journal).is_ok()
        {
            self.journal = journal;
            self.waiting = waiting;
        }
        returned
    }

    fn bring_back_waiting(
        &mut self,
        desktop: &mut dyn Desktop,
        request: &Switch<'_>,
    ) -> BTreeMap<WindowId, Rect> {
        let stale = desktop.stale();
        let answers = |entry: &Entry| {
            request.windows.iter().any(|window| {
                window.bundle_id.as_deref() == Some(entry.identity.bundle_id.as_str())
                    && !stale.contains(&window.id)
                    && !self.parked.contains_key(&window.id)
            })
        };
        let found = self.waiting.iter().any(|entry| {
            answers(entry)
                && desktop
                    .resolve_isolation(&entry.identity)
                    .is_ok_and(|found| {
                        found.is_some_and(|(id, _)| {
                            request.windows.iter().any(|window| window.id == id)
                        })
                    })
        });
        if !found {
            return BTreeMap::new();
        }
        self.waiting_retry = None;
        self.retry_waiting(desktop, request.screens, &request.topology)
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn parked_app(&self, id: WindowId) -> Option<&str> {
        self.parked
            .get(&id)
            .map(|entry| entry.identity.bundle_id.as_str())
    }

    pub(crate) fn parked_frame(&self, id: WindowId) -> Option<Rect> {
        self.parked.get(&id).map(|entry| entry.activation)
    }

    pub(crate) fn parked_geometry(&self, id: WindowId) -> Option<(Rect, Rect)> {
        self.parked
            .get(&id)
            .map(|entry| (entry.activation, entry.parked))
    }

    pub(crate) fn take_unanswered(&mut self) -> BTreeSet<WindowId> {
        std::mem::take(&mut self.unanswered)
    }

    pub(crate) fn holds_windows_back(&self) -> bool {
        !self.held_back.is_empty()
    }

    pub(crate) fn displays_with_returned_windows(
        &mut self,
        view: &DeskView,
        available: impl Fn(WindowId) -> bool,
    ) -> BTreeSet<String> {
        let parked = &self.parked;
        self.held_back.retain(|id| parked.contains_key(id));
        self.held_back
            .iter()
            .filter(|&&id| available(id))
            .filter_map(|id| {
                let desk = view.members.get(id)?;
                let display = view.displays.get(desk)?;
                (view.selected.get(display) == Some(desk)).then(|| display.clone())
            })
            .collect()
    }

    pub(crate) fn skipped_reason(&mut self, view: &DeskView) -> Option<String> {
        self.skipped.retain(|id, _| {
            !self.parked.contains_key(id)
                && view.members.get(id).is_some_and(|desk| {
                    view.displays
                        .get(desk)
                        .and_then(|display| view.selected.get(display))
                        .is_some_and(|selected| selected != desk)
                })
        });
        (!self.skipped.is_empty())
            .then(|| self.skipped.values().cloned().collect::<Vec<_>>().join(" "))
    }

    pub(crate) fn visible_inactive_windows(
        &self,
        topology: &Topology,
        view: &DeskView,
        candidates: &[Observed],
    ) -> bool {
        candidates.iter().any(|window| {
            !self.parked.contains_key(&window.id)
                && view.members.get(&window.id).is_some_and(|desk| {
                    view.displays.get(desk).is_some_and(|display| {
                        view.selected
                            .get(display)
                            .is_some_and(|shown| shown != desk)
                    })
                })
                && !hidden(window.frame, topology)
        })
    }

    pub(crate) fn admission(
        &self,
        topology: &Topology,
        screens: &[Screen],
    ) -> Result<Option<String>, String> {
        if self.path.is_none() {
            return Err("Workspace recovery storage is unavailable.".into());
        }
        if self.pending {
            return Err("Restore the pending Workspace windows before hiding Workspaces.".into());
        }
        if let Some(error) = &self.declined {
            return Err(error.clone());
        }
        admit(topology, screens)
    }

    pub(crate) fn admission_for(
        &self,
        hiding: Hiding,
        topology: &Topology,
        screens: &[Screen],
    ) -> Result<Option<String>, String> {
        let note = self.admission(topology, screens)?;
        Ok(note.filter(|_| hiding == Hiding::Park))
    }

    pub(crate) fn decline(&mut self, error: String) {
        self.declined = Some(error);
        self.require_recovery();
    }

    pub(crate) fn retry_hiding(&mut self) {
        self.declined = None;
    }

    pub(crate) fn reset_gate(&mut self) {
        self.retry_hiding();
        self.require_recovery();
    }

    pub(crate) fn require_recovery(&mut self) {
        self.pending |= self.has_entries();
    }

    pub(crate) fn check_topology(&mut self, actual: Option<&Topology>) -> bool {
        let changed = self
            .topology
            .as_ref()
            .is_some_and(|topology| Some(topology) != actual);
        if changed {
            self.reset_gate();
            self.topology = None;
        }
        changed
    }

    pub(crate) fn switch(
        &mut self,
        desktop: &mut dyn Desktop,
        request: Switch<'_>,
    ) -> Result<(), String> {
        self.switch_with_store(desktop, request, save_switch)
    }

    fn switch_with_store(
        &mut self,
        desktop: &mut dyn Desktop,
        request: Switch<'_>,
        mut store: impl FnMut(&Path, &Journal) -> Result<(), String>,
    ) -> Result<(), String> {
        self.follow_tabs(desktop);
        let returned = self.bring_back_waiting(desktop, &request);
        let Switch {
            selection_only,
            topology,
            screens,
            view,
            windows,
            display,
            transfers,
            unparked_transfers,
        } = request;
        let mut windows = std::borrow::Cow::Borrowed(windows);
        if !returned.is_empty() {
            for window in windows.to_mut() {
                if let Some(frame) = returned.get(&window.id) {
                    window.frame = *frame;
                }
            }
        }
        let path = self
            .path
            .as_ref()
            .ok_or("Workspace recovery storage is unavailable.")?;
        let hiding = desktop.hiding();
        let parks = hiding == Hiding::Park;
        let mut next = self.parked.clone();
        let mut reveals = Vec::new();
        let mut held_back = BTreeSet::new();
        let stale = desktop.stale();
        let reading = OneRead::of(&mut *desktop);
        for (&id, entry) in &self.parked {
            let Some(desk) = view.members.get(&id) else {
                continue;
            };
            let Some(destination) = view.displays.get(desk) else {
                continue;
            };
            if destination != display || view.selected.get(destination) != Some(desk) {
                continue;
            }
            if stale.contains(&id) {
                held_back.insert(id);
                continue;
            }
            let resolved = match reading.0.resolve_isolation(&entry.identity) {
                Err(IdentityError::Window { .. } | IdentityError::Unanswered) => {
                    held_back.insert(id);
                    continue;
                }
                resolved => resolved?,
            };
            if let Some((resolved_id, before)) = resolved
                && (!parks || hidden(before, &topology) || self.revealed != Some(id))
            {
                reveals.push(Transition {
                    identity: entry.identity.clone(),
                    before,
                    after: entry.activation,
                    id: resolved_id,
                    visibility: Visibility::restore_for(hiding),
                });
            }
            next.remove(&id);
        }
        let mut reassigned = false;
        for (id, entry) in &mut next {
            if let Some(desk) = view.members.get(id).filter(|desk| **desk != entry.desk) {
                entry.desk.clone_from(desk);
                reassigned = true;
            }
        }
        let mut new_entries = Vec::new();
        let mut skipped = BTreeMap::new();
        let mut unanswered = BTreeSet::new();
        let mut hides = Vec::new();
        for (window, unparked) in windows
            .iter()
            .map(|window| (window, false))
            .chain(unparked_transfers.iter().map(|window| (window, true)))
        {
            if self.parked.contains_key(&window.id) {
                continue;
            }
            let Some(desk) = view.members.get(&window.id) else {
                continue;
            };
            let Some(destination) = view.displays.get(desk) else {
                continue;
            };
            let screen = screen_for(screens, window.frame);
            let transfer = transfers.iter().find(|movement| movement.id == window.id);
            if transfer.is_none() && destination != display {
                continue;
            }
            let visible = unparked || view.selected.get(destination) == Some(desk);
            if visible && transfer.is_none() {
                continue;
            }
            let homecoming = screens
                .iter()
                .find(|home| home.id == *destination && home.id != screen.id)
                .and_then(|home| crate::manager::move_to(window, home, screens));
            let read = if stale.contains(&window.id) {
                Err(IdentityError::Unanswered)
            } else {
                preflight_window(&mut *reading.0, window.id)
            };
            let (identity, before) = match read {
                Ok(pair) => pair,
                Err(IdentityError::Unanswered) if !visible && transfer.is_none() => {
                    let app = if window.app_name.is_empty() {
                        window.bundle_id.as_deref().unwrap_or("Unknown app")
                    } else {
                        &window.app_name
                    };
                    skipped.insert(
                        window.id,
                        format!("Skipped {app}: it isn't responding, so its window stays in view until it does."),
                    );
                    unanswered.insert(window.id);
                    continue;
                }
                Err(IdentityError::Window { number, reason })
                    if selection_only && !visible && transfer.is_none() =>
                {
                    let label = number.map_or_else(
                        || format!("tracked window {}", window.id),
                        |n| format!("window {n}"),
                    );
                    let app = if window.app_name.is_empty() {
                        window.bundle_id.as_deref().unwrap_or("Unknown app")
                    } else {
                        &window.app_name
                    };
                    skipped.insert(window.id, format!("Skipped {app} {label}: {reason}"));
                    continue;
                }
                Err(error) => return Err(error.into()),
            };
            if before != window.frame || (parks && hidden(before, &topology)) {
                return Err(MOVED_IN_PREFLIGHT.into());
            }
            let after = if visible {
                transfer
                    .expect("visible unchanged windows were skipped")
                    .frame
            } else if !parks {
                before
            } else {
                match parking_display(screens, &topology, destination, before)
                    .and_then(|parking| parking_frame(before, parking, &topology))
                {
                    Some(frame) => frame,
                    None => {
                        let app = if window.app_name.is_empty() {
                            window.bundle_id.as_deref().unwrap_or("Unknown app")
                        } else {
                            &window.app_name
                        };
                        skipped.insert(
                            window.id,
                            format!("Skipped {app}: its display can't hide windows."),
                        );
                        continue;
                    }
                }
            };
            let entry = Entry {
                identity: identity.clone(),
                app_name: window.app_name.to_string(),
                app_ids: window.app_ids.clone(),
                traits: window.traits.clone(),
                desk: desk.clone(),
                display: screen.id.clone(),
                original: before,
                original_area: screen.work_area,
                activation: transfer
                    .copied()
                    .or(homecoming)
                    .map_or(before, |movement| movement.frame),
                parked: after,
            };
            new_entries.push(entry.clone());
            if !visible {
                next.insert(window.id, entry);
            }
            let transition = Transition {
                identity,
                before,
                after,
                id: window.id,
                visibility: if visible || parks {
                    Visibility::Unchanged
                } else {
                    Visibility::Minimise
                },
            };
            if visible {
                reveals.push(transition);
            } else {
                hides.push(transition);
            }
        }
        drop(reading);
        let (mut changes, rest) = if parks {
            (reveals, hides)
        } else {
            (hides, reveals)
        };
        let first_batch = changes.len();
        changes.extend(rest);
        let now = desktop.isolation_topology()?;
        if now != topology {
            return Err(
                "The display arrangement changed before the Workspace switch could start.".into(),
            );
        }
        if changes.is_empty() && next.len() == self.parked.len() && !reassigned {
            self.skipped.extend(skipped);
            self.held_back.extend(held_back);
            self.unanswered.extend(unanswered);
            self.topology = Some(topology);
            return Ok(());
        }
        let in_progress = Journal {
            entries: self
                .parked
                .values()
                .chain(&self.waiting)
                .cloned()
                .chain(new_entries)
                .collect(),
            pending: changes.clone(),
        };
        store(path, &in_progress)?;
        self.used = true;
        let mut committed = Journal::default();
        let mut attempted = 0;
        let mut finalizing = false;
        let verify_frames = |desktop: &mut dyn Desktop,
                             changes: &[Transition],
                             target: fn(&Transition) -> Rect| {
            let reading = OneRead::of(desktop);
            for change in changes {
                let frame = reading
                    .0
                    .resolve_isolation(&change.identity)?
                    .map(|(_, frame)| frame);
                let hides = change.visibility == Visibility::Minimise && frame.is_some();
                if !hides && frame != Some(target(change)) {
                    return Err("A Workspace window moved during the Workspace switch.".to_owned());
                }
            }
            Ok(())
        };
        let result = (|| {
            if parks {
                if first_batch > 0 {
                    attempted = first_batch;
                    place_batch(desktop, &mut changes[..first_batch], &topology)?;
                }
                if first_batch < changes.len() {
                    attempted = changes.len();
                    place_batch(desktop, &mut changes[first_batch..], &topology)?;
                    if first_batch > 0 {
                        verify_frames(desktop, &changes[..first_batch], |change| change.after)?;
                    }
                }
            } else {
                for range in [0..first_batch, first_batch..changes.len()] {
                    let batch = &mut changes[range.clone()];
                    let reading = OneRead::of(&mut *desktop);
                    let ids = batch
                        .iter()
                        .map(|change| {
                            reading
                                .0
                                .resolve_isolation(&change.identity)?
                                .filter(|&(_, frame)| frame == change.before)
                                .map(|(id, _)| id)
                                .ok_or_else(|| MOVED_BEFORE_CHANGE.to_owned())
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    drop(reading);
                    attempted = range.end;
                    change_all(desktop, batch, &topology, &ids)?;
                }
                let read_back = match changes.last() {
                    Some(last) if last.visibility != Visibility::Minimise => changes.len() - 1,
                    _ => changes.len(),
                };
                verify_frames(desktop, &changes[..read_back], |change| change.after)?;
            }
            if desktop.isolation_topology()? != topology {
                return Err("The display arrangement changed during the Workspace switch.".into());
            }
            for entry in next.values_mut() {
                if let Some(change) = changes
                    .iter()
                    .find(|change| change.identity == entry.identity)
                {
                    entry.parked = change.after;
                }
            }
            committed.entries = next.values().chain(&self.waiting).cloned().collect();
            finalizing = true;
            store(path, &committed)
        })();
        if let Err(error) = result {
            let rollback_journal_ready = desktop
                .isolation_topology()
                .is_ok_and(|now| now == topology)
                && (!finalizing || store(path, &in_progress).is_ok());
            if rollback_journal_ready {
                let mut undone = true;
                for change in changes[..attempted].iter().rev() {
                    if !desktop
                        .isolation_topology()
                        .is_ok_and(|now| now == topology)
                    {
                        undone = false;
                        break;
                    }
                    undone &= change_verified(
                        desktop,
                        change,
                        change.before,
                        change.visibility.reversed(),
                        &topology,
                    )
                    .is_ok();
                }
                let touched = if parks {
                    &changes[..]
                } else {
                    &changes[..attempted]
                };
                if undone
                    && verify_frames(desktop, touched, |change| change.before).is_ok()
                    && desktop
                        .isolation_topology()
                        .is_ok_and(|now| now == topology)
                    && store(path, &self.journal).is_ok()
                {
                    if parks || !window_moved(&error) {
                        self.require_recovery();
                    }
                    return Err(error);
                }
            }
            self.journal = in_progress;
            self.pending = true;
            return Err(format!("{error} Workspace recovery is pending."));
        }
        self.journal = committed;
        self.parked = next;
        self.kept
            .extend(self.revealed.take().filter(|id| held_back.contains(id)));
        self.skipped.extend(skipped);
        self.held_back.extend(held_back);
        self.unanswered.extend(unanswered);
        self.topology = Some(topology);
        Ok(())
    }

    pub(crate) fn note_traits(&mut self, windows: &[Observed]) {
        for window in windows {
            let Some(entry) = self
                .parked
                .get_mut(&window.id)
                .filter(|entry| entry.traits != window.traits)
            else {
                continue;
            };
            entry.traits = window.traits.clone();
            for held in &mut self.journal.entries {
                if held.identity == entry.identity {
                    held.traits = window.traits.clone();
                }
            }
        }
    }

    pub(crate) fn pending_for_excluded(
        &self,
        is_excluded: impl Fn(AppRef<'_>) -> bool,
        state: ReleaseState,
        reason: Option<&str>,
    ) -> Vec<PendingExclusionRelease> {
        self.journal
            .entries
            .iter()
            .filter(|entry| is_excluded(entry.app()))
            .map(|entry| entry.pending(state, reason.map(str::to_owned)))
            .collect()
    }

    pub(crate) fn release_excluded(
        &mut self,
        desktop: &mut dyn Desktop,
        screens: &[Screen],
        observed_topology: Option<&Topology>,
        is_excluded: impl Fn(AppRef<'_>) -> bool,
    ) -> Result<ReleaseReport, (String, Vec<PendingExclusionRelease>)> {
        self.follow_tabs(desktop);
        let mut matching = Vec::new();
        let mut kept = Vec::new();
        for entry in &self.journal.entries {
            if is_excluded(entry.app()) {
                matching.push(entry.clone());
            } else {
                kept.push(entry.clone());
            }
        }
        if matching.is_empty() {
            return Ok(ReleaseReport::default());
        }
        let block_all = |reason: String, entries: &[Entry]| {
            let blocked = entries
                .iter()
                .map(|entry| entry.pending(ReleaseState::Blocked, Some(reason.clone())))
                .collect();
            (reason, blocked)
        };
        if let Some(error) = &self.load_error {
            self.pending = true;
            return Err(block_all(
                format!("Could not read the Workspace recovery journal: {error}"),
                &matching,
            ));
        }
        let topology = match desktop.recovery_topology() {
            Ok(topology) => topology,
            Err(error) => {
                self.pending = true;
                return Err(block_all(error, &matching));
            }
        };
        let changed =
            || "Workspace recovery is waiting for a fresh display arrangement.".to_owned();
        if observed_topology != Some(&topology) {
            self.pending = true;
            return Err(block_all(changed(), &matching));
        }
        let drawable = screens
            .iter()
            .filter(|screen| {
                topology
                    .iter()
                    .any(|(_, bounds)| fits(screen.work_area, *bounds))
            })
            .cloned()
            .collect::<Vec<_>>();
        if drawable.is_empty() {
            self.pending = true;
            return Err(block_all(changed(), &matching));
        }
        let mut unresolved = Vec::new();
        let hiding = desktop.hiding();
        let parks = hiding == Hiding::Park;
        let unseen = |frame: Rect| parks && hidden(frame, &topology);
        let mut blocked = Vec::new();
        let mut restored = Vec::new();
        let mut gone = Vec::new();
        for entry in &matching {
            if desktop.recovery_topology().ok().as_ref() != Some(&topology) {
                self.pending = true;
                return Err(block_all(changed(), &matching));
            }
            match desktop.resolve_for_recovery(&entry.identity) {
                Ok(None) => gone.push(entry.clone()),
                Ok(Some((id, before))) if window_in_view(desktop, id, before, &topology) => {
                    restored.push((entry.clone(), id, before));
                }
                Ok(Some((id, before))) => {
                    let target = if drawable
                        .iter()
                        .any(|screen| fits(entry.activation, screen.work_area))
                        && !unseen(entry.activation)
                    {
                        Ok(entry.activation)
                    } else {
                        restore_frame(entry, &drawable)
                    };
                    match target {
                        Ok(after) if !unseen(after) => {
                            let brought = if parks {
                                if !accepts_frame(after, before, &topology) {
                                    let _ = desktop.place(&[Move { id, frame: after }]);
                                }
                                Ok(())
                            } else {
                                let change = Transition {
                                    identity: entry.identity.clone(),
                                    before,
                                    after,
                                    id,
                                    visibility: Visibility::restore_for(hiding),
                                };
                                change_verified(
                                    desktop,
                                    &change,
                                    after,
                                    change.visibility,
                                    &topology,
                                )
                                .map(drop)
                            };
                            match brought {
                                Ok(()) => restored.push((entry.clone(), id, after)),
                                Err(reason) => {
                                    blocked
                                        .push(entry.pending(ReleaseState::Blocked, Some(reason)));
                                    unresolved.push(entry.clone());
                                }
                            }
                        }
                        Ok(_) => {
                            let reason = "No visible frame was available for release.".into();
                            blocked.push(entry.pending(ReleaseState::Blocked, Some(reason)));
                            unresolved.push(entry.clone());
                        }
                        Err(reason) => {
                            blocked.push(entry.pending(ReleaseState::Blocked, Some(reason)));
                            unresolved.push(entry.clone());
                        }
                    }
                }
                Err(reason) => {
                    blocked.push(entry.pending(ReleaseState::Blocked, Some(reason.into())));
                    unresolved.push(entry.clone());
                }
            }
        }
        let mut released_identities: BTreeSet<Identity> =
            gone.iter().map(|entry| entry.identity.clone()).collect();
        let mut released_ids = BTreeSet::new();
        for (entry, id, expected) in restored {
            match desktop.resolve_for_recovery(&entry.identity) {
                Ok(None) => {
                    released_identities.insert(entry.identity);
                    released_ids.insert(id);
                }
                Ok(Some((resolved_id, frame)))
                    if window_in_view(desktop, resolved_id, frame, &topology)
                        && (!parks || restored_title_bar_in_reach(frame, expected, &drawable)) =>
                {
                    released_identities.insert(entry.identity);
                    released_ids.insert(id);
                    released_ids.insert(resolved_id);
                }
                Ok(_) => {
                    let reason = "The window could not be confirmed within reach.".into();
                    blocked.push(entry.pending(ReleaseState::Blocked, Some(reason)));
                    unresolved.push(entry);
                }
                Err(reason) => {
                    blocked.push(entry.pending(ReleaseState::Blocked, Some(reason.into())));
                    unresolved.push(entry);
                }
            }
        }
        if desktop.recovery_topology().ok().as_ref() != Some(&topology) {
            self.pending = true;
            return Err(block_all(changed(), &matching));
        }
        if !released_identities.is_empty() {
            let mut entries = kept;
            entries.extend(unresolved.clone());
            let journal = Journal {
                entries,
                pending: Vec::new(),
            };
            let Some(path) = self.path.as_ref() else {
                self.pending = true;
                return Err(block_all(
                    "Workspace recovery storage is unavailable.".into(),
                    &matching,
                ));
            };
            if let Err(error) = save(path, &journal) {
                self.pending = true;
                return Err(block_all(error, &matching));
            }
            self.journal = journal;
            self.waiting
                .retain(|entry| !released_identities.contains(&entry.identity));
            let removed_from_parked: Vec<WindowId> = self
                .parked
                .iter()
                .filter(|(_, entry)| released_identities.contains(&entry.identity))
                .map(|(&id, _)| id)
                .collect();
            for id in removed_from_parked {
                self.parked.remove(&id);
                released_ids.insert(id);
            }
        }
        if !blocked.is_empty() {
            let summary = blocked
                .first()
                .and_then(|item| item.reason.clone())
                .unwrap_or_else(|| {
                    "Some excluded windows still need to come back into view.".into()
                });
            return Err((
                format!(
                    "Could not release parked excluded windows before excluding: {summary} Choose Bring all windows back to retry."
                ),
                blocked,
            ));
        }
        Ok(ReleaseReport {
            released_ids,
            blocked,
        })
    }

    pub(crate) fn recover(
        &mut self,
        desktop: &mut dyn Desktop,
        screens: &[Screen],
        observed_topology: Option<&Topology>,
    ) -> Result<(), String> {
        self.bring_back(desktop, screens, observed_topology, false)
    }

    pub(crate) fn recover_to_hide_again(
        &mut self,
        desktop: &mut dyn Desktop,
        screens: &[Screen],
        observed_topology: Option<&Topology>,
    ) -> Result<(), String> {
        self.bring_back(desktop, screens, observed_topology, true)
    }

    fn bring_back(
        &mut self,
        desktop: &mut dyn Desktop,
        screens: &[Screen],
        observed_topology: Option<&Topology>,
        hides_again: bool,
    ) -> Result<(), String> {
        self.only_unreachable = false;
        if !self.has_entries() {
            return Ok(());
        }
        if let Some(error) = &self.load_error {
            return Err(format!(
                "Could not read the Workspace recovery journal: {error}"
            ));
        }
        self.pending = true;
        let topology = desktop.recovery_topology()?;
        let changed =
            || "Workspace recovery is waiting for a fresh display arrangement.".to_owned();
        if observed_topology != Some(&topology) {
            return Err(changed());
        }
        let screens = screens
            .iter()
            .filter(|screen| {
                topology
                    .iter()
                    .any(|(_, bounds)| fits(screen.work_area, *bounds))
            })
            .cloned()
            .collect::<Vec<_>>();
        if screens.is_empty() {
            return Err(changed());
        }
        self.follow_tabs(desktop);
        self.find_changed_tabs(desktop);
        let parks = desktop.hiding() == Hiding::Park;
        if !parks {
            let mut ids = Vec::new();
            for entry in &self.journal.entries {
                if restore_frame(entry, &screens).is_ok()
                    && let Ok(Some((id, _))) = desktop.resolve_isolation(&entry.identity)
                {
                    ids.push(id);
                }
            }
            let _ = set_all_minimised(desktop, &ids, false);
        }
        let mut unresolved = Vec::new();
        let mut unreachable = Vec::new();
        let mut restored = Vec::new();
        let stale = desktop.stale();
        let parked_id = |entry: &Entry| {
            self.parked
                .iter()
                .map(|(id, parked)| (id, &parked.identity))
                .chain(&self.left)
                .find(|(_, identity)| **identity == entry.identity)
                .map(|(&id, _)| id)
        };
        let resolve = |desktop: &mut dyn Desktop, entry: &Entry| {
            if !hides_again {
                desktop.resolve_for_recovery(&entry.identity)
            } else if parked_id(entry).is_some_and(|id| stale.contains(&id)) {
                Err(IdentityError::Unanswered)
            } else {
                desktop.resolve_isolation(&entry.identity)
            }
        };
        for entry in &self.journal.entries {
            if desktop.recovery_topology()? != topology {
                return Err(changed());
            }
            let returned = match resolve(desktop, entry) {
                Ok(None) => true,
                Ok(Some((id, current))) => restore_frame(entry, &screens).is_ok_and(|after| {
                    if parks && hidden(after, &topology) {
                        return false;
                    }
                    let shown = parks || set_minimised(desktop, &entry.identity, false).is_ok();
                    if !accepts_frame(after, current, &topology) {
                        let _ = desktop.place(&[Move { id, frame: after }]);
                    }
                    if shown {
                        restored.push((entry, after));
                        true
                    } else {
                        false
                    }
                }),
                Err(IdentityError::Window { .. } | IdentityError::Unanswered) => {
                    unreachable.push(entry.clone());
                    continue;
                }
                Err(_) => false,
            };
            if !returned {
                unresolved.push(entry.clone());
            }
        }
        for (entry, after) in restored {
            match resolve(desktop, entry) {
                Ok(None) => {}
                Err(IdentityError::Window { .. } | IdentityError::Unanswered) => {
                    unreachable.push(entry.clone());
                }
                Ok(Some((_, frame)))
                    if parks
                        && !hidden(frame, &topology)
                        && restored_title_bar_in_reach(frame, after, &screens) => {}
                Ok(Some((id, _))) if !parks && desktop.minimised(id) == Ok(false) => {}
                _ => unresolved.push(entry.clone()),
            }
        }
        if desktop.recovery_topology()? != topology {
            return Err(changed());
        }
        let remaining = "Some Workspace windows still need to be restored. Choose Bring all windows back to retry.";
        let mut kept = BTreeMap::new();
        let mut waiting = Vec::new();
        let mut left = BTreeMap::new();
        if hides_again {
            for mut entry in unreachable {
                if !screens
                    .iter()
                    .any(|screen| fits(entry.activation, screen.work_area))
                {
                    entry.activation = restore_frame(&entry, &screens)?;
                }
                match parked_id(&entry) {
                    Some(id) => {
                        kept.insert(id, entry);
                    }
                    None => waiting.push(entry),
                }
            }
        } else {
            self.only_unreachable = unresolved.is_empty() && !unreachable.is_empty();
            left = unreachable
                .iter()
                .filter_map(|entry| Some((parked_id(entry)?, entry.identity.clone())))
                .collect();
            unresolved.extend(unreachable);
        }
        if !unresolved.is_empty() && unresolved.len() == self.journal.entries.len() {
            return Err(remaining.into());
        }
        let pending = !unresolved.is_empty();
        let journal = Journal {
            entries: unresolved
                .into_iter()
                .chain(kept.values().cloned())
                .chain(waiting.iter().cloned())
                .collect(),
            pending: Vec::new(),
        };
        let path = self
            .path
            .as_ref()
            .ok_or("Workspace recovery storage is unavailable.")?;
        save(path, &journal)?;
        self.pending = pending;
        self.journal = journal;
        self.kept = kept.keys().copied().collect();
        self.parked = kept;
        self.left = left;
        self.waiting = waiting;
        self.revealed = None;
        if self.pending {
            Err(remaining.into())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stable_recovery_file_loads_and_saves_with_the_same_fields() {
        let stable = include_str!("../../tests/fixtures/stable-v0.44.1/desk-recovery.json");
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("desk-recovery.json");
        std::fs::write(&path, stable).unwrap();
        let journal = read(&path).unwrap();
        assert_eq!((journal.entries.len(), journal.pending.len()), (1, 1));
        assert!(Isolation::open(Ok(path.clone())).needs_recovery());
        save(&path, &journal).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), stable.trim_end());
    }

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn screen(id: &str, area: Rect, primary: bool) -> Screen {
        Screen {
            id: id.into(),
            name: id.into(),
            work_area: area,
            primary,
            built_in: primary,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
        }
    }

    fn identity(id: WindowId) -> Identity {
        Identity {
            pid: 123,
            started: (12, 34),
            bundle_id: "org.nimble.Test".into(),
            identifier: format!("control-{id}"),
            number: id as u32,
        }
    }

    fn window(id: WindowId, x: i32, y: i32) -> Observed {
        Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: None,
            app_name: "Fixture".into(),
            traits: Default::default(),
            frame: rect(x, y, 90, 80),
        }
    }

    #[derive(Default)]
    struct Fake {
        frames: BTreeMap<WindowId, Rect>,
        topology: Topology,
        written: Vec<Move>,
        unavailable: BTreeSet<WindowId>,
        silent: BTreeSet<WindowId>,
        stale: BTreeSet<WindowId>,
        clamp: Option<WindowId>,
        minimum_restore_width: Option<i32>,
        sliver: Option<(i32, i32)>,
        lowest_top: Option<i32>,
        reject_undo: Option<WindowId>,
        permission_lost: bool,
        journal_path: Option<PathBuf>,
        disturb: Option<(WindowId, WindowId, Rect)>,
        change_topology_on_lookup: Option<Topology>,
        change_topology_after_move: Option<Topology>,
        change_topology_after_undo: Option<Topology>,
        mirrored: bool,
        minimised: Option<BTreeSet<WindowId>>,
        refuse_minimise: Option<WindowId>,
        visibility_requests: Vec<(Vec<WindowId>, bool)>,
        move_on_lookup: Option<(WindowId, usize, Rect)>,
        lookups: BTreeMap<WindowId, usize>,
        place_batches: Vec<Vec<WindowId>>,
        late_in_batch: Option<WindowId>,
        visible_snapshots: Vec<BTreeSet<WindowId>>,
        tabs: BTreeMap<u32, WindowId>,
        tab_changes: Vec<TabChange>,
        tab_in_place: Option<(Identity, Identity)>,
        tab_searches: usize,
    }

    fn tab(number: u32) -> Identity {
        Identity {
            number,
            ..identity(1)
        }
    }

    impl Fake {
        fn change_tab(&mut self, id: WindowId, from: u32, to: u32) {
            self.tabs.remove(&from);
            self.tabs.insert(to, id);
            self.tab_changes.push((tab(from), tab(to)));
        }

        fn record_visible(&mut self) {
            let visible = self
                .frames
                .iter()
                .filter(|&(id, frame)| {
                    !self
                        .minimised
                        .as_ref()
                        .is_some_and(|windows| windows.contains(id))
                        && !hidden(*frame, &self.topology)
                })
                .map(|(&id, _)| id)
                .collect();
            self.visible_snapshots.push(visible);
        }
    }

    impl Desktop for Fake {
        fn hiding(&self) -> Hiding {
            if self.minimised.is_some() {
                Hiding::Minimise
            } else {
                Hiding::Park
            }
        }

        fn minimised(&self, id: WindowId) -> Result<bool, String> {
            Ok(self
                .minimised
                .as_ref()
                .is_some_and(|windows| windows.contains(&id)))
        }

        fn set_minimised(&mut self, id: WindowId, minimise: bool) -> Result<(), String> {
            if minimise && self.refuse_minimise == Some(id) {
                return Ok(());
            }
            let windows = self.minimised.as_mut().ok_or("Minimising is off.")?;
            if minimise {
                windows.insert(id);
            } else {
                windows.remove(&id);
            }
            self.record_visible();
            Ok(())
        }

        fn set_all_minimised(&mut self, ids: &[WindowId], minimise: bool) -> Result<(), String> {
            self.visibility_requests.push((ids.to_vec(), minimise));
            ids.iter()
                .try_for_each(|&id| self.set_minimised(id, minimise))
        }

        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            unreachable!("The transaction only uses a supplied observation and live identity reads")
        }

        fn apply(&mut self, moves: &[Move]) {
            self.place_batches
                .push(moves.iter().map(|movement| movement.id).collect());
            for &movement in moves {
                if let Some(path) = &self.journal_path {
                    let disk = read(path).unwrap();
                    assert!(!disk.entries.is_empty());
                }
                self.written.push(movement);
                if moves.len() > 1 && self.late_in_batch == Some(movement.id) {
                    continue;
                }
                let parking = hidden(movement.frame, &self.topology);
                let mut frame = movement.frame;
                if parking && self.clamp == Some(movement.id) {
                    frame.x -= 200;
                }
                if let Some((dx, dy)) = self.sliver.filter(|_| parking) {
                    frame.x -= dx;
                    frame.y -= dy;
                }
                if let Some(limit) = self.lowest_top.filter(|_| parking) {
                    frame.y = frame.y.min(limit);
                }
                if !parking && self.reject_undo == Some(movement.id) {
                    continue;
                }
                if !parking && let Some(width) = self.minimum_restore_width {
                    frame.width = frame.width.max(width);
                }
                self.frames.insert(movement.id, frame);
                if self
                    .disturb
                    .as_ref()
                    .is_some_and(|(trigger, _, _)| *trigger == movement.id)
                {
                    let (_, disturbed, frame) = self.disturb.take().unwrap();
                    self.frames.insert(disturbed, frame);
                }
                if let Some(topology) = self.change_topology_after_move.take() {
                    self.topology = topology;
                }
                if !parking && let Some(topology) = self.change_topology_after_undo.take() {
                    self.topology = topology;
                }
                self.record_visible();
            }
        }

        fn isolation_topology(&self) -> Result<Topology, String> {
            if self.mirrored {
                return Err("Mirroring prevents parking.".into());
            }
            Ok(self.topology.clone())
        }

        fn recovery_topology(&self) -> Result<Topology, String> {
            Ok(self.topology.clone())
        }

        fn stale(&self) -> BTreeSet<WindowId> {
            self.stale.clone()
        }

        fn tab_changes(&self) -> Vec<TabChange> {
            self.tab_changes.clone()
        }

        fn tab_changes_saved(&mut self) {
            self.tab_changes.clear();
        }

        fn tabs_in_place_of(&mut self, windows: &[ParkedWindow]) -> Vec<TabChange> {
            self.tab_searches += 1;
            self.tab_in_place
                .iter()
                .filter(|(before, _)| windows.iter().any(|window| window.identity == *before))
                .cloned()
                .collect()
        }

        fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
            Ok(identity(id))
        }

        fn resolve_isolation(
            &mut self,
            key: &Identity,
        ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
            if let Some(topology) = self.change_topology_on_lookup.take() {
                self.topology = topology;
            }
            let key = self
                .tab_changes
                .iter()
                .find(|(before, _)| before == key)
                .map_or(key, |(_, now)| now)
                .clone();
            let changed = self.tabs.get(&key.number).copied();
            let id = changed.unwrap_or(u64::from(key.number));
            let lookups = self.lookups.entry(id).or_default();
            *lookups += 1;
            if let Some((_, _, frame)) = self
                .move_on_lookup
                .take_if(|(window, nth, _)| (*window, *nth) == (id, *lookups))
            {
                self.frames.insert(id, frame);
            }
            if self.permission_lost {
                return Err(IdentityError::Read(
                    "Accessibility permission required.".into(),
                ));
            }
            if self.silent.contains(&id) {
                return Err(IdentityError::Unanswered);
            }
            if self.unavailable.contains(&id) {
                return Err(key.refusal("Protected or ambiguous identity."));
            }
            let current = match changed {
                Some(_) => key == tab(key.number),
                None => key == identity(id) && !self.tabs.values().any(|window| *window == id),
            };
            Ok(current
                .then(|| self.frames.get(&id).map(|&frame| (id, frame)))
                .flatten())
        }
    }

    fn view() -> DeskView {
        DeskView {
            members: [(1, "1".into()), (2, "1".into()), (3, "6".into())].into(),
            displays: [
                ("1".into(), "A".into()),
                ("2".into(), "A".into()),
                ("6".into(), "B".into()),
            ]
            .into(),
            selected: [("A".into(), "2".into()), ("B".into(), "6".into())].into(),
            layouts: BTreeMap::new(),
            ..Default::default()
        }
    }

    fn window_setup() -> (Fake, Vec<Observed>, Vec<Screen>) {
        let windows = vec![
            window(1, 20, 20),
            window(2, 140, 20),
            window(3, -200, 70),
            window(4, 500, 20),
        ];
        let screens = vec![
            screen("A", rect(0, 20, 1000, 600), true),
            screen("B", rect(-300, 50, 300, 500), false),
        ];
        let topology = vec![(1, rect(0, 0, 1000, 640)), (2, rect(-300, 0, 300, 550))];
        let fake = Fake {
            topology,
            frames: windows
                .iter()
                .map(|window| (window.id, window.frame))
                .collect(),
            ..Fake::default()
        };
        (fake, windows, screens)
    }

    fn switch(
        isolation: &mut Isolation,
        fake: &mut Fake,
        windows: &[Observed],
        screens: &[Screen],
        view: &DeskView,
    ) -> Result<(), String> {
        isolation.switch(
            fake,
            Switch {
                topology: vec![(1, rect(0, 0, 1000, 640)), (2, rect(-300, 0, 300, 550))],
                screens,
                view,
                windows,
                display: "A",
                selection_only: true,
                unparked_transfers: &[],
                transfers: &[],
            },
        )
    }

    #[test]
    fn minimising_hides_and_restores_windows_where_they_were() {
        let (mut fake, windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        let frames = fake.frames.clone();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let mut desks = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.minimised, Some([1, 2].into()));
        assert_eq!(fake.frames, frames);
        assert_eq!(read(&path).unwrap().entries.len(), 2);

        fake.minimised = Some([2].into());
        fake.frames.insert(1, rect(30, 35, 90, 80));
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.minimised, Some(BTreeSet::new()));
        assert_eq!(fake.frames, frames);
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn a_switch_hides_a_whole_workspace_and_brings_one_back_in_one_request_each() {
        let (mut fake, windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        let mut desks = view();
        desks.members.insert(4, "2".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(
            fake.visibility_requests,
            [(vec![1, 2], true), (vec![4], true), (vec![1, 2], false),]
        );
        assert_eq!(fake.minimised, Some([4].into()));
    }

    fn return_windows_resized_while_hidden(late: Option<WindowId>) -> Vec<Vec<WindowId>> {
        let (mut fake, mut windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        let frames = fake.frames.clone();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        let mut desks = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        for window in &mut windows[..2] {
            window.frame.width += 40;
            fake.frames.insert(window.id, window.frame);
        }
        fake.place_batches.clear();
        fake.late_in_batch = late;
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.frames, frames);
        assert_eq!(fake.minimised, Some(BTreeSet::new()));
        fake.place_batches
    }

    #[test]
    fn windows_resized_while_hidden_go_back_to_their_places_together() {
        assert_eq!(return_windows_resized_while_hidden(None), [[1, 2]]);
    }

    #[test]
    fn a_window_that_misses_the_shared_move_is_moved_again() {
        assert_eq!(
            return_windows_resized_while_hidden(Some(2)),
            [vec![1, 2], vec![2]]
        );
    }

    #[test]
    fn a_window_that_moved_leaves_the_rest_of_its_workspace_in_view() {
        let (mut fake, windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        fake.move_on_lookup = Some((2, 2, rect(200, 60, 90, 80)));
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        let error = switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err();
        assert!(window_moved(&error), "{error}");
        assert_eq!(fake.visibility_requests, []);
        assert!(!isolation.needs_recovery());
    }

    #[test]
    fn a_refused_minimise_brings_the_other_windows_back() {
        let (mut fake, windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        fake.refuse_minimise = Some(2);
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        assert!(switch(&mut isolation, &mut fake, &windows, &screens, &view()).is_err());
        assert_eq!(fake.minimised, Some(BTreeSet::new()));
        assert!(!isolation.has_entries());
    }

    #[test]
    fn minimised_windows_come_back_after_a_crash() {
        let (mut fake, windows, screens) = window_setup();
        fake.minimised = Some(BTreeSet::new());
        let frames = fake.frames.clone();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        drop(isolation);
        fake.visibility_requests.clear();

        let mut restarted = Isolation::open(Ok(path));
        assert!(restarted.needs_recovery());
        let topology = fake.topology.clone();
        restarted
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert_eq!(fake.minimised, Some(BTreeSet::new()));
        assert_eq!(fake.visibility_requests, [(vec![1, 2], false)]);
        assert_eq!(fake.frames, frames);
        assert!(!restarted.has_entries());
    }

    #[test]
    fn parks_only_this_displays_inactive_members_and_reads_back_on_switch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.journal_path = Some(path.clone());
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert!(hidden(fake.frames[&1], &fake.topology));
        assert!(hidden(fake.frames[&2], &fake.topology));
        assert_eq!(fake.frames[&3], windows[2].frame);
        assert_eq!(fake.frames[&4], windows[3].frame);
        let bytes = std::fs::read_to_string(&path).unwrap();
        assert!(!bytes.contains("Fixture"));
        assert!(read(&path).unwrap().pending.is_empty());
        assert_eq!(isolation.parked_ids(), [1, 2].into());
        view.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert!(!isolation.has_entries());
    }

    #[test]
    fn each_moved_window_is_looked_up_once_before_and_once_after_its_move() {
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        let (mut fake, windows, screens) = window_setup();
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(isolation.parked_ids(), [1, 2].into());
        assert_eq!(fake.lookups, [(1, 2), (2, 2)].into());

        fake.lookups.clear();
        view.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert_eq!(fake.lookups, [(1, 2), (2, 2)].into());
    }

    #[test]
    fn releasing_an_excluded_app_brings_parked_windows_back_and_leaves_one_already_in_view() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.journal_path = Some(path.clone());
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        assert_eq!(isolation.parked_ids(), [1, 2].into());
        let by_hand = rect(300, 200, 90, 80);
        fake.frames.insert(1, by_hand);
        fake.minimum_restore_width = Some(180);
        let topology = fake.topology.clone();
        let report = isolation
            .release_excluded(&mut fake, &screens, Some(&topology), |app| {
                app.bundle_id == Some("org.nimble.Test")
            })
            .unwrap();
        assert_eq!(fake.frames[&1], by_hand, "never snapped back");
        assert_eq!(fake.frames[&2], rect(140, 20, 180, 80));
        assert_eq!(report.released_ids, [1, 2].into());
        assert!(report.blocked.is_empty());
        assert!(!isolation.has_entries());
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn releasing_an_excluded_window_restores_its_partly_offscreen_position_at_its_minimum_width() {
        for width in [200, 300] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("recovery.json");
            let mut isolation = Isolation::open(Ok(path.clone()));
            let (mut fake, mut windows, screens) = window_setup();
            let original = rect(950, 100, 200, 80);
            windows[0].frame = original;
            fake.frames.insert(1, original);
            switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
            let topology = fake.topology.clone();
            assert!(hidden(fake.frames[&1], &topology));
            fake.minimum_restore_width = Some(width);

            let report = isolation
                .release_excluded(&mut fake, &screens, Some(&topology), |_| true)
                .unwrap();
            assert_eq!(fake.frames[&1], rect(950, 100, width, 80));
            assert_eq!(report.released_ids, [1, 2].into());
            assert!(read(&path).unwrap().entries.is_empty());
        }
    }

    #[test]
    fn exclusion_release_keeps_a_window_that_another_restore_pushes_out_of_reach() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        let topology = fake.topology.clone();
        let unreachable = rect(20, 10, 90, 80);
        assert!(!hidden(unreachable, &topology));
        fake.disturb = Some((2, 1, unreachable));

        let (_, blocked) = isolation
            .release_excluded(&mut fake, &screens, Some(&topology), |_| true)
            .unwrap_err();
        assert_eq!(blocked.len(), 1);
        assert_eq!(isolation.parked_ids(), [1].into());
        let journal = read(&path).unwrap();
        assert_eq!(journal.entries.len(), 1);
        assert_eq!(journal.entries[0].identity, identity(1));
        assert_eq!(fake.frames[&2], windows[1].frame);
    }

    #[test]
    fn rename_keeps_parked_windows_recoverable_after_reopening_the_journal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.journal_path = Some(path.clone());
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        let before = fake.frames.clone();
        let renamed = isolation.rename_bytes("1", "Review").unwrap().unwrap();
        assert_eq!(isolation.count_for("1"), 2);
        crate::runtime::config::write_atomic(&path, &renamed).unwrap();
        isolation.rename("1", "Review");
        assert_eq!(isolation.count_for("Review"), 2);
        assert_eq!(fake.frames, before);

        let mut reopened = Isolation::open(Ok(path));
        assert_eq!(reopened.count_for("Review"), 2);
        let topology = fake.topology.clone();
        reopened
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        for window in windows {
            assert_eq!(fake.frames[&window.id], window.frame);
        }
    }

    #[test]
    fn parks_an_explicit_send_to_an_inactive_desk_on_another_display() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, mut windows, screens) = window_setup();
        windows[3].frame = rect(-180, 160, 90, 80);
        fake.frames.insert(4, windows[3].frame);
        fake.journal_path = Some(path.clone());
        let topology = fake.topology.clone();
        let mut view = view();
        view.selected.insert("A".into(), "1".into());
        view.displays.insert("7".into(), "B".into());
        view.members.insert(1, "7".into());
        view.members.insert(4, "7".into());
        let destination = rect(-210, 70, 90, 80);
        isolation
            .switch(
                &mut fake,
                Switch {
                    topology: topology.clone(),
                    screens: &screens,
                    view: &view,
                    windows: &windows,
                    display: "A",
                    selection_only: false,
                    unparked_transfers: &[],
                    transfers: &[Move {
                        id: 1,
                        frame: destination,
                    }],
                },
            )
            .unwrap();

        assert!(hidden(fake.frames[&1], &topology));
        assert_eq!(isolation.parked_ids(), [1].into());
        assert_eq!(fake.written.len(), 1);
        let journal = read(&path).unwrap();
        assert!(journal.pending.is_empty());
        assert_eq!(journal.entries[0].activation, destination);
        assert_eq!(journal.entries[0].original, windows[0].frame);
    }

    #[test]
    fn a_local_refusal_skips_only_the_outgoing_window_after_a_fresh_sample() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.stale.insert(2);
        fake.stale.insert(1);
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        assert_eq!(isolation.take_unanswered(), [1, 2].into());
        assert!(fake.written.is_empty());
        assert!(!path.exists());
        fake.stale.clear();
        fake.silent.insert(2);
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        assert_eq!(isolation.parked_ids(), [1].into());
        assert_eq!(isolation.take_unanswered(), [2].into());
        fake.silent.clear();
        fake.unavailable.insert(2);
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(isolation.parked_ids(), [1].into());
        assert_eq!(
            read(&path)
                .unwrap()
                .entries
                .iter()
                .map(|e| e.identity.number)
                .collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert_eq!(
            isolation.skipped_reason(&view).unwrap(),
            "Skipped Fixture window 2: Protected or ambiguous identity."
        );

        fake.unavailable.insert(1);
        view.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(isolation.parked_ids(), [1].into());
        assert_eq!(read(&path).unwrap().entries.len(), 1);
        fake.unavailable.remove(&1);
        let topology = fake.topology.clone();
        Isolation::open(Ok(path))
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert!(fake.written.iter().all(|m| m.id == 1));
    }

    #[test]
    fn clamping_rolls_back_including_the_window_that_failed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let before = fake.frames.clone();
        fake.clamp = Some(2);
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err();
        assert_eq!(fake.frames, before);
        assert_eq!(
            fake.written
                .iter()
                .map(|movement| movement.id)
                .collect::<Vec<_>>(),
            [1, 2, 2, 1]
        );
        assert!(read(&path).unwrap().entries.is_empty());
        assert!(!isolation.needs_recovery());
    }

    #[test]
    fn keeps_the_transaction_journal_if_a_display_unplugs_during_undo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.clamp = Some(2);
        fake.change_topology_after_undo = Some(vec![fake.topology[1]]);
        let error = switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err();
        assert!(error.contains("recovery is pending"));
        assert_eq!(read(&path).unwrap().entries.len(), 2);
        assert_eq!(read(&path).unwrap().pending.len(), 2);
        assert_eq!(
            fake.written
                .iter()
                .map(|movement| movement.id)
                .collect::<Vec<_>>(),
            [1, 2, 2]
        );
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert!(hidden(fake.frames[&2], &fake.topology));
    }

    #[test]
    fn recovers_to_a_drawable_mirror_source_while_parking_stays_disallowed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        fake.mirrored = true;
        let topology = vec![fake.topology[1]];
        fake.topology = topology.clone();
        assert!(fake.isolation_topology().is_err());
        isolation.check_topology(None);
        assert!(isolation.needs_recovery());
        isolation
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert!(fits(fake.frames[&1], screens[1].work_area));
        assert!(fits(fake.frames[&2], screens[1].work_area));
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn verifies_the_whole_transaction_after_a_later_move_disturbs_an_earlier_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let before = fake.frames.clone();
        fake.disturb = Some((2, 1, rect(-40, 20, 90, 80)));
        assert_eq!(
            switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err(),
            "A window did not reach its requested frame."
        );
        assert_eq!(fake.frames, before);
        assert!(read(&path).unwrap().entries.is_empty());

        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        let path = dir.path().join("cross-batch.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        let before = fake.frames.clone();
        fake.disturb = Some((3, 1, rect(-40, 20, 90, 80)));
        desks.selected.insert("A".into(), "1".into());
        assert_eq!(
            switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap_err(),
            "A Workspace window moved during the Workspace switch."
        );
        assert_eq!(fake.frames, before);
        assert_eq!(read(&path).unwrap().entries.len(), 2);
    }

    #[test]
    fn failure_after_rename_cannot_repark_windows_without_a_durable_record() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        view.selected.insert("A".into(), "1".into());
        fake.written.clear();
        let topology = fake.topology.clone();
        let request = Switch {
            topology,
            screens: &screens,
            view: &view,
            windows: &windows,
            display: "A",
            unparked_transfers: &[],
            transfers: &[],
            selection_only: true,
        };
        let mut writes = 0;
        let store = |path: &Path, journal: &Journal| {
            writes += 1;
            match writes {
                1 => save(path, journal),
                2 => {
                    save(path, journal)?;
                    Err("Directory sync failed after rename.".into())
                }
                _ => Err("Could not rearm the rollback journal.".into()),
            }
        };
        assert!(
            isolation
                .switch_with_store(&mut fake, request, store)
                .is_err()
        );
        assert_eq!(writes, 3);
        assert!(isolation.needs_recovery());
        assert_eq!(
            fake.written,
            [
                Move {
                    id: 1,
                    frame: windows[0].frame
                },
                Move {
                    id: 2,
                    frame: windows[1].frame
                },
            ]
        );
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn a_failed_save_keeps_a_hidden_window_in_its_old_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let mut view = view();
        view.displays.insert("3".into(), "A".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        fake.written.clear();
        view.members.insert(1, "3".into());
        let saved = std::fs::read(&path).unwrap();
        for failing in [1, 2] {
            let request = Switch {
                topology: fake.topology.clone(),
                screens: &screens,
                view: &view,
                windows: &windows,
                display: "A",
                unparked_transfers: &[],
                transfers: &[],
                selection_only: false,
            };
            let mut writes = 0;
            let store = |path: &Path, journal: &Journal| {
                writes += 1;
                save(path, journal)?;
                if writes == failing {
                    return Err("Directory sync failed after rename.".into());
                }
                Ok(())
            };
            assert_eq!(
                isolation.switch_with_store(&mut fake, request, store),
                Err("Directory sync failed after rename.".into())
            );
            assert_eq!([isolation.count_for("1"), isolation.count_for("3")], [2, 0]);
            assert_eq!(isolation.parked[&1].desk, "1");
            assert_eq!(std::fs::read(&path).unwrap(), saved);
        }
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!([isolation.count_for("1"), isolation.count_for("3")], [1, 1]);
        assert_eq!(isolation.parked[&1].desk, "3");
        assert_eq!(Isolation::open(Ok(path)).count_for("3"), 1);
        assert!(fake.written.is_empty());
    }

    #[test]
    fn keeps_records_when_work_areas_are_stale_or_a_display_changes_during_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        fake.written.clear();
        let topology = fake.topology.clone();
        fake.topology.remove(0);
        isolation
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap_err();
        assert!(fake.written.is_empty());

        fake.topology = topology.clone();
        fake.change_topology_after_move = Some(vec![topology[1]]);
        isolation
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap_err();
        assert_eq!(fake.written.len(), 1);
        assert_eq!(read(&path).unwrap().entries.len(), 2);
        assert!(isolation.needs_recovery());
    }

    #[test]
    fn reparking_an_app_requires_recovery_if_a_display_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        let topology = fake.topology.clone();
        fake.frames.insert(1, windows[0].frame);
        fake.change_topology_after_move = Some(vec![topology[1]]);

        assert!(
            isolation
                .repark_visible_app(&mut fake, &identity(1).bundle_id, &topology)
                .is_err()
        );
        assert!(isolation.needs_recovery());
        assert_eq!(read(&path).unwrap().entries.len(), 2);
    }

    #[test]
    fn reparking_checks_for_display_changes_even_when_no_window_needs_to_move() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        let topology = fake.topology.clone();
        fake.written.clear();
        fake.unavailable.insert(1);
        fake.change_topology_on_lookup = Some(vec![topology[1]]);

        assert!(
            isolation
                .repark_visible_app(&mut fake, &identity(1).bundle_id, &topology)
                .is_err()
        );
        assert!(fake.written.is_empty());
        assert!(isolation.needs_recovery());
        assert_eq!(read(&path).unwrap().entries.len(), 2);
    }

    #[test]
    fn detects_a_visible_inactive_window_after_resume_or_unminimise() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path));
        let (mut fake, windows, screens) = window_setup();
        let view = view();
        assert!(isolation.visible_inactive_windows(&fake.topology, &view, &windows));
        switch(&mut isolation, &mut fake, &windows[..1], &screens, &view).unwrap();
        assert!(!isolation.visible_inactive_windows(&fake.topology, &view, &windows[..1]));
        assert!(isolation.visible_inactive_windows(&fake.topology, &view, &windows));
        let topology = fake.topology.clone();
        isolation
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert!(isolation.visible_inactive_windows(&fake.topology, &view, &windows[..1]));
    }

    #[test]
    fn crash_replay_waits_for_permission_and_protected_windows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.clamp = Some(2);
        fake.reject_undo = Some(1);
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err();
        assert!(isolation.needs_recovery());
        assert_eq!(read(&path).unwrap().pending.len(), 2);
        let mut restarted = Isolation::open(Ok(path.clone()));
        fake.permission_lost = true;
        fake.written.clear();
        let topology = fake.topology.clone();
        restarted
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap_err();
        assert!(fake.written.is_empty());
        assert_eq!(read(&path).unwrap().entries.len(), 2);

        fake.permission_lost = false;
        fake.unavailable.insert(1);
        fake.reject_undo = None;
        restarted
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap_err();
        assert_eq!(read(&path).unwrap().entries.len(), 1);
        assert!(fake.written.is_empty());

        fake.unavailable.clear();
        let smaller = screen("C", rect(900, 20, 60, 60), true);
        let topology = vec![(3, rect(900, 0, 60, 100))];
        fake.topology = topology.clone();
        restarted
            .recover(&mut fake, &[smaller], Some(&topology))
            .unwrap();
        assert_eq!(fake.frames[&1], rect(900, 20, 60, 60));
        assert_eq!(fake.frames[&4], windows[3].frame);
        assert!(!restarted.needs_recovery());
    }

    #[test]
    fn display_change_recovers_surviving_windows_and_ignores_a_closed_windows_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        fake.frames.remove(&1);
        let replacement = window(5, 20, 20);
        fake.frames.insert(replacement.id, replacement.frame);
        fake.written.clear();
        fake.topology.pop();
        isolation.check_topology(Some(&fake.topology));
        assert!(isolation.needs_recovery());
        let topology = fake.topology.clone();
        isolation
            .recover(&mut fake, &screens[..1], Some(&topology))
            .unwrap();
        assert_eq!(
            fake.written,
            [Move {
                id: 2,
                frame: windows[1].frame
            }]
        );
        assert!(read(&path).unwrap().entries.is_empty());
        assert_eq!(fake.frames[&replacement.id], replacement.frame);
    }

    #[test]
    fn a_window_that_returns_to_view_at_its_minimum_size_does_not_block_switching() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, mut windows, screens) = window_setup();
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert!(hidden(fake.frames[&1], &fake.topology));

        fake.minimum_restore_width = Some(180);
        let topology = fake.topology.clone();
        let mut restarted = Isolation::open(Ok(path.clone()));
        restarted
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert_eq!(fake.frames[&1], rect(20, 20, 180, 80));
        assert!(!restarted.needs_recovery());
        assert!(read(&path).unwrap().entries.is_empty());
        assert!(restarted.admission(&topology, &screens).is_ok());

        for window in &mut windows {
            window.frame = fake.frames[&window.id];
        }
        switch(&mut restarted, &mut fake, &windows, &screens, &view).unwrap();
        assert!(hidden(fake.frames[&1], &topology));

        view.selected.insert("A".into(), "1".into());
        switch(&mut restarted, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
    }

    #[test]
    fn a_switch_takes_back_a_hidden_window_the_system_already_put_in_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        let (mut fake, windows, screens) = window_setup();
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert!(hidden(fake.frames[&1], &fake.topology));

        fake.frames.insert(1, rect(108, 85, 300, 200));
        view.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert!(!isolation.needs_recovery());
    }

    #[test]
    fn a_window_reaches_its_place_anywhere_on_the_display_it_was_sent_to() {
        let topology = vec![(1, rect(0, 0, 1000, 640)), (2, rect(-300, 0, 300, 550))];
        let sent = rect(-280, 100, 200, 200);
        assert!(reached(sent, sent, &topology));
        assert!(reached(sent, rect(-250, 60, 220, 300), &topology));
        assert!(!reached(sent, rect(100, 100, 200, 200), &topology));
        assert!(!reached(sent, rect(-299, 549, 200, 200), &topology));
        assert!(reached(sent, rect(-280, 100, 900, 200), &topology));
    }

    #[test]
    fn a_switch_can_hide_a_window_left_over_from_the_last_quit_as_soon_as_its_app_answers() {
        let (_dir, path, mut fake, screens, _) = parked_with_tabs();
        let topology = fake.topology.clone();
        fake.silent.insert(1);
        let mut next = Isolation::open(Ok(path.clone()));
        next.recover_to_hide_again(&mut fake, &screens, Some(&topology))
            .unwrap();
        next.retry_waiting(&mut fake, &screens, &topology);
        assert!(next.has_entries() && next.parked_ids().is_empty());

        fake.silent.clear();
        let mut windows = vec![window(1, 0, 0), window(2, 0, 0)];
        for window in &mut windows {
            window.bundle_id = Some(identity(1).bundle_id.into());
            window.frame = fake.frames[&window.id];
        }
        assert!(hidden(windows[0].frame, &topology));
        switch(&mut next, &mut fake, &windows, &screens, &view()).unwrap();
        assert_eq!(next.parked_ids(), [1, 2].into());
        assert_eq!(next.parked_frame(1), Some(window(1, 20, 20).frame));
        assert!(hidden(fake.frames[&1], &topology));
        assert_eq!(numbers(&path), [1, 2]);
    }

    fn parked_with_tabs() -> (tempfile::TempDir, PathBuf, Fake, Vec<Screen>, Isolation) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let (mut fake, windows, screens) = window_setup();
        let mut isolation = Isolation::open(Ok(path.clone()));
        switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();
        (dir, path, fake, screens, isolation)
    }

    fn numbers(path: &Path) -> Vec<u32> {
        let journal = read(path).unwrap();
        let mut numbers: Vec<_> = journal
            .entries
            .iter()
            .map(|entry| entry.identity.number)
            .collect();
        numbers.sort_unstable();
        numbers
    }

    #[test]
    fn a_hidden_window_keeps_its_record_whichever_tab_is_selected() {
        let (_dir, path, mut fake, screens, mut isolation) = parked_with_tabs();
        let hidden_at = fake.frames[&1];
        fake.change_tab(1, 1, 91);
        assert!(!isolation.forget_closed(&mut fake, &[2, 3, 4].into()));
        assert_eq!(numbers(&path), [2, 91]);
        assert!(fake.tab_changes.is_empty() && isolation.is_parked_native(91));
        fake.change_tab(1, 91, 92);

        let mut desks = view();
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &[], &screens, &desks).unwrap();
        assert_ne!(fake.frames[&1], hidden_at);
        assert_eq!(fake.frames[&1], window(1, 20, 20).frame);
        assert!(numbers(&path).is_empty() && isolation.parked_ids().is_empty());
    }

    #[test]
    fn a_hidden_window_whose_tab_changed_comes_back_after_nimble_is_killed() {
        for saved in [false, true] {
            let (_dir, path, mut fake, screens, mut isolation) = parked_with_tabs();
            let topology = fake.topology.clone();
            fake.change_tab(1, 1, 91);
            if saved {
                isolation.forget_closed(&mut fake, &[1, 2, 3, 4].into());
            } else {
                fake.tab_in_place = Some((identity(1), tab(91)));
            }
            drop(isolation);
            fake.tab_changes.clear();
            fake.journal_path = Some(path.clone());

            let mut next = Isolation::open(Ok(path.clone()));
            next.recover(&mut fake, &screens, Some(&topology)).unwrap();
            assert_eq!(fake.tab_searches, 1, "one search for both windows");
            assert_eq!(fake.frames[&1], window(1, 20, 20).frame, "saved: {saved}");
            assert_eq!(fake.frames[&2], window(2, 140, 20).frame);
            assert!(numbers(&path).is_empty());
        }
    }

    #[test]
    fn a_tab_change_nimble_cannot_save_is_saved_later_and_loses_no_window() {
        let (dir, path, mut fake, screens, mut isolation) = parked_with_tabs();
        let topology = fake.topology.clone();
        fake.change_tab(1, 1, 91);
        isolation.path = Some(dir.path().join("missing").join("recovery.json"));
        std::fs::write(dir.path().join("missing"), "").unwrap();
        assert!(!isolation.forget_closed(&mut fake, &[2, 3, 4].into()));
        assert_eq!(numbers(&path), [1, 2]);
        assert_eq!(isolation.parked_ids(), [1, 2].into());
        assert_eq!(fake.tab_changes.len(), 1);

        isolation.path = Some(path.clone());
        isolation.forget_closed(&mut fake, &[2, 3, 4].into());
        assert_eq!(numbers(&path), [2, 91]);
        isolation.require_recovery();
        isolation
            .recover(&mut fake, &screens, Some(&topology))
            .unwrap();
        assert_eq!(fake.frames[&1], window(1, 20, 20).frame);
        assert!(numbers(&path).is_empty());
    }

    #[test]
    fn a_hidden_window_that_became_another_s_tab_leaves_one_record() {
        let (_dir, path, mut fake, _, mut isolation) = parked_with_tabs();
        fake.tab_changes.push((identity(1), identity(2)));
        isolation.forget_closed(&mut fake, &[1, 2, 3, 4].into());
        assert_eq!(numbers(&path), [2]);
        assert_eq!(isolation.parked_ids(), [1].into());
    }

    #[test]
    fn a_window_left_unreachable_at_the_last_quit_comes_back_when_its_app_answers() {
        for minimises in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("recovery.json");
            let (mut fake, windows, screens) = window_setup();
            fake.minimised = minimises.then(BTreeSet::new);
            let topology = fake.topology.clone();
            switch(
                &mut Isolation::open(Ok(path.clone())),
                &mut fake,
                &windows,
                &screens,
                &view(),
            )
            .unwrap();
            fake.silent.insert(1);

            let mut next = Isolation::open(Ok(path.clone()));
            next.recover(&mut fake, &screens, Some(&topology))
                .unwrap_err();
            assert!(next.only_unreachable_windows_left());
            next.recover_to_hide_again(&mut fake, &screens, Some(&topology))
                .unwrap();
            assert!(!next.needs_recovery() && next.has_entries());
            assert!(window_in_view(&fake, 2, fake.frames[&2], &topology));

            let mut now = windows.clone();
            now.iter_mut()
                .for_each(|window| window.frame = fake.frames[&window.id]);
            now.retain(|window| window.id != 1);
            switch(&mut next, &mut fake, &now, &screens, &view()).unwrap();
            let recorded = |path: &Path| {
                let journal = read(path).unwrap();
                let mut numbers: Vec<_> = journal
                    .entries
                    .iter()
                    .map(|entry| entry.identity.number)
                    .collect();
                numbers.sort_unstable();
                numbers
            };
            assert_eq!(recorded(&path), [1, 2]);

            fake.silent.clear();
            next.retry_waiting(&mut fake, &screens, &topology);
            assert_eq!(fake.frames[&1], windows[0].frame);
            assert!(window_in_view(&fake, 1, fake.frames[&1], &topology));
            assert_eq!(recorded(&path), [2]);
        }
    }

    #[test]
    fn recovery_keeps_a_window_that_another_restore_pushes_out_of_reach() {
        for unreachable in [rect(980, 260, 90, 80), rect(20, 10, 90, 80)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("recovery.json");
            let mut isolation = Isolation::open(Ok(path.clone()));
            let (mut fake, windows, screens) = window_setup();
            switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap();

            fake.disturb = Some((2, 1, unreachable));
            let topology = fake.topology.clone();
            assert!(!hidden(unreachable, &topology));
            assert!(
                isolation
                    .recover(&mut fake, &screens, Some(&topology))
                    .is_err()
            );
            assert!(isolation.needs_recovery());
            let journal = read(&path).unwrap();
            assert_eq!(journal.entries.len(), 1);
            assert_eq!(journal.entries[0].identity, identity(1));
            assert_eq!(fake.frames[&2], windows[1].frame);
        }
    }

    #[test]
    fn parks_in_the_bottom_right_corner_or_bottom_left_beside_a_neighbour() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], rect(999, 639, 90, 80));
        assert_eq!(fake.frames[&2], rect(999, 639, 90, 80));
        assert_eq!(
            isolation.parked_geometry(1),
            Some((windows[0].frame, rect(999, 639, 90, 80)))
        );

        view.selected.insert("B".into(), "7".into());
        view.displays.insert("7".into(), "B".into());
        let topology = fake.topology.clone();
        isolation
            .switch(
                &mut fake,
                Switch {
                    topology,
                    screens: &screens,
                    view: &view,
                    windows: &windows,
                    display: "B",
                    selection_only: true,
                    unparked_transfers: &[],
                    transfers: &[],
                },
            )
            .unwrap();
        assert_eq!(fake.frames[&3], rect(-389, 549, 90, 80));
        assert!(hidden(fake.frames[&3], &fake.topology));
        assert_eq!(isolation.parked_ids(), [1, 2, 3].into());
        assert_eq!(read(&path).unwrap().entries.len(), 3);
    }

    #[test]
    fn accepts_the_frame_macos_clamps_within_the_corner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        fake.sliver = Some((39, 39));
        let mut view = view();
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        let clamped = rect(960, 600, 90, 80);
        assert_eq!(fake.frames[&1], clamped);
        assert_eq!(
            isolation.parked_geometry(1),
            Some((windows[0].frame, clamped))
        );
        let journal = read(&path).unwrap();
        assert!(journal.pending.is_empty());
        assert!(journal.entries.iter().all(|entry| entry.parked == clamped));
        assert!(!isolation.visible_inactive_windows(
            &fake.topology,
            &view,
            &[Observed {
                app_ids: Vec::new(),
                frame: clamped,
                ..windows[0].clone()
            }]
        ));

        view.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert!(!isolation.has_entries());
    }

    #[test]
    fn hides_in_the_less_blocked_corner_when_both_are_blocked_and_returns_the_windows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, _, _) = window_setup();
        let topology = vec![
            (1, rect(0, 0, 1000, 640)),
            (2, rect(-300, 300, 300, 400)),
            (3, rect(1000, 300, 300, 400)),
        ];
        let screens = vec![screen("A", rect(0, 20, 1000, 600), true)];
        let windows = vec![window(1, 20, 20), window(2, 140, 20)];
        fake.topology = topology.clone();
        fake.frames = windows.iter().map(|w| (w.id, w.frame)).collect();
        fake.journal_path = Some(path.clone());
        let mut view = DeskView {
            members: [(1, "1".into()), (2, "1".into())].into(),
            displays: [("1".into(), "A".into()), ("2".into(), "A".into())].into(),
            selected: [("A".into(), "2".into())].into(),
            layouts: BTreeMap::new(),
            ..Default::default()
        };
        let go = |isolation: &mut Isolation, fake: &mut Fake, view: &DeskView| {
            isolation.switch(
                fake,
                Switch {
                    topology: topology.clone(),
                    screens: &screens,
                    view,
                    windows: &windows,
                    display: "A",
                    selection_only: true,
                    unparked_transfers: &[],
                    transfers: &[],
                },
            )
        };
        go(&mut isolation, &mut fake, &view).unwrap();
        for id in [1, 2] {
            let frame = fake.frames[&id];
            assert_eq!(frame.y, 639);
            assert!(!clear_of_others(frame, 1, &topology));
            assert!(hidden(frame, &topology));
        }
        assert_eq!(isolation.parked_ids(), [1, 2].into());
        assert_eq!(read(&path).unwrap().entries.len(), 2);
        view.selected.insert("A".into(), "1".into());
        go(&mut isolation, &mut fake, &view).unwrap();
        assert_eq!(fake.frames[&1], windows[0].frame);
        assert_eq!(fake.frames[&2], windows[1].frame);
        assert!(!isolation.has_entries());
    }

    #[test]
    fn a_visible_window_straddling_a_corner_onto_another_display_is_not_hidden() {
        let topology = vec![(1, rect(0, 0, 1000, 640)), (2, rect(900, 500, 400, 400))];
        assert!(!hidden(rect(950, 600, 90, 80), &topology));
        assert!(
            hidden(rect(999, 639, 90, 80), &topology) || hidden(rect(-89, 639, 90, 80), &topology)
        );
    }

    #[test]
    fn skips_only_a_display_the_native_sample_leaves_out_and_names_it() {
        let (_, _, screens) = window_setup();
        let topology = vec![(1, rect(0, 0, 1000, 640))];
        let note = admit(&topology, &screens).unwrap().unwrap();
        assert!(note.contains("Skipped B"), "{note}");
        assert!(!note.contains("Skipped A"), "{note}");
    }

    #[test]
    fn rejects_a_clamp_that_leaves_more_than_a_sliver_visible() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = window_setup();
        let before = fake.frames.clone();
        fake.sliver = Some((0, 100));
        let error = switch(&mut isolation, &mut fake, &windows, &screens, &view()).unwrap_err();
        assert!(error.contains("requested frame"));
        assert_eq!(fake.frames, before);
        assert!(read(&path).unwrap().entries.is_empty());
    }

    fn built_in_display_with_placement_limit(
        lowest_top: i32,
    ) -> (Fake, Vec<Observed>, Vec<Screen>) {
        let observed = |id, app_name: &str, frame| Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: None,
            app_name: app_name.into(),
            traits: Default::default(),
            frame,
        };
        let windows = vec![
            observed(1, "Microsoft Edge", rect(14, 58, 2008, 1194)),
            observed(2, "T3 Code", rect(14, 58, 1000, 1194)),
            observed(3, "Ghostty", rect(1028, 58, 1014, 1194)),
        ];
        let fake = Fake {
            topology: vec![(1, rect(0, 0, 2056, 1329))],
            frames: windows.iter().map(|w| (w.id, w.frame)).collect(),
            lowest_top: Some(lowest_top),
            ..Fake::default()
        };
        let screens = vec![screen("A", rect(0, 38, 2056, 1228), true)];
        (fake, windows, screens)
    }

    fn switch_built_in(
        isolation: &mut Isolation,
        fake: &mut Fake,
        windows: &[Observed],
        screens: &[Screen],
        selected: &str,
    ) -> Result<(), String> {
        let view = DeskView {
            members: [(1, "1".into()), (2, "1".into()), (3, "1".into())].into(),
            displays: [("1".into(), "A".into()), ("2".into(), "A".into())].into(),
            selected: [("A".into(), selected.into())].into(),
            layouts: BTreeMap::new(),
            ..Default::default()
        };
        let topology = fake.topology.clone();
        isolation.switch(
            fake,
            Switch {
                topology,
                screens,
                view: &view,
                windows,
                display: "A",
                selection_only: true,
                unparked_transfers: &[],
                transfers: &[],
            },
        )
    }

    #[test]
    fn parks_a_window_whose_top_stops_above_the_bottom_corner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = built_in_display_with_placement_limit(1225);
        fake.journal_path = Some(path.clone());
        switch_built_in(&mut isolation, &mut fake, &windows, &screens, "2").unwrap();
        let parked = rect(2055, 1225, 2008, 1194);
        assert_eq!(fake.written[0].frame, rect(2055, 1328, 2008, 1194));
        assert_eq!(fake.frames[&1], parked);
        for window in &windows {
            assert!(hidden(fake.frames[&window.id], &fake.topology));
        }
        assert_eq!(isolation.parked_ids(), [1, 2, 3].into());
        assert_eq!(
            isolation.parked_geometry(1),
            Some((windows[0].frame, parked))
        );
        let journal = read(&path).unwrap();
        assert!(journal.pending.is_empty());
        assert_eq!(journal.entries[0].parked, parked);

        let topology = fake.topology.clone();
        let mut reopened = Isolation::open(Ok(path.clone()));
        let report = reopened
            .release_excluded(&mut fake, &screens, Some(&topology), |_| true)
            .unwrap();
        assert_eq!(report.released_ids, [1, 2, 3].into());
        for window in &windows {
            assert_eq!(fake.frames[&window.id], window.frame);
        }
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn restores_windows_from_clamped_parking_frames_when_switching_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.json");
        let mut isolation = Isolation::open(Ok(path.clone()));
        let (mut fake, windows, screens) = built_in_display_with_placement_limit(1225);
        switch_built_in(&mut isolation, &mut fake, &windows, &screens, "2").unwrap();
        switch_built_in(&mut isolation, &mut fake, &windows, &screens, "1").unwrap();
        for window in &windows {
            assert_eq!(fake.frames[&window.id], window.frame);
        }
        assert!(!isolation.has_entries());
        assert!(read(&path).unwrap().entries.is_empty());
    }

    #[test]
    fn rolls_back_when_an_app_holds_a_window_high_enough_to_show_it() {
        for lowest_top in [900, 1250] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("recovery.json");
            let mut isolation = Isolation::open(Ok(path.clone()));
            let (mut fake, mut windows, screens) =
                built_in_display_with_placement_limit(lowest_top);
            if lowest_top == 1250 {
                fake.sliver = Some((100, 0));
            }
            windows.truncate(1);
            let error =
                switch_built_in(&mut isolation, &mut fake, &windows, &screens, "2").unwrap_err();
            assert!(error.contains("requested frame"), "{error}");
            assert!(!error.contains("pending"), "{error}");
            assert_eq!(fake.frames[&1], windows[0].frame);
            assert!(read(&path).unwrap().entries.is_empty());
            assert!(!isolation.needs_recovery());
        }
        let topology = vec![(1, rect(0, 0, 2056, 1329))];
        assert!(hidden(rect(2055, 1225, 2008, 1194), &topology));
        assert!(!hidden(rect(2055, 900, 2008, 1194), &topology));
        assert!(!hidden(rect(2016, 1225, 2008, 1194), &topology));
        assert!(!hidden(rect(1990, 1225, 2008, 1194), &topology));
        assert!(!hidden(rect(2055, 1225, 2008, 90), &topology));
        let adjacent = vec![topology[0], (2, rect(2056, 1000, 1920, 1080))];
        assert!(!hidden(rect(2055, 1225, 2008, 1194), &adjacent));
    }

    fn display_above_and_beside() -> Topology {
        vec![
            (1, rect(0, 0, 5120, 1440)),
            (2, rect(1296, -1890, 3360, 1890)),
            (3, rect(-2056, 0, 2056, 1329)),
        ]
    }

    #[test]
    fn a_window_on_a_display_with_both_bottom_corners_blocked_parks_off_its_side() {
        let topology = display_above_and_beside();
        let window = rect(2000, -1500, 1600, 1000);
        let parked = parking_frame(window, topology[1], &topology).unwrap();
        assert_eq!(parked, rect(4655, -1000, 1600, 1000));
        assert!(clear_of_others(parked, 2, &topology));
        assert_eq!(blocked_area(parked, 2, &topology), 0);
    }

    #[test]
    fn every_parked_window_check_accepts_a_window_parked_off_the_side() {
        let topology = display_above_and_beside();
        let parked = rect(4655, -1000, 1600, 1000);
        let nudged = rect(4650, -996, 1600, 1000);
        for frame in [parked, nudged] {
            assert!(in_corner(frame, topology[1], &topology), "{frame:?}");
            assert!(hidden(frame, &topology), "{frame:?}");
            assert!(hidden_everywhere(frame, Some(&topology)), "{frame:?}");
        }
        for visible in [rect(2000, -1500, 1600, 1000), rect(4455, -1000, 1600, 1000)] {
            assert!(!in_corner(visible, topology[1], &topology), "{visible:?}");
            assert!(!hidden(visible, &topology), "{visible:?}");
            assert!(!hidden_everywhere(visible, Some(&topology)), "{visible:?}");
        }
        let screens = vec![
            screen("Main", rect(0, 25, 5120, 1415), true),
            screen("Above", rect(1296, -1890, 3360, 1890), false),
            screen("Built-in", rect(-2056, 0, 2056, 1329), false),
        ];
        let note = admit(&topology, &screens).unwrap().unwrap_or_default();
        assert!(!note.contains("Above"), "{note}");
    }

    #[test]
    fn a_display_with_a_clear_bottom_corner_parks_in_that_corner_as_before() {
        let topology = display_above_and_beside();
        let window = rect(100, 100, 1600, 1000);
        assert_eq!(
            parking_frame(window, topology[0], &topology),
            Some(rect(5119, 1439, 1600, 1000))
        );
        let window = rect(-2000, 100, 1600, 1000);
        assert_eq!(
            parking_frame(window, topology[2], &topology),
            Some(rect(-3655, 1328, 1600, 1000))
        );
        assert!(hidden(rect(5119, 1439, 1600, 1000), &topology));
        assert!(!hidden(rect(5119, 600, 1600, 1000), &topology));
    }

    #[test]
    fn a_window_larger_than_its_blocked_display_parks_off_its_side_or_in_the_least_blocked_corner()
    {
        let topology = display_above_and_beside();
        let wide = rect(1296, -1500, 4000, 1000);
        let parked = parking_frame(wide, topology[1], &topology).unwrap();
        assert_eq!(parked, rect(4655, -1000, 4000, 1000));
        assert!(clear_of_others(parked, 2, &topology));
        assert!(hidden(parked, &topology));
        assert!(!hidden(wide, &topology));
        let tall = rect(1296, -1890, 1600, 2400);
        assert_eq!(side_frames(tall, topology[1].1)[0].y, -1890);
        let parked = parking_frame(tall, topology[1], &topology).unwrap();
        assert_eq!(parked.y, -1);
        assert!(hidden(parked, &topology));
        assert!(!hidden(tall, &topology));
    }

    #[test]
    fn admits_any_arrangement_and_names_displays_with_both_bottom_corners_blocked() {
        let (_, _, screens) = window_setup();
        let topology = vec![(1, rect(0, 0, 1000, 640)), (2, rect(-300, 0, 300, 550))];
        assert_eq!(admit(&topology, &screens), Ok(None));
        assert!(admit(&topology, &[]).is_err());
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        assert_eq!(isolation.admission(&topology, &screens), Ok(None));
        isolation.decline("A move failed.".into());
        assert_eq!(
            isolation.admission(&topology, &screens),
            Err("A move failed.".into())
        );
        assert!(Isolation::default().admission(&topology, &screens).is_err());

        let screens = vec![
            screen("M", rect(0, 25, 1000, 575), true),
            screen("L", rect(-1000, 300, 1000, 600), false),
            screen("R", rect(1000, 300, 1000, 600), false),
        ];
        let topology = vec![
            (1, rect(0, 0, 1000, 600)),
            (2, rect(-1000, 300, 1000, 600)),
            (3, rect(1000, 300, 1000, 600)),
        ];
        let note = admit(&topology, &screens).unwrap().unwrap();
        assert!(note.contains("both bottom corners of M"), "{note}");
        assert!(note.contains("sliver"), "{note}");
        let hidden = parking_frame(rect(0, 0, 400, 300), topology[0], &topology).unwrap();
        assert_eq!(hidden.y, 599);
        assert!(blocked_area(hidden, 1, &topology) > 0);
    }

    fn two_occupied_desks_on_display_a() -> (Fake, Vec<Observed>, Vec<Screen>, DeskView) {
        let screens = vec![
            screen("A", rect(0, 20, 1000, 600), true),
            screen("B", rect(-300, 50, 300, 500), false),
        ];
        let windows = vec![
            window(1, 0, 25),
            window(2, 500, 25),
            window(3, 0, 25),
            window(4, 500, 25),
        ];
        let fake = Fake {
            frames: windows.iter().map(|w| (w.id, w.frame)).collect(),
            topology: vec![(1, rect(0, 0, 1000, 640)), (2, rect(-300, 0, 300, 550))],
            ..Fake::default()
        };
        let desks = DeskView {
            members: [
                (1, "1".into()),
                (2, "1".into()),
                (3, "2".into()),
                (4, "2".into()),
            ]
            .into(),
            displays: [("1".into(), "A".into()), ("2".into(), "A".into())].into(),
            selected: [("A".into(), "2".into())].into(),
            ..DeskView::default()
        };
        (fake, windows, screens, desks)
    }

    fn assert_no_overlap(snapshots: &[BTreeSet<WindowId>]) {
        for visible in snapshots {
            let from_one = visible.contains(&1) || visible.contains(&2);
            let from_two = visible.contains(&3) || visible.contains(&4);
            assert!(
                !(from_one && from_two),
                "both workspaces were visible at once: {visible:?}"
            );
        }
    }

    fn assert_a_workspace_stays_in_view(snapshots: &[BTreeSet<WindowId>]) {
        assert!(!snapshots.is_empty());
        for visible in snapshots {
            assert!(
                visible.is_superset(&[1, 2].into()) || visible.is_superset(&[3, 4].into()),
                "the desktop showed through: {visible:?}"
            );
        }
    }

    #[test]
    fn switching_parked_workspaces_never_shows_the_desktop_between_them() {
        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(isolation.parked_ids(), [1, 2].into());

        fake.visible_snapshots.clear();
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_a_workspace_stays_in_view(&fake.visible_snapshots);
        assert_eq!(fake.visible_snapshots.last(), Some(&[1, 2].into()));
        assert_eq!(isolation.parked_ids(), [3, 4].into());

        fake.visible_snapshots.clear();
        desks.selected.insert("A".into(), "2".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_a_workspace_stays_in_view(&fake.visible_snapshots);
        assert_eq!(fake.visible_snapshots.last(), Some(&[3, 4].into()));
        assert_eq!(isolation.parked_ids(), [1, 2].into());
    }

    #[test]
    fn switching_workspaces_hides_outgoing_windows_before_revealing_incoming_minimised_windows() {
        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        fake.minimised = Some(BTreeSet::new());
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.minimised, Some([1, 2].into()));

        fake.visible_snapshots.clear();
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_no_overlap(&fake.visible_snapshots);
        assert_eq!(fake.minimised, Some([3, 4].into()));

        fake.visible_snapshots.clear();
        desks.selected.insert("A".into(), "2".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_no_overlap(&fake.visible_snapshots);
        assert_eq!(fake.minimised, Some([1, 2].into()));
    }

    #[test]
    fn parked_native_lookup_matches_native_window_number() {
        let (mut fake, windows, screens, desks) = two_occupied_desks_on_display_a();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert!(isolation.is_parked_native(1));
        assert!(isolation.is_parked_native(2));
        assert!(!isolation.is_parked_native(3));
        assert!(!isolation.is_parked_native(4));
    }

    #[test]
    fn a_window_that_cannot_come_back_leaves_the_current_workspace_in_view() {
        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();

        fake.visible_snapshots.clear();
        fake.reject_undo = Some(2);
        desks.selected.insert("A".into(), "1".into());
        assert!(switch(&mut isolation, &mut fake, &windows, &screens, &desks).is_err());
        assert_a_workspace_stays_in_view(&fake.visible_snapshots);
        assert_eq!(fake.visible_snapshots.last(), Some(&[3, 4].into()));
        assert_eq!(isolation.parked_ids(), [1, 2].into());
    }

    #[test]
    fn a_window_that_cannot_hide_brings_the_current_workspace_back_without_showing_the_desktop() {
        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();

        fake.visible_snapshots.clear();
        fake.clamp = Some(4);
        desks.selected.insert("A".into(), "1".into());
        assert!(switch(&mut isolation, &mut fake, &windows, &screens, &desks).is_err());
        assert_a_workspace_stays_in_view(&fake.visible_snapshots);
        assert_eq!(fake.visible_snapshots.last(), Some(&[3, 4].into()));
        assert_eq!(isolation.parked_ids(), [1, 2].into());
    }

    #[test]
    fn reveals_incoming_and_parks_outgoing_windows_in_two_batches() {
        let (mut fake, windows, screens, mut desks) = two_occupied_desks_on_display_a();
        let dir = tempfile::tempdir().unwrap();
        let mut isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.place_batches, vec![vec![1, 2]]);

        fake.place_batches.clear();
        desks.selected.insert("A".into(), "1".into());
        switch(&mut isolation, &mut fake, &windows, &screens, &desks).unwrap();
        assert_eq!(fake.place_batches, vec![vec![1, 2], vec![3, 4]]);
    }
}
