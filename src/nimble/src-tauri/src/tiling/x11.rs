//! Rules for X11 windows that do not need a display connection, so they are
//! tested on every system.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use super::{
    AppId,
    tree::{Rect, WindowId},
    zones::Modifiers,
};

/// `_NET_WM_DESKTOP` for a window shown on every virtual desktop.
pub(crate) const ALL_DESKTOPS: u32 = u32::MAX;

/// What the window manager reports about a client window when Nimble decides
/// whether to manage it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// `_NET_WM_WINDOW_TYPE` is missing or says normal.
    pub normal_type: bool,
    /// `_NET_WM_WINDOW_TYPE` says dialog.
    pub dialog_type: bool,
    /// `WM_TRANSIENT_FOR` names another window: a dialog.
    pub transient: bool,
    pub skip_taskbar: bool,
    pub fullscreen: bool,
    /// `_NET_WM_STATE_HIDDEN`: minimised.
    pub hidden: bool,
    /// `_NET_WM_DESKTOP`, if set.
    pub desktop: Option<u32>,
    pub own_process: bool,
    pub fixed_size: bool,
    pub maximised: bool,
}

const BORDER: i32 = 12;

pub(crate) fn dragged_border(before: Rect, after: Rect, (x, y): (i32, i32)) -> bool {
    let along = |was: (i32, i32), now: (i32, i32), at: i32| match (was.0 != now.0, was.1 != now.1) {
        (false, false) => Some(None),
        (true, true) => None,
        (start, _) => Some(Some(
            (at - if start { now.0 } else { now.1 }).abs() <= BORDER,
        )),
    };
    let across = |frame: Rect| (frame.x, frame.x + frame.width);
    let down = |frame: Rect| (frame.y, frame.y + frame.height);
    match (
        along(across(before), across(after), x),
        along(down(before), down(after), y),
    ) {
        (Some(None), Some(None)) => false,
        (Some(across), Some(down)) => across.unwrap_or(true) && down.unwrap_or(true),
        _ => false,
    }
}

impl Candidate {
    fn normal_shape(&self) -> bool {
        self.normal_type && !self.transient && !self.skip_taskbar && !self.own_process
    }

    /// A dialog: a window that says it is one, or a normal one that names
    /// its owner. Nimble leaves it alone unless a float rule matches it.
    pub(crate) fn dialog(&self) -> bool {
        (self.dialog_type || (self.normal_type && self.transient))
            && !self.skip_taskbar
            && !self.own_process
            && self.desktop != Some(ALL_DESKTOPS)
    }

    /// A window recovery can still find, including a dialog Nimble hid.
    pub(crate) fn recoverable_or_dialog(&self) -> bool {
        self.recoverable() || self.dialog()
    }

    /// Lists a dialog a float rule brought in the way [`listed`](Self::listed)
    /// lists a normal window.
    pub(crate) fn listed_dialog(&self, current: Option<u32>, hidden_by_nimble: bool) -> bool {
        self.dialog() && self.on_desktop(current) && (!self.hidden || hidden_by_nimble)
    }

    /// Whether the window sits on the current virtual desktop. Windows shown
    /// on every desktop are left alone, since hiding them would hide them
    /// everywhere.
    pub(crate) fn on_desktop(&self, current: Option<u32>) -> bool {
        match (current, self.desktop) {
            (None, _) | (_, None) => true,
            (Some(current), Some(desktop)) => desktop == current,
        }
    }

    /// A window recovery can still find: a normal window on any virtual
    /// desktop, minimised or not.
    pub(crate) fn recoverable(&self) -> bool {
        self.normal_shape() && self.desktop != Some(ALL_DESKTOPS)
    }

    /// Lists normal windows on the current desktop that are not minimised,
    /// and windows Nimble hid while they stay minimised. Windows you
    /// minimised yourself are skipped. A fullscreen window stays listed, so
    /// it keeps its tile and the others stay still behind it.
    pub(crate) fn listed(&self, current: Option<u32>, hidden_by_nimble: bool) -> bool {
        self.recoverable() && self.on_desktop(current) && (!self.hidden || hidden_by_nimble)
    }
}

