pub mod actions;
pub mod animation;
mod backend;
pub mod built_in;
pub(crate) mod drag;
pub mod dropzone;
mod float_order;
pub mod gestures;
mod glide;
pub(crate) mod history;
pub(crate) mod isolation;
pub mod main_stack;
pub(crate) mod placement;
pub mod pointer;
pub(crate) mod restart;
pub mod rule_edit;
pub mod rules;
pub mod scrolling;
pub mod snap;
mod split;
mod strip;
pub(crate) mod swipe_clashes;
pub(crate) mod title_latch;
pub mod tree;
pub(crate) mod zone_overlay;
pub mod zones;

/// Starts catching move-key drags where this system can.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
pub(crate) fn start_pointer() {
    #[cfg(target_os = "macos")]
    {
        macos_pointer::start();
        macos_touch::start();
    }
    #[cfg(windows)]
    {
        win32_pointer::start();
        // Stand-in until the Raw Input touchpad reader lands.
        pointer::set_swipes_unavailable(Some(pointer::NO_WINDOWS_SWIPES));
    }
    #[cfg(target_os = "linux")]
    x11_pointer::start();
}

#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "macos")]
mod macos_pointer;
#[cfg(target_os = "macos")]
mod macos_touch;
#[cfg(target_os = "macos")]
pub(crate) mod watch;
#[cfg(any(windows, test))]
pub(crate) mod win32;
#[cfg(windows)]
pub(crate) mod win32_desktop;
#[cfg(windows)]
mod win32_drag;
#[cfg(windows)]
mod win32_glide;
#[cfg(windows)]
mod win32_pointer;
#[cfg(windows)]
pub(crate) mod win32_watch;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod x11;
#[cfg(target_os = "linux")]
pub(crate) mod x11_desktop;
#[cfg(target_os = "linux")]
mod x11_glide;
#[cfg(target_os = "linux")]
mod x11_pointer;
#[cfg(target_os = "linux")]
pub(crate) mod x11_watch;

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::sync::Arc;

use serde::Deserialize;

use crate::runtime::action::AppId;

pub use backend::{Hiding, Support, WindowHandle};
pub use built_in::WindowTraits;
pub use rules::{
    AppRef, AppRule, DialogRules, Manage, NewWindows, PendingExclusionRelease, Placement,
    TilingConfig, WindowKind, WindowRule,
};
use tree::{Container, InnerGaps, Orientation};
pub use tree::{Rect, WindowId};

const TOLERANCE: i32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub work_area: Rect,
    pub primary: bool,
    #[serde(default)]
    pub built_in: bool,
    #[serde(default)]
    pub app_kit_screen_index: Option<usize>,
    /// The display's DPI on Windows, where gaps follow each display's scale.
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub bounds: Option<Rect>,
    #[serde(default)]
    pub former_name: Option<String>,
}

impl Screen {
    fn bounds(&self) -> Rect {
        self.bounds.unwrap_or(self.work_area)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    pub id: WindowId,
    pub bundle_id: Option<smol_str::SmolStr>,
    pub app_ids: Vec<AppId>,
    pub app_name: smol_str::SmolStr,
    pub traits: WindowTraits,
    pub frame: Rect,
}

impl Observed {
    pub fn app(&self) -> AppRef<'_> {
        AppRef {
            bundle_id: self.bundle_id.as_deref(),
            app_ids: &self.app_ids,
            name: &self.app_name,
            traits: &self.traits,
        }
    }
}

#[derive(Clone, Debug)]
struct TrackedApp {
    bundle_id: Option<smol_str::SmolStr>,
    app_ids: Vec<AppId>,
    name: smol_str::SmolStr,
    traits: WindowTraits,
}

impl TrackedApp {
    fn of(window: &Observed) -> Self {
        Self {
            bundle_id: window.bundle_id.clone(),
            app_ids: window.app_ids.clone(),
            name: window.app_name.clone(),
            traits: window.traits.clone(),
        }
    }

    fn owns(&self, window: &Observed) -> bool {
        self.bundle_id == window.bundle_id
            && self.app_ids == window.app_ids
            && self.name == window.app_name
    }

    fn describes(&self, window: &Observed) -> bool {
        self.owns(window) && self.traits == window.traits
    }

    fn app(&self) -> AppRef<'_> {
        AppRef {
            bundle_id: self.bundle_id.as_deref(),
            app_ids: &self.app_ids,
            name: &self.name,
            traits: &self.traits,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub id: WindowId,
    pub frame: Rect,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Membership(Arc<BTreeMap<WindowId, String>>);

impl std::ops::Deref for Membership {
    type Target = BTreeMap<WindowId, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl FromIterator<(WindowId, String)> for Membership {
    fn from_iter<I: IntoIterator<Item = (WindowId, String)>>(iter: I) -> Self {
        Self(Arc::new(iter.into_iter().collect()))
    }
}

impl<const N: usize> From<[(WindowId, String); N]> for Membership {
    fn from(entries: [(WindowId, String); N]) -> Self {
        entries.into_iter().collect()
    }
}

impl Membership {
    pub(crate) fn make_mut(&mut self) -> &mut BTreeMap<WindowId, String> {
        Arc::make_mut(&mut self.0)
    }

    pub(crate) fn insert(&mut self, id: WindowId, name: String) {
        if self.get(&id) != Some(&name) {
            self.make_mut().insert(id, name);
        }
    }

    pub(crate) fn remove(&mut self, id: &WindowId) {
        if self.contains_key(id) {
            self.make_mut().remove(id);
        }
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(&WindowId, &String) -> bool) {
        if !self.iter().all(|(id, name)| keep(id, name)) {
            self.make_mut().retain(|id, name| keep(id, name));
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeskView {
    pub members: Membership,
    pub displays: BTreeMap<String, String>,
    pub selected: BTreeMap<String, String>,
    pub layouts: BTreeMap<String, tree::Mode>,
    pub zone_layouts: BTreeMap<String, String>,
    pub display_layouts: BTreeMap<String, BTreeMap<String, zones::ZoneSettings>>,
}

fn rename_key<T>(records: &mut BTreeMap<String, T>, old: &str, new: &str) {
    if let Some(record) = records.remove(old) {
        records.insert(new.to_owned(), record);
    }
}

fn rename_values<'a>(names: impl IntoIterator<Item = &'a mut String>, old: &str, new: &str) {
    for name in names {
        if name == old {
            new.clone_into(name);
        }
    }
}

impl DeskView {
    fn rename(&mut self, old: &str, new: &str) {
        rename_values(self.members.make_mut().values_mut(), old, new);
        rename_values(self.selected.values_mut(), old, new);
        rename_key(&mut self.displays, old, new);
        rename_key(&mut self.layouts, old, new);
        rename_key(&mut self.zone_layouts, old, new);
        rename_key(&mut self.display_layouts, old, new);
    }

    fn is_desk(&self, key: &str) -> bool {
        self.displays.contains_key(key)
    }

    fn display<'a>(&'a self, key: &'a str) -> &'a str {
        self.displays.get(key).map_or(key, String::as_str)
    }

    fn shown(&self, key: &str) -> bool {
        self.displays
            .get(key)
            .is_none_or(|display| self.selected.get(display).is_some_and(|desk| desk == key))
    }

    fn tree_key<'a>(&'a self, member: Option<&'a str>, here: &'a str) -> &'a str {
        if let Some(desk) = member
            && self
                .displays
                .get(desk)
                .is_some_and(|d| d == here || self.selected.contains_key(here))
        {
            return desk;
        }
        self.selected.get(here).map_or(here, String::as_str)
    }

    fn tree_for(&self, member: Option<&str>, here: &str) -> String {
        self.tree_key(member, here).to_owned()
    }
}

#[derive(Clone, Debug)]
struct Tracked {
    tree: Option<Arc<str>>,
    member: Option<Arc<str>>,
    last: Rect,
    target: Option<Rect>,
    settled: bool,
    retries: u8,
    float_moved: bool,
    learned: bool,
    sent_back: Option<(std::time::Instant, u8)>,
    resting_size: Option<(i32, i32)>,
    waiting: bool,
    smallest: (i32, i32),
    app: Option<Arc<TrackedApp>>,
}

/// Which windows a focus path treats as shown. Each path keeps its own rule:
/// a fast path that leaves stale windows in declines them later.
#[derive(Clone, Copy)]
enum Shown<'a> {
    /// Every window that is not parked.
    Unparked,
    /// Windows that are neither parked nor in the desktop's stale set.
    Fresh(&'a BTreeSet<WindowId>),
}

impl Tracked {
    fn record_size(&mut self, frame: Rect, minimum: Option<&mut (i32, i32)>) {
        if let Some(least) = minimum {
            least.0 = least.0.min(frame.width);
            least.1 = least.1.min(frame.height);
        }
        self.smallest.0 = self.smallest.0.min(frame.width);
        self.smallest.1 = self.smallest.1.min(frame.height);
    }

    /// Forgets where the window was sent, so the next layout places it again.
    fn unsettle(&mut self) {
        self.target = None;
        self.settled = false;
    }

    fn send_to(&mut self, frame: Rect) {
        self.target = Some(frame);
        self.settled = false;
        self.retries = 0;
        self.learned = false;
        self.resting_size = None;
    }

    fn send_back(&mut self) -> bool {
        let (since, times) = self
            .sent_back
            .filter(|(since, _)| since.elapsed() < SEND_BACK_LIFE)
            .unwrap_or_else(|| (std::time::Instant::now(), 0));
        let again = times < SEND_BACKS;
        self.sent_back = Some((since, times.saturating_add(1)));
        self.settled = false;
        self.learned = false;
        self.retries = if again { 1 } else { RETRIES };
        again
    }

    fn resting_place(&self) -> Option<Rect> {
        let target = self.target?;
        let (width, height) = self.resting_size.unwrap_or((target.width, target.height));
        Some(Rect {
            width,
            height,
            ..target
        })
    }

    fn in_place(&self, frame: Rect) -> bool {
        self.fills_target(frame)
            || self
                .resting_place()
                .is_some_and(|place| frame.near(place, TOLERANCE))
    }

    fn fills_target(&self, frame: Rect) -> bool {
        self.target
            .is_some_and(|target| frame.near(target, TOLERANCE))
    }

    fn settle(&mut self, frame: Rect) {
        self.settled = true;
        if self.fills_target(frame) {
            self.resting_size = None;
        }
    }

    fn rest_at(&mut self, frame: Rect) {
        let at_target = self.target.is_some_and(|target| {
            frame.x.abs_diff(target.x) <= TOLERANCE as u32
                && frame.y.abs_diff(target.y) <= TOLERANCE as u32
        });
        if at_target {
            self.resting_size = Some((frame.width, frame.height));
            self.settled = true;
        }
    }

    fn new(frame: Rect) -> Self {
        Self {
            tree: None,
            member: None,
            last: frame,
            target: None,
            settled: false,
            retries: 0,
            float_moved: false,
            learned: false,
            sent_back: None,
            resting_size: None,
            waiting: false,
            smallest: (frame.width, frame.height),
            app: None,
        }
    }
}

const RETRIES: u8 = 2;
const SEND_BACKS: u8 = 4;
const SEND_BACK_LIFE: std::time::Duration = std::time::Duration::from_secs(3);

fn resized(frame: Rect, target: Rect) -> bool {
    (frame.width - target.width).abs() > TOLERANCE
        || (frame.height - target.height).abs() > TOLERANCE
}

const DROP_LIFE: std::time::Duration = std::time::Duration::from_secs(3);

/// How long a window that was just let go waits for its drop to be recorded.
/// The thread that follows the drag notices the release a moment after the
/// system does, and a check in between must not put the window back.
const DROP_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayoutChange {
    pub display: String,
    pub previous: tree::Mode,
    pub layout: tree::Mode,
    pub zone_layout_name: Option<String>,
    pub cycle: Vec<tree::Mode>,
    /// A window a rule sent to a Workspace that isn't showing: the notice
    /// names where it went instead of a layout.
    pub sent: Option<SentWindow>,
    pub step: Option<String>,
    pub refused: Option<String>,
}

/// A new window a rule sent to a hidden Workspace, as the bar's notice names it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SentWindow {
    pub window: WindowId,
    pub app: String,
    pub workspace: String,
}

/// A window's zone, Scrolling column width as a share of the display, and
/// floating frame as shares of its display's work area: what reopen memory
/// gives back to a reopened app's window.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<[f64; 4]>,
}

impl Shape {
    pub(crate) fn is_empty(&self) -> bool {
        self.zone.is_none() && self.column.is_none() && self.frame.is_none()
    }

    fn frame_in(&self, area: Rect) -> Option<Rect> {
        let [x, y, width, height] = self.frame?;
        let scale = |share: f64, length: i32| (share * f64::from(length)).round() as i32;
        Some(Rect {
            x: area.x + scale(x, area.width),
            y: area.y + scale(y, area.height),
            width: scale(width, area.width).max(1),
            height: scale(height, area.height).max(1),
        })
    }
}

/// Reopen memory as the engine sees it: the zone, column width and floating
/// frame a new window gets back from its app's closed window, looked up the
/// first time the engine sees it, before its first layout.
pub(crate) trait Recall: Send + Sync {
    /// The shape reopen memory gives `window`, or `None` when it doesn't send
    /// it: `others` are the windows on screen and `members` the Workspace each
    /// managed window is on.
    fn shape(
        &self,
        window: &Observed,
        others: &[&Observed],
        members: &BTreeMap<WindowId, String>,
        config: &TilingConfig,
    ) -> Option<Shape>;
}

/// The reopen memory the engine looks new windows up in, while it is on.
#[derive(Clone, Default)]
pub(crate) struct Recalling(Option<Arc<dyn Recall>>);

impl std::fmt::Debug for Recalling {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Recalling(on)"
        } else {
            "Recalling(off)"
        })
    }
}

#[derive(Debug, Default)]
pub struct Engine {
    trees: BTreeMap<String, Container>,
    /// The layout each tree's display had when it was last checked, so a move to a display with another layout re-modes the tree.
    tree_layouts: BTreeMap<String, tree::Mode>,
    workspace_modes: BTreeMap<String, tree::Mode>,
    zone_placement_changed: bool,
    layout_change: Option<LayoutChange>,
    active_zones: BTreeMap<String, zones::ZoneLayout>,
    zone_assignments: BTreeMap<String, zones::Assignments>,
    left_zones: BTreeMap<WindowId, zones::LeftZone>,
    windows: BTreeMap<WindowId, Tracked>,
    areas: BTreeMap<String, (String, Rect, InnerGaps)>,
    config: Option<TilingConfig>,
    originals: BTreeMap<WindowId, Rect>,
    floating_frames: BTreeMap<WindowId, Rect>,
    placed: BTreeSet<WindowId>,
    apps: BTreeMap<WindowId, Arc<TrackedApp>>,
    float_overrides: BTreeMap<WindowId, bool>,
    dialogs_only_float: bool,
    /// Windows a zone drag floated, with the tree they left when it was known. A restored float has no origin.
    zone_floats: BTreeMap<WindowId, Option<String>>,
    overlay: String,
    fullscreen: BTreeMap<String, WindowId>,
    filled_before: BTreeMap<WindowId, String>,
    float_slots: BTreeMap<WindowId, FloatSlot>,
    focus: Option<WindowId>,
    focus_display: Option<String>,
    stepped_onto: Option<String>,
    seen: BTreeSet<WindowId>,
    reused: BTreeSet<WindowId>,
    recheck_rules: bool,
    tree_focus: BTreeMap<String, WindowId>,
    /// Each Main and stack tree's main count and size.
    main_areas: BTreeMap<String, main_stack::MainArea>,
    /// How each Main and stack tree was last arranged.
    main_shapes: BTreeMap<String, main_stack::Shape>,
    desks: DeskView,
    reassigned: BTreeMap<WindowId, String>,
    /// Windows whose Workspace a restart restored, so a rule does not send them elsewhere.
    restored: BTreeSet<WindowId>,
    parked: BTreeSet<WindowId>,
    minimums: BTreeMap<WindowId, (i32, i32)>,
    rule_minimums: BTreeMap<WindowId, (i32, i32)>,
    /// The share of the display a rule's `width` gives a window's Scrolling column.
    rule_columns: BTreeMap<WindowId, f64>,
    rule_titles: BTreeMap<WindowId, String>,
    /// Where reopen memory puts each new window it sends: its zone, column
    /// width and floating frame.
    reopen_shapes: BTreeMap<WindowId, Shape>,
    recalling: Recalling,
    held_move: Option<WindowId>,
    held_covered: bool,
    dropped: Option<Drop>,
    button: bool,
    born_held: BTreeSet<WindowId>,
    gliding: BTreeSet<WindowId>,
    /// Windows that fill their whole monitor without a frame, as fullscreen
    /// games, videos and presentations do. They keep their place in the tree
    /// but are never moved or read as a hand resize until they leave. A
    /// window sitting on the tile the engine gave it never counts.
    covering: BTreeSet<WindowId>,
    finished: Vec<(WindowId, Rect)>,
    by_hand: Option<BTreeSet<WindowId>>,
    unshown: BTreeSet<WindowId>,
    alive: BTreeSet<WindowId>,
    minimised: strip::Minimised,
    held: bool,
    /// When a dragged window was let go, until its drop is recorded.
    let_go: Option<std::time::Instant>,
    strips: strip::Strips,
    /// The layout of a tree whose windows all vanished in one check, as
    /// they do when the compositor shows another of its own workspaces. Each
    /// of those workspaces keeps its own, which comes back with its windows.
    /// A Scrolling strip keeps its centred window with it.
    away: BTreeMap<String, Vec<Away>>,
    history: history::History,
}

#[derive(Debug)]
struct Drop {
    id: WindowId,
    point: (i32, i32),
    hit: Option<dropzone::Hit>,
    gesture: placement::Gesture,
    at: std::time::Instant,
}

#[derive(Clone, Debug, PartialEq)]
struct Away {
    tree: Container,
    with_minimised: Container,
    shape: Option<main_stack::Shape>,
    centred: Option<WindowId>,
    layout: tree::Mode,
}

#[derive(Clone, Debug, PartialEq)]
struct FloatSlot {
    tree: String,
    anchor: WindowId,
    after: bool,
    group: strip::Return,
    tiles: Option<tree::Slot>,
    order: Vec<WindowId>,
}

fn intern(names: &mut Vec<Arc<str>>, name: &str) -> Arc<str> {
    if let Some(known) = names.iter().find(|known| ***known == *name) {
        return known.clone();
    }
    let made: Arc<str> = name.into();
    names.push(made.clone());
    made
}

fn enrol(
    desks: &mut DeskView,
    reassigned: &mut BTreeMap<WindowId, String>,
    id: WindowId,
    key: &Arc<str>,
    member: Option<&Arc<str>>,
    dropped: bool,
) -> Option<Arc<str>> {
    if desks.is_desk(key) {
        if member.is_none_or(|m| m != key && (dropped || !desks.is_desk(m))) {
            reassigned.insert(id, key.to_string());
            desks.members.insert(id, key.to_string());
        }
        Some(key.clone())
    } else {
        member.cloned()
    }
}

const SHARED_APPS: usize = 16;

fn note(
    originals: &mut BTreeMap<WindowId, Rect>,
    apps: &mut BTreeMap<WindowId, Arc<TrackedApp>>,
    shared: &mut Vec<Arc<TrackedApp>>,
    window: &Observed,
) -> (Arc<TrackedApp>, bool) {
    originals.entry(window.id).or_insert(window.frame);
    match apps.entry(window.id) {
        Entry::Occupied(mut held) => {
            let mut changed_app = false;
            if !held.get().describes(window) {
                changed_app = !held.get().owns(window);
                held.insert(record(shared, window));
            }
            (held.get().clone(), changed_app)
        }
        Entry::Vacant(free) => (free.insert(record(shared, window)).clone(), false),
    }
}

fn record(shared: &mut Vec<Arc<TrackedApp>>, window: &Observed) -> Arc<TrackedApp> {
    if let Some(known) = shared.iter().find(|app| app.describes(window)) {
        return known.clone();
    }
    let app = Arc::new(TrackedApp::of(window));
    if shared.len() < SHARED_APPS {
        shared.push(app.clone());
    }
    app
}

/// The smallest size a rule's `minWidth` and `minHeight` give a new window.
fn rule_minimum(config: &TilingConfig, app: AppRef<'_>) -> Option<(i32, i32)> {
    let placement = config.placement_for(app, &[]);
    let side =
        |value: Option<u32>| value.map_or(0, |value| i32::try_from(value).unwrap_or(i32::MAX));
    let least = (side(placement.min_width), side(placement.min_height));
    (least != (0, 0)).then_some(least)
}

/// The frame a rule's `width` and `height` give a new floating window:
/// centred on the display it opens on.
fn rule_floating_frame(
    config: &TilingConfig,
    app: AppRef<'_>,
    screens: &[Screen],
    display: &str,
) -> Option<Rect> {
    if !config
        .rules
        .iter()
        .any(|rule| rule.width.is_some() || rule.height.is_some())
    {
        return None;
    }
    let screen = screens.iter().find(|screen| screen.id == display)?;
    config
        .placement_for(app, &[])
        .floating_frame(config.tiling_area(&screen.id, &screen.name, screen.work_area))
}

fn keep_fixed_size(window: &Observed, sized: Rect) -> Rect {
    if !window.traits.never_tiles() {
        return sized;
    }
    let (width, height) = (window.frame.width, window.frame.height);
    Rect {
        x: sized.x + (sized.width - width) / 2,
        y: sized.y + (sized.height - height) / 2,
        width,
        height,
    }
}

/// The larger of the size a window refused to go below and its rule's
/// minimum. Zones pass no rule minimums.
fn least_size(
    learned: &BTreeMap<WindowId, (i32, i32)>,
    rules: Option<&BTreeMap<WindowId, (i32, i32)>>,
    window: WindowId,
) -> (i32, i32) {
    let (width, height) = learned.get(&window).copied().unwrap_or_default();
    let (rule_width, rule_height) = rules
        .and_then(|rules| rules.get(&window).copied())
        .unwrap_or_default();
    (width.max(rule_width), height.max(rule_height))
}

fn take_dropped(dropped: &mut Option<Drop>, id: WindowId) -> Option<Drop> {
    let drop = dropped.take_if(|drop| drop.id == id)?;
    drop.is_fresh().then_some(drop)
}

impl Drop {
    fn is_fresh(&self) -> bool {
        self.at.elapsed() < DROP_LIFE
    }
}

impl Engine {
    fn shows(&self, id: WindowId) -> bool {
        !self.parked.contains(&id)
            && self
                .desks
                .members
                .get(&id)
                .is_none_or(|desk| self.desks.shown(desk))
    }

    fn is_excluded(&self, window: &Observed, config: &TilingConfig) -> bool {
        config.excludes_beside_overlay(window.app(), &self.overlay)
    }

    fn is_overlay(&self, window: &Observed, config: &TilingConfig) -> bool {
        !self.is_excluded(window, config) && rules::names_overlay(&self.overlay, window.app())
    }

    fn is_floating(&self, window: &Observed, config: &TilingConfig) -> bool {
        !self.is_excluded(window, config)
            && (self.is_overlay(window, config)
                || self.only_floats(window)
                || self
                    .float_overrides
                    .get(&window.id)
                    .copied()
                    .unwrap_or_else(|| config.floats_app(window.app())))
    }

    fn on(desktop: &dyn Desktop) -> Self {
        Self {
            dialogs_only_float: desktop.dialogs_only_float(),
            ..Self::default()
        }
    }

    fn only_floats(&self, window: &Observed) -> bool {
        (self.dialogs_only_float && window.traits.dialog) || window.traits.never_tiles()
    }

    fn is_new(&self, window: &Observed, config: &TilingConfig) -> bool {
        !self.seen.contains(&window.id)
            && !self.desks.members.contains_key(&window.id)
            && !self.parked.contains(&window.id)
            && !self.is_overlay(window, config)
            && !self.is_excluded(window, config)
    }

    fn remember(&mut self, window: &Observed) {
        self.seen.insert(window.id);
        self.note(window);
    }

    fn note(&mut self, window: &Observed) {
        let (app, changed_app) = note(&mut self.originals, &mut self.apps, &mut Vec::new(), window);
        if let Some(tracked) = self.windows.get_mut(&window.id) {
            let same = tracked
                .app
                .as_ref()
                .is_some_and(|known| known.describes(window));
            self.recheck_rules |= !same;
            tracked.app = Some(app);
        } else if changed_app {
            self.start_over(window, app);
            self.reused.insert(window.id);
        }
    }

    fn start_over(&mut self, window: &Observed, app: Arc<TrackedApp>) {
        self.forget_saved(window.id);
        self.originals.insert(window.id, window.frame);
        self.apps.insert(window.id, app);
    }

    /// The floating frame reopen memory gives a new window, on the display it lands on.
    fn reopen_frame(&self, id: WindowId, screens: &[Screen], display: &str) -> Option<Rect> {
        let shape = self.reopen_shapes.get(&id)?;
        let screen = screens.iter().find(|screen| screen.id == display)?;
        shape.frame_in(screen.work_area)
    }

    /// A window's zone, Scrolling column width and floating frame.
    fn shape_of(&self, id: WindowId, screens: &[Screen]) -> Shape {
        let key = self
            .windows
            .get(&id)
            .and_then(|tracked| tracked.tree.clone());
        let zone = key.as_ref().and_then(|key| {
            self.zone_assignments
                .get(&**key)
                .and_then(|assigned| assigned.get(&id).cloned())
        });
        let column = key
            .as_ref()
            .filter(|key| {
                self.trees
                    .get(&***key)
                    .is_some_and(|tree| tree.mode == tree::Mode::Scrolling)
                    && self.tree_focus.get(&***key) == Some(&id)
            })
            .and_then(|key| self.strips.peeks.get(&**key))
            .map(|peek| (1.0 - (peek.left + peek.right) / 100.0).clamp(0.1, 1.0))
            .or_else(|| self.rule_columns.get(&id).copied());
        let frame = key
            .is_none()
            .then(|| self.floating_frames.get(&id))
            .flatten()
            .and_then(|frame| {
                let area = screen_for(screens, *frame).work_area;
                (area.width > 0 && area.height > 0).then(|| {
                    let share = |offset: i32, length: i32| f64::from(offset) / f64::from(length);
                    [
                        share(frame.x - area.x, area.width),
                        share(frame.y - area.y, area.height),
                        share(frame.width, area.width),
                        share(frame.height, area.height),
                    ]
                })
            });
        Shape {
            zone,
            column,
            frame,
        }
    }

    fn forget_saved(&mut self, id: WindowId) {
        self.originals.remove(&id);
        self.apps.remove(&id);
        self.floating_frames.remove(&id);
        self.placed.remove(&id);
        self.float_overrides.remove(&id);
        self.zone_floats.remove(&id);
        self.fullscreen.retain(|_, window| *window != id);
        self.filled_before.remove(&id);
        self.minimums.remove(&id);
        self.rule_minimums.remove(&id);
        self.rule_columns.remove(&id);
        self.rule_titles.remove(&id);
        self.reopen_shapes.remove(&id);
        self.float_slots.remove(&id);
        self.left_zones.remove(&id);
        self.minimised.slots.remove(&id);
    }

    fn forget_places(&mut self, screens: &[Screen], id: WindowId) {
        self.filled_before.remove(&id);
        let mut away = std::mem::take(&mut self.away);
        for (key, layouts) in &mut away {
            let orientation = self.orientation(screens, key);
            for layout in layouts {
                layout.tree.remove(id, orientation);
                layout.with_minimised.remove(id, orientation);
            }
        }
        self.away = away;
        let mut minimised = std::mem::take(&mut self.minimised);
        for (key, tree) in minimised.layouts_mut() {
            tree.remove(id, self.orientation(screens, key));
        }
        self.minimised = minimised;
    }

    fn release_window(&mut self, screens: &[Screen], id: WindowId) -> Option<Arc<str>> {
        self.forget_saved(id);
        self.reassigned.remove(&id);
        self.restored.remove(&id);
        self.desks.members.remove(&id);
        if let Some(Tracked {
            tree: Some(key), ..
        }) = self.windows.remove(&id)
        {
            self.leave_strip(id, &key);
            self.leave(screens, id, &key);
            return Some(key);
        }
        None
    }

    fn rename_desk(&mut self, old: &str, new: &str) {
        rename_key(&mut self.workspace_modes, old, new);
        rename_key(&mut self.trees, old, new);
        rename_key(&mut self.areas, old, new);
        rename_key(&mut self.main_areas, old, new);
        rename_key(&mut self.main_shapes, old, new);
        rename_key(&mut self.zone_assignments, old, new);
        rename_key(&mut self.tree_focus, old, new);
        rename_key(&mut self.tree_layouts, old, new);
        rename_key(&mut self.active_zones, old, new);
        rename_key(&mut self.fullscreen, old, new);
        rename_key(&mut self.away, old, new);
        self.history.rename(old, new);
        rename_values(self.zone_floats.values_mut().flatten(), old, new);
        rename_values(
            self.left_zones.values_mut().map(|left| &mut left.tree),
            old,
            new,
        );
        rename_values(self.reassigned.values_mut(), old, new);
        rename_values(self.filled_before.values_mut(), old, new);
        rename_values(
            self.float_slots.values_mut().map(|slot| &mut slot.tree),
            old,
            new,
        );
        if let Some(Drop {
            gesture: placement::Gesture::Place(target),
            ..
        }) = &mut self.dropped
        {
            rename_values([&mut target.workspace], old, new);
        }
        self.desks.rename(old, new);
        self.minimised.rename(old, new);
        self.strips.rename(old, new);
        let renamed: Arc<str> = new.into();
        for tracked in self.windows.values_mut() {
            for field in [&mut tracked.tree, &mut tracked.member] {
                if field.as_deref() == Some(old) {
                    *field = Some(renamed.clone());
                }
            }
        }
    }

    fn orientation(&self, screens: &[Screen], key: &str) -> Orientation {
        let display = self.desks.display(key);
        screens
            .iter()
            .find(|s| s.id == display)
            .map_or(Orientation::Horizontal, |s| {
                Orientation::automatic(s.work_area)
            })
    }

    fn layout_for(&self, screens: &[Screen], config: &TilingConfig, key: &str) -> tree::Mode {
        let display = self.desks.display(key);
        self.desks
            .display_layouts
            .get(key)
            .and_then(|levels| levels.get(display))
            .and_then(|level| level.layout)
            .or_else(|| self.desks.layouts.get(key).copied())
            .unwrap_or_else(|| {
                screens
                    .iter()
                    .find(|s| s.id == display)
                    .map_or(config.layout, |s| config.layout_for(&s.id, &s.name))
            })
    }

    fn lay_out_afresh(
        &mut self,
        screens: &[Screen],
        previous: &TilingConfig,
        config: &TilingConfig,
    ) {
        let kept: BTreeSet<String> = self
            .trees
            .keys()
            .chain(self.away.keys())
            .filter(|key| {
                if self.workspace_modes.contains_key(*key) {
                    return true;
                }
                let display = self.desks.display(key);
                let name = screens
                    .iter()
                    .find(|screen| screen.id == display)
                    .map_or("", |screen| screen.name.as_str());
                let before = self.layout_for(screens, previous, key);
                before == self.layout_for(screens, config, key)
                    && (self.has_own_layout(key)
                        || previous.own_layout(display, name) == config.own_layout(display, name))
            })
            .cloned()
            .collect();
        self.leave_strips(|key| !kept.contains(key));
        self.trees.retain(|key, _| kept.contains(key));
        self.away.retain(|key, _| kept.contains(key));
        self.tree_layouts.retain(|key, _| kept.contains(key));
        self.areas.retain(|key, _| kept.contains(key));
        for tracked in self.windows.values_mut() {
            if tracked
                .tree
                .as_deref()
                .is_some_and(|key| kept.contains(key))
            {
                continue;
            }
            tracked.tree = None;
            tracked.member = None;
            tracked.target = None;
            tracked.float_moved = false;
        }
    }

    fn has_own_layout(&self, key: &str) -> bool {
        let display = self.desks.display(key);
        self.desks.layouts.contains_key(key)
            || self
                .desks
                .display_layouts
                .get(key)
                .and_then(|levels| levels.get(display))
                .is_some_and(|level| level.layout.is_some())
    }

    fn current_mode(&self, screens: &[Screen], config: &TilingConfig, key: &str) -> tree::Mode {
        self.trees
            .get(key)
            .map(|tree| tree.mode)
            .or_else(|| self.workspace_modes.get(key).copied())
            .unwrap_or_else(|| self.layout_for(screens, config, key))
    }

    /// Whether any setting or chosen layout is Float, so windows skip the
    /// per-window layout check when none is.
    #[inline(never)]
    fn float_layout_in_use(&self, config: &TilingConfig) -> bool {
        let float = tree::Mode::Float;
        config.layout == float
            || config
                .displays
                .iter()
                .any(|rule| rule.layout == Some(float))
            || self.workspace_modes.values().any(|mode| *mode == float)
            || self.desks.layouts.values().any(|mode| *mode == float)
            || self
                .desks
                .display_layouts
                .values()
                .flat_map(BTreeMap::values)
                .any(|level| level.layout == Some(float))
    }

    /// Whether a window of Workspace `member` on `display` is left where it
    /// is, because its Workspace or display uses the Float layout.
    fn floats_by_layout(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        member: Option<&str>,
        display: &str,
    ) -> bool {
        self.current_mode(screens, config, self.desks.tree_key(member, display))
            == tree::Mode::Float
    }

    /// Whether window `id` floats by layout where it is and on the display
    /// a new window opens on. This and `float_layout_in_use` stay out of
    /// `step`: inlined there, they made settled ticks up to 69% slower on
    /// AMD EPYC 9V74 (Zen 4) even with no Float layout, though the code never
    /// ran (#473).
    #[cold]
    #[inline(never)]
    fn floats_here_and_opening(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        id: WindowId,
        here: &str,
        opening_display: Option<&Screen>,
    ) -> (bool, bool) {
        let member = self.desks.members.get(&id).map(String::as_str);
        (
            self.floats_by_layout(screens, config, member, here),
            opening_display
                .is_some_and(|screen| self.floats_by_layout(screens, config, member, &screen.id)),
        )
    }

    fn record_layout_change(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        previous: tree::Mode,
    ) {
        let layout = self.current_mode(screens, config, key);
        if layout != previous {
            self.layout_change = Some(LayoutChange {
                display: self.desks.display(key).to_owned(),
                previous,
                layout,
                zone_layout_name: (layout == tree::Mode::Zones)
                    .then(|| self.zone_layout_for(screens, config, key).name),
                cycle: config.cycle_layouts.clone(),
                sent: None,
                step: None,
                refused: None,
            });
        }
    }

    fn set_mode(&mut self, key: &str, mode: tree::Mode) {
        if mode != tree::Mode::Zones {
            self.release_zone_floats(key);
        }
        if let Some(layouts) = self.away.get_mut(key) {
            layouts.retain(|layout| layout.tree.mode == mode);
        }
        self.workspace_modes.insert(key.into(), mode);
        self.update_tree_mode(key, mode);
    }

    fn release_zone_floats_left_behind(&mut self, screens: &[Screen], config: &TilingConfig) {
        if self.zone_floats.is_empty() {
            return;
        }
        let origins: BTreeSet<String> = self
            .zone_floats
            .iter()
            .filter_map(|(id, origin)| {
                self.windows
                    .get(id)
                    .and_then(|tracked| tracked.member.as_deref().map(str::to_owned))
                    .or_else(|| self.desks.members.get(id).cloned())
                    .or_else(|| origin.clone())
            })
            .collect();
        for key in origins {
            if self.current_mode(screens, config, &key) != tree::Mode::Zones {
                self.release_zone_floats(&key);
            }
        }
    }

    fn release_zone_floats(&mut self, key: &str) {
        let released: Vec<WindowId> = self
            .zone_floats
            .iter()
            .filter(|(id, origin)| {
                self.windows
                    .get(id)
                    .and_then(|tracked| tracked.member.as_deref())
                    .or_else(|| self.desks.members.get(id).map(String::as_str))
                    .or(origin.as_deref())
                    == Some(key)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in released {
            self.zone_floats.remove(&id);
            self.float_overrides.remove(&id);
            self.floating_frames.remove(&id);
            self.recheck_rules = true;
        }
    }

    fn update_tree_mode(&mut self, key: &str, mode: tree::Mode) {
        if mode == tree::Mode::Float
            && let Some(windows) = self.trees.get(key).map(Container::windows)
        {
            for id in windows {
                self.leave_strip(id, key);
            }
        }
        if let Some(tree) = self
            .trees
            .get_mut(key)
            .filter(|tree| tree.mode != mode && tree.mode.arranges_groups())
        {
            let shape = self
                .main_shapes
                .remove(key)
                .filter(|_| tree.mode == tree::Mode::MainAndStack);
            let windows = main_stack::order(tree, shape.as_ref());
            tree.arrange_again(&windows);
        }
        self.regroup_strip(key, mode);
        if let Some(tree) = self.trees.get_mut(key) {
            if tree.mode == tree::Mode::Zones
                && mode != tree::Mode::Zones
                && let (Some(layout), Some(assignments)) =
                    (self.active_zones.get(key), self.zone_assignments.get(key))
            {
                let positions: BTreeMap<_, _> = layout
                    .zones
                    .iter()
                    .map(|zone| (zone.id.as_str(), (zone.x, zone.y)))
                    .collect();
                tree.reorder_windows(|id| positions.get(assignments.get(&id)?.as_str()).copied());
            }
            if mode == tree::Mode::Split && tree.mode != tree::Mode::Split {
                // The next layout arranges the windows as a spiral.
                tree.orientation = None;
            }
            if mode == tree::Mode::MainAndStack && tree.mode != tree::Mode::MainAndStack {
                let windows = tree.windows();
                tree.arrange_again(&windows);
                self.main_shapes.remove(key);
            }
            tree.mode = mode;
        }
        self.areas.remove(key);
    }

    /// The display's layout and the layout a tree joined at `key` takes.
    fn join_modes(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
    ) -> (tree::Mode, tree::Mode) {
        let base = self.layout_for(screens, config, key);
        (base, self.workspace_modes.get(key).copied().unwrap_or(base))
    }

    /// Records the display layout a tree was last checked against, without
    /// allocating a key that is already there.
    fn mark_tree_layout(&mut self, key: &str, base: tree::Mode) {
        match self.tree_layouts.get_mut(key) {
            Some(layout) => *layout = base,
            None => {
                self.tree_layouts.insert(key.into(), base);
            }
        }
    }

    fn split_space(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        tree: &Container,
    ) -> Option<(Rect, tree::InnerGaps)> {
        if let Some(&(_, area, gap)) = self.areas.get(key) {
            return Some((area, gap));
        }
        tree.orientation?;
        let display = self.desks.display(key);
        let screen = screens.iter().find(|screen| screen.id == display)?;
        Some((
            config.tiling_area(&screen.id, &screen.name, screen.work_area),
            config.inner_for(&screen.id, &screen.name),
        ))
    }

    /// Adds windows to the tree at `key`: beside the centre of a Scrolling
    /// strip, at the end of another tree, or in a new tree. A batch regroups
    /// a new Scrolling tree; a single join leaves it as one column.
    fn join_tree(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        ids: &[WindowId],
        mode: tree::Mode,
        batch: bool,
    ) {
        if self.join_strip(key, ids) {
            return;
        }
        let minimum = ids
            .iter()
            .chain(self.tree_focus.get(key))
            .map(|&id| least_size(&self.minimums, Some(&self.rule_minimums), id))
            .fold((0, 0), |(w, h), (a, b)| (w.max(a), h.max(b)));
        let space = self
            .trees
            .get(key)
            .filter(|tree| tree.mode == tree::Mode::Split)
            .and_then(|tree| self.split_space(screens, config, key, tree));
        if let Some(tree) = self.trees.get_mut(key) {
            if tree.mode == tree::Mode::MainAndStack {
                let mut order = main_stack::order(tree, self.main_shapes.get(key));
                let count = self.main_areas.get(key).copied().unwrap_or_default().count;
                main_stack::join(&mut order, ids, count, config.main_and_stack.new_window);
                *tree = Container {
                    mode: tree::Mode::MainAndStack,
                    ..Container::default()
                };
                tree.insert_all(&order);
                return;
            }
            if let Some((area, gap)) = space {
                let mut focus = self.tree_focus.get(key).copied();
                for &id in ids {
                    split::insert(
                        tree,
                        id,
                        &split::Opening {
                            area,
                            gap,
                            padding: config.accordion_padding,
                            focus,
                            minimum,
                        },
                    );
                    focus = Some(id);
                }
                return;
            }
            tree.insert_all(ids);
            if tree.mode == tree::Mode::Split {
                // Without a laid-out area yet, the next layout arranges the
                // whole tree as a spiral again.
                tree.orientation = None;
            }
            return;
        }
        self.tree_layouts.entry(key.to_owned()).or_insert(mode);
        let mut tree = Container {
            mode,
            ..Container::default()
        };
        tree.insert_all(ids);
        if batch && mode == tree::Mode::Scrolling {
            scrolling::regroup(&mut tree, config.scrolling.zones);
        }
        self.trees.insert(key.to_owned(), tree);
    }

    fn join_window(&mut self, screens: &[Screen], config: &TilingConfig, key: &str, id: WindowId) {
        let (base, mode) = self.join_modes(screens, config, key);
        self.join_tree(screens, config, key, &[id], mode, false);
        self.mark_tree_layout(key, base);
    }

    fn flush_joins(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        joins: &mut Vec<(Arc<str>, Vec<WindowId>)>,
        dirty: &mut BTreeSet<Arc<str>>,
        finish: bool,
    ) {
        if joins.is_empty() {
            return;
        }
        // Windows returning to a tree that left all at once wait for the end
        // of the step, so they come back together in their old places.
        let (now, waiting): (Vec<_>, Vec<_>) = std::mem::take(joins)
            .into_iter()
            .partition(|(key, _)| finish || !self.away.contains_key(&**key));
        *joins = waiting;
        for (key, ids) in now {
            let (base, mode) = self.join_modes(screens, config, &key);
            let others = self.restore_away(&key, ids, mode);
            if !others.is_empty() {
                self.join_tree(screens, config, &key, &others, mode, true);
            }
            self.mark_tree_layout(&key, base);
            dirty.insert(key);
        }
    }

    /// Puts windows returning to a tree that all left at once back in the
    /// places they had, and keeps the places of those still to come. Returns
    /// the windows that had none.
    fn restore_away(
        &mut self,
        key: &str,
        mut ids: Vec<WindowId>,
        mode: tree::Mode,
    ) -> Vec<WindowId> {
        let Some(layouts) = self.away.get_mut(key) else {
            return ids;
        };
        let Some(index) = layouts
            .iter()
            .position(|layout| ids.iter().any(|id| layout.tree.holds(*id)))
        else {
            return ids;
        };
        let saved = layouts.remove(index);
        if saved.tree.mode != mode && saved.layout != mode {
            return ids;
        }
        let held = saved.tree.windows();
        self.minimised.slots.extend(
            held.iter()
                .filter(|id| self.alive.contains(id))
                .map(|&id| (id, key.to_owned())),
        );
        self.minimised
            .before
            .insert(key.to_owned(), saved.with_minimised);
        self.minimised.stacked.remove(key);
        if self
            .trees
            .get(key)
            .is_some_and(|tree| !tree.children.is_empty())
        {
            ids.retain(|&id| {
                let slot = self.minimised_slot(key, id);
                let shape = self.main_shapes.get(key);
                !slot.is_some_and(|slot| {
                    self.trees
                        .get_mut(key)
                        .is_some_and(|tree| slot.put_back(tree, id, shape))
                })
            });
            return ids;
        }
        let tree = self.only(key, &saved.tree, &ids);
        if let Some(centred) = saved.centred.filter(|id| ids.contains(id)) {
            self.tree_focus.insert(key.to_owned(), centred);
        }
        if let Some(shape) = saved.shape {
            self.main_shapes.insert(key.to_owned(), shape);
        }
        self.trees.insert(key.to_owned(), tree);
        ids.retain(|id| {
            self.minimised.slots.remove(id);
            !held.contains(id)
        });
        ids
    }

    fn save_emptied(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        closed: &[WindowId],
    ) -> BTreeSet<String> {
        let mut saved = Vec::new();
        for (key, tree) in &self.trees {
            let ids = tree.windows();
            if !ids.iter().all(|id| closed.binary_search(id).is_ok()) {
                continue;
            }
            let mut with_minimised = tree.clone();
            if tree.mode == tree::Mode::MainAndStack {
                with_minimised.arrange_again(&self.in_order(key, tree));
            }
            self.keep_minimised(key, &mut with_minimised);
            if with_minimised.window_count() < 2 {
                continue;
            }
            let centred = (tree.mode == tree::Mode::Scrolling)
                .then(|| self.tree_focus.get(key).copied())
                .flatten();
            let layout = Away {
                tree: tree.clone(),
                with_minimised,
                shape: self.main_shapes.get(key).cloned(),
                centred,
                layout: self.join_modes(screens, config, key).1,
            };
            saved.push((key.clone(), ids, layout));
        }
        let mut emptied = BTreeSet::new();
        for (key, ids, layout) in saved {
            let layouts = self.away.entry(key.clone()).or_default();
            layouts.retain(|old| !ids.iter().any(|id| old.tree.holds(*id)));
            layouts.push(layout);
            emptied.insert(key);
        }
        emptied
    }

    fn zone_layout_for(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
    ) -> zones::ZoneLayout {
        let display = self.desks.display(key);
        let id = self
            .desks
            .display_layouts
            .get(key)
            .and_then(|levels| levels.get(display))
            .and_then(|level| level.zone_layout.as_deref())
            .or_else(|| self.desks.zone_layouts.get(key).map(String::as_str))
            .or_else(|| {
                screens
                    .iter()
                    .find(|s| s.id == display)
                    .and_then(|s| config.zone_layout_id(&s.id, &s.name))
            })
            .or(config.zone_layout.as_deref());
        id.and_then(|id| config.zones_by_id(id))
            .unwrap_or_else(|| zones::preset("halves").expect("Halves is a built-in layout"))
    }

    /// Gives each tree its display's layout when the display it resolves to now has another layout than before,
    /// such as after a Workspace moves to another display or its display is unplugged. Returns the trees it changed.
    fn relayout(&mut self, screens: &[Screen], config: &TilingConfig) -> Vec<String> {
        let mut stale = Vec::new();
        for (key, tree) in &self.trees {
            let mode = self.layout_for(screens, config, key);
            let before = self.tree_layouts.get(key).copied();
            if before != Some(mode) {
                stale.push((key.clone(), mode, before.unwrap_or(tree.mode) != mode));
            }
        }
        let mut changed = Vec::new();
        for (key, mode, differs) in stale {
            self.tree_layouts.insert(key.clone(), mode);
            if differs {
                self.update_tree_mode(
                    &key,
                    self.workspace_modes.get(&key).copied().unwrap_or(mode),
                );
                changed.push(key);
            }
        }
        changed
    }

    fn leave(&mut self, screens: &[Screen], id: WindowId, key: &str) {
        self.leave_zone(id, key);
        if self.fullscreen.get(key) == Some(&id) {
            self.fullscreen.remove(key);
        }
        let orientation = self.areas.get(key).map_or_else(
            || self.orientation(screens, key),
            |(_, area, _)| Orientation::automatic(*area),
        );
        self.pass_centre_on(id, key);
        if let Some(tree) = self.trees.get_mut(key) {
            tree.remove(id, orientation);
        }
    }

    fn enrol(
        &mut self,
        id: WindowId,
        key: &Arc<str>,
        member: Option<&Arc<str>>,
        dropped: bool,
    ) -> Option<Arc<str>> {
        enrol(
            &mut self.desks,
            &mut self.reassigned,
            id,
            key,
            member,
            dropped,
        )
    }

    fn waits_to_show(&self, id: WindowId) -> bool {
        self.unshown.contains(&id) && !self.windows.contains_key(&id) && !self.parked.contains(&id)
    }

    fn refresh_tiles(
        &mut self,
        ordered: &[&Observed],
        dirty: &mut BTreeSet<Arc<str>>,
        config_same: bool,
        sets_minimums: bool,
    ) -> bool {
        if !config_same
            || self.windows.len() != ordered.len()
            || !self.overlay.is_empty()
            || !self.float_overrides.is_empty()
            || !self.reused.is_empty()
            || !self.born_held.is_empty()
            || self.dropped.is_some()
            || !self.covering.is_empty()
            || !self.gliding.is_empty()
            || !self.minimums.is_empty()
            || !self
                .windows
                .iter()
                .zip(ordered)
                .all(|((&id, tracked), window)| {
                    id == window.id
                        && tracked.tree.is_some()
                        && (tracked.target.is_none() || tracked.in_place(window.frame))
                        && tracked
                            .app
                            .as_ref()
                            .is_some_and(|app| app.describes(window))
                        && (!sets_minimums
                            || self
                                .rule_titles
                                .get(&id)
                                .is_some_and(|title| *title == window.traits.title))
                })
        {
            return false;
        }
        for (tracked, window) in self.windows.values_mut().zip(ordered) {
            tracked.last = window.frame;
            tracked.record_size(window.frame, None);
            if (tracked.target.is_none() || self.strips.trials.remove(&window.id))
                && let Some(key) = &tracked.tree
                && !dirty.contains(key)
            {
                dirty.insert(key.clone());
            }
            if tracked.target.is_some() {
                tracked.settle(window.frame);
            } else {
                tracked.settled = false;
            }
        }
        true
    }

    fn try_settled_step(
        &mut self,
        screens: &[Screen],
        observed: &[Observed],
        config: &TilingConfig,
        config_same: bool,
        released: bool,
        awaiting_drop: bool,
    ) -> bool {
        if !config_same
            || self.recheck_rules
            || self.button
            || released
            || awaiting_drop
            || self.windows.len() != observed.len()
            || self.windows.is_empty()
            || !self.overlay.is_empty()
            || !self.float_overrides.is_empty()
            || !self.reused.is_empty()
            || !self.born_held.is_empty()
            || self.dropped.is_some()
            || self.held_move.is_some()
            || !self.covering.is_empty()
            || !self.gliding.is_empty()
            || !self.finished.is_empty()
            || !self.parked.is_empty()
            || !self.minimums.is_empty()
            || !self.strips.left.is_empty()
            || !self.strips.trials.is_empty()
            || !self.zone_floats.is_empty()
            || self.float_layout_in_use(config)
        {
            return false;
        }
        let sets_minimums = config.rules.iter().any(|rule| {
            rule.min_width.is_some() || rule.min_height.is_some() || rule.width.is_some()
        });
        if !sets_minimums && !self.rule_titles.is_empty() {
            return false;
        }
        if !self.strip_displays_match(screens) {
            return false;
        }
        for (key, tree) in &self.trees {
            if tree.children.is_empty() {
                return false;
            }
            if !self.desks.is_desk(key)
                && (!screens.iter().any(|s| &s.id == key) || self.desks.selected.contains_key(key))
            {
                return false;
            }
            let mode = self.layout_for(screens, config, key);
            if self.tree_layouts.get(key).copied() != Some(mode) {
                return false;
            }
            let display = self.desks.display(key);
            match screens
                .iter()
                .find(|s| s.id == display)
                .filter(|_| self.desks.shown(key))
            {
                Some(screen) => {
                    if tree.mode == tree::Mode::Zones {
                        let layout = self.zone_layout_for(screens, config, key);
                        if self.active_zones.get(key) != Some(&layout) {
                            return false;
                        }
                    } else if self.active_zones.contains_key(key) {
                        return false;
                    }
                    let spacing = self
                        .active_zones
                        .get(key)
                        .and_then(|layout| layout.spacing.as_ref());
                    let area =
                        config.spaced_area(&screen.id, &screen.name, screen.work_area, spacing);
                    let inner = config.spaced_inner(&screen.id, &screen.name, spacing);
                    if !self.areas.get(key).is_some_and(|(shown, at, gaps)| {
                        shown == display && *at == area && *gaps == inner
                    }) {
                        return false;
                    }
                }
                None => {
                    if self.areas.contains_key(key) {
                        return false;
                    }
                }
            }
        }
        let focus_update = if let Some(focus) = self.focus
            && let Some(key) = self.windows.get(&focus).and_then(|t| t.tree.as_deref())
        {
            if self.tree_focus.get(key).copied() != Some(focus) {
                if self.trees.get(key).is_some_and(Container::follows_focus) {
                    return false;
                }
                Some((key.to_owned(), focus))
            } else {
                None
            }
        } else {
            None
        };
        if !self.workspace_modes.is_empty()
            && self.workspace_modes.keys().any(|key| {
                !self.desks.is_desk(key) && !screens.iter().any(|screen| screen.id == *key)
            })
        {
            return false;
        }
        if !self.fullscreen.is_empty()
            && self.fullscreen.keys().any(|key| {
                !self.desks.is_desk(key)
                    && (!screens.iter().any(|screen| screen.id == *key)
                        || self.desks.selected.contains_key(key))
            })
        {
            return false;
        }
        let mut members = self.desks.members.iter().peekable();
        for ((&id, tracked), window) in self.windows.iter().zip(observed) {
            if id != window.id
                || tracked.tree.is_none()
                || !tracked.in_place(window.frame)
                || !tracked
                    .app
                    .as_ref()
                    .is_some_and(|app| app.describes(window))
                || (sets_minimums
                    && self
                        .rule_titles
                        .get(&id)
                        .is_none_or(|title| *title != window.traits.title))
            {
                return false;
            }
            while members.next_if(|(member, _)| **member < id).is_some() {}
            let member = members
                .peek()
                .filter(|(member, _)| **member == id)
                .map(|(_, desk)| desk.as_str());
            if member != tracked.member.as_deref() {
                return false;
            }
        }
        if !self.minimised.slots.is_empty() {
            self.forget_gone();
        }
        self.strips.start_step();
        if let Some((key, focus)) = focus_update {
            self.tree_focus.insert(key, focus);
        }
        for (tracked, window) in self.windows.values_mut().zip(observed) {
            tracked.last = window.frame;
            tracked.record_size(window.frame, None);
            tracked.settle(window.frame);
        }
        if let Some(focus_id) = self.focus
            && let Some(window) = observed.iter().find(|window| window.id == focus_id)
        {
            let display = &screen_for(screens, window.frame).id;
            if self.focus_display.as_ref() != Some(display) {
                self.focus_display = Some(display.clone());
            }
        }
        true
    }

    pub fn step(
        &mut self,
        screens: &[Screen],
        observed: &[Observed],
        config: &TilingConfig,
    ) -> Vec<Move> {
        let moves = self.step_windows(screens, observed, config);
        self.end_drop(screens);
        self.record_hand_resizes(screens);
        moves
    }

    fn step_windows(
        &mut self,
        screens: &[Screen],
        observed: &[Observed],
        config: &TilingConfig,
    ) -> Vec<Move> {
        let released = std::mem::replace(&mut self.held, self.button) && !self.button;
        self.let_go = self
            .held_move
            .filter(|_| !self.button)
            .and(self.let_go.or_else(|| Some(std::time::Instant::now())));
        let awaiting_drop = self.awaiting_drop();
        // A frame the tiler placed is its own tile, even when it fills the
        // monitor, so only a window that left its tile counts as covering.
        self.covering.retain(|id| {
            let target = self.windows.get(id).and_then(|tracked| tracked.target);
            !observed.iter().any(|window| {
                window.id == *id
                    && target.is_some_and(|target| window.frame.near(target, TOLERANCE))
            })
        });
        if let Some(drop) = &self.dropped {
            let cancelled = matches!(drop.gesture, placement::Gesture::Cancel);
            if cancelled && self.held_covered && self.covering.contains(&drop.id) {
                self.dropped = None;
            } else {
                self.covering.remove(&drop.id);
            }
        }
        if screens.is_empty() {
            self.focus_display = None;
            return Vec::new();
        }
        let config_same = self.config.as_ref() == Some(config);
        if self.try_settled_step(
            screens,
            observed,
            config,
            config_same,
            released,
            awaiting_drop,
        ) {
            return Vec::new();
        }
        let focus = self
            .focus
            .filter(|id| !self.parked.contains(id))
            .and_then(|id| observed.iter().find(|window| window.id == id));
        let opening_display = self.focus_display.as_deref().and_then(|previous| {
            focus
                .filter(|window| !self.is_new(window, config))
                .map(|window| screen_for(screens, window.frame))
                .or_else(|| screens.iter().find(|screen| screen.id == previous))
        });
        let opening_display = self
            .stepped_onto
            .as_deref()
            .and_then(|stepped| screens.iter().find(|screen| screen.id == stepped))
            .or(opening_display);
        let mut dirty: BTreeSet<Arc<str>> = BTreeSet::new();
        self.strips.start_step();
        if !config_same {
            let previous = self.config.replace(config.clone());
            if let Some(previous) = &previous {
                self.change_scrolling(screens, previous, config);
            }
            if let Some(prev) = &previous
                && (prev.float != config.float || !prev.same_exclusions(config))
            {
                for window in observed {
                    if prev.floats_app(window.app()) != config.floats_app(window.app())
                        || prev.excludes(window.app()) != config.excludes(window.app())
                    {
                        self.float_overrides.remove(&window.id);
                        self.zone_floats.remove(&window.id);
                    }
                }
            }
            if let Some(previous) = previous.as_ref().filter(|p| {
                p.layout != config.layout || p.display_layouts() != config.display_layouts()
            }) {
                self.lay_out_afresh(screens, previous, config);
            }
            if previous.is_some_and(|p| {
                p.accordion_padding != config.accordion_padding
                    || p.main_and_stack != config.main_and_stack
                    || p.displays
                        .iter()
                        .map(|d| &d.main_and_stack)
                        .ne(config.displays.iter().map(|d| &d.main_and_stack))
            }) {
                self.areas.clear();
            }
        }

        let excluded: BTreeSet<WindowId> = observed
            .iter()
            .filter(|window| self.is_excluded(window, config))
            .map(|window| window.id)
            .collect();
        for &id in &excluded {
            if !self.parked.contains(&id)
                && let Some(key) = self.release_window(screens, id)
            {
                dirty.insert(key);
            }
        }

        let gone: Vec<String> = self
            .trees
            .keys()
            .filter(|key| {
                !self.desks.is_desk(key)
                    && (!screens.iter().any(|s| &s.id == *key)
                        || self.desks.selected.contains_key(*key))
            })
            .cloned()
            .collect();
        for key in gone {
            self.away.remove(&key);
            self.tree_layouts.remove(&key);
            self.zone_assignments.remove(&key);
            self.active_zones.remove(&key);
            if let Some(tree) = self.trees.remove(&key) {
                self.leave_gone_strip(&tree);
                for window in tree.windows() {
                    if let Some(tracked) = self.windows.get_mut(&window) {
                        tracked.tree = None;
                        tracked.target = None;
                    }
                }
            }
            self.areas.remove(&key);
        }

        self.workspace_modes.retain(|key, _| {
            self.desks.is_desk(key) || screens.iter().any(|screen| screen.id == *key)
        });
        self.fullscreen.retain(|key, _| {
            self.desks.is_desk(key)
                || (screens.iter().any(|screen| screen.id == *key)
                    && !self.desks.selected.contains_key(key))
        });
        dirty.extend(self.relayout(screens, config).into_iter().map(Arc::from));
        self.notice_displays(screens);
        self.release_zone_floats_left_behind(screens, config);

        if !self.born_held.is_empty() {
            self.born_held
                .retain(|id| observed.iter().any(|window| window.id == *id));
        }
        let mut ordered: Vec<&Observed> = observed
            .iter()
            .filter(|w| !excluded.contains(&w.id) && !self.waits_to_show(w.id))
            .collect();
        if !ordered.is_sorted_by_key(|w| w.id) {
            ordered.sort_by_key(|w| w.id);
        }
        let mut at = 0;
        self.forget_gone();
        let closed: Vec<WindowId> = self
            .windows
            .keys()
            .filter(|id| {
                while ordered.get(at).is_some_and(|window| window.id < **id) {
                    at += 1;
                }
                ordered.get(at).is_none_or(|window| window.id != **id) && !self.parked.contains(id)
            })
            .copied()
            .collect();
        let emptied = if closed.is_empty() {
            BTreeSet::new()
        } else {
            self.save_emptied(screens, config, &closed)
        };
        for id in closed {
            self.floating_frames.remove(&id);
            if self.zone_floats.remove(&id).is_some() {
                self.float_overrides.remove(&id);
            }
            self.minimums.remove(&id);
            if let Some(Tracked {
                tree: Some(key), ..
            }) = self.windows.remove(&id)
            {
                if self.alive.contains(&id) && !emptied.contains(&*key) {
                    self.note_minimised(&key, id);
                }
                if self.fullscreen.get(&*key) == Some(&id)
                    && (self.alive.contains(&id) || emptied.contains(&*key))
                {
                    self.filled_before.insert(id, key.to_string());
                }
                self.leave(screens, id, &key);
                dirty.insert(key);
            }
        }

        let mut members = self.desks.members.iter().peekable();
        let regroups = self.windows.iter().any(|(id, tracked)| {
            tracked.tree.is_some()
                && ((tracked.target.is_none() && tracked.tree != tracked.member) || {
                    while members.next_if(|(member, _)| *member < id).is_some() {}
                    members
                        .peek()
                        .filter(|(member, _)| *member == id)
                        .map(|(_, desk)| desk.as_str())
                        != tracked.member.as_deref()
                })
                && (!self.parked.contains(id)
                    || excluded.contains(id)
                    || ordered.binary_search_by_key(id, |w| w.id).is_ok())
        });
        let before: Vec<Vec<WindowId>> = if regroups {
            self.trees.values().map(Container::windows).collect()
        } else {
            Vec::new()
        };
        let mut order: Option<BTreeMap<WindowId, (usize, usize)>> = None;
        let finished = std::mem::take(&mut self.finished);
        let mut names: Vec<Arc<str>> = Vec::new();
        let mut joins: Vec<(Arc<str>, Vec<WindowId>)> = Vec::new();
        let mut merges = Vec::new();
        let mut again = Vec::new();
        let mut moves = Vec::new();
        let mut shared: Vec<Arc<TrackedApp>> = Vec::new();
        let float_layout = self.float_layout_in_use(config);
        let sets_minimums = config.rules.iter().any(|rule| {
            rule.min_width.is_some() || rule.min_height.is_some() || rule.width.is_some()
        });
        if !sets_minimums && !self.rule_titles.is_empty() {
            self.rule_titles.clear();
            self.rule_minimums.clear();
            self.rule_columns.clear();
        }
        let recheck_rules = std::mem::take(&mut self.recheck_rules);
        if !regroups
            && !float_layout
            && !recheck_rules
            && finished.is_empty()
            && self.refresh_tiles(&ordered, &mut dirty, config_same, sets_minimums)
        {
            ordered.clear();
        }
        let first_scan = self.seen.is_empty() && !self.button;
        if first_scan {
            self.seen = ordered.iter().map(|window| window.id).collect();
        }
        for &window in &ordered {
            let id = window.id;
            let app = window.app();
            let here = screen_for(screens, window.frame).id.as_str();
            let overlay = rules::names_overlay(&self.overlay, app);
            let (free_here, free_opening) = if float_layout {
                self.floats_here_and_opening(screens, config, id, here, opening_display)
            } else {
                (false, false)
            };
            let mut slot = self.windows.entry(id);
            let noted = match &slot {
                Entry::Occupied(held) => held
                    .get()
                    .app
                    .as_ref()
                    .is_some_and(|app| app.describes(window)),
                Entry::Vacant(_) => false,
            };
            let known = noted
                || if self.button {
                    self.seen.contains(&id)
                } else {
                    !first_scan && !self.seen.insert(id)
                };
            let new = !known
                && !self.desks.members.contains_key(&id)
                && !self.parked.contains(&id)
                && !overlay;
            if self.button && new {
                self.born_held.insert(id);
                continue;
            }
            if new
                && let Some(recall) = &self.recalling.0
                && !self.reopen_shapes.contains_key(&id)
                && let Some(shape) = recall.shape(window, &ordered, &self.desks.members, config)
            {
                if let Some(column) = shape.column {
                    self.rule_columns.entry(id).or_insert(column);
                }
                self.reopen_shapes.insert(id, shape);
            }
            let dropped_here = !self.born_held.is_empty() && self.born_held.remove(&id);
            let destination = opening_display.filter(|_| !dropped_here && new);
            let landing = destination.map_or(here, |screen| screen.id.as_str());
            if self.button && !known {
                self.seen.insert(id);
            }
            let mut reused = !self.reused.is_empty() && self.reused.remove(&id);
            let noted = if noted {
                None
            } else {
                let (app, changed_app) =
                    note(&mut self.originals, &mut self.apps, &mut shared, window);
                if changed_app && matches!(slot, Entry::Vacant(_)) {
                    self.start_over(window, app.clone());
                    reused = true;
                    slot = self.windows.entry(id);
                }
                Some(app)
            };
            if reused {
                self.forget_places(screens, id);
                slot = self.windows.entry(id);
            }
            let free = destination.map_or(free_here, |_| free_opening);
            let floating = overlay
                || free
                || (self.dialogs_only_float && window.traits.dialog)
                || window.traits.never_tiles()
                || self
                    .float_overrides
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| config.floats_by_rule(app));
            let mut minimum_changed = false;
            if sets_minimums
                && self
                    .rule_titles
                    .get(&id)
                    .is_none_or(|title| *title != window.traits.title)
            {
                self.rule_titles.insert(id, window.traits.title.clone());
                let least = rule_minimum(config, app);
                let column = config
                    .placement_for(app, &[])
                    .column_share()
                    .or_else(|| self.reopen_shapes.get(&id).and_then(|shape| shape.column));
                minimum_changed = self.rule_minimums.get(&id).copied() != least
                    || self.rule_columns.get(&id).copied() != column;
                match least {
                    Some(least) => self.rule_minimums.insert(id, least),
                    None => self.rule_minimums.remove(&id),
                };
                match column {
                    Some(column) => self.rule_columns.insert(id, column),
                    None => self.rule_columns.remove(&id),
                };
            }
            let tracked = match slot {
                Entry::Occupied(held) => held.into_mut(),
                Entry::Vacant(free) => free.insert(Tracked::new(window.frame)),
            };
            if noted.is_some() {
                tracked.app = noted;
            }
            let member = match (self.desks.members.get(&id), &tracked.member) {
                (None, _) => None,
                (Some(desk), Some(held)) if **held == **desk => Some(held.clone()),
                (Some(desk), _) => Some(intern(&mut names, desk)),
            };
            if let Some((_, frame)) = finished.iter().find(|(done, _)| *done == id)
                && tracked.in_place(*frame)
            {
                tracked.settle(*frame);
                tracked.last = *frame;
            }
            let still = std::mem::replace(&mut tracked.last, window.frame) == window.frame;
            let current = tracked.tree.clone();
            if minimum_changed && let Some(key) = &current {
                dirty.insert(key.clone());
            }
            if floating {
                self.flush_joins(screens, config, &mut joins, &mut dirty, false);
                if self.zone_floats.contains_key(&id)
                    && self.dropped.as_ref().is_some_and(|drop| {
                        drop.id == id && matches!(drop.gesture, placement::Gesture::Place(_))
                    })
                    && let Some(Drop {
                        gesture: placement::Gesture::Place(target),
                        ..
                    }) = self.take_drop(id)
                    && let Some(to) = self.apply_zone_drop(id, None, target, screens, config)
                {
                    self.floating_frames.insert(id, window.frame);
                    self.zone_floats.remove(&id);
                    self.float_overrides.remove(&id);
                    dirty.insert(to.into());
                    self.zone_placement_changed = true;
                    continue;
                }
                let tracked = self.windows.get_mut(&id).expect("tracked above");
                let joined = tracked.member.clone();
                tracked.tree = None;
                tracked.unsettle();
                if member != joined {
                    let home = self.desks.tree_key(member.as_deref(), landing).to_owned();
                    self.leave_strip_for(id, current.as_deref(), &home);
                }
                if let Some(key) = current {
                    if member == joined && !self.float_overrides.contains_key(&id) {
                        // A float rule now covers it, so bring it back onto its display.
                        self.leave_strip(id, &key);
                    }
                    self.leave(screens, id, &key);
                    dirty.insert(key);
                }
                if overlay {
                    let tracked = self.windows.get_mut(&id).expect("tracked above");
                    tracked.member = None;
                    tracked.float_moved = false;
                    continue;
                }
                let parked = self.parked.contains(&id);
                if !parked {
                    let returned = self
                        .history
                        .take_floating_frame(id)
                        .map(|frame| self.floating_place(frame, member.as_deref(), here, screens));
                    let frame = destination
                        .filter(|screen| screen.id != here)
                        .map(|screen| fit_frame(window.frame, screen, screens))
                        .or_else(|| self.back_on_display(window, screens))
                        .or_else(|| {
                            let desk = member.as_deref().filter(|_| member != joined)?;
                            self.onto_shown_desk(window, desk, here, screens)
                        })
                        .unwrap_or(window.frame);
                    let frame = if new && !overlay && !free {
                        rule_floating_frame(config, app, screens, landing)
                            .map(|sized| keep_fixed_size(window, sized))
                            .or_else(|| self.reopen_frame(id, screens, landing))
                            .unwrap_or(frame)
                    } else {
                        frame
                    };
                    let frame = returned.unwrap_or(frame);
                    self.floating_frames.insert(id, frame);
                    if frame != window.frame {
                        self.placed.insert(id);
                        moves.push(Move { id, frame });
                    }
                }
                if member != self.windows[&id].member {
                    let tracked = self.windows.get_mut(&id).expect("tracked above");
                    tracked.member = member;
                    tracked.float_moved = false;
                } else if member.is_none() {
                    let key = intern(&mut names, self.desks.tree_key(None, landing));
                    let enrolled = self.enrol(id, &key, None, false);
                    let tracked = self.windows.get_mut(&id).expect("tracked above");
                    tracked.member = enrolled;
                    tracked.float_moved = false;
                } else if !parked {
                    let was_moved = {
                        let tracked = self.windows.get_mut(&id).expect("tracked above");
                        if !still {
                            tracked.float_moved = true;
                            false
                        } else {
                            std::mem::take(&mut tracked.float_moved)
                        }
                    };
                    if was_moved
                        && let Some(desk) = member.as_deref()
                        && self.desks.is_desk(desk)
                        && self.desks.shown(desk)
                        && self.desks.display(desk) != here
                    {
                        let next = self.desks.tree_key(None, here);
                        if self.desks.is_desk(next) {
                            let next = intern(&mut names, next);
                            let enrolled = self.enrol(id, &next, member.as_ref(), true);
                            self.windows.get_mut(&id).expect("tracked above").member = enrolled;
                        }
                    }
                }
                continue;
            }
            let Some(key) = current else {
                if self.covering.contains(&id) {
                    // A window that opens filling its monitor joins once it leaves.
                    continue;
                }
                let key = intern(&mut names, self.desks.tree_key(member.as_deref(), landing));
                let (slot, tracked) =
                    if self.float_slots.is_empty() && self.minimised.slots.is_empty() {
                        (None, tracked)
                    } else {
                        let slot = self
                            .float_slots
                            .remove(&id)
                            .filter(|slot| *slot.tree == *key)
                            .or_else(|| self.minimised_slot(&key, id));
                        if slot.is_some() {
                            self.flush_joins(screens, config, &mut joins, &mut dirty, false);
                        }
                        (slot, self.windows.get_mut(&id).expect("tracked above"))
                    };
                let beside = slot.is_some_and(|slot| {
                    self.trees
                        .get_mut(&*key)
                        .is_some_and(|tree| slot.put_back(tree, id, self.main_shapes.get(&*key)))
                });
                tracked.member = enrol(
                    &mut self.desks,
                    &mut self.reassigned,
                    id,
                    &key,
                    member.as_ref(),
                    false,
                );
                if self.filled_before.remove(&id).as_deref() == Some(&*key) {
                    self.fullscreen.entry(key.to_string()).or_insert(id);
                }
                if beside {
                    tracked.tree = Some(key.clone());
                    dirty.insert(key);
                } else if reused && self.away.contains_key(&*key) {
                    tracked.tree = Some(key.clone());
                    merges.push((None, id, key.clone()));
                    dirty.insert(key);
                } else {
                    match joins.iter_mut().find(|(tree, _)| *tree == key) {
                        Some((_, ids)) => ids.push(id),
                        None => joins.push((key.clone(), vec![id])),
                    }
                    tracked.tree = Some(key);
                }
                continue;
            };
            let tracked = if joins.is_empty() {
                tracked
            } else {
                self.flush_joins(screens, config, &mut joins, &mut dirty, false);
                self.windows.get_mut(&id).expect("tracked above")
            };
            let rehomed = tracked.target.is_none()
                && !self.desks.is_desk(&key)
                && member
                    .as_deref()
                    .is_some_and(|m| self.desks.is_desk(m) && self.desks.display(m) == here);
            if member != tracked.member || rehomed {
                tracked.member = member.clone();
                let next = self.desks.tree_key(member.as_deref(), here);
                if *next != *key {
                    let next = intern(&mut names, next);
                    tracked.tree = Some(next.clone());
                    tracked.unsettle();
                    self.leave(screens, id, &key);
                    let member = self.enrol(id, &next, member.as_ref(), false);
                    self.windows.get_mut(&id).expect("tracked above").member = member;
                    let place = regroups
                        .then(|| {
                            order.get_or_insert_with(|| {
                                before
                                    .iter()
                                    .enumerate()
                                    .flat_map(|(tree, ids)| {
                                        ids.iter()
                                            .enumerate()
                                            .map(move |(index, id)| (*id, (tree, index)))
                                    })
                                    .collect()
                            })
                        })
                        .and_then(|order| order.get(&id).copied());
                    merges.push((place, id, next.clone()));
                    dirty.insert(next);
                }
                dirty.insert(key);
                continue;
            }
            let zoned = |trees: &BTreeMap<String, Container>| {
                trees
                    .get(&*key)
                    .is_some_and(|tree| tree.mode == tree::Mode::Zones)
            };
            let handle_zone_drag = self.dropped.as_ref().is_some_and(|drop| {
                drop.id == id
                    && (!matches!(drop.gesture, placement::Gesture::Ordinary)
                        || (zoned(&self.trees)
                            && self.fullscreen.get(&*key) != Some(&id)
                            && tracked.target.is_some_and(|target| {
                                !target.contains(drop.point.0, drop.point.1)
                            })))
            });
            if handle_zone_drag && let Some(drop) = take_dropped(&mut self.dropped, id) {
                tracked.unsettle();
                dirty.insert(key.clone());
                match drop.gesture {
                    placement::Gesture::Place(target) => {
                        if let Some(to) =
                            self.apply_zone_drop(id, Some(&key), target, screens, config)
                        {
                            dirty.insert(to.into());
                            self.zone_placement_changed = true;
                        }
                    }
                    placement::Gesture::Ordinary => {
                        if let Some(movement) =
                            self.unsnap(id, &key, window.frame, drop.point, screens)
                        {
                            moves.push(movement);
                            self.zone_placement_changed = true;
                        }
                    }
                    placement::Gesture::Cancel => {}
                }
                continue;
            }
            tracked.record_size(window.frame, self.minimums.get_mut(&id));
            let Some(target) = tracked.target else {
                dirty.insert(key);
                continue;
            };
            if self.covering.contains(&id) {
                // Read back as unsettled so it tiles back, not as a resize.
                tracked.settled = false;
                tracked.retries = 0;
                continue;
            }
            if self.gliding.contains(&id) {
                tracked.settled = false;
                continue;
            }
            let place = tracked.resting_place().unwrap_or(target);
            if tracked.in_place(window.frame) {
                tracked.settle(window.frame);
                if self.strips.trials.remove(&id) {
                    dirty.insert(key);
                }
            } else if self.button
                || !still
                || (tracked.settled
                    && ((released && !resized(window.frame, place))
                        || ((released || awaiting_drop) && self.held_move == Some(id)))
                    && self.dropped.as_ref().is_none_or(|drop| drop.id != id))
            {
            } else if tracked.settled
                && self
                    .by_hand
                    .as_ref()
                    .is_some_and(|held| !held.contains(&id))
                && self.dropped.as_ref().is_none_or(|drop| drop.id != id)
                && resized(window.frame, place)
                && self.desks.display(&key) == here
                && tracked.send_back()
            {
                again.push(Move { id, frame: target });
            } else if tracked.settled {
                tracked.unsettle();
                let zoned = zoned(&self.trees);
                let drop = take_dropped(&mut self.dropped, id);
                let resized = drop.is_none() && resized(window.frame, place);
                if resized && zoned && self.desks.display(&key) == here {
                    dirty.insert(key);
                    continue;
                }
                if resized && self.desks.display(&key) == here {
                    self.note_hand_resize(&key, screens);
                }
                if resized && self.scrolls(&key) && self.desks.display(&key) == here {
                    self.resize_in_strip(&key, id, place, window.frame, screens, config);
                    dirty.insert(key);
                    continue;
                }
                if resized
                    && self.desks.display(&key) == here
                    && self.fullscreen.get(&*key) != Some(&id)
                    && let (Some(tree), Some((_, area, inner))) =
                        (self.trees.get_mut(&*key), self.areas.get(&*key))
                {
                    let (minimums, rule_minimums) = (&self.minimums, &self.rule_minimums);
                    let zoned_tree = tree.mode == tree::Mode::Zones;
                    tree.resize(&tree::Resize {
                        area: *area,
                        inner: *inner,
                        padding: config.accordion_padding,
                        id,
                        from: place,
                        to: window.frame,
                        minimum: &|window| {
                            least_size(minimums, (!zoned_tree).then_some(rule_minimums), window)
                        },
                    });
                    dirty.insert(key);
                    continue;
                }
                if !zoned
                    && self.fullscreen.get(&*key) != Some(&id)
                    && let Some(hit) = drop.as_ref().and_then(|drop| drop.hit)
                {
                    let moved = self.drop_on(screens, config, id, &key, hit);
                    dirty.extend(moved.into_iter().map(Arc::from));
                    continue;
                }
                let here = drop
                    .and_then(|drop| {
                        screens
                            .iter()
                            .find(|s| s.work_area.contains(drop.point.0, drop.point.1))
                    })
                    .map_or(here, |screen| screen.id.as_str());
                if self.desks.display(&key) != here {
                    let next = intern(&mut names, self.desks.tree_key(None, here));
                    self.windows.get_mut(&id).expect("tracked above").tree = Some(next.clone());
                    self.leave(screens, id, &key);
                    self.join_window(screens, config, &next, id);
                    let member = self.enrol(id, &next, member.as_ref(), true);
                    self.windows.get_mut(&id).expect("tracked above").member = member;
                    dirty.insert(next);
                }
                dirty.insert(key);
            } else if tracked.retries < RETRIES {
                tracked.retries += 1;
                again.push(Move { id, frame: target });
            } else if !tracked.learned {
                tracked.learned = true;
                tracked.rest_at(window.frame);
                let mut least = self.minimums.get(&id).copied().unwrap_or_default();
                let before = least;
                if window.frame.width > target.width {
                    least.0 = least.0.max(window.frame.width);
                }
                if window.frame.height > target.height {
                    least.1 = least.1.max(window.frame.height);
                }
                let trial = self.strips.trials.remove(&id);
                if least != before {
                    self.minimums.insert(id, least);
                }
                if trial || least != before {
                    dirty.insert(key);
                }
            }
        }
        self.flush_joins(screens, config, &mut joins, &mut dirty, true);
        merges.sort();
        for (_, id, next) in merges {
            self.join_window(screens, config, &next, id);
        }
        let previous_focus = if let Some(focus) = self.focus
            && let Some(key) = self.windows.get(&focus).and_then(|t| t.tree.clone())
            && !self.centre_waits_for_release(&key, focus)
        {
            let before = match self.tree_focus.get_mut(&*key) {
                Some(held) => Some(std::mem::replace(held, focus)),
                None => self.tree_focus.insert(key.to_string(), focus),
            };
            if before != Some(focus) && self.trees.get(&*key).is_some_and(Container::follows_focus)
            {
                dirty.insert(key.clone());
            }
            Some((key, before))
        } else {
            None
        };

        for (key, tree) in &self.trees {
            let display = self.desks.display(key);
            match screens
                .iter()
                .find(|s| s.id == display)
                .filter(|_| self.desks.shown(key))
            {
                Some(screen) => {
                    if tree.mode == tree::Mode::Zones {
                        let layout = self.zone_layout_for(screens, config, key);
                        if self.active_zones.get(key) != Some(&layout) {
                            self.active_zones.insert(key.clone(), layout);
                            dirty.insert(intern(&mut names, key));
                        }
                    } else {
                        self.active_zones.remove(key);
                    }
                    let spacing = self
                        .active_zones
                        .get(key)
                        .and_then(|layout| layout.spacing.as_ref());
                    let area =
                        config.spaced_area(&screen.id, &screen.name, screen.work_area, spacing);
                    let inner = config.spaced_inner(&screen.id, &screen.name, spacing);
                    if !self.areas.get(key).is_some_and(|(shown, at, gaps)| {
                        shown == display && *at == area && *gaps == inner
                    }) {
                        self.areas
                            .insert(key.clone(), (display.to_owned(), area, inner));
                        dirty.insert(intern(&mut names, key));
                    }
                }
                None => {
                    self.areas.remove(key);
                    self.strips.hide(key);
                    dirty.remove(key.as_str());
                    for id in tree.windows() {
                        if let Some(tracked) = self.windows.get_mut(&id) {
                            tracked.unsettle();
                        }
                    }
                }
            }
        }

        for key in dirty {
            if self.scrolls(&key) {
                self.lay_out_strip(&key, screens, config, &mut moves);
                continue;
            }
            let Some((_, area, inner)) = self.areas.get(&*key) else {
                continue;
            };
            if let Some(tree) = self
                .trees
                .get_mut(&*key)
                .filter(|tree| tree.mode == tree::Mode::Split && tree.orientation.is_none())
            {
                *tree = split::spiral(&tree.windows(), *area, *inner);
            }
            if let Some(tree) = self
                .trees
                .get_mut(&*key)
                .filter(|tree| tree.mode == tree::Mode::MainAndStack)
            {
                let display = self.desks.display(&key);
                let (name, display_area) = screens
                    .iter()
                    .find(|screen| screen.id == display)
                    .map_or(("", *area), |screen| {
                        (screen.name.as_str(), screen.bounds())
                    });
                let settings = config.main_and_stack_for(display, name);
                let side = settings.side.resolve(display_area);
                let main = self.main_areas.entry(key.to_string()).or_default();
                let shape = self
                    .main_shapes
                    .get(&*key)
                    .cloned()
                    .or_else(|| main_stack::infer(tree, side, settings.stack, *area, *inner));
                let windows = tree.windows().len();
                let count = main.count.clamp(1, windows.saturating_sub(1).max(1));
                // A changed Stack setting rebuilds the stack; a style chosen
                // by hand on the stack itself stays until windows move.
                let kept = shape
                    .as_ref()
                    .filter(|shape| {
                        shape.side == side
                            && shape.stack == settings.stack
                            && shape.main.len() == count
                    })
                    .and_then(|shape| {
                        let index = main_stack::main_index(tree, shape)?;
                        Some((index, shape.share, shape.area == *area))
                    });
                if let Some((index, arranged, same_area)) = kept {
                    // Only the main size is the layout's: a gap from the
                    // last arranged size is a drag of the main area's edge.
                    let share = main_stack::share(tree, index);
                    if same_area && (share - arranged).abs() > 0.5 {
                        main.size = Some(share);
                    }
                    let size = main.size.unwrap_or(f64::from(settings.size));
                    if (share - size).abs() > 0.01 {
                        main_stack::set_share(tree, index, size);
                    }
                    if let Some(shape) = shape {
                        let room = main_stack::fit_stacks(tree, index, &shape, *area, *inner);
                        self.main_shapes.insert(
                            key.to_string(),
                            main_stack::Shape {
                                area: *area,
                                share: main_stack::share(tree, index),
                                room,
                                main: main_stack::main_area(tree, &shape)
                                    .map_or(shape.main.clone(), |(_, main)| main),
                                windows: tree.windows(),
                                ..shape
                            },
                        );
                    }
                } else {
                    let order = main_stack::order(tree, shape.as_ref());
                    *tree = main_stack::arrange(
                        &order,
                        &main_stack::Arrangement {
                            side,
                            size: main.size.unwrap_or(f64::from(settings.size)),
                            stack: settings.stack,
                            count: main.count,
                        },
                        *area,
                        *inner,
                    );
                    match main_stack::infer(tree, side, settings.stack, *area, *inner) {
                        Some(shape) => self.main_shapes.insert(key.to_string(), shape),
                        None => self.main_shapes.remove(&*key),
                    };
                }
            }
            let minimums = &self.minimums;
            let rule_minimums = &self.rule_minimums;
            let least = |window: WindowId| {
                let (width, height) = least_size(minimums, Some(rule_minimums), window);
                (width.min(area.width), height.min(area.height))
            };
            if (!minimums.is_empty() || !rule_minimums.is_empty())
                && let Some(tree) = self
                    .trees
                    .get_mut(&*key)
                    .filter(|tree| tree.mode != tree::Mode::Zones)
            {
                tree.make_room(*area, *inner, config.accordion_padding, &least);
            }
            let Some(tree) = self
                .trees
                .get(&*key)
                .filter(|tree| tree.mode != tree::Mode::Float)
            else {
                continue;
            };
            let focus = self
                .tree_focus
                .get(&*key)
                .copied()
                .filter(|id| tree.holds(*id));
            let zone_layout = self
                .active_zones
                .get(&*key)
                .filter(|_| tree.mode == tree::Mode::Zones);
            let frames = if let Some(layout) = zone_layout {
                let orientation = self.orientation(screens, &key);
                let assigned = self.zone_assignments.entry(key.to_string()).or_default();
                if !self.left_zones.is_empty() {
                    layout.bring_back(assigned, &tree.windows(), &key, &mut self.left_zones);
                }
                if !self.reopen_shapes.is_empty() {
                    for id in tree.windows() {
                        if !assigned.contains_key(&id)
                            && let Some(zone) =
                                self.reopen_shapes.get(&id).and_then(|s| s.zone.clone())
                            && layout.zones.iter().any(|known| known.id == zone)
                            && !assigned.values().any(|taken| *taken == zone)
                        {
                            assigned.insert(id, zone);
                        }
                    }
                }
                let prior = previous_focus
                    .as_ref()
                    .filter(|(tree, _)| tree == &key)
                    .and_then(|(_, focus)| *focus);
                layout.frames(
                    assigned,
                    &tree.windows(),
                    [focus, prior],
                    *area,
                    *inner,
                    orientation,
                )
            } else {
                tree.frames(*area, *inner, config.accordion_padding, focus)
            };
            let full = self.fullscreen.get(&*key).copied();
            moves.reserve(frames.len());
            let first_placement = self.placed.is_empty();
            let start = moves.len();
            for (id, frame) in frames {
                if self.parked.contains(&id) {
                    continue;
                }
                let Some(tracked) = self.windows.get_mut(&id) else {
                    continue;
                };
                let frame = if full == Some(id) {
                    *area
                } else if minimums.is_empty() && rule_minimums.is_empty() {
                    frame
                } else if zone_layout.is_some() {
                    minimums
                        .get(&id)
                        .map_or(frame, |&minimum| zones::fit_minimum(frame, *area, minimum))
                } else {
                    zones::fit_minimum(frame, *area, least(id))
                };
                tracked.waiting = false;
                if tracked.target != Some(frame) {
                    tracked.send_to(frame);
                    if !self.covering.contains(&id) {
                        if !first_placement {
                            self.placed.insert(id);
                        }
                        moves.push(Move { id, frame });
                    }
                }
            }
            if first_placement {
                self.placed = moves[start..].iter().map(|m| m.id).collect();
            }
        }
        again.retain(|m: &Move| {
            !self.parked.contains(&m.id)
                && !self.covering.contains(&m.id)
                && !moves.iter().any(|n| n.id == m.id)
                && self.windows.get(&m.id).and_then(|t| t.target) == Some(m.frame)
        });
        moves.extend(again);
        self.bring_back(screens, observed, &excluded, &mut moves);
        self.history.keep_floating_frames_of(&self.parked);
        self.seen.extend(excluded);
        if let Some(window) = focus {
            let frame = moves
                .iter()
                .find(|m| m.id == window.id)
                .map_or(window.frame, |m| m.frame);
            let display = &screen_for(screens, frame).id;
            if self.focus_display.as_ref() != Some(display) {
                self.focus_display = Some(display.clone());
            }
        }
        self.trees.retain(|_, tree| !tree.children.is_empty());
        self.tree_layouts
            .retain(|key, _| self.trees.contains_key(key));
        self.areas.retain(|key, _| self.trees.contains_key(key));
        self.active_zones
            .retain(|key, _| self.trees.contains_key(key));
        self.zone_assignments
            .retain(|key, assignments| !assignments.is_empty() && self.trees.contains_key(key));
        self.tree_focus
            .retain(|key, _| self.trees.contains_key(key));
        self.forget_strips(screens);
        moves.sort_by_key(|m| m.id);
        moves
    }

    fn onto_shown_desk(
        &self,
        window: &Observed,
        desk: &str,
        here: &str,
        screens: &[Screen],
    ) -> Option<Rect> {
        if !self.desks.is_desk(desk) || !self.desks.shown(desk) || self.desks.display(desk) == here
        {
            return None;
        }
        let home = self.desks.display(desk);
        let screen = screens.iter().find(|screen| screen.id == home)?;
        Some(fit_frame(window.frame, screen, screens))
    }

    fn awaiting_drop(&self) -> bool {
        self.let_go.is_some_and(|at| at.elapsed() < DROP_WAIT)
    }

    fn tiles(&self) -> Vec<(WindowId, Rect)> {
        self.trees
            .iter()
            .filter(|(key, tree)| tree.mode != tree::Mode::Zones && self.areas.contains_key(*key))
            .flat_map(|(key, tree)| {
                tree.windows().into_iter().filter_map(move |id| {
                    let tracked = self.windows.get(&id)?;
                    let tile = tracked.target?;
                    (!self.parked.contains(&id)
                        && !tracked.waiting
                        && tracked.tree.as_deref() == Some(key.as_str())
                        && self.fullscreen.get(key) != Some(&id))
                    .then_some((id, tile))
                })
            })
            .collect()
    }

    fn take_drop(&mut self, id: WindowId) -> Option<Drop> {
        take_dropped(&mut self.dropped, id)
    }

    fn track_drag(&mut self, id: WindowId, frame: Rect) -> bool {
        if self
            .drag_target(id)
            .is_some_and(|target| !resized(frame, target) && !frame.near(target, TOLERANCE))
        {
            if self.held_move != Some(id) {
                self.held_covered = self.covering.contains(&id);
            }
            self.held_move = Some(id);
        }
        self.held_move == Some(id)
    }

    fn drag_at(
        &self,
        id: WindowId,
        frame: Rect,
        (x, y): (i32, i32),
        frontmost: impl FnOnce(&[WindowId]) -> Option<WindowId>,
    ) -> Option<Drop> {
        self.is_drag(id, frame).then(|| Drop {
            id,
            point: (x, y),
            hit: self
                .windows
                .get(&id)
                .and_then(|window| window.tree.as_deref())
                .and_then(|key| self.trees.get(key))
                .filter(|tree| tree.mode != tree::Mode::Zones)
                .and_then(|_| dropzone::hit(&self.tiles(), id, x, y, frontmost))
                .map(|hit| self.whole_main_window(id, hit)),
            gesture: placement::Gesture::Ordinary,
            at: std::time::Instant::now(),
        })
    }

    /// A drop on a main window, or of one onto its own stack, swaps the two
    /// wherever it lands: an insert would leave the main area a window short.
    fn whole_main_window(&self, dragged: WindowId, hit: dropzone::Hit) -> dropzone::Hit {
        let tree_of = |id| self.windows.get(&id)?.tree.as_deref();
        let key = tree_of(hit.target);
        let swaps = key.is_some_and(|key| {
            self.trees
                .get(key)
                .is_some_and(|tree| tree.mode == tree::Mode::MainAndStack)
                && self.main_shapes.get(key).is_some_and(|shape| {
                    shape.main.contains(&hit.target)
                        || (tree_of(dragged) == Some(key) && shape.main.contains(&dragged))
                })
        });
        match self.windows.get(&hit.target).and_then(|w| w.target) {
            Some(rect) if swaps => dropzone::Hit {
                zone: dropzone::Zone::Swap,
                rect,
                ..hit
            },
            _ => hit,
        }
    }

    #[cfg(test)]
    fn record_drop(&mut self, id: WindowId, frame: Rect, x: i32, y: i32) {
        self.dropped = self.drag_at(id, frame, (x, y), |_| None);
        self.held_move = None;
    }

    fn drop_on(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        id: WindowId,
        from: &str,
        hit: dropzone::Hit,
    ) -> Vec<String> {
        let Some(to) = self
            .windows
            .get(&hit.target)
            .and_then(|t| t.tree.as_deref().map(str::to_owned))
        else {
            return vec![from.to_owned()];
        };
        let root = self.orientation(screens, &to);
        match hit.zone {
            dropzone::Zone::Swap => {
                if from == to {
                    if let Some(tree) = self.trees.get_mut(from) {
                        dropzone::swap(tree, None, id, hit.target);
                    }
                } else if let (Some(mut a), Some(mut b)) =
                    (self.trees.remove(from), self.trees.remove(&to))
                {
                    dropzone::swap(&mut a, Some(&mut b), id, hit.target);
                    self.trees.insert(from.to_owned(), a);
                    self.trees.insert(to.clone(), b);
                    for (key, leaves, arrives) in
                        [(from, id, hit.target), (to.as_str(), hit.target, id)]
                    {
                        if let Some(shape) = self.main_shapes.get_mut(key) {
                            shape.swap_in(leaves, arrives);
                        }
                    }
                    self.transfer(id, &to);
                    self.transfer(hit.target, from);
                }
            }
            dropzone::Zone::Insert(edge) => {
                if from != to {
                    self.leave(screens, id, from);
                } else if let Some(tree) = self.trees.get_mut(from) {
                    tree.remove(id, root);
                }
                let placed = self
                    .trees
                    .get_mut(&to)
                    .is_some_and(|tree| dropzone::insert(tree, root, hit.target, id, edge));
                if !placed {
                    self.join_window(screens, config, &to, id);
                }
                if let Some(tree) = self.trees.get_mut(&to) {
                    tree.normalise(root);
                }
                self.transfer(id, &to);
            }
        }
        self.tree_focus.insert(to.clone(), id);
        vec![from.to_owned(), to]
    }

    fn entry_edge(
        &self,
        screens: &[Screen],
        key: &str,
        direction: actions::Direction,
    ) -> dropzone::Edge {
        use actions::Direction::{Down, Left, Right, Up};
        use dropzone::Edge;
        let own = self
            .trees
            .get(key)
            .and_then(|tree| tree.orientation)
            .unwrap_or_else(|| self.orientation(screens, key));
        match (direction, own) {
            (Left, Orientation::Horizontal) => Edge::Right,
            (Up, Orientation::Vertical) => Edge::Bottom,
            (Right | Up | Down, Orientation::Horizontal) => Edge::Left,
            (Left | Right | Down, Orientation::Vertical) => Edge::Top,
        }
    }

    fn move_across(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        id: WindowId,
        from: &str,
        to: &str,
        hit: Option<dropzone::Hit>,
    ) {
        if let Some(hit) = hit {
            self.drop_on(screens, config, id, from, hit);
        } else {
            self.leave(screens, id, from);
            self.join_window(screens, config, to, id);
            self.transfer(id, to);
            self.tree_focus.insert(to.to_owned(), id);
            if self.scrolls(to) {
                self.centre(to, id);
            }
        }
        self.areas.remove(from);
        self.areas.remove(to);
        self.focus = Some(id);
    }

    fn transfer(&mut self, id: WindowId, key: &str) {
        let key: Arc<str> = key.into();
        let member = self.windows.get(&id).and_then(|t| t.member.clone());
        let member = self.enrol(id, &key, member.as_ref(), true);
        if let Some(tracked) = self.windows.get_mut(&id) {
            tracked.tree = Some(key);
            tracked.member = member;
            tracked.unsettle();
        }
    }

    #[cfg(test)]
    fn drop_zone(&self, dragged: WindowId, frame: Rect, x: i32, y: i32) -> Option<dropzone::Hit> {
        self.drag_at(dragged, frame, (x, y), |_| None)?.hit
    }

    /// Whether a window counts as shown under a focus path's own rule.
    fn shown(&self, id: WindowId, rule: Shown<'_>) -> bool {
        !self.parked.contains(&id)
            && match rule {
                Shown::Unparked => true,
                Shown::Fresh(stale) => !stale.contains(&id),
            }
    }

    /// The stored targets of a tree's windows that count as shown under
    /// `rule`, in tree order. Windows without a target are left out.
    fn shown_targets<'a>(
        &'a self,
        tree: &Container,
        rule: Shown<'a>,
    ) -> impl Iterator<Item = (WindowId, Rect)> + 'a {
        tree.windows().into_iter().filter_map(move |window| {
            if !self.shown(window, rule) {
                return None;
            }
            Some((window, self.windows.get(&window)?.target?))
        })
    }

    fn drag_target(&self, id: WindowId) -> Option<Rect> {
        let tracked = self.windows.get(&id)?;
        if self.parked.contains(&id) || self.gliding.contains(&id) {
            return None;
        }
        tracked
            .resting_place()
            .or_else(|| self.zone_floats.contains_key(&id).then_some(tracked.last))
    }

    fn is_drag(&self, id: WindowId, frame: Rect) -> bool {
        self.drag_target(id).is_some_and(|target| {
            (self.zone_floats.contains_key(&id) && self.held_move == Some(id))
                || (!frame.near(target, TOLERANCE)
                    && (self.held_move == Some(id) || !resized(frame, target)))
        })
    }

    pub fn invalidate(&mut self) {
        self.focus_display = None;
        for tracked in self.windows.values_mut() {
            tracked.unsettle();
            tracked.float_moved = false;
        }
        self.areas.clear();
    }

    fn original_moves(&self) -> Vec<Move> {
        self.placed
            .iter()
            .filter_map(|id| {
                Some(Move {
                    id: *id,
                    frame: *self.originals.get(id)?,
                })
            })
            .collect()
    }

    pub fn restore(&mut self) -> Vec<Move> {
        let moves = self.original_moves();
        *self = Self::default();
        moves
    }

    fn moved_between_desks(&mut self, id: WindowId) {
        if let Some(tracked) = self.windows.get_mut(&id) {
            tracked.unsettle();
            tracked.float_moved = false;
        }
    }

    pub fn tiled(&self) -> usize {
        self.trees
            .iter()
            .filter(|(key, _)| self.desks.shown(key))
            .map(|(_, tree)| tree.window_count())
            .sum()
    }
}

/// Runs a Main and stack action on `tree`, or returns false for the actions
/// that edit it like any other tree.
fn main_stack_action(
    tree: &mut Container,
    main: &mut main_stack::MainArea,
    shape: Option<&main_stack::Shape>,
    action: actions::Action,
    id: WindowId,
) -> Result<bool, String> {
    use actions::Action::{Balance, FewerInMain, Flatten, Grow, MakeMain, MoreInMain, Shrink};
    let mut order = main_stack::order(tree, shape);
    let count = main.count.clamp(1, order.len().saturating_sub(1).max(1));
    let in_main = order
        .iter()
        .position(|w| *w == id)
        .is_some_and(|at| at < count);
    match action {
        MakeMain => main_stack::make_main(&mut order, id, count)?,
        MoreInMain if count + 1 < order.len() => main.count = count + 1,
        MoreInMain => return Err("Every window but one is already main.".into()),
        FewerInMain if count > 1 => main.count = count - 1,
        FewerInMain => return Err("One window is the least in main.".into()),
        Grow | Shrink if in_main => {
            let now = main.size.unwrap_or_else(|| {
                shape.map_or(f64::from(main_stack::DEFAULT_SIZE), |shape| shape.share)
            });
            let step = if action == Grow { 5.0 } else { -5.0 };
            main.size = Some((now + step).clamp(
                f64::from(main_stack::LEAST_SIZE),
                f64::from(main_stack::MOST_SIZE),
            ));
            return Ok(true);
        }
        Balance => {
            main.size = None;
            main_stack::balance_stacks(tree);
            return Ok(true);
        }
        Flatten => {}
        _ => return Ok(false),
    }
    *tree = Container {
        mode: tree::Mode::MainAndStack,
        ..Container::default()
    };
    tree.insert_all(&order);
    Ok(true)
}

fn shared_span((a, a_length): (i32, i32), (b, b_length): (i32, i32)) -> i32 {
    (a + a_length).min(b + b_length) - a.max(b)
}

fn next_screen<'a>(
    screens: &'a [Screen],
    from: &Screen,
    direction: actions::Direction,
) -> Option<&'a Screen> {
    use actions::Direction::{Down, Left, Right, Up};
    let here = from.bounds();
    let rows = |there: Rect| shared_span((here.y, here.height), (there.y, there.height));
    let columns = |there: Rect| shared_span((here.x, here.width), (there.x, there.width));
    screens
        .iter()
        .filter(|screen| screen.id != from.id)
        .filter_map(|screen| {
            let there = screen.bounds();
            let (gap, shared) = match direction {
                Right => (there.x - here.x - here.width, rows(there)),
                Left => (here.x - there.x - there.width, rows(there)),
                Down => (there.y - here.y - here.height, columns(there)),
                Up => (here.y - there.y - there.height, columns(there)),
            };
            (gap >= 0 && shared > 0).then_some((gap, -shared, screen))
        })
        .min_by_key(|&(gap, shared, _)| (gap, shared))
        .map(|(_, _, screen)| screen)
}

fn landing_frame(frame: Rect, area: Rect) -> Rect {
    let width = frame.width.min(area.width);
    let height = frame.height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// The window in front of the zone `target` shares with others, so a focus key
/// lands on the window you can see rather than one stacked behind it.
fn front_of_zone(frames: &[(WindowId, Rect)], target: WindowId, desktop: &dyn Desktop) -> WindowId {
    let Some(&(_, zone)) = frames.iter().find(|(id, _)| *id == target) else {
        return target;
    };
    let stack: Vec<WindowId> = frames
        .iter()
        .filter(|(_, frame)| *frame == zone)
        .map(|(id, _)| *id)
        .collect();
    if stack.len() < 2 {
        return target;
    }
    desktop.frontmost(&stack).unwrap_or(target)
}

pub(crate) fn display_of(screens: &[Screen], frame: Rect) -> Option<&Screen> {
    let (x, y) = frame.centre();
    screens
        .iter()
        .find(|s| s.work_area.contains(x, y))
        .or_else(|| {
            screens
                .iter()
                .map(|s| (s.work_area.overlap(frame), s))
                .filter(|(shared, _)| *shared > 0)
                .max_by_key(|(shared, _)| *shared)
                .map(|(_, s)| s)
        })
}

pub(crate) fn display_toward<'a>(
    screens: &'a [Screen],
    here: &str,
    toward: actions::Toward,
) -> Result<&'a Screen, String> {
    use actions::Toward;
    if screens.len() < 2 {
        return Err("There is only one display.".into());
    }
    let mut ordered: Vec<&Screen> = screens.iter().collect();
    ordered.sort_by_key(|screen| (screen.bounds().x, screen.bounds().y));
    let index = ordered
        .iter()
        .position(|screen| screen.id == here)
        .unwrap_or(0);
    let count = ordered.len();
    match toward {
        Toward::Next => return Ok(ordered[(index + 1) % count]),
        Toward::Previous => return Ok(ordered[(index + count - 1) % count]),
        Toward::Left | Toward::Right | Toward::Up | Toward::Down => {}
    }
    let beside = match toward {
        Toward::Left => actions::Direction::Left,
        Toward::Right => actions::Direction::Right,
        Toward::Up => actions::Direction::Up,
        _ => actions::Direction::Down,
    };
    if let Some(screen) = next_screen(screens, ordered[index], beside) {
        return Ok(screen);
    }
    let (x, y) = ordered[index].bounds().centre();
    let across = matches!(toward, Toward::Left | Toward::Right);
    // Above or below means past the middle of this display, so a shorter
    // display beside it is not taken for one above it.
    ordered
        .into_iter()
        .filter(|screen| {
            let bounds = screen.bounds();
            match toward {
                Toward::Left => bounds.centre().0 < x,
                Toward::Right => bounds.centre().0 > x,
                Toward::Up => bounds.y + bounds.height <= y,
                _ => bounds.y >= y,
            }
        })
        .min_by_key(|screen| {
            let (there_x, there_y) = screen.bounds().centre();
            let (dx, dy) = (i64::from(there_x - x).abs(), i64::from(there_y - y).abs());
            if across { (dx, dy) } else { (dy, dx) }
        })
        .ok_or_else(|| match toward {
            Toward::Up => "There is no display above.".into(),
            Toward::Down => "There is no display below.".into(),
            _ => format!("There is no display to the {}.", toward.word()),
        })
}

pub(crate) fn screen_for(screens: &[Screen], frame: Rect) -> &Screen {
    if let [only] = screens {
        return only;
    }
    display_of(screens, frame)
        .or_else(|| screens.iter().find(|s| s.primary))
        .unwrap_or(&screens[0])
}

pub(crate) fn fit_frame(frame: Rect, target: &Screen, screens: &[Screen]) -> Rect {
    let area = target.work_area;
    let width = frame.width.min(area.width).max(0);
    let height = frame.height.min(area.height).max(0);
    let (cx, cy) = frame.centre();
    let (x, y) = if area.contains(cx, cy) {
        (
            frame.x.clamp(area.x, area.x + (area.width - width)),
            frame.y.clamp(area.y, area.y + (area.height - height)),
        )
    } else if let Some(source) = screens.iter().find(|s| s.work_area.contains(cx, cy)) {
        (
            area.x + (frame.x - source.work_area.x).clamp(0, area.width - width),
            area.y + (frame.y - source.work_area.y).clamp(0, area.height - height),
        )
    } else {
        (
            frame.x.clamp(area.x, area.x + (area.width - width)),
            frame.y.clamp(area.y, area.y + (area.height - height)),
        )
    };
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn landed(screens: &[Screen], target: Rect, actual: Rect) -> bool {
    let (x, y) = target.centre();
    match screens.iter().find(|s| s.work_area.contains(x, y)) {
        Some(screen) => {
            let (x, y) = actual.centre();
            screen.work_area.contains(x, y)
        }
        None => {
            (actual.x - target.x).abs() <= TOLERANCE && (actual.y - target.y).abs() <= TOLERANCE
        }
    }
}

fn unplaced(
    screens: &[Screen],
    moves: &[Move],
    after: &[Observed],
    stale: &BTreeSet<WindowId>,
) -> BTreeSet<WindowId> {
    moves
        .iter()
        .filter(|m| {
            !stale.contains(&m.id)
                && after
                    .iter()
                    .find(|w| w.id == m.id)
                    .is_some_and(|w| !landed(screens, m.frame, w.frame))
        })
        .map(|m| m.id)
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub struct FocusedWindowApp {
    pub window: Option<WindowId>,
    pub name: Option<String>,
    pub bundle_id: Option<String>,
    pub app_ids: Vec<AppId>,
}

impl FocusedWindowApp {
    pub fn app(&self) -> AppRef<'_> {
        AppRef {
            bundle_id: self.bundle_id.as_deref(),
            app_ids: &self.app_ids,
            name: self.name.as_deref().unwrap_or(""),
            traits: &built_in::UNKNOWN_TRAITS,
        }
    }
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusOwner {
    pub app: i32,
    pub window: Option<WindowId>,
}

pub trait Desktop: Send {
    fn support(&self) -> Support {
        Support::ALL
    }
    fn dialogs_only_float(&self) -> bool {
        false
    }
    fn hiding(&self) -> Hiding {
        Hiding::Park
    }
    fn minimised(&self, _: WindowId) -> Result<bool, String> {
        Ok(false)
    }
    fn set_minimised(&mut self, _: WindowId, _: bool) -> Result<(), String> {
        Err("Minimising windows is unavailable.".into())
    }
    fn set_all_minimised(&mut self, ids: &[WindowId], minimise: bool) -> Result<(), String> {
        ids.iter()
            .try_for_each(|&id| self.set_minimised(id, minimise))
    }
    fn identify(&mut self, _pid: i32, _window: &WindowHandle) -> Result<WindowId, String> {
        Err("Window identity is unavailable.".into())
    }
    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        Vec::new()
    }
    fn settle(&mut self) -> Result<bool, String> {
        Ok(false)
    }
    fn windows(&mut self) -> Result<Vec<Observed>, String>;
    fn reread_windows(&mut self) -> Result<Vec<Observed>, String> {
        self.windows()
    }
    fn away(&mut self) -> bool {
        false
    }
    fn still_open(&self, _: WindowId) -> bool {
        false
    }
    fn focused(&self) -> Result<WindowId, String> {
        Err("No eligible focused window.".into())
    }
    /// Whether the keyboard is in this window itself, not in its dialog or panel.
    fn is_in_front(&self, id: WindowId) -> bool {
        self.focused() == Ok(id)
    }
    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        None
    }
    fn focused_unlisted(&self) -> Option<Observed> {
        None
    }
    fn full_screen_outside_layout(&self) -> Vec<Observed> {
        Vec::new()
    }
    fn focused_full_screen(&self) -> Option<WindowId> {
        None
    }
    fn reports_no_active_window(&self) -> bool {
        false
    }
    #[cfg(any(target_os = "macos", test))]
    fn focus_owner(&self) -> Option<FocusOwner> {
        None
    }
    #[cfg(any(target_os = "macos", test))]
    fn focus_owner_of(&self, _: WindowId) -> Option<FocusOwner> {
        None
    }
    #[cfg(any(target_os = "macos", test))]
    fn app_shown(&self, _: i32) -> bool {
        false
    }
    fn pointer(&self) -> Option<(i32, i32)> {
        None
    }
    fn button_down(&self) -> bool {
        false
    }
    fn pointer_moves(&self) -> Result<(), String> {
        Err(pointer::STUCK.into())
    }
    fn move_pointer(&self, _: (i32, i32)) -> Result<(), String> {
        Err(pointer::STUCK.into())
    }
    /// Whether Nimble moves focus with the pointer here. Wayland desktops
    /// decide that themselves.
    fn focus_follows_pointer(&self) -> bool {
        false
    }
    /// A keyboard key is down now, or on macOS went down in the last half
    /// second. Read on every pointer check, so the hold after typing in any
    /// app runs from the last time a key was seen down.
    fn key_down(&self) -> bool {
        false
    }
    fn hover_input(&self) -> (bool, Option<(i32, i32)>, Option<bool>) {
        (self.key_down(), self.pointer(), None)
    }
    /// What the desktop says holds focus with the pointer at `at`: an app
    /// menu, popup or Nimble window under the pointer. Read only while a
    /// crossing waits.
    fn pointer_holds(&self, _at: (i32, i32)) -> pointer::Holds {
        pointer::Holds::default()
    }
    fn covered(&self, _at: (i32, i32), _id: WindowId) -> bool {
        false
    }
    fn reports_release(&self) -> bool {
        false
    }
    fn window_number(&self, _: WindowId) -> Option<u32> {
        None
    }
    fn frontmost(&self, _: &[WindowId]) -> Option<WindowId> {
        None
    }
    fn live_frame(&self, _: WindowId) -> Result<Rect, String> {
        Err("Window frame is unavailable.".into())
    }
    fn drag_frame(&self, id: WindowId) -> Option<Rect> {
        self.live_frame(id).ok()
    }
    fn focus(&self, _: WindowId) -> Result<(), String> {
        Err("Focus is unavailable.".into())
    }
    fn confirms_focus(&self) -> bool {
        false
    }
    fn focus_desktop(&self) {}
    fn stage_manager(&self) -> bool {
        false
    }
    fn raise(&self, _: WindowId) -> Result<(), String> {
        Ok(())
    }
    fn raise_windows(&self, ids: &[WindowId], _focus: Option<WindowId>) {
        for id in ids {
            let _ = self.raise(*id);
        }
    }
    /// The windows that can be put above others without the focus, front to back.
    /// Empty on macOS, which keeps a window of another app below the app in front.
    fn front_to_back(&self, _: &[WindowId]) -> Vec<WindowId> {
        Vec::new()
    }
    fn raises_arrive_late(&self) -> bool {
        false
    }
    fn close(&self, _: WindowId) -> Result<(), String> {
        Err("Close is unavailable.".into())
    }
    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        None
    }
    /// The name of the app in front, when its bundle ID is `bundle_id`.
    fn front_app_name(&self, _bundle_id: &str) -> Option<String> {
        None
    }
    /// Why some windows are left floating, such as administrator windows
    /// that Windows does not let Nimble move.
    fn unmanaged_note(&self) -> Option<String> {
        None
    }

    fn set_overlay(&mut self, _: &str) {}
    /// The title and kind rules that decide which dialogs the window list
    /// brings in. Systems that list dialogs as normal windows ignore them.
    fn set_dialog_rules(&mut self, _: DialogRules) {}
    fn keeps(&self) -> bool {
        false
    }
    fn keep(&mut self, _: &[WindowId]) {}
    fn release(&mut self, _: Option<&[WindowId]>) {}
    fn leave_out(&mut self, windows: &[WindowId]) {
        self.release(Some(windows));
    }
    fn stale(&self) -> BTreeSet<WindowId> {
        BTreeSet::new()
    }
    fn complete_windows(&mut self) -> Result<Vec<Observed>, String> {
        self.windows()
    }
    fn hold_reads(&mut self, _hold: bool) {}
    fn isolation_topology(&self) -> Result<isolation::Topology, String> {
        Err("Hiding Workspaces is unavailable on this system.".into())
    }
    fn recovery_topology(&self) -> Result<isolation::Topology, String> {
        self.isolation_topology()
    }
    fn fresh_isolation_snapshot(&self) -> bool {
        true
    }
    fn isolation_identity(
        &self,
        _: WindowId,
    ) -> Result<isolation::Identity, isolation::IdentityError> {
        Err(isolation::IdentityError::Read(
            "Window identity is unavailable on this system.".into(),
        ))
    }
    fn preflight_isolation(
        &mut self,
        id: WindowId,
    ) -> Result<(isolation::Identity, Rect), isolation::IdentityError> {
        let identity = self.isolation_identity(id)?;
        let (resolved, frame) = self
            .resolve_isolation(&identity)?
            .ok_or_else(|| identity.refusal("The window closed."))?;
        if resolved != id {
            return Err(identity.refusal("The window identity changed during preflight."));
        }
        Ok((identity, frame))
    }
    fn resolve_isolation(
        &mut self,
        _: &isolation::Identity,
    ) -> Result<Option<(WindowId, Rect)>, isolation::IdentityError> {
        Err(isolation::IdentityError::Read(
            "Workspace recovery is unavailable on this system.".into(),
        ))
    }
    fn resolve_for_recovery(
        &mut self,
        identity: &isolation::Identity,
    ) -> Result<Option<(WindowId, Rect)>, isolation::IdentityError> {
        self.resolve_isolation(identity)
    }
    fn isolation_window_open(&mut self, identity: &isolation::Identity) -> bool {
        !matches!(self.resolve_isolation(identity), Ok(None))
    }
    fn isolation_window_visible(&self, _: &isolation::Identity, _: &isolation::Topology) -> bool {
        false
    }
    fn tab_changes(&self) -> Vec<isolation::TabChange> {
        Vec::new()
    }
    fn tab_changes_saved(&mut self) {}
    fn tabs_in_place_of(&mut self, _: &[isolation::ParkedWindow]) -> Vec<isolation::TabChange> {
        Vec::new()
    }
    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        self.apply(moves);
        Ok(())
    }
    fn gliding(&self) -> BTreeSet<WindowId> {
        BTreeSet::new()
    }
    /// Ends the glides under way, with these windows on their tiles.
    fn land_glides(&mut self, moves: &[Move]) {
        self.apply(moves);
    }
    /// Windows filling their whole monitor without a frame, from the last
    /// `windows` scan.
    fn covering(&self) -> BTreeSet<WindowId> {
        BTreeSet::new()
    }
    fn resized_by_hand(&self) -> Option<BTreeSet<WindowId>> {
        None
    }
    fn unshown(&self) -> BTreeSet<WindowId> {
        BTreeSet::new()
    }
    fn finished_glides(&mut self) -> Vec<(WindowId, Rect)> {
        Vec::new()
    }
    fn apply(&mut self, moves: &[Move]);
    fn layout_change(&self) -> Option<crate::highlight::LayoutChange> {
        None
    }
    fn apply_animated(&mut self, moves: &[Move], _animation: &animation::AnimationConfig) {
        self.apply(moves);
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
struct Unsupported;

#[cfg(not(any(target_os = "macos", windows)))]
impl Desktop for Unsupported {
    fn support(&self) -> Support {
        Support::NONE
    }
    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        Err("Tiling is unsupported in this session.".into())
    }
    fn apply(&mut self, _: &[Move]) {}
}

pub fn system_desktop(app: &tauri::AppHandle) -> Box<dyn Desktop> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::AxDesktop::new(app.clone()))
    }
    #[cfg(windows)]
    {
        Box::new(win32_desktop::Win32Desktop::with_app(app.clone()))
    }
    #[cfg(target_os = "linux")]
    if x11_desktop::x11_session() {
        x11_glide::follow_reduced_motion(app);
        return Box::new(x11_desktop::X11Desktop::with_app(app.clone()));
    }
    #[cfg(target_os = "linux")]
    if crate::wayland::manages() {
        return Box::new(crate::wayland::desktop::WaylandDesktop::with_app(
            app.clone(),
        ));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = app;
        Box::new(Unsupported)
    }
}

pub fn system_support() -> Support {
    #[cfg(target_os = "macos")]
    let support = Support::ALL;
    #[cfg(windows)]
    let support = win32_desktop::Win32Desktop::new().support();
    #[cfg(target_os = "linux")]
    let support = if x11_desktop::x11_session() {
        x11_desktop::X11Desktop::new().support()
    } else if crate::wayland::manages() {
        crate::wayland::desktop::SUPPORT
    } else {
        Unsupported.support()
    };
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    let support = Unsupported.support();
    support.managed()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Tick { active: bool },
    Restore,
}

pub struct Tiler {
    pub(crate) restart: restart::Restart,
    engine: Engine,
    desktop: Box<dyn Desktop>,
    active: bool,
    pub(crate) observed: Vec<Observed>,
    tiled_now: Vec<WindowId>,
    parked_frames: BTreeMap<WindowId, (Rect, Rect)>,
    may_return: BTreeSet<WindowId>,
    out_of_place: BTreeMap<WindowId, OutOfPlace>,
    hides_again: bool,
    settled_until: Option<std::time::Instant>,
    returning: Option<Returning>,
    tick_focus: Option<Option<WindowId>>,
    pointer: pointer::Follow,
    hover: pointer::Hover,
    titles: std::sync::Mutex<title_latch::TitleLatch>,
    dialog_rules: DialogRules,
    key_display: Option<KeyDisplay>,
    opening: Option<KeyDisplay>,
    unlisted: BTreeMap<WindowId, Option<std::time::Instant>>,
    returned: Option<WindowId>,
    focus_layout_fresh: Option<String>,
    float_raises: float_order::FloatRaises,
}

/// A display with no window to focus that a key stepped onto. Keys act on it
/// until a window takes focus or the pointer moves.
#[derive(Clone, Debug, PartialEq, Eq)]
struct KeyDisplay {
    display: String,
    focus: Option<WindowId>,
    pointer: Option<(i32, i32)>,
}

const RETURN_FOCUS: std::time::Duration = std::time::Duration::from_secs(1);

/// Stands in for the focused window when a key leaves a display with none.
const NO_WINDOW: WindowId = WindowId::MAX;

/// What a window key reports when no window has focus.
pub(crate) const NO_FOCUSED_WINDOW: &str = "No eligible focused window.";

#[derive(Clone, Copy)]
enum Returning {
    Away,
    Until(std::time::Instant),
}

#[derive(Clone, Copy)]
enum OutOfPlace {
    Since(std::time::Instant),
    Thumbnail,
}

enum NoFocus {
    Refused(String),
    Unsettled(String),
    Unmanaged(String),
}

const RETURNING: &str = "Your windows are still coming back. Try again in a moment.";

pub(crate) fn windows_returning(error: &str) -> bool {
    error == RETURNING
}

const RETURN_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const HIDE_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);
const FOCUS_WAIT: std::time::Duration = std::time::Duration::from_millis(250);
const FOCUS_RETRY: std::time::Duration = std::time::Duration::from_millis(20);
const SETTLED_SAMPLE: std::time::Duration = std::time::Duration::from_millis(250);

impl Tiler {
    pub fn new(desktop: Box<dyn Desktop>) -> Self {
        Self {
            restart: restart::Restart::default(),
            engine: Engine::on(&*desktop),
            desktop,
            active: false,
            observed: Vec::new(),
            tiled_now: Vec::new(),
            parked_frames: BTreeMap::new(),
            may_return: BTreeSet::new(),
            out_of_place: BTreeMap::new(),
            hides_again: true,
            settled_until: None,
            returning: None,
            tick_focus: None,
            pointer: pointer::Follow::default(),
            hover: pointer::Hover::default(),
            titles: std::sync::Mutex::default(),
            dialog_rules: DialogRules::default(),
            key_display: None,
            opening: None,
            unlisted: BTreeMap::new(),
            returned: None,
            focus_layout_fresh: None,
            float_raises: float_order::FloatRaises::default(),
        }
    }

    pub(crate) fn tick_focus(&self) -> Option<Option<WindowId>> {
        self.tick_focus
            .map(|focus| focus.filter(|id| !self.engine.parked.contains(id)))
    }

    pub(crate) fn away(&mut self) -> bool {
        let away = self.desktop.away();
        if away {
            self.returning = Some(Returning::Away);
            self.settled_until = None;
        }
        away
    }

    fn still_returning(&mut self, windows: &[Observed]) -> bool {
        let now = std::time::Instant::now();
        let until = match self.returning {
            None => return false,
            Some(Returning::Until(until)) => until,
            Some(Returning::Away) => {
                let until = now + RETURN_WAIT;
                self.returning = Some(Returning::Until(until));
                until
            }
        };
        let stale = self.desktop.stale();
        let missing = |id: &WindowId| {
            !self.engine.parked.contains(id)
                && (stale.contains(id)
                    || (!windows.iter().any(|window| window.id == *id)
                        && self.desktop.still_open(*id)))
        };
        if now < until && self.engine.windows.keys().any(missing) {
            return true;
        }
        self.returning = None;
        self.engine.invalidate();
        for window in windows {
            if let Some(tracked) = self.engine.windows.get_mut(&window.id) {
                tracked.last = window.frame;
            }
        }
        false
    }

    pub(crate) fn check_returned(&mut self) -> Result<(), String> {
        if self.returning.is_none() {
            return Ok(());
        }
        if self.away() {
            return Err(RETURNING.into());
        }
        let windows = self.desktop.reread_windows()?;
        let windows = self.logical_windows(windows)?;
        if self.still_returning(&windows) {
            return Err(RETURNING.into());
        }
        Ok(())
    }

    pub(crate) fn workspace_mode(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
    ) -> tree::Mode {
        self.engine.current_mode(screens, config, key)
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn workspace_zone_name(
        &self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
    ) -> String {
        self.engine.zone_layout_for(screens, config, key).name
    }

    pub(crate) fn take_zone_placement_changed(&mut self) -> bool {
        std::mem::take(&mut self.engine.zone_placement_changed)
    }

    pub(crate) fn take_layout_change(&mut self) -> Option<LayoutChange> {
        self.engine.layout_change.take()
    }

    pub(crate) fn has_workspace_mode(&self, key: &str) -> bool {
        self.engine.workspace_modes.contains_key(key)
    }

    fn focused_workspace(&mut self, current: &str) -> String {
        if self.key_display.is_some()
            && let Some(display) = self.key_display().map(str::to_owned)
        {
            return self.engine.desks.tree_for(None, &display);
        }
        self.focused()
            .and_then(|id| self.engine.desks.members.get(&id))
            .filter(|key| self.engine.desks.shown(key))
            .map_or(current, String::as_str)
            .to_owned()
    }

    pub(crate) fn cycle_workspace_mode(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        current: &str,
    ) -> Result<(), String> {
        let key = self.focused_workspace(current);
        let current = self.engine.current_mode(screens, config, &key);
        self.record_named(&key, "Cycle Workspace layout", screens, |tiler| {
            tiler.set_shown_mode(screens, config, &key, config.next_layout(current))
        })
    }

    pub(crate) fn choose_workspace_mode(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        current: &str,
        mode: tree::Mode,
    ) -> Result<(), String> {
        let key = self.focused_workspace(current);
        self.record_named(&key, history::mode_title(mode), screens, |tiler| {
            tiler.set_shown_mode(screens, config, &key, mode)
        })
    }

    fn set_shown_mode(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        next: tree::Mode,
    ) -> Result<(), String> {
        if next == self.engine.current_mode(screens, config, key) {
            return Ok(());
        }
        self.switch_workspace_mode(screens, config, key, Some(next))
    }

    pub(crate) fn focus_on_display(
        &mut self,
        screen: &Screen,
        screens: &[Screen],
    ) -> Result<(), String> {
        let ids: Vec<WindowId> = self
            .observed
            .iter()
            .filter(|window| self.engine.shows(window.id))
            .filter(|window| display_of(screens, window.frame).is_some_and(|s| s.id == screen.id))
            .map(|window| window.id)
            .collect();
        let id = self
            .desktop
            .frontmost(&ids)
            .or_else(|| ids.first().copied());
        let Some(id) = id else {
            self.step_onto(screen);
            return Ok(());
        };
        self.leave_key_display();
        self.desktop.focus(id)
    }

    pub(crate) fn holds(&self, id: WindowId) -> bool {
        self.engine
            .windows
            .get(&id)
            .is_some_and(|window| window.tree.is_some())
    }

    /// Whether the window is left where it is because its Workspace or display
    /// uses the Float layout.
    fn floats_by_layout(&self, screens: &[Screen], config: &TilingConfig, id: WindowId) -> bool {
        let Some(window) = self.observed.iter().find(|window| window.id == id) else {
            return false;
        };
        let member = self.engine.desks.members.get(&id).map(String::as_str);
        let here = screen_for(screens, window.frame).id.as_str();
        self.engine.floats_by_layout(screens, config, member, here)
    }

    pub(crate) fn floats_window(&self, id: WindowId, config: &TilingConfig) -> bool {
        self.engine.floating_frames.contains_key(&id)
            || self.observed.iter().any(|window| {
                window.id == id
                    && (self.engine.only_floats(window) || config.floats_app(window.app()))
            })
    }

    pub(crate) fn set_workspace_mode(&mut self, key: &str, mode: tree::Mode) -> Result<(), String> {
        if self.restart.pending.is_some() {
            return Err("Wait for the Workspace layout to restore, then try again.".into());
        }
        if !self.engine.desks.is_desk(key) {
            return Err("There is no Workspace with this name.".into());
        }
        self.focus_layout_fresh = None;
        self.engine.set_mode(key, mode);
        Ok(())
    }

    /// Puts `ids` in this order within a Workspace. They trade places among themselves, so its
    /// other windows stay where they are. Returns whether anything moved.
    pub(crate) fn order_windows(&mut self, key: &str, ids: &[WindowId]) -> Result<bool, String> {
        if self.restart.pending.is_some() {
            return Err("Wait for the Workspace layout to restore, then try again.".into());
        }
        if !self.engine.desks.is_desk(key) {
            return Err("There is no Workspace with this name.".into());
        }
        let Some(tree) = self.engine.trees.get_mut(key) else {
            return Ok(false);
        };
        let before = tree.windows();
        tree.reorder_windows(|id| ids.iter().position(|wanted| *wanted == id));
        let moved = tree.windows() != before;
        if moved
            && self
                .engine
                .main_shapes
                .get(key)
                .is_some_and(|shape| main_stack::main_area(tree, shape).is_none())
        {
            self.engine.main_shapes.remove(key);
        }
        Ok(moved)
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn change_workspace_mode(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        mode: Option<tree::Mode>,
    ) -> Result<(), String> {
        let name = history::mode_title(
            mode.unwrap_or_else(|| self.engine.layout_for(screens, config, key)),
        );
        self.record_named(key, name, screens, |tiler| {
            tiler.switch_workspace_mode(screens, config, key, mode)
        })
    }

    fn switch_workspace_mode(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
        key: &str,
        mode: Option<tree::Mode>,
    ) -> Result<(), String> {
        if !self.active || self.restart.pending.is_some() {
            return Err("Wait for the Workspace layout to restore, then try again.".into());
        }
        if !self.engine.desks.is_desk(key) || !self.engine.desks.shown(key) {
            return Err("Switch to this Workspace before changing its layout.".into());
        }
        let windows = self.desktop.windows()?;
        let windows = self.logical_windows(windows)?;
        let next = mode.unwrap_or_else(|| self.engine.layout_for(screens, config, key));
        let previous = self.engine.current_mode(screens, config, key);
        self.engine.set_mode(key, next);
        if mode.is_none() {
            self.engine.workspace_modes.remove(key);
        }
        self.engine
            .record_layout_change(screens, config, key, previous);
        self.engine.focus = self.focused();
        self.finish_action(screens, windows, config);
        Ok(())
    }

    pub(crate) fn identify(&mut self, pid: i32, window: &WindowHandle) -> Result<WindowId, String> {
        self.desktop.identify(pid, window)
    }

    pub(crate) fn front_app_name(&self, bundle_id: &str) -> Option<String> {
        self.desktop.front_app_name(bundle_id)
    }

    pub(crate) fn desktop(&mut self) -> &mut dyn Desktop {
        &mut *self.desktop
    }

    pub(crate) fn set_parked(&mut self, isolation: &isolation::Isolation) {
        let parked = isolation.parked_ids();
        if parked != self.engine.parked {
            self.settled_until = None;
            self.focus_layout_fresh = None;
        }
        self.engine.parked = parked;
        self.parked_frames = self
            .engine
            .parked
            .iter()
            .filter_map(|&id| Some((id, isolation.parked_geometry(id)?)))
            .collect();
        self.may_return.clone_from(isolation.kept());
        self.out_of_place
            .retain(|id, _| self.parked_frames.contains_key(id));
        self.hides_again = !isolation.needs_recovery();
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn expect_revealed(&mut self, id: WindowId) {
        self.parked_frames.remove(&id);
    }

    fn logical_windows(&mut self, mut windows: Vec<Observed>) -> Result<Vec<Observed>, String> {
        // Rules see the title a window had in its first 2 seconds.
        let existing = self.desktop.known_ids();
        self.titles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .apply(&mut windows, existing.as_ref(), std::time::Instant::now());
        if self.parked_frames.is_empty() {
            return Ok(windows);
        }
        let stale = self.desktop.stale();
        let parks = self.desktop.hiding() == Hiding::Park;
        let mut topology = None;
        let mut returned = Vec::new();
        for window in &mut windows {
            if let Some((logical, parked)) = self.parked_frames.get(&window.id) {
                if parks && !stale.contains(&window.id) && window.frame != *parked {
                    let hidden = topology
                        .get_or_insert_with(|| self.desktop.isolation_topology().ok())
                        .as_ref()
                        .is_some_and(|topology| isolation::hidden(window.frame, topology));
                    if !hidden && self.may_return.contains(&window.id) {
                        continue;
                    }
                    if !hidden {
                        let small = window.frame.width * 2 < parked.width
                            && window.frame.height * 2 < parked.height;
                        returned.push((
                            Move {
                                id: window.id,
                                frame: *parked,
                            },
                            small,
                        ));
                    }
                }
                window.frame = *logical;
            }
        }
        self.out_of_place
            .retain(|id, _| returned.iter().any(|(window, _)| window.id == *id));
        if !returned.is_empty() {
            self.hide_again(&returned, topology.flatten().as_ref())?;
        }
        Ok(windows)
    }

    fn hide_again(
        &mut self,
        returned: &[(Move, bool)],
        topology: Option<&isolation::Topology>,
    ) -> Result<(), String> {
        let can_hide = self.hides_again
            && topology.is_some_and(|topology| {
                returned
                    .iter()
                    .all(|(window, _)| isolation::hidden(window.frame, topology))
            });
        let now = std::time::Instant::now();
        let mut stage_manager = None;
        let mut moves = Vec::new();
        for (window, small) in returned {
            let place = self
                .out_of_place
                .entry(window.id)
                .or_insert(OutOfPlace::Since(now));
            let mut thumbnail =
                || *small && *stage_manager.get_or_insert_with(|| self.desktop.stage_manager());
            if matches!(place, OutOfPlace::Thumbnail) && !thumbnail() {
                *place = OutOfPlace::Since(now);
            }
            match *place {
                OutOfPlace::Thumbnail if can_hide => {}
                OutOfPlace::Since(since) if can_hide && now - since < HIDE_AGAIN => {
                    moves.push(*window);
                }
                OutOfPlace::Since(_) if can_hide && thumbnail() => {
                    *place = OutOfPlace::Thumbnail;
                }
                _ => return Err("Could not confirm the parked windows' current frames.".into()),
            }
        }
        if !moves.is_empty() {
            self.settled_until = None;
            let _ = self.desktop.place(&moves);
        }
        Ok(())
    }

    pub(crate) fn ready_for_isolation(&self) -> bool {
        self.active && self.engine.config.is_some()
    }

    pub(crate) fn isolation_candidates(
        &self,
        config: &TilingConfig,
        screens: &[Screen],
    ) -> Vec<Observed> {
        let full_screen = self.desktop.full_screen_outside_layout();
        let at_home = full_screen.iter().filter(|window| {
            let desks = &self.engine.desks;
            let home = desks
                .members
                .get(&window.id)
                .and_then(|desk| desks.displays.get(desk));
            home.is_some_and(|home| {
                display_of(screens, window.frame).is_some_and(|screen| screen.id == *home)
            })
        });
        self.observed
            .iter()
            .chain(at_home)
            .filter(|window| {
                !self.engine.is_excluded(window, config) && !self.engine.is_overlay(window, config)
            })
            .cloned()
            .collect()
    }

    pub(crate) fn with_full_screen(&self) -> std::borrow::Cow<'_, [Observed]> {
        let full_screen = self.desktop.full_screen_outside_layout();
        if full_screen.is_empty() {
            std::borrow::Cow::Borrowed(&self.observed)
        } else {
            std::borrow::Cow::Owned([&self.observed[..], &full_screen].concat())
        }
    }

    pub(crate) fn focused_full_screen(&self) -> Option<WindowId> {
        self.desktop
            .focused_full_screen()
            .filter(|id| !self.engine.parked.contains(id))
    }

    pub(crate) fn managed_observed(&self, config: &TilingConfig) -> Vec<Observed> {
        self.observed
            .iter()
            .filter(|window| !self.engine.is_excluded(window, config))
            .cloned()
            .collect()
    }

    pub(crate) fn release_window(&mut self, screens: &[Screen], id: WindowId) {
        self.focus_layout_fresh = None;
        self.engine.release_window(screens, id);
        self.desktop.release(Some(&[id]));
    }

    fn keep_managed(&mut self, windows: &[Observed], config: &TilingConfig) {
        let (left, managed): (Vec<_>, Vec<_>) = windows
            .iter()
            .partition(|window| self.engine.is_excluded(window, config));
        let ids = |windows: Vec<&Observed>| windows.iter().map(|w| w.id).collect::<Vec<_>>();
        self.desktop.keep(&ids(managed));
        self.desktop.leave_out(&ids(left));
    }

    pub(crate) fn capture_order(&self) -> Vec<(WindowId, String, usize)> {
        let stale = self.desktop.stale();
        self.engine
            .trees
            .iter()
            .filter(|(desk, _)| self.engine.desks.is_desk(desk))
            .flat_map(|(desk, tree)| {
                tree.windows()
                    .into_iter()
                    .enumerate()
                    .filter(|(_, id)| {
                        self.engine.desks.members.get(id) == Some(desk)
                            && self.observed.iter().any(|window| window.id == *id)
                            && !stale.contains(id)
                    })
                    .map(|(order, id)| (id, desk.clone(), order))
            })
            .collect()
    }

    pub(crate) fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.desktop.window_handles()
    }

    pub(crate) fn capture_windows(&self) -> Vec<(WindowHandle, String, usize)> {
        let order = self.capture_order();
        self.desktop
            .window_handles()
            .into_iter()
            .filter_map(|(id, window)| {
                let (_, desk, index) = order.iter().find(|(candidate, _, _)| *candidate == id)?;
                Some((window, desk.clone(), *index))
            })
            .collect()
    }

    pub(crate) fn rename_desk(&mut self, old: &str, new: &str) {
        if old != new {
            self.focus_layout_fresh = None;
            self.engine.rename_desk(old, new);
            self.restart.rename(old, new);
        }
    }

    pub(crate) fn window_apps(&self) -> Vec<(WindowId, String)> {
        let engine = &self.engine;
        let name = |id: WindowId| {
            engine
                .apps
                .get(&id)
                .map(|app| app.name.to_string())
                .or_else(|| {
                    self.observed
                        .iter()
                        .find(|window| window.id == id)
                        .map(|window| window.app_name.to_string())
                })
                .unwrap_or_default()
        };
        let mut listed = BTreeSet::new();
        let mut apps = Vec::new();
        let rest: BTreeSet<WindowId> = engine
            .apps
            .keys()
            .copied()
            .chain(self.observed.iter().map(|window| window.id))
            .collect();
        for id in engine
            .trees
            .values()
            .flat_map(Container::windows)
            .chain(rest)
        {
            if listed.insert(id) {
                apps.push((id, name(id)));
            }
        }
        apps
    }

    /// Each window's zone, Scrolling column width and floating frame, for reopen memory.
    pub(crate) fn shapes(&self, screens: &[Screen]) -> BTreeMap<WindowId, Shape> {
        self.engine
            .windows
            .keys()
            .map(|&id| (id, self.engine.shape_of(id, screens)))
            .filter(|(_, shape)| !shape.is_empty())
            .collect()
    }

    /// Hands the engine reopen memory, which it looks each new window up in
    /// the first time it sees it, so the window's first layout already puts it
    /// in its zone, column width or floating frame. A rule's size comes first.
    pub(crate) fn set_recall(&mut self, recall: Option<Arc<dyn Recall>>) {
        self.engine.recalling = Recalling(recall);
    }

    pub(crate) fn zone_windows(&self, key: &str) -> Option<Vec<(WindowId, &str)>> {
        let tree = self.engine.trees.get(key)?;
        if tree.mode != tree::Mode::Zones {
            return None;
        }
        let assigned = self.engine.zone_assignments.get(key)?;
        let mut windows = tree.windows();
        let focused = self.engine.tree_focus.get(key).copied();
        windows.sort_by_key(|id| Some(*id) != focused);
        Some(
            windows
                .into_iter()
                .filter_map(|id| Some((id, assigned.get(&id)?.as_str())))
                .collect(),
        )
    }

    pub fn set_desks(&mut self, mut desks: DeskView) {
        self.forget_history_of_gone(&desks);
        for (id, desk) in &self.engine.reassigned {
            desks.members.insert(*id, desk.clone());
        }
        if self.focus_layout_fresh.is_some() && self.engine.desks != desks {
            self.focus_layout_fresh = None;
        }
        self.engine.desks = desks;
    }

    pub(crate) fn take_reassigned(&mut self) -> BTreeMap<WindowId, String> {
        std::mem::take(&mut self.engine.reassigned)
    }

    /// Takes the windows whose Workspace a restart restored since the last call.
    pub(crate) fn take_restored(&mut self) -> BTreeSet<WindowId> {
        std::mem::take(&mut self.engine.restored)
    }

    pub(crate) fn just_tiled(&self, id: WindowId) -> bool {
        self.tiled_now.binary_search(&id).is_ok()
    }

    fn record_tiles(&mut self, moves: &[Move]) {
        debug_assert!(moves.is_sorted_by_key(|m| m.id));
        self.tiled_now.clear();
        self.tiled_now.extend(moves.iter().map(|m| m.id));
    }

    pub(crate) fn tiled(&self) -> usize {
        self.engine.tiled()
    }

    pub fn retile(
        &mut self,
        screens: &[Screen],
        config: Option<&TilingConfig>,
    ) -> Result<(), String> {
        self.retile_with_focus(screens, config, None)
    }

    pub(crate) fn retile_with_focus(
        &mut self,
        screens: &[Screen],
        config: Option<&TilingConfig>,
        focus: Option<Option<WindowId>>,
    ) -> Result<(), String> {
        if !self.active {
            return Ok(());
        }
        let held;
        let config = match config {
            Some(config) => config,
            None => match self.engine.config.clone() {
                Some(config) => {
                    held = config;
                    &held
                }
                None => return Ok(()),
            },
        };
        let windows = self.desktop.windows()?;
        let windows = self.logical_windows(windows)?;
        self.retile_windows_with_focus(screens, windows, config, focus);
        Ok(())
    }

    pub(crate) fn retile_sampled_with_focus(
        &mut self,
        screens: &[Screen],
        config: Option<&TilingConfig>,
        focus: Option<Option<WindowId>>,
    ) -> Result<(), String> {
        if !self.desktop.fresh_isolation_snapshot() || !self.desktop.stale().is_empty() {
            return self.retile_with_focus(screens, config, focus);
        }
        let Some(config) = config
            .cloned()
            .or_else(|| self.engine.config.clone())
            .filter(|_| self.active)
        else {
            return Ok(());
        };
        let windows = std::mem::take(&mut self.observed);
        self.retile_windows_with_focus(screens, windows, &config, focus);
        Ok(())
    }

    fn retile_windows_with_focus(
        &mut self,
        screens: &[Screen],
        windows: Vec<Observed>,
        config: &TilingConfig,
        focus: Option<Option<WindowId>>,
    ) {
        self.focus_layout_fresh = None;
        self.engine.focus = focus.unwrap_or_else(|| self.focused());
        self.engine.gliding = self.desktop.gliding();
        self.engine.covering = self.desktop.covering();
        self.engine.by_hand = self.desktop.resized_by_hand();
        self.engine.unshown = self.desktop.unshown();
        self.engine.alive = self.desktop.known_ids().unwrap_or_default();
        self.engine.finished = self.desktop.finished_glides();
        let moves = self.engine.step(screens, &windows, config);
        self.desktop.apply(&moves);
        self.raise_centre();
        let mut remaining = windows.iter();
        let in_place = moves.iter().all(|movement| {
            let matches =
                |window: &Observed| window.id == movement.id && window.frame == movement.frame;
            remaining.any(matches) || windows.iter().any(matches)
        });
        self.settled_until = (in_place && self.desktop.stale().is_empty())
            .then(|| std::time::Instant::now() + SETTLED_SAMPLE);
        self.record_tiles(&moves);
        self.observed = windows;
    }

    fn settled_sample(&mut self) -> Option<Vec<Observed>> {
        self.settled_until
            .take()
            .filter(|until| std::time::Instant::now() < *until)
            .map(|_| self.observed.clone())
    }

    pub(crate) fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        self.desktop.known_ids()
    }

    pub(crate) fn set_overlay(&mut self, overlay: &str) {
        if self.engine.overlay != overlay {
            self.focus_layout_fresh = None;
            self.engine.overlay = overlay.to_owned();
        }
        self.desktop.set_overlay(overlay);
    }

    /// Hands the window list the rules that float dialogs, when they changed.
    pub(crate) fn set_dialog_rules(&mut self, config: &TilingConfig) {
        if !self.dialog_rules.same_as(config) {
            self.focus_layout_fresh = None;
            self.dialog_rules = DialogRules::from_config(config);
            self.desktop.set_dialog_rules(self.dialog_rules.clone());
        }
    }

    pub(crate) fn has_placements(&self) -> bool {
        !self.engine.placed.is_empty()
    }

    pub(crate) fn collect_stranded(
        &mut self,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        if screens.is_empty() {
            return Err("No display is available for recovery.".into());
        }
        for w in self.desktop.windows()? {
            if config.excludes(w.app()) {
                continue;
            }
            let (x, y) = w.frame.centre();
            if !screens.iter().any(|s| s.work_area.contains(x, y)) {
                self.engine.remember(&w);
                self.engine.placed.insert(w.id);
            }
        }
        Ok(())
    }

    pub(crate) fn sample_every_app(&mut self) -> Result<(), String> {
        self.finish_glides();
        let windows = self.desktop.complete_windows()?;
        self.observed = self.logical_windows(windows)?;
        Ok(())
    }

    pub(crate) fn sample(&mut self) -> Result<Option<WindowId>, String> {
        let windows = self.desktop.windows()?;
        self.observed = self.logical_windows(windows)?;
        Ok(self.focused())
    }

    pub(crate) fn follow_pointer(
        &mut self,
        mode: pointer::FollowsFocus,
        focus: Option<pointer::Focus>,
        screens: &[Screen],
    ) -> Option<(i32, i32)> {
        let seen = pointer::Seen {
            focus,
            screens,
            windows: &self.observed,
        };
        let desktop = &self.desktop;
        let target = self.pointer.step(
            mode,
            &seen,
            |id| desktop.live_frame(id).ok(),
            || desktop.pointer(),
            || desktop.button_down(),
            std::time::Instant::now(),
        )?;
        desktop.pointer_moves().ok()?;
        let stepped = self.key_display().is_some();
        if let Err(error) = self.desktop.move_pointer(target) {
            eprintln!("Nimble could not move the pointer. {error}");
            return None;
        }
        self.hover.settle(Some(target));
        if stepped && let Some(key) = &mut self.key_display {
            key.pointer = self.desktop.pointer();
        }
        Some(target)
    }

    pub(crate) fn hovers(&self) -> bool {
        self.desktop.focus_follows_pointer()
    }

    /// Only windows on a shown Workspace can take focus or cover another:
    /// on Windows and X11 a hidden Workspace's windows stay listed, minimised
    /// where they were.
    pub(crate) fn refresh_hover(&mut self, screens: &[Screen]) {
        let engine = &self.engine;
        self.hover
            .refresh_shown(screens, &self.observed, |window| engine.shows(window.id));
    }

    /// Reads the pointer once and focuses the window it crossed into once it
    /// has stayed there for the wait.
    pub(crate) fn hover(
        &mut self,
        config: &pointer::PointerConfig,
        holds: pointer::Holds,
        now: std::time::Instant,
    ) -> Option<WindowId> {
        let focused = self.engine.focus;
        let (key_down, pointer, button) = self.desktop.hover_input();
        self.hover.keys_seen(key_down, now);
        if let Some(at) = pointer {
            self.hover.moved(at, false, focused, now);
        }
        if !self.hover.waiting() {
            return None;
        }
        let seen = self
            .hover
            .at()
            .map(|at| self.desktop.pointer_holds(at))
            .unwrap_or_default();
        let holds = pointer::Holds {
            button: holds.button || button.unwrap_or_else(|| self.desktop.button_down()),
            key: holds.key || seen.key,
            surface: holds.surface || seen.surface,
        };
        let at = self.hover.at();
        let desktop = &self.desktop;
        let covers = |id| at.is_some_and(|at| desktop.covered(at, id));
        let id = self.hover.due(config.wait(), holds, covers, focused, now)?;
        self.pointer.pointer_caused(now);
        if let Err(error) = self.desktop.focus(id) {
            eprintln!("Nimble could not focus the window under the pointer. {error}");
            return None;
        }
        Some(id)
    }

    pub(crate) fn key_pressed(&mut self) {
        self.hover.key_pressed(std::time::Instant::now());
    }

    pub(crate) fn pointer_caused(&mut self) {
        self.pointer.pointer_caused(std::time::Instant::now());
    }

    pub(crate) fn nimble_focused(&mut self, focus: Option<pointer::Focus>) {
        self.pointer
            .nimble_focused(focus, std::time::Instant::now());
    }

    pub(crate) fn engine_focus(&self) -> Option<WindowId> {
        self.engine.focus
    }

    pub(crate) fn focused(&self) -> Option<WindowId> {
        self.desktop
            .focused()
            .ok()
            .filter(|id| !self.engine.parked.contains(id))
    }

    pub(crate) fn focused_unlisted(&self) -> Option<Observed> {
        self.desktop.focused_unlisted()
    }

    pub(crate) fn focused_excluded(&self, config: &TilingConfig) -> Option<&Observed> {
        let id = self.focused()?;
        self.observed
            .iter()
            .find(|window| window.id == id)
            .filter(|window| config.excludes(window.app()))
    }

    pub(crate) fn drop_zone_now(&self) -> Option<(Rect, dropzone::Zone, dropzone::OverlayOrder)> {
        use dropzone::OverlayOrder;
        let drop = self.drag_at(self.desktop.pointer()?)?;
        let hit = drop.hit?;
        let order = match (
            self.desktop.window_number(drop.id),
            self.desktop.window_number(hit.target),
        ) {
            (Some(_), Some(target))
                if self.desktop.frontmost(&[drop.id, hit.target]) == Some(hit.target) =>
            {
                OverlayOrder::Above(target)
            }
            (Some(dragged), _) => OverlayOrder::Below(dragged),
            (None, Some(target)) => OverlayOrder::Above(target),
            (None, None) => OverlayOrder::Front,
        };
        Some((hit.rect, hit.zone, order))
    }

    pub(crate) fn held_newcomers(&self) -> BTreeSet<WindowId> {
        if !self.active || !self.desktop.button_down() {
            return BTreeSet::new();
        }
        self.observed
            .iter()
            .map(|window| window.id)
            .filter(|id| !self.engine.seen.contains(id))
            .collect()
    }

    pub(crate) fn unshown(&self) -> BTreeSet<WindowId> {
        if self.active {
            self.desktop.unshown()
        } else {
            BTreeSet::new()
        }
    }

    /// Whether the user holds a tiled window. On the first pickup, with the
    /// displays known, it keeps every Workspace as it was for the drop's step.
    pub fn track_drag(&mut self, moved: Option<&WindowHandle>, screens: Option<&[Screen]>) -> bool {
        if !self.active || !self.desktop.support().drag {
            return false;
        }
        if self.engine.held_move.is_some() {
            return true;
        }
        let moved = moved.and_then(|moved| {
            self.desktop
                .window_handles()
                .into_iter()
                .find_map(|(id, window)| (window == *moved).then_some(id))
        });
        let focused = self.desktop.focused().ok().filter(|id| Some(*id) != moved);
        let mut track = |id| {
            self.engine.drag_target(id).is_some()
                && self
                    .desktop
                    .drag_frame(id)
                    .is_some_and(|frame| self.engine.track_drag(id, frame))
        };
        let held = moved.is_some_and(&mut track) || focused.is_some_and(track);
        if held {
            self.focus_layout_fresh = None;
            if let Some(screens) = screens {
                self.engine.pick_up(screens);
            }
        }
        held
    }

    fn drag_at(&self, point: (i32, i32)) -> Option<Drop> {
        let id = self
            .engine
            .held_move
            .or_else(|| self.desktop.focused().ok())?;
        self.engine
            .drag_at(id, self.desktop.drag_frame(id)?, point, |windows| {
                self.desktop.frontmost(windows)
            })
    }

    #[cfg(test)]
    pub(crate) fn record_drop(&mut self, point: Option<(i32, i32)>) {
        self.engine.dropped = point.and_then(|point| self.drag_at(point));
        self.engine.held_move = None;
    }

    pub(crate) fn finish_drag(
        &mut self,
        screens: &[Screen],
        modifiers: zones::Modifiers,
        previewed_zones: bool,
    ) {
        self.focus_layout_fresh = None;
        let point = self.desktop.pointer();
        let held = self.zone_key_held(modifiers);
        self.engine.dropped = (self.active && self.desktop.support().drag)
            .then(|| {
                let point = point?;
                let mut drop = self.drag_at(point)?;
                if held || previewed_zones {
                    drop.hit = None;
                    drop.gesture = if held {
                        self.engine
                            .config
                            .as_ref()
                            .and_then(|config| self.engine.targets(drop.id, screens, config, point))
                            .and_then(|targets| targets.placement)
                            .map_or(placement::Gesture::Cancel, placement::Gesture::Place)
                    } else {
                        placement::Gesture::Cancel
                    };
                }
                Some(drop)
            })
            .flatten();
        self.engine.held_move = None;
        self.engine.begin_drop(screens);
    }

    pub(crate) fn focus(&self, id: WindowId) -> Result<(), String> {
        self.desktop.focus(id)
    }

    pub(crate) fn leave_hidden_focus(&self) {
        if self.focused().is_none() {
            self.desktop.focus_desktop();
        }
    }

    pub(crate) fn raise_for_switch(&self, ids: &[WindowId], focus: Option<WindowId>) {
        self.desktop.raise_windows(ids, focus);
    }

    pub(crate) fn record_transfers(&mut self, moves: &[Move]) {
        for m in moves {
            if let Some(w) = self.observed.iter().find(|w| w.id == m.id) {
                self.engine.remember(w);
                self.engine.placed.insert(w.id);
                self.engine.moved_between_desks(w.id);
                if let Some(tracked) = self.engine.windows.get_mut(&w.id) {
                    tracked.last = m.frame;
                }
            }
        }
    }

    pub(crate) fn place(&mut self, moves: &[Move], screens: &[Screen]) -> Result<(), String> {
        if moves.is_empty() {
            return Ok(());
        }
        self.settled_until = None;
        self.focus_layout_fresh = None;
        self.record_transfers(moves);
        self.desktop.place(moves)?;
        let after = self.desktop.windows()?;
        match unplaced(screens, moves, &after, &self.desktop.stale()).len() {
            0 => Ok(()),
            1 => Err("A window did not reach its display.".into()),
            n => Err(format!("{n} windows did not reach their display.")),
        }
    }

    pub(crate) fn acknowledge_placement(&mut self, id: WindowId) {
        if let Some(window) = self.observed.iter().find(|w| w.id == id) {
            if self
                .engine
                .config
                .as_ref()
                .is_some_and(|config| self.engine.is_excluded(window, config))
            {
                return;
            }
            self.engine.remember(window);
            self.engine.placed.insert(id);
        }
        if let Some(tracked) = self.engine.windows.get_mut(&id) {
            tracked.float_moved = false;
            match self.desktop.live_frame(id) {
                Ok(frame) => {
                    tracked.last = frame;
                    tracked.send_to(frame);
                    tracked.settled = true;
                    let is_ordinary_float = tracked.tree.is_none()
                        && self.observed.iter().find(|w| w.id == id).is_some_and(|w| {
                            self.engine
                                .config
                                .as_ref()
                                .is_none_or(|config| !self.engine.is_overlay(w, config))
                        });
                    if is_ordinary_float {
                        self.engine.floating_frames.insert(id, frame);
                    }
                }
                Err(_) => {
                    tracked.unsettle();
                }
            }
        }
    }

    pub(crate) fn undo(&mut self, moves: &[Move]) -> Result<(), String> {
        self.settled_until = None;
        self.focus_layout_fresh = None;
        let old = moves
            .iter()
            .filter_map(|m| {
                self.observed.iter().find(|w| w.id == m.id).map(|w| Move {
                    id: w.id,
                    frame: w.frame,
                })
            })
            .collect::<Vec<_>>();
        for m in &old {
            if let Some(tracked) = self.engine.windows.get_mut(&m.id) {
                tracked.last = m.frame;
                tracked.float_moved = false;
            }
        }
        self.desktop.place(&old)
    }

    fn action_focus(
        &self,
        observed: &[Observed],
        config: &TilingConfig,
    ) -> Result<Observed, NoFocus> {
        let id = match self.desktop.focused() {
            Ok(id) => id,
            Err(error) => {
                let front = self.desktop.focused_window_app();
                if let Some(app) = &front
                    && config.excludes(app.app())
                {
                    let name = app
                        .name
                        .as_deref()
                        .or(app.bundle_id.as_deref())
                        .unwrap_or("This app");
                    return Err(NoFocus::Refused(format!("{name} is excluded.")));
                }
                let unmanaged = match front {
                    Some(app) => app.window.is_none(),
                    None => self.desktop.reports_no_active_window(),
                };
                if unmanaged {
                    return Err(NoFocus::Unmanaged(error));
                }
                return Err(NoFocus::Unsettled(error));
            }
        };
        let ineligible = || "Focus an eligible visible window first.".to_owned();
        if self.engine.parked.contains(&id) {
            return Err(NoFocus::Refused(ineligible()));
        }
        let Some(focused_window) = observed.iter().find(|window| window.id == id) else {
            return Err(if self.desktop.reports_no_active_window() {
                NoFocus::Unmanaged(ineligible())
            } else {
                NoFocus::Unsettled(ineligible())
            });
        };
        if self.engine.is_excluded(focused_window, config) {
            return Err(NoFocus::Refused(format!(
                "{} is excluded.",
                focused_window.app_name
            )));
        }
        Ok(focused_window.clone())
    }

    fn tiled_under(
        &self,
        focused: &Observed,
        observed: &[Observed],
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Observed> {
        if self.engine.windows.get(&focused.id)?.tree.is_some() {
            return None;
        }
        let screen = display_of(screens, focused.frame)?;
        let key = self
            .engine
            .desks
            .selected
            .get(&screen.id)
            .map_or(screen.id.as_str(), String::as_str);
        let tree = self.engine.trees.get(key)?;
        let stale = self.desktop.stale();
        let last = self.engine.tree_focus.get(key).copied();
        last.filter(|&id| tree.holds(id))
            .into_iter()
            .chain(tree.windows())
            .filter(|id| !self.engine.parked.contains(id) && !stale.contains(id))
            .find_map(|id| {
                observed
                    .iter()
                    .find(|window| window.id == id && !self.engine.is_excluded(window, config))
            })
            .cloned()
    }

    fn remembered_focus(
        &self,
        observed: &[Observed],
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Observed> {
        let pointer = self.desktop.pointer();
        let pointed = screens
            .iter()
            .find(|screen| pointer.is_some_and(|(x, y)| screen.bounds().contains(x, y)));
        let primary = screens.iter().find(|screen| screen.primary);
        let stale = self.desktop.stale();
        pointed.into_iter().chain(primary).find_map(|screen| {
            let key = self
                .engine
                .desks
                .selected
                .get(&screen.id)
                .map_or(screen.id.as_str(), String::as_str);
            let tree = self.engine.trees.get(key)?;
            let open = |id: WindowId| {
                observed.iter().find(|window| {
                    window.id == id
                        && !self.engine.parked.contains(&id)
                        && !stale.contains(&id)
                        && !self.engine.is_excluded(window, config)
                })
            };
            let last = self.engine.tree_focus.get(key).copied();
            if let Some(window) = last.filter(|&id| tree.holds(id)).and_then(open) {
                return Some(window.clone());
            }
            let left: Vec<WindowId> = tree
                .windows()
                .into_iter()
                .filter(|&id| open(id).is_some())
                .collect();
            let next = self
                .desktop
                .frontmost(&left)
                .or_else(|| left.first().copied())?;
            open(next).cloned()
        })
    }

    fn settled_focus(
        &mut self,
        observed: &mut Vec<Observed>,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<Observed, String> {
        let deadline = std::time::Instant::now() + FOCUS_WAIT;
        loop {
            let (error, unmanaged) = match self.action_focus(observed, config) {
                Ok(window) => return Ok(window),
                Err(NoFocus::Refused(error)) => return Err(error),
                Err(NoFocus::Unsettled(error)) => (error, false),
                Err(NoFocus::Unmanaged(error)) => (error, true),
            };
            if std::time::Instant::now() >= deadline {
                if unmanaged && let Some(window) = self.remembered_focus(observed, screens, config)
                {
                    return Ok(window);
                }
                return Err(error);
            }
            std::thread::sleep(FOCUS_RETRY);
            let windows = self.desktop.reread_windows()?;
            *observed = self.logical_windows(windows)?;
        }
    }

    fn apply_moves(&mut self, moves: &[Move], config: &TilingConfig) {
        if !self.desktop.support().animation {
            self.desktop.apply(moves);
        } else if self.engine.strips.moved.is_empty() {
            self.desktop.apply_animated(moves, &config.animation);
        } else {
            let (scrolled, others): (Vec<Move>, Vec<Move>) = moves
                .iter()
                .partition(|movement| self.engine.strips.moved.contains(&movement.id));
            self.desktop.apply_animated(&others, &config.animation);
            self.desktop.apply_animated(
                &scrolled,
                &config.scrolling.animation(config.animation.easing),
            );
        }
        self.raise_centre();
    }

    pub(crate) fn restored_by_user(&mut self) -> Option<WindowId> {
        let returned = self.returned.take();
        if self.desktop.hiding() != Hiding::Minimise {
            return None;
        }
        self.engine
            .parked
            .iter()
            .copied()
            .find(|&id| self.desktop.minimised(id) == Ok(false))
            .or(returned)
    }

    fn note_returned(&mut self, windows: &[Observed]) {
        if self.desktop.hiding() != Hiding::Minimise {
            return;
        }
        let now = std::time::Instant::now();
        let engine = &self.engine;
        let members = &engine.desks.members;
        self.unlisted
            .retain(|id, _| members.contains_key(id) && !engine.parked.contains(id));
        for &id in members.keys().filter(|id| !engine.parked.contains(id)) {
            if !windows.iter().any(|window| window.id == id) {
                self.unlisted.insert(id, None);
            } else if let Some(since) = self.unlisted.get_mut(&id) {
                let since = *since.get_or_insert(now);
                if engine.shows(id) || now.duration_since(since) >= RETURN_FOCUS {
                    self.unlisted.remove(&id);
                }
            }
        }
        self.returned = engine.focus.filter(|id| {
            self.unlisted.get(id).is_some_and(Option::is_some) && self.unlisted.remove(id).is_some()
        });
    }

    fn apply_action_layout(
        &mut self,
        screens: &[Screen],
        observed: &[Observed],
        config: &TilingConfig,
    ) -> Vec<Move> {
        self.focus_layout_fresh = None;
        self.engine.gliding = self.desktop.gliding();
        self.engine.covering = self.desktop.covering();
        self.engine.by_hand = self.desktop.resized_by_hand();
        self.engine.unshown = self.desktop.unshown();
        self.engine.alive = self.desktop.known_ids().unwrap_or_default();
        self.engine.finished = self.desktop.finished_glides();
        let moves = self.engine.step(screens, observed, config);
        self.apply_moves(&moves, config);
        moves
    }

    /// Toggles the layout of the focused window's Workspace, or of `on`'s
    /// when a key stepped onto that empty display.
    fn layout_action(
        &mut self,
        screens: &[Screen],
        mut observed: Vec<Observed>,
        config: &TilingConfig,
        on: Option<&Screen>,
    ) -> Result<(), String> {
        if self.restart.pending.is_some() {
            return Err("Wait for the Workspace layout to restore, then try again.".into());
        }
        let stale = self.desktop.stale();
        if on.is_none() {
            let focused = self.settled_focus(&mut observed, screens, config);
            self.engine.focus = match focused {
                Ok(window) if !stale.contains(&window.id) => Some(window.id),
                Ok(_) if screens.len() == 1 => None,
                Ok(_) => return Err("Focus a tiled window first.".into()),
                Err(_) if screens.len() == 1 => None,
                Err(error) => return Err(error),
            };
        }
        self.apply_action_layout(screens, &observed, config);
        let focused_group = on
            .is_none()
            .then_some(self.engine.focus)
            .flatten()
            .and_then(|id| {
                let key = self.engine.windows.get(&id)?.tree.as_deref()?;
                let (_, area, gap) = self.engine.areas.get(key)?;
                Some((key.to_owned(), id, *area, *gap))
            });
        let previous: BTreeMap<String, tree::Mode> = self
            .engine
            .trees
            .iter()
            .map(|(key, tree)| (key.clone(), tree.mode))
            .collect();
        let key = if let Some((key, id, area, gap)) = focused_group {
            let tree = self
                .engine
                .trees
                .get_mut(&key)
                .ok_or("No layout on this display.")?;
            tree.edit(
                actions::Action::Layout,
                id,
                area,
                gap,
                config.accordion_padding,
            )?;
            key
        } else if let Some(screen) = on.or(match screens {
            [screen] => Some(screen),
            _ => None,
        }) {
            let key = self.engine.desks.tree_for(None, &screen.id);
            let tree = self
                .engine
                .trees
                .get_mut(&key)
                .filter(|tree| {
                    self.engine.areas.contains_key(&key)
                        && tree
                            .windows()
                            .into_iter()
                            .any(|id| !self.engine.parked.contains(&id) && !stale.contains(&id))
                })
                .ok_or("No tiled windows in this Workspace.")?;
            if tree.mode == tree::Mode::Zones {
                return Err("Change the layout in the zone editor.".into());
            }
            if tree.mode == tree::Mode::Scrolling {
                return Err(actions::LEAVES_SCROLLING.into());
            }
            if tree.mode == tree::Mode::MainAndStack {
                return Err(actions::SWITCHES_STACK.into());
            }
            tree.toggle_mode();
            key
        } else {
            return Err("Focus a tiled window first.".into());
        };
        if let Some(mode) = self.engine.workspace_modes.get_mut(&key) {
            *mode = self.engine.trees[&key].mode;
        }
        self.engine
            .record_layout_change(screens, config, &key, previous[&key]);
        self.engine.areas.remove(&key);
        self.finish_action(screens, observed, config);
        Ok(())
    }

    pub fn action(
        &mut self,
        action: actions::Action,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        let way = match action {
            actions::Action::Undo(count) => Some((history::Way::Undo, count)),
            actions::Action::Redo(count) => Some((history::Way::Redo, count)),
            _ => None,
        };
        if let Some((way, count)) = way {
            return self.step_history(way, count, screens, config);
        }
        // Only set once a key has crossed onto an empty display, so the
        // usual key pays for one check of an empty option.
        if self.key_display.is_some()
            && let Some(result) = self.action_on_key_display(action, screens, config)
        {
            return result;
        }
        let result = self.recorded_action(action, screens, |tiler| {
            tiler.action_on_display(action, screens, config)
        });
        if let actions::Action::Focus(direction) | actions::Action::Move(direction) = action
            && result.as_ref().is_err_and(|error| actions::at_edge(error))
            && let Some(crossed) = self.across_displays(action, direction, screens, config)
        {
            return crossed;
        }
        result
    }

    fn across_displays(
        &mut self,
        action: actions::Action,
        direction: actions::Direction,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Result<(), String>> {
        let id = self.engine.focus?;
        let tracked = self.engine.windows.get(&id)?;
        let from = tracked.tree.as_deref()?.to_owned();
        let frame = tracked
            .target
            .or_else(|| self.desktop.live_frame(id).ok())?;
        let display = self.engine.desks.display(&from);
        let here = screens.iter().find(|screen| screen.id == display)?;
        let there = next_screen(screens, here, direction)?;
        let to = self
            .engine
            .desks
            .selected
            .get(&there.id)
            .map_or_else(|| there.id.clone(), String::clone);
        let beside = self.nearest_across(id, frame, &to, there, direction);
        let moving = matches!(action, actions::Action::Move(_));
        if moving {
            let mode = self.engine.trees.get(&to).map(|tree| tree.mode);
            let inserts = matches!(mode, Some(tree::Mode::Tiles | tree::Mode::Accordion));
            let edge = self.engine.entry_edge(screens, &to, direction);
            let hit = match beside {
                Some((target, rect)) if inserts => Some(dropzone::Hit {
                    target,
                    zone: dropzone::Zone::Insert(edge),
                    rect,
                }),
                _ => None,
            };
            let slot = self.engine.float_slot(&from, id);
            self.engine
                .move_across(screens, config, id, &from, &to, hit);
            self.engine.history.record_crossing(
                &to,
                history::step_name(action),
                history::Crossing {
                    window: id,
                    home: from,
                    slot,
                },
            );
        } else {
            let Some((target, _)) = beside else {
                self.step_onto(there);
                return Some(Ok(()));
            };
            return Some(self.focus_across(target, &to, screens, config));
        }
        self.settled_until = None;
        let landing = landing_frame(frame, there.work_area);
        if moving && self.engine.current_mode(screens, config, &to) == tree::Mode::Float {
            // Nothing arranges a Float display, so the window goes there now.
            self.desktop.apply(&[Move { id, frame: landing }]);
        }
        Some(
            self.desktop
                .windows()
                .and_then(|observed| self.logical_windows(observed))
                .map(|mut observed| {
                    if moving
                        && let Some(window) = observed.iter_mut().find(|window| window.id == id)
                    {
                        window.frame = landing;
                    }
                    self.finish_action(screens, observed, config);
                }),
        )
    }

    /// Focuses `target`, on Workspace `to` on another display, and arranges
    /// `to` when its layout follows focus.
    fn focus_across(
        &mut self,
        target: WindowId,
        to: &str,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        self.desktop.focus(target)?;
        self.leave_key_display();
        self.engine.focus = Some(target);
        if self.engine.scrolls(to) {
            self.engine.tree_focus.insert(to.to_owned(), target);
            self.engine.centre(to, target);
        } else if !self
            .engine
            .trees
            .get(to)
            .is_some_and(tree::Container::follows_focus)
        {
            self.engine.tree_focus.insert(to.to_owned(), target);
            return Ok(());
        }
        self.settled_until = None;
        self.focus_layout_fresh = None;
        self.desktop
            .windows()
            .and_then(|observed| self.logical_windows(observed))
            .map(|observed| self.finish_action(screens, observed, config))
    }

    /// A key pressed while an empty display stepped onto by key stands in
    /// for the focused window, as the display under the pointer does when no
    /// window has focus: focus keys leave it, layout keys act on its
    /// Workspace, and other window keys find no window. `None` once a window
    /// has taken focus or the pointer has moved.
    fn action_on_key_display(
        &mut self,
        action: actions::Action,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Result<(), String>> {
        let here = self.key_display()?.to_owned();
        let Some(here) = screens.iter().find(|screen| screen.id == here) else {
            self.key_display = None;
            return None;
        };
        Some(match action {
            actions::Action::Focus(direction) => {
                self.focus_from_key_display(here, direction, screens, config)
            }
            actions::Action::Layout => self.layout_on_key_display(here, screens, config),
            _ => Err(NO_FOCUSED_WINDOW.into()),
        })
    }

    fn layout_on_key_display(
        &mut self,
        here: &Screen,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        self.check_returned()?;
        self.settled_until = None;
        let observed = self.desktop.windows()?;
        let observed = self.logical_windows(observed)?;
        self.layout_action(screens, observed, config, Some(here))
    }

    /// Lets keys act on `screen`, which has no window to focus.
    pub(crate) fn step_onto(&mut self, screen: &Screen) {
        self.key_display = Some(KeyDisplay {
            display: screen.id.clone(),
            focus: self.engine.focus,
            pointer: self.desktop.pointer(),
        });
        self.opening.clone_from(&self.key_display);
        self.engine.stepped_onto = Some(screen.id.clone());
    }

    pub(crate) fn leave_key_display(&mut self) {
        self.key_display = None;
        self.opening = None;
        self.engine.stepped_onto = None;
    }

    fn follow_focus_off_key_display(
        &mut self,
        windows: &[Observed],
        screens: &[Screen],
        config: &TilingConfig,
    ) {
        let focus = self.engine.focus;
        let taken = |key: &KeyDisplay| focus.is_some() && focus != key.focus;
        self.key_display.take_if(|key| taken(key));
        let Some(key) = &self.opening else {
            return;
        };
        let opened = || {
            windows
                .iter()
                .any(|window| Some(window.id) == focus && self.engine.is_new(window, config))
        };
        let pointer = self.desktop.pointer();
        let pointed_away = pointer != key.pointer
            && pointer.is_some_and(|(x, y)| {
                screens.iter().any(|screen| {
                    screen.id != key.display
                        && screen.bounds.unwrap_or(screen.work_area).contains(x, y)
                })
            });
        if pointed_away || (taken(key) && !opened()) {
            self.opening = None;
            self.engine.stepped_onto = None;
        }
    }

    /// The empty display a key stepped onto, while no window has taken
    /// focus and the pointer has not moved since.
    pub(crate) fn key_display(&mut self) -> Option<&str> {
        let key = self.key_display.as_ref()?;
        if key.focus != self.engine.focus || key.pointer != self.desktop.pointer() {
            self.key_display = None;
        }
        self.key_display.as_ref().map(|key| key.display.as_str())
    }

    /// A focus key pressed on an empty display: focus the nearest window on
    /// the next display that way, or step onto it when it is empty too.
    fn focus_from_key_display(
        &mut self,
        here: &Screen,
        direction: actions::Direction,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        let Some(there) = next_screen(screens, here, direction) else {
            return Err(actions::NOTHING_THERE.into());
        };
        let to = self
            .engine
            .desks
            .selected
            .get(&there.id)
            .map_or_else(|| there.id.clone(), String::clone);
        let (x, y) = here.work_area.centre();
        let from = Rect {
            x,
            y,
            width: 1,
            height: 1,
        };
        let Some((target, _)) = self.nearest_across(NO_WINDOW, from, &to, there, direction) else {
            self.step_onto(there);
            return Ok(());
        };
        self.focus_across(target, &to, screens, config)
    }

    fn nearest_across(
        &self,
        id: WindowId,
        frame: Rect,
        to: &str,
        there: &Screen,
        direction: actions::Direction,
    ) -> Option<(WindowId, Rect)> {
        let bounds = there.bounds();
        let stale = self.desktop.stale();
        let mut frames: Vec<(WindowId, Rect)> = self
            .engine
            .shown_targets(self.engine.trees.get(to)?, Shown::Fresh(&stale))
            .filter(|(_, target)| {
                let (x, y) = target.centre();
                bounds.contains(x, y)
            })
            .collect();
        frames.push((id, frame));
        let target = actions::neighbour(&frames, id, direction)?;
        let target = front_of_zone(&frames, target, &*self.desktop);
        frames.into_iter().find(|(window, _)| *window == target)
    }

    fn action_on_display(
        &mut self,
        action: actions::Action,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        use actions::Action::{CloseOthers, CloseWindow, Float, Fullscreen, Layout};
        if screens.is_empty() {
            return Err("No displays available.".into());
        }
        self.check_returned()?;
        if matches!(
            action,
            actions::Action::Focus(_) | actions::Action::Next | actions::Action::Previous
        ) && let Some(result) = self.focus_from_layout(action, screens, config)
        {
            return result;
        }
        self.settled_until = None;
        self.focus_layout_fresh = None;
        let observed = self.desktop.windows()?;
        let mut observed = self.logical_windows(observed)?;
        if action == Layout {
            return self.layout_action(screens, observed, config, None);
        }
        let mut focused_window = self.settled_focus(&mut observed, screens, config)?;
        if config.pointer.follows_focus != pointer::FollowsFocus::Off
            && matches!(
                action,
                actions::Action::Focus(_) | actions::Action::Next | actions::Action::Previous
            )
        {
            self.pointer.before_focus_key(focused_window.id);
        }
        if matches!(action, actions::Action::Next | actions::Action::Previous)
            && let Some(tiled) = self.tiled_under(&focused_window, &observed, screens, config)
        {
            focused_window = tiled;
        }
        let id = focused_window.id;
        if action == CloseWindow {
            if !self.desktop.is_in_front(id) {
                return Err("Focus the window to close first.".into());
            }
            return self.desktop.close(id);
        }
        let _accordion_focus_change;
        if action == CloseOthers {
            let Some(own) = self.engine.windows.get(&id).and_then(|w| w.tree.clone()) else {
                return Err("Focus a tiled window first.".into());
            };
            let desk = self.engine.desks.is_desk(&own);
            let home = |frame| display_of(screens, frame).map(|screen| screen.id.as_str());
            let display = home(self.desktop.live_frame(id)?)
                .ok_or("Focused window is outside the connected displays.")?;
            let mut asked = BTreeSet::new();
            let mut refused = Vec::new();
            for candidate in &observed {
                if self.engine.is_excluded(candidate, config) {
                    continue;
                }
                let Some(tree) = (candidate.id != id
                    && !self.engine.parked.contains(&candidate.id))
                .then(|| self.engine.windows.get(&candidate.id))
                .flatten()
                .and_then(|w| w.tree.as_ref()) else {
                    continue;
                };
                if desk != self.engine.desks.is_desk(tree) || (desk && *tree != own) {
                    continue;
                }
                match self.desktop.focused() {
                    Ok(now) if now == id || asked.contains(&now) => {}
                    Ok(_) => return Err("Focus changed while closing windows.".into()),
                    Err(_) if !asked.is_empty() => {}
                    Err(error) => return Err(error),
                }
                if home(self.desktop.live_frame(id)?) != Some(display) {
                    return Err("Focused window changed display.".into());
                }
                let frame = self.desktop.live_frame(candidate.id);
                if home(frame.unwrap_or(candidate.frame)) == Some(display) {
                    asked.insert(candidate.id);
                    if self.desktop.close(candidate.id).is_err() {
                        refused.push(candidate);
                    }
                }
            }
            if !refused.is_empty()
                && let Ok(open) = self.desktop.windows()
            {
                refused.retain(|window| open.iter().any(|open| open.id == window.id));
            }
            if refused.is_empty() {
                return Ok(());
            }
            let mut names: Vec<&str> = refused.iter().map(|w| w.app_name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            return Err(format!("Nimble could not close {}.", names.join(", ")));
        }
        if action == Float && self.engine.is_overlay(&focused_window, config) {
            return Err("The overlay always follows focus.".into());
        }
        if action == Float && focused_window.traits.never_tiles() {
            return Err("This window can't be resized, so it can't be tiled.".into());
        }
        if action == Float && self.engine.only_floats(&focused_window) {
            return Err("This window is a dialog, so it always floats.".into());
        }
        self.engine.focus = Some(id);
        self.apply_action_layout(screens, &observed, config);
        let tree = self
            .engine
            .windows
            .get(&id)
            .ok_or("Focus a tiled window first.")?
            .tree
            .clone();
        if action == Float {
            if tree.is_none() && self.floats_by_layout(screens, config, id) {
                return Err(
                    "This Workspace uses the Float layout. Choose another layout to tile its windows."
                        .into(),
                );
            }
            self.engine.zone_floats.remove(&id);
            let want_float = tree.is_some();
            let rule_floats = config.floats_app(focused_window.app());
            if want_float == rule_floats {
                self.engine.float_overrides.remove(&id);
                self.engine.recheck_rules = true;
            } else {
                self.engine.float_overrides.insert(id, want_float);
            }
            if let Some(tree) = tree.map(|tree| tree.to_string()) {
                if self.engine.fullscreen.get(&tree) == Some(&id) {
                    self.engine.fullscreen.remove(&tree);
                }
                if let Some(slot) = self.engine.float_slot(&tree, id) {
                    self.engine.float_slots.insert(id, slot);
                }
                let display = self.engine.desks.display(&tree).to_owned();
                if let Some(&frame) = self
                    .engine
                    .floating_frames
                    .get(&id)
                    .or_else(|| self.engine.originals.get(&id))
                {
                    let (x, y) = frame.centre();
                    let screen = screens
                        .iter()
                        .find(|s| s.id == display)
                        .or_else(|| screens.iter().find(|s| s.work_area.contains(x, y)))
                        .unwrap_or(&screens[0]);
                    let area = screen.work_area;
                    if area.width > 0 && area.height > 0 {
                        let reachable = fit_frame(frame, screen, screens);
                        self.desktop.apply(&[Move {
                            id,
                            frame: reachable,
                        }]);
                        self.engine.floating_frames.insert(id, reachable);
                        if let Some(w) = observed.iter_mut().find(|w| w.id == id) {
                            w.frame = reachable;
                        }
                        if let Some(tracked) = self.engine.windows.get_mut(&id) {
                            tracked.last = reachable;
                            tracked.float_moved = false;
                        }
                    }
                }
            } else {
                self.engine.floating_frames.insert(id, focused_window.frame);
            }
        } else {
            let key = tree.ok_or("Focus a tiled window first.")?;
            if let actions::Action::Move(direction) = action
                && self.engine.active_zones.contains_key(&*key)
            {
                self.move_between_zones(&key, id, direction, screens)?;
                self.finish_action(screens, observed, config);
                return Ok(());
            }
            if let actions::Action::Column(_) = action
                && !self.engine.scrolls(&key)
            {
                return Err("Columns need the Scrolling layout.".into());
            }
            if action != Fullscreen && self.engine.scrolls(&key) {
                if let Some(target) = self.engine.edit_strip(action, &key, id, screens, config)? {
                    _accordion_focus_change = self.desktop.layout_change();
                    self.desktop.focus(target)?;
                    self.engine.focus = Some(target);
                    self.engine.centre(&key, target);
                }
                self.finish_action(screens, observed, config);
                return Ok(());
            }
            let (area, gap) = self
                .engine
                .areas
                .get(&*key)
                .map(|(_, area, gap)| (*area, *gap))
                .ok_or("Focus a tiled window first.")?;
            if let actions::Action::Focus(direction) = action
                && let Some(tree) = self
                    .engine
                    .trees
                    .get(&*key)
                    .filter(|tree| tree.mode == tree::Mode::Zones)
            {
                // The slow path reads the windows first, so only parked
                // windows are left out here.
                let frames = self
                    .engine
                    .shown_targets(tree, Shown::Unparked)
                    .collect::<Vec<_>>();
                let target = actions::neighbour(&frames, id, direction)
                    .map(|target| front_of_zone(&frames, target, &*self.desktop))
                    .ok_or(actions::NOTHING_THERE)?;
                self.desktop.focus(target)?;
                self.engine.focus = Some(target);
                self.engine.tree_focus.insert(key.to_string(), target);
                return Ok(());
            }
            let tree = self
                .engine
                .trees
                .get_mut(&*key)
                .ok_or("No layout on this display.")?;
            if tree.mode == tree::Mode::MainAndStack {
                let shape = self.engine.main_shapes.get(&*key);
                let main = self.engine.main_areas.entry(key.to_string()).or_default();
                if main_stack_action(tree, main, shape, action, id)? {
                    self.engine.areas.remove(&*key);
                    self.finish_action(screens, observed, config);
                    return Ok(());
                }
            }
            match action {
                Fullscreen => {
                    if self.engine.fullscreen.remove(&*key) != Some(id) {
                        self.engine.fullscreen.insert(key.to_string(), id);
                    }
                }
                _ => {
                    if let Some(target) =
                        tree.edit(action, id, area, gap, config.accordion_padding)?
                    {
                        let accordion = tree.has_accordion();
                        let target = match action {
                            actions::Action::Focus(_) if accordion => {
                                self.front_of_accordion(&key, id, target)
                            }
                            _ => target,
                        };
                        if accordion {
                            _accordion_focus_change = self.desktop.layout_change();
                        }
                        self.desktop.focus(target)?;
                        self.engine.focus = Some(target);
                        if !accordion {
                            self.engine.tree_focus.insert(key.to_string(), target);
                            return Ok(());
                        }
                    } else {
                        if action == actions::Action::Balance {
                            for window in tree.windows() {
                                self.engine.minimums.remove(&window);
                            }
                        }
                        self.engine.areas.remove(&*key);
                    }
                }
            }
            if action == Fullscreen {
                self.engine.areas.remove(&*key);
            }
            if action == actions::Action::Flatten
                && let Some(tree) = self.engine.trees.get(&*key)
                && let Some(mode) = self.engine.workspace_modes.get_mut(&*key)
            {
                *mode = tree.mode;
            }
        }
        self.finish_action(screens, observed, config);
        Ok(())
    }

    fn neighbour_from_targets(
        &self,
        tree: &Container,
        id: WindowId,
        direction: actions::Direction,
        require_complete: bool,
    ) -> Option<Option<(WindowId, Rect)>> {
        let origin = self.engine.windows.get(&id)?.target?;
        let mut search = actions::NeighbourSearch::new(origin, direction);
        let mut incomplete = false;
        tree.visit_windows(&mut |window| {
            if self.engine.parked.contains(&window) {
                if require_complete {
                    incomplete = true;
                }
                return;
            }
            match self.engine.windows.get(&window).and_then(|t| t.target) {
                Some(frame) => search.consider(window, frame),
                None if require_complete => incomplete = true,
                None => {}
            }
        });
        if incomplete {
            return None;
        }
        Some(search.finish())
    }

    fn front_of_accordion(&self, key: &str, from: WindowId, target: WindowId) -> WindowId {
        let shown: Vec<WindowId> = self
            .engine
            .trees
            .get(key)
            .and_then(|tree| tree.accordion_entered(from, target))
            .into_iter()
            .flatten()
            .filter(|window| !self.engine.parked.contains(window))
            .collect();
        if shown.len() < 2 {
            return target;
        }
        self.desktop.frontmost(&shown).unwrap_or(target)
    }

    fn front_of_zone_in_tree(&self, tree: &Container, target: WindowId, zone: Rect) -> WindowId {
        let mut stacked = false;
        tree.visit_windows(&mut |window| {
            if !stacked
                && window != target
                && !self.engine.parked.contains(&window)
                && self.engine.windows.get(&window).and_then(|t| t.target) == Some(zone)
            {
                stacked = true;
            }
        });
        if !stacked {
            return target;
        }
        let mut stack = Vec::new();
        tree.visit_windows(&mut |window| {
            if !self.engine.parked.contains(&window)
                && self.engine.windows.get(&window).and_then(|t| t.target) == Some(zone)
            {
                stack.push(window);
            }
        });
        if stack.len() < 2 {
            return target;
        }
        self.desktop.frontmost(&stack).unwrap_or(target)
    }

    pub(super) fn relayout_focus_key(
        &mut self,
        key: &str,
        target: WindowId,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> bool {
        let Some(mode) = self.engine.trees.get(key).map(|tree| tree.mode) else {
            return false;
        };
        if matches!(
            mode,
            tree::Mode::Zones | tree::Mode::Float | tree::Mode::MainAndStack
        ) {
            return false;
        }
        if self.engine.config.as_ref() != Some(config)
            || self.engine.button
            || self.desktop.button_down()
            || self.engine.held_move.is_some()
            || self.engine.dropped.is_some()
            || self.engine.awaiting_drop()
            || self.engine.fullscreen.contains_key(key)
            || !self.engine.covering.is_empty()
            || !self.desktop.covering().is_empty()
            || !self.engine.strips.trials.is_empty()
            || !self.engine.desks.shown(key)
        {
            return false;
        }
        let display = self.engine.desks.display(key);
        let Some(screen) = screens.iter().find(|screen| screen.id == display) else {
            return false;
        };
        let Some(&(ref shown, area, inner)) = self.engine.areas.get(key) else {
            return false;
        };
        let expected_area = config.spaced_area(&screen.id, &screen.name, screen.work_area, None);
        let expected_inner = config.spaced_inner(&screen.id, &screen.name, None);
        if shown != display || area != expected_area || inner != expected_inner {
            return false;
        }
        if mode == tree::Mode::Scrolling && !self.engine.strip_displays_match(screens) {
            return false;
        }
        self.engine.strips.start_step();
        self.engine.tree_focus.insert(key.to_owned(), target);
        let mut moves = Vec::new();
        if mode == tree::Mode::Scrolling {
            self.engine.lay_out_strip(key, screens, config, &mut moves);
        } else {
            let minimums = &self.engine.minimums;
            let rule_minimums = &self.engine.rule_minimums;
            let least = |window: WindowId| {
                let (width, height) = least_size(minimums, Some(rule_minimums), window);
                (width.min(area.width), height.min(area.height))
            };
            if (!minimums.is_empty() || !rule_minimums.is_empty())
                && let Some(tree) = self.engine.trees.get_mut(key)
            {
                tree.make_room(area, inner, config.accordion_padding, &least);
            }
            let Some(tree) = self.engine.trees.get(key) else {
                return false;
            };
            let frames = tree.frames(area, inner, config.accordion_padding, Some(target));
            moves.reserve(frames.len());
            for (id, frame) in frames {
                if self.engine.parked.contains(&id) {
                    continue;
                }
                let Some(tracked) = self.engine.windows.get_mut(&id) else {
                    continue;
                };
                let frame = if minimums.is_empty() && rule_minimums.is_empty() {
                    frame
                } else {
                    zones::fit_minimum(frame, area, least(id))
                };
                tracked.waiting = false;
                if tracked.target != Some(frame) {
                    tracked.send_to(frame);
                    self.engine.placed.insert(id);
                    moves.push(Move { id, frame });
                }
            }
        }
        moves.sort_by_key(|m| m.id);
        if self.engine.focus_display.as_deref() != Some(screen.id.as_str()) {
            self.engine.focus_display = Some(screen.id.clone());
        }
        self.apply_moves(&moves, config);
        for window in &mut self.observed {
            if let Ok(index) = moves.binary_search_by_key(&window.id, |m| m.id) {
                window.frame = moves[index].frame;
            }
        }
        self.focus_layout_fresh = Some(key.to_owned());
        true
    }

    fn focus_from_layout(
        &mut self,
        action: actions::Action,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Result<(), String>> {
        let id = self.desktop.focused().ok()?;
        if config.pointer.follows_focus != pointer::FollowsFocus::Off {
            self.pointer.before_focus_key(id);
        }
        let stale = self.desktop.stale();
        if !self.engine.shown(id, Shown::Fresh(&stale)) {
            return None;
        }
        if !config.exclude.is_empty() {
            let window = self.observed.iter().find(|window| window.id == id)?;
            if self.engine.is_excluded(window, config) {
                return None;
            }
        } else if !self.observed.iter().any(|window| window.id == id) {
            return None;
        }
        let tracked = self.engine.windows.get(&id)?;
        let key = tracked.tree.as_deref()?;
        let fresh = self.focus_layout_fresh.as_deref() == Some(key)
            && self.engine.config.as_ref() == Some(config);
        if !tracked.settled && !fresh {
            return None;
        }
        let (_, area, gap) = *self.engine.areas.get(key)?;
        let mode = self.engine.trees.get(key)?.mode;
        if mode == tree::Mode::Scrolling {
            let key = key.to_owned();
            return self.scroll_from_layout(action, &key, id, screens, config);
        }
        let zoned = mode == tree::Mode::Zones;
        let flat = match self
            .engine
            .trees
            .get(key)?
            .flat_focus_target(action, id, area)
        {
            Ok(flat) => flat,
            Err(error) => return self.stopped_at_edge(id, error),
        };
        let (target, accordion) = match action {
            _ if flat.is_some() => flat?,
            actions::Action::Focus(direction) if zoned => {
                let tree = self.engine.trees.get(key)?;
                // Stale candidates stay in: the target check below declines
                // them, so the slow path handles the move.
                let Some((beside, zone)) =
                    self.neighbour_from_targets(tree, id, direction, false)?
                else {
                    return self.stopped_at_edge(id, actions::NOTHING_THERE.into());
                };
                let target = self.front_of_zone_in_tree(tree, beside, zone);
                (target, tree.has_accordion())
            }
            actions::Action::Focus(direction)
                if !self.engine.fullscreen.contains_key(key)
                    && self.engine.minimums.is_empty()
                    && self.engine.rule_minimums.is_empty()
                    && self
                        .engine
                        .trees
                        .get(key)
                        .is_some_and(|tree| !tree.has_accordion()) =>
            {
                let tree = self.engine.trees.get(key)?;
                match self.neighbour_from_targets(tree, id, direction, true) {
                    Some(Some((target, _))) => (target, false),
                    Some(None) => return self.stopped_at_edge(id, actions::NOTHING_THERE.into()),
                    None => {
                        let tree = self.engine.trees.get_mut(key)?;
                        match tree.focus_target(action, id, area, gap, config.accordion_padding) {
                            Ok(target) => target?,
                            Err(error) => return self.stopped_at_edge(id, error),
                        }
                    }
                }
            }
            actions::Action::Next | actions::Action::Previous => {
                let tree = self.engine.trees.get(key)?;
                let target = tree.step_window(id, action == actions::Action::Next)?;
                (target, tree.has_accordion())
            }
            _ => {
                let tree = self.engine.trees.get_mut(key)?;
                match tree.focus_target(action, id, area, gap, config.accordion_padding) {
                    Ok(target) => {
                        let (target, accordion) = target?;
                        (self.front_of_accordion(key, id, target), accordion)
                    }
                    Err(error) => return self.stopped_at_edge(id, error),
                }
            }
        };
        if !self.engine.shown(target, Shown::Fresh(&stale))
            || !self.observed.iter().any(|window| window.id == target)
        {
            return None;
        }
        let key = key.to_owned();
        let _accordion_focus_change = accordion.then(|| self.desktop.layout_change());
        self.desktop.focus(target).ok()?;
        self.engine.focus = Some(target);
        if zoned || !accordion {
            self.engine.tree_focus.insert(key, target);
            return Some(Ok(()));
        }
        self.settled_until = None;
        if self.relayout_focus_key(&key, target, screens, config) {
            return Some(Ok(()));
        }
        Some(
            self.desktop
                .windows()
                .and_then(|observed| self.logical_windows(observed))
                .map(|observed| self.finish_action(screens, observed, config)),
        )
    }

    fn stopped_at_edge(&mut self, id: WindowId, error: String) -> Option<Result<(), String>> {
        if !actions::at_edge(&error) {
            return None;
        }
        self.settled_until = None;
        self.engine.focus = Some(id);
        Some(Err(error))
    }

    fn finish_action(
        &mut self,
        screens: &[Screen],
        mut observed: Vec<Observed>,
        config: &TilingConfig,
    ) {
        self.focus_layout_fresh = None;
        let moves = self.apply_action_layout(screens, &observed, config);
        for w in &mut observed {
            if let Ok(index) = moves.binary_search_by_key(&w.id, |m| m.id) {
                w.frame = moves[index].frame;
            }
        }
        self.observed = observed;
    }

    pub fn run(
        &mut self,
        command: Command,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<usize, String> {
        self.tick_focus = None;
        self.focus_layout_fresh = None;
        self.key_display
            .take_if(|key| !screens.iter().any(|screen| screen.id == key.display));
        match command {
            Command::Restore => {
                if !self.engine.placed.is_empty() {
                    let live = self.desktop.windows()?;
                    let mut excluded: BTreeSet<WindowId> = live
                        .iter()
                        .filter(|w| config.excludes(w.app()))
                        .map(|w| w.id)
                        .collect();
                    excluded.extend(
                        self.engine
                            .apps
                            .iter()
                            .filter_map(|(&id, app)| config.excludes(app.app()).then_some(id)),
                    );
                    for id in excluded {
                        self.engine.placed.remove(&id);
                        self.engine.originals.remove(&id);
                        if let Some(tracked) = self.engine.windows.get_mut(&id) {
                            tracked.app = None;
                        }
                    }
                    if self.engine.placed.is_empty() {
                        self.engine = Engine::on(&*self.desktop);
                        self.active = false;
                        return Ok(0);
                    }
                    if screens.is_empty() {
                        return Err("No display is available for recovery.".into());
                    }
                    let mut moves = self.engine.original_moves();
                    for m in &mut moves {
                        let (x, y) = m.frame.centre();
                        if !screens.iter().any(|s| s.work_area.contains(x, y)) {
                            let area = screen_for(screens, m.frame).work_area;
                            m.frame.width = m.frame.width.min(area.width);
                            m.frame.height = m.frame.height.min(area.height);
                            m.frame.x = area.x;
                            m.frame.y = area.y;
                        }
                    }
                    self.desktop.place(&moves)?;
                    let after = self.desktop.reread_windows()?;
                    let stranded = unplaced(screens, &moves, &after, &self.desktop.stale());
                    if !stranded.is_empty() {
                        let mut kept = Engine::on(&*self.desktop);
                        for id in &stranded {
                            if let Some(frame) = self.engine.originals.get(id) {
                                kept.originals.insert(*id, *frame);
                                if let Some(app) = self.engine.apps.get(id) {
                                    kept.apps.insert(*id, app.clone());
                                }
                                kept.placed.insert(*id);
                            }
                        }
                        self.engine = kept;
                        self.active = false;
                        return Err(match stranded.len() {
                            1 => "A window did not return to its frame. Choose Bring all windows back to retry.".into(),
                            n => format!("{n} windows did not return to their frames. Choose Bring all windows back to retry."),
                        });
                    }
                }
                self.engine = Engine::on(&*self.desktop);
                self.active = false;
                Ok(0)
            }
            Command::Tick { active: false } => {
                self.active = false;
                self.engine.held_move = None;
                self.engine.dropped = None;
                self.engine.forget_drag();
                self.tiled_now.clear();
                Ok(self.engine.tiled())
            }
            Command::Tick { active: true } => {
                if self.away() {
                    return Ok(self.engine.tiled());
                }
                if !self.active {
                    self.engine.invalidate();
                    self.active = true;
                }
                let windows = match self.settled_sample() {
                    Some(windows) => windows,
                    None => {
                        let windows = if self.returning.is_some() {
                            self.desktop.reread_windows()
                        } else {
                            self.desktop.windows()
                        }
                        .inspect_err(|_| self.active = false)?;
                        self.logical_windows(windows)?
                    }
                };
                if self.still_returning(&windows) {
                    return Ok(self.engine.tiled());
                }
                if !self.restore_restart(screens, &windows, config) {
                    return Ok(self.engine.tiled());
                }
                self.engine.focus = self.desktop.focused().ok();
                self.tick_focus = Some(self.engine.focus);
                self.follow_focus_off_key_display(&windows, screens, config);
                self.note_returned(&windows);
                self.engine.button = self.desktop.button_down();
                self.engine.gliding = self.desktop.gliding();
                self.engine.covering = self.desktop.covering();
                self.engine.by_hand = self.desktop.resized_by_hand();
                self.engine.unshown = self.desktop.unshown();
                self.engine.alive = self.desktop.known_ids().unwrap_or_default();
                self.engine.finished = self.desktop.finished_glides();
                if self.desktop.keeps() {
                    self.keep_managed(&windows, config);
                }
                let moves = self.engine.step(screens, &windows, config);
                self.apply_moves(&moves, config);
                self.record_tiles(&moves);
                self.keep_floats_above(screens, &windows);
                self.settle_history(screens);
                self.observed = windows;
                Ok(self.engine.tiled())
            }
        }
    }
}

pub fn screens(displays: &serde_json::Value) -> Vec<Screen> {
    serde_json::from_value(displays.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::sync::{Arc, Mutex};

    pub(super) fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub(super) fn screen(id: &str, name: &str, area: Rect, primary: bool) -> Screen {
        Screen {
            id: id.into(),
            name: name.into(),
            work_area: area,
            primary,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
        }
    }

    pub(super) fn window(id: WindowId, app: &str, frame: Rect) -> Observed {
        Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: Some(format!("com.example.{app}").into()),
            app_name: app.into(),
            traits: Default::default(),
            frame,
        }
    }

    fn no_gaps() -> TilingConfig {
        serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0})).unwrap()
    }

    pub(super) fn settle(windows: &mut [Observed], moves: &[Move]) {
        for m in moves {
            if let Some(w) = windows.iter_mut().find(|w| w.id == m.id) {
                w.frame = m.frame;
            }
        }
    }

    struct Scenario {
        engine: Engine,
        screens: Vec<Screen>,
        windows: Vec<Observed>,
        config: TilingConfig,
    }

    impl Scenario {
        fn new(screens: Vec<Screen>, windows: Vec<Observed>, config: TilingConfig) -> Self {
            Self {
                engine: Engine::default(),
                screens,
                windows,
                config,
            }
        }

        fn step(&mut self) -> (Vec<Move>, BTreeMap<WindowId, Rect>) {
            let moves = self.engine.step(&self.screens, &self.windows, &self.config);
            settle(&mut self.windows, &moves);
            let frames = self
                .windows
                .iter()
                .map(|window| (window.id, window.frame))
                .collect();
            (moves, frames)
        }
    }

    /// Four tiled windows on display A, reordered with Move and with one
    /// grown, settled in place.
    fn arranged_four() -> Scenario {
        use actions::{Action, Direction};
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", rect(0, 0, 1600, 800), true)],
            (1..=4)
                .map(|id| window(id, "Editor", rect(100 * id as i32, 100, 400, 300)))
                .collect(),
            TilingConfig::default(),
        );
        scenario.step();
        let (_, area, gaps) = scenario.engine.areas["A"].clone();
        let tree = scenario.engine.trees.get_mut("A").expect("display A tiles");
        tree.edit(Action::Move(Direction::Left), 3, area, gaps, 0)
            .expect("move");
        tree.edit(Action::Grow, 4, area, gaps, 0).expect("grow");
        scenario.engine.invalidate();
        for _ in 0..3 {
            scenario.step();
        }
        scenario
    }

    #[test]
    fn windows_back_from_another_compositor_workspace_keep_their_order_and_sizes() {
        let mut scenario = arranged_four();
        let arranged = scenario.step().1;
        assert_eq!(scenario.engine.trees["A"].windows(), vec![1, 3, 2, 4]);

        let away = std::mem::take(&mut scenario.windows);
        scenario.step();
        scenario.windows = away;
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), vec![1, 3, 2, 4]);
        assert_eq!(scenario.step().1, arranged);
    }

    #[test]
    fn windows_back_on_one_display_keep_their_order_while_another_display_keeps_its_window() {
        use actions::{Action, Direction};
        let mut windows: Vec<Observed> = [1, 3, 5, 7]
            .into_iter()
            .map(|id| window(id, "Editor", rect(100 * id as i32, 100, 400, 300)))
            .collect();
        windows.push(window(4, "Editor", rect(1700, 100, 400, 300)));
        let mut scenario = Scenario::new(
            vec![
                screen("A", "Built-in", rect(0, 0, 1600, 800), true),
                screen("B", "External", rect(1600, 0, 1600, 800), false),
            ],
            windows,
            TilingConfig::default(),
        );
        scenario.step();
        let (_, area, gaps) = scenario.engine.areas["A"].clone();
        let tree = scenario.engine.trees.get_mut("A").expect("display A tiles");
        tree.edit(Action::Move(Direction::Left), 5, area, gaps, 0)
            .expect("move");
        scenario.engine.invalidate();
        for _ in 0..3 {
            scenario.step();
        }
        let order = scenario.engine.trees["A"].windows();
        assert_eq!(order, vec![1, 5, 3, 7]);

        let (away, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut scenario.windows)
            .into_iter()
            .partition(|w| w.id != 4);
        scenario.windows = stay;
        scenario.step();
        scenario.windows.extend(away);
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), order);
    }

    fn take_away(scenario: &mut Scenario, ids: &[WindowId]) -> Vec<Observed> {
        let (gone, stay) = std::mem::take(&mut scenario.windows)
            .into_iter()
            .partition(|window| ids.contains(&window.id));
        scenario.windows = stay;
        for _ in 0..3 {
            scenario.step();
        }
        gone
    }

    fn bring_back(scenario: &mut Scenario, windows: Vec<Observed>) {
        scenario.windows.extend(windows);
        for _ in 0..3 {
            scenario.step();
        }
    }

    #[test]
    fn windows_minimised_one_by_one_get_their_sizes_back_in_any_order() {
        for restored in [[2, 3], [3, 2]] {
            let (mut scenario, tiles) = three_uneven_tiles();
            scenario.engine.alive = [1, 2, 3].into();
            for _ in 0..2 {
                let second = take_away(&mut scenario, &[2]);
                let third = take_away(&mut scenario, &[3]);
                let mut windows = [second, third];
                if restored == [3, 2] {
                    windows.reverse();
                }
                for window in windows {
                    bring_back(&mut scenario, window);
                }
                assert_eq!(scenario.step().1, tiles, "restored {restored:?}");
            }
        }
    }

    #[test]
    fn a_size_changed_while_two_windows_are_minimised_is_kept_when_they_return() {
        use actions::Action;
        let area = rect(0, 0, 1200, 600);
        let (mut scenario, _) = three_uneven_tiles();
        scenario.engine.alive = [1, 2, 3].into();
        let third = take_away(&mut scenario, &[3]);
        let tree = scenario.engine.trees.get_mut("A").unwrap();
        tree.edit(Action::Balance, 1, area, tree::InnerGaps::all(0), 0)
            .unwrap();
        scenario.engine.invalidate();
        let second = take_away(&mut scenario, &[2]);
        bring_back(&mut scenario, second);
        let frames = scenario.step().1;
        assert_eq!(frames[&1].width, frames[&2].width);
        bring_back(&mut scenario, third);
        let frames = scenario.step().1;
        assert_eq!(frames[&1].width, frames[&2].width);
    }

    #[test]
    fn a_visit_to_a_desktop_with_windows_keeps_the_order_and_sizes_of_the_first_ones() {
        let mut scenario = arranged_four();
        let arranged = scenario.step().1;
        scenario.engine.alive = (1..=6).collect();
        let elsewhere: Vec<Observed> = [5, 6]
            .into_iter()
            .map(|id| window(id, "Notes", rect(100, 100, 400, 300)))
            .collect();

        for _ in 0..2 {
            let home = std::mem::replace(&mut scenario.windows, elsewhere.clone());
            for _ in 0..3 {
                scenario.step();
            }
            scenario.windows = home;
            for _ in 0..3 {
                scenario.step();
            }
            assert_eq!(scenario.engine.trees["A"].windows(), vec![1, 3, 2, 4]);
            assert_eq!(scenario.step().1, arranged);
        }
    }

    #[test]
    fn windows_coming_back_a_few_at_a_time_take_their_own_places_and_sizes() {
        for first in [[1, 2], [4, 2], [3, 4]] {
            let mut scenario = arranged_four();
            let arranged = scenario.step().1;
            scenario.engine.alive = (1..=4).collect();
            let mut rest = take_away(&mut scenario, &[1, 2, 3, 4]);
            rest.reverse();
            let (now, later) = rest.into_iter().partition(|w| first.contains(&w.id));
            bring_back(&mut scenario, now);
            bring_back(&mut scenario, later);
            assert_eq!(scenario.engine.trees["A"].windows(), vec![1, 3, 2, 4]);
            assert_eq!(scenario.step().1, arranged, "{first:?} came first");
        }
    }

    #[test]
    fn a_window_minimised_before_a_visit_to_another_desktop_keeps_its_place() {
        let mut scenario = arranged_four();
        let arranged = scenario.step().1;
        scenario.engine.alive = (1..=5).collect();
        let minimised = take_away(&mut scenario, &[2]);
        let elsewhere = vec![window(5, "Notes", rect(100, 100, 400, 300))];
        let home = std::mem::replace(&mut scenario.windows, elsewhere);
        scenario.step();
        scenario.windows = home;
        scenario.step();
        bring_back(&mut scenario, minimised);
        assert_eq!(scenario.engine.trees["A"].windows(), vec![1, 3, 2, 4]);
        assert_eq!(scenario.step().1, arranged);
    }

    #[test]
    fn every_layout_comes_back_as_it_was_after_windows_leave_one_by_one_or_together() {
        use actions::Action;
        for layout in ["tiles", "split", "main-and-stack", "scrolling", "accordion"] {
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": layout}),
            )
            .unwrap();
            let area = rect(0, 0, 1800, 900);
            let mut scenario = Scenario::new(
                vec![screen("A", "Built-in", area, true)],
                (1..=4)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .collect(),
                config,
            );
            scenario.step();
            let gaps = tree::InnerGaps::all(0);
            let tree = scenario.engine.trees.get_mut("A").unwrap();
            if layout != "main-and-stack" {
                let _ = tree.edit(Action::Grow, 3, area, gaps, 0);
            }
            scenario.engine.invalidate();
            scenario.engine.alive = (1..=6).collect();
            for _ in 0..3 {
                scenario.step();
            }
            let arranged = scenario.step().1;
            for restored in [[2, 3], [3, 2]] {
                let mut away: Vec<Observed> = Vec::new();
                for id in [2, 3] {
                    away.extend(take_away(&mut scenario, &[id]));
                }
                for id in restored {
                    let window = away.iter().find(|w| w.id == id).unwrap().clone();
                    bring_back(&mut scenario, vec![window]);
                }
                assert_eq!(scenario.step().1, arranged, "{layout}, {restored:?}");
            }
            let elsewhere = [5, 6]
                .map(|id| window(id, "Notes", rect(100, 100, 400, 300)))
                .to_vec();
            let home = std::mem::replace(&mut scenario.windows, elsewhere);
            bring_back(&mut scenario, Vec::new());
            scenario.windows = home;
            bring_back(&mut scenario, Vec::new());
            assert_eq!(scenario.step().1, arranged, "{layout}, another desktop");
            let rest = take_away(&mut scenario, &[1, 2, 3, 4]);
            let (first, later) = rest.into_iter().partition(|w| w.id % 2 == 0);
            bring_back(&mut scenario, first);
            bring_back(&mut scenario, later);
            assert_eq!(scenario.step().1, arranged, "{layout}, two by two");
        }
    }

    #[test]
    fn windows_closed_while_away_do_not_come_back_with_the_others() {
        let mut scenario = arranged_four();
        let away = std::mem::take(&mut scenario.windows);
        scenario.step();
        scenario.windows = away
            .into_iter()
            .filter(|w| w.id == 2 || w.id == 3)
            .collect();
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), vec![3, 2]);
        scenario
            .windows
            .push(window(9, "Editor", rect(0, 0, 400, 300)));
        scenario.step();
        assert_eq!(scenario.engine.trees["A"].windows(), vec![3, 2, 9]);
    }

    #[test]
    fn scrolling_windows_back_from_another_compositor_workspace_keep_their_order_and_sizes() {
        use actions::{Action, Direction};
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", rect(0, 0, 1600, 800), true)],
            (1..=4)
                .map(|id| window(id, "Editor", rect(100 * id as i32, 100, 400, 300)))
                .collect(),
            TilingConfig {
                layout: tree::Mode::Scrolling,
                ..TilingConfig::default()
            },
        );
        scenario.step();
        let (screens, config) = (scenario.screens.clone(), scenario.config.clone());
        for (action, id) in [(Action::Move(Direction::Left), 3), (Action::Grow, 4)] {
            scenario
                .engine
                .edit_strip(action, "A", id, &screens, &config)
                .expect("edit");
            scenario.step();
        }
        scenario.engine.invalidate();
        for _ in 0..3 {
            scenario.step();
        }
        let order = scenario.engine.trees["A"].windows();
        let centred = scenario.engine.tree_focus.get("A").copied();
        let arranged = scenario.step().1;
        assert_ne!(order, vec![1, 2, 3, 4]);

        let away = std::mem::take(&mut scenario.windows);
        scenario.step();
        scenario.windows = away;
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), order);
        assert_eq!(scenario.engine.tree_focus.get("A").copied(), centred);
        assert_eq!(scenario.step().1, arranged);
    }

    fn tiling_scenarios() -> impl Strategy<Value = (Vec<Screen>, Vec<Observed>, TilingConfig)> {
        let window_frames = proptest::collection::vec((0..1000, 0..1000, 80..200, 80..200), 1..12);
        let displays = proptest::collection::vec(
            (
                600..2100,
                600..1600,
                -600..600,
                any::<bool>(),
                window_frames,
            ),
            1..4,
        );
        (displays, 0..20, 0..24).prop_map(|(displays, inner, outer)| {
            let mut screens = Vec::new();
            let mut windows = Vec::new();
            let mut config = TilingConfig {
                inner: rules::InnerGapInput::All(inner),
                outer: rules::Edges {
                    top: outer,
                    bottom: outer,
                    left: outer,
                    right: outer,
                },
                ..TilingConfig::default()
            };
            let mut left = -1500;
            for (index, (width, height, top, accordion, frames)) in displays.into_iter().enumerate()
            {
                let id = format!("display-{index}");
                screens.push(screen(&id, &id, rect(left, top, width, height), index == 0));
                if accordion {
                    config.displays.push(rules::DisplayRule {
                        id: Some(id),
                        layout: Some(tree::Mode::Accordion),
                        ..rules::DisplayRule::default()
                    });
                }
                for (x, y, w, h) in frames {
                    let frame = rect(left + x % (width - w), top + y % (height - h), w, h);
                    windows.push(window(windows.len() as WindowId + 1, "Editor", frame));
                }
                left += width + 40;
            }
            (screens, windows, config)
        })
    }

    fn contains_frame(area: Rect, frame: Rect) -> bool {
        frame.width > 0
            && frame.height > 0
            && frame.x >= area.x
            && frame.y >= area.y
            && frame.x + frame.width <= area.x + area.width
            && frame.y + frame.height <= area.y + area.height
    }

    fn frames_overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    proptest! {
        #[test]
        fn tiled_windows_stay_within_their_original_display(
            (screens, windows, config) in tiling_scenarios(),
        ) {
            let mut scenario = Scenario::new(screens, windows.clone(), config);
            let (moves, frames) = scenario.step();
            prop_assert_eq!(moves.len(), windows.len());
            for window in windows {
                let display = scenario.screens.iter()
                    .find(|display| contains_frame(display.work_area, window.frame))
                    .unwrap();
                let frame = frames[&window.id];
                prop_assert!(
                    contains_frame(display.work_area, frame),
                    "window {} moved outside {}: {:?}",
                    window.id, display.id, frame,
                );
            }
        }

        #[test]
        fn tiled_windows_on_the_same_display_do_not_overlap(
            (screens, windows, config) in tiling_scenarios(),
        ) {
            let mut scenario = Scenario::new(screens, windows.clone(), config);
            let (_, frames) = scenario.step();
            for display in &scenario.screens {
                if scenario.config.layout_for(&display.id, &display.name) == tree::Mode::Accordion {
                    continue;
                }
                let tiled: Vec<_> = windows.iter()
                    .filter(|window| contains_frame(display.work_area, window.frame))
                    .map(|window| (window.id, frames[&window.id]))
                    .collect();
                for (i, &(id, frame)) in tiled.iter().enumerate() {
                    for &(other, other_frame) in &tiled[i + 1..] {
                        prop_assert!(
                            !frames_overlap(frame, other_frame),
                            "windows {} and {} overlap on {}: {:?} and {:?}",
                            id, other, display.id, frame, other_frame,
                        );
                    }
                }
            }
        }

        #[test]
        fn settled_tiles_emit_no_further_moves(
            (screens, windows, config) in tiling_scenarios(),
        ) {
            let mut scenario = Scenario::new(screens, windows, config);
            let (_, first_frames) = scenario.step();
            let (moves, next_frames) = scenario.step();
            prop_assert!(moves.is_empty(), "settled windows moved again: {:?}", moves);
            prop_assert_eq!(next_frames, first_frames);
        }
    }

    #[test]
    fn split_arranges_windows_as_a_spiral_and_halves_the_focused_tile_for_a_new_one() {
        use actions::Action;
        let screens = [screen("A", "Built-in", rect(0, 0, 1600, 1000), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config: TilingConfig =
            serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0, "layout": "split"}))
                .unwrap();
        let mut engine = Engine {
            focus: Some(1),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let frame =
            |windows: &[Observed], id: WindowId| windows.iter().find(|w| w.id == id).unwrap().frame;
        assert_eq!(frame(&windows, 1), rect(0, 0, 800, 1000));
        assert_eq!(frame(&windows, 2), rect(800, 0, 800, 500));
        assert_eq!(frame(&windows, 3), rect(800, 500, 800, 500));

        engine.focus = Some(1);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows.push(window(4, "Editor", rect(50, 50, 300, 300)));
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(frame(&windows, 1), rect(0, 0, 800, 500));
        assert_eq!(frame(&windows, 4), rect(0, 500, 800, 500));
        assert_eq!(frame(&windows, 2), rect(800, 0, 800, 500));

        let tree = engine.trees.values_mut().next().unwrap();
        let area = rect(0, 0, 1600, 1000);
        tree.edit(Action::RotateSplit, 4, area, tree::InnerGaps::all(0), 0)
            .unwrap();
        assert_eq!(
            tree.frames(area, tree::InnerGaps::all(0), 0, None)[0],
            (1, rect(0, 0, 400, 1000))
        );
        tree.edit(Action::Flatten, 4, area, tree::InnerGaps::all(0), 0)
            .unwrap();
        assert_eq!(tree.mode, tree::Mode::Split);
        assert_eq!(tree.windows(), [1, 4, 2, 3]);

        let saved = serde_json::to_string(&*tree).unwrap();
        let restored: Container = serde_json::from_str(&saved).unwrap();
        assert_eq!(&restored, &*tree);

        windows.retain(|w| w.id != 4);
        engine.areas.clear();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(frame(&windows, 1), rect(0, 0, 800, 1000));
    }

    #[test]
    fn main_and_stack_puts_the_main_window_beside_a_stack_and_keeps_its_settings() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1600, 1000), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "main-and-stack"}),
        )
        .unwrap();
        let mut engine = Engine {
            focus: Some(1),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let frame =
            |windows: &[Observed], id: WindowId| windows.iter().find(|w| w.id == id).unwrap().frame;
        assert_eq!(frame(&windows, 1), rect(0, 0, 960, 1000));
        assert_eq!(frame(&windows, 2), rect(960, 0, 640, 500));

        windows.push(window(4, "Editor", rect(50, 50, 300, 300)));
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(frame(&windows, 4), rect(960, 0, 640, 333));

        let key = engine.trees.keys().next().unwrap().clone();
        let mut main = engine.main_areas[&key];
        let side = engine.main_shapes.get(&key).cloned();
        let tree = engine.trees.get_mut(&key).unwrap();
        assert!(
            main_stack_action(tree, &mut main, side.as_ref(), actions::Action::MakeMain, 4)
                .unwrap()
        );
        assert_eq!(tree.windows()[0], 4);
        assert!(
            main_stack_action(
                tree,
                &mut main,
                side.as_ref(),
                actions::Action::MoreInMain,
                4
            )
            .unwrap()
        );
        assert!(
            main_stack_action(tree, &mut main, side.as_ref(), actions::Action::Grow, 4).unwrap()
        );
        assert_eq!(
            main,
            main_stack::MainArea {
                count: 2,
                size: Some(65.0)
            }
        );
        assert!(
            main_stack_action(
                tree,
                &mut main,
                side.as_ref(),
                actions::Action::FewerInMain,
                4
            )
            .unwrap()
        );
        assert!(
            main_stack_action(
                tree,
                &mut main,
                side.as_ref(),
                actions::Action::FewerInMain,
                4
            )
            .is_err()
        );
        assert!(
            main_stack_action(tree, &mut main, side.as_ref(), actions::Action::Balance, 4).unwrap()
        );
        assert_eq!(main.size, None);
        assert!(
            !main_stack_action(tree, &mut main, side.as_ref(), actions::Action::Next, 4).unwrap()
        );

        let mut saved = main;
        saved.count = 2;
        engine.main_areas.insert(key.clone(), saved);
        let json = serde_json::to_string(&engine.main_areas).unwrap();
        let back: BTreeMap<String, main_stack::MainArea> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, engine.main_areas);
        engine.areas.clear();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(frame(&windows, 4), rect(0, 0, 960, 500));
        assert_eq!(frame(&windows, 1), rect(0, 500, 960, 500));
    }

    #[test]
    fn an_accordion_follows_focus_and_tiles_ignore_it() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows: Vec<Observed> = (1..=4)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "accordion", "accordionPadding": 30}),
        )
        .unwrap();
        let mut engine = Engine::default();
        let spans = |moves: &[Move]| {
            moves
                .iter()
                .map(|m| (m.id, m.frame.x, m.frame.x + m.frame.width))
                .collect::<Vec<_>>()
        };
        engine.focus = Some(1);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.focus = Some(3);
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(spans(&moves), [(2, 0, 940)]);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());

        let tiles = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &tiles);
        settle(&mut windows, &moves);
        engine.focus = Some(2);
        assert!(engine.step(&screens, &windows, &tiles).is_empty());
    }

    #[test]
    fn a_window_floated_and_tiled_again_returns_to_its_column() {
        use actions::{Action, Direction};
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1200, 600), true)];
        let windows = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (area, gaps) = (rect(0, 0, 1200, 600), tree::InnerGaps::all(0));
        let tree = scenario.engine.trees.get_mut("A").unwrap();
        tree.edit(Action::Join(Direction::Right), 1, area, gaps, 0)
            .unwrap();
        scenario.engine.areas.remove("A");
        let (_, before) = scenario.step();
        assert_eq!(before[&3], rect(600, 0, 600, 600));

        for id in [3, 1, 2] {
            let slot = scenario.engine.float_slot("A", id).unwrap();
            scenario.engine.float_slots.insert(id, slot);
            scenario.engine.float_overrides.insert(id, true);
            scenario.step();
            scenario.engine.float_overrides.remove(&id);
            scenario.step();
            let (moves, after) = scenario.step();
            assert_eq!(after, before, "after floating {id}");
            assert!(moves.is_empty());
        }
    }

    #[test]
    fn reflow_is_deterministic_and_moves_only_affected_windows() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(2, "Editor", rect(10, 10, 300, 300)),
            window(1, "Editor", rect(20, 20, 300, 300)),
            window(3, "Browser", rect(1100, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(1000, 0, 1000, 500)
                },
            ]
        );
        let mut again = Engine::default();
        let mut reversed = windows.clone();
        reversed.reverse();
        assert_eq!(again.step(&screens, &reversed, &config), moves);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows.push(window(4, "Notes", rect(1500, 100, 200, 200)));
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 3,
                    frame: rect(1000, 0, 500, 500)
                },
                Move {
                    id: 4,
                    frame: rect(1500, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn windows_sharing_a_title_and_frame_keep_separate_tiles() {
        let screens = [screen("A", "Built-in", rect(0, 0, 900, 600), true)];
        let mut windows = vec![
            window(7, "Terminal", rect(0, 0, 400, 400)),
            window(8, "Terminal", rect(0, 0, 400, 400)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(moves.len(), 2);
        settle(&mut windows, &moves);
        windows.remove(0);
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 8,
                frame: rect(0, 0, 900, 600)
            }]
        );
        assert_eq!(engine.tiled(), 1);
    }

    #[test]
    fn mixed_size_displays_lay_out_in_their_own_points_and_orientation() {
        let screens = [
            screen("R", "Built-in Retina Display", rect(0, 25, 1512, 957), true),
            screen("P", "DELL", rect(-1080, -600, 1080, 1920), false),
        ];
        let mut windows = vec![
            window(1, "Mail", rect(-900, -400, 400, 400)),
            window(2, "Mail", rect(-900, 400, 400, 400)),
        ];
        let config = TilingConfig::default();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(-1070, -590, 1060, 946)
                },
                Move {
                    id: 2,
                    frame: rect(-1070, 364, 1060, 946)
                },
            ]
        );
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
    }

    #[test]
    fn a_disconnected_display_hands_its_windows_to_the_primary() {
        let both = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "SAMSUNG", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(1200, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&both, &windows, &config);
        settle(&mut windows, &moves);
        let only = [both[0].clone()];
        assert_eq!(
            engine.step(&only, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(500, 0, 500, 500)
                },
            ]
        );
        assert!(engine.step(&[], &windows, &config).is_empty());
    }

    #[test]
    fn manual_drags_retile_once_and_refused_tiles_are_retried_a_few_times() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Editor", rect(0, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[1].frame = rect(400, 50, 400, 300);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[1].frame = rect(1300, 50, 400, 300);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 1000, 500)
                },
                Move {
                    id: 2,
                    frame: rect(1000, 0, 1000, 500)
                },
            ]
        );
        windows[0].frame = rect(0, 0, 1000, 500);
        windows[1].frame = rect(1000, 0, 1000, 700);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        for _ in 0..RETRIES {
            assert_eq!(
                engine.step(&screens, &windows, &config),
                vec![Move {
                    id: 2,
                    frame: rect(1000, 0, 1000, 500)
                }]
            );
        }
        for _ in 0..3 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
    }

    #[test]
    fn a_window_dragged_within_its_display_returns_to_its_tile_once() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Editor", rect(0, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(200, 100, 300, 200);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
        windows[0].frame = rect(0, 0, 600, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        for _ in 0..RETRIES {
            assert_eq!(engine.step(&screens, &windows, &config).len(), 1);
        }
        let moves = engine.step(&screens, &windows, &config);
        assert!(moves.iter().any(|m| m.id == 2));
        settle(&mut windows, &moves);
        for _ in 0..3 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
    }

    #[test]
    fn windows_that_leave_for_a_while_still_restore_to_their_first_frame() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Safari", rect(40, 40, 300, 200)),
            window(2, "Notes", rect(60, 60, 200, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let hidden = windows.remove(0);
        engine.step(&screens, &windows, &config);
        windows.insert(0, hidden);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(
            engine.restore(),
            vec![
                Move {
                    id: 1,
                    frame: rect(40, 40, 300, 200)
                },
                Move {
                    id: 2,
                    frame: rect(60, 60, 200, 300)
                },
            ]
        );
    }

    #[test]
    fn a_gap_change_on_one_display_moves_only_its_windows() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(5, "Browser", rect(1100, 0, 100, 100)),
            window(6, "Mail", rect(1200, 0, 100, 100)),
        ];
        let mut config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(1500, 100, 200, 200);
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let before: Vec<Rect> = windows.iter().map(|w| w.frame).collect();
        assert_eq!(before[0], rect(1667, 0, 333, 500));
        config.displays = vec![rules::DisplayRule {
            name: Some("HISENSE".into()),
            outer: rules::EdgeOverrides {
                top: Some(50),
                ..Default::default()
            },
            ..Default::default()
        }];
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(1667, 50, 333, 450)
                },
                Move {
                    id: 5,
                    frame: rect(1000, 50, 333, 450)
                },
                Move {
                    id: 6,
                    frame: rect(1333, 50, 334, 450)
                },
            ]
        );
        settle(&mut windows, &moves);
        config.displays[0].inner = Some(rules::InnerGapInput::Axes {
            horizontal: Some(20),
            vertical: None,
        });
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(1680, 50, 320, 450)
                },
                Move {
                    id: 5,
                    frame: rect(1000, 50, 320, 450)
                },
                Move {
                    id: 6,
                    frame: rect(1340, 50, 320, 450)
                },
            ]
        );
        config.float = vec![rules::FloatRule {
            app_name: Some("Mail".into()),
            ..Default::default()
        }];
        settle(&mut windows, &moves);
        assert_eq!(engine.step(&screens, &windows, &config).len(), 2);
    }

    #[test]
    fn floating_apps_and_restore_leave_or_return_windows() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(40, 40, 300, 200)),
            window(2, "Calculator", rect(60, 60, 200, 300)),
        ];
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "float": [{"appName": "calculator"}]}),
        )
        .unwrap();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            }]
        );
        settle(&mut windows, &moves);
        assert_eq!(
            engine.restore(),
            vec![Move {
                id: 1,
                frame: rect(40, 40, 300, 200)
            }]
        );
        assert_eq!(engine.tiled(), 0);
    }

    struct Fake {
        windows: Arc<Mutex<Result<Vec<Observed>, String>>>,
        applied: Arc<Mutex<Vec<Move>>>,
    }

    impl Desktop for Fake {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            self.windows.lock().unwrap().clone()
        }
        fn apply(&mut self, moves: &[Move]) {
            self.applied.lock().unwrap().extend_from_slice(moves);
            if let Ok(windows) = &mut *self.windows.lock().unwrap() {
                settle(windows, moves);
            }
        }
    }

    #[test]
    fn the_tiler_pauses_survives_permission_loss_and_retiles_on_return() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let windows = Arc::new(Mutex::new(Ok(vec![window(
            1,
            "Editor",
            rect(5, 5, 50, 50),
        )])));
        let applied = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(Fake {
            windows: windows.clone(),
            applied: applied.clone(),
        }));
        let config = no_gaps();
        let active = Command::Tick { active: true };
        assert_eq!(tiler.run(active, &screens, &config), Ok(1));
        assert_eq!(applied.lock().unwrap().len(), 1);
        assert_eq!(
            tiler.run(Command::Tick { active: false }, &screens, &config),
            Ok(1)
        );
        if let Ok(list) = &mut *windows.lock().unwrap() {
            list[0].frame = rect(100, 100, 200, 200);
        }
        assert_eq!(
            tiler.run(Command::Tick { active: false }, &screens, &config),
            Ok(1)
        );
        assert_eq!(applied.lock().unwrap().len(), 1);
        let saved = std::mem::replace(&mut *windows.lock().unwrap(), Err("denied".into()));
        assert!(tiler.run(active, &screens, &config).is_err());
        assert_eq!(applied.lock().unwrap().len(), 1);
        *windows.lock().unwrap() = saved;
        assert_eq!(tiler.run(active, &screens, &config), Ok(1));
        assert_eq!(
            applied.lock().unwrap().last(),
            Some(&Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            })
        );
        assert_eq!(tiler.run(Command::Restore, &screens, &config), Ok(0));
        assert_eq!(
            applied.lock().unwrap().last(),
            Some(&Move {
                id: 1,
                frame: rect(5, 5, 50, 50)
            })
        );
    }

    #[test]
    fn restore_skips_an_excluded_window_tiled_before_the_rule_even_while_hidden() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let windows = Arc::new(Mutex::new(Ok(vec![
            window(1, "Editor", rect(5, 5, 50, 50)),
            window(2, "Grabit", rect(60, 5, 50, 50)),
        ])));
        let applied = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(Fake {
            windows: windows.clone(),
            applied: applied.clone(),
        }));
        let config = no_gaps();
        assert_eq!(
            tiler.run(Command::Tick { active: true }, &screens, &config),
            Ok(2)
        );
        if let Ok(list) = &mut *windows.lock().unwrap() {
            list.retain(|w| w.id != 2);
        }
        let mut excluded = config.clone();
        excluded.exclude.push(AppRule {
            bundle_id: Some("com.example.Grabit".into()),
            ..AppRule::default()
        });
        applied.lock().unwrap().clear();
        assert_eq!(tiler.run(Command::Restore, &screens, &excluded), Ok(0));
        let moved: Vec<WindowId> = applied.lock().unwrap().iter().map(|m| m.id).collect();
        assert_eq!(moved, [1]);
    }

    struct Hidden {
        hiding: Hiding,
        windows: Arc<Mutex<Vec<Observed>>>,
        topology_reads: Arc<Mutex<usize>>,
    }

    impl Desktop for Hidden {
        fn hiding(&self) -> Hiding {
            self.hiding
        }
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.windows.lock().unwrap().clone())
        }
        fn isolation_topology(&self) -> Result<isolation::Topology, String> {
            *self.topology_reads.lock().unwrap() += 1;
            Ok(vec![(1, rect(0, 0, 1000, 500))])
        }
        fn apply(&mut self, moves: &[Move]) {
            settle(&mut self.windows.lock().unwrap(), moves);
        }
    }

    #[test]
    fn a_tick_reads_the_displays_only_to_check_a_parked_window_that_moved() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = no_gaps();
        let tick = Command::Tick { active: true };
        let (logical, parked) = (rect(0, 0, 500, 500), rect(999, 499, 500, 500));
        for hiding in [Hiding::Minimise, Hiding::Park] {
            let windows = Arc::new(Mutex::new(vec![
                window(1, "Editor", rect(5, 5, 50, 50)),
                window(2, "Mail", parked),
            ]));
            let topology_reads = Arc::new(Mutex::new(0));
            let mut tiler = Tiler::new(Box::new(Hidden {
                hiding,
                windows: windows.clone(),
                topology_reads: topology_reads.clone(),
            }));
            tiler.engine.parked.insert(2);
            tiler.parked_frames.insert(2, (logical, parked));

            for _ in 0..3 {
                tiler.run(tick, &screens, &config).unwrap();
            }
            assert_eq!(*topology_reads.lock().unwrap(), 0, "{hiding:?}");
            let seen = |tiler: &Tiler| tiler.observed.iter().find(|w| w.id == 2).unwrap().frame;
            assert_eq!(seen(&tiler), logical, "{hiding:?}");

            windows.lock().unwrap()[1].frame = rect(100, 100, 500, 300);
            tiler.settled_until = None;
            let moved = tiler.run(tick, &screens, &config);
            match hiding {
                Hiding::Minimise => {
                    assert!(moved.is_ok());
                    assert_eq!(*topology_reads.lock().unwrap(), 0);
                    assert_eq!(seen(&tiler), logical);
                }
                Hiding::Park => {
                    assert!(moved.is_ok());
                    assert_eq!(*topology_reads.lock().unwrap(), 1);
                    assert_eq!(seen(&tiler), logical);
                    assert_eq!(windows.lock().unwrap()[1].frame, parked);
                }
            }
        }
    }

    struct Clamping {
        windows: Vec<Observed>,
        clamp: Arc<Mutex<bool>>,
    }

    impl Desktop for Clamping {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.windows.clone())
        }
        fn apply(&mut self, moves: &[Move]) {
            if !*self.clamp.lock().unwrap() {
                settle(&mut self.windows, moves);
            }
        }
    }

    #[test]
    fn recovery_keeps_windows_whose_frame_was_clamped_for_a_retry() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let clamp = Arc::new(Mutex::new(false));
        let mut tiler = Tiler::new(Box::new(Clamping {
            windows: vec![window(1, "Editor", rect(5, 5, 50, 50))],
            clamp: clamp.clone(),
        }));
        let config = no_gaps();
        assert_eq!(
            tiler.run(Command::Tick { active: true }, &screens, &config),
            Ok(1)
        );
        tiler.engine.originals.insert(1, rect(2000, 5, 50, 50));
        tiler.desktop.apply(&[Move {
            id: 1,
            frame: rect(2000, 5, 50, 50),
        }]);
        *clamp.lock().unwrap() = true;
        assert!(tiler.run(Command::Restore, &screens, &config).is_err());
        assert!(tiler.engine.placed.contains(&1));
        *clamp.lock().unwrap() = false;
        assert_eq!(tiler.run(Command::Restore, &screens, &config), Ok(0));
        assert!(tiler.engine.placed.is_empty());
    }

    #[test]
    fn an_explicit_send_fails_when_the_window_stays_on_its_source_display() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 800, 500), false),
        ];
        let clamp = Arc::new(Mutex::new(true));
        let mut tiler = Tiler::new(Box::new(Clamping {
            windows: vec![window(1, "Editor", rect(5, 5, 50, 50))],
            clamp: clamp.clone(),
        }));
        tiler.sample().unwrap();
        let send = [Move {
            id: 1,
            frame: rect(1005, 5, 50, 50),
        }];
        assert!(tiler.place(&send, &screens).is_err());
        *clamp.lock().unwrap() = false;
        assert_eq!(tiler.place(&send, &screens), Ok(()));
        assert_eq!(tiler.place(&[], &screens), Ok(()));
    }

    #[test]
    fn a_display_command_finds_the_display_beside_or_wraps_to_the_next() {
        use actions::Toward;
        let screens = [
            screen("right", "Right", rect(900, 0, 900, 500), false),
            screen("left", "Left", rect(-900, 0, 900, 500), false),
            screen("main", "Main", rect(0, 0, 900, 500), true),
        ];
        let toward = |here, toward| display_toward(&screens, here, toward).map(|s| s.id.as_str());
        assert_eq!(toward("main", Toward::Left), Ok("left"));
        assert_eq!(toward("main", Toward::Right), Ok("right"));
        assert_eq!(toward("main", Toward::Next), Ok("right"));
        assert_eq!(toward("right", Toward::Next), Ok("left"));
        assert_eq!(toward("left", Toward::Previous), Ok("right"));
        assert_eq!(
            toward("right", Toward::Right),
            Err("There is no display to the right.".into())
        );
        assert!(display_toward(&screens[..1], "right", Toward::Next).is_err());
    }

    #[test]
    fn a_display_command_finds_the_display_above_or_below_from_the_arrangement() {
        use actions::Toward;
        let screens = [
            screen("laptop", "Laptop", rect(200, 1000, 1400, 900), false),
            screen("main", "Main", rect(0, 0, 1800, 1000), true),
            screen("side", "Side", rect(1800, -400, 1000, 1800), false),
        ];
        let toward = |here, toward| display_toward(&screens, here, toward).map(|s| s.id.as_str());
        assert_eq!(toward("main", Toward::Down), Ok("laptop"));
        assert_eq!(toward("laptop", Toward::Up), Ok("main"));
        assert_eq!(toward("side", Toward::Down), Ok("laptop"));
        assert_eq!(
            toward("main", Toward::Up),
            Err("There is no display above.".into())
        );
        assert_eq!(
            toward("laptop", Toward::Down),
            Err("There is no display below.".into())
        );
        let beside = [
            screen("tall", "Tall", rect(0, 0, 1000, 800), true),
            screen("short", "Short", rect(1000, 0, 800, 480), false),
        ];
        assert!(display_toward(&beside, "tall", Toward::Up).is_err());
        assert!(display_toward(&beside, "tall", Toward::Down).is_err());
    }

    #[test]
    fn a_display_command_goes_to_the_display_beside_before_one_off_to_that_side() {
        use actions::Toward;
        let screens = [
            screen("laptop", "Laptop", rect(0, 0, 1512, 982), true),
            screen("above", "Above", rect(-100, -1440, 2560, 1440), false),
            screen("side", "Side", rect(1512, 0, 1920, 1080), false),
        ];
        let toward = |here, toward| display_toward(&screens, here, toward).map(|s| s.id.as_str());
        assert_eq!(toward("laptop", Toward::Right), Ok("side"));
        assert_eq!(toward("side", Toward::Left), Ok("laptop"));
        assert_eq!(toward("laptop", Toward::Up), Ok("above"));
        assert_eq!(toward("above", Toward::Down), Ok("laptop"));
        assert_eq!(toward("above", Toward::Right), Ok("side"));
    }

    #[derive(Default)]
    struct Navigation {
        windows: Vec<Observed>,
        focused: WindowId,
        scans: usize,
        focus_requests: Vec<WindowId>,
        refuse_focus: bool,
        unmanaged_in_front: bool,
        no_active_window: bool,
        reports_no_active_window: bool,
        minimised_in_front: bool,
        active_after_scans: Option<usize>,
        pointer: Option<(i32, i32)>,
        button: bool,
        stale: BTreeSet<WindowId>,
        minimised: Option<WindowId>,
        in_front: Option<WindowId>,
        closed: Vec<WindowId>,
        dialog_in_front: bool,
    }

    struct FixedDialogs(NavigationDesktop);

    impl Desktop for FixedDialogs {
        fn dialogs_only_float(&self) -> bool {
            true
        }
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            self.0.windows()
        }
        fn apply(&mut self, moves: &[Move]) {
            self.0.apply(moves);
        }
        fn focused(&self) -> Result<WindowId, String> {
            self.0.focused()
        }
    }

    struct NavigationDesktop(Arc<Mutex<Navigation>>);

    impl Desktop for NavigationDesktop {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            let mut state = self.0.lock().unwrap();
            state.scans += 1;
            if state
                .active_after_scans
                .is_some_and(|scans| state.scans >= scans)
            {
                state.no_active_window = false;
            }
            Ok(state.windows.clone())
        }
        fn apply(&mut self, moves: &[Move]) {
            settle(&mut self.0.lock().unwrap().windows, moves);
        }
        fn focused(&self) -> Result<WindowId, String> {
            let state = self.0.lock().unwrap();
            if state.unmanaged_in_front || state.no_active_window {
                return Err("No eligible focused window.".into());
            }
            Ok(state.focused)
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            let mut state = self.0.lock().unwrap();
            state.focus_requests.push(id);
            if state.refuse_focus {
                return Err("The requested window did not receive focus.".into());
            }
            state.focused = id;
            state.unmanaged_in_front = false;
            state.no_active_window = false;
            Ok(())
        }
        fn is_in_front(&self, id: WindowId) -> bool {
            !self.0.lock().unwrap().dialog_in_front && self.focused() == Ok(id)
        }
        fn close(&self, id: WindowId) -> Result<(), String> {
            self.0.lock().unwrap().closed.push(id);
            Ok(())
        }
        fn reports_no_active_window(&self) -> bool {
            let state = self.0.lock().unwrap();
            (state.no_active_window || state.minimised_in_front) && state.reports_no_active_window
        }
        fn focused_window_app(&self) -> Option<FocusedWindowApp> {
            if !self.0.lock().unwrap().unmanaged_in_front {
                return None;
            }
            Some(FocusedWindowApp {
                window: None,
                name: Some("Nimble".into()),
                bundle_id: None,
                app_ids: Vec::new(),
            })
        }
        fn pointer(&self) -> Option<(i32, i32)> {
            self.0.lock().unwrap().pointer
        }
        fn button_down(&self) -> bool {
            self.0.lock().unwrap().button
        }
        fn stale(&self) -> BTreeSet<WindowId> {
            self.0.lock().unwrap().stale.clone()
        }
        fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
            let front = self.0.lock().unwrap().in_front?;
            candidates.contains(&front).then_some(front)
        }
        fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
            let state = self.0.lock().unwrap();
            let minimised = state.minimised?;
            Some(
                state
                    .windows
                    .iter()
                    .map(|w| w.id)
                    .chain([minimised])
                    .collect(),
            )
        }
    }

    fn navigation(config: &TilingConfig) -> (Arc<Mutex<Navigation>>, Tiler, [Screen; 1]) {
        navigation_on(config, rect(0, 0, 900, 500))
    }

    fn navigation_on(
        config: &TilingConfig,
        display: Rect,
    ) -> (Arc<Mutex<Navigation>>, Tiler, [Screen; 1]) {
        let screens = [screen("A", "Built-in", display, true)];
        let state = Arc::new(Mutex::new(Navigation {
            windows: (1..=3)
                .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect(),
            focused: 1,
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        for _ in 0..2 {
            tiler
                .run(Command::Tick { active: true }, &screens, config)
                .unwrap();
        }
        state.lock().unwrap().scans = 0;
        (state, tiler, screens)
    }

    fn main_and_stack(size: i32) -> TilingConfig {
        serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "layout": "main-and-stack",
            "mainAndStack": {"size": size},
        }))
        .unwrap()
    }

    fn frame_of(state: &Arc<Mutex<Navigation>>, id: WindowId) -> Rect {
        let state = state.lock().unwrap();
        state.windows.iter().find(|w| w.id == id).unwrap().frame
    }

    fn settle_history(tiler: &mut Tiler, screens: &[Screen], config: &TilingConfig) {
        for _ in 0..2 {
            tiler
                .run(Command::Tick { active: true }, screens, config)
                .unwrap();
        }
    }

    fn all_frames(state: &Arc<Mutex<Navigation>>) -> Vec<(WindowId, Rect)> {
        let state = state.lock().unwrap();
        state.windows.iter().map(|w| (w.id, w.frame)).collect()
    }

    fn frames_after_a_break(config: &TilingConfig, id: WindowId, minimise: bool) -> [Frames; 2] {
        let (state, mut tiler, screens) = navigation(config);
        state.lock().unwrap().focused = id;
        settle_history(&mut tiler, &screens, config);
        let arranged = all_frames(&state).into_iter().collect();
        if minimise {
            let mut held = state.lock().unwrap();
            let index = held.windows.iter().position(|w| w.id == id).unwrap();
            let hidden = held.windows.remove(index);
            held.focused = held.windows[0].id;
            held.minimised = Some(id);
            drop(held);
            settle_history(&mut tiler, &screens, config);
            state.lock().unwrap().windows.push(hidden);
        } else {
            for _ in 0..2 {
                tiler
                    .action(actions::Action::Float, &screens, config)
                    .unwrap();
                settle_history(&mut tiler, &screens, config);
            }
        }
        settle_history(&mut tiler, &screens, config);
        [arranged, all_frames(&state).into_iter().collect()]
    }

    #[test]
    fn moving_focus_into_an_accordion_group_lands_on_the_window_in_front() {
        use actions::{Action, Direction};
        let config = no_gaps();
        for settled in [true, false] {
            let (state, mut tiler, screens) = navigation(&config);
            state.lock().unwrap().focused = 2;
            settle_history(&mut tiler, &screens, &config);
            for action in [Action::Join(Direction::Right), Action::Layout] {
                tiler.action(action, &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
            }
            for (front, other) in [(3, 2), (2, 3)] {
                let mut held = state.lock().unwrap();
                held.focused = 1;
                held.in_front = Some(front);
                drop(held);
                if settled {
                    settle_history(&mut tiler, &screens, &config);
                }
                tiler
                    .action(Action::Focus(Direction::Right), &screens, &config)
                    .unwrap();
                assert_eq!(state.lock().unwrap().focused, front, "not {other}");
            }
        }
    }

    type Frames = BTreeMap<WindowId, Rect>;

    #[test]
    fn a_window_in_a_pair_comes_back_at_its_own_size() {
        use actions::{Action, Direction};
        for (layout, rotated) in [
            (tree::Mode::Tiles, false),
            (tree::Mode::Split, false),
            (tree::Mode::Split, true),
        ] {
            for minimise in [false, true] {
                let config = TilingConfig {
                    layout,
                    ..no_gaps()
                };
                let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1000));
                state.lock().unwrap().focused = 2;
                settle_history(&mut tiler, &screens, &config);
                match (layout, rotated) {
                    (tree::Mode::Tiles, _) => tiler
                        .action(Action::Join(Direction::Right), &screens, &config)
                        .unwrap(),
                    (_, true) => tiler
                        .action(Action::RotateSplit, &screens, &config)
                        .unwrap(),
                    _ => {}
                }
                for _ in 0..3 {
                    tiler.action(Action::Grow, &screens, &config).unwrap();
                }
                settle_history(&mut tiler, &screens, &config);
                let arranged = all_frames(&state);
                let (grown, other) = (frame_of(&state, 2), frame_of(&state, 3));
                assert!((grown.height, grown.width) > (other.height, other.width));

                for id in [2, 3] {
                    state.lock().unwrap().focused = id;
                    settle_history(&mut tiler, &screens, &config);
                    if minimise {
                        let mut held = state.lock().unwrap();
                        let index = held.windows.iter().position(|w| w.id == id).unwrap();
                        let hidden = held.windows.remove(index);
                        held.focused = 1;
                        held.minimised = Some(id);
                        drop(held);
                        settle_history(&mut tiler, &screens, &config);
                        state.lock().unwrap().windows.insert(index, hidden);
                    } else {
                        tiler.action(Action::Float, &screens, &config).unwrap();
                        settle_history(&mut tiler, &screens, &config);
                        tiler.action(Action::Float, &screens, &config).unwrap();
                    }
                    settle_history(&mut tiler, &screens, &config);
                    for (before, after) in arranged.iter().zip(all_frames(&state)) {
                        assert!(
                            before.0 == after.0 && before.1.near(after.1, 1),
                            "{layout:?} {id} {minimise}: {before:?} {after:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_window_that_fills_the_display_fills_it_again_after_it_was_away() {
        use actions::Action;
        let config = no_gaps();
        let full = rect(0, 0, 900, 500);
        for all_at_once in [false, true] {
            let (state, mut tiler, screens) = navigation(&config);
            let tiled = all_frames(&state);
            tiler.action(Action::Fullscreen, &screens, &config).unwrap();
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(frame_of(&state, 1), full);

            let away: Vec<Observed> = {
                let mut held = state.lock().unwrap();
                held.minimised = (!all_at_once).then_some(1);
                held.focused = 2;
                if all_at_once {
                    std::mem::take(&mut held.windows)
                } else {
                    vec![held.windows.remove(0)]
                }
            };
            settle_history(&mut tiler, &screens, &config);
            {
                let mut held = state.lock().unwrap();
                held.windows.extend(away);
                held.focused = 1;
            }
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(frame_of(&state, 1), full, "all at once: {all_at_once}");

            tiler.action(Action::Fullscreen, &screens, &config).unwrap();
            settle_history(&mut tiler, &screens, &config);
            let mut after = all_frames(&state);
            after.sort_by_key(|(id, _)| *id);
            assert_eq!(after, tiled);
        }
    }

    #[test]
    fn a_window_back_from_the_dock_leaves_another_window_filling_the_display() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        tiler.action(Action::Fullscreen, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        let away = {
            let mut held = state.lock().unwrap();
            held.minimised = Some(1);
            held.focused = 2;
            held.windows.remove(0)
        };
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Fullscreen, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        state.lock().unwrap().windows.push(away);
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 2), rect(0, 0, 900, 500));
        assert_eq!(frame_of(&state, 1).width, 300);
    }

    #[test]
    fn a_window_floated_or_minimised_comes_back_to_its_zone() {
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "layout": "zones", "zoneLayout": "halves",
        }))
        .unwrap();
        for id in 1..=3 {
            for minimise in [false, true] {
                let [before, after] = frames_after_a_break(&config, id, minimise);
                assert_eq!(after, before, "window {id}, minimised: {minimise}");
            }
        }
    }

    #[test]
    fn a_window_floated_or_minimised_comes_back_to_the_main_area_or_the_stack() {
        for id in 1..=3 {
            for minimise in [false, true] {
                let [before, after] = frames_after_a_break(&main_and_stack(60), id, minimise);
                assert_eq!(after, before, "window {id}, minimised: {minimise}");
            }
        }
    }

    #[test]
    fn undo_and_redo_step_a_move_back_and_forward_with_a_notice() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        let moved = all_frames(&state);
        assert_ne!(moved, arranged);

        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), arranged);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some("Undid Move right".into())
        );
        assert_eq!(state.lock().unwrap().focused, 1);
        assert_eq!(
            tiler.action(Action::Undo(1), &screens, &config),
            Err(history::NOTHING_TO_UNDO.into())
        );

        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), moved);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some("Redid Move right".into())
        );
        assert_eq!(
            tiler.action(Action::Redo(1), &screens, &config),
            Err(history::NOTHING_TO_REDO.into())
        );
    }

    #[test]
    fn a_new_change_clears_redo_and_focus_moves_record_nothing() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (_state, mut tiler, screens) = navigation(&config);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        assert_eq!(tiler.engine.history.counts(&key), (0, 1));
        let _ = tiler.action(Action::Focus(Direction::Right), &screens, &config);
        assert_eq!(tiler.engine.history.counts(&key), (0, 1));
        tiler.action(Action::Flatten, &screens, &config).ok();
        tiler
            .action(Action::RotateSplit, &screens, &config)
            .unwrap();
        assert_eq!(tiler.engine.history.counts(&key).1, 0);
    }

    #[test]
    fn grow_presses_within_a_second_join_one_step_and_history_keeps_fifty() {
        use actions::{Action, Direction};
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation(&config);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        let before = frame_of(&state, 1).width;
        for _ in 0..3 {
            tiler.action(Action::Grow, &screens, &config).unwrap();
        }
        assert_eq!(tiler.engine.history.counts(&key), (1, 0));
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1).width, before);

        let config = no_gaps();
        settle_history(&mut tiler, &screens, &config);
        for turn in 0..60 {
            let direction = if turn % 2 == 0 {
                Direction::Right
            } else {
                Direction::Left
            };
            tiler
                .action(Action::Move(direction), &screens, &config)
                .ok();
        }
        assert_eq!(tiler.engine.history.counts(&key).0, history::STEPS);
    }

    #[test]
    fn a_bench_run_is_one_step_named_after_the_bench() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        let tree = tiler.engine.trees["A"].clone();
        tiler.begin_bench("Writing", 1, &screens);
        tiler
            .run(Command::Tick { active: false }, &screens, &config)
            .unwrap();
        tiler.engine.set_mode("A", tree::Mode::Accordion);
        tiler.end_bench(1);
        assert_eq!(tiler.engine.history.counts("A"), (0, 0));
        assert_eq!(
            tiler.action(Action::Move(Direction::Right), &screens, &config),
            Ok(())
        );
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.history.counts("A"), (1, 0));
        assert_eq!(tiler.engine.trees["A"].mode, tree::Mode::Accordion);

        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["A"], tree);
        assert_eq!(all_frames(&state), arranged);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some("Undid Writing".into())
        );
        assert_eq!(
            tiler.action(Action::Undo(1), &screens, &config),
            Err(history::NOTHING_TO_UNDO.into())
        );
    }

    #[test]
    fn a_bench_that_takes_over_from_another_keeps_its_own_step() {
        use actions::Action;
        let config = no_gaps();
        let (_state, mut tiler, screens) = navigation(&config);
        let tick = |tiler: &mut Tiler| {
            tiler
                .run(Command::Tick { active: false }, &screens, &config)
                .unwrap();
        };
        tiler.begin_bench("First", 1, &screens);
        tick(&mut tiler);
        tiler.engine.set_mode("A", tree::Mode::Scrolling);
        tiler.begin_bench("Second", 2, &screens);
        tiler.end_bench(1);
        tick(&mut tiler);
        tick(&mut tiler);
        tiler.engine.set_mode("A", tree::Mode::Accordion);
        tiler.end_bench(2);
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.history.counts("A"), (2, 0));

        for (undone, mode) in [
            ("Undid Second", tree::Mode::Scrolling),
            ("Undid First", tree::Mode::Tiles),
        ] {
            tiler.action(Action::Undo(1), &screens, &config).unwrap();
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(tiler.engine.trees["A"].mode, mode);
            assert_eq!(
                tiler.take_layout_change().and_then(|change| change.step),
                Some(undone.into())
            );
        }
    }

    fn workspace_navigation(config: &TilingConfig) -> (Arc<Mutex<Navigation>>, Tiler, [Screen; 1]) {
        let (state, mut tiler, screens) = navigation(config);
        tiler.set_desks(desks(
            &[(1, "Code"), (2, "Code"), (3, "Code")],
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Code")],
        ));
        settle_history(&mut tiler, &screens, config);
        (state, tiler, screens)
    }

    #[test]
    fn windows_hidden_together_come_back_to_a_layout_switched_with_a_key() {
        use actions::{Action, Direction};
        let accordion = TilingConfig {
            layout: tree::Mode::Accordion,
            ..no_gaps()
        };
        for (config, switch) in [
            (no_gaps(), Action::Layout),
            (accordion.clone(), Action::Layout),
            (accordion, Action::Flatten),
        ] {
            let (state, mut tiler, screens) = workspace_navigation(&config);
            for action in [switch, Action::Move(Direction::Right)] {
                tiler.action(action, &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
            }
            let left = tiler.engine.trees["Code"].clone();
            assert_ne!(left.mode, config.layout);
            assert_eq!(left.windows(), [2, 1, 3]);

            let hidden = std::mem::take(&mut state.lock().unwrap().windows);
            settle_history(&mut tiler, &screens, &config);
            state.lock().unwrap().windows = hidden;
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(tiler.engine.trees["Code"].mode, left.mode);
            assert_eq!(tiler.engine.trees["Code"].windows(), [2, 1, 3]);
        }
    }

    #[test]
    fn a_scrolled_window_that_joins_a_float_workspace_comes_back_onto_the_display() {
        let config = TilingConfig {
            layout: tree::Mode::Scrolling,
            ..no_gaps()
        };
        for (shown_at_once, removed) in [(true, true), (true, false), (false, true)] {
            for tiled_by_hand in [true, false] {
                let (state, mut tiler, screens) = workspace_navigation(&config);
                tiler.set_workspace_mode("Mail", tree::Mode::Float).unwrap();
                if tiled_by_hand {
                    for id in [1, 2, 3] {
                        tiler.engine.float_overrides.insert(id, false);
                    }
                }
                settle_history(&mut tiler, &screens, &config);
                let visible = |frame: Rect| {
                    let area = screens[0].work_area;
                    (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x)
                };
                let frames = all_frames(&state);
                assert!(
                    frames
                        .iter()
                        .any(|(_, frame)| visible(*frame) < frame.width),
                    "{frames:?}"
                );
                let members = [(1, "Mail"), (2, "Mail"), (3, "Mail")];
                if !shown_at_once {
                    tiler.engine.parked = [1, 2, 3].into();
                    tiler.set_desks(desks(
                        &members,
                        &[("Code", "A"), ("Mail", "A")],
                        &[("A", "Code")],
                    ));
                    settle_history(&mut tiler, &screens, &config);
                    tiler.engine.parked.clear();
                }
                let mut left = vec![("Mail", "A")];
                if !removed {
                    left.push(("Code", "A"));
                }
                tiler.set_desks(desks(&members, &left, &[("A", "Mail")]));
                settle_history(&mut tiler, &screens, &config);
                for (id, frame) in all_frames(&state) {
                    assert_eq!(
                        visible(frame),
                        frame.width,
                        "at once: {shown_at_once}, removed: {removed}, by hand: {tiled_by_hand}, window {id}: {frame:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_layout_chosen_while_the_windows_are_hidden_is_used_when_they_come_back() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = workspace_navigation(&config);
        tiler.action(Action::Layout, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["Code"].mode, tree::Mode::Accordion);
        let hidden = std::mem::take(&mut state.lock().unwrap().windows);
        settle_history(&mut tiler, &screens, &config);
        tiler
            .switch_workspace_mode(&screens, &config, "Code", Some(tree::Mode::Tiles))
            .unwrap();
        state.lock().unwrap().windows = hidden;
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["Code"].mode, tree::Mode::Tiles);
    }

    #[test]
    fn a_new_default_layout_leaves_a_workspace_with_its_own_layout_alone() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = workspace_navigation(&config);
        tiler
            .switch_workspace_mode(&screens, &config, "Code", Some(tree::Mode::Tiles))
            .unwrap();
        for action in [
            Action::Move(Direction::Right),
            Action::Join(Direction::Left),
            Action::Grow,
        ] {
            tiler.action(action, &screens, &config).unwrap();
            settle_history(&mut tiler, &screens, &config);
        }
        let arranged = all_frames(&state);
        let tree = tiler.engine.trees["Code"].clone();
        for layout in [tree::Mode::Scrolling, tree::Mode::Split, tree::Mode::Tiles] {
            let config = TilingConfig {
                layout,
                ..no_gaps()
            };
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(tiler.engine.trees["Code"], tree, "{layout:?}");
            assert_eq!(all_frames(&state), arranged, "{layout:?}");
        }
    }

    #[test]
    fn a_layout_switch_from_a_key_or_the_overview_undoes_to_the_layout_before() {
        use actions::Action;
        let config = no_gaps();
        let (_state, mut tiler, screens) = workspace_navigation(&config);
        let mode = |tiler: &Tiler| tiler.engine.current_mode(&screens, &config, "Code");
        assert_eq!(mode(&tiler), tree::Mode::Tiles);

        tiler
            .cycle_workspace_mode(&screens, &config, "Code")
            .unwrap();
        assert_eq!(mode(&tiler), tree::Mode::Accordion);
        tiler.take_layout_change();
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        assert_eq!(mode(&tiler), tree::Mode::Tiles);
        assert_eq!(
            tiler
                .take_layout_change()
                .map(|change| (change.layout, change.step)),
            Some((
                tree::Mode::Tiles,
                Some("Undid Cycle Workspace layout".into())
            ))
        );
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Tiles);

        tiler
            .choose_workspace_mode(&screens, &config, "Code", tree::Mode::Scrolling)
            .unwrap();
        assert_eq!(mode(&tiler), tree::Mode::Scrolling);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Tiles);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some("Undid Scrolling".into())
        );

        tiler
            .change_workspace_mode(&screens, &config, "Code", Some(tree::Mode::Accordion))
            .unwrap();
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Tiles);
        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Accordion);
    }

    #[test]
    fn history_stays_through_switches_and_renames_and_goes_with_its_workspace() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (_state, mut tiler, screens) = workspace_navigation(&config);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        assert_eq!(tiler.engine.history.counts("Code"), (1, 0));

        let members = [(1, "Code"), (2, "Code"), (3, "Code")];
        tiler.set_desks(desks(
            &members,
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Mail")],
        ));
        settle_history(&mut tiler, &screens, &config);
        tiler.set_desks(desks(
            &members,
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Code")],
        ));
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.history.counts("Code"), (1, 0));

        tiler.rename_desk("Code", "Work");
        assert_eq!(tiler.engine.history.counts("Code"), (0, 0));
        assert_eq!(tiler.engine.history.counts("Work"), (1, 0));
        tiler.set_desks(desks(&[], &[("Mail", "A")], &[("A", "Mail")]));
        assert_eq!(tiler.engine.history.counts("Work"), (0, 0));
    }

    #[test]
    fn undo_puts_a_floated_window_back_in_its_tile_on_a_display_without_workspaces() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        let tree = tiler.engine.trees["A"].clone();
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.engine.trees["A"].holds(1));

        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["A"], tree);
        assert!(tiler.holds(1));
        assert_eq!(all_frames(&state), arranged);

        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.engine.trees["A"].holds(1));
        assert!(!tiler.holds(1));
    }

    #[test]
    fn undo_takes_back_fill_the_display_and_a_scrolling_column() {
        use actions::{Action, Column};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        tiler.action(Action::Fullscreen, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.fullscreen.get("A"), Some(&1));
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.fullscreen.get("A"), None);
        assert_eq!(all_frames(&state), arranged);

        let scrolling: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "scrolling"}),
        )
        .unwrap();
        let (_state, mut tiler, screens) = navigation(&scrolling);
        let columns = tiler.engine.trees["A"].clone();
        tiler
            .action(Action::Column(Column::TakeIn), &screens, &scrolling)
            .unwrap();
        settle_history(&mut tiler, &screens, &scrolling);
        assert_ne!(tiler.engine.trees["A"], columns);
        tiler.action(Action::Undo(1), &screens, &scrolling).unwrap();
        settle_history(&mut tiler, &screens, &scrolling);
        assert_eq!(tiler.engine.trees["A"], columns);
    }

    #[test]
    fn undo_restores_a_scrolling_column_s_width() {
        use actions::{Action, Column};
        let scrolling: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "scrolling"}),
        )
        .unwrap();
        for column in [Column::CycleWidth, Column::Maximise] {
            let (state, mut tiler, screens) = navigation(&scrolling);
            let arranged = all_frames(&state);
            tiler
                .action(Action::Column(column), &screens, &scrolling)
                .unwrap();
            settle_history(&mut tiler, &screens, &scrolling);
            let changed = all_frames(&state);
            assert_ne!(changed, arranged);
            tiler.action(Action::Undo(1), &screens, &scrolling).unwrap();
            settle_history(&mut tiler, &screens, &scrolling);
            assert_eq!(all_frames(&state), arranged);
            tiler.action(Action::Redo(1), &screens, &scrolling).unwrap();
            settle_history(&mut tiler, &screens, &scrolling);
            assert_eq!(all_frames(&state), changed);
        }
    }

    #[test]
    fn undoing_a_layout_choice_returns_a_workspace_to_float() {
        use actions::Action;
        let config = TilingConfig {
            layout: tree::Mode::Float,
            ..no_gaps()
        };
        let (state, mut tiler, screens) = workspace_navigation(&config);
        let floating = all_frames(&state);
        let mode = |tiler: &Tiler| tiler.engine.current_mode(&screens, &config, "Code");
        assert_eq!(mode(&tiler), tree::Mode::Float);
        tiler
            .choose_workspace_mode(&screens, &config, "Code", tree::Mode::Tiles)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Tiles);
        assert!(tiler.holds(1));
        assert_ne!(all_frames(&state), floating);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Float);
        assert!(!tiler.holds(1));
        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(mode(&tiler), tree::Mode::Tiles);
        assert!(tiler.holds(1));
    }

    fn move_by_hand(state: &Arc<Mutex<Navigation>>, id: WindowId, frame: Rect) {
        settle(&mut state.lock().unwrap().windows, &[Move { id, frame }]);
    }

    #[test]
    fn undo_puts_a_floating_window_back_at_the_place_and_size_it_had() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let place = rect(300, 150, 400, 260);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        move_by_hand(&state, 1, place);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        let tile = frame_of(&state, 1);
        assert_ne!(tile, place);

        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        assert_eq!(frame_of(&state, 1), place);
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1), place);
        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1), tile);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1), place);
    }

    #[test]
    fn undo_puts_the_only_window_back_where_it_floated() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state
            .lock()
            .unwrap()
            .windows
            .retain(|window| window.id == 1);
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        let place = rect(300, 150, 400, 260);
        move_by_hand(&state, 1, place);
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.holds(1));
        assert_eq!(frame_of(&state, 1), place);
    }

    #[test]
    fn undo_leaves_a_floating_window_moved_since_where_it_is() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        state.lock().unwrap().focused = 2;
        settle_history(&mut tiler, &screens, &config);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        let place = rect(300, 150, 400, 260);
        move_by_hand(&state, 1, place);
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1), place);
    }

    #[test]
    fn undoing_a_layout_choice_puts_windows_back_where_they_floated() {
        use actions::Action;
        let config = TilingConfig {
            layout: tree::Mode::Float,
            ..no_gaps()
        };
        for layout in [
            tree::Mode::Tiles,
            tree::Mode::Scrolling,
            tree::Mode::MainAndStack,
        ] {
            let (state, mut tiler, screens) = workspace_navigation(&config);
            let floating = all_frames(&state);
            tiler
                .choose_workspace_mode(&screens, &config, "Code", layout)
                .unwrap();
            settle_history(&mut tiler, &screens, &config);
            let tiled = all_frames(&state);
            assert_ne!(tiled, floating);
            for _ in 0..2 {
                tiler.action(Action::Undo(1), &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
                assert_eq!(all_frames(&state), floating, "{layout:?}");
                tiler.action(Action::Redo(1), &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
                assert_eq!(all_frames(&state), tiled, "{layout:?}");
            }
        }
    }

    #[test]
    fn undo_makes_the_window_that_was_main_main_again() {
        use actions::{Action, Direction};
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), arranged);

        let order = tiler.engine.trees["A"].windows();
        let (main, stacked) = (order[0], order[1]);
        state.lock().unwrap().focused = stacked;
        settle_history(&mut tiler, &screens, &config);
        tiler
            .action(Action::Move(Direction::Left), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_ne!(tiler.engine.trees["A"].windows()[0], main);
        state
            .lock()
            .unwrap()
            .windows
            .push(window(4, "Editor", rect(40, 10, 300, 300)));
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(
            tiler.engine.trees["A"].windows(),
            [&[main, 4], &order[1..]].concat()
        );
    }

    #[test]
    fn undoing_more_in_main_puts_every_window_back() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 3000, 1000));
        state
            .lock()
            .unwrap()
            .windows
            .extend((4..=5).map(|id| window(id, "Editor", rect(40, 10, 300, 300))));
        settle_history(&mut tiler, &screens, &config);
        let arranged = all_frames(&state);
        tiler.action(Action::MoreInMain, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_ne!(all_frames(&state), arranged);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), arranged);
    }

    #[test]
    fn undoing_grow_follows_the_main_size_setting_again() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation(&config);
        tiler.action(Action::Grow, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(frame_of(&state, 1).width, 540);
        settle_history(&mut tiler, &screens, &main_and_stack(70));
        assert_eq!(frame_of(&state, 1).width, 630);
    }

    #[test]
    fn several_steps_at_once_end_where_single_steps_do() {
        use actions::{Action, Direction};
        for layout in [
            tree::Mode::Tiles,
            tree::Mode::Split,
            tree::Mode::MainAndStack,
            tree::Mode::Accordion,
            tree::Mode::Scrolling,
            tree::Mode::Zones,
        ] {
            let config = TilingConfig {
                layout,
                ..no_gaps()
            };
            let run = |jumps: &[Action]| {
                let (state, mut tiler, screens) = navigation(&config);
                for action in [
                    Action::Float,
                    Action::Float,
                    Action::Move(Direction::Right),
                    Action::Float,
                    Action::Float,
                ] {
                    let _ = tiler.action(action, &screens, &config);
                    settle_history(&mut tiler, &screens, &config);
                    if !tiler.holds(1) {
                        move_by_hand(&state, 1, rect(300, 150, 400, 260));
                        settle_history(&mut tiler, &screens, &config);
                    }
                }
                for action in jumps {
                    tiler.action(*action, &screens, &config).unwrap();
                    settle_history(&mut tiler, &screens, &config);
                }
                (all_frames(&state), tiler.holds(1))
            };
            for steps in 1..=4 {
                let undo = vec![Action::Undo(1); steps];
                let at_once = Action::Undo(steps as u8);
                assert_eq!(run(&[at_once]), run(&undo), "{layout:?}: undo {steps}");
                let redo = [undo, vec![Action::Redo(1); steps]].concat();
                let redo_at_once = [at_once, Action::Redo(steps as u8)];
                assert_eq!(run(&redo_at_once), run(&redo), "{layout:?}: redo {steps}");
            }
        }
    }

    #[test]
    fn undo_floats_an_app_its_rule_floats_again() {
        use actions::Action;
        let config = TilingConfig {
            float: vec![AppRule {
                app_name: Some("Editor".into()),
                ..AppRule::default()
            }],
            ..no_gaps()
        };
        let (_state, mut tiler, screens) = workspace_navigation(&config);
        assert!(!tiler.holds(1));
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(tiler.holds(1));
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.holds(1));
        assert_eq!(
            tiler.engine.current_mode(&screens, &config, "Code"),
            tree::Mode::Tiles
        );
        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(tiler.holds(1));
        assert!(!tiler.holds(2));
    }

    #[test]
    fn undo_puts_a_window_dropped_in_a_zone_back_in_its_zone() {
        use actions::Action;
        let config = TilingConfig {
            layout: tree::Mode::Zones,
            zone_layout: Some("thirds".into()),
            ..no_gaps()
        };
        let (state, mut tiler, screens) = navigation(&config);
        settle_history(&mut tiler, &screens, &config);
        let zoned = tiler.engine.zone_assignments["A"].clone();
        let arranged = all_frames(&state);
        let point = (800, 250);
        let target = tiler.engine.targets(1, &screens, &config, point).unwrap();
        let placement = target.placement.unwrap();
        let zone = placement.zone.clone();
        assert_ne!(Some(&zone), zoned.get(&1));
        let frame = frame_of(&state, 1);
        let mut drop = tiler
            .engine
            .drag_at(
                1,
                Rect {
                    x: point.0 - 100,
                    ..frame
                },
                point,
                |_| None,
            )
            .unwrap();
        drop.gesture = placement::Gesture::Place(placement);
        tiler.engine.dropped = Some(drop);
        tiler.engine.begin_drop(&screens);
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.zone_assignments["A"][&1], zone);
        assert_ne!(all_frames(&state), arranged);
        assert_eq!(tiler.engine.history.counts("A"), (1, 0));

        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.zone_assignments["A"], zoned);
        assert_eq!(all_frames(&state), arranged);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some("Undid Drop in zone".into())
        );

        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.zone_assignments["A"][&1], zone);
    }

    #[test]
    fn snap_close_others_reload_and_focus_record_no_step() {
        use actions::{Action, Direction};
        for action in [
            Action::Snap(snap::Snap::LeftHalf),
            Action::CloseWindow,
            Action::CloseOthers,
            Action::Reload,
            Action::Focus(Direction::Left),
            Action::Undo(1),
        ] {
            assert!(!history::records(action), "{action:?}");
        }
        assert!(history::records(Action::Float));
        assert!(history::records(Action::Move(Direction::Left)));
    }

    #[test]
    fn drops_are_named_for_what_they_did() {
        let hit = |zone| dropzone::Hit {
            target: 2,
            zone,
            rect: rect(0, 0, 10, 10),
        };
        let place = placement::Gesture::Place(placement::Placement {
            workspace: "Code".into(),
            display: "A".into(),
            layout: "Halves".into(),
            zone: "left".into(),
        });
        let ordinary = placement::Gesture::Ordinary;
        assert_eq!(
            history::drop_name(&ordinary, Some(hit(dropzone::Zone::Swap))),
            Some("Swap windows")
        );
        assert_eq!(
            history::drop_name(
                &ordinary,
                Some(hit(dropzone::Zone::Insert(dropzone::Edge::Left)))
            ),
            Some("Insert window")
        );
        assert_eq!(history::drop_name(&place, None), Some("Drop in zone"));
        assert_eq!(history::drop_name(&ordinary, None), Some("Insert window"));
        assert_eq!(history::drop_name(&placement::Gesture::Cancel, None), None);
    }

    #[test]
    fn undo_restores_against_the_windows_open_now() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        {
            let mut state = state.lock().unwrap();
            state.windows.retain(|w| w.id != 3);
            state
                .windows
                .push(window(4, "Editor", rect(40, 10, 300, 300)));
        }
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Undo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        let tiled = tiler.engine.trees[&key].windows();
        assert!(!tiled.contains(&3), "{tiled:?}");
        assert!(tiled.contains(&4), "{tiled:?}");
        let frames = all_frames(&state);
        for (_, frame) in &frames {
            assert!(frame.width < 900, "{frames:?}");
        }
    }

    #[test]
    fn undo_and_redo_take_several_steps_at_once_and_list_them_newest_first() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        let arranged = all_frames(&state);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        tiler
            .action(Action::RotateSplit, &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        let names = tiler.step_names(&key);
        assert_eq!(names.undo_steps, ["Rotate split", "Move right"]);
        assert!(names.redo_steps.is_empty());
        let latest = all_frames(&state);

        let undo = names.undo_steps.len() as u8;
        tiler.action(Action::Undo(undo), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), arranged);
        assert_eq!(
            tiler.take_layout_change().and_then(|change| change.step),
            Some(format!("Undid {undo} steps back to Move right"))
        );
        let names = tiler.step_names(&key);
        assert!(names.undo_steps.is_empty());
        assert_eq!(
            names.redo_steps.first().map(String::as_str),
            Some("Move right")
        );

        tiler.action(Action::Redo(50), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), latest);
        let names = tiler.step_names(&key);
        assert_eq!(names.undo_steps.len(), undo as usize);
        assert!(names.redo_steps.is_empty());
        assert_eq!(
            tiler.action(Action::Redo(2), &screens, &config),
            Err(history::NOTHING_TO_REDO.into())
        );
    }

    #[test]
    fn grow_shrink_and_even_out_change_the_main_size_through_a_layout_pass() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation(&config);
        assert_eq!(frame_of(&state, 1).width, 540);
        tiler.action(Action::Grow, &screens, &config).unwrap();
        assert_eq!(frame_of(&state, 1).width, 585);
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(frame_of(&state, 1).width, 585);
        tiler.action(Action::Balance, &screens, &config).unwrap();
        assert_eq!(frame_of(&state, 1).width, 540);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        assert_eq!(tiler.engine.main_areas[&key].size, None);

        let wider = main_and_stack(70);
        tiler
            .run(Command::Tick { active: true }, &screens, &wider)
            .unwrap();
        assert_eq!(frame_of(&state, 1).width, 630);
        assert_eq!(tiler.engine.main_areas[&key].size, None);
    }

    #[test]
    fn the_stack_keeps_its_own_sizes_and_style_across_layout_passes() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, _) = navigation(&config);
        let screens = [screen("A", "Built-in", rect(0, 0, 1600, 1000), true)];
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(frame_of(&state, 2).height, 500);
        state.lock().unwrap().focused = 2;
        tiler.action(Action::Grow, &screens, &config).unwrap();
        let grown = frame_of(&state, 2).height;
        assert!(grown > 500, "{grown}");
        assert_eq!(frame_of(&state, 1).width, 960);
        for _ in 0..2 {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }
        assert_eq!(frame_of(&state, 2).height, grown);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        assert_eq!(tiler.engine.main_areas[&key].size, None);

        tiler.action(Action::Layout, &screens, &config).unwrap();
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert!(tiler.engine.trees[&key].has_accordion());
    }

    #[test]
    fn the_stack_keeps_its_sizes_and_style_when_the_space_on_the_display_changes() {
        use actions::Action;
        let config = main_and_stack(60);
        let dock = |height| [screen("A", "Built-in", rect(0, 0, 1600, height), true)];
        for action in [Action::Grow, Action::Layout] {
            let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 900));
            state.lock().unwrap().focused = 2;
            settle_history(&mut tiler, &screens, &config);
            for _ in 0..if action == Action::Grow { 2 } else { 1 } {
                tiler.action(action, &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
            }
            let chosen = all_frames(&state);

            settle_history(&mut tiler, &dock(860), &config);
            let shorter = frame_of(&state, 2);
            assert_eq!(frame_of(&state, 1), rect(0, 0, 960, 860));
            assert_eq!(
                tiler.engine.trees["A"].has_accordion(),
                action == Action::Layout
            );
            if action == Action::Grow {
                assert!(shorter.height > frame_of(&state, 3).height, "{shorter:?}");
            }

            settle_history(&mut tiler, &screens, &config);
            assert_eq!(all_frames(&state), chosen, "{action:?}");
            assert_eq!(tiler.engine.main_areas["A"].size, None);
        }
    }

    #[test]
    fn a_stack_becomes_an_accordion_only_while_the_display_is_too_short_for_its_tiles() {
        let config = main_and_stack(60);
        let (_state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1000, 900));
        assert!(!tiler.engine.trees["A"].has_accordion());
        let short = [screen("A", "Built-in", rect(0, 0, 1000, 560), true)];
        settle_history(&mut tiler, &short, &config);
        assert!(tiler.engine.trees["A"].has_accordion());
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.engine.trees["A"].has_accordion());
    }

    #[test]
    fn a_crowded_stack_goes_back_to_tiles_when_a_window_closes() {
        let config = main_and_stack(60);
        for grows in [false, true] {
            let (state, mut tiler, _) = navigation_on(&config, rect(0, 0, 1000, 860));
            let display = |height| [screen("A", "Built-in", rect(0, 0, 1000, height), true)];
            let fourth = window(4, "Editor", rect(40, 10, 300, 300));
            state.lock().unwrap().windows.push(fourth);
            settle_history(&mut tiler, &display(860), &config);
            assert!(tiler.engine.trees["A"].has_accordion());
            state.lock().unwrap().windows.pop();
            settle_history(&mut tiler, &display(if grows { 900 } else { 860 }), &config);
            assert!(!tiler.engine.trees["A"].has_accordion(), "{grows}");
        }
    }

    #[test]
    fn a_stack_style_chosen_by_hand_stays_through_a_shortage_of_room() {
        use actions::Action;
        for style in ["tiles", "accordion"] {
            for shrink_first in [false, true] {
                let config: TilingConfig = serde_json::from_value(serde_json::json!({
                    "inner": 0, "outer": 0, "layout": "main-and-stack",
                    "mainAndStack": {"stack": style},
                }))
                .unwrap();
                let (state, mut tiler, tall) = navigation_on(&config, rect(0, 0, 1000, 900));
                let short = [screen("A", "Built-in", rect(0, 0, 1000, 560), true)];
                state.lock().unwrap().focused = 2;
                let now = if shrink_first { &short } else { &tall };
                settle_history(&mut tiler, now, &config);
                let before = tiler.engine.trees["A"].has_accordion();
                tiler.action(Action::Layout, now, &config).unwrap();
                settle_history(&mut tiler, now, &config);
                assert_eq!(tiler.engine.trees["A"].has_accordion(), !before);
                if style == "tiles" && shrink_first {
                    tiler.action(Action::Layout, now, &config).unwrap();
                }
                settle_history(&mut tiler, &short, &config);
                settle_history(&mut tiler, &tall, &config);
                assert_eq!(
                    tiler.engine.trees["A"].has_accordion(),
                    style == "tiles",
                    "{style} {shrink_first}"
                );
            }
        }
    }

    #[test]
    fn move_swaps_a_window_between_the_main_area_and_the_stack() {
        use actions::{Action, Direction};
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1000));
        let tick = |tiler: &mut Tiler| {
            for _ in 0..2 {
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
        };
        tick(&mut tiler);
        assert_eq!(frame_of(&state, 1), rect(0, 0, 960, 1000));
        state.lock().unwrap().focused = 1;
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        tick(&mut tiler);
        assert_eq!(frame_of(&state, 1).x, 960);
        let main = frame_of(&state, 2);
        assert_eq!((main.x, main.width, main.height), (0, 960, 1000));
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        assert_eq!(tiler.engine.main_shapes[&key].main, [2]);

        tiler
            .action(Action::Move(Direction::Left), &screens, &config)
            .unwrap();
        tick(&mut tiler);
        assert_eq!(frame_of(&state, 1), rect(0, 0, 960, 1000));
        assert_eq!(frame_of(&state, 2).x, 960);
    }

    #[test]
    fn changing_the_stack_setting_restyles_every_open_stack() {
        let config = main_and_stack(60);
        let (_, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1000));
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        assert!(!tiler.engine.trees[&key].has_accordion());

        let accordion: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "layout": "main-and-stack",
            "mainAndStack": {"stack": "accordion"},
        }))
        .unwrap();
        tiler
            .run(Command::Tick { active: true }, &screens, &accordion)
            .unwrap();
        assert!(tiler.engine.trees[&key].has_accordion());
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert!(!tiler.engine.trees[&key].has_accordion());
    }

    #[test]
    fn a_window_sent_to_a_hidden_split_workspace_halves_the_tile_last_focused() {
        use actions::Action;
        let arrive = |hidden: bool| {
            let area = rect(0, 0, 1600, 1000);
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": "split"}),
            )
            .unwrap();
            let mut scenario = Scenario::new(
                vec![screen("A", "Built-in", area, true)],
                (1..=3)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .collect(),
                config,
            );
            let mut members = vec![(1, "Code"), (2, "Code"), (3, "Code")];
            let places = [("Code", "A"), ("Mail", "A")];
            scenario.engine.focus = Some(1);
            scenario.engine.desks = desks(&members, &places, &[("A", "Code")]);
            scenario.step();
            let tree = scenario.engine.trees.get_mut("Code").unwrap();
            for action in [Action::RotateSplit, Action::Grow] {
                tree.edit(action, 1, area, tree::InnerGaps::all(0), 0)
                    .unwrap();
            }
            scenario.engine.areas.remove("Code");
            scenario.step();
            let before = scenario.step().1;
            if hidden {
                scenario.engine.focus = None;
                scenario.engine.desks = desks(&members, &places, &[("A", "Mail")]);
                scenario.step();
            }
            members.push((4, "Code"));
            let selected = if hidden { "Mail" } else { "Code" };
            scenario.engine.desks = desks(&members, &places, &[("A", selected)]);
            scenario
                .windows
                .push(window(4, "Editor", rect(40, 10, 300, 300)));
            scenario.step();
            scenario.engine.desks = desks(&members, &places, &[("A", "Code")]);
            scenario.step();
            (before, scenario.step().1)
        };
        let (before, shown) = arrive(false);
        assert_eq!((shown[&2], shown[&3]), (before[&2], before[&3]));
        assert_eq!(shown[&1].width + shown[&4].width, before[&1].width);
        assert_eq!(arrive(true), (before, shown));
    }

    #[test]
    fn split_keeps_move_float_and_join_working_through_layout_passes() {
        use actions::{Action, Direction};
        let config: TilingConfig =
            serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0, "layout": "split"}))
                .unwrap();
        let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1000));
        let tick = |tiler: &mut Tiler| {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        };
        let frames = |state: &Arc<Mutex<Navigation>>| {
            (1..=3).map(|id| frame_of(state, id)).collect::<Vec<_>>()
        };
        tick(&mut tiler);
        let spiral = frames(&state);
        assert_eq!(spiral[0], rect(0, 0, 800, 1000));
        assert_eq!(spiral[1], rect(800, 0, 800, 500));
        assert_eq!(spiral[2], rect(800, 500, 800, 500));

        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        tick(&mut tiler);
        assert_eq!(frame_of(&state, 1).x, 800);
        assert_eq!(frame_of(&state, 2).x, 0);
        tiler
            .action(Action::Move(Direction::Left), &screens, &config)
            .unwrap();
        tick(&mut tiler);
        assert_eq!(frames(&state), spiral);

        tiler.action(Action::Float, &screens, &config).unwrap();
        tick(&mut tiler);
        assert_eq!(
            frame_of(&state, 2).height + frame_of(&state, 3).height,
            1000
        );
        tiler.action(Action::Float, &screens, &config).unwrap();
        tick(&mut tiler);
        let key = tiler.engine.trees.keys().next().unwrap().clone();
        assert_eq!(tiler.engine.trees[&key].mode, tree::Mode::Split);
        assert_eq!(tiler.engine.trees[&key].windows().len(), 3);

        state.lock().unwrap().focused = 1;
        tiler
            .action(Action::Join(Direction::Right), &screens, &config)
            .unwrap();
        tick(&mut tiler);
        let joined = frames(&state);
        assert_ne!(joined, spiral);
        tick(&mut tiler);
        assert_eq!(frames(&state), joined);
        assert_eq!(tiler.engine.trees[&key].mode, tree::Mode::Split);
    }

    #[test]
    fn closing_a_window_in_a_centre_stack_keeps_the_main_window() {
        let wide = [screen("A", "Wide", rect(0, 0, 3000, 1000), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config = main_and_stack(60);
        let mut engine = Engine {
            focus: Some(1),
            ..Engine::default()
        };
        let moves = engine.step(&wide, &windows, &config);
        settle(&mut windows, &moves);
        let frame =
            |windows: &[Observed], id: WindowId| windows.iter().find(|w| w.id == id).unwrap().frame;
        assert_eq!(frame(&windows, 1), rect(600, 0, 1800, 1000));
        assert_eq!(frame(&windows, 3).x, 2400);

        windows.retain(|w| w.id != 3);
        let moves = engine.step(&wide, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(frame(&windows, 1), rect(0, 0, 1800, 1000));
        assert_eq!(frame(&windows, 2), rect(1800, 0, 1200, 1000));
        let key = engine.trees.keys().next().unwrap().clone();
        assert_eq!(engine.main_areas[&key].size, None);
    }

    #[test]
    fn a_centred_main_window_keeps_its_size_when_a_whole_side_closes() {
        for (count, closed) in [(3, vec![2]), (3, vec![3]), (5, vec![2, 4])] {
            let mut scenario = Scenario::new(
                vec![screen("A", "Wide", rect(0, 0, 3000, 1000), true)],
                (1..=count)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .collect(),
                main_and_stack(60),
            );
            scenario.step();
            assert_eq!(scenario.step().1[&1], rect(600, 0, 1800, 1000));

            scenario.windows.retain(|w| !closed.contains(&w.id));
            scenario.step();
            let (moves, frames) = scenario.step();
            assert!(moves.is_empty());
            if count == 3 {
                assert_eq!(frames[&1], rect(0, 0, 1800, 1000), "closed {closed:?}");
            } else {
                assert_eq!(frames[&1], rect(600, 0, 1800, 1000));
                assert_eq!(frames[&3], rect(0, 0, 600, 1000));
                assert_eq!(frames[&5], rect(2400, 0, 600, 1000));
            }

            scenario
                .windows
                .push(window(9, "Editor", rect(10, 10, 300, 300)));
            scenario.step();
            assert_eq!(scenario.step().1[&1], rect(600, 0, 1800, 1000));
            assert_eq!(scenario.engine.main_areas["A"].size, None);
        }
    }

    #[test]
    fn moving_from_an_ultrawide_to_a_laptop_keeps_the_main_window_and_size() {
        let wide = [screen("A", "Wide", rect(0, 0, 3000, 1000), true)];
        let laptop = [screen("A", "Wide", rect(0, 0, 1600, 1000), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config = main_and_stack(60);
        let mut engine = Engine {
            focus: Some(1),
            ..Engine::default()
        };
        let moves = engine.step(&wide, &windows, &config);
        settle(&mut windows, &moves);
        let moves = engine.step(&laptop, &windows, &config);
        settle(&mut windows, &moves);
        let frame =
            |windows: &[Observed], id: WindowId| windows.iter().find(|w| w.id == id).unwrap().frame;
        assert_eq!(frame(&windows, 1), rect(0, 0, 960, 1000));
        assert_eq!(frame(&windows, 2), rect(960, 0, 640, 500));
        let key = engine.trees.keys().next().unwrap().clone();
        assert_eq!(engine.main_areas[&key].size, None);
    }

    #[test]
    fn a_retile_can_reuse_a_reordered_sample_only_if_every_frame_matches() {
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state.lock().unwrap().windows.reverse();
        tiler.engine.invalidate();
        tiler.retile(&screens, Some(&config)).unwrap();
        assert!((1..=3).all(|id| tiler.just_tiled(id)));
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().scans, 1);
        assert!(!(1..=3).any(|id| tiler.just_tiled(id)));

        state.lock().unwrap().windows[0].frame.x += 50;
        tiler.engine.invalidate();
        tiler.retile(&screens, Some(&config)).unwrap();
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().scans, 3);
    }

    #[test]
    fn focus_navigation_uses_the_settled_layout_without_reading_every_window() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let frames_before = state.lock().unwrap().windows.clone();
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        tiler.action(Action::Next, &screens, &config).unwrap();
        tiler.action(Action::Previous, &screens, &config).unwrap();
        tiler
            .action(Action::Focus(Direction::Left), &screens, &config)
            .unwrap();
        let state_now = state.lock().unwrap();
        assert_eq!(state_now.focus_requests, [2, 3, 2, 1]);
        assert_eq!(state_now.focused, 1);
        assert_eq!(state_now.scans, 0);
        assert_eq!(state_now.windows, frames_before);
        drop(state_now);
        assert_eq!(
            tiler.action(Action::Focus(Direction::Left), &screens, &config),
            Err("No tiled window in that direction.".into())
        );
        assert_eq!(state.lock().unwrap().scans, 0);
    }

    #[test]
    fn a_focus_move_at_the_edge_of_any_layout_reads_no_windows() {
        use actions::{Action, Direction};
        for layout in ["tiles", "accordion", "zones", "scrolling"] {
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": layout}),
            )
            .unwrap();
            let (state, mut tiler, screens) = navigation(&config);
            let frames_before = state.lock().unwrap().windows.clone();
            assert_eq!(
                tiler.action(Action::Focus(Direction::Left), &screens, &config),
                Err("No tiled window in that direction.".into()),
                "{layout}"
            );
            let state = state.lock().unwrap();
            assert_eq!(state.scans, 0, "{layout}");
            assert!(state.focus_requests.is_empty(), "{layout}");
            assert_eq!(state.focused, 1, "{layout}");
            assert_eq!(state.windows, frames_before, "{layout}");
            assert_eq!(tiler.engine_focus(), Some(1), "{layout}");
        }
    }

    fn spread(
        screens: &[Screen],
        windows: Vec<Observed>,
        desks: Option<DeskView>,
        config: &TilingConfig,
    ) -> (Arc<Mutex<Navigation>>, Tiler) {
        let state = Arc::new(Mutex::new(Navigation {
            windows,
            focused: 1,
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        if let Some(desks) = desks {
            tiler.set_desks(desks);
        }
        settle_ticks(&mut tiler, screens, config);
        (state, tiler)
    }

    fn settle_ticks(tiler: &mut Tiler, screens: &[Screen], config: &TilingConfig) {
        for _ in 0..3 {
            tiler
                .run(Command::Tick { active: true }, screens, config)
                .unwrap();
        }
    }

    fn frames_of(state: &Arc<Mutex<Navigation>>) -> Vec<(WindowId, Rect)> {
        let mut frames: Vec<_> = state
            .lock()
            .unwrap()
            .windows
            .iter()
            .map(|window| (window.id, window.frame))
            .collect();
        frames.sort_by_key(|(id, _)| *id);
        frames
    }

    #[test]
    fn focus_crosses_to_the_nearest_window_on_the_next_display_at_an_edge() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Portrait", rect(900, -100, 500, 900), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
                window(3, "Mail", rect(910, 10, 300, 300)),
                window(4, "Mail", rect(920, 20, 300, 300)),
            ],
            None,
            &config,
        );
        let focus = |tiler: &mut Tiler, from, direction| {
            state.lock().unwrap().focused = from;
            tiler
                .action(Action::Focus(direction), &screens, &config)
                .map(|()| state.lock().unwrap().focused)
        };
        let nothing = || Err("No tiled window in that direction.".to_owned());

        assert_eq!(focus(&mut tiler, 1, Direction::Right), Ok(2));
        assert_eq!(focus(&mut tiler, 2, Direction::Right), Ok(3));
        assert_eq!(focus(&mut tiler, 4, Direction::Left), Ok(2));
        assert_eq!(focus(&mut tiler, 3, Direction::Up), nothing());
        assert_eq!(focus(&mut tiler, 1, Direction::Left), nothing());
    }

    #[test]
    fn crossing_displays_with_focus_skips_extra_window_scans_and_retiling() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Mail", rect(910, 10, 300, 300)),
            ],
            focused: 1,
            focus_requests: Vec::new(),
            scans: 0,
            refuse_focus: false,
            unmanaged_in_front: false,
            no_active_window: false,
            reports_no_active_window: false,
            minimised_in_front: false,
            active_after_scans: None,
            pointer: None,
            button: false,
            stale: BTreeSet::new(),
            minimised: None,
            in_front: None,
            closed: Vec::new(),
            dialog_in_front: false,
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        settle_ticks(&mut tiler, &screens, &config);
        {
            let mut desktop = state.lock().unwrap();
            desktop.scans = 0;
            desktop.focus_requests.clear();
        }
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        let desktop = state.lock().unwrap();
        assert_eq!(desktop.focused, 2);
        assert_eq!(desktop.focus_requests, [2]);
        assert_eq!(desktop.scans, 0);
        drop(desktop);

        let accordion: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "layout": "accordion",
            "accordionPadding": 30
        }))
        .unwrap();
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Mail", rect(910, 10, 300, 300)),
                window(3, "Notes", rect(920, 10, 300, 300)),
                window(4, "Chat", rect(930, 10, 300, 300)),
            ],
            focused: 4,
            focus_requests: Vec::new(),
            scans: 0,
            refuse_focus: false,
            unmanaged_in_front: false,
            no_active_window: false,
            reports_no_active_window: false,
            minimised_in_front: false,
            active_after_scans: None,
            pointer: None,
            button: false,
            stale: BTreeSet::new(),
            minimised: None,
            in_front: None,
            closed: Vec::new(),
            dialog_in_front: false,
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        settle_ticks(&mut tiler, &screens, &accordion);
        state.lock().unwrap().focused = 1;
        settle_ticks(&mut tiler, &screens, &accordion);
        let spans = |desktop: &Navigation| {
            desktop
                .windows
                .iter()
                .map(|w| (w.id, w.frame.x, w.frame.x + w.frame.width))
                .collect::<Vec<_>>()
        };
        let before = spans(&state.lock().unwrap());
        tiler
            .action(Action::Focus(Direction::Right), &screens, &accordion)
            .unwrap();
        let desktop = state.lock().unwrap();
        assert_ne!(desktop.focused, 1);
        assert_ne!(desktop.focused, 4);
        assert_ne!(spans(&desktop), before);
    }

    #[test]
    fn focus_crosses_displays_from_any_layout_without_reading_every_window() {
        use actions::{Action, Direction};
        for layout in ["tiles", "zones", "scrolling"] {
            let config: TilingConfig = serde_json::from_value(serde_json::json!({
                "inner": 0, "outer": 0, "displays": [{"id": "A", "layout": layout}]
            }))
            .unwrap();
            let screens = [
                screen("A", "Primary", rect(0, 0, 900, 500), true),
                screen("B", "Second", rect(900, 0, 900, 500), false),
            ];
            let (state, mut tiler) = spread(
                &screens,
                vec![
                    window(1, "Editor", rect(10, 10, 300, 300)),
                    window(2, "Editor", rect(20, 10, 300, 300)),
                    window(3, "Mail", rect(910, 10, 300, 300)),
                    window(4, "Mail", rect(920, 10, 300, 300)),
                ],
                None,
                &config,
            );
            state.lock().unwrap().focused = 2;
            settle_ticks(&mut tiler, &screens, &config);
            let frames_before = frames_of(&state);
            {
                let mut desktop = state.lock().unwrap();
                desktop.scans = 0;
                desktop.focus_requests.clear();
            }

            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .unwrap_or_else(|error| panic!("{layout}: {error}"));

            let desktop = state.lock().unwrap();
            assert_eq!(desktop.focused, 3, "{layout}");
            assert_eq!(desktop.focus_requests, [3], "{layout}");
            assert_eq!(desktop.scans, 0, "{layout}");
            drop(desktop);
            assert_eq!(frames_of(&state), frames_before, "{layout}");
            assert_eq!(tiler.engine_focus(), Some(3), "{layout}");
        }
    }

    #[test]
    fn move_carries_the_window_to_the_next_display_beside_its_nearest_window() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
                window(3, "Mail", rect(910, 10, 300, 300)),
                window(4, "Mail", rect(920, 10, 300, 300)),
            ],
            None,
            &config,
        );
        state.lock().unwrap().focused = 2;
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_ticks(&mut tiler, &screens, &config);
        assert_eq!(
            frames_of(&state),
            [
                (1, rect(0, 0, 900, 500)),
                (2, rect(900, 0, 300, 500)),
                (3, rect(1200, 0, 300, 500)),
                (4, rect(1500, 0, 300, 500)),
            ]
        );
        assert_eq!(state.lock().unwrap().focused, 2);

        state.lock().unwrap().focused = 4;
        assert_eq!(
            tiler.action(Action::Move(Direction::Right), &screens, &config),
            Err("No tiled window in that direction.".into())
        );
    }

    #[test]
    fn move_carries_a_tiled_window_onto_a_float_display() {
        use actions::{Action, Direction};
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "displays": [{"id": "B", "layout": "float"}]
        }))
        .unwrap();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
                window(3, "Mail", rect(1000, 40, 300, 300)),
            ],
            None,
            &config,
        );
        state.lock().unwrap().focused = 2;
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_ticks(&mut tiler, &screens, &config);
        let frames = frames_of(&state);
        let moved = frames.iter().find(|(id, _)| *id == 2).unwrap().1;
        assert!(moved.x >= 900, "{frames:?}");
        assert_eq!(
            frames.iter().find(|(id, _)| *id == 1).unwrap().1,
            rect(0, 0, 900, 500)
        );
        assert_eq!(
            frames.iter().find(|(id, _)| *id == 3).unwrap().1,
            rect(1000, 40, 300, 300)
        );
    }

    #[test]
    fn move_carries_a_workspace_window_to_an_empty_display_without_workspaces() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("C", "Below", rect(0, 500, 900, 500), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
            ],
            Some(desks(&[(1, "1"), (2, "1")], &[("1", "A")], &[("A", "1")])),
            &config,
        );
        state.lock().unwrap().focused = 2;
        tiler
            .action(Action::Move(Direction::Down), &screens, &config)
            .unwrap();
        settle_ticks(&mut tiler, &screens, &config);
        assert_eq!(
            frames_of(&state),
            [(1, rect(0, 0, 900, 500)), (2, rect(0, 500, 900, 500))]
        );
        assert_eq!(state.lock().unwrap().focused, 2);
    }

    #[test]
    fn move_carries_the_window_into_a_scrolling_or_zones_display() {
        use actions::{Action, Direction};
        for (layout, landed) in [
            ("scrolling", rect(1008, 0, 684, 500)),
            ("zones", rect(1350, 0, 450, 500)),
        ] {
            let config: TilingConfig = serde_json::from_value(serde_json::json!({
                "inner": 0, "outer": 0, "displays": [{"id": "B", "layout": layout}]
            }))
            .unwrap();
            let screens = [
                screen("A", "Primary", rect(0, 0, 900, 500), true),
                screen("B", "Second", rect(900, 0, 900, 500), false),
            ];
            let (state, mut tiler) = spread(
                &screens,
                vec![
                    window(1, "Editor", rect(10, 10, 300, 300)),
                    window(2, "Editor", rect(20, 10, 300, 300)),
                    window(3, "Mail", rect(910, 10, 300, 300)),
                ],
                None,
                &config,
            );
            state.lock().unwrap().focused = 2;
            tiler
                .action(Action::Move(Direction::Right), &screens, &config)
                .unwrap();
            settle_ticks(&mut tiler, &screens, &config);

            let frames = frames_of(&state);
            assert_eq!(frames[0].1, rect(0, 0, 900, 500), "{layout}: {frames:?}");
            assert_eq!(frames[1].1, landed, "{layout}: {frames:?}");
            assert!(frames[2].1.x >= 900, "{layout}: {frames:?}");
            assert_eq!(state.lock().unwrap().focused, 2);

            tiler
                .action(Action::Focus(Direction::Left), &screens, &config)
                .unwrap();
            tiler
                .action(Action::Focus(Direction::Left), &screens, &config)
                .unwrap_or_default();
            assert_eq!(state.lock().unwrap().focused, 1, "{layout}");
        }
    }

    #[test]
    fn window_keys_act_from_the_last_focused_window_when_an_unmanaged_window_is_in_front() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
                window(3, "Mail", rect(910, 10, 300, 300)),
                window(4, "Mail", rect(920, 20, 300, 300)),
            ],
            focused: 1,
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        let tick = |tiler: &mut Tiler, state: &Arc<Mutex<Navigation>>, focused| {
            state.lock().unwrap().focused = focused;
            for _ in 0..2 {
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
        };
        tick(&mut tiler, &state, 1);
        tick(&mut tiler, &state, 4);
        tick(&mut tiler, &state, 1);
        let in_front = |pointer| {
            let mut state = state.lock().unwrap();
            state.unmanaged_in_front = true;
            state.pointer = pointer;
            state.focus_requests.clear();
        };

        in_front(Some((100, 100)));
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().focus_requests, [2]);

        in_front(Some((1700, 300)));
        tiler
            .action(Action::Focus(Direction::Left), &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().focus_requests, [3]);

        in_front(None);
        assert_eq!(tiler.action(Action::Balance, &screens, &config), Ok(()));
    }

    #[test]
    fn window_keys_act_from_the_last_focused_window_when_the_desktop_reports_no_active_window() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        {
            let mut state = state.lock().unwrap();
            state.no_active_window = true;
            state.reports_no_active_window = true;
            state.pointer = Some((100, 100));
        }
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().focus_requests, [2]);

        state.lock().unwrap().no_active_window = true;
        assert_eq!(tiler.action(Action::Balance, &screens, &config), Ok(()));
    }

    #[test]
    fn a_dialog_on_macos_never_takes_a_tile() {
        let ruled: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0,
            "rules": [{"app": "com.example.Editor", "kind": "dialog", "manage": "float"}],
        }))
        .unwrap();
        let screens = [screen("A", "Built-in", rect(0, 0, 900, 500), true)];
        let mut dialog = window(2, "Editor", rect(300, 100, 300, 200));
        dialog.traits.dialog = true;
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![window(1, "Editor", rect(10, 10, 300, 300)), dialog],
            focused: 2,
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(FixedDialogs(NavigationDesktop(state.clone()))));
        let untouched = |state: &Arc<Mutex<Navigation>>| {
            assert_eq!(frame_of(state, 1), rect(0, 0, 900, 500));
            assert_eq!(frame_of(state, 2), rect(300, 100, 300, 200));
        };
        settle_history(&mut tiler, &screens, &ruled);
        untouched(&state);

        let refusal = tiler
            .action(actions::Action::Float, &screens, &ruled)
            .unwrap_err();
        assert!(refusal.contains("dialog"), "{refusal}");
        settle_history(&mut tiler, &screens, &ruled);
        untouched(&state);

        settle_history(&mut tiler, &screens, &no_gaps());
        untouched(&state);

        tiler.run(Command::Restore, &screens, &no_gaps()).unwrap();
        settle_history(&mut tiler, &screens, &no_gaps());
        untouched(&state);
    }

    #[test]
    fn window_keys_act_from_another_open_window_after_the_focused_one_closes_or_is_minimised() {
        use actions::{Action, Direction};
        let config = no_gaps();
        for minimised in [false, true] {
            let (state, mut tiler, screens) = navigation(&config);
            {
                let mut state = state.lock().unwrap();
                state.windows.retain(|window| window.id != 1);
                state.no_active_window = !minimised;
                state.minimised_in_front = minimised;
                state.reports_no_active_window = true;
                state.pointer = Some((100, 100));
                state.in_front = Some(3);
            }
            settle_history(&mut tiler, &screens, &config);
            tiler
                .action(Action::Focus(Direction::Left), &screens, &config)
                .unwrap();
            assert_eq!(state.lock().unwrap().focus_requests, [2]);
            assert_eq!(tiler.action(Action::Balance, &screens, &config), Ok(()));
        }
    }

    #[test]
    fn window_keys_act_from_the_window_a_key_just_focused_when_none_is_active_by_the_next_check() {
        use actions::{Action, Direction};
        for layout in ["tiles", "main-and-stack", "zones", "scrolling", "accordion"] {
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": layout}),
            )
            .unwrap();
            let (state, mut tiler, screens) = navigation(&config);
            state.lock().unwrap().pointer = Some((100, 100));
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .unwrap();
            let focused = state.lock().unwrap().focused;
            assert_ne!(focused, 1, "{layout}");
            {
                let mut state = state.lock().unwrap();
                state.no_active_window = true;
                state.reports_no_active_window = true;
            }
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
            tiler
                .action(Action::Focus(Direction::Left), &screens, &config)
                .unwrap_or_else(|error| panic!("{layout}: {error}"));
            assert_eq!(state.lock().unwrap().focused, 1, "{layout}");
        }
    }

    #[test]
    fn window_keys_wait_for_a_window_that_is_about_to_become_active() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        {
            let mut state = state.lock().unwrap();
            state.no_active_window = true;
            state.reports_no_active_window = true;
            state.focused = 2;
            state.active_after_scans = Some(3);
        }
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().focus_requests, [3]);
    }

    #[test]
    fn window_keys_find_no_window_when_the_desktop_cannot_say_that_none_is_active() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state.lock().unwrap().no_active_window = true;
        assert_eq!(
            tiler.action(Action::Focus(Direction::Right), &screens, &config),
            Err(NO_FOCUSED_WINDOW.into())
        );
        assert!(state.lock().unwrap().focus_requests.is_empty());
    }

    #[test]
    fn next_and_previous_step_through_the_tiled_windows_from_a_floating_one() {
        use actions::Action;
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "tiles", "float": [{"appName": "Settings"}]}),
        )
        .unwrap();
        for (action, last, expected) in [
            (Action::Next, 1, 2),
            (Action::Previous, 2, 1),
            (Action::Next, 9, 2),
        ] {
            let screens = [screen("A", "Built-in", rect(0, 0, 900, 500), true)];
            let state = Arc::new(Mutex::new(Navigation {
                windows: vec![
                    window(1, "Editor", rect(10, 10, 300, 300)),
                    window(2, "Editor", rect(20, 10, 300, 300)),
                    window(9, "Settings", rect(30, 10, 300, 300)),
                ],
                focused: last,
                ..Navigation::default()
            }));
            let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
            for focused in [last, last, 9, 9] {
                state.lock().unwrap().focused = focused;
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
            assert_eq!(tiler.action(action, &screens, &config), Ok(()));
            assert_eq!(state.lock().unwrap().focus_requests, [expected]);
        }
    }

    #[test]
    fn focus_navigation_reads_the_windows_when_focus_is_refused_or_an_accordion_must_move() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state.lock().unwrap().refuse_focus = true;
        assert!(
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .is_err()
        );
        let refused = state.lock().unwrap();
        assert_eq!(refused.focus_requests, [2, 2]);
        assert_eq!(refused.scans, 1);
        drop(refused);

        let accordion: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "accordion", "accordionPadding": 30}),
        )
        .unwrap();
        let (state, mut tiler, screens) = navigation(&accordion);
        let spans = |state: &Navigation| {
            state
                .windows
                .iter()
                .map(|w| (w.id, w.frame.x, w.frame.x + w.frame.width))
                .collect::<Vec<_>>()
        };
        let before = spans(&state.lock().unwrap());
        tiler
            .action(Action::Focus(Direction::Right), &screens, &accordion)
            .unwrap();
        let after = state.lock().unwrap();
        assert_eq!(after.focus_requests, [2]);
        assert_eq!(after.scans, 0);
        assert_ne!(spans(&after), before);
        drop(after);
        let middle = spans(&state.lock().unwrap());
        tiler
            .action(Action::Focus(Direction::Left), &screens, &accordion)
            .unwrap();
        let returned = state.lock().unwrap();
        assert_eq!(returned.focus_requests, [2, 1]);
        assert_eq!(returned.scans, 0);
        assert_eq!(spans(&returned), before);
        assert_ne!(spans(&returned), middle);
    }

    /// Pins how the layout fast path treats parked and stale windows in each
    /// layout: it declines a parked or stale focused window or target, and the
    /// slow path, which reads every window, handles the move instead.
    #[test]
    fn focus_fast_path_declines_parked_and_stale_windows_in_every_layout() {
        use actions::{Action, Direction};
        for layout in ["tiles", "accordion", "scrolling", "zones"] {
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": layout}),
            )
            .unwrap();
            let (state, mut tiler, screens) = navigation(&config);
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .unwrap();
            let target = state.lock().unwrap().focused;
            assert_ne!(target, 1, "{layout} moves focus");
            for rule in [
                "parked source",
                "stale source",
                "parked target",
                "stale target",
            ] {
                let (state, mut tiler, screens) = navigation(&config);
                let id = if rule.ends_with("source") { 1 } else { target };
                if rule.starts_with("parked") {
                    tiler.engine.parked.insert(id);
                } else {
                    state.lock().unwrap().stale.insert(id);
                }
                let _ = tiler.action(Action::Focus(Direction::Right), &screens, &config);
                let after = state.lock().unwrap();
                let fast = after.scans == 0;
                let skips_parked = layout == "zones" && rule == "parked target";
                assert_eq!(
                    fast, skips_parked,
                    "{layout} with a {rule}: fast path {fast}, requests {:?}",
                    after.focus_requests
                );
                if skips_parked {
                    assert!(
                        !after.focus_requests.contains(&target),
                        "{layout} skips parked"
                    );
                }
            }
        }
    }

    #[test]
    fn slow_zones_focus_skips_a_parked_neighbour() {
        use actions::{Action, Direction};
        let config: TilingConfig =
            serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0, "layout": "zones"}))
                .unwrap();
        let (state, mut tiler, screens) = navigation(&config);
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        let neighbour = state.lock().unwrap().focused;

        let (state, mut tiler, screens) = navigation(&config);
        tiler.engine.windows.get_mut(&1).unwrap().settled = false;
        tiler.engine.parked.insert(neighbour);
        let _ = tiler.action(Action::Focus(Direction::Right), &screens, &config);
        let after = state.lock().unwrap();
        assert!(after.scans > 0, "an unsettled window takes the slow path");
        assert!(
            !after.focus_requests.contains(&neighbour),
            "{:?}",
            after.focus_requests
        );
    }

    #[test]
    fn focus_across_displays_skips_parked_and_stale_windows_on_the_other_display() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let across = |hide: &dyn Fn(&mut Tiler, &mut Navigation)| {
            let state = Arc::new(Mutex::new(Navigation {
                windows: vec![
                    window(1, "Editor", rect(10, 10, 300, 300)),
                    window(2, "Mail", rect(910, 10, 300, 300)),
                    window(3, "Notes", rect(920, 10, 300, 300)),
                ],
                focused: 1,
                ..Navigation::default()
            }));
            let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
            settle_ticks(&mut tiler, &screens, &config);
            hide(&mut tiler, &mut state.lock().unwrap());
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .map(|()| state.lock().unwrap().focused)
        };
        assert_eq!(across(&|_, _| {}), Ok(2));
        assert_eq!(
            across(&|tiler, _| {
                tiler.engine.parked.insert(2);
            }),
            Ok(3)
        );
        assert_eq!(
            across(&|_, desktop| {
                desktop.stale.insert(2);
            }),
            Ok(3)
        );
    }

    #[test]
    fn two_focus_presses_cross_an_empty_display_and_come_back() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Empty", rect(900, 0, 900, 500), false),
            screen("C", "Third", rect(1800, 0, 900, 500), false),
        ];
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Mail", rect(1810, 10, 300, 300)),
            ],
            focused: 1,
            pointer: Some((50, 50)),
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        settle_ticks(&mut tiler, &screens, &config);
        let focus = |tiler: &mut Tiler, direction| {
            tiler
                .action(Action::Focus(direction), &screens, &config)
                .map(|()| state.lock().unwrap().focused)
        };

        assert_eq!(focus(&mut tiler, Direction::Right), Ok(1), "onto B");
        assert_eq!(tiler.key_display(), Some("B"));
        assert_eq!(focus(&mut tiler, Direction::Left), Ok(1), "back to A");
        assert_eq!(tiler.key_display(), None);

        assert_eq!(focus(&mut tiler, Direction::Right), Ok(1));
        assert_eq!(focus(&mut tiler, Direction::Right), Ok(2), "on past B to C");
        assert_eq!(tiler.key_display(), None);

        assert_eq!(focus(&mut tiler, Direction::Left), Ok(2), "onto B again");
        assert_eq!(tiler.key_display(), Some("B"));
        state.lock().unwrap().pointer = Some((60, 60));
        assert_eq!(tiler.key_display(), None, "the pointer moved");
    }

    fn stepped_onto_empty_display(
        config: &TilingConfig,
    ) -> (Arc<Mutex<Navigation>>, Tiler, [Screen; 3]) {
        use actions::{Action, Direction};
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Empty", rect(900, 0, 900, 500), false),
            screen("C", "Third", rect(1800, 0, 900, 500), false),
        ];
        let state = Arc::new(Mutex::new(Navigation {
            windows: vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Mail", rect(1810, 10, 300, 300)),
            ],
            focused: 1,
            pointer: Some((50, 50)),
            ..Navigation::default()
        }));
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(state.clone())));
        settle_ticks(&mut tiler, &screens, config);
        tiler
            .action(Action::Focus(Direction::Right), &screens, config)
            .unwrap();
        assert_eq!(tiler.key_display(), Some("B"));
        (state, tiler, screens)
    }

    #[test]
    fn keys_go_back_to_a_window_that_took_focus_again_after_an_empty_display() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = stepped_onto_empty_display(&config);
        settle_ticks(&mut tiler, &screens, &config);
        assert_eq!(tiler.key_display(), Some("B"), "nothing else took focus");
        for focused in [2, 1] {
            state.lock().unwrap().focused = focused;
            settle_ticks(&mut tiler, &screens, &config);
        }
        assert_eq!(tiler.key_display(), None);
        assert_eq!(tiler.action(Action::Float, &screens, &config), Ok(()));
        assert!(!tiler.holds(1), "the window floats");
    }

    #[test]
    fn new_windows_open_on_the_empty_display_stepped_onto() {
        let config = no_gaps();
        for (takes_focus, pointer, opens_on) in [
            (true, (50, 50), "B"),
            (false, (50, 50), "B"),
            (true, (1000, 60), "B"),
            (true, (60, 60), "A"),
        ] {
            let (state, mut tiler, screens) = stepped_onto_empty_display(&config);
            settle_ticks(&mut tiler, &screens, &config);
            state.lock().unwrap().pointer = Some(pointer);
            settle_ticks(&mut tiler, &screens, &config);
            {
                let mut state = state.lock().unwrap();
                state
                    .windows
                    .push(window(3, "Notes", rect(20, 20, 300, 300)));
                if takes_focus {
                    state.focused = 3;
                }
            }
            settle_ticks(&mut tiler, &screens, &config);
            let frame = state.lock().unwrap().windows[2].frame;
            assert_eq!(
                display_of(&screens, frame).unwrap().id,
                opens_on,
                "takes focus: {takes_focus}, pointer: {pointer:?}"
            );
        }
    }

    #[test]
    fn new_windows_open_beside_the_window_that_took_focus_after_an_empty_display() {
        let config = no_gaps();
        let (state, mut tiler, screens) = stepped_onto_empty_display(&config);
        for focused in [2, 1] {
            state.lock().unwrap().focused = focused;
            settle_ticks(&mut tiler, &screens, &config);
        }
        state
            .lock()
            .unwrap()
            .windows
            .push(window(3, "Notes", rect(1000, 20, 300, 300)));
        settle_ticks(&mut tiler, &screens, &config);
        let frame = state.lock().unwrap().windows[2].frame;
        assert_eq!(display_of(&screens, frame).unwrap().id, "A");
    }

    #[test]
    fn close_window_closes_the_window_in_front_tiled_or_floating() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        tiler
            .action(Action::CloseWindow, &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().closed, [1]);

        tiler.action(Action::Float, &screens, &config).unwrap();
        tiler
            .action(Action::CloseWindow, &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().closed, [1, 1]);
    }

    #[test]
    fn close_window_leaves_the_last_focused_window_open_when_another_is_in_front() {
        use actions::{Action, Direction};
        let config = no_gaps();
        for desktop_in_front in [false, true] {
            let (state, mut tiler, screens) = navigation(&config);
            {
                let mut state = state.lock().unwrap();
                state.unmanaged_in_front = !desktop_in_front;
                state.no_active_window = desktop_in_front;
                state.reports_no_active_window = desktop_in_front;
            }
            assert_eq!(
                tiler.action(Action::CloseWindow, &screens, &config),
                Err("Focus the window to close first.".into())
            );
            assert!(state.lock().unwrap().closed.is_empty());
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .unwrap();
        }
    }

    #[test]
    fn close_window_leaves_a_window_open_while_its_dialog_is_in_front() {
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state.lock().unwrap().dialog_in_front = true;
        assert_eq!(
            tiler.action(actions::Action::CloseWindow, &screens, &config),
            Err("Focus the window to close first.".into())
        );
        assert!(state.lock().unwrap().closed.is_empty());
    }

    #[test]
    fn window_keys_on_an_empty_display_stepped_onto_find_no_window() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = stepped_onto_empty_display(&config);
        let frame = state.lock().unwrap().windows[0].frame;
        for action in [
            Action::Float,
            Action::CloseWindow,
            Action::CloseOthers,
            Action::Next,
            Action::Move(Direction::Left),
            Action::Fullscreen,
            Action::Grow,
        ] {
            assert_eq!(
                tiler.action(action, &screens, &config),
                Err(NO_FOCUSED_WINDOW.into()),
                "{action:?}"
            );
        }
        assert_eq!(state.lock().unwrap().windows[0].frame, frame);
        assert!(tiler.holds(1), "the window on A still tiles");
        assert!(tiler.engine.fullscreen.is_empty());
        assert_eq!(tiler.key_display(), Some("B"));

        assert_eq!(
            tiler.action(Action::Layout, &screens, &config),
            Err("No tiled windows in this Workspace.".into()),
            "the layout key acts on B"
        );
        assert_eq!(
            tiler.focused_workspace("A"),
            "B",
            "Workspace layout keys act on what B shows"
        );
    }

    #[test]
    fn a_focus_key_leaving_an_empty_display_arranges_like_a_normal_crossing() {
        use actions::{Action, Direction};
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "scrolling"}),
        )
        .unwrap();
        let (state, mut tiler, screens) = stepped_onto_empty_display(&config);
        state.lock().unwrap().scans = 0;
        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        let after = state.lock().unwrap();
        assert_eq!(after.focused, 2);
        assert!(after.scans > 0, "the Scrolling strip on C is arranged");
        assert_eq!(tiler.engine.tree_focus.get("C"), Some(&2));
        assert_eq!(tiler.key_display, None);
    }

    #[test]
    fn the_ticks_focus_read_hides_a_parked_window_but_not_a_stale_one() {
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let tick = Command::Tick { active: true };
        tiler.run(tick, &screens, &config).unwrap();
        assert_eq!(tiler.tick_focus(), Some(Some(1)));
        tiler.engine.parked.insert(1);
        assert_eq!(tiler.tick_focus(), Some(None));
        tiler.engine.parked.remove(&1);
        state.lock().unwrap().stale.insert(1);
        tiler.run(tick, &screens, &config).unwrap();
        assert_eq!(tiler.tick_focus(), Some(Some(1)));
    }

    #[test]
    fn close_others_asks_every_window_and_names_the_ones_that_refuse() {
        struct Closing {
            windows: Vec<Observed>,
            refuses: Vec<WindowId>,
            closed_itself: Vec<WindowId>,
            asked: Arc<Mutex<Vec<WindowId>>>,
        }
        impl Desktop for Closing {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                let begun = !self.asked.lock().unwrap().is_empty();
                Ok(self
                    .windows
                    .iter()
                    .filter(|window| !begun || !self.closed_itself.contains(&window.id))
                    .cloned()
                    .collect())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.windows, moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                match self.asked.lock().unwrap().last() {
                    Some(2) => Err("No eligible focused window.".into()),
                    Some(3) => Ok(3),
                    _ => Ok(1),
                }
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.windows
                    .iter()
                    .find(|window| window.id == id && id != 4)
                    .map(|window| window.frame)
                    .ok_or("Frame unavailable.".into())
            }
            fn close(&self, id: WindowId) -> Result<(), String> {
                self.asked.lock().unwrap().push(id);
                if self.refuses.contains(&id) || self.closed_itself.contains(&id) {
                    return Err("Window refused to close.".into());
                }
                Ok(())
            }
        }
        let screens = [screen("A", "Built-in", rect(0, 0, 1600, 1000), true)];
        let config = no_gaps();
        let close = |refuses: &[WindowId], closed_itself: &[WindowId]| {
            let asked = Arc::new(Mutex::new(Vec::new()));
            let mut tiler = Tiler::new(Box::new(Closing {
                windows: ["Editor", "Notes", "Mail", "Chat"]
                    .iter()
                    .zip(1..)
                    .map(|(app, id)| window(id, app, rect(20, 30, 200, 150)))
                    .collect(),
                refuses: refuses.to_vec(),
                closed_itself: closed_itself.to_vec(),
                asked: asked.clone(),
            }));
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
            let result = tiler.action(actions::Action::CloseOthers, &screens, &config);
            let asked = asked.lock().unwrap().clone();
            (asked, result.map(|_| ()))
        };
        assert_eq!(close(&[], &[]), (vec![2, 3, 4], Ok(())));
        assert_eq!(
            close(&[2, 4], &[]),
            (
                vec![2, 3, 4],
                Err("Nimble could not close Chat, Notes.".into())
            )
        );
        assert_eq!(close(&[], &[3]), (vec![2, 3, 4], Ok(())));
    }

    #[test]
    fn window_actions_share_the_engine_and_limit_closing_to_the_display() {
        use actions::Action;
        struct FocusedDesktop {
            windows: Arc<Mutex<Vec<Observed>>>,
            focused: WindowId,
            closed: Arc<Mutex<Vec<WindowId>>>,
        }
        impl Desktop for FocusedDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.windows.lock().unwrap(), moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(self.focused)
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.windows
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.frame)
                    .ok_or("Frame unavailable.".into())
            }
            fn close(&self, id: WindowId) -> Result<(), String> {
                self.closed.lock().unwrap().push(id);
                Ok(())
            }
        }
        let initial = rect(20, 30, 200, 150);
        let screens = [
            screen("A", "Built-in", rect(0, 20, 1000, 600), true),
            screen("B", "External", rect(1000, 0, 1000, 600), false),
        ];
        let windows = Arc::new(Mutex::new(vec![
            window(1, "Editor", initial),
            window(2, "Notes", rect(40, 40, 60, 60)),
            window(3, "Mail", rect(1100, 25, 100, 100)),
        ]));
        let closed = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(FocusedDesktop {
            windows: windows.clone(),
            focused: 1,
            closed: closed.clone(),
        }));
        let config = TilingConfig::default();
        let frame = || windows.lock().unwrap()[0].frame;
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let tiled = frame();
        tiler.action(Action::Fullscreen, &screens, &config).unwrap();
        assert_eq!(frame(), rect(10, 30, 980, 580));
        tiler.action(Action::Fullscreen, &screens, &config).unwrap();
        assert_eq!(frame(), tiled);
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(frame(), initial);
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 3);
        assert_eq!(frame(), tiled);
        tiler
            .action(Action::CloseOthers, &screens, &config)
            .unwrap();
        assert_eq!(*closed.lock().unwrap(), vec![2]);
        closed.lock().unwrap().clear();
        windows.lock().unwrap()[1].frame = rect(1200, 30, 200, 150);
        tiler
            .action(Action::CloseOthers, &screens, &config)
            .unwrap();
        assert!(closed.lock().unwrap().is_empty());
        windows.lock().unwrap()[0].frame = rect(1300, 30, 200, 150);
        tiler
            .action(Action::CloseOthers, &screens, &config)
            .unwrap();
        assert_eq!(*closed.lock().unwrap(), vec![2, 3]);

        tiler
            .run(Command::Tick { active: true }, &screens[1..], &config)
            .unwrap();
        tiler.action(Action::Float, &screens[1..], &config).unwrap();
        assert!(
            screens[1]
                .work_area
                .contains(frame().centre().0, frame().centre().1)
        );
        assert_eq!(
            (frame().width, frame().height),
            (initial.width, initial.height)
        );
    }
    pub(super) fn desks(
        members: &[(WindowId, &str)],
        displays: &[(&str, &str)],
        selected: &[(&str, &str)],
    ) -> DeskView {
        let owned = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect()
        };
        DeskView {
            members: members
                .iter()
                .map(|(id, desk)| (*id, (*desk).to_owned()))
                .collect(),
            displays: owned(displays),
            selected: owned(selected),
            layouts: BTreeMap::new(),
            ..Default::default()
        }
    }

    #[test]
    fn cycling_an_empty_workspace_wraps_from_zones_without_changing_its_default() {
        use tree::Mode;

        struct EmptyDesktop;
        impl Desktop for EmptyDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(Vec::new())
            }

            fn apply(&mut self, _: &[Move]) {}
        }

        let screens = [screen("A", "Display", rect(0, 0, 1200, 800), true)];
        let config = TilingConfig {
            layout: Mode::Zones,
            ..TilingConfig::default()
        };
        let mut tiler = Tiler::new(Box::new(EmptyDesktop));
        tiler.set_desks(desks(
            &[],
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Code")],
        ));
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let mut previous = Mode::Zones;
        for expected in [
            Mode::Tiles,
            Mode::Accordion,
            Mode::Scrolling,
            Mode::Zones,
            Mode::Tiles,
        ] {
            tiler
                .cycle_workspace_mode(&screens, &config, "Code")
                .unwrap();
            assert_eq!(
                tiler.take_layout_change(),
                Some(LayoutChange {
                    display: "A".into(),
                    previous,
                    layout: expected,
                    zone_layout_name: (expected == Mode::Zones).then(|| "Halves".into()),
                    cycle: Mode::CYCLE.to_vec(),
                    sent: None,
                    step: None,
                    refused: None,
                })
            );
            previous = expected;
            assert_eq!(
                tiler.engine.current_mode(&screens, &config, "Code"),
                expected
            );
            assert_eq!(
                tiler.engine.layout_for(&screens, &config, "Code"),
                Mode::Zones
            );
            assert_eq!(
                tiler.engine.current_mode(&screens, &config, "Mail"),
                Mode::Zones
            );
        }
        tiler
            .change_workspace_mode(&screens, &config, "Code", Some(previous))
            .unwrap();
        assert_eq!(tiler.take_layout_change(), None);
    }

    #[test]
    fn dropping_into_zones_switches_the_destination_and_keeps_the_mode_when_empty() {
        use placement::Gesture;
        use tree::Mode;

        let config = TilingConfig {
            layout: Mode::Accordion,
            ..TilingConfig::default()
        };
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1200, 800), true),
            screen("B", "External", rect(1200, 0, 1200, 800), false),
        ];
        let mut engine = Engine {
            desks: desks(
                &[(1, "Code"), (2, "Mail")],
                &[("Code", "A"), ("Mail", "B")],
                &[("A", "Code"), ("B", "Mail")],
            ),
            ..Engine::default()
        };
        let mut windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(1300, 60, 400, 300)),
        ];
        let initial = engine.step(&screens, &windows, &config);
        settle(&mut windows, &initial);
        engine.step(&screens, &windows, &config);
        let point = (2100, 300);
        let target = engine.targets(1, &screens, &config, point).unwrap();
        assert_eq!(target.area.x, 1210);
        assert_eq!(target.preview.workspace.as_deref(), Some("Mail"));
        assert!(target.preview.switches_layout);
        assert_eq!(target.preview.selected, Some(1));
        let expected = target.preview.zones[1].rect;
        windows[0].frame.x = 1850;
        let mut drop = engine
            .drag_at(1, windows[0].frame, point, |_| None)
            .unwrap();
        drop.gesture = Gesture::Place(target.placement.unwrap());
        engine.dropped = Some(drop);
        let placements = engine.step(&screens, &windows, &config);
        assert_eq!(
            placements
                .iter()
                .find(|movement| movement.id == 1)
                .unwrap()
                .frame,
            expected
        );
        assert_eq!(engine.desks.members[&1], "Mail");
        assert_eq!(
            engine.current_mode(&screens, &config, "Code"),
            Mode::Accordion
        );
        assert_eq!(engine.zone_assignments["Mail"][&1], "halves-2");
        assert_eq!(engine.current_mode(&screens, &config, "Mail"), Mode::Zones);
        assert_eq!(
            engine.layout_change.take(),
            Some(LayoutChange {
                display: "B".into(),
                previous: Mode::Accordion,
                layout: Mode::Zones,
                zone_layout_name: Some("Halves".into()),
                cycle: Mode::CYCLE.to_vec(),
                sent: None,
                step: None,
                refused: None,
            })
        );
        settle(&mut windows, &placements);
        assert!(engine.step(&screens, &windows, &config).is_empty());

        engine.step(&screens, &[], &config);
        assert!(!engine.trees.contains_key("Mail"));
        assert_eq!(engine.current_mode(&screens, &config, "Mail"), Mode::Zones);
        engine.step(
            &screens,
            &[window(3, "New", rect(1300, 60, 400, 300))],
            &config,
        );
        assert_eq!(engine.trees["Mail"].mode, Mode::Zones);
        engine.set_mode("Mail", Mode::Tiles);
        assert_eq!(engine.current_mode(&screens, &config, "Mail"), Mode::Tiles);
    }

    #[test]
    fn cancelling_zone_placement_returns_the_window_and_dragging_out_floats_it() {
        use placement::Gesture;
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config = TilingConfig {
            layout: Mode::Zones,
            ..TilingConfig::default()
        };
        let mut engine = Engine::default();
        let original = rect(50, 50, 300, 200);
        let mut windows = vec![window(1, "Editor", original)];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        let snapped = windows[0].frame;
        windows[0].frame.x -= 50;
        let point = (900, 300);
        let mut drop = engine
            .drag_at(1, windows[0].frame, point, |_| None)
            .unwrap();
        drop.gesture = Gesture::Cancel;
        engine.dropped = Some(drop);
        let cancelled = engine.step(&screens, &windows, &config);
        assert_eq!(
            cancelled,
            [Move {
                id: 1,
                frame: snapped
            }]
        );
        settle(&mut windows, &cancelled);
        engine.step(&screens, &windows, &config);

        windows[0].frame.x += 100;
        engine.record_drop(1, windows[0].frame, point.0, point.1);
        let floated = engine.step(&screens, &windows, &config);
        assert_eq!(
            floated,
            [Move {
                id: 1,
                frame: rect(
                    windows[0].frame.x,
                    windows[0].frame.y,
                    original.width,
                    original.height
                )
            }]
        );
        assert_eq!(engine.current_mode(&screens, &config, "A"), Mode::Zones);
        assert!(!engine.zone_assignments.contains_key("A"));
        assert!(engine.is_floating(&windows[0], &config));

        settle(&mut windows, &floated);
        windows[0].frame.x += 50;
        let target = engine.targets(1, &screens, &config, point).unwrap();
        assert!(!target.preview.switches_layout);
        let mut drop = engine
            .drag_at(1, windows[0].frame, point, |_| None)
            .unwrap();
        assert!(drop.hit.is_none());
        drop.gesture = Gesture::Place(target.placement.unwrap());
        engine.dropped = Some(drop);
        engine.step(&screens, &windows, &config);
        assert!(!engine.is_floating(&windows[0], &config));
        assert_eq!(engine.zone_assignments["A"][&1], "halves-2");
    }

    #[test]
    fn a_window_floated_out_of_its_zone_tiles_again_when_the_workspace_leaves_zones() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config = TilingConfig {
            layout: Mode::Zones,
            ..no_gaps()
        };
        let mut engine = Engine::default();
        let mut windows = vec![window(1, "Editor", rect(50, 50, 300, 200))];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        windows[0].frame.x += 100;
        engine.record_drop(1, windows[0].frame, 900, 300);
        let floated = engine.step(&screens, &windows, &config);
        settle(&mut windows, &floated);
        assert!(engine.is_floating(&windows[0], &config));

        engine.set_mode("A", Mode::Tiles);
        let tiled = engine.step(&screens, &windows, &config);
        settle(&mut windows, &tiled);
        assert!(!engine.is_floating(&windows[0], &config));
        assert_eq!(windows[0].frame, rect(0, 0, 1200, 800));

        engine.set_mode("A", Mode::Zones);
        let zoned = engine.step(&screens, &windows, &config);
        settle(&mut windows, &zoned);
        assert!(!engine.is_floating(&windows[0], &config));
    }

    #[test]
    fn a_window_floated_out_of_its_zone_tiles_again_when_the_settings_leave_zones() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let zones = TilingConfig {
            layout: Mode::Zones,
            ..no_gaps()
        };
        let mut engine = Engine::default();
        let mut windows = vec![window(1, "Editor", rect(50, 50, 300, 200))];
        let moves = engine.step(&screens, &windows, &zones);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &zones);
        windows[0].frame.x += 100;
        engine.record_drop(1, windows[0].frame, 900, 300);
        let floated = engine.step(&screens, &windows, &zones);
        settle(&mut windows, &floated);
        assert!(engine.is_floating(&windows[0], &zones));

        let tiles = no_gaps();
        let tiled = engine.step(&screens, &windows, &tiles);
        settle(&mut windows, &tiled);
        assert!(!engine.is_floating(&windows[0], &tiles));
        assert_eq!(windows[0].frame, rect(0, 0, 1200, 800));
    }

    fn two_displays() -> [Screen; 2] {
        [
            screen("A", "Built-in", rect(0, 0, 1200, 800), true),
            screen("B", "External", rect(1200, 0, 1200, 800), false),
        ]
    }

    fn float_on_b() -> TilingConfig {
        serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "displays": [{"id": "B", "layout": "float"}]
        }))
        .unwrap()
    }

    #[test]
    fn a_float_display_leaves_its_windows_where_they_are() {
        let screens = two_displays();
        let config = float_on_b();
        let mut engine = Engine::default();
        let mut windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(1300, 60, 400, 300)),
            window(3, "Notes", rect(1800, 400, 250, 250)),
        ];
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 1,
                frame: rect(0, 0, 1200, 800)
            }]
        );
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.floating_frames.contains_key(&2));
        assert!(engine.floating_frames.contains_key(&3));
        assert!(!engine.trees.contains_key("B"));

        windows[1].frame = rect(1500, 100, 500, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.step(&screens, &windows, &config).is_empty());
    }

    #[test]
    fn choosing_float_frees_tiled_windows_and_choosing_tiles_tiles_them_again() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config = no_gaps();
        let mut engine = Engine::default();
        let mut windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(400, 60, 400, 300)),
        ];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        assert_eq!(windows[0].frame, rect(0, 0, 600, 800));

        engine.set_mode("A", Mode::Float);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(engine.current_mode(&screens, &config, "A"), Mode::Float);
        assert!(!engine.trees.contains_key("A"));
        windows[0].frame = rect(100, 100, 300, 300);
        windows[1].frame = rect(500, 200, 300, 300);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.step(&screens, &windows, &config).is_empty());

        engine.set_mode("A", Mode::Tiles);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let mut frames: Vec<Rect> = windows.iter().map(|w| w.frame).collect();
        frames.sort_by_key(|frame| frame.x);
        assert_eq!(frames, vec![rect(0, 0, 600, 800), rect(600, 0, 600, 800)]);
    }

    #[test]
    fn choosing_float_brings_scrolled_side_windows_back_onto_the_display() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "scrolling"}),
        )
        .unwrap();
        let mut engine = Engine::default();
        let mut windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(400, 60, 400, 300)),
            window(3, "Notes", rect(500, 60, 400, 300)),
        ];
        for _ in 0..3 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        let inside = |frame: &Rect| frame.x >= 0 && frame.x + frame.width <= 1200;
        assert!(!windows.iter().all(|w| inside(&w.frame)), "{windows:?}");

        engine.set_mode("A", Mode::Float);
        for _ in 0..3 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert!(windows.iter().all(|w| inside(&w.frame)), "{windows:?}");
    }

    #[test]
    fn a_window_moved_from_a_float_display_tiles_on_a_tiled_one() {
        let screens = two_displays();
        let config = float_on_b();
        let mut engine = Engine::default();
        let mut windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(1300, 60, 400, 300)),
        ];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);

        windows[1].frame = rect(300, 300, 400, 300);
        let mut moves = engine.step(&screens, &windows, &config);
        moves.extend(engine.step(&screens, &windows, &config));
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        let mut frames: Vec<Rect> = windows.iter().map(|w| w.frame).collect();
        frames.sort_by_key(|frame| frame.x);
        assert_eq!(frames, vec![rect(0, 0, 600, 800), rect(600, 0, 600, 800)]);
    }

    #[test]
    fn a_float_workspace_keeps_its_windows_untiled_on_a_tiled_display() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config = no_gaps();
        let mut desks = desks(
            &[(1, "Code"), (2, "Code")],
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Code")],
        );
        desks.layouts.insert("Code".into(), Mode::Float);
        let mut engine = Engine {
            desks,
            ..Engine::default()
        };
        let windows = vec![
            window(1, "Editor", rect(50, 50, 300, 200)),
            window(2, "Mail", rect(400, 60, 400, 300)),
        ];
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(engine.current_mode(&screens, &config, "Code"), Mode::Float);
        assert!(engine.floating_frames.contains_key(&1));
        assert!(engine.floating_frames.contains_key(&2));
        assert!(!engine.trees.contains_key("Code"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_window_class_rule_applies_to_an_x11_window_started_without_a_desktop_entry() {
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        // X11 names a window without a desktop entry after its `WM_CLASS`.
        let started_from_a_shell = |id, class: &str, frame| Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: None,
            app_name: class.into(),
            traits: Default::default(),
            frame,
        };
        let calculator = rect(300, 200, 240, 320);
        let config = TilingConfig {
            float: vec![rules::AppRule {
                wm_class: Some("XCalc".into()),
                ..rules::AppRule::default()
            }],
            ..no_gaps()
        };
        let mut scenario = Scenario::new(
            screens,
            vec![
                started_from_a_shell(1, "XTerm", rect(10, 10, 300, 200)),
                started_from_a_shell(2, "XCalc", calculator),
            ],
            config,
        );
        let (_, frames) = scenario.step();
        assert_eq!(frames[&1], rect(0, 0, 1200, 800));
        assert_eq!(frames[&2], calculator);
        assert!(scenario.step().0.is_empty());
    }

    #[test]
    fn a_window_floated_by_hand_stays_floating_when_the_workspace_leaves_zones() {
        use tree::Mode;

        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let config = TilingConfig {
            layout: Mode::Zones,
            ..no_gaps()
        };
        let mut engine = Engine::default();
        let mut windows = vec![window(1, "Editor", rect(50, 50, 300, 200))];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.float_overrides.insert(1, true);
        let floated = engine.step(&screens, &windows, &config);
        settle(&mut windows, &floated);
        assert!(engine.is_floating(&windows[0], &config));

        engine.set_mode("A", Mode::Tiles);
        engine.step(&screens, &windows, &config);
        assert!(engine.is_floating(&windows[0], &config));
    }

    #[test]
    fn directional_moves_use_empty_zones_and_swap_with_only_the_front_window() {
        use actions::{Action, Direction};
        use tree::Mode;

        struct ZoneDesktop(Arc<Mutex<Vec<Observed>>>);
        impl Desktop for ZoneDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.0.lock().unwrap().clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.0.lock().unwrap(), moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(1)
            }
            fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
                candidates.last().copied()
            }
        }

        let config = TilingConfig {
            layout: Mode::Zones,
            zone_layout: Some("thirds".into()),
            ..no_gaps()
        };
        let screens = [screen("A", "Display", rect(0, 0, 1200, 800), true)];
        let windows = Arc::new(Mutex::new(vec![
            window(1, "Editor", rect(20, 20, 100, 100)),
            window(2, "Mail", rect(30, 30, 100, 100)),
            window(3, "Notes", rect(40, 40, 100, 100)),
        ]));
        let mut tiler = Tiler::new(Box::new(ZoneDesktop(windows.clone())));
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let assignments = tiler.engine.zone_assignments.get_mut("A").unwrap();
        assignments.insert(2, "thirds-3".into());
        assignments.insert(3, "thirds-3".into());
        tiler.engine.areas.remove("A");

        let right = Action::Move(Direction::Right);
        tiler.action(right, &screens, &config).unwrap();
        assert_eq!(tiler.engine.zone_assignments["A"][&1], "thirds-2");
        assert_eq!(windows.lock().unwrap()[0].frame.x, 400);

        tiler.action(right, &screens, &config).unwrap();
        let assignments = &tiler.engine.zone_assignments["A"];
        assert_eq!(assignments[&1], "thirds-3");
        assert_eq!(assignments[&2], "thirds-3");
        assert_eq!(assignments[&3], "thirds-2");
        let frames: Vec<_> = windows
            .lock()
            .unwrap()
            .iter()
            .map(|window| window.frame.x)
            .collect();
        assert_eq!(frames, [800, 800, 400]);
        assert_eq!(
            tiler.action(right, &screens, &config).unwrap_err(),
            "No zone in that direction."
        );
        assert_eq!(tiler.engine.trees["A"].mode, Mode::Zones);
    }

    #[test]
    fn focusing_into_a_stacked_zone_picks_the_window_in_front() {
        use actions::{Action, Direction};
        use tree::Mode;

        #[derive(Default)]
        struct Stack {
            windows: Vec<Observed>,
            focused: WindowId,
            front: Vec<WindowId>,
        }
        struct ZoneDesktop(Arc<Mutex<Stack>>);
        impl Desktop for ZoneDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.0.lock().unwrap().windows.clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.0.lock().unwrap().windows, moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(self.0.lock().unwrap().focused)
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                let mut state = self.0.lock().unwrap();
                state.focused = id;
                state.front.retain(|window| *window != id);
                state.front.insert(0, id);
                Ok(())
            }
            fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
                let state = self.0.lock().unwrap();
                state
                    .front
                    .iter()
                    .copied()
                    .find(|window| candidates.contains(window))
            }
        }

        let config = TilingConfig {
            layout: Mode::Zones,
            zone_layout: Some("thirds".into()),
            ..no_gaps()
        };
        let screens = [screen("A", "Display", rect(0, 0, 1200, 800), true)];
        let state = Arc::new(Mutex::new(Stack {
            windows: vec![
                window(1, "Editor", rect(20, 20, 100, 100)),
                window(2, "Mail", rect(30, 30, 100, 100)),
                window(3, "Notes", rect(40, 40, 100, 100)),
            ],
            focused: 1,
            front: vec![1, 3, 2],
        }));
        let mut tiler = Tiler::new(Box::new(ZoneDesktop(state.clone())));
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let assignments = tiler.engine.zone_assignments.get_mut("A").unwrap();
        assignments.insert(1, "thirds-1".into());
        assignments.insert(2, "thirds-2".into());
        assignments.insert(3, "thirds-2".into());
        tiler.engine.areas.remove("A");
        for _ in 0..2 {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }

        tiler
            .action(Action::Focus(Direction::Right), &screens, &config)
            .unwrap();
        assert_eq!(state.lock().unwrap().focused, 3);
    }

    #[test]
    fn zones_fill_empty_slots_then_stack_in_the_focused_zone() {
        let config = TilingConfig {
            layout: tree::Mode::Zones,
            ..TilingConfig::default()
        };
        let screens = [screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let mut engine = Engine::default();
        let mut windows = vec![
            window(1, "Notes", rect(0, 20, 50, 50)),
            window(2, "Editor", rect(50, 20, 50, 50)),
        ];
        let initial = engine.step(&screens, &windows, &config);
        assert_eq!(
            initial,
            vec![
                Move {
                    id: 1,
                    frame: rect(10, 10, 586, 780)
                },
                Move {
                    id: 2,
                    frame: rect(604, 10, 586, 780)
                },
            ]
        );
        for m in &initial {
            windows
                .iter_mut()
                .find(|window| window.id == m.id)
                .unwrap()
                .frame = m.frame;
        }
        engine.focus = Some(2);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows.push(window(3, "Mail", rect(100, 20, 50, 50)));
        engine.focus = Some(3);
        let third = engine.step(&screens, &windows, &config);
        assert_eq!(
            third,
            vec![Move {
                id: 3,
                frame: initial[1].frame
            }]
        );
        windows[2].frame = third[0].frame;
        windows.remove(0);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.zone_assignments["A"]
                .values()
                .collect::<BTreeSet<_>>()
                .len(),
            1
        );
        windows.push(window(4, "Terminal", rect(100, 20, 50, 50)));
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 4,
                frame: initial[0].frame
            }]
        );
    }

    #[test]
    fn workspace_zones_refit_and_resume_display_overrides_after_reconnecting() {
        let config = TilingConfig {
            layout: tree::Mode::Accordion,
            zone_layout: Some("halves".into()),
            ..TilingConfig::default()
        };
        let laptop = screen("A", "Built-in", rect(0, 0, 1200, 800), true);
        let desk = screen("B", "Desk", rect(1200, 0, 1500, 900), false);
        let mut engine = Engine {
            desks: desks(&[(1, "Docs")], &[("Docs", "B")], &[("B", "Docs")]),
            ..Engine::default()
        };
        engine
            .desks
            .layouts
            .insert("Docs".into(), tree::Mode::Zones);
        engine
            .desks
            .zone_layouts
            .insert("Docs".into(), "thirds".into());
        engine.desks.display_layouts.insert(
            "Docs".into(),
            BTreeMap::from([(
                "B".into(),
                zones::ZoneSettings {
                    layout: None,
                    zone_layout: Some("main-and-sides".into()),
                },
            )]),
        );
        let mut observed = [window(1, "Notes", rect(1300, 0, 100, 100))];
        let first = engine.step(&[laptop.clone(), desk.clone()], &observed, &config);
        assert_eq!(engine.active_zones["Docs"].id, "main-and-sides");
        observed[0].frame = first[0].frame;
        engine.desks.displays.insert("Docs".into(), "A".into());
        engine.desks.selected = BTreeMap::from([("A".into(), "Docs".into())]);
        let fallback = engine.step(std::slice::from_ref(&laptop), &observed, &config);
        assert_eq!(engine.active_zones["Docs"].id, "thirds");
        assert!(
            laptop
                .work_area
                .contains(fallback[0].frame.x, fallback[0].frame.y)
        );
        observed[0].frame = fallback[0].frame;
        engine.desks.displays.insert("Docs".into(), "B".into());
        engine.desks.selected = BTreeMap::from([("B".into(), "Docs".into())]);
        assert_eq!(engine.step(&[laptop, desk], &observed, &config), first);
    }

    #[test]
    fn cycling_layouts_keeps_the_order_of_windows_moved_between_zones() {
        use tree::Mode;

        let mut scenario = Scenario::new(
            vec![screen("A", "Display", rect(0, 0, 1200, 800), true)],
            vec![
                window(1, "Editor", rect(20, 20, 100, 100)),
                window(2, "Mail", rect(30, 30, 100, 100)),
            ],
            TilingConfig {
                layout: Mode::Zones,
                zone_layout: Some("thirds".into()),
                accordion_padding: 30,
                ..no_gaps()
            },
        );
        scenario.engine.desks = desks(
            &[(1, "Code"), (2, "Code")],
            &[("Code", "A")],
            &[("A", "Code")],
        );
        scenario.step();
        assert!(scenario.step().0.is_empty());

        let point = (1000, 300);
        let target = scenario
            .engine
            .targets(1, &scenario.screens, &scenario.config, point)
            .unwrap();
        scenario.windows[0].frame.x = point.0 - 200;
        let mut drop = scenario
            .engine
            .drag_at(1, scenario.windows[0].frame, point, |_| None)
            .unwrap();
        drop.gesture = placement::Gesture::Place(target.placement.unwrap());
        scenario.engine.dropped = Some(drop);
        let zoned = scenario.step().1;
        assert_eq!(zoned[&1], rect(800, 0, 400, 800));
        assert_eq!(zoned[&2], rect(400, 0, 400, 800));
        assert!(scenario.step().0.is_empty());

        scenario.engine.set_mode("Code", Mode::Tiles);
        let (_, tiled) = scenario.step();
        assert_eq!(tiled[&2], rect(0, 0, 600, 800));
        assert_eq!(tiled[&1], rect(600, 0, 600, 800));
        assert!(scenario.step().0.is_empty());

        scenario.engine.set_mode("Code", Mode::Accordion);
        let (_, accordion) = scenario.step();
        assert_eq!(accordion[&2], rect(0, 0, 1170, 800));
        assert_eq!(accordion[&1], rect(30, 0, 1170, 800));
        assert!(scenario.step().0.is_empty());

        scenario.engine.set_mode("Code", Mode::Zones);
        assert_eq!(scenario.step().1, zoned);
        assert!(scenario.step().0.is_empty());
    }

    #[test]
    fn a_drop_in_a_zone_is_one_step_named_drop_in_zone() {
        use tree::Mode;

        let mut scenario = Scenario::new(
            vec![screen("A", "Display", rect(0, 0, 1200, 800), true)],
            vec![
                window(1, "Editor", rect(20, 20, 100, 100)),
                window(2, "Mail", rect(30, 30, 100, 100)),
            ],
            TilingConfig {
                layout: Mode::Zones,
                zone_layout: Some("thirds".into()),
                ..no_gaps()
            },
        );
        scenario.engine.desks = desks(
            &[(1, "Code"), (2, "Code")],
            &[("Code", "A")],
            &[("A", "Code")],
        );
        scenario.step();
        let (moves, placed) = scenario.step();
        assert!(moves.is_empty());

        let point = (1000, 300);
        let target = scenario
            .engine
            .targets(1, &scenario.screens, &scenario.config, point)
            .unwrap();
        scenario.windows[0].frame.x = point.0 - 200;
        let mut drop = scenario
            .engine
            .drag_at(1, scenario.windows[0].frame, point, |_| None)
            .unwrap();
        drop.gesture = placement::Gesture::Place(target.placement.unwrap());
        scenario.engine.dropped = Some(drop);
        scenario.engine.begin_drop(&scenario.screens);
        let zoned = scenario.step().1;
        assert_ne!(zoned, placed);
        assert!(scenario.step().0.is_empty());
        assert_eq!(
            scenario.engine.history.names("Code").undo_steps,
            ["Drop in zone"]
        );

        scenario
            .engine
            .step_many("Code", history::Way::Undo, 1, &scenario.screens)
            .unwrap();
        scenario.step();
        assert_eq!(scenario.step().1, placed);
    }

    #[test]
    fn changing_a_workspace_mode_to_zones_between_the_first_and_second_steps_relayouts() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(&[(1, "Docs")], &[("Docs", "A")], &[("A", "Docs")]),
            ..Engine::default()
        };
        let mut windows = [window(1, "Editor", rect(10, 10, 100, 100))];
        let first = engine.step(&screens, &windows, &config);
        assert_eq!(
            first,
            [Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            }]
        );
        settle(&mut windows, &first);
        engine
            .desks
            .layouts
            .insert("Docs".into(), tree::Mode::Zones);
        let second = engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Docs"].mode, tree::Mode::Zones);
        assert_eq!(
            second,
            [Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
    }

    #[test]
    fn window_apps_follow_the_tiling_order_then_the_other_known_windows() {
        let mut tiler = Tiler::new(Box::new(Fake {
            windows: Arc::new(Mutex::new(Ok(Vec::new()))),
            applied: Arc::new(Mutex::new(Vec::new())),
        }));
        let mut design = Container::default();
        design.insert(5);
        design.insert(2);
        tiler.engine.trees.insert("Design".into(), design);
        tiler.engine.apps.insert(
            2,
            Arc::new(TrackedApp {
                bundle_id: None,
                app_ids: Vec::new(),
                name: "Safari".into(),
                traits: Default::default(),
            }),
        );
        tiler.engine.apps.insert(
            5,
            Arc::new(TrackedApp {
                bundle_id: None,
                app_ids: Vec::new(),
                name: "Mail".into(),
                traits: Default::default(),
            }),
        );
        tiler.observed = vec![window(1, "Notes", rect(0, 0, 10, 10))];
        assert_eq!(
            tiler.window_apps(),
            [
                (5, "Mail".to_owned()),
                (2, "Safari".to_owned()),
                (1, "Notes".to_owned())
            ]
        );
    }

    #[test]
    fn a_window_that_changes_app_is_remembered_by_its_new_app() {
        let screens = vec![screen("A", "DELL", rect(0, 0, 1000, 500), true)];
        let windows = vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Editor", rect(20, 20, 100, 100)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        scenario.step();
        let names = |scenario: &Scenario| {
            scenario
                .engine
                .apps
                .iter()
                .map(|(id, app)| (*id, app.name.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&scenario),
            [(1, "Editor".to_owned()), (2, "Editor".to_owned())]
        );

        scenario.windows[1].app_name = "Browser".into();
        scenario.step();
        assert_eq!(
            names(&scenario),
            [(1, "Editor".to_owned()), (2, "Browser".to_owned())]
        );

        scenario.windows[1].app_name = "Editor".into();
        scenario.step();
        scenario.step();
        assert_eq!(
            names(&scenario),
            [(1, "Editor".to_owned()), (2, "Editor".to_owned())]
        );
    }

    #[test]
    fn a_workspace_layout_wins_over_its_display_and_the_default() {
        let screens = vec![screen("B", "DELL", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Browser", rect(20, 20, 100, 100)),
        ];
        let mut config = no_gaps();
        config.displays = vec![rules::DisplayRule {
            id: Some("B".into()),
            layout: Some(tree::Mode::Accordion),
            ..Default::default()
        }];
        let mut engine = Engine {
            desks: desks(
                &[(1, "Design"), (2, "Design")],
                &[("Design", "B")],
                &[("B", "Design")],
            ),
            ..Engine::default()
        };
        engine
            .desks
            .layouts
            .insert("Design".into(), tree::Mode::Tiles);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Tiles);

        engine.trees.get_mut("Design").unwrap().mode = tree::Mode::Accordion;
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Accordion);

        engine.trees.get_mut("Design").unwrap().mode = tree::Mode::Tiles;
        engine.desks.layouts.clear();
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Accordion);

        config.displays.clear();
        config.layout = tree::Mode::Accordion;
        engine
            .desks
            .layouts
            .insert("Design".into(), tree::Mode::Tiles);
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Tiles);
    }

    #[test]
    fn a_workspace_takes_the_layout_of_the_display_it_moves_to() {
        let screens = vec![
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "DELL", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(1100, 10, 100, 100)),
            window(2, "Browser", rect(1200, 20, 100, 100)),
        ];
        let mut config = no_gaps();
        config.displays = vec![rules::DisplayRule {
            id: Some("B".into()),
            layout: Some(tree::Mode::Accordion),
            ..Default::default()
        }];
        let mut engine = Engine {
            desks: desks(
                &[(1, "Design"), (2, "Design")],
                &[("Design", "B")],
                &[("B", "Design")],
            ),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Accordion);

        engine.desks.displays.insert("Design".into(), "A".into());
        engine.desks.selected.clear();
        engine.desks.selected.insert("A".into(), "Design".into());
        for _ in 0..3 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Tiles);

        engine.desks.displays.insert("Design".into(), "B".into());
        engine.desks.selected.clear();
        engine.desks.selected.insert("B".into(), "Design".into());
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["Design"].mode, tree::Mode::Accordion);
    }

    #[test]
    fn a_layout_chosen_for_one_display_keeps_the_arrangement_on_the_others() {
        use actions::{Action, Direction};
        let screens = vec![
            screen("A", "Built-in", rect(0, 0, 900, 500), true),
            screen("B", "External", rect(900, 0, 900, 500), false),
        ];
        let windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(10, 10, 100, 100)),
            window(3, "Terminal", rect(20, 20, 100, 100)),
            window(4, "Mail", rect(1000, 0, 100, 100)),
            window(5, "Chat", rect(1010, 10, 100, 100)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let area = scenario.engine.areas["A"].1;
        scenario
            .engine
            .trees
            .get_mut("A")
            .unwrap()
            .edit(
                Action::Join(Direction::Right),
                1,
                area,
                tree::InnerGaps::all(0),
                0,
            )
            .unwrap();
        scenario.engine.areas.remove("A");
        let (_, before) = scenario.step();
        scenario.config.displays = vec![rules::DisplayRule {
            id: Some("B".into()),
            layout: Some(tree::Mode::Accordion),
            ..Default::default()
        }];
        scenario.step();
        let (_, after) = scenario.step();
        assert_eq!(scenario.engine.trees["B"].mode, tree::Mode::Accordion);
        for id in 1..=3 {
            assert_eq!(after[&id], before[&id], "window {id}");
        }
    }

    #[test]
    fn a_gap_only_display_rule_keeps_the_trees() {
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(10, 10, 100, 100)),
        ];
        let mut config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);
        engine.trees.get_mut("A").unwrap().mode = tree::Mode::Accordion;
        config.displays = vec![rules::DisplayRule {
            id: Some("A".into()),
            inner: Some(rules::InnerGapInput::Axes {
                horizontal: Some(4),
                vertical: None,
            }),
            ..Default::default()
        }];
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["A"].mode, tree::Mode::Accordion);
        config.displays[0].layout = Some(tree::Mode::Tiles);
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["A"].mode, tree::Mode::Tiles);
    }

    #[test]
    fn a_new_float_rule_floats_its_app_and_keeps_the_other_windows_in_place() {
        use actions::{Action, Direction};
        let screens = vec![screen("A", "Built-in", rect(0, 0, 900, 500), true)];
        let windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(10, 10, 100, 100)),
            window(3, "Terminal", rect(20, 20, 100, 100)),
            window(4, "Calculator", rect(30, 30, 100, 100)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let area = scenario.engine.areas["A"].1;
        scenario
            .engine
            .trees
            .get_mut("A")
            .unwrap()
            .edit(
                Action::Move(Direction::Right),
                1,
                area,
                tree::InnerGaps::all(0),
                0,
            )
            .unwrap();
        scenario.engine.areas.remove("A");
        scenario.step();
        assert_eq!(scenario.engine.trees["A"].windows(), [2, 1, 3, 4]);

        scenario.config.float = vec![rules::FloatRule {
            app_name: Some("Calculator".into()),
            ..Default::default()
        }];
        scenario.step();
        scenario.step();
        assert_eq!(scenario.engine.trees["A"].windows(), [2, 1, 3]);
        let (moves, _) = scenario.step();
        assert!(moves.is_empty());
    }

    #[test]
    fn closing_a_fullscreen_window_lets_zone_drops_onto_its_workspace_again() {
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(10, 10, 100, 100)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        scenario.engine.fullscreen.insert("A".into(), 1);
        scenario.engine.areas.remove("A");
        scenario.step();
        assert!(
            scenario
                .engine
                .targets(2, &scenario.screens, &scenario.config, (100, 100))
                .is_none()
        );
        scenario.windows.retain(|window| window.id != 1);
        scenario.step();
        assert!(
            scenario
                .engine
                .targets(2, &scenario.screens, &scenario.config, (100, 100))
                .is_some()
        );
    }

    #[test]
    fn closing_a_window_keeps_joined_windows_stacked_when_side_gaps_turn_the_area_upright() {
        use actions::{Action, Direction};
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1000, 1000), true)];
        let windows = (1..=4)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 100, 100)))
            .collect();
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": {"top": 0, "bottom": 0, "left": 100, "right": 100}
        }))
        .unwrap();
        let mut scenario = Scenario::new(screens, windows, config);
        scenario.step();
        let (_, area, gaps) = scenario.engine.areas["A"].clone();
        assert!(area.height > area.width);
        scenario
            .engine
            .trees
            .get_mut("A")
            .unwrap()
            .edit(Action::Join(Direction::Down), 2, area, gaps, 0)
            .unwrap();
        scenario.engine.areas.remove("A");
        let (_, joined) = scenario.step();
        assert_eq!(joined[&2].y, joined[&3].y);
        scenario.windows.retain(|window| window.id != 4);
        scenario.step();
        let (_, after) = scenario.step();
        assert_eq!(after[&2].y, after[&3].y, "{after:?}");
        assert_ne!(after[&2].x, after[&3].x, "{after:?}");
    }

    #[test]
    fn capture_reads_both_desk_trees_without_placing_or_registering_windows() {
        struct CaptureDesktop;
        impl Desktop for CaptureDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                panic!("capture must not enumerate")
            }
            fn apply(&mut self, _: &[Move]) {
                panic!("capture must not place")
            }
            fn stale(&self) -> BTreeSet<WindowId> {
                BTreeSet::from([2])
            }
        }
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let windows = vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Editor", rect(20, 20, 100, 100)),
            window(3, "Mail", rect(30, 30, 100, 100)),
        ];
        let mut tiler = Tiler::new(Box::new(CaptureDesktop));
        tiler.engine.desks = desks(
            &[(1, "1"), (2, "1"), (3, "2")],
            &[("1", "A"), ("2", "A")],
            &[("A", "1")],
        );
        tiler.engine.step(&screens, &windows, &no_gaps());
        tiler.observed = windows;
        assert_eq!(
            tiler.capture_order(),
            [(1, "1".into(), 0), (3, "2".into(), 0)]
        );
        tiler.engine.desks.members.remove(&1);
        assert_eq!(tiler.capture_order(), [(3, "2".into(), 0)]);
        tiler.observed.clear();
        assert!(tiler.capture_order().is_empty());
    }

    #[test]
    fn a_zone_layout_with_its_own_spacing_frames_its_zones_with_it() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut engine = Engine {
            desks: desks(
                &[(1, "Docs"), (2, "Docs")],
                &[("Docs", "A")],
                &[("A", "Docs")],
            ),
            ..Engine::default()
        };
        engine
            .desks
            .layouts
            .insert("Docs".into(), tree::Mode::Zones);
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "zoneLayout": "wide",
            "zoneLayouts": [{
                "id": "wide",
                "name": "Wide",
                "zones": [
                    {"id": "left", "x": 0, "y": 0, "width": 5000, "height": 10000},
                    {"id": "right", "x": 5000, "y": 0, "width": 5000, "height": 10000}
                ],
                "spacing": {"inner": 20, "outer": {"top": 100, "left": 10, "right": 10}}
            }]
        }))
        .unwrap();
        let windows = vec![
            window(1, "Notes", rect(10, 10, 100, 100)),
            window(2, "Safari", rect(20, 20, 100, 100)),
        ];
        let mut moves = engine.step(&screens, &windows, &config);
        moves.sort_by_key(|m| m.frame.x);
        assert_eq!(
            moves.iter().map(|m| m.frame).collect::<Vec<_>>(),
            vec![rect(10, 100, 480, 400), rect(510, 100, 480, 400)]
        );
    }

    #[test]
    fn each_desk_keeps_its_tree_and_only_the_shown_desk_is_tiled() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Editor", rect(20, 20, 100, 100)),
            window(3, "Mail", rect(30, 30, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(
                &[(1, "1"), (2, "1"), (3, "2")],
                &[("1", "A"), ("2", "A")],
                &[("A", "1")],
            ),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(500, 0, 500, 500)
                },
            ]
        );
        assert_eq!(engine.tiled(), 2);
        assert!(engine.reassigned.is_empty());
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());

        engine.desks.selected.insert("A".into(), "2".into());
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 3,
                frame: rect(0, 0, 1000, 500)
            }]
        );
        assert_eq!(engine.tiled(), 1);
        settle(&mut windows, &moves);

        engine.desks.members.insert(2, "2".into());
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 2,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );
        settle(&mut windows, &moves);
        assert_eq!(windows[0].frame, rect(0, 0, 500, 500));

        engine.desks.selected.insert("A".into(), "1".into());
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            }]
        );
        settle(&mut windows, &moves);

        engine.desks.selected.insert("A".into(), "2".into());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 2,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );

        windows.push(window(4, "Notes", rect(40, 40, 100, 100)));
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.reassigned.get(&4).map(String::as_str), Some("2"));
        assert_eq!(engine.tiled(), 3);
    }

    #[test]
    fn a_window_torn_off_while_the_button_is_held_waits_and_tiles_where_it_is_dropped() {
        let screens = [
            screen("A", "Left", rect(0, 0, 1000, 500), true),
            screen("B", "Right", rect(1000, 0, 1000, 500), false),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let mut windows = vec![window(1, "Browser", rect(10, 10, 400, 400))];
        engine.focus = Some(1);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);

        engine.button = true;
        engine.focus = Some(2);
        windows.push(window(2, "Browser", rect(300, 100, 600, 300)));
        let held = engine.step(&screens, &windows, &config);
        assert!(held.iter().all(|m| m.id != 2), "{held:?}");
        windows[1].frame = rect(1300, 100, 600, 300);
        let still_held = engine.step(&screens, &windows, &config);
        assert!(still_held.iter().all(|m| m.id != 2), "{still_held:?}");

        engine.button = false;
        let dropped = engine.step(&screens, &windows, &config);
        assert!(
            dropped.contains(&Move {
                id: 2,
                frame: rect(1000, 0, 1000, 500)
            }),
            "{dropped:?}"
        );
        assert!(dropped.iter().all(|m| m.id != 1), "{dropped:?}");
    }

    #[test]
    fn a_new_float_starts_on_the_focused_display_and_keeps_its_size() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "External", rect(1000, 0, 1000, 500), false),
        ];
        let mut config = no_gaps();
        config.float.push(AppRule {
            app_name: Some("Notes".into()),
            ..Default::default()
        });
        let mut engine = Engine {
            focus: Some(1),
            ..Default::default()
        };
        let mut windows = vec![
            window(1, "Editor", rect(1300, 50, 100, 100)),
            window(2, "Mail", rect(40, 50, 100, 100)),
        ];
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(windows[1].frame, screens[0].work_area);

        windows.push(window(3, "Notes", rect(40, 50, 120, 80)));
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 3,
                frame: rect(1040, 50, 120, 80),
            }]
        );
        assert_eq!(engine.tiled(), 2);
    }

    #[test]
    fn a_window_dropped_on_another_display_joins_the_desk_shown_there() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Editor", rect(0, 0, 100, 100)),
            window(3, "Mail", rect(1100, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(
                &[(1, "1"), (2, "1"), (3, "6")],
                &[("1", "A"), ("6", "B")],
                &[("A", "1"), ("B", "6")],
            ),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[1].frame = rect(1300, 50, 400, 300);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 1000, 500)
                },
                Move {
                    id: 2,
                    frame: rect(1500, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(1000, 0, 500, 500)
                },
            ]
        );
        assert_eq!(engine.reassigned.get(&2).map(String::as_str), Some("6"));
        assert_eq!(engine.desks.members[&2], "6");
    }

    #[test]
    fn an_unplugged_desk_keeps_its_tree_untiled_until_selected_on_the_fallback() {
        let both = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(1100, 0, 100, 100)),
            window(3, "Notes", rect(1200, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let members = [(1, "1"), (2, "6"), (3, "6")];
        engine.desks = desks(
            &members,
            &[("1", "A"), ("6", "B")],
            &[("A", "1"), ("B", "6")],
        );
        let tiled = engine.step(&both, &windows, &config);
        settle(&mut windows, &tiled);

        let only = [both[0].clone()];
        engine.desks = desks(&members, &[("1", "A"), ("6", "A")], &[("A", "1")]);
        assert!(engine.step(&only, &windows, &config).is_empty());
        assert_eq!(engine.tiled(), 1);
        windows[1].frame = rect(100, 0, 500, 500);
        windows[2].frame = rect(600, 0, 400, 500);
        assert!(engine.step(&only, &windows, &config).is_empty());

        engine.desks.selected.insert("A".into(), "6".into());
        let moves = engine.step(&only, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 2,
                    frame: rect(0, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(500, 0, 500, 500)
                },
            ]
        );
        settle(&mut windows, &moves);

        engine.desks = desks(
            &members,
            &[("1", "A"), ("6", "B")],
            &[("A", "1"), ("B", "6")],
        );
        assert_eq!(engine.step(&both, &windows, &config), tiled);
    }

    #[test]
    fn a_desk_member_that_reappears_on_another_display_keeps_its_desk() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(1100, 0, 100, 100)),
            window(3, "Notes", rect(1200, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(
                &[(1, "1"), (2, "3"), (3, "3")],
                &[("1", "A"), ("3", "B"), ("4", "B")],
                &[("A", "1"), ("B", "4")],
            ),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let hidden = windows.remove(1);
        engine.step(&screens, &windows, &config);
        windows.insert(
            1,
            Observed {
                app_ids: Vec::new(),
                frame: rect(300, 0, 100, 100),
                ..hidden
            },
        );
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.reassigned.is_empty());
        assert_eq!(engine.desks.members[&2], "3");
        assert_eq!(engine.tiled(), 1);
        engine.desks.selected.insert("B".into(), "3".into());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 2,
                    frame: rect(1500, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(1000, 0, 500, 500)
                },
            ]
        );
    }

    fn third_display() -> ([Screen; 3], Vec<Observed>, Engine) {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
            screen("C", "SAMSUNG", rect(2000, 0, 1000, 500), false),
        ];
        let windows = vec![
            window(1, "Editor", rect(2100, 0, 100, 100)),
            window(2, "Mail", rect(1100, 0, 100, 100)),
        ];
        let engine = Engine {
            desks: desks(
                &[(1, "3"), (2, "3")],
                &[("1", "A"), ("3", "B")],
                &[("A", "1"), ("B", "3")],
            ),
            ..Engine::default()
        };
        (screens, windows, engine)
    }

    #[test]
    fn a_display_tree_window_brought_to_its_desk_s_display_joins_its_desk() {
        let (screens, mut windows, mut engine) = third_display();
        let config = no_gaps();
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![
                Move {
                    id: 1,
                    frame: rect(2000, 0, 1000, 500)
                },
                Move {
                    id: 2,
                    frame: rect(1000, 0, 1000, 500)
                },
            ]
        );
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(1200, 0, 100, 100);
        engine.moved_between_desks(1);
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(1500, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(1000, 0, 500, 500)
                },
            ]
        );
        assert!(engine.reassigned.is_empty());
        assert_eq!(engine.desks.members[&1], "3");
    }

    #[test]
    fn a_display_tree_window_dropped_on_a_desk_display_joins_the_desk_shown_there() {
        let (screens, mut windows, mut engine) = third_display();
        let config = no_gaps();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(300, 50, 400, 300);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            }]
        );
        assert_eq!(engine.reassigned.get(&1).map(String::as_str), Some("1"));
        assert_eq!(engine.desks.members[&1], "1");
    }

    #[test]
    fn windows_moved_to_another_desk_together_keep_their_layout_order() {
        let screens = [screen("A", "Built-in", rect(0, 0, 900, 500), true)];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(
                &[(1, "4"), (2, "4"), (3, "5")],
                &[("4", "A"), ("5", "A")],
                &[("A", "4")],
            ),
            ..Engine::default()
        };
        let mut windows = vec![window(2, "Editor", rect(0, 0, 100, 100))];
        engine.step(&screens, &windows, &config);
        windows.push(window(1, "Editor", rect(0, 0, 100, 100)));
        windows.push(window(3, "Mail", rect(0, 0, 100, 100)));
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(engine.trees["4"].windows(), [2, 1]);
        engine.desks.members.insert(1, "5".into());
        engine.desks.members.insert(2, "5".into());
        engine.desks.selected.insert("A".into(), "5".into());
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.trees["5"].windows(), [3, 2, 1]);
    }

    #[test]
    fn a_refused_tile_is_not_asked_for_again_once_its_desk_is_hidden() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Edge", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(0, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine {
            desks: desks(
                &[(1, "1"), (2, "2")],
                &[("1", "A"), ("2", "A")],
                &[("A", "1")],
            ),
            ..Engine::default()
        };
        engine.step(&screens, &windows, &config);
        windows[0].frame = rect(0, 0, 1200, 500);
        engine.step(&screens, &windows, &config);
        engine.desks.selected.insert("A".into(), "2".into());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 2,
                frame: rect(0, 0, 1000, 500)
            }]
        );
    }

    #[test]
    fn a_tile_clamped_while_crossing_displays_is_applied_again() {
        struct Oversize {
            windows: Vec<Observed>,
            writes: Arc<Mutex<usize>>,
        }
        impl Desktop for Oversize {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                let mut writes = self.writes.lock().unwrap();
                for m in moves {
                    *writes += 1;
                    let mut frame = m.frame;
                    if *writes == 1 {
                        frame.width += 34;
                        frame.height += 20;
                    }
                    settle(&mut self.windows, &[Move { id: m.id, frame }]);
                }
            }
        }
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let writes = Arc::new(Mutex::new(0));
        let mut tiler = Tiler::new(Box::new(Oversize {
            windows: vec![window(1, "TextEdit", rect(5, 5, 50, 50))],
            writes: writes.clone(),
        }));
        let config = no_gaps();
        for _ in 0..4 {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }
        assert_eq!(*writes.lock().unwrap(), 2);
        assert_eq!(
            tiler.desktop.windows().unwrap()[0].frame,
            rect(0, 0, 1000, 500)
        );
    }

    #[test]
    fn window_actions_stay_within_the_focused_window_s_desk() {
        use actions::Action;
        struct Desk {
            windows: Arc<Mutex<Vec<Observed>>>,
            focused: Arc<Mutex<WindowId>>,
            closed: Arc<Mutex<Vec<WindowId>>>,
        }
        impl Desktop for Desk {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.windows.lock().unwrap(), moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                *self.focused.lock().unwrap() = id;
                Ok(())
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.windows
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.frame)
                    .ok_or("Frame unavailable.".into())
            }
            fn close(&self, id: WindowId) -> Result<(), String> {
                self.closed.lock().unwrap().push(id);
                Ok(())
            }
        }
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let windows = Arc::new(Mutex::new(vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Editor", rect(20, 20, 100, 100)),
            window(3, "Mail", rect(30, 30, 100, 100)),
        ]));
        let focused = Arc::new(Mutex::new(2));
        let closed = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(Desk {
            windows: windows.clone(),
            focused: focused.clone(),
            closed: closed.clone(),
        }));
        tiler.engine.desks = desks(
            &[(1, "1"), (2, "1"), (3, "2")],
            &[("1", "A"), ("2", "A")],
            &[("A", "1")],
        );
        let config = no_gaps();
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        tiler.action(Action::Next, &screens, &config).unwrap();
        assert_eq!(*focused.lock().unwrap(), 1);
        tiler.action(Action::Next, &screens, &config).unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);
        tiler.engine.minimums.insert(1, (700, 0));
        tiler.action(Action::Balance, &screens, &config).unwrap();
        assert!(tiler.engine.minimums.is_empty());
        assert_eq!(windows.lock().unwrap()[0].frame.width, 500);
        tiler
            .action(Action::CloseOthers, &screens, &config)
            .unwrap();
        assert_eq!(*closed.lock().unwrap(), vec![1]);
        *focused.lock().unwrap() = 3;
        assert!(tiler.action(Action::Balance, &screens, &config).is_err());
        assert_eq!(windows.lock().unwrap()[2].frame, rect(30, 30, 100, 100));

        *focused.lock().unwrap() = 2;
        tiler
            .action(Action::Join(actions::Direction::Left), &screens, &config)
            .unwrap();
        tiler.action(Action::Layout, &screens, &config).unwrap();
        assert_eq!(tiler.engine.trees["1"].mode, tree::Mode::Tiles);
        assert!(tiler.engine.trees["1"].has_accordion());
        assert_eq!(tiler.take_layout_change(), None);

        *focused.lock().unwrap() = 0;
        let external = screen("B", "External", rect(1000, 0, 1000, 500), false);
        assert!(
            tiler
                .action(Action::Layout, &[screens[0].clone(), external], &config)
                .is_err()
        );
        tiler.action(Action::Layout, &screens, &config).unwrap();
        assert_eq!(tiler.engine.trees["1"].mode, tree::Mode::Accordion);
        assert_eq!(
            tiler.take_layout_change().map(|change| change.layout),
            Some(tree::Mode::Accordion)
        );
        assert_eq!(tiler.engine.trees["2"].mode, tree::Mode::Tiles);
        assert_eq!(*focused.lock().unwrap(), 0);
        tiler.action(Action::Layout, &screens, &config).unwrap();
        assert_eq!(tiler.engine.trees["1"].mode, tree::Mode::Tiles);
        assert!(tiler.engine.trees["1"].has_accordion());
    }

    #[test]
    fn screens_parse_from_the_manager_observation() {
        let parsed = screens(&serde_json::json!([{
            "id": "UUID", "name": "HISENSE", "primary": true,
            "workArea": {"x": 0, "y": 25, "width": 3840, "height": 2135}
        }]));
        assert_eq!(
            parsed,
            vec![screen("UUID", "HISENSE", rect(0, 25, 3840, 2135), true)]
        );
        assert!(screens(&serde_json::json!(null)).is_empty());
    }

    #[test]
    fn ordinary_floats_keep_hand_moved_frames_across_toggles_and_keep_close_others_tiled_only() {
        use actions::Action;

        struct Desk {
            windows: Arc<Mutex<Vec<Observed>>>,
            focused: Arc<Mutex<WindowId>>,
            closed: Arc<Mutex<Vec<WindowId>>>,
        }
        impl Desktop for Desk {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.windows.lock().unwrap(), moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                *self.focused.lock().unwrap() = id;
                Ok(())
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.windows
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.frame)
                    .ok_or("Frame unavailable.".into())
            }
            fn close(&self, id: WindowId) -> Result<(), String> {
                self.closed.lock().unwrap().push(id);
                Ok(())
            }
        }

        let screens = [screen("A", "HISENSE", rect(0, 0, 1000, 600), true)];
        let windows = Arc::new(Mutex::new(vec![
            window(1, "Ghostty", rect(10, 10, 200, 200)),
            window(2, "Safari", rect(20, 20, 200, 200)),
            window(10, "Rider", rect(50, 50, 400, 300)),
            window(11, "Rider", rect(60, 60, 320, 240)),
            window(99, "OpenWhispr", rect(400, 520, 120, 40)),
        ]));
        let focused = Arc::new(Mutex::new(11));
        let closed = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(Desk {
            windows: windows.clone(),
            focused: focused.clone(),
            closed: closed.clone(),
        }));
        tiler.set_overlay("OpenWhispr");
        tiler.engine.desks = desks(
            &[(1, "1"), (2, "1"), (10, "1"), (11, "1")],
            &[("1", "A")],
            &[("A", "1")],
        );
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "float": [{"appName": "Rider"}, {"appName": "OpenWhispr"}]
        }))
        .unwrap();
        let frame_of = |id: WindowId| {
            windows
                .lock()
                .unwrap()
                .iter()
                .find(|w| w.id == id)
                .unwrap()
                .frame
        };

        assert_eq!(
            tiler.run(Command::Tick { active: true }, &screens, &config),
            Ok(2)
        );
        assert_eq!(frame_of(1), rect(0, 0, 500, 600));
        assert_eq!(frame_of(2), rect(500, 0, 500, 600));
        assert_eq!(frame_of(10), rect(50, 50, 400, 300));
        assert_eq!(frame_of(11), rect(60, 60, 320, 240));
        assert_eq!(
            tiler.capture_order(),
            [(1, "1".into(), 0), (2, "1".into(), 1)]
        );

        let moved_primary = rect(140, 80, 440, 310);
        let moved_secondary = rect(580, 140, 360, 260);
        for w in windows.lock().unwrap().iter_mut() {
            if w.id == 10 {
                w.frame = moved_primary;
            } else if w.id == 11 {
                w.frame = moved_secondary;
            }
        }
        assert_eq!(
            tiler.run(Command::Tick { active: true }, &screens, &config),
            Ok(2)
        );
        assert_eq!(frame_of(10), moved_primary);
        assert_eq!(frame_of(11), moved_secondary);

        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 3);
        assert_eq!(frame_of(10), moved_primary);
        assert_ne!(frame_of(11), moved_secondary);

        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 2);
        assert_eq!(frame_of(11), moved_secondary);
        assert_eq!(frame_of(10), moved_primary);

        *focused.lock().unwrap() = 2;
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 1);
        let safari_moved = rect(210, 95, 340, 230);
        windows
            .lock()
            .unwrap()
            .iter_mut()
            .find(|w| w.id == 2)
            .unwrap()
            .frame = safari_moved;
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 2);
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(frame_of(2), safari_moved);

        assert!(
            tiler
                .action(Action::CloseOthers, &screens, &config)
                .is_err()
        );
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 2);
        *focused.lock().unwrap() = 1;
        tiler
            .action(Action::CloseOthers, &screens, &config)
            .unwrap();
        assert_eq!(*closed.lock().unwrap(), vec![2]);

        {
            *focused.lock().unwrap() = 99;
            assert!(tiler.action(Action::Float, &screens, &config).is_err());
            assert_eq!(tiler.engine.tiled(), 2);
            let candidate_ids: Vec<WindowId> = tiler
                .isolation_candidates(&config, &screens)
                .into_iter()
                .map(|w| w.id)
                .collect();
            assert_eq!(candidate_ids, vec![1, 2, 10, 11]);
        }
    }

    #[test]
    fn manual_float_stays_on_current_desk_display_and_rule_changes_only_clear_affected_overrides() {
        use actions::Action;

        struct Simple {
            windows: Arc<Mutex<Vec<Observed>>>,
            focused: Arc<Mutex<WindowId>>,
        }
        impl Desktop for Simple {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn apply(&mut self, moves: &[Move]) {
                settle(&mut self.windows.lock().unwrap(), moves);
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
        }

        let screens = [
            screen("A", "HISENSE", rect(0, 0, 1000, 800), true),
            screen("B", "Built-in", rect(1000, 0, 800, 500), false),
        ];
        let windows = Arc::new(Mutex::new(vec![
            window(1, "Editor", rect(100, 100, 900, 700)),
            window(2, "Rider", rect(120, 120, 300, 200)),
        ]));
        let focused = Arc::new(Mutex::new(1));
        let mut tiler = Tiler::new(Box::new(Simple {
            windows: windows.clone(),
            focused: focused.clone(),
        }));
        tiler.engine.desks = desks(
            &[(1, "6"), (2, "1")],
            &[("1", "A"), ("6", "B")],
            &[("A", "1"), ("B", "6")],
        );
        let mut config = no_gaps();
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        tiler.action(Action::Float, &screens, &config).unwrap();
        let floated = windows.lock().unwrap()[0].frame;
        assert_eq!(floated, rect(1000, 0, 800, 500));

        *focused.lock().unwrap() = 2;
        tiler.action(Action::Float, &screens, &config).unwrap();
        tiler.action(Action::Float, &screens, &config).unwrap();
        assert_eq!(tiler.engine.tiled(), 1);
        config.float = vec![rules::FloatRule {
            app_name: Some("Rider".into()),
            ..Default::default()
        }];
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(tiler.engine.tiled(), 0);
    }

    #[test]
    fn an_ordinary_float_dragged_across_displays_joins_the_destination_desk_without_tiling() {
        let screens = [
            screen("A", "HISENSE", rect(0, 0, 1000, 800), true),
            screen("B", "Built-in", rect(1000, 0, 800, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 200, 200)),
            window(2, "Rider", rect(150, 100, 400, 300)),
        ];
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "float": [{"appName": "Rider"}]
        }))
        .unwrap();
        let mut engine = Engine {
            desks: desks(
                &[(1, "1"), (2, "1")],
                &[("1", "A"), ("6", "B")],
                &[("A", "1"), ("B", "6")],
            ),
            ..Engine::default()
        };
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(engine.tiled(), 1);

        let dragged = rect(1150, 80, 400, 300);
        windows[1].frame = dragged;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.reassigned.is_empty());
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(engine.reassigned.get(&2).map(String::as_str), Some("6"));
        assert_eq!(engine.desks.members[&2], "6");
        assert_eq!(windows[1].frame, dragged);
        assert_eq!(engine.tiled(), 1);
    }

    #[test]
    fn closing_a_float_prunes_its_floating_frame_while_parking_retains_it() {
        let screens = [screen("A", "HISENSE", rect(0, 0, 1000, 800), true)];
        let rider = rect(180, 120, 420, 300);
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 200, 200)),
            window(2, "Rider", rider),
        ];
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "float": [{"appName": "Rider"}]
        }))
        .unwrap();
        let mut engine = Engine::default();
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.floating_frames.get(&2), Some(&rider));

        engine.parked.insert(2);
        windows.retain(|w| w.id != 2);
        engine.step(&screens, &windows, &config);
        assert_eq!(engine.floating_frames.get(&2), Some(&rider));

        engine.parked.remove(&2);
        engine.step(&screens, &windows, &config);
        assert!(!engine.floating_frames.contains_key(&2));
    }

    #[test]
    fn excluded_windows_win_over_float_overlay_and_toggles_and_never_move_raise_or_close() {
        use actions::{Action, Direction};

        #[derive(Default)]
        struct Recorded {
            windows: Vec<Observed>,
            focused: Option<WindowId>,
            applied: Vec<Move>,
            raised: Vec<WindowId>,
            closed: Vec<WindowId>,
        }
        struct RecordingDesktop(Arc<Mutex<Recorded>>);
        impl Desktop for RecordingDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.0.lock().unwrap().windows.clone())
            }
            fn focused(&self) -> Result<WindowId, String> {
                self.0
                    .lock()
                    .unwrap()
                    .focused
                    .ok_or_else(|| "No eligible focused window.".into())
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.0
                    .lock()
                    .unwrap()
                    .windows
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.frame)
                    .ok_or_else(|| "Window frame is unavailable.".into())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                let mut state = self.0.lock().unwrap();
                state.focused = Some(id);
                state.raised.push(id);
                Ok(())
            }
            fn raise(&self, id: WindowId) -> Result<(), String> {
                self.0.lock().unwrap().raised.push(id);
                Ok(())
            }
            fn close(&self, id: WindowId) -> Result<(), String> {
                self.0.lock().unwrap().closed.push(id);
                Ok(())
            }
            fn apply(&mut self, moves: &[Move]) {
                let mut state = self.0.lock().unwrap();
                for &movement in moves {
                    state.applied.push(movement);
                    if let Some(w) = state.windows.iter_mut().find(|w| w.id == movement.id) {
                        w.frame = movement.frame;
                    }
                }
            }
        }

        let screens = [
            screen("A", "HISENSE", rect(0, 0, 1000, 800), true),
            screen("B", "Built-in", rect(1000, 0, 800, 500), false),
        ];
        let excl_frame = rect(220, 180, 340, 260);
        let stranded_excl = rect(5000, 5000, 300, 200);
        let state = Arc::new(Mutex::new(Recorded {
            windows: vec![
                Observed {
                    app_ids: Vec::new(),
                    id: 1,
                    app_name: "Ghostty".into(),
                    traits: Default::default(),
                    bundle_id: Some("com.mitchellh.ghostty".into()),
                    frame: rect(10, 10, 400, 400),
                },
                Observed {
                    app_ids: Vec::new(),
                    id: 2,
                    app_name: "Safari".into(),
                    traits: Default::default(),
                    bundle_id: Some("com.apple.Safari".into()),
                    frame: rect(40, 40, 400, 400),
                },
                Observed {
                    app_ids: Vec::new(),
                    id: 3,
                    app_name: "Grab-it".into(),
                    traits: Default::default(),
                    bundle_id: Some("com.grabit.app".into()),
                    frame: excl_frame,
                },
                Observed {
                    app_ids: Vec::new(),
                    id: 4,
                    app_name: "OpenWhispr".into(),
                    traits: Default::default(),
                    bundle_id: Some("com.openwhispr.app".into()),
                    frame: stranded_excl,
                },
            ],
            focused: Some(1),
            ..Recorded::default()
        }));

        let mut tiler = Tiler::new(Box::new(RecordingDesktop(state.clone())));
        tiler.set_overlay("OpenWhispr");
        let excluded_cfg: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0,
            "outer": 0,
            "float": [{"bundleId": "com.grabit.app"}],
            "exclude": [
                {"bundleId": "com.grabit.app"},
                {"bundleId": "com.grabit.app"},
                {"appName": "OpenWhispr"}
            ]
        }))
        .unwrap();

        tiler
            .run(Command::Tick { active: true }, &screens, &excluded_cfg)
            .unwrap();
        assert_eq!(tiler.engine.tiled(), 2);
        assert!(
            tiler
                .isolation_candidates(&excluded_cfg, &screens)
                .iter()
                .all(|w| w.id != 3 && w.id != 4)
        );
        {
            let rec = state.lock().unwrap();
            assert!(rec.applied.iter().all(|m| m.id != 3 && m.id != 4));
            assert_eq!(rec.windows[2].frame, excl_frame);
            assert_eq!(rec.windows[3].frame, stranded_excl);
        }

        tiler.collect_stranded(&screens, &excluded_cfg).unwrap();
        assert!(
            state
                .lock()
                .unwrap()
                .applied
                .iter()
                .all(|m| m.id != 3 && m.id != 4)
        );

        state.lock().unwrap().focused = Some(3);
        state.lock().unwrap().applied.clear();
        state.lock().unwrap().raised.clear();
        state.lock().unwrap().closed.clear();
        for action in [
            Action::Float,
            Action::Fullscreen,
            Action::CloseWindow,
            Action::CloseOthers,
            Action::Grow,
            Action::Focus(Direction::Right),
            Action::Move(Direction::Left),
        ] {
            let err = tiler.action(action, &screens, &excluded_cfg).unwrap_err();
            assert!(
                err.contains("excluded"),
                "expected excluded refusal, got {err}"
            );
        }
        {
            let rec = state.lock().unwrap();
            assert!(rec.applied.is_empty());
            assert!(rec.raised.is_empty());
            assert!(rec.closed.is_empty());
        }

        state.lock().unwrap().focused = Some(1);
        tiler
            .action(Action::CloseOthers, &screens, &excluded_cfg)
            .unwrap();
        assert_eq!(state.lock().unwrap().closed, [2]);
        assert!(
            state
                .lock()
                .unwrap()
                .applied
                .iter()
                .all(|m| m.id != 3 && m.id != 4)
        );

        tiler
            .run(Command::Tick { active: true }, &screens[..1], &excluded_cfg)
            .unwrap();
        tiler
            .run(Command::Restore, &screens[..1], &excluded_cfg)
            .unwrap();
        {
            let rec = state.lock().unwrap();
            assert!(rec.applied.iter().all(|m| m.id != 3 && m.id != 4));
            assert!(rec.raised.iter().all(|&id| id != 3 && id != 4));
            assert!(rec.closed.iter().all(|&id| id != 3 && id != 4));
            assert_eq!(rec.windows[2].frame, excl_frame);
            assert_eq!(rec.windows[3].frame, stranded_excl);
        }

        let rejoined_cfg = no_gaps();
        state
            .lock()
            .unwrap()
            .windows
            .retain(|w| w.id == 1 || w.id == 3);
        tiler
            .run(Command::Tick { active: true }, &screens[..1], &rejoined_cfg)
            .unwrap();
        assert_eq!(tiler.engine.tiled(), 2);
        assert_eq!(
            state.lock().unwrap().windows[1].frame,
            rect(500, 0, 500, 800)
        );

        state.lock().unwrap().focused = Some(3);
        tiler
            .action(Action::Float, &screens[..1], &rejoined_cfg)
            .unwrap();
        let hand_frame = rect(310, 210, 320, 240);
        state.lock().unwrap().windows[1].frame = hand_frame;
        state.lock().unwrap().applied.clear();
        tiler
            .run(Command::Tick { active: true }, &screens[..1], &excluded_cfg)
            .unwrap();
        assert_eq!(tiler.engine.tiled(), 1);
        assert!(state.lock().unwrap().applied.iter().all(|m| m.id != 3));
        assert_eq!(state.lock().unwrap().windows[1].frame, hand_frame);
    }

    #[test]
    fn a_hand_resize_of_a_shared_edge_becomes_weights() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());

        windows[0].frame = rect(0, 0, 700, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        let moves = engine.step(&screens, &windows, &config);
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(700, 0, 300, 500)
        }));
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert!(engine.step(&screens, &windows, &config).is_empty());
    }

    #[test]
    fn a_hand_resize_moves_a_split_or_the_main_area_s_edge() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1600, 1000), true)];
        for (layout, main) in [("split", false), ("main-and-stack", true)] {
            let mut windows: Vec<Observed> = (1..=3)
                .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect();
            let config: TilingConfig = serde_json::from_value(
                serde_json::json!({"inner": 0, "outer": 0, "layout": layout}),
            )
            .unwrap();
            let mut engine = Engine::default();
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
            assert!(engine.step(&screens, &windows, &config).is_empty());

            windows[0].frame = rect(0, 0, 1120, 1000);
            let mut moves = engine.step(&screens, &windows, &config);
            moves.extend(engine.step(&screens, &windows, &config));
            assert!(
                moves.contains(&Move {
                    id: 2,
                    frame: rect(1120, 0, 480, 500)
                }),
                "{layout}: {moves:?}"
            );
            settle(&mut windows, &moves);
            assert!(engine.step(&screens, &windows, &config).is_empty());
            let key = engine.trees.keys().next().unwrap().clone();
            let size = engine.main_areas.get(&key).and_then(|main| main.size);
            assert_eq!(size.map(f64::round), main.then_some(70.0), "{layout}");
        }
    }

    #[test]
    fn a_hand_resize_of_an_outer_edge_tiles_back() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        engine.step(&screens, &windows, &config);

        windows[0].frame = rect(50, 0, 450, 500);
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
    }

    fn two_tiles() -> (Engine, Vec<Screen>, Vec<Observed>, TilingConfig) {
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        (engine, screens, windows, config)
    }

    fn refusing() -> (Engine, Vec<Screen>, Vec<Observed>, TilingConfig) {
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        engine.step(&screens, &windows, &config);
        windows[0].frame = rect(0, 0, 500, 500);
        windows[1].frame = rect(400, 0, 600, 500);
        (engine, screens, windows, config)
    }

    #[test]
    fn a_refused_tile_teaches_a_minimum_and_the_neighbour_gives_way() {
        let (mut engine, screens, windows, config) = refusing();
        let mut moves = Vec::new();
        for _ in 0..6 {
            moves.extend(engine.step(&screens, &windows, &config));
        }
        assert_eq!(engine.minimums.get(&2), Some(&(600, 0)));
        assert!(moves.contains(&Move {
            id: 1,
            frame: rect(0, 0, 400, 500)
        }));
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(400, 0, 600, 500)
        }));
    }

    fn settle_with_minimums(
        scenario: &mut Scenario,
        least: &[(WindowId, i32)],
    ) -> BTreeMap<WindowId, Rect> {
        for step in 0..60 {
            let moves =
                scenario
                    .engine
                    .step(&scenario.screens, &scenario.windows, &scenario.config);
            settle(&mut scenario.windows, &moves);
            for window in &mut scenario.windows {
                if let Some((_, width)) = least.iter().find(|(id, _)| *id == window.id) {
                    window.frame.width = window.frame.width.max(*width);
                }
            }
            assert!(step < 50 || moves.is_empty(), "still moving: {moves:?}");
        }
        scenario
            .windows
            .iter()
            .map(|window| (window.id, window.frame))
            .collect()
    }

    #[test]
    fn a_wide_window_takes_room_from_the_whole_row_and_nothing_hangs_off_screen() {
        let area = rect(0, 0, 2000, 500);
        let windows = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            windows,
            no_gaps(),
        );
        let mut least = vec![(2, 1200), (3, 500)];
        let frames = settle_with_minimums(&mut scenario, &least);
        assert_eq!(
            frames.values().map(|frame| frame.width).collect::<Vec<_>>(),
            [300, 1200, 500]
        );
        assert_eq!(frames[&3].x, 1500);

        scenario
            .windows
            .push(window(4, "Browser", rect(40, 10, 300, 300)));
        least.push((4, 500));
        let frames = settle_with_minimums(&mut scenario, &least);
        assert!(
            frames.values().all(|frame| contains_frame(area, *frame)),
            "{frames:?}"
        );
    }

    fn minimum_rule(layout: &str) -> TilingConfig {
        TilingConfig::from_namespace(Some(&serde_json::json!({
            "inner": 0,
            "outer": 0,
            "layout": layout,
            "rules": [{"appName": "Browser", "manage": "tile", "minWidth": 700}]
        })))
        .unwrap()
    }

    #[test]
    fn a_rule_minimum_takes_room_from_its_neighbour_from_the_start() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Browser", rect(20, 10, 300, 300)),
            ],
            minimum_rule("tiles"),
        );
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&1], rect(0, 0, 300, 500));
        assert_eq!(frames[&2], rect(300, 0, 700, 500));
    }

    #[test]
    fn a_rule_minimum_wider_than_the_display_keeps_the_window_on_it() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(2, "Browser", rect(20, 10, 300, 300))],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"appName": "Browser", "manage": "tile", "minWidth": 1500}]
            })))
            .unwrap(),
        );
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], area);
    }

    /// Reopen memory that gives every new Mail window the shape its closed
    /// window had.
    pub(super) struct Remembered(pub(super) Shape);

    impl Recall for Remembered {
        fn shape(
            &self,
            window: &Observed,
            _: &[&Observed],
            _: &BTreeMap<WindowId, String>,
            _: &TilingConfig,
        ) -> Option<Shape> {
            (window.app_name == "Mail").then(|| self.0.clone())
        }
    }

    pub(super) fn remembered(shape: Shape) -> Recalling {
        Recalling(Some(Arc::new(Remembered(shape))))
    }

    #[test]
    fn a_reopened_floating_window_opens_at_its_closed_window_s_frame() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(1, "Editor", rect(10, 10, 300, 300))],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"appName": "Mail", "manage": "float"}]
            })))
            .unwrap(),
        );
        scenario.engine.recalling = remembered(Shape {
            frame: Some([0.0, 0.0, 0.4, 0.5]),
            ..Shape::default()
        });
        settle_with_minimums(&mut scenario, &[]);
        scenario
            .windows
            .push(window(2, "Mail", rect(300, 100, 500, 300)));
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(0, 0, 400, 250));
        assert_eq!(frames[&1], area);
    }

    #[test]
    fn a_rule_size_beats_the_reopened_window_s_frame() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(2, "Mail", rect(20, 10, 300, 300))],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"appName": "Mail", "manage": "float", "width": 60, "height": 50}]
            })))
            .unwrap(),
        );
        scenario.engine.recalling = remembered(Shape {
            frame: Some([0.0, 0.0, 0.4, 0.5]),
            ..Shape::default()
        });
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(200, 125, 600, 250));
    }

    #[test]
    fn a_window_already_open_keeps_its_frame_when_reopen_memory_arrives() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(2, "Mail", rect(300, 100, 500, 300))],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"appName": "Mail", "manage": "float"}]
            })))
            .unwrap(),
        );
        settle_with_minimums(&mut scenario, &[]);
        scenario.engine.recalling = remembered(Shape {
            frame: Some([0.0, 0.0, 0.4, 0.5]),
            ..Shape::default()
        });
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(300, 100, 500, 300));
    }

    #[test]
    fn a_reopened_window_goes_back_to_its_closed_window_s_zone() {
        let config = TilingConfig {
            layout: tree::Mode::Zones,
            ..TilingConfig::default()
        };
        let screens = vec![screen("A", "Built-in", rect(0, 0, 1200, 800), true)];
        let mut probe = Scenario::new(
            screens.clone(),
            vec![
                window(1, "Notes", rect(0, 20, 50, 50)),
                window(2, "Editor", rect(50, 20, 50, 50)),
            ],
            config.clone(),
        );
        settle_with_minimums(&mut probe, &[]);
        let right = probe.engine.zone_assignments["A"][&2].clone();
        assert_ne!(probe.engine.zone_assignments["A"][&1], right);
        let mut scenario = Scenario::new(screens, Vec::new(), config);
        scenario.engine.recalling = remembered(Shape {
            zone: Some(right.clone()),
            ..Shape::default()
        });
        settle_with_minimums(&mut scenario, &[]);
        scenario
            .windows
            .push(window(3, "Mail", rect(100, 20, 50, 50)));
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(scenario.engine.zone_assignments["A"][&3], right);
        assert_eq!(frames[&3], rect(604, 10, 586, 780));
        scenario
            .windows
            .push(window(4, "Editor", rect(100, 20, 50, 50)));
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&3], rect(604, 10, 586, 780));
        assert_eq!(frames[&4], rect(10, 10, 586, 780));
    }

    #[test]
    fn a_new_floating_window_opens_centred_at_its_rule_size() {
        let area = rect(0, 0, 1000, 500);
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({
            "inner": 0,
            "outer": 0,
            "rules": [{"appName": "Browser", "manage": "float", "width": 60, "height": 50}]
        })))
        .unwrap();
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(2, "Browser", rect(20, 10, 300, 300))],
            config,
        );
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(200, 125, 600, 250));
        scenario.windows[0].frame = rect(0, 0, 400, 300);
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(0, 0, 400, 300));
    }

    #[test]
    fn a_rule_size_leaves_a_window_tiled_in_tiles_to_its_layout() {
        let area = rect(0, 0, 1000, 500);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Browser", rect(20, 10, 300, 300)),
            ],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"appName": "Browser", "manage": "tile", "width": 80, "height": 40}]
            })))
            .unwrap(),
        );
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&1], rect(0, 0, 500, 500));
        assert_eq!(frames[&2], rect(500, 0, 500, 500));
    }

    #[test]
    fn a_title_that_changes_as_the_window_opens_brings_in_its_rule_minimum() {
        let area = rect(0, 0, 1000, 500);
        let mut browser = window(2, "Browser", rect(20, 10, 300, 300));
        browser.traits.title = "Untitled".into();
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            vec![window(1, "Editor", rect(10, 10, 300, 300)), browser],
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "inner": 0,
                "outer": 0,
                "rules": [{"title": "Slack", "manage": "tile", "minWidth": 700}]
            })))
            .unwrap(),
        );
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2].width, 500);
        scenario.windows[1].traits.title = "Slack | general".into();
        let frames = settle_with_minimums(&mut scenario, &[]);
        assert_eq!(frames[&2], rect(300, 0, 700, 500));
    }

    #[test]
    fn zones_ignore_a_rule_minimum() {
        let (mut engine, _, _, _) = refusing();
        engine.rule_minimums.insert(2, (700, 0));
        assert_eq!(least_size(&engine.minimums, None, 2), (0, 0));
        assert_eq!(
            least_size(&engine.minimums, Some(&engine.rule_minimums), 2),
            (700, 0)
        );
    }

    #[test]
    fn a_hand_resize_after_a_refusal_never_raises_the_minimum() {
        let (mut engine, screens, mut windows, config) = refusing();
        for _ in 0..6 {
            engine.step(&screens, &windows, &config);
        }
        windows[0].frame = rect(0, 0, 400, 500);
        engine.step(&screens, &windows, &config);
        engine.step(&screens, &windows, &config);
        windows[1].frame = rect(200, 0, 800, 500);
        for _ in 0..4 {
            engine.step(&screens, &windows, &config);
        }
        assert_eq!(engine.minimums.get(&2), Some(&(600, 0)));
    }

    #[test]
    fn a_hand_resize_leaves_a_neighbour_its_minimum() {
        let (mut engine, screens, mut windows, config) = two_tiles();
        engine.minimums.insert(2, (450, 0));
        windows[0].frame = rect(0, 0, 800, 500);
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(550, 0, 450, 500)
        }));
    }

    #[derive(Default)]
    struct Session {
        windows: Vec<Observed>,
        missing: BTreeSet<WindowId>,
        stale: BTreeSet<WindowId>,
        away: bool,
        focused: Option<WindowId>,
        cached: Option<Vec<Observed>>,
        rereads: usize,
        focus_after: usize,
    }

    struct SessionDesktop(Arc<Mutex<Session>>);

    impl Desktop for SessionDesktop {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            let state = self.0.lock().unwrap();
            if let Some(cached) = &state.cached {
                return Ok(cached.clone());
            }
            Ok(state
                .windows
                .iter()
                .filter(|window| !state.missing.contains(&window.id))
                .cloned()
                .collect())
        }
        fn reread_windows(&mut self) -> Result<Vec<Observed>, String> {
            {
                let mut state = self.0.lock().unwrap();
                state.rereads += 1;
                state.cached = None;
            }
            self.windows()
        }
        fn away(&mut self) -> bool {
            self.0.lock().unwrap().away
        }
        fn stale(&self) -> BTreeSet<WindowId> {
            self.0.lock().unwrap().stale.clone()
        }
        fn still_open(&self, id: WindowId) -> bool {
            let state = self.0.lock().unwrap();
            state.windows.iter().any(|window| window.id == id)
        }
        fn focused(&self) -> Result<WindowId, String> {
            let state = self.0.lock().unwrap();
            state
                .focused
                .filter(|_| state.rereads >= state.focus_after)
                .ok_or_else(|| "No focused window.".into())
        }
        fn apply(&mut self, moves: &[Move]) {
            settle(&mut self.0.lock().unwrap().windows, moves);
        }
    }

    fn session() -> (Arc<Mutex<Session>>, Tiler, [Screen; 1]) {
        use actions::{Action, Direction};
        let screens = [screen("A", "Built-in", rect(0, 0, 900, 500), true)];
        let state = Arc::new(Mutex::new(Session {
            windows: (1..=3)
                .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect(),
            focused: Some(3),
            ..Session::default()
        }));
        let mut tiler = Tiler::new(Box::new(SessionDesktop(state.clone())));
        let tick = |tiler: &mut Tiler| {
            tiler
                .run(Command::Tick { active: true }, &screens, &no_gaps())
                .unwrap()
        };
        tick(&mut tiler);
        tick(&mut tiler);
        tiler
            .action(Action::Move(Direction::Left), &screens, &no_gaps())
            .unwrap();
        tick(&mut tiler);
        tick(&mut tiler);
        (state, tiler, screens)
    }

    fn columns(state: &Mutex<Session>) -> Vec<(WindowId, i32, i32)> {
        let mut columns: Vec<_> = state
            .lock()
            .unwrap()
            .windows
            .iter()
            .map(|window| (window.id, window.frame.x, window.frame.width))
            .collect();
        columns.sort_by_key(|(_, x, _)| *x);
        columns
    }

    #[test]
    fn bringing_windows_back_checks_where_they_are_now_not_an_earlier_reading() {
        let (state, mut tiler, screens) = session();
        {
            let mut state = state.lock().unwrap();
            let mut hidden = state.windows.clone();
            for window in &mut hidden {
                window.frame.x = 899;
                window.frame.y = 499;
            }
            state.cached = Some(hidden);
        }
        assert_eq!(tiler.run(Command::Restore, &screens, &no_gaps()), Ok(0));
        for window in &state.lock().unwrap().windows {
            assert_eq!(window.frame, rect(10 * window.id as i32, 10, 300, 300));
        }
    }

    #[test]
    fn windows_keep_their_places_when_the_screen_locks_or_the_display_sleeps() {
        let (state, mut tiler, screens) = session();
        let before = columns(&state);
        assert_eq!(before, [(1, 0, 300), (3, 300, 300), (2, 600, 300)]);
        let mut tick = || {
            tiler
                .run(Command::Tick { active: true }, &screens, &no_gaps())
                .unwrap()
        };
        {
            let mut state = state.lock().unwrap();
            state.away = true;
            state.missing = [1, 2, 3].into();
        }
        tick();
        tick();
        {
            let mut state = state.lock().unwrap();
            state.away = false;
            state.missing = [1, 3].into();
            state.windows[1].frame = rect(40, 20, 500, 400);
        }
        tick();
        tick();
        state.lock().unwrap().missing.clear();
        for _ in 0..3 {
            tick();
        }
        assert_eq!(columns(&state), before);
    }

    #[test]
    fn a_shortcut_pressed_before_every_window_is_back_changes_nothing() {
        use actions::{Action, Direction};
        let (state, mut tiler, screens) = session();
        let before = columns(&state);
        {
            let mut state = state.lock().unwrap();
            state.away = true;
            state.missing = [1].into();
        }
        tiler
            .run(Command::Tick { active: true }, &screens, &no_gaps())
            .unwrap();
        state.lock().unwrap().away = false;
        assert_eq!(
            tiler.action(Action::Move(Direction::Right), &screens, &no_gaps()),
            Err(RETURNING.into())
        );
        {
            let mut state = state.lock().unwrap();
            state.missing.clear();
            state.stale = [1].into();
        }
        assert_eq!(
            tiler.action(Action::Move(Direction::Right), &screens, &no_gaps()),
            Err(RETURNING.into())
        );
        state.lock().unwrap().stale.clear();
        for _ in 0..3 {
            tiler
                .run(Command::Tick { active: true }, &screens, &no_gaps())
                .unwrap();
        }
        assert_eq!(columns(&state), before);
        tiler
            .action(Action::Move(Direction::Right), &screens, &no_gaps())
            .unwrap();
        assert_eq!(columns(&state), [(1, 0, 300), (2, 300, 300), (3, 600, 300)]);
    }

    #[test]
    fn a_window_closed_while_the_screen_was_locked_leaves_the_layout() {
        let (state, mut tiler, screens) = session();
        let mut tick = || {
            tiler
                .run(Command::Tick { active: true }, &screens, &no_gaps())
                .unwrap()
        };
        state.lock().unwrap().away = true;
        tick();
        {
            let mut state = state.lock().unwrap();
            state.away = false;
            state.windows.retain(|window| window.id != 3);
        }
        tick();
        tick();
        assert_eq!(columns(&state), [(1, 0, 450), (2, 450, 450)]);
    }

    #[test]
    fn a_move_still_works_when_the_last_read_missed_the_focused_window() {
        use actions::{Action, Direction};
        let (state, mut tiler, screens) = session();
        {
            let mut state = state.lock().unwrap();
            let mut partial = state.windows.clone();
            partial.retain(|window| window.id != 3);
            state.cached = Some(partial);
        }
        tiler
            .action(Action::Move(Direction::Right), &screens, &no_gaps())
            .unwrap();
        assert_eq!(columns(&state), [(1, 0, 300), (2, 300, 300), (3, 600, 300)]);
    }

    #[test]
    fn a_move_waits_briefly_for_focus_to_settle_then_gives_up() {
        use actions::{Action, Direction};
        let (state, mut tiler, screens) = session();
        state.lock().unwrap().focus_after = 2;
        tiler
            .action(Action::Move(Direction::Right), &screens, &no_gaps())
            .unwrap();
        assert_eq!(columns(&state), [(1, 0, 300), (2, 300, 300), (3, 600, 300)]);
        state.lock().unwrap().focused = None;
        assert_eq!(
            tiler.action(Action::Move(Direction::Left), &screens, &no_gaps()),
            Err("No focused window.".into())
        );
    }

    type Glided = Arc<Mutex<Vec<(Vec<Move>, bool)>>>;

    struct Gliding {
        windows: Vec<Observed>,
        instant: Arc<Mutex<Vec<Move>>>,
        glided: Glided,
        gliding: Arc<Mutex<BTreeSet<WindowId>>>,
    }

    struct Still(Gliding);

    impl Desktop for Still {
        fn support(&self) -> Support {
            Support {
                animation: false,
                ..Support::ALL
            }
        }
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            self.0.windows()
        }
        fn focused(&self) -> Result<WindowId, String> {
            self.0.focused()
        }
        fn apply(&mut self, moves: &[Move]) {
            self.0.apply(moves);
        }
        fn apply_animated(&mut self, moves: &[Move], animation: &animation::AnimationConfig) {
            self.0.apply_animated(moves, animation);
        }
    }

    #[test]
    fn retiles_are_instant_where_the_backend_cannot_animate() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let instant = Arc::new(Mutex::new(Vec::new()));
        let glided = Glided::default();
        let mut tiler = Tiler::new(Box::new(Still(Gliding {
            windows: vec![
                window(1, "Editor", rect(5, 5, 50, 50)),
                window(2, "Notes", rect(60, 5, 50, 50)),
            ],
            instant: instant.clone(),
            glided: glided.clone(),
            gliding: Arc::default(),
        })));
        let mut config = no_gaps();
        config.animation.retile = true;
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let ticked = instant.lock().unwrap().len();
        assert_eq!(ticked, 2);
        tiler
            .action(actions::Action::Fullscreen, &screens, &config)
            .unwrap();
        assert!(instant.lock().unwrap().len() > ticked);
        assert!(glided.lock().unwrap().is_empty());
    }

    impl Desktop for Gliding {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.windows.clone())
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(1)
        }
        fn gliding(&self) -> BTreeSet<WindowId> {
            self.gliding.lock().unwrap().clone()
        }
        fn apply(&mut self, moves: &[Move]) {
            self.instant.lock().unwrap().extend_from_slice(moves);
        }
        fn apply_animated(&mut self, moves: &[Move], animation: &animation::AnimationConfig) {
            self.glided
                .lock()
                .unwrap()
                .push((moves.to_vec(), animation.enabled()));
        }
    }

    #[test]
    fn the_tick_and_command_paths_hand_retiles_to_the_animation() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let instant = Arc::new(Mutex::new(Vec::new()));
        let glided = Arc::new(Mutex::new(Vec::new()));
        let mut tiler = Tiler::new(Box::new(Gliding {
            windows: vec![
                window(1, "Editor", rect(5, 5, 50, 50)),
                window(2, "Notes", rect(60, 5, 50, 50)),
            ],
            instant: instant.clone(),
            glided: glided.clone(),
            gliding: Arc::default(),
        }));
        let mut config = no_gaps();
        config.animation.retile = true;
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        assert_eq!(glided.lock().unwrap().len(), 1);
        assert!(glided.lock().unwrap()[0].1, "the tick passes the setting");
        assert!(instant.lock().unwrap().is_empty());
        tiler
            .action(actions::Action::Fullscreen, &screens, &config)
            .unwrap();
        let glided = glided.lock().unwrap();
        assert!(glided.len() >= 2, "the command retiled");
        assert!(
            glided.iter().all(|(_, enabled)| *enabled),
            "commands pass the setting"
        );
        assert!(instant.lock().unwrap().is_empty());
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Arrival {
        Instant,
        Glided,
        Reported,
    }

    fn refused_after_glide(arrival: Arrival) -> (Engine, Vec<Move>, bool) {
        let (mut engine, screens, mut windows, config) = refusing();
        if arrival != Arrival::Instant {
            windows[0].frame = rect(0, 0, 500, 500);
            windows[1].frame = rect(500, 0, 500, 500);
            engine.gliding = [1, 2].into();
            for _ in 0..3 {
                assert!(engine.step(&screens, &windows, &config).is_empty());
            }
            engine.gliding.clear();
            windows[1].frame = rect(400, 0, 600, 500);
            if arrival == Arrival::Reported {
                engine.finished = vec![(2, windows[1].frame)];
            }
        }
        let mut moves = engine.step(&screens, &windows, &config);
        let settled = engine.windows[&2].settled;
        for _ in 1..6 {
            moves.extend(engine.step(&screens, &windows, &config));
        }
        (engine, moves, settled)
    }

    #[test]
    fn a_refused_final_frame_after_a_glide_learns_like_animation_off() {
        let (plain, plain_moves, _) = refused_after_glide(Arrival::Instant);
        let (glided, glided_moves, _) = refused_after_glide(Arrival::Glided);
        assert_eq!(glided.minimums.get(&2), Some(&(600, 0)));
        assert_eq!(glided.minimums, plain.minimums);
        assert_eq!(glided_moves, plain_moves);
    }

    #[test]
    fn a_finished_glide_read_off_its_tile_is_not_settled_and_learns_like_animation_off() {
        let (plain, plain_moves, _) = refused_after_glide(Arrival::Instant);
        let (glided, glided_moves, settled) = refused_after_glide(Arrival::Reported);
        assert!(!settled);
        assert_eq!(glided.minimums.get(&2), Some(&(600, 0)));
        assert_eq!(glided.minimums, plain.minimums);
        assert_eq!(glided_moves, plain_moves);
    }

    #[test]
    fn a_gliding_window_is_never_settled_or_read_as_a_hand_move() {
        let (mut engine, screens, mut windows, config) = two_tiles();
        engine.gliding = [2].into();
        windows[1].frame = rect(700, 0, 300, 500);
        for _ in 0..4 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
        assert!(!engine.windows[&2].settled);
        assert!(engine.minimums.is_empty());
        assert!(engine.gliding.contains(&2));
    }

    #[test]
    fn a_window_pressed_on_mid_glide_is_on_its_tile_and_can_be_dropped_to_swap() {
        let (mut engine, screens, mut windows, config) = pair();
        let tile = windows[0].frame;
        engine.gliding = [1].into();
        windows[0].frame = rect(120, 0, 380, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.gliding.clear();
        engine.finished = vec![(1, tile)];
        windows[0].frame = rect(600, 100, 500, 500);
        engine.record_drop(1, windows[0].frame, 750, 250);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn a_window_pressed_on_mid_glide_and_resized_at_once_moves_its_neighbour() {
        let (mut engine, screens, mut windows, config) = two_tiles();
        engine.gliding = [1].into();
        windows[0].frame = rect(0, 0, 380, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.gliding.clear();
        engine.finished = vec![(1, rect(0, 0, 500, 500))];
        windows[0].frame = rect(0, 0, 400, 500);
        let mut moves = Vec::new();
        for _ in 0..3 {
            moves.extend(engine.step(&screens, &windows, &config));
        }
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(400, 0, 600, 500)
        }));
    }

    #[test]
    fn a_click_during_a_glide_leaves_the_layout_as_animation_off_would() {
        let (mut engine, screens, mut windows, config) = two_tiles();
        engine.gliding = [1, 2].into();
        windows[1].frame = rect(650, 0, 350, 500);
        engine.step(&screens, &windows, &config);
        engine.gliding.clear();
        windows[1].frame = rect(500, 0, 500, 500);
        engine.button = true;
        let mut moves = engine.step(&screens, &windows, &config);
        engine.button = false;
        for _ in 0..4 {
            moves.extend(engine.step(&screens, &windows, &config));
        }
        assert!(moves.is_empty(), "{moves:?}");
        assert!(engine.minimums.is_empty());
    }

    #[test]
    fn closed_windows_forget_their_minimum() {
        let (mut engine, screens, mut windows, config) = two_tiles();
        engine.minimums.insert(2, (450, 0));
        windows.pop();
        engine.step(&screens, &windows, &config);
        assert!(engine.minimums.is_empty());
    }

    #[test]
    fn a_hand_resize_inside_a_nested_group_moves_that_group_s_edge() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 600), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let tree = engine.trees.get_mut("A").unwrap();
        tree.children.truncate(1);
        tree.children.push(tree::Child {
            node: tree::Node::Container(Container {
                orientation: Some(Orientation::Vertical),
                mode: tree::Mode::Tiles,
                children: vec![
                    tree::Child {
                        node: tree::Node::Window(2),
                        weight: 1.0,
                    },
                    tree::Child {
                        node: tree::Node::Window(3),
                        weight: 1.0,
                    },
                ],
            }),
            weight: 1.0,
        });
        engine.invalidate();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        let top = windows.iter().position(|w| w.id == 2).unwrap();
        let from = windows[top].frame;
        windows[top].frame = Rect {
            height: from.height + 100,
            ..from
        };
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        assert!(moves.contains(&Move {
            id: 3,
            frame: rect(500, from.height + 100, 500, 600 - from.height - 100)
        }));
        assert!(moves.iter().all(|m| m.id != 1));
    }

    #[test]
    fn a_full_screen_window_tiles_back_after_a_hand_resize() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        engine.fullscreen.insert("A".into(), 1);
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(0, 0, 700, 500);
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(
            moves,
            vec![Move {
                id: 1,
                frame: rect(0, 0, 1000, 500)
            }]
        );
    }

    #[test]
    fn a_window_covering_its_monitor_stays_untiled_and_keeps_its_neighbour_still() {
        // A bar strip 46 pixels deep sits above the work area, as on Windows.
        let screens = vec![screen("A", "Built-in", rect(0, 46, 1000, 600), true)];
        let windows = vec![
            window(1, "Game", rect(10, 60, 300, 300)),
            window(2, "Editor", rect(20, 60, 300, 300)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (moves, tiles) = scenario.step();
        assert!(moves.is_empty());
        // The game goes fullscreen: no frame, the whole monitor.
        let monitor = rect(0, 0, 1000, 646);
        scenario.windows[0].frame = monitor;
        scenario.engine.covering = [1].into();
        for _ in 0..3 {
            let (moves, frames) = scenario.step();
            assert!(
                moves.is_empty(),
                "tiles moved for a fullscreen window: {moves:?}"
            );
            assert_eq!(frames[&1], monitor);
            assert_eq!(frames[&2], tiles[&2]);
        }
        // Back in a window, the game returns to its tile once its frame
        // holds still, as after any move the manager did not make.
        scenario.windows[0].frame = rect(100, 100, 640, 480);
        scenario.engine.covering.clear();
        scenario.step();
        let (_, frames) = scenario.step();
        assert_eq!(frames, tiles);
        let (moves, _) = scenario.step();
        assert!(moves.is_empty());
    }

    #[test]
    fn a_maximised_tile_leaves_every_share_alone_and_a_dragged_one_tiles_back() {
        let area = rect(0, 0, 1200, 600);
        let screens = vec![screen("A", "Built-in", area, true)];
        let windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Notes", rect(20, 10, 300, 300)),
            window(3, "Mail", rect(30, 10, 300, 300)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (_, tiles) = scenario.step();

        scenario.windows[1].frame = area;
        scenario.engine.covering = [2].into();
        for _ in 0..3 {
            let (moves, frames) = scenario.step();
            assert!(
                moves.is_empty(),
                "tiles moved for a maximised one: {moves:?}"
            );
            assert_eq!(frames[&1], tiles[&1]);
            assert_eq!(frames[&3], tiles[&3]);
        }
        scenario.windows[1].frame = tiles[&2];
        scenario.engine.covering.clear();
        scenario.step();
        let (_, frames) = scenario.step();
        assert_eq!(frames, tiles);

        scenario.windows[1].frame = area;
        scenario.engine.covering = [2].into();
        scenario.engine.held_move = Some(2);
        scenario.engine.record_drop(2, area, 600, 2);
        scenario.step();
        let (_, frames) = scenario.step();
        assert_eq!(frames, tiles);
    }

    #[test]
    fn a_maximised_tile_put_back_by_escape_stays_maximised() {
        let area = rect(0, 0, 1200, 600);
        let screens = vec![screen("A", "Built-in", area, true)];
        let windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Notes", rect(20, 10, 300, 300)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (_, tiles) = scenario.step();
        let carried = Rect {
            x: tiles[&2].x - 200,
            y: tiles[&2].y + 80,
            ..tiles[&2]
        };
        let mut drag = |maximised_at_first: bool| {
            if maximised_at_first {
                scenario.windows[1].frame = area;
                scenario.engine.covering = [2].into();
            } else {
                scenario.windows[1].frame = tiles[&2];
                scenario.engine.covering.clear();
            }
            scenario.step();
            assert!(scenario.engine.track_drag(2, carried));
            scenario.windows[1].frame = carried;
            scenario.engine.covering.clear();
            scenario.engine.button = true;
            scenario.step();
            scenario.windows[1].frame = area;
            scenario.engine.covering = [2].into();
            scenario.step();
            scenario.engine.button = false;
            scenario.engine.record_drop(2, area, 600, 300);
            scenario.engine.dropped.as_mut().unwrap().gesture = placement::Gesture::Cancel;
            scenario.step();
            scenario.step().1
        };
        assert_eq!(drag(true)[&2], area);
        assert_eq!(drag(false), tiles);
    }

    fn three_uneven_tiles() -> (Scenario, BTreeMap<WindowId, Rect>) {
        use actions::Action;
        let area = rect(0, 0, 1200, 600);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            (1..=3)
                .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect(),
            no_gaps(),
        );
        scenario.step();
        scenario
            .engine
            .trees
            .get_mut("A")
            .unwrap()
            .edit(Action::Grow, 2, area, tree::InnerGaps::all(0), 0)
            .unwrap();
        scenario.engine.invalidate();
        for _ in 0..2 {
            scenario.step();
        }
        let (_, tiles) = scenario.step();
        (scenario, tiles)
    }

    #[test]
    fn a_minimised_window_comes_back_to_its_own_column_at_its_own_width() {
        for id in 1..=3 {
            let (mut scenario, tiles) = three_uneven_tiles();
            assert_ne!(tiles[&2].width, tiles[&1].width);
            scenario.engine.alive = [1, 2, 3].into();
            let at = scenario.windows.iter().position(|w| w.id == id).unwrap();
            let minimised = scenario.windows.remove(at);
            for _ in 0..3 {
                scenario.step();
            }
            scenario.windows.push(minimised);
            for _ in 0..3 {
                scenario.step();
            }
            let (moves, frames) = scenario.step();
            assert!(moves.is_empty());
            for (id, tile) in &tiles {
                assert!(frames[id].near(*tile, 1), "{id}: {frames:?} not {tiles:?}");
            }
        }
    }

    #[test]
    fn minimised_windows_keep_their_order_however_they_come_back() {
        for [first, second] in [[1, 2], [2, 1], [1, 3], [3, 1], [2, 3], [3, 2]] {
            for order in [[first, second], [second, first]] {
                let (mut scenario, tiles) = three_uneven_tiles();
                scenario.engine.alive = [1, 2, 3].into();
                let all = scenario.windows.clone();
                for id in [first, second] {
                    scenario.windows.retain(|window| window.id != id);
                    scenario.step();
                    scenario.step();
                }
                for id in order {
                    scenario
                        .windows
                        .push(all.iter().find(|window| window.id == id).unwrap().clone());
                    scenario.step();
                    scenario.step();
                }
                let (_, frames) = scenario.step();
                let left = |frames: &BTreeMap<WindowId, Rect>| {
                    let mut ids: Vec<_> = frames.keys().copied().collect();
                    ids.sort_by_key(|id| frames[id].x);
                    ids
                };
                assert_eq!(left(&frames), left(&tiles), "{first} {second}, {order:?}");
            }
        }
    }

    #[test]
    fn a_minimised_window_returns_to_a_group_made_while_another_was_minimised() {
        use actions::{Action, Column, Direction};
        let area = rect(0, 0, 1600, 900);
        for (layout, action, minimised_first) in [
            (tree::Mode::Tiles, Action::Join(Direction::Left), vec![1, 4]),
            (tree::Mode::Split, Action::RotateSplit, vec![1, 4]),
            (
                tree::Mode::Scrolling,
                Action::Column(Column::TakeIn),
                vec![1, 4],
            ),
        ] {
            for away in minimised_first {
                let config = TilingConfig {
                    layout,
                    ..no_gaps()
                };
                let mut scenario = Scenario::new(
                    vec![screen("A", "Built-in", area, true)],
                    (1..=4)
                        .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                        .collect(),
                    config,
                );
                scenario.engine.alive = (1..=4).collect();
                let all = scenario.windows.clone();
                let settled = |scenario: &mut Scenario| {
                    for _ in 0..3 {
                        scenario.step();
                    }
                    scenario.engine.trees["A"].clone()
                };
                settled(&mut scenario);
                scenario.windows.retain(|w| w.id != away);
                settled(&mut scenario);
                let (screens, config) = (scenario.screens.clone(), scenario.config.clone());
                if layout == tree::Mode::Scrolling {
                    scenario
                        .engine
                        .edit_strip(action, "A", 2, &screens, &config)
                        .unwrap();
                } else {
                    let tree = scenario.engine.trees.get_mut("A").unwrap();
                    tree.edit(action, 3, area, tree::InnerGaps::all(0), 0)
                        .unwrap();
                    scenario.engine.areas.remove("A");
                }
                let grouped = settled(&mut scenario);

                scenario.windows.retain(|w| w.id != 3);
                settled(&mut scenario);
                scenario.windows.push(all[2].clone());
                let back = settled(&mut scenario);
                assert!(
                    back.same_groups(&grouped, tree::Orientation::Horizontal),
                    "{layout:?} without {away}: {back:?} not {grouped:?}"
                );

                scenario.windows.push(all[away as usize - 1].clone());
                let mut all_back = settled(&mut scenario);
                assert_eq!(all_back.windows(), [1, 2, 3, 4], "{layout:?} {away}");
                if (layout, away) != (tree::Mode::Split, 4) {
                    let own = tree::Node::Window(away);
                    let at = all_back.children.iter().position(|c| c.node == own);
                    let at = at.unwrap_or_else(|| panic!("{layout:?} {away}: {all_back:?}"));
                    all_back.children.remove(at);
                    assert!(
                        all_back.same_groups(&grouped, tree::Orientation::Horizontal),
                        "{layout:?} {away}: {all_back:?} not {grouped:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_new_window_with_a_closed_window_s_id_joins_at_the_end() {
        let (mut scenario, _) = three_uneven_tiles();
        scenario.engine.alive = [2, 3].into();
        let first = scenario.windows.remove(0);
        scenario.step();
        scenario.engine.alive = [1, 2, 3].into();
        scenario.windows.push(first);
        scenario.step();
        scenario.step();
        let (_, frames) = scenario.step();
        assert!(frames[&1].x > frames[&2].x && frames[&1].x > frames[&3].x);
    }

    #[test]
    fn a_shortcut_on_a_new_window_the_mouse_holds_is_refused_until_it_is_let_go() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        {
            let mut state = state.lock().unwrap();
            state
                .windows
                .push(window(4, "Browser", rect(500, 100, 300, 300)));
            state.focused = 4;
            state.button = true;
        }
        let tick = Command::Tick { active: true };
        tiler.run(tick, &screens, &config).unwrap();
        for action in [
            Action::Float,
            Action::Fullscreen,
            Action::Move(Direction::Left),
            Action::Focus(Direction::Left),
            Action::Next,
            Action::Grow,
            Action::Balance,
            Action::CloseOthers,
        ] {
            assert_eq!(
                tiler.action(action, &screens, &config),
                Err("Focus a tiled window first.".into()),
                "{action:?}"
            );
        }
        state.lock().unwrap().button = false;
        tiler.run(tick, &screens, &config).unwrap();
        assert_eq!(
            tiler.action(Action::Move(Direction::Left), &screens, &config),
            Ok(())
        );
        assert_eq!(tiler.engine.trees["A"].windows(), vec![1, 2, 4, 3]);
    }

    fn uneven_workspace() -> (Scenario, BTreeMap<WindowId, Rect>) {
        use actions::Action;
        let area = rect(0, 0, 1200, 600);
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", area, true)],
            (1..=3)
                .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect(),
            no_gaps(),
        );
        scenario.engine.desks = desks(
            &[(1, "Code"), (2, "Code"), (3, "Code")],
            &[("Code", "A")],
            &[("A", "Code")],
        );
        scenario.step();
        scenario
            .engine
            .trees
            .get_mut("Code")
            .unwrap()
            .edit(Action::Grow, 2, area, tree::InnerGaps::all(0), 0)
            .unwrap();
        scenario.engine.invalidate();
        for _ in 0..2 {
            scenario.step();
        }
        let (_, tiles) = scenario.step();
        assert_ne!(tiles[&1].width, tiles[&2].width);
        (scenario, tiles)
    }

    fn rename_workspace(scenario: &mut Scenario) {
        scenario.engine.rename_desk("Code", "Review");
        scenario.engine.desks = desks(
            &[(1, "Review"), (2, "Review"), (3, "Review")],
            &[("Review", "A")],
            &[("A", "Review")],
        );
    }

    fn assert_tiled_at(scenario: &mut Scenario, tiles: &BTreeMap<WindowId, Rect>) {
        for _ in 0..3 {
            scenario.step();
        }
        let (moves, frames) = scenario.step();
        assert!(moves.is_empty(), "{moves:?}");
        for (id, tile) in tiles {
            assert!(frames[id].near(*tile, 1), "{id}: {frames:?} not {tiles:?}");
        }
    }

    #[test]
    fn a_floated_window_tiles_back_into_its_place_after_its_workspace_is_renamed() {
        let (mut scenario, tiles) = uneven_workspace();
        let slot = scenario.engine.float_slot("Code", 1).unwrap();
        scenario.engine.float_slots.insert(1, slot);
        scenario.engine.float_overrides.insert(1, true);
        scenario.step();
        rename_workspace(&mut scenario);
        scenario.step();
        scenario.engine.float_overrides.remove(&1);
        assert_tiled_at(&mut scenario, &tiles);
    }

    #[test]
    fn a_minimised_window_comes_back_to_its_place_after_its_workspace_is_renamed() {
        let (mut scenario, tiles) = uneven_workspace();
        scenario.engine.alive = [1, 2, 3].into();
        let minimised = scenario.windows.remove(1);
        for _ in 0..2 {
            scenario.step();
        }
        rename_workspace(&mut scenario);
        scenario.step();
        scenario.windows.push(minimised);
        assert_tiled_at(&mut scenario, &tiles);
    }

    #[test]
    fn windows_that_all_left_come_back_to_their_places_after_their_workspace_is_renamed() {
        let (mut scenario, tiles) = uneven_workspace();
        let away = std::mem::take(&mut scenario.windows);
        scenario.step();
        rename_workspace(&mut scenario);
        scenario.step();
        scenario.windows = away;
        assert_tiled_at(&mut scenario, &tiles);
    }

    #[test]
    fn renaming_a_workspace_leaves_its_old_name_in_no_record() {
        let name = || "OldName".to_owned();
        let tree = || Container {
            children: vec![tree::Child {
                node: tree::Node::Window(1),
                weight: 1.0,
            }],
            ..Container::default()
        };
        let mut tracked = Tracked::new(rect(0, 0, 100, 100));
        tracked.tree = Some("OldName".into());
        tracked.member = Some("OldName".into());
        let mut engine = Engine {
            trees: [(name(), tree())].into(),
            tree_layouts: [(name(), tree::Mode::Tiles)].into(),
            workspace_modes: [(name(), tree::Mode::Tiles)].into(),
            active_zones: [(name(), zones::preset("halves").unwrap())].into(),
            zone_assignments: [(name(), [(1, "halves-1".into())].into())].into(),
            windows: [(1, tracked)].into(),
            areas: [(
                name(),
                ("A".into(), rect(0, 0, 100, 100), InnerGaps::all(0)),
            )]
            .into(),
            zone_floats: [(1, Some(name()))].into(),
            left_zones: [(
                1,
                zones::LeftZone {
                    tree: name(),
                    zone: "halves-1".into(),
                    shared: false,
                },
            )]
            .into(),
            fullscreen: [(name(), 1)].into(),
            float_slots: [(
                1,
                FloatSlot {
                    tree: name(),
                    anchor: 2,
                    after: true,
                    group: strip::Return::Beside,
                    tiles: None,
                    order: Vec::new(),
                },
            )]
            .into(),
            tree_focus: [(name(), 1)].into(),
            desks: DeskView {
                members: [(1, name())].into(),
                displays: [(name(), "A".into())].into(),
                selected: [("A".into(), name())].into(),
                layouts: [(name(), tree::Mode::Tiles)].into(),
                zone_layouts: [(name(), "halves".into())].into(),
                display_layouts: [(name(), BTreeMap::new())].into(),
            },
            reassigned: [(1, name())].into(),
            dropped: Some(Drop {
                id: 1,
                point: (0, 0),
                hit: None,
                gesture: placement::Gesture::Place(placement::Placement {
                    workspace: name(),
                    display: "A".into(),
                    layout: "halves".into(),
                    zone: "halves-1".into(),
                }),
                at: std::time::Instant::now(),
            }),
            minimised: strip::Minimised::holding("OldName", 1, tree()),
            strips: strip::Strips::holding("OldName", 1, tree()),
            away: [(
                name(),
                vec![Away {
                    tree: tree(),
                    with_minimised: tree(),
                    shape: None,
                    centred: Some(1),
                    layout: tree::Mode::Tiles,
                }],
            )]
            .into(),
            ..Engine::default()
        };
        let count = |engine: &Engine, name: &str| format!("{engine:?}").matches(name).count();
        let records = count(&engine, "OldName");
        assert_eq!(records, 30);

        engine.rename_desk("OldName", "NewName");

        assert_eq!(count(&engine, "OldName"), 0, "{engine:#?}");
        assert_eq!(count(&engine, "NewName"), records);
    }

    #[test]
    fn a_display_that_returns_takes_zone_drops_after_it_left_with_a_fullscreen_window() {
        let screens = vec![
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "External", rect(1000, 0, 1000, 500), false),
        ];
        let windows = vec![
            window(1, "Editor", rect(10, 10, 100, 100)),
            window(2, "Browser", rect(1010, 10, 100, 100)),
        ];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        scenario.engine.fullscreen.insert("B".into(), 2);
        scenario.engine.areas.remove("B");
        scenario.step();
        scenario.step();

        let external = scenario.screens.pop().unwrap();
        for _ in 0..2 {
            scenario.step();
        }
        scenario.screens.push(external);
        for _ in 0..2 {
            scenario.step();
        }

        let point = (1100, 100);
        let target = scenario
            .engine
            .targets(1, &scenario.screens, &scenario.config, point)
            .expect("the returned display takes the drop");
        scenario.windows[0].frame.x = 1000;
        let mut drop = scenario
            .engine
            .drag_at(1, scenario.windows[0].frame, point, |_| None)
            .unwrap();
        drop.gesture = placement::Gesture::Place(target.placement.unwrap());
        scenario.engine.dropped = Some(drop);
        let (_, frames) = scenario.step();
        assert_eq!(scenario.engine.trees["B"].windows(), vec![1]);
        assert_eq!(frames[&1], target.preview.zones[0].rect);
    }

    fn reopened(id: WindowId) -> Observed {
        window(id, "Browser", rect(500, 100, 320, 240))
    }

    #[test]
    fn a_different_app_with_a_closed_window_s_id_inherits_neither_its_float_nor_its_frame() {
        let (mut scenario, _) = three_uneven_tiles();
        let slot = scenario.engine.float_slot("A", 1).unwrap();
        scenario.engine.float_slots.insert(1, slot);
        scenario.engine.float_overrides.insert(1, true);
        scenario.step();
        scenario.windows.remove(0);
        scenario.step();

        scenario.windows.push(reopened(1));
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), vec![2, 3, 1]);
        assert!(scenario.engine.restore().contains(&Move {
            id: 1,
            frame: reopened(1).frame,
        }));
    }

    #[test]
    fn a_floated_window_whose_traits_change_while_hidden_still_floats_when_it_returns() {
        let (mut scenario, _) = three_uneven_tiles();
        scenario.engine.float_overrides.insert(1, true);
        scenario.step();
        let mut hidden = scenario.windows.remove(0);
        scenario.step();
        hidden.traits.title = "Another title".into();
        let frame = hidden.frame;
        scenario.windows.push(hidden);
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), vec![2, 3]);
        assert_eq!(scenario.step().1[&1], frame);
        assert!(scenario.engine.restore().contains(&Move {
            id: 1,
            frame: rect(10, 10, 300, 300),
        }));
    }

    #[test]
    fn a_different_app_with_a_minimised_window_s_id_joins_at_the_end() {
        let (mut scenario, _) = three_uneven_tiles();
        scenario.engine.alive = [1, 2, 3].into();
        scenario.windows.remove(0);
        for _ in 0..2 {
            scenario.step();
        }
        scenario.windows.push(reopened(1));
        for _ in 0..3 {
            scenario.step();
        }

        assert_eq!(scenario.engine.trees["A"].windows(), vec![2, 3, 1]);
    }

    #[test]
    fn a_different_app_with_a_minimised_window_s_id_leaves_the_place_of_another_one_alone() {
        for noted_first in [false, true] {
            let (mut scenario, _) = three_uneven_tiles();
            scenario.engine.alive = [1, 2, 3].into();
            scenario.windows.remove(0);
            scenario.step();
            let minimised = scenario.windows.remove(0);
            scenario.step();
            if noted_first {
                scenario.engine.remember(&reopened(1));
            }
            scenario.windows.push(reopened(1));
            scenario.step();
            scenario.windows.push(minimised);
            for _ in 0..3 {
                scenario.step();
            }

            let order = scenario.engine.trees["A"].windows();
            assert_eq!(order, vec![2, 3, 1], "noted first: {noted_first}");
        }
    }

    #[test]
    fn a_different_app_with_an_away_window_s_id_joins_after_the_windows_that_came_back() {
        for noted_first in [false, true] {
            let mut scenario = arranged_four();
            let mut away = std::mem::take(&mut scenario.windows);
            scenario.step();
            away[0] = reopened(1);
            if noted_first {
                scenario.engine.remember(&away[0]);
            }
            scenario.windows = away;
            for _ in 0..3 {
                scenario.step();
            }

            let order = scenario.engine.trees["A"].windows();
            assert_eq!(order, vec![3, 2, 4, 1], "noted first: {noted_first}");
        }
    }

    #[test]
    fn a_window_that_takes_its_own_size_a_moment_late_leaves_the_others_even() {
        for own in [(700, 600), (300, 600), (400, 300)] {
            let mut scenario = Scenario::new(
                vec![screen("A", "Built-in", rect(0, 0, 1600, 600), true)],
                [1, 2]
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .into(),
                no_gaps(),
            );
            scenario.engine.by_hand = Some(BTreeSet::new());
            for _ in 0..3 {
                scenario.step();
            }
            let even = scenario.step().1;
            for _ in 0..3 {
                scenario
                    .windows
                    .push(window(3, "Password", rect(600, 100, own.0, own.1)));
                scenario.step();
                let mut moves = Vec::new();
                for _ in 0..40 {
                    let asked = scenario.windows[2].frame;
                    moves = scenario.step().0;
                    let now = &mut scenario.windows[2].frame;
                    if *now == asked {
                        now.x += (now.width - own.0) / 2;
                        (now.width, now.height) = own;
                    }
                }
                assert!(moves.is_empty(), "the window takes {own:?}: {moves:?}");
                scenario.windows.pop();
                for _ in 0..3 {
                    scenario.step();
                }
                let frames = scenario.step().1;
                assert!(
                    even.iter().all(|(id, tile)| frames[id].near(*tile, 2)),
                    "the window takes {own:?}: {frames:?}"
                );
            }
        }
    }

    #[test]
    fn tiles_stay_equal_when_the_system_puts_windows_back_after_the_screen_area_changes() {
        let areas = [(25, 575), (0, 600)].map(|(y, height)| rect(0, y, 1000, height));
        let mut scenario = Scenario::new(
            vec![screen("A", "Built-in", areas[0], true)],
            [1, 2]
                .map(|id| window(id, "Editor", rect(10 * id as i32, 40, 300, 300)))
                .into(),
            no_gaps(),
        );
        scenario.engine.by_hand = Some(BTreeSet::new());
        for _ in 0..3 {
            scenario.step();
        }
        for area in [areas[1], areas[0], areas[1]] {
            scenario.screens = vec![screen("A", "Built-in", area, true)];
            for late in [false, true] {
                if late {
                    scenario.step();
                }
                scenario.windows[0].frame = rect(0, area.y, 87, 300);
                scenario.windows[1].frame = rect(87, area.y, 913, 300);
                for _ in 0..4 {
                    scenario.step();
                }
                let (_, frames) = scenario.step();
                let half = |x| rect(x, area.y, 500, area.height);
                assert_eq!(frames[&1], half(0), "late: {late}");
                assert_eq!(frames[&2], half(500), "late: {late}");
            }
        }
    }

    #[test]
    fn only_a_resize_by_hand_changes_the_shares_where_the_system_reports_them() {
        let (mut scenario, tiles) = three_uneven_tiles();
        let wide = Rect {
            width: tiles[&1].width + 120,
            ..tiles[&1]
        };
        scenario.engine.by_hand = Some(BTreeSet::new());
        scenario.windows[0].frame = wide;
        for _ in 0..4 {
            scenario.step();
        }
        assert_eq!(scenario.step().1, tiles, "the app resized itself");

        scenario.engine.by_hand = Some([1].into());
        scenario.windows[0].frame = wide;
        for _ in 0..4 {
            scenario.step();
        }
        assert_eq!(scenario.step().1[&1].width, wide.width);
    }

    #[test]
    fn a_frameless_window_the_tiler_sized_to_the_whole_display_still_shares_it() {
        // No taskbar or bar on this display, so its tile is the whole monitor.
        let area = rect(0, 0, 1000, 600);
        let screens = vec![screen("A", "Built-in", area, true)];
        let windows = vec![window(1, "Player", rect(10, 10, 300, 300))];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (_, frames) = scenario.step();
        assert_eq!(frames[&1], area);
        // The platform sees a frameless window filling its monitor, but the
        // tiler put it there.
        scenario.engine.covering = [1].into();
        scenario
            .windows
            .push(window(2, "Editor", rect(20, 20, 300, 300)));
        scenario.step();
        let (_, frames) = scenario.step();
        assert_eq!(frames[&1], rect(0, 0, 500, 600));
        assert_eq!(frames[&2], rect(500, 0, 500, 600));
    }

    #[test]
    fn a_window_that_opens_covering_its_monitor_is_not_tiled_until_it_leaves() {
        let screens = vec![screen("A", "Built-in", rect(0, 46, 1000, 600), true)];
        let windows = vec![window(2, "Editor", rect(20, 60, 300, 300))];
        let mut scenario = Scenario::new(screens, windows, no_gaps());
        scenario.step();
        let (_, alone) = scenario.step();
        assert_eq!(alone[&2], rect(0, 46, 1000, 600));
        let monitor = rect(0, 0, 1000, 646);
        scenario.windows.push(window(1, "Game", monitor));
        scenario.engine.covering = [1].into();
        for _ in 0..2 {
            let (moves, frames) = scenario.step();
            assert!(moves.is_empty(), "{moves:?}");
            assert_eq!(frames[&1], monitor);
        }
        scenario.windows[1].frame = rect(100, 100, 640, 480);
        scenario.engine.covering.clear();
        let (moves, _) = scenario.step();
        assert!(moves.iter().any(|m| m.id == 1), "{moves:?}");
        assert!(moves.iter().any(|m| m.id == 2), "{moves:?}");
    }

    #[test]
    fn an_accordion_window_tiles_back_after_a_hand_resize() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(10, 10, 300, 300)),
            window(2, "Editor", rect(20, 10, 300, 300)),
        ];
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "layout": "accordion", "accordionPadding": 30}),
        )
        .unwrap();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        let tile = windows[0].frame;
        windows[0].frame = Rect {
            width: tile.width - 200,
            ..tile
        };
        engine.step(&screens, &windows, &config);
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(moves, vec![Move { id: 1, frame: tile }]);
    }

    #[test]
    fn a_window_that_refuses_both_axes_gets_room_on_each() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 600), true)];
        let mut windows: Vec<Observed> = (1..=3)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config = no_gaps();
        let mut engine = Engine::default();
        engine.step(&screens, &windows, &config);
        let tree = engine.trees.get_mut("A").unwrap();
        tree.children.truncate(1);
        tree.children.push(tree::Child {
            node: tree::Node::Container(Container {
                orientation: Some(Orientation::Vertical),
                mode: tree::Mode::Tiles,
                children: vec![
                    tree::Child {
                        node: tree::Node::Window(2),
                        weight: 1.0,
                    },
                    tree::Child {
                        node: tree::Node::Window(3),
                        weight: 1.0,
                    },
                ],
            }),
            weight: 1.0,
        });
        engine.invalidate();
        engine.step(&screens, &windows, &config);
        windows[0].frame = rect(0, 0, 500, 600);
        windows[1].frame = rect(400, 0, 600, 400);
        windows[2].frame = rect(500, 300, 500, 300);
        let mut moves = Vec::new();
        for _ in 0..6 {
            moves.extend(engine.step(&screens, &windows, &config));
        }
        assert_eq!(engine.minimums.get(&2), Some(&(600, 400)));
        assert!(moves.contains(&Move {
            id: 1,
            frame: rect(0, 0, 400, 600)
        }));
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(400, 0, 600, 400)
        }));
        assert!(moves.contains(&Move {
            id: 3,
            frame: rect(400, 400, 600, 200)
        }));
    }

    fn pair() -> (Engine, [Screen; 1], Vec<Observed>, TilingConfig) {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(0, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        (engine, screens, windows, config)
    }

    #[test]
    fn a_drop_recorded_at_release_swaps_whatever_the_pointer_does_next() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        engine.record_drop(1, windows[0].frame, 750, 250);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn a_drop_that_swaps_windows_is_one_step_named_swap_windows() {
        let (engine, screens, mut windows, config) = pair();
        let mut tiler = Tiler::new(Box::new(NavigationDesktop(Arc::default())));
        tiler.engine = engine;
        windows[0].frame = rect(600, 100, 500, 500);
        tiler.engine.record_drop(1, windows[0].frame, 750, 250);
        tiler.engine.begin_drop(&screens);
        for _ in 0..2 {
            let moves = tiler.engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
            tiler.settle_history(&screens);
        }
        assert_eq!(windows[1].frame, rect(0, 0, 500, 500));
        assert_eq!(tiler.engine.history.counts("A"), (1, 0));
        let name = tiler
            .engine
            .step_back("A", history::Way::Undo, &screens)
            .unwrap();
        assert_eq!(name, "Swap windows");
        let moves = tiler.engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(windows[0].frame, rect(0, 0, 500, 500));
        assert_eq!(windows[1].frame, rect(500, 0, 500, 500));
    }

    #[test]
    fn a_drop_that_swaps_or_inserts_is_one_step_named_for_what_it_did() {
        for (point, name) in [((750, 250), "Swap windows"), ((750, 20), "Insert window")] {
            let (mut engine, screens, mut windows, config) = pair();
            windows[0].frame = rect(600, 100, 500, 500);
            assert!(engine.track_drag(1, windows[0].frame));
            engine.pick_up(&screens);
            engine.record_drop(1, windows[0].frame, point.0, point.1);
            engine.begin_drop(&screens);
            for _ in 0..2 {
                let moves = engine.step(&screens, &windows, &config);
                settle(&mut windows, &moves);
            }
            assert_ne!(windows[0].frame, rect(0, 0, 500, 500), "{name}");
            assert_eq!(engine.history.names("A").undo_steps, [name]);
            assert_eq!(
                engine.step_many("A", history::Way::Undo, 1, &screens),
                Ok(format!("Undid {name}"))
            );
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
            assert_eq!(windows[0].frame, rect(0, 0, 500, 500), "{name}");
            assert_eq!(windows[1].frame, rect(500, 0, 500, 500), "{name}");
            assert_eq!(engine.history.names("A").redo_steps, [name]);
        }
    }

    #[test]
    fn a_drop_on_another_display_records_no_step() {
        for point in [(1250, 250), (1020, 250)] {
            let screens = [
                screen("A", "Built-in", rect(0, 0, 1000, 500), true),
                screen("B", "External", rect(1000, 0, 1000, 500), false),
            ];
            let mut windows = vec![
                window(1, "Editor", rect(0, 0, 100, 100)),
                window(2, "Mail", rect(500, 0, 100, 100)),
                window(3, "Chat", rect(1000, 0, 100, 100)),
                window(4, "Notes", rect(1500, 0, 100, 100)),
            ];
            let config = no_gaps();
            let mut engine = Engine::default();
            for _ in 0..2 {
                let moves = engine.step(&screens, &windows, &config);
                settle(&mut windows, &moves);
            }
            windows[0].frame = rect(point.0 - 50, 100, 500, 500);
            assert!(engine.track_drag(1, windows[0].frame));
            engine.pick_up(&screens);
            engine.record_drop(1, windows[0].frame, point.0, point.1);
            engine.begin_drop(&screens);
            for _ in 0..2 {
                let moves = engine.step(&screens, &windows, &config);
                settle(&mut windows, &moves);
            }
            assert!(engine.trees["B"].holds(1));
            assert_eq!(engine.history.counts("A"), (0, 0), "{point:?}");
            assert_eq!(engine.history.counts("B"), (0, 0), "{point:?}");
            assert!(!engine.history.dragging());
        }
    }

    #[test]
    fn a_drop_on_another_display_clears_what_either_workspace_could_redo() {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "External", rect(1000, 0, 1000, 500), false),
            screen("C", "Side", rect(2000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(500, 0, 100, 100)),
            window(3, "Chat", rect(1000, 0, 100, 100)),
            window(4, "Notes", rect(2000, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        for key in ["A", "B", "C"] {
            engine.history.record(
                key,
                "Move left".into(),
                engine.snapshot(key, &screens),
                history::Snapshot::default(),
                None,
                std::time::Instant::now(),
            );
            engine
                .step_many(key, history::Way::Undo, 1, &screens)
                .unwrap();
            assert_eq!(engine.history.counts(key), (0, 1));
        }
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        windows[0].frame = rect(1200, 100, 500, 500);
        assert!(engine.track_drag(1, windows[0].frame));
        engine.pick_up(&screens);
        engine.record_drop(1, windows[0].frame, 1250, 250);
        engine.begin_drop(&screens);
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert!(engine.trees["B"].holds(1));
        for (key, redo) in [("A", 0), ("B", 0), ("C", 1)] {
            assert_eq!(engine.history.counts(key), (0, redo), "{key}");
        }
    }

    #[test]
    fn a_drop_starts_its_step_from_where_the_window_was_picked_up() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        assert!(engine.track_drag(1, windows[0].frame));
        engine.pick_up(&screens);
        let picked_up = engine.trees["A"].clone();
        engine.trees.get_mut("A").unwrap().children.reverse();
        engine.record_drop(1, windows[0].frame, 750, 20);
        engine.begin_drop(&screens);
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert_eq!(engine.history.counts("A"), (1, 0));
        engine
            .step_many("A", history::Way::Undo, 1, &screens)
            .unwrap();
        assert_eq!(engine.trees["A"], picked_up);
    }

    #[test]
    fn a_cancelled_or_missed_drop_records_no_step() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        assert!(engine.track_drag(1, windows[0].frame));
        engine.pick_up(&screens);
        engine.begin_drop(&screens);
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert_eq!(engine.history.counts("A"), (0, 0));
        assert!(!engine.history.dragging());
    }

    #[test]
    fn a_hand_resize_is_one_step_named_resize_by_hand() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(0, 0, 700, 500);
        for _ in 0..2 {
            let moves = engine.step(&screens, &windows, &config);
            settle(&mut windows, &moves);
        }
        assert_eq!(windows[1].frame, rect(700, 0, 300, 500));
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.history.names("A").undo_steps,
            [history::RESIZE_BY_HAND]
        );

        assert_eq!(
            engine.step_many("A", history::Way::Undo, 1, &screens),
            Ok("Undid Resize by hand".into())
        );
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert_eq!(windows[0].frame, rect(0, 0, 500, 500));
        assert_eq!(windows[1].frame, rect(500, 0, 500, 500));
    }

    #[test]
    fn a_released_drag_waits_for_its_drop_however_many_checks_come_first() {
        let (mut engine, screens, mut windows, config) = pair();
        engine.button = true;
        windows[0].frame = rect(600, 100, 500, 500);
        assert!(engine.track_drag(1, windows[0].frame));
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.button = false;
        for check in 1..=3 {
            let moves = engine.step(&screens, &windows, &config);
            assert!(moves.is_empty(), "check {check}: {moves:?}");
        }
        engine.record_drop(1, windows[0].frame, 750, 250);
        let moves = engine.step(&screens, &windows, &config);
        assert_eq!(moves.len(), 2, "{moves:?}");
        assert_eq!(moves[0].frame, rect(500, 0, 500, 500));
    }

    #[test]
    fn a_released_drag_whose_drop_never_comes_goes_back_to_its_tile() {
        let (mut engine, screens, mut windows, config) = pair();
        engine.button = true;
        windows[0].frame = rect(600, 100, 500, 500);
        assert!(engine.track_drag(1, windows[0].frame));
        engine.step(&screens, &windows, &config);
        engine.button = false;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.let_go = engine.let_go.and_then(|at| at.checked_sub(DROP_WAIT));
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
    }

    fn settle_in_cells(scenario: &mut Scenario, id: WindowId) {
        let cells =
            |size: i32, cell: i32| (f64::from(size) / f64::from(cell)).round() as i32 * cell;
        for _ in 0..16 {
            let moves =
                scenario
                    .engine
                    .step(&scenario.screens, &scenario.windows, &scenario.config);
            settle(&mut scenario.windows, &moves);
            for window in &mut scenario.windows {
                if window.id == id && moves.iter().any(|m| m.id == id) {
                    window.frame.width = cells(window.frame.width, 7);
                    window.frame.height = cells(window.frame.height, 14);
                }
            }
        }
    }

    fn terminal_beside_a_browser() -> Scenario {
        let mut scenario = Scenario::new(
            vec![
                screen("A", "Built-in", rect(0, 0, 1511, 873), true),
                screen("B", "External", rect(1511, 0, 1511, 873), false),
            ],
            vec![
                window(1, "Browser", rect(10, 10, 300, 300)),
                window(2, "Terminal", rect(20, 10, 300, 300)),
            ],
            no_gaps(),
        );
        settle_in_cells(&mut scenario, 2);
        let tile = scenario.engine.windows[&2].target.unwrap();
        assert!(resized(scenario.windows[1].frame, tile));
        scenario
    }

    fn drop_terminal_at(scenario: &mut Scenario, x: i32, y: i32) {
        let carried = Rect {
            x: x - 100,
            y: y - 10,
            ..scenario.windows[1].frame
        };
        scenario.windows[1].frame = carried;
        assert!(scenario.engine.track_drag(2, carried));
        scenario.engine.record_drop(2, carried, x, y);
        settle_in_cells(scenario, 2);
    }

    #[test]
    fn a_window_that_resizes_in_steps_swaps_when_dropped_on_another() {
        let mut scenario = terminal_beside_a_browser();
        drop_terminal_at(&mut scenario, 370, 430);
        assert_eq!(scenario.engine.trees["A"].windows(), [2, 1]);
        assert_eq!(scenario.windows[1].frame.x, 0);

        drop_terminal_at(&mut scenario, 1130, 430);
        assert_eq!(scenario.engine.trees["A"].windows(), [1, 2]);
    }

    #[test]
    fn a_window_that_resizes_in_steps_joins_the_display_it_is_dropped_on() {
        let mut scenario = terminal_beside_a_browser();
        drop_terminal_at(&mut scenario, 2200, 430);
        assert_eq!(scenario.engine.trees["A"].windows(), [1]);
        assert_eq!(scenario.engine.trees["B"].windows(), [2]);
        assert_eq!(scenario.windows[0].frame, rect(0, 0, 1511, 873));
    }

    #[test]
    fn a_window_that_resizes_in_steps_goes_back_when_dropped_on_its_own_tile() {
        let mut scenario = terminal_beside_a_browser();
        let before = scenario.windows[1].frame;
        drop_terminal_at(&mut scenario, before.x + 200, before.y + 200);
        assert_eq!(scenario.windows[1].frame, before);
        assert_eq!(scenario.engine.trees["A"].windows(), [1, 2]);
    }

    #[test]
    fn a_window_that_resizes_in_steps_moves_its_neighbours_when_resized_by_hand() {
        let mut scenario = terminal_beside_a_browser();
        for by in [196, -98] {
            let neighbour = scenario.windows[0].frame.width;
            let frame = &mut scenario.windows[1].frame;
            frame.x -= by;
            frame.width += by;
            settle_in_cells(&mut scenario, 2);
            let narrower = neighbour - scenario.windows[0].frame.width;
            assert!((narrower - by).abs() <= 7, "{by}: {narrower}");
            assert_eq!(scenario.windows[1].frame.x, scenario.windows[0].frame.width);
        }
    }

    #[test]
    fn drags_do_nothing_where_the_backend_does_not_support_them() {
        struct Dragging(Rect, bool);
        impl Desktop for Dragging {
            fn support(&self) -> Support {
                Support {
                    drag: self.1,
                    ..Support::ALL
                }
            }
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(Vec::new())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(1)
            }
            fn pointer(&self) -> Option<(i32, i32)> {
                Some((750, 250))
            }
            fn live_frame(&self, _: WindowId) -> Result<Rect, String> {
                Ok(self.0)
            }
            fn apply(&mut self, _: &[Move]) {}
        }
        let dragged = rect(600, 100, 500, 500);
        for supported in [true, false] {
            let (engine, screens, _, _) = pair();
            let mut tiler = Tiler::new(Box::new(Dragging(dragged, supported)));
            tiler.engine = engine;
            tiler.active = true;
            assert_eq!(tiler.track_drag(None, Some(&screens)), supported);
            assert_eq!(tiler.engine.held_move.is_some(), supported);
            tiler.engine.held_move = Some(1);
            let modifiers = zones::Modifiers::default();
            let preview = tiler.drag_preview(&screens, modifiers);
            assert_eq!(preview.is_some(), supported);
            tiler.finish_drag(&screens, modifiers, false);
            assert_eq!(tiler.engine.dropped.is_some(), supported);
            assert!(tiler.engine.held_move.is_none());
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_window_put_back_on_its_tile_mid_drag_shows_no_zones() {
        struct Held(std::sync::Arc<std::sync::Mutex<Rect>>);
        impl Desktop for Held {
            fn support(&self) -> Support {
                Support::ALL
            }
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(Vec::new())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(1)
            }
            fn pointer(&self) -> Option<(i32, i32)> {
                Some((750, 250))
            }
            fn live_frame(&self, _: WindowId) -> Result<Rect, String> {
                Ok(*self.0.lock().unwrap())
            }
            fn apply(&mut self, _: &[Move]) {}
        }
        let (engine, screens, _, config) = pair();
        let tile = engine.drag_target(1).unwrap();
        let frame = std::sync::Arc::new(std::sync::Mutex::new(Rect {
            x: tile.x + 200,
            ..tile
        }));
        let mut tiler = Tiler::new(Box::new(Held(frame.clone())));
        tiler.engine = engine;
        tiler.engine.config = Some(config);
        tiler.active = true;
        let control = zones::Modifiers {
            control: true,
            ..zones::Modifiers::default()
        };
        assert!(tiler.track_drag(None, Some(&screens)));
        assert!(matches!(
            tiler.drag_preview(&screens, control),
            Some(crate::dropzone::DropPreview::Zones(..))
        ));
        *frame.lock().unwrap() = tile;
        assert_eq!(tiler.drag_preview(&screens, control), None);
        tiler.finish_drag(&screens, control, true);
        assert!(tiler.engine.dropped.is_none());
    }

    #[test]
    fn an_accordion_drag_uses_the_visible_tile_even_if_focus_changes() {
        struct Dragging(Rect);
        impl Desktop for Dragging {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(Vec::new())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(2)
            }
            fn pointer(&self) -> Option<(i32, i32)> {
                Some((500, 250))
            }
            fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
                assert!(matches!(candidates, [1, 2] | [3, 2]));
                Some(2)
            }
            fn window_number(&self, id: WindowId) -> Option<u32> {
                u32::try_from(id + 100).ok()
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                assert_eq!(id, 3);
                Ok(self.0)
            }
            fn apply(&mut self, _: &[Move]) {}
        }
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut config = no_gaps();
        config.layout = tree::Mode::Accordion;
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(0, 0, 100, 100)),
            window(3, "Browser", rect(0, 0, 100, 100)),
        ];
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[2].frame.x += 100;
        assert!(engine.track_drag(3, windows[2].frame));
        let expected = engine.windows[&2].target.unwrap();
        let mut tiler = Tiler::new(Box::new(Dragging(windows[2].frame)));
        tiler.engine = engine;
        assert_eq!(
            tiler.drop_zone_now(),
            Some((
                expected,
                dropzone::Zone::Swap,
                dropzone::OverlayOrder::Above(102)
            ))
        );
        tiler.record_drop(Some((500, 250)));
        assert!(tiler.engine.held_move.is_none());
        assert_eq!(
            tiler.engine.dropped.as_ref().unwrap().hit.unwrap().target,
            2
        );
        tiler.engine.step(&screens, &windows, &config);
        tiler.engine.step(&screens, &windows, &config);
        assert_eq!(tiler.engine.trees["A"].windows(), [1, 3, 2]);
        assert_eq!(tiler.engine.tree_focus.get("A"), Some(&3));
    }

    #[test]
    fn a_move_nobody_dragged_tiles_back_even_over_another_tile() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
        assert!(engine.dropped.is_none());
    }

    #[test]
    fn a_drop_on_an_edge_inserts_above_and_the_dropped_window_keeps_focus() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 0, 500, 500);
        engine.record_drop(1, windows[0].frame, 750, 20);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 1000, 250)
                },
                Move {
                    id: 2,
                    frame: rect(0, 250, 1000, 250)
                },
            ]
        );
        assert_eq!(engine.tree_focus.get("A"), Some(&1));
    }

    #[test]
    fn a_drop_on_a_floating_window_has_no_tile_hit_and_tiles_back() {
        let screens = [screen("A", "Built-in", rect(0, 0, 2000, 500), true)];
        let mut config = no_gaps();
        config.float.push(AppRule {
            app_name: Some("Mail".into()),
            ..AppRule::default()
        });
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(1200, 0, 300, 300)),
        ];
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(engine.tiles().len(), 1);
        windows[0].frame = rect(300, 0, 2000, 500);
        engine.record_drop(1, windows[0].frame, 1300, 100);
        assert!(
            engine
                .dropped
                .as_ref()
                .is_some_and(|drop| drop.hit.is_none())
        );
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 2000, 500)
            }]
        );
    }

    fn mixed_display_drag(occupied: bool) -> (Engine, [Screen; 2], Vec<Observed>, TilingConfig) {
        let screens = [
            screen("built-in", "Built-in", rect(0, 38, 2056, 1291), true),
            screen("external", "HISENSE", rect(-3200, 0, 3200, 1800), false),
        ];
        let config = serde_json::from_value(serde_json::json!({"inner": 12, "outer": 12})).unwrap();
        let mut windows = vec![window(1, "Fixture", rect(-3100, 100, 600, 432))];
        if occupied {
            windows.push(window(2, "Neighbour", rect(300, 150, 610, 420)));
        }
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        (engine, screens, windows, config)
    }

    #[test]
    fn an_empty_destination_follows_the_release_point_not_the_window_centre() {
        let (mut engine, screens, mut windows, config) = mixed_display_drag(false);
        engine.button = true;
        windows[0].frame = rect(-3037, 82, 3176, 1776);
        assert!(engine.track_drag(1, windows[0].frame));
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(-461, 82, 600, 432);
        engine.button = false;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.record_drop(1, windows[0].frame, 100, 200);
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(12, 50, 2032, 1267),
            }]
        );
    }

    #[test]
    fn a_title_bar_drag_can_swap_after_macos_resizes_the_window_at_release() {
        let (mut engine, screens, mut windows, config) = mixed_display_drag(true);
        engine.button = true;
        windows[0].frame = rect(-2029, 681, 3176, 1776);
        assert!(engine.track_drag(1, windows[0].frame));
        assert!(engine.step(&screens, &windows, &config).is_empty());
        windows[0].frame = rect(547, 681, 600, 432);
        engine.record_drop(1, windows[0].frame, 1028, 683);
        engine.button = false;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(12, 50, 2032, 1267)
                },
                Move {
                    id: 2,
                    frame: rect(-3188, 12, 3176, 1776)
                },
            ]
        );
    }

    #[test]
    fn a_window_dropped_on_a_tile_on_another_display_swaps_across() {
        let (mut engine, screens, mut windows, config) = three();
        windows[1].frame = rect(1300, 50, 500, 500);
        engine.record_drop(2, windows[1].frame, 1500, 250);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 2,
                    frame: rect(1000, 0, 1000, 500)
                },
                Move {
                    id: 3,
                    frame: rect(500, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn a_window_dropped_on_a_tile_s_edge_on_another_display_inserts_there() {
        let (mut engine, screens, mut windows, config) = three();
        windows[1].frame = rect(1300, 50, 500, 500);
        engine.record_drop(2, windows[1].frame, 1010, 250);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(0, 0, 1000, 500)
                },
                Move {
                    id: 2,
                    frame: rect(1000, 0, 500, 500)
                },
                Move {
                    id: 3,
                    frame: rect(1500, 0, 500, 500)
                },
            ]
        );
        assert_eq!(engine.tree_focus.get("B"), Some(&2));
        assert_eq!(engine.tiled(), 3);
    }

    fn three() -> (Engine, [Screen; 2], Vec<Observed>, TilingConfig) {
        let screens = [
            screen("A", "Built-in", rect(0, 0, 1000, 500), true),
            screen("B", "HISENSE", rect(1000, 0, 1000, 500), false),
        ];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Editor", rect(0, 0, 100, 100)),
            window(3, "Mail", rect(1100, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        (engine, screens, windows, config)
    }

    #[test]
    fn the_overlay_asks_about_a_moved_tiled_window_not_a_resized_one() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut windows = vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Mail", rect(0, 0, 100, 100)),
        ];
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        let moved = rect(300, 100, 500, 500);
        let hit = engine.drop_zone(1, moved, 750, 250).unwrap();
        assert_eq!((hit.target, hit.zone), (2, dropzone::Zone::Swap));
        let left = engine.drop_zone(1, moved, 510, 250).unwrap();
        assert_eq!(left.zone, dropzone::Zone::Insert(dropzone::Edge::Left));
        assert_eq!(left.rect, rect(500, 0, 250, 500));
        assert_eq!(engine.drop_zone(1, rect(0, 0, 700, 500), 600, 250), None);
        assert_eq!(engine.drop_zone(9, moved, 600, 250), None);
    }

    #[test]
    fn a_window_held_away_from_its_tile_is_left_alone_until_the_button_is_up() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        engine.button = true;
        engine.record_drop(1, windows[0].frame, 750, 250);
        for _ in 0..6 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
        assert!(engine.minimums.is_empty());
        engine.button = false;
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn a_drop_recorded_just_after_release_still_swaps() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(600, 100, 500, 500);
        engine.button = true;
        for _ in 0..4 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
        engine.button = false;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        engine.record_drop(1, windows[0].frame, 750, 250);
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![
                Move {
                    id: 1,
                    frame: rect(500, 0, 500, 500)
                },
                Move {
                    id: 2,
                    frame: rect(0, 0, 500, 500)
                },
            ]
        );
    }

    #[test]
    fn a_release_over_nothing_tiles_back_one_step_later() {
        let (mut engine, screens, mut windows, config) = pair();
        windows[0].frame = rect(200, 100, 500, 500);
        engine.button = true;
        for _ in 0..4 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
        engine.button = false;
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.step(&screens, &windows, &config),
            vec![Move {
                id: 1,
                frame: rect(0, 0, 500, 500)
            }]
        );
    }

    #[test]
    fn a_held_resize_waits_for_the_button_then_becomes_weights() {
        let (mut engine, screens, mut windows, config) = pair();
        let tiles = engine.tiles();
        windows[0].frame = rect(0, 0, 700, 500);
        engine.button = true;
        assert!(!engine.track_drag(1, windows[0].frame));
        for _ in 0..6 {
            assert!(engine.step(&screens, &windows, &config).is_empty());
        }
        assert_eq!(engine.tiles(), tiles);
        assert!(engine.minimums.is_empty());
        engine.record_drop(1, windows[0].frame, 700, 250);
        assert!(engine.dropped.is_none());
        engine.button = false;
        let moves = engine.step(&screens, &windows, &config);
        assert!(moves.contains(&Move {
            id: 2,
            frame: rect(700, 0, 300, 500)
        }));
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(
            engine.tiles(),
            vec![(1, rect(0, 0, 700, 500)), (2, rect(700, 0, 300, 500))]
        );
    }

    #[test]
    fn the_insert_preview_covers_the_half_of_the_window_you_drop_on() {
        use dropzone::{Edge, Zone};
        let screens = [screen("A", "Built-in", rect(0, 0, 2000, 1200), true)];
        let mut windows: Vec<Observed> = (1..=4)
            .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
            .collect();
        let config = no_gaps();
        let mut engine = Engine::default();
        let moves = engine.step(&screens, &windows, &config);
        settle(&mut windows, &moves);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        assert_eq!(windows[2].frame, rect(1000, 0, 500, 1200));

        windows[3].frame = rect(900, 1000, 500, 1200);
        let shown = |x, y| {
            let hit = engine.drop_zone(4, windows[3].frame, x, y).unwrap();
            (hit.target, hit.zone, hit.rect)
        };
        assert_eq!(
            shown(1250, 1100),
            (3, Zone::Insert(Edge::Bottom), rect(1000, 600, 500, 600))
        );
        assert_eq!(
            shown(1020, 600),
            (3, Zone::Insert(Edge::Left), rect(1000, 0, 250, 1200))
        );
        assert_eq!(shown(1250, 600), (3, Zone::Swap, windows[2].frame));
    }

    #[test]
    fn the_zone_waits_until_the_window_has_left_its_tile() {
        let (engine, _, _, _) = pair();
        assert_eq!(engine.drop_zone(1, rect(0, 0, 500, 500), 750, 250), None);
        assert!(
            engine
                .drop_zone(1, rect(30, 0, 500, 500), 750, 250)
                .is_some()
        );
    }

    struct Pointing {
        windows: Vec<Observed>,
        focused: Arc<Mutex<WindowId>>,
        pointer: Arc<Mutex<(i32, i32)>>,
        moved: Arc<Mutex<Vec<(i32, i32)>>>,
        moves: bool,
    }

    impl Desktop for Pointing {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.windows.clone())
        }
        fn apply(&mut self, moves: &[Move]) {
            settle(&mut self.windows, moves);
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(*self.focused.lock().unwrap())
        }
        fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
            self.windows
                .iter()
                .find(|window| window.id == id)
                .map(|window| window.frame)
                .ok_or_else(|| "The window closed.".into())
        }
        fn pointer(&self) -> Option<(i32, i32)> {
            Some(*self.pointer.lock().unwrap())
        }
        fn pointer_moves(&self) -> Result<(), String> {
            if self.moves {
                Ok(())
            } else {
                Err(pointer::STUCK.into())
            }
        }
        fn move_pointer(&self, at: (i32, i32)) -> Result<(), String> {
            *self.pointer.lock().unwrap() = at;
            self.moved.lock().unwrap().push(at);
            Ok(())
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            *self.focused.lock().unwrap() = id;
            Ok(())
        }
        fn focus_follows_pointer(&self) -> bool {
            true
        }
    }

    type Moved = Arc<Mutex<Vec<(i32, i32)>>>;

    fn pointing(moves: bool) -> (Tiler, Arc<Mutex<WindowId>>, Moved) {
        let focused = Arc::new(Mutex::new(1));
        let moved = Arc::new(Mutex::new(Vec::new()));
        let tiler = Tiler::new(Box::new(Pointing {
            windows: vec![
                window(1, "Editor", rect(0, 0, 100, 100)),
                window(2, "Browser", rect(100, 0, 100, 100)),
            ],
            focused: focused.clone(),
            pointer: Arc::new(Mutex::new((10, 10))),
            moved: moved.clone(),
            moves,
        }));
        (tiler, focused, moved)
    }

    fn tick_and_follow(tiler: &mut Tiler, mode: pointer::FollowsFocus) {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = no_gaps();
        tiler
            .run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let focus = tiler.tick_focus().flatten().map(pointer::Focus::Window);
        tiler.follow_pointer(mode, focus, &screens);
    }

    #[test]
    fn a_window_focused_by_a_key_brings_the_pointer_to_its_tile() {
        let (mut tiler, focused, moved) = pointing(true);
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        assert!(moved.lock().unwrap().is_empty());
        *focused.lock().unwrap() = 2;
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        assert_eq!(*moved.lock().unwrap(), [(750, 250)]);
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        assert_eq!(moved.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_key_returns_to_the_last_sampled_window_before_the_next_tick() {
        let (mut tiler, focused, moved) = pointing(true);
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let mut config = no_gaps();
        config.pointer.follows_focus = pointer::FollowsFocus::Window;
        *focused.lock().unwrap() = 2;
        tick_and_follow(&mut tiler, config.pointer.follows_focus);
        tick_and_follow(&mut tiler, config.pointer.follows_focus);
        *focused.lock().unwrap() = 1;
        tiler
            .action(
                actions::Action::Focus(actions::Direction::Right),
                &screens,
                &config,
            )
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);
        let focus = Some(pointer::Focus::Window(2));
        tiler.nimble_focused(focus.clone());
        tiler.follow_pointer(config.pointer.follows_focus, focus, &screens);
        assert_eq!(*moved.lock().unwrap(), [(750, 250)]);
    }

    #[test]
    fn a_bar_click_leaves_the_pointer_where_it_is() {
        let (mut tiler, focused, moved) = pointing(true);
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        tiler.pointer_caused();
        *focused.lock().unwrap() = 2;
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        assert!(moved.lock().unwrap().is_empty());
    }

    #[test]
    fn a_desktop_that_cannot_move_the_pointer_is_left_alone() {
        let (mut tiler, focused, moved) = pointing(false);
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        *focused.lock().unwrap() = 2;
        tick_and_follow(&mut tiler, pointer::FollowsFocus::Window);
        assert!(moved.lock().unwrap().is_empty());
    }

    #[test]
    fn the_window_the_pointer_crosses_into_takes_focus_after_the_wait() {
        let (mut tiler, focused, _) = pointing(true);
        let pointer = Arc::new(Mutex::new((10, 10)));
        tiler.desktop = Box::new(Pointing {
            windows: vec![
                window(1, "Editor", rect(0, 0, 100, 100)),
                window(2, "Browser", rect(100, 0, 100, 100)),
            ],
            focused: focused.clone(),
            pointer: pointer.clone(),
            moved: Arc::default(),
            moves: true,
        });
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = pointer::PointerConfig {
            focus_follows: true,
            ..pointer::PointerConfig::default()
        };
        let start = std::time::Instant::now();
        let hover = |tiler: &mut Tiler, after: u64| {
            tiler.hover(
                &config,
                pointer::Holds::default(),
                start + std::time::Duration::from_millis(after),
            )
        };
        let tile = |tiler: &mut Tiler| {
            tick_and_follow(tiler, pointer::FollowsFocus::Off);
            tiler.refresh_hover(&screens);
        };
        tile(&mut tiler);
        tile(&mut tiler);
        assert_eq!(
            tiler
                .observed
                .iter()
                .map(|window| window.frame)
                .collect::<Vec<_>>(),
            [rect(0, 0, 500, 500), rect(500, 0, 500, 500)]
        );
        let (first, second) = (rect(0, 0, 500, 500), rect(500, 0, 500, 500));
        assert_eq!(hover(&mut tiler, 0), None);
        *pointer.lock().unwrap() = second.centre();
        assert_eq!(hover(&mut tiler, 10), None);
        assert_eq!(hover(&mut tiler, 100), None);
        assert_eq!(hover(&mut tiler, 170), Some(2));
        assert_eq!(*focused.lock().unwrap(), 2);
        assert!(
            tiler
                .pointer
                .caused_by_pointer(start + std::time::Duration::from_millis(170))
        );
        tile(&mut tiler);

        *focused.lock().unwrap() = 1;
        tile(&mut tiler);
        *pointer.lock().unwrap() = (second.centre().0 + 5, second.centre().1);
        assert_eq!(hover(&mut tiler, 400), None);
        assert_eq!(hover(&mut tiler, 600), None);
        *pointer.lock().unwrap() = first.centre();
        assert_eq!(hover(&mut tiler, 700), None);
        *pointer.lock().unwrap() = second.centre();
        assert_eq!(hover(&mut tiler, 710), None);
        assert_eq!(hover(&mut tiler, 900), Some(2));
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Over {
        Nothing,
        Menu,
        Dialog,
    }

    struct Held {
        desktop: Pointing,
        holds: Arc<Mutex<Over>>,
    }

    impl Desktop for Held {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            self.desktop.windows()
        }
        fn apply(&mut self, moves: &[Move]) {
            self.desktop.apply(moves);
        }
        fn focused(&self) -> Result<WindowId, String> {
            self.desktop.focused()
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            self.desktop.focus(id)
        }
        fn pointer(&self) -> Option<(i32, i32)> {
            self.desktop.pointer()
        }
        fn pointer_holds(&self, _at: (i32, i32)) -> pointer::Holds {
            pointer::Holds {
                surface: *self.holds.lock().unwrap() == Over::Menu,
                ..pointer::Holds::default()
            }
        }
        fn covered(&self, _at: (i32, i32), _id: WindowId) -> bool {
            *self.holds.lock().unwrap() == Over::Dialog
        }
    }

    fn crossing_held_for(held: Over, until: u64) -> (Option<WindowId>, WindowId) {
        let (mut tiler, focused, _) = pointing(true);
        let pointer = Arc::new(Mutex::new((10, 10)));
        let holds = Arc::new(Mutex::new(Over::Nothing));
        tiler.desktop = Box::new(Held {
            desktop: Pointing {
                windows: vec![
                    window(1, "Editor", rect(0, 0, 100, 100)),
                    window(2, "Browser", rect(100, 0, 100, 100)),
                ],
                focused: focused.clone(),
                pointer: pointer.clone(),
                moved: Arc::default(),
                moves: true,
            },
            holds: holds.clone(),
        });
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = pointer::PointerConfig {
            focus_follows: true,
            ..pointer::PointerConfig::default()
        };
        for _ in 0..2 {
            tick_and_follow(&mut tiler, pointer::FollowsFocus::Off);
            tiler.refresh_hover(&screens);
        }
        let start = std::time::Instant::now();
        let mut hover = |after: u64| {
            tiler.hover(
                &config,
                pointer::Holds::default(),
                start + std::time::Duration::from_millis(after),
            )
        };
        assert_eq!(hover(0), None);
        *pointer.lock().unwrap() = rect(500, 0, 500, 500).centre();
        *holds.lock().unwrap() = held;
        let followed = (1..=40).map(|check| check * 25).find_map(|after| {
            if after >= until {
                *holds.lock().unwrap() = Over::Nothing;
            }
            hover(after)
        });
        let now = *focused.lock().unwrap();
        (followed, now)
    }

    #[test]
    fn a_pointer_at_rest_still_brings_focus_after_something_covers_it_for_a_moment() {
        assert_eq!(crossing_held_for(Over::Dialog, 50), (Some(2), 2));
        assert_eq!(
            crossing_held_for(Over::Dialog, 500),
            (None, 1),
            "a dialog that closes under the pointer leaves focus alone"
        );
    }

    #[test]
    fn a_crossing_made_over_a_menu_is_dropped_even_when_the_menu_closes_first() {
        assert_eq!(crossing_held_for(Over::Menu, 50), (None, 1));
    }

    #[test]
    fn a_window_its_rule_floats_floats_again_where_it_was_tiled() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config: TilingConfig = serde_json::from_value(
            serde_json::json!({"inner": 0, "outer": 0, "float": [{"appName": "Calculator"}]}),
        )
        .unwrap();
        let (mut tiler, focused, _) = pointing(false);
        tiler.desktop = Box::new(Pointing {
            windows: vec![
                window(1, "Editor", rect(0, 0, 500, 500)),
                window(2, "Calculator", rect(500, 0, 500, 500)),
            ],
            focused: focused.clone(),
            pointer: Arc::default(),
            moved: Arc::default(),
            moves: false,
        });
        *focused.lock().unwrap() = 2;
        let tick = |tiler: &mut Tiler| {
            for _ in 0..3 {
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
            tiler.engine.tiled()
        };
        assert_eq!(tick(&mut tiler), 1);
        tiler
            .action(actions::Action::Float, &screens, &config)
            .unwrap();
        assert_eq!(tick(&mut tiler), 2);
        tiler
            .action(actions::Action::Float, &screens, &config)
            .unwrap();
        assert_eq!(tick(&mut tiler), 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_rule_floats_a_fixed_size_window_without_resizing_or_tiling_it() {
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({
            "inner": 0,
            "outer": 0,
            "rules": [{"kind": "fixed-size", "manage": "float", "width": 60}]
        })))
        .unwrap();
        let (mut tiler, focused, _) = pointing(false);
        let editor = window(1, "Editor", rect(0, 0, 500, 500));
        tiler.desktop = Box::new(Pointing {
            windows: vec![editor.clone()],
            focused: focused.clone(),
            pointer: Arc::default(),
            moved: Arc::default(),
            moves: false,
        });
        for _ in 0..3 {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }
        let mut wizard = window(2, "Wizard", rect(10, 10, 300, 200));
        wizard.traits.fixed_size = true;
        assert!(config.floats_app(wizard.app()));
        tiler.desktop = Box::new(Pointing {
            windows: vec![editor, wizard],
            focused: focused.clone(),
            pointer: Arc::default(),
            moved: Arc::default(),
            moves: false,
        });
        *focused.lock().unwrap() = 2;
        for _ in 0..3 {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }
        assert_eq!(tiler.engine.floating_frames[&2], rect(350, 150, 300, 200));
        assert_eq!(tiler.engine.tiled(), 1);
        assert_eq!(
            tiler.action(actions::Action::Float, &screens, &config),
            Err("This window can't be resized, so it can't be tiled.".into())
        );
        assert_eq!(tiler.engine.tiled(), 1);
    }

    #[test]
    fn a_hidden_workspaces_windows_neither_cover_nor_take_focus() {
        let (mut tiler, focused, _) = pointing(true);
        let pointer = Arc::new(Mutex::new((10, 10)));
        tiler.desktop = Box::new(Pointing {
            windows: vec![
                window(1, "Editor", rect(0, 0, 100, 100)),
                window(2, "Browser", rect(100, 0, 100, 100)),
                window(3, "Mail", rect(300, 100, 400, 300)),
            ],
            focused: focused.clone(),
            pointer: pointer.clone(),
            moved: Arc::default(),
            moves: true,
        });
        tiler.set_desks(desks(
            &[(1, "Code"), (2, "Code"), (3, "Mail")],
            &[("Code", "A"), ("Mail", "A")],
            &[("A", "Code")],
        ));
        let screens = [screen("A", "Built-in", rect(0, 0, 1000, 500), true)];
        let config = pointer::PointerConfig {
            focus_follows: true,
            ..pointer::PointerConfig::default()
        };
        let start = std::time::Instant::now();
        let hover = |tiler: &mut Tiler, after: u64| {
            tiler.hover(
                &config,
                pointer::Holds::default(),
                start + std::time::Duration::from_millis(after),
            )
        };
        for _ in 0..2 {
            tick_and_follow(&mut tiler, pointer::FollowsFocus::Off);
            tiler.refresh_hover(&screens);
        }
        let frame = |id: WindowId| {
            tiler
                .observed
                .iter()
                .find(|window| window.id == id)
                .map(|window| window.frame)
                .unwrap()
        };
        let (first, second, hidden) = (frame(1), frame(2), frame(3));
        assert!(hidden.overlap(first) > 0 && hidden.overlap(second) > 0);
        *pointer.lock().unwrap() = first.centre();
        assert_eq!(hover(&mut tiler, 0), None);
        *pointer.lock().unwrap() = second.centre();
        assert_eq!(hover(&mut tiler, 10), None);
        assert_eq!(hover(&mut tiler, 170), Some(2));
        assert_eq!(*focused.lock().unwrap(), 2);
    }

    fn undone(tiler: &mut Tiler, screens: &[Screen], config: &TilingConfig) -> Option<String> {
        tiler
            .action(actions::Action::Undo(1), screens, config)
            .unwrap();
        settle_history(tiler, screens, config);
        tiler.take_layout_change().and_then(|change| change.step)
    }

    fn code_and_mail(members: &[(WindowId, &str)], shown: &str) -> DeskView {
        desks(members, &[("Code", "A"), ("Mail", "A")], &[("A", shown)])
    }

    #[test]
    fn undo_leaves_a_window_tiled_that_was_floating_when_it_was_sent_elsewhere() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = workspace_navigation(&config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        state.lock().unwrap().focused = 2;
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();

        let sent = [(1, "Mail"), (2, "Code"), (3, "Code")];
        state.lock().unwrap().focused = 1;
        tiler.set_desks(code_and_mail(&sent, "Mail"));
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(tiler.engine.trees["Mail"].holds(1));

        state.lock().unwrap().focused = 2;
        tiler.set_desks(code_and_mail(&sent, "Code"));
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(
            undone(&mut tiler, &screens, &config).as_deref(),
            Some("Undid Move right")
        );
        assert_eq!(tiler.engine.trees["Code"].windows(), [2, 3]);
        tiler.set_desks(code_and_mail(&sent, "Mail"));
        settle_history(&mut tiler, &screens, &config);
        assert!(tiler.engine.trees["Mail"].holds(1));
    }

    #[test]
    fn undo_leaves_a_window_tiled_by_hand_that_arrived_after_the_step() {
        use actions::{Action, Direction};
        let config = TilingConfig {
            float: vec![AppRule {
                app_name: Some("Notes".into()),
                ..AppRule::default()
            }],
            ..no_gaps()
        };
        let (state, mut tiler, screens) = workspace_navigation(&config);
        {
            let mut state = state.lock().unwrap();
            state
                .windows
                .push(window(4, "Notes", rect(40, 10, 300, 300)));
            state.focused = 4;
        }
        let members = [(1, "Code"), (2, "Code"), (3, "Code"), (4, "Mail")];
        tiler.set_desks(code_and_mail(&members, "Mail"));
        settle_history(&mut tiler, &screens, &config);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(tiler.engine.trees["Mail"].holds(4));

        state.lock().unwrap().focused = 1;
        tiler.set_desks(code_and_mail(&members, "Code"));
        settle_history(&mut tiler, &screens, &config);
        tiler
            .action(Action::Move(Direction::Right), &screens, &config)
            .unwrap();
        settle_history(&mut tiler, &screens, &config);
        tiler.set_desks(code_and_mail(
            &[(1, "Code"), (2, "Code"), (3, "Code"), (4, "Code")],
            "Code",
        ));
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["Code"].windows(), [2, 1, 3, 4]);

        assert_eq!(
            undone(&mut tiler, &screens, &config).as_deref(),
            Some("Undid Move right")
        );
        assert_eq!(tiler.engine.trees["Code"].windows(), [1, 2, 3, 4]);
    }

    #[test]
    fn undo_keeps_a_default_layout_chosen_since_the_step() {
        use actions::{Action, Direction};
        for layout in [
            tree::Mode::Scrolling,
            tree::Mode::Accordion,
            tree::Mode::Split,
            tree::Mode::MainAndStack,
        ] {
            let before = no_gaps();
            let (_state, mut tiler, screens) = workspace_navigation(&before);
            tiler
                .action(Action::Move(Direction::Right), &screens, &before)
                .unwrap();
            settle_history(&mut tiler, &screens, &before);
            let after = TilingConfig {
                layout,
                ..no_gaps()
            };
            settle_history(&mut tiler, &screens, &after);

            tiler.action(Action::Undo(1), &screens, &after).unwrap();
            let change = tiler.take_layout_change().unwrap();
            assert_eq!(change.step.as_deref(), Some("Undid Move right"));
            assert_eq!(change.layout, layout);
            settle_history(&mut tiler, &screens, &after);
            assert_eq!(tiler.engine.current_mode(&screens, &after, "Code"), layout);
            assert_eq!(tiler.engine.trees["Code"].windows().len(), 3);
        }
    }

    #[test]
    fn undoing_a_switch_to_float_brings_back_the_layout_a_key_had_chosen() {
        use actions::Action;
        let accordion = TilingConfig {
            layout: tree::Mode::Accordion,
            ..no_gaps()
        };
        for config in [no_gaps(), accordion] {
            for next in [tree::Mode::Float, tree::Mode::Scrolling] {
                let (state, mut tiler, screens) = workspace_navigation(&config);
                tiler.action(Action::Layout, &screens, &config).unwrap();
                settle_history(&mut tiler, &screens, &config);
                let switched = tiler.engine.trees["Code"].clone();
                let arranged = all_frames(&state);
                assert_ne!(switched.mode, config.layout);

                tiler
                    .choose_workspace_mode(&screens, &config, "Code", next)
                    .unwrap();
                settle_history(&mut tiler, &screens, &config);
                undone(&mut tiler, &screens, &config);
                assert_eq!(tiler.engine.trees["Code"].mode, switched.mode, "{next:?}");
                assert_eq!(all_frames(&state), arranged, "{next:?}");
            }
        }
    }

    #[test]
    fn a_window_tiled_by_undo_comes_back_from_the_dock_to_where_it_was_minimised() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        state.lock().unwrap().focused = 3;
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        undone(&mut tiler, &screens, &config);
        for _ in 0..2 {
            tiler
                .action(Action::Move(Direction::Left), &screens, &config)
                .unwrap();
            settle_history(&mut tiler, &screens, &config);
        }
        assert_eq!(tiler.engine.trees["A"].windows(), [3, 1, 2]);

        let minimised = {
            let mut state = state.lock().unwrap();
            state.minimised = Some(3);
            state.focused = 1;
            state.windows.remove(2)
        };
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["A"].windows(), [1, 2]);
        state.lock().unwrap().windows.push(minimised);
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["A"].windows(), [3, 1, 2]);
    }

    #[test]
    fn a_window_floated_again_by_redo_tiles_back_into_its_place() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let arranged = all_frames(&state);
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        undone(&mut tiler, &screens, &config);
        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.holds(1));
        tiler.action(Action::Float, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(all_frames(&state), arranged);
    }

    #[test]
    fn split_keeps_a_side_by_side_pair_when_one_of_them_floats_or_is_minimised() {
        use actions::Action;
        let config = TilingConfig {
            layout: tree::Mode::Split,
            ..no_gaps()
        };
        for minimise in [false, true] {
            for id in [2, 3] {
                let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 900));
                state.lock().unwrap().focused = id;
                tiler
                    .action(Action::RotateSplit, &screens, &config)
                    .unwrap();
                settle_history(&mut tiler, &screens, &config);
                let paired = all_frames(&state);
                assert_eq!(
                    paired.iter().map(|(_, f)| f.width).collect::<Vec<_>>(),
                    [800, 400, 400]
                );
                if minimise {
                    let away = {
                        let mut state = state.lock().unwrap();
                        state.minimised = Some(id);
                        state.focused = 1;
                        state.windows.remove(id as usize - 1)
                    };
                    settle_history(&mut tiler, &screens, &config);
                    let mut state = state.lock().unwrap();
                    state.windows.insert(id as usize - 1, away);
                } else {
                    for _ in 0..2 {
                        tiler.action(Action::Float, &screens, &config).unwrap();
                        settle_history(&mut tiler, &screens, &config);
                    }
                }
                settle_history(&mut tiler, &screens, &config);
                assert_eq!(all_frames(&state), paired, "{id}, minimised {minimise}");
            }
        }
    }

    #[test]
    fn flatten_puts_a_rotated_row_back_in_one_row() {
        use actions::Action;
        let config = no_gaps();
        let (state, mut tiler, screens) = navigation(&config);
        let row = all_frames(&state);
        for action in [Action::RotateSplit, Action::Flatten] {
            tiler.action(action, &screens, &config).unwrap();
            settle_history(&mut tiler, &screens, &config);
        }
        assert_eq!(all_frames(&state), row);
    }

    #[test]
    fn keys_that_cannot_change_the_main_area_say_so_and_leave_it_alone() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1000));
        let arranged = all_frames(&state);
        for (action, message) in [
            (Action::RotateSplit, actions::ROTATES_GROUPS),
            (Action::Layout, actions::SWITCHES_STACK),
        ] {
            assert_eq!(
                tiler.action(action, &screens, &config),
                Err(message.into()),
                "{action:?}"
            );
            settle_history(&mut tiler, &screens, &config);
            assert_eq!(all_frames(&state), arranged, "{action:?}");
        }
        assert_eq!(tiler.engine.history.counts("A"), (0, 0));

        state.lock().unwrap().focused = 2;
        tiler.action(Action::Layout, &screens, &config).unwrap();
        assert!(tiler.engine.trees["A"].has_accordion());

        state.lock().unwrap().stale = [2].into();
        assert_eq!(
            tiler.action(Action::Layout, &screens, &config),
            Err(actions::SWITCHES_STACK.into())
        );
    }

    fn main_side(side: &str) -> TilingConfig {
        serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "layout": "main-and-stack",
            "mainAndStack": {"side": side},
        }))
        .unwrap()
    }

    fn drop_at(scenario: &mut Scenario, id: WindowId, point: (i32, i32)) -> dropzone::Hit {
        let window = scenario.windows.iter_mut().find(|w| w.id == id).unwrap();
        window.frame.x = point.0 - window.frame.width / 2;
        window.frame.y = point.1 - 10;
        let frame = window.frame;
        assert!(scenario.engine.track_drag(id, frame));
        let hit = scenario
            .engine
            .drop_zone(id, frame, point.0, point.1)
            .unwrap();
        scenario.engine.record_drop(id, frame, point.0, point.1);
        for _ in 0..3 {
            scenario.step();
        }
        hit
    }

    #[test]
    fn a_window_swapped_in_from_another_display_takes_the_main_area_on_every_side() {
        for side in ["left", "top", "right", "bottom", "centre"] {
            let mut scenario = Scenario::new(
                vec![
                    screen("A", "Built-in", rect(0, 0, 1000, 1000), true),
                    screen("B", "External", rect(1000, 0, 1600, 1000), false),
                ],
                [(1, 10), (2, 1010), (3, 1020), (4, 1030)]
                    .map(|(id, x)| window(id, "Editor", rect(x, 10, 300, 300)))
                    .into(),
                main_side(side),
            );
            scenario.step();
            let arranged = scenario.step().1;
            drop_at(&mut scenario, 1, arranged[&2].centre());
            let frames = scenario.step().1;
            assert_eq!(frames[&1], arranged[&2], "{side}");
            assert_eq!(frames[&2], arranged[&1], "{side}");
            assert_eq!(frames[&3], arranged[&3], "{side}");
            assert_eq!(frames[&4], arranged[&4], "{side}");
        }
    }

    #[test]
    fn a_window_dropped_anywhere_on_the_main_window_goes_where_the_highlight_shows() {
        for (x, y) in [(20, 500), (480, 20), (940, 500), (480, 980), (480, 500)] {
            let mut scenario = Scenario::new(
                vec![screen("A", "Built-in", rect(0, 0, 1600, 1000), true)],
                (1..=3)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .collect(),
                main_and_stack(60),
            );
            scenario.step();
            let arranged = scenario.step().1;
            let hit = drop_at(&mut scenario, 3, (x, y));
            let (moves, frames) = scenario.step();
            assert!(moves.is_empty());
            assert_eq!(hit.rect, frames[&3], "{x},{y}");
            assert_eq!(frames[&3], arranged[&1]);
            assert_eq!(frames[&1], arranged[&3]);
        }
    }

    #[test]
    fn the_main_window_dropped_anywhere_on_a_stack_window_goes_where_the_highlight_shows() {
        for (display, target, count) in [
            (rect(0, 0, 1600, 1000), 2, 2),
            (rect(0, 0, 1600, 1000), 3, 3),
            (rect(0, 0, 1000, 1600), 2, 3),
            (rect(0, 0, 2400, 1000), 3, 3),
        ] {
            for (x, y) in [(2, 50), (98, 50), (50, 2), (50, 98), (50, 50)] {
                let mut scenario = Scenario::new(
                    vec![screen("A", "Built-in", display, true)],
                    (1..=count)
                        .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                        .collect(),
                    main_and_stack(60),
                );
                scenario.step();
                let arranged = scenario.step().1;
                let tile = arranged[&target];
                let point = (
                    tile.x + tile.width * x / 100,
                    tile.y + tile.height * y / 100,
                );
                let hit = drop_at(&mut scenario, 1, point);
                let (moves, frames) = scenario.step();
                assert!(moves.is_empty());
                assert_eq!(hit.rect, frames[&1], "{display:?} {target} at {x}%,{y}%");
                assert_eq!(frames[&1], arranged[&target]);
                assert_eq!(frames[&target], arranged[&1]);
            }
        }
    }

    #[test]
    fn a_crowded_stack_shows_tiles_again_once_enough_windows_close() {
        let laptop = || vec![screen("A", "Built-in", rect(0, 0, 1440, 860), true)];
        let open = |ids: std::ops::RangeInclusive<u64>| {
            ids.map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                .collect::<Vec<_>>()
        };
        let mut fresh = Scenario::new(laptop(), open(1..=3), main_and_stack(60));
        fresh.step();
        let expected = fresh.step().1;

        let mut scenario = Scenario::new(laptop(), open(1..=4), main_and_stack(60));
        scenario.step();
        scenario.step();
        assert!(scenario.engine.trees["A"].has_accordion());
        scenario.windows.pop();
        scenario.step();
        assert_eq!(scenario.step().1, expected);
    }

    #[test]
    fn a_stack_switched_by_hand_keeps_its_style_when_a_window_closes() {
        use actions::Action;
        let config = main_and_stack(60);
        let (state, mut tiler, screens) = navigation_on(&config, rect(0, 0, 1600, 1400));
        state
            .lock()
            .unwrap()
            .windows
            .push(window(4, "Editor", rect(40, 10, 300, 300)));
        settle_history(&mut tiler, &screens, &config);
        assert!(!tiler.engine.trees["A"].has_accordion());
        state.lock().unwrap().focused = 2;
        tiler.action(Action::Layout, &screens, &config).unwrap();
        settle_history(&mut tiler, &screens, &config);
        state.lock().unwrap().windows.pop();
        settle_history(&mut tiler, &screens, &config);
        assert_eq!(tiler.engine.trees["A"].windows().len(), 3);
        assert!(tiler.engine.trees["A"].has_accordion());
    }

    #[test]
    fn auto_picks_the_main_side_from_the_display_not_the_space_left_on_it() {
        let config = main_and_stack(60);
        for (display, area, main) in [
            (
                rect(0, 0, 1920, 1080),
                rect(0, 61, 1920, 939),
                rect(0, 61, 1152, 939),
            ),
            (
                rect(0, 0, 2000, 1000),
                rect(100, 0, 1900, 1000),
                rect(480, 0, 1140, 1000),
            ),
            (
                rect(0, 0, 1000, 1040),
                rect(0, 80, 1000, 960),
                rect(0, 80, 1000, 576),
            ),
        ] {
            let mut scenario = Scenario::new(
                vec![Screen {
                    bounds: Some(display),
                    ..screen("A", "Built-in", area, true)
                }],
                (1..=3)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 100, 300, 300)))
                    .collect(),
                config.clone(),
            );
            scenario.step();
            assert_eq!(scenario.step().1[&1], main, "{display:?}");
        }
    }

    #[test]
    fn undo_and_redo_act_on_the_empty_display_the_keys_stepped_onto() {
        use actions::{Action, Direction};
        let config = no_gaps();
        let screens = [
            screen("A", "Primary", rect(0, 0, 900, 500), true),
            screen("B", "Second", rect(900, 0, 900, 500), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            vec![
                window(1, "Editor", rect(10, 10, 300, 300)),
                window(2, "Editor", rect(20, 10, 300, 300)),
            ],
            Some(desks(
                &[(1, "Code"), (2, "Code")],
                &[("Code", "A"), ("Mail", "B")],
                &[("A", "Code"), ("B", "Mail")],
            )),
            &config,
        );
        state.lock().unwrap().focused = 2;
        tiler
            .action(Action::Move(Direction::Left), &screens, &config)
            .unwrap();
        settle_ticks(&mut tiler, &screens, &config);
        let moved = frames_of(&state);
        for _ in 0..2 {
            tiler
                .action(Action::Focus(Direction::Right), &screens, &config)
                .unwrap();
        }
        assert_eq!(tiler.key_display(), Some("B"));
        tiler
            .choose_workspace_mode(&screens, &config, "Code", tree::Mode::MainAndStack)
            .unwrap();
        let requests = state.lock().unwrap().focus_requests.len();

        assert_eq!(
            undone(&mut tiler, &screens, &config).as_deref(),
            Some("Undid Main and stack")
        );
        assert_eq!(
            tiler.engine.current_mode(&screens, &config, "Mail"),
            tree::Mode::Tiles
        );
        assert_eq!(frames_of(&state), moved);
        assert_eq!(state.lock().unwrap().focus_requests.len(), requests);
        assert_eq!(tiler.key_display(), Some("B"));

        tiler.action(Action::Redo(1), &screens, &config).unwrap();
        assert_eq!(
            tiler.engine.current_mode(&screens, &config, "Mail"),
            tree::Mode::MainAndStack
        );
        assert_eq!(frames_of(&state), moved);
    }

    type Placements = Vec<(WindowId, Rect)>;

    fn window_moved_across(
        config: &TilingConfig,
        with_workspaces: bool,
    ) -> (
        Arc<Mutex<Navigation>>,
        Tiler,
        [Screen; 2],
        Placements,
        Placements,
    ) {
        use actions::{Action, Direction};
        let screens = [
            screen("A", "Primary", rect(0, 0, 1200, 500), true),
            screen("B", "Second", rect(1200, 0, 1200, 500), false),
        ];
        let (state, mut tiler) = spread(
            &screens,
            [(1, 10), (2, 20), (3, 30), (4, 1210), (5, 1220)]
                .map(|(id, x)| window(id, "Editor", rect(x, 10, 300, 300)))
                .into(),
            with_workspaces.then(|| {
                desks(
                    &[
                        (1, "Code"),
                        (2, "Code"),
                        (3, "Code"),
                        (4, "Mail"),
                        (5, "Mail"),
                    ],
                    &[("Code", "A"), ("Mail", "B"), ("Chat", "A")],
                    &[("A", "Code"), ("B", "Mail")],
                )
            }),
            config,
        );
        state.lock().unwrap().focused = 3;
        settle_ticks(&mut tiler, &screens, config);
        let before = frames_of(&state);
        tiler
            .action(Action::Move(Direction::Right), &screens, config)
            .unwrap();
        settle_ticks(&mut tiler, &screens, config);
        let after = frames_of(&state);
        assert!(after[2].1.x >= 1200);
        (state, tiler, screens, before, after)
    }

    #[test]
    fn undo_moves_a_window_back_to_the_display_a_move_took_it_from() {
        use actions::Action;
        for layout in ["tiles", "accordion", "split", "main-and-stack", "zones"] {
            let config: TilingConfig = serde_json::from_value(serde_json::json!({
                "inner": 0, "outer": 0, "layout": layout, "zoneLayout": "thirds",
            }))
            .unwrap();
            for with_workspaces in [true, false] {
                let (state, mut tiler, screens, before, after) =
                    window_moved_across(&config, with_workspaces);
                for _ in 0..2 {
                    assert_eq!(
                        undone(&mut tiler, &screens, &config).as_deref(),
                        Some("Undid Move right"),
                        "{layout}"
                    );
                    settle_ticks(&mut tiler, &screens, &config);
                    assert_eq!(frames_of(&state), before, "{layout} {with_workspaces}");
                    assert_eq!(state.lock().unwrap().focused, 3);
                    if with_workspaces {
                        assert_eq!(tiler.take_reassigned()[&3], "Code");
                    }

                    tiler.action(Action::Redo(1), &screens, &config).unwrap();
                    settle_ticks(&mut tiler, &screens, &config);
                    assert_eq!(frames_of(&state), after, "{layout} {with_workspaces}");
                }
            }
        }
    }

    #[test]
    fn undo_moves_a_window_back_from_a_float_display() {
        use actions::Action;
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "inner": 0, "outer": 0, "displays": [{"id": "B", "layout": "float"}]
        }))
        .unwrap();
        for with_workspaces in [true, false] {
            let (state, mut tiler, screens, before, _) =
                window_moved_across(&config, with_workspaces);
            undone(&mut tiler, &screens, &config);
            settle_ticks(&mut tiler, &screens, &config);
            assert_eq!(frames_of(&state), before);
            tiler.action(Action::Redo(1), &screens, &config).unwrap();
            settle_ticks(&mut tiler, &screens, &config);
            assert!(frame_of(&state, 3).x >= 1200);
            assert!(!tiler.holds(3));
        }
    }

    #[test]
    fn a_move_across_displays_waits_for_a_hidden_workspace_and_is_dropped_with_a_removed_one() {
        use actions::Action;
        let config = no_gaps();
        let members = [
            (1, "Code"),
            (2, "Code"),
            (3, "Mail"),
            (4, "Mail"),
            (5, "Mail"),
        ];
        let (state, mut tiler, screens, _, after) = window_moved_across(&config, true);
        tiler.set_desks(desks(
            &members,
            &[("Code", "A"), ("Mail", "B"), ("Chat", "A")],
            &[("A", "Chat"), ("B", "Mail")],
        ));
        settle_ticks(&mut tiler, &screens, &config);
        assert_eq!(
            tiler.action(Action::Undo(1), &screens, &config),
            Err("Show Code first: the window goes back there.".into())
        );
        assert_eq!(tiler.step_names("Mail").undo_steps, ["Move right"]);
        assert_eq!(frame_of(&state, 3), after[2].1);

        tiler.rename_desk("Code", "Work");
        let work = [
            (1, "Work"),
            (2, "Work"),
            (3, "Mail"),
            (4, "Mail"),
            (5, "Mail"),
        ];
        tiler.set_desks(desks(
            &work,
            &[("Work", "A"), ("Mail", "B")],
            &[("A", "Work"), ("B", "Mail")],
        ));
        settle_ticks(&mut tiler, &screens, &config);
        undone(&mut tiler, &screens, &config);
        assert!(tiler.engine.trees["Work"].holds(3));

        let (_state, mut tiler, screens, _, _) = window_moved_across(&config, true);
        tiler.set_desks(desks(
            &[
                (1, "Mail"),
                (2, "Mail"),
                (3, "Mail"),
                (4, "Mail"),
                (5, "Mail"),
            ],
            &[("Mail", "B")],
            &[("B", "Mail")],
        ));
        settle_ticks(&mut tiler, &screens, &config);
        assert_eq!(
            tiler.action(Action::Undo(1), &screens, &config),
            Err(history::NOTHING_TO_UNDO.into())
        );
    }
}