/// How long a window Nimble asked to minimise counts as hidden by Nimble
/// before the window manager reports it minimised.
pub(crate) const MINIMISE_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether a window Nimble hid still counts as hidden by Nimble: it is
/// minimised, or the window manager has not handled the request yet.
pub(crate) fn still_hidden(minimised: bool, requested_ago: Option<std::time::Duration>) -> bool {
    minimised || requested_ago.is_some_and(|ago| ago < MINIMISE_GRACE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unlisted {
    Withdrawn,
    Unclaimed,
}

pub(crate) fn unlisted(wm_state: Option<u32>, mapped: bool) -> Unlisted {
    const ICONIC: u32 = 3;
    if mapped || wm_state == Some(ICONIC) {
        Unlisted::Unclaimed
    } else {
        Unlisted::Withdrawn
    }
}

/// How long windows must stop moving or resizing before the manager looks
/// again, the way a drag's end is reported on Windows.
pub(crate) const QUIET: std::time::Duration = std::time::Duration::from_millis(120);

/// Coalesces bursts of move and resize events into one wake once they stop.
#[derive(Debug, Default)]
pub(crate) struct Quiet {
    last: Option<std::time::Instant>,
}

impl Quiet {
    pub(crate) fn note(&mut self, now: std::time::Instant) {
        self.last = Some(now);
    }

    /// How long to wait for the burst to end, or `None` with nothing pending.
    pub(crate) fn wait(&self, now: std::time::Instant) -> Option<std::time::Duration> {
        self.last
            .map(|last| (last + QUIET).saturating_duration_since(now))
    }

    /// Whether the burst has ended; it then counts as handled.
    pub(crate) fn due(&mut self, now: std::time::Instant) -> bool {
        let due = self.last.is_some_and(|last| now >= last + QUIET);
        if due {
            self.last = None;
        }
        due
    }
}

/// The keys in a pointer reading's state. Caps Lock and Num Lock also have
/// bits there and are ignored.
pub(crate) fn modifiers(state: u16) -> Modifiers {
    Modifiers {
        shift: state & 1 != 0,
        control: state & (1 << 2) != 0,
        alt: state & (1 << 3) != 0,
        command: state & (1 << 6) != 0,
    }
}

/// Whether a pointer reading's state has a button down that can drag a
/// window: left, middle or right, as window managers also move and resize
/// windows with a key held and any of them.
pub(crate) fn button_down(state: u16) -> bool {
    state & (0b111 << 8) != 0
}

/// The frame to report for a window that only takes sizes in steps, such as
/// a terminal. Up to one step short of the size Nimble asked for counts as
/// that size, so the window reads as on its tile and can be dragged.
pub(crate) fn rounded_up(frame: Rect, asked: Option<(i32, i32)>, steps: (i32, i32)) -> Rect {
    let Some((width, height)) = asked else {
        return frame;
    };
    let round = |size: i32, asked: i32, step: i32| {
        if (0..step).contains(&(asked - size)) {
            asked
        } else {
            size
        }
    };
    Rect {
        width: round(frame.width, width, steps.0),
        height: round(frame.height, height, steps.1),
        ..frame
    }
}

/// The resize steps in a `WM_NORMAL_HINTS` value, or one pixel each way.
pub(crate) fn resize_steps(hints: &[u32]) -> (i32, i32) {
    const RESIZE_STEPS: u32 = 1 << 6;
    let step = |index: usize| {
        hints
            .first()
            .filter(|flags| **flags & RESIZE_STEPS != 0)
            .and_then(|_| hints.get(index))
            .map_or(1, |step| (*step).clamp(1, 256) as i32)
    };
    (step(9), step(10))
}

#[cfg(target_os = "linux")]
pub(crate) struct SizeLimits {
    pub smallest: Option<(i32, i32)>,
    pub largest: Option<(i32, i32)>,
}

pub(crate) fn smallest_frame(hints: &[u32], extents: [i32; 4]) -> Option<(i32, i32)> {
    const MIN_SIZE: u32 = 1 << 4;
    const BASE_SIZE: u32 = 1 << 8;
    let flags = *hints.first()?;
    let at = if flags & MIN_SIZE != 0 {
        5
    } else if flags & BASE_SIZE != 0 {
        15
    } else {
        return None;
    };
    let side = |index: usize| {
        let size = hints.get(index).copied()? as i32;
        Some(size.clamp(0, i32::from(i16::MAX)))
    };
    let [left, right, top, bottom] = extents;
    Some((side(at)? + left + right, side(at + 1)? + top + bottom))
}

pub(crate) fn largest_frame(hints: &[u32], extents: [i32; 4]) -> Option<(i32, i32)> {
    const MAX_SIZE: u32 = 1 << 5;
    const UNLIMITED: i32 = i16::MAX as i32;
    if hints.first()? & MAX_SIZE == 0 {
        return None;
    }
    let smallest = smallest_frame(hints, extents).unwrap_or_default();
    let side = |index: usize, decorations: i32, smallest: i32| {
        let size = hints.get(index).copied()? as i32;
        Some(if (1..UNLIMITED).contains(&size) {
            (size + decorations).max(smallest)
        } else {
            i32::MAX
        })
    };
    let [left, right, top, bottom] = extents;
    let largest = (
        side(7, left + right, smallest.0)?,
        side(8, top + bottom, smallest.1)?,
    );
    (largest != (i32::MAX, i32::MAX)).then_some(largest)
}

pub(crate) fn fixed_size(hints: &[u32], motif: &[u32], shadow: &[u32]) -> bool {
    const MIN_AND_MAX_SIZE: u32 = 1 << 4 | 1 << 5;
    const DECORATIONS: u32 = 1 << 1;
    let [
        flags,
        _,
        _,
        _,
        _,
        min_width,
        min_height,
        max_width,
        max_height,
        ..,
    ] = *hints
    else {
        return false;
    };
    let one_size = flags & MIN_AND_MAX_SIZE == MIN_AND_MAX_SIZE
        && min_width > 0
        && min_height > 0
        && (min_width, min_height) == (max_width, max_height);
    let undecorated = matches!(*motif, [flags, _, 0, ..] if flags & DECORATIONS != 0);
    let draws_its_own_frame = shadow.iter().any(|side| *side > 0);
    one_size && (!undecorated || draws_its_own_frame)
}

/// The front window among `candidates`, from the window manager's stacking
/// order, which lists the bottom window first.
pub(crate) fn front(stacking: &[u32], candidates: &[u64]) -> Option<u64> {
    stacking
        .iter()
        .rev()
        .map(|window| u64::from(*window))
        .find(|window| candidates.contains(window))
}

/// Whether a window Nimble doesn't manage would take a click at this point.
/// Clicks pass through some windows, such as Nimble's focus highlight, to the
/// one below.
pub(crate) fn covered(
    front_to_back: impl IntoIterator<Item = (u32, Rect)>,
    (x, y): (i32, i32),
    takes_clicks: impl Fn(u32) -> bool,
    managed: impl Fn(u32) -> bool,
) -> bool {
    front_to_back
        .into_iter()
        .find(|(window, frame)| frame.contains(x, y) && takes_clicks(*window))
        .is_some_and(|(window, _)| !managed(window))
}

/// Window managers that tile on their own; Nimble reports them instead of
/// fighting them. Each pair is a process name and the name shown.
const MANAGERS: &[(&str, &str)] = &[
    ("i3", "i3"),
    ("bspwm", "bspwm"),
    ("awesome", "awesome"),
    ("xmonad", "xmonad"),
    ("dwm", "dwm"),
    ("herbstluftwm", "herbstluftwm"),
    ("qtile", "Qtile"),
];

/// The tiling window manager among the names given: the EWMH window manager
/// name and the session's process names.
pub(crate) fn conflict<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    names.into_iter().find_map(|name| {
        let name = name.trim().trim_end_matches('\0');
        let file = name.rsplit('/').next().unwrap_or(name);
        // xmonad runs as `xmonad-x86_64-linux` once compiled.
        let stem = file.split('-').next().unwrap_or(file);
        MANAGERS
            .iter()
            .find(|(process, _)| file.eq_ignore_ascii_case(process) || stem == *process)
            .map(|(_, shown)| (*shown).to_owned())
    })
}

pub(crate) const NO_PROCESS: u32 = i32::MAX as u32;

pub(crate) type Process = (u32, (u64, u64));

pub(crate) fn owner(
    server: Option<u32>,
    property: Option<u32>,
    started: impl Fn(u32) -> Option<(u64, u64)>,
) -> Process {
    [server, property]
        .into_iter()
        .flatten()
        .filter(|&pid| pid != 0)
        .find_map(|pid| Some((pid, started(pid)?)))
        .unwrap_or((NO_PROCESS, (0, 0)))
}

/// The process start time from `/proc/<pid>/stat`, in clock ticks after
/// boot, as the pair recovery stores. The command name may hold spaces and
/// brackets, so fields are counted after its last `)`.
pub(crate) fn start_time(stat: &str) -> Option<(u64, u64)> {
    let rest = &stat[stat.rfind(')')? + 1..];
    // Field 22 overall is the 20th after the command name.
    let ticks = rest.split_whitespace().nth(19)?.parse().ok()?;
    Some((ticks, 0))
}

/// The `_NET_MOVERESIZE_WINDOW` request that puts a window's outer frame,
/// including its decorations, at `frame`. Static gravity places and sizes
/// the client itself, the way Bench placement does, so the decorations come
/// off each side. The source marks the request as coming from a pager-like
/// tool.
pub(crate) fn move_resize(frame: Rect, extents: [i32; 4]) -> [u32; 5] {
    let [left, right, top, bottom] = extents;
    [
        10 | (0b1111 << 8) | (2 << 12),
        (frame.x + left) as u32,
        (frame.y + top) as u32,
        (frame.width - left - right).max(1) as u32,
        (frame.height - top - bottom).max(1) as u32,
    ]
}

/// Whether a window reached its frame, allowing for a few pixels of
/// rounding and for size hints that keep it a little smaller.
pub(crate) fn reached(frame: Rect, target: Rect) -> bool {
    frame.x.abs_diff(target.x) <= 2
        && frame.y.abs_diff(target.y) <= 2
        && frame.width.abs_diff(target.width) <= 24
        && frame.height.abs_diff(target.height) <= 24
        && frame.width <= target.width + 2
        && frame.height <= target.height + 2
}

pub(crate) fn without_mirrors(topology: Vec<(u32, Rect)>) -> Vec<(u32, Rect)> {
    let mut kept: Vec<(u32, Rect)> = Vec::new();
    for (id, bounds) in topology {
        if kept.iter().all(|(_, other)| *other != bounds) {
            kept.push((id, bounds));
        }
    }
    kept
}

pub(crate) fn all_reached(targets: &[(u32, Rect)], now: &[Option<Rect>]) -> bool {
    targets
        .iter()
        .zip(now)
        .all(|((_, target), frame)| frame.is_none_or(|frame| reached(frame, *target)))
}

/// The window's outer frame from its client position on the root window,
/// its client size and its decorations.
pub(crate) fn outer_frame(client: Rect, extents: [i32; 4]) -> Rect {
    let [left, right, top, bottom] = extents;
    Rect {
        x: client.x - left,
        y: client.y - top,
        width: client.width + left + right,
        height: client.height + top + bottom,
    }
}

/// Whether two rectangles share enough area for the zone editor to draw the
/// window over the display.
pub(crate) fn overlaps(frame: Rect, area: Rect) -> bool {
    let width = (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x);
    let height = (frame.y + frame.height).min(area.y + area.height) - frame.y.max(area.y);
    width >= 32 && height >= 32
}

/// A short app name from a desktop entry ID or `WM_CLASS`.
pub(crate) fn app_name(entry: Option<&str>, class: &str) -> String {
    match entry {
        Some(id) => id.rsplit('.').next().unwrap_or(id).to_owned(),
        None => class.to_owned(),
    }
}

/// The app IDs rules match a window by. A window with a desktop entry also
/// carries its `WM_CLASS`, as on Wayland, so window class rules still match
/// it. The entry stays first, since launching and hooks use the first ID.
pub(crate) fn app_ids(entry: Option<AppId>, class: &str) -> Vec<AppId> {
    let mut ids: Vec<AppId> = entry.into_iter().collect();
    let class = class.trim();
    if ids.is_empty() || class.is_empty() {
        return ids;
    }
    let class = AppId::DesktopId { id: class.into() };
    if !ids.contains(&class) {
        ids.push(class);
    }
    ids
}

/// The app key recovery stores for a window. Windows started without a
/// desktop entry, such as from a shell, fall back to their `WM_CLASS`, then
/// their process name, so the key is never empty.
pub(crate) fn recovery_key(app: Option<String>, class: &str, process: &str, pid: u32) -> String {
    if let Some(app) = app.filter(|app| !app.is_empty()) {
        return app;
    }
    let process = process.trim();
    if !class.is_empty() {
        format!("x11-class:{class}")
    } else if !process.is_empty() {
        format!("x11-process:{process}")
    } else {
        format!("x11-pid:{pid}")
    }
}

/// The class part of a `WM_CLASS` value: instance, then class, each ending
/// in a zero byte.
pub(crate) fn wm_class(raw: &[u8]) -> String {
    let mut parts = raw.split(|byte| *byte == 0);
    let instance = parts.next().unwrap_or_default();
    let class = parts
        .next()
        .filter(|class| !class.is_empty())
        .unwrap_or(instance);
    String::from_utf8_lossy(class).into_owned()
}

/// How long a window Nimble asked to focus counts as focused without the
/// window manager making it active.
const FOCUS_ANSWER: Duration = Duration::from_secs(1);

/// The window Nimble last asked to focus, until the window manager makes it
/// active. Before that, the active window it reports is out of date.
pub(crate) struct AskedFocus(Mutex<Option<(WindowId, Instant)>>);

impl AskedFocus {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn request(&self) -> MutexGuard<'_, Option<(WindowId, Instant)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn ask(&self, id: WindowId, now: Instant) {
        *self.request() = Some((id, now));
    }

    /// Notes the active window, read after `since`.
    pub(crate) fn saw_active(&self, active: Option<WindowId>, since: Instant) {
        self.request()
            .take_if(|&mut (id, at)| active == Some(id) && since >= at);
    }

    /// The window with focus, given the active window the window manager
    /// reports now.
    pub(crate) fn focused(&self, active: Option<WindowId>, now: Instant) -> Option<WindowId> {
        let mut request = self.request();
        *request =
            request.filter(|&(id, at)| active != Some(id) && now.duration_since(at) < FOCUS_ANSWER);
        request.map(|(id, _)| id).or(active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::rules::{AppRef, AppRule};
    use crate::tiling::tests::rect;

    #[test]
    fn an_unlisted_window_waits_for_a_window_manager_unless_its_app_took_it_away() {
        for state in [None, Some(0), Some(1)] {
            assert_eq!(unlisted(state, false), Unlisted::Withdrawn);
            assert_eq!(unlisted(state, true), Unlisted::Unclaimed);
        }
        assert_eq!(unlisted(Some(3), false), Unlisted::Unclaimed);
    }

    #[test]
    fn a_window_belongs_to_the_process_the_x_server_names() {
        let running = |pid: u32| (pid < 100).then_some((u64::from(pid) * 10, 0));
        assert_eq!(owner(Some(7), Some(2), running), (7, (70, 0)));
        assert_eq!(owner(Some(7), None, running), (7, (70, 0)));
        assert_eq!(owner(Some(700), Some(8), running), (8, (80, 0)));
        assert_eq!(owner(None, Some(8), running), (8, (80, 0)));
        for (server, property) in [(None, None), (Some(0), Some(0)), (None, Some(700))] {
            assert_eq!(owner(server, property, running), (NO_PROCESS, (0, 0)));
        }
    }

    #[test]
    fn the_smallest_frame_is_the_apps_smallest_size_with_its_decorations() {
        let hints = |flags| {
            let mut hints = [0; 18];
            hints[0] = flags;
            (hints[5], hints[6]) = (300, 250);
            (hints[15], hints[16]) = (40, 30);
            hints
        };
        let extents = [1, 1, 20, 5];
        assert_eq!(
            smallest_frame(&hints(1 << 4 | 1 << 8), extents),
            Some((302, 275))
        );
        assert_eq!(
            smallest_frame(&hints(1 << 8), extents),
            Some((42, 55)),
            "the base size stands in for a missing smallest size"
        );
        assert_eq!(smallest_frame(&hints(1 << 5), extents), None);
        assert_eq!(smallest_frame(&[], extents), None);
        assert_eq!(smallest_frame(&[1 << 4, 0, 0], extents), None);
        let mut absurd = hints(1 << 4);
        (absurd[5], absurd[6]) = (u32::MAX, i32::MAX as u32);
        assert_eq!(
            smallest_frame(&absurd, extents),
            Some((2, 25 + i32::from(i16::MAX)))
        );
    }

    #[test]
    fn the_largest_frame_is_the_apps_largest_size_with_its_decorations() {
        const MIN: u32 = 1 << 4;
        const MAX: u32 = 1 << 5;
        let extents = [1, 1, 20, 5];
        let largest = |flags, smallest: (u32, u32), largest: (u32, u32)| {
            let hints = [
                flags, 0, 0, 0, 0, smallest.0, smallest.1, largest.0, largest.1,
            ];
            largest_frame(&hints, extents)
        };
        assert_eq!(largest(MAX, (0, 0), (600, 500)), Some((602, 525)));
        assert_eq!(largest(MIN | MAX, (300, 250), (600, 500)), Some((602, 525)));
        assert_eq!(largest(MIN, (300, 250), (600, 500)), None);
        assert_eq!(largest_frame(&[], extents), None);
        assert_eq!(largest_frame(&[MAX, 0, 0], extents), None);
        for unlimited in [0, 32_767, 65_535, 16_777_215, i32::MAX as u32, u32::MAX] {
            assert_eq!(largest(MAX, (0, 0), (unlimited, unlimited)), None);
            assert_eq!(
                largest(MAX, (0, 0), (600, unlimited)),
                Some((602, i32::MAX)),
                "{unlimited} limits only the width"
            );
        }
        assert_eq!(
            largest(MIN | MAX, (300, 250), (200, 500)),
            Some((302, 525)),
            "never smaller than the smallest size"
        );
    }

    #[test]
    fn a_decorated_window_with_one_size_is_fixed() {
        let hints = |flags, max_width| [flags, 0, 0, 0, 0, 400, 300, max_width, 300];
        let one_size = hints(1 << 4 | 1 << 5, 400);
        let undecorated = [1 << 1, 0, 0, 0, 0];
        assert!(fixed_size(&one_size, &[], &[]));
        assert!(fixed_size(&one_size, &[1 << 1, 0, 1, 0, 0], &[]));
        assert!(
            fixed_size(&one_size, &undecorated, &[20, 20, 20, 20]),
            "a window that draws its own title bar"
        );
        assert!(!fixed_size(&one_size, &undecorated, &[]), "borderless");
        assert!(!fixed_size(&hints(1 << 4 | 1 << 5, 800), &[], &[]));
        assert!(!fixed_size(&hints(1 << 4, 400), &[], &[]));
        assert!(!fixed_size(&[], &[], &[]));
    }

    #[test]
    fn a_window_class_rule_applies_to_an_x11_window_with_a_desktop_entry() {
        let desktop = |id: &str| AppId::DesktopId { id: id.into() };
        let ids = app_ids(Some(desktop("org.gnome.Calculator")), "Gnome-calculator");
        let calculator = AppRef {
            bundle_id: None,
            app_ids: &ids,
            name: "Calculator",
            traits: &crate::tiling::built_in::UNKNOWN_TRAITS,
        };
        let by_class = AppRule {
            wm_class: Some("Gnome-calculator".into()),
            ..AppRule::default()
        };
        let by_entry = AppRule {
            desktop_id: Some("org.gnome.Calculator".into()),
            ..AppRule::default()
        };
        let other_app = AppRule {
            desktop_id: Some("org.gnome.Terminal".into()),
            ..AppRule::default()
        };
        assert!(by_class.matches(calculator));
        assert!(by_entry.matches(calculator));
        assert!(!other_app.matches(calculator));
        assert_eq!(ids[0], desktop("org.gnome.Calculator"));
        assert_eq!(app_ids(Some(desktop("xterm")), "xterm"), [desktop("xterm")]);
        assert!(app_ids(None, "XCalc").is_empty());
    }

    #[test]
    fn a_window_asked_for_focus_counts_until_the_window_manager_answers() {
        let start = Instant::now();
        let soon = start + Duration::from_millis(400);
        let asked = AskedFocus::new();
        assert_eq!(asked.focused(Some(4), soon), Some(4));
        asked.ask(2, start);
        assert_eq!(asked.focused(Some(4), soon), Some(2));
        assert_eq!(asked.focused(None, soon), Some(2));
        assert_eq!(asked.focused(Some(2), soon), Some(2));
        assert_eq!(asked.focused(Some(4), soon), Some(4));
        asked.ask(2, start);
        assert_eq!(asked.focused(Some(4), start + FOCUS_ANSWER), Some(4));
    }

    #[test]
    fn a_click_soon_after_the_window_manager_answers_counts_at_once() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let asked = AskedFocus::new();
        asked.ask(2, at(10));
        asked.saw_active(Some(2), at(5));
        assert_eq!(asked.focused(Some(4), at(20)), Some(2), "read before");
        asked.saw_active(Some(4), at(20));
        assert_eq!(asked.focused(Some(4), at(20)), Some(2), "another window");
        asked.saw_active(Some(2), at(30));
        assert_eq!(asked.focused(Some(4), at(40)), Some(4), "the answer");
    }

    fn normal() -> Candidate {
        Candidate {
            normal_type: true,
            desktop: Some(0),
            ..Candidate::default()
        }
    }

    #[test]
    fn a_border_counts_as_dragged_only_with_the_pointer_on_the_edge_that_moved() {
        let frame = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let before = frame(500, 0, 500, 800);
        let narrower = frame(620, 0, 380, 800);
        let corner = frame(620, 0, 380, 600);
        assert!(dragged_border(before, narrower, (618, 300)));
        assert!(!dragged_border(before, narrower, (500, 300)));
        assert!(dragged_border(before, corner, (622, 605)));
        assert!(!dragged_border(before, corner, (622, 300)));
        assert!(!dragged_border(before, before, (500, 0)));
        let other_side = frame(0, 0, 480, 800);
        assert!(!dragged_border(before, other_side, (0, 300)));
        let maximised = frame(0, 0, 1000, 800);
        assert!(!dragged_border(before, maximised, (500, 300)));
    }

    #[test]
    fn lists_normal_windows_on_the_current_desktop_only() {
        assert!(normal().listed(Some(0), false));
        assert!(!normal().listed(Some(1), false));
        assert!(normal().listed(None, false));
        let sticky = Candidate {
            desktop: Some(ALL_DESKTOPS),
            ..normal()
        };
        assert!(!sticky.listed(Some(0), false));
        assert!(!sticky.recoverable());
    }

    #[test]
    fn skips_docks_dialogs_panels_and_nimble_itself() {
        for skipped in [
            Candidate {
                normal_type: false,
                ..normal()
            },
            Candidate {
                transient: true,
                ..normal()
            },
            Candidate {
                skip_taskbar: true,
                ..normal()
            },
            Candidate {
                own_process: true,
                ..normal()
            },
        ] {
            assert!(!skipped.listed(Some(0), false), "{skipped:?}");
        }
    }

    #[test]
    fn a_dialog_is_one_by_type_or_owner_and_lists_like_a_normal_window() {
        let owned = Candidate {
            transient: true,
            ..normal()
        };
        let typed = Candidate {
            normal_type: false,
            dialog_type: true,
            ..normal()
        };
        for dialog in [&owned, &typed] {
            assert!(dialog.dialog(), "{dialog:?}");
            assert!(!dialog.recoverable(), "{dialog:?}");
            assert!(dialog.recoverable_or_dialog(), "{dialog:?}");
            assert!(dialog.listed_dialog(Some(0), false));
            assert!(!dialog.listed_dialog(Some(1), false));
            let minimised = Candidate {
                hidden: true,
                ..dialog.clone()
            };
            assert!(!minimised.listed_dialog(Some(0), false));
            assert!(minimised.listed_dialog(Some(0), true));
        }
        assert!(!normal().dialog());
        assert!(normal().recoverable_or_dialog());
        for not_one in [
            Candidate {
                normal_type: false,
                ..owned.clone()
            },
            Candidate {
                skip_taskbar: true,
                ..owned.clone()
            },
            Candidate {
                own_process: true,
                ..owned.clone()
            },
            Candidate {
                desktop: Some(ALL_DESKTOPS),
                ..owned
            },
        ] {
            assert!(!not_one.dialog(), "{not_one:?}");
            assert!(!not_one.recoverable_or_dialog(), "{not_one:?}");
        }
    }

    #[test]
    fn a_fullscreen_window_stays_listed_so_it_keeps_its_tile() {
        let fullscreen = Candidate {
            fullscreen: true,
            ..normal()
        };
        assert!(fullscreen.listed(Some(0), false));
    }

    #[test]
    fn leaves_windows_you_minimised_alone_but_keeps_ones_nimble_hid() {
        let minimised = Candidate {
            hidden: true,
            ..normal()
        };
        assert!(!minimised.listed(Some(0), false));
        assert!(minimised.listed(Some(0), true));
        assert!(minimised.recoverable());
        let elsewhere = Candidate {
            desktop: Some(2),
            ..minimised
        };
        assert!(elsewhere.recoverable());
    }

    #[test]
    fn a_window_nimble_just_minimised_stays_hidden_until_the_manager_catches_up() {
        use std::time::Duration;
        assert!(still_hidden(true, None));
        assert!(still_hidden(false, Some(Duration::from_millis(50))));
        assert!(!still_hidden(false, Some(MINIMISE_GRACE)));
        assert!(!still_hidden(false, None));
    }

    #[test]
    fn a_burst_of_moves_wakes_the_manager_once_after_it_stops() {
        let start = std::time::Instant::now();
        let mut quiet = Quiet::default();
        assert_eq!(quiet.wait(start), None);
        assert!(!quiet.due(start));
        for step in 0..10 {
            let now = start + std::time::Duration::from_millis(step * 16);
            quiet.note(now);
            assert!(!quiet.due(now));
        }
        let last = start + std::time::Duration::from_millis(144);
        assert_eq!(quiet.wait(last), Some(QUIET));
        assert!(!quiet.due(last + QUIET / 2));
        assert!(quiet.due(last + QUIET));
        assert!(!quiet.due(last + QUIET * 2));
        assert_eq!(quiet.wait(last + QUIET * 2), None);
    }

    #[test]
    fn names_a_tiling_window_manager_from_its_process_or_ewmh_name() {
        assert_eq!(conflict(["bash", "/usr/bin/i3"]), Some("i3".into()));
        assert_eq!(conflict(["xmonad-x86_64-linux"]), Some("xmonad".into()));
        assert_eq!(conflict(["qtile\0"]), Some("Qtile".into()));
        for name in ["bspwm", "awesome", "dwm", "herbstluftwm"] {
            assert_eq!(conflict([name]), Some(name.into()));
        }
        assert_eq!(conflict(["xfwm4", "openbox", "i3bar", "Mutter"]), None);
    }

    #[test]
    fn reads_the_start_time_after_a_command_name_with_spaces() {
        let stat =
            "42 (my (odd) app) S 1 42 42 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 98765 1000 10";
        assert_eq!(start_time(stat), Some((98_765, 0)));
        assert_eq!(start_time("broken"), None);
    }

    #[test]
    fn places_the_outer_frame_and_sizes_the_client() {
        let frame = Rect {
            x: 10,
            y: 20,
            width: 400,
            height: 300,
        };
        let extents = [2, 2, 30, 2];
        let message = move_resize(frame, extents);
        assert_eq!(message[1..], [12, 50, 396, 268]);
        assert_eq!(message[0] & 0xff, 10);
        let client = Rect {
            x: 12,
            y: 50,
            width: 396,
            height: 268,
        };
        assert_eq!(outer_frame(client, extents), frame);
    }

    #[test]
    fn a_placement_finishes_when_every_open_window_arrives() {
        let target = Rect {
            x: 0,
            y: 0,
            width: 600,
            height: 400,
        };
        let away = Rect { x: 300, ..target };
        let hinted = Rect {
            width: 590,
            height: 395,
            ..target
        };
        let targets = [(1, target)];
        assert!(all_reached(&targets, &[Some(hinted)]));
        assert!(all_reached(&targets, &[None]));
        assert!(!all_reached(&targets, &[Some(away)]));
        assert!(!all_reached(
            &[(1, target), (2, target)],
            &[Some(target), Some(away)]
        ));
    }

    #[test]
    fn a_mirrored_display_is_listed_once() {
        let (left, right) = (rect(0, 0, 800, 600), rect(800, 0, 800, 600));
        assert_eq!(
            without_mirrors(vec![(1, left), (2, left), (3, right)]),
            [(1, left), (3, right)]
        );
    }

    #[test]
    fn windows_without_a_desktop_entry_still_get_a_recovery_key() {
        assert_eq!(
            recovery_key(Some("org.app".into()), "App", "app", 7),
            "org.app"
        );
        assert_eq!(
            recovery_key(None, "Alacritty", "alacritty\n", 7),
            "x11-class:Alacritty"
        );
        assert_eq!(
            recovery_key(Some(String::new()), "", "sleepy\n", 7),
            "x11-process:sleepy"
        );
        assert_eq!(recovery_key(None, "", "", 7), "x11-pid:7");
    }

    #[test]
    fn names_apps_and_classes_and_checks_overlap() {
        assert_eq!(app_name(Some("org.gnome.TextEditor"), "x"), "TextEditor");
        assert_eq!(app_name(None, "XTerm"), "XTerm");
        assert_eq!(wm_class(b"xterm\0XTerm\0"), "XTerm");
        assert_eq!(wm_class(b"solo\0"), "solo");
        let area = Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        assert!(overlaps(area, area));
        assert!(!overlaps(Rect { x: 90, ..area }, area));
    }

    #[test]
    fn a_pointer_reading_names_its_keys_and_buttons() {
        let (caps, num) = (1 << 1, 1 << 4);
        assert_eq!(modifiers(caps | num), Modifiers::default());
        assert_eq!(
            modifiers(caps | (1 << 2)),
            Modifiers {
                control: true,
                ..Modifiers::default()
            }
        );
        assert_eq!(
            modifiers(1 | (1 << 3) | (1 << 6)),
            Modifiers {
                shift: true,
                alt: true,
                command: true,
                ..Modifiers::default()
            }
        );
        assert!(button_down(1 << 8) && button_down(1 << 10));
        let wheel = 1 << 11;
        assert!(!button_down(wheel | 1));
    }

    #[test]
    fn a_terminal_one_step_short_of_its_tile_reads_as_on_it() {
        let frame = Rect {
            x: 5,
            y: 6,
            width: 593,
            height: 390,
        };
        let full = Rect {
            width: 600,
            height: 400,
            ..frame
        };
        assert_eq!(rounded_up(frame, Some((600, 400)), (9, 18)), full);
        assert_eq!(rounded_up(frame, Some((600, 400)), (1, 1)), frame);
        assert_eq!(rounded_up(frame, None, (9, 18)), frame);
        assert_eq!(rounded_up(full, Some((590, 400)), (20, 20)), full);
        let smaller = Rect { width: 590, ..full };
        assert_eq!(rounded_up(smaller, Some((600, 400)), (9, 18)), smaller);
    }

    #[test]
    fn a_dialog_in_front_of_a_tile_covers_it_only_where_it_is() {
        let tile = (1, rect(0, 0, 500, 500));
        let dialog = (2, rect(100, 100, 200, 200));
        let managed = |window| window == 1;
        let clickable = |_| true;
        assert!(covered([dialog, tile], (150, 150), clickable, managed));
        assert!(!covered([dialog, tile], (400, 400), clickable, managed));
        assert!(!covered([tile, dialog], (150, 150), clickable, managed));
        assert!(!covered([dialog, tile], (900, 900), clickable, managed));
    }

    #[test]
    fn a_window_that_takes_no_clicks_covers_nothing() {
        let tile = (1, rect(0, 0, 500, 500));
        let dialog = (2, rect(100, 100, 200, 200));
        let highlight = (3, rect(0, 0, 1920, 1080));
        let managed = |window| window == 1;
        let clickable = |window| window != 3;
        assert!(!covered([highlight, tile], (150, 150), clickable, managed));
        assert!(covered(
            [highlight, dialog, tile],
            (150, 150),
            clickable,
            managed
        ));
    }

    #[test]
    fn resize_steps_count_only_when_the_app_set_them() {
        let mut hints = [0; 18];
        (hints[9], hints[10]) = (9, 18);
        assert_eq!(resize_steps(&hints), (1, 1));
        hints[0] = 1 << 6;
        assert_eq!(resize_steps(&hints), (9, 18));
        hints[9] = 0;
        assert_eq!(resize_steps(&hints), (1, 18));
        assert_eq!(resize_steps(&[]), (1, 1));
        assert_eq!(resize_steps(&[1 << 6]), (1, 1));
    }

    #[test]
    fn the_front_window_is_the_last_one_stacked() {
        assert_eq!(front(&[1, 2, 3, 4], &[3, 1]), Some(3));
        assert_eq!(front(&[1, 2], &[9]), None);
    }
}
