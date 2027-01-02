//! Rules for Windows windows that do not need the Win32 API, so they are
//! tested on every system.

use std::time::{Duration, Instant};

use super::tree::Rect;
use crate::runtime::action::AppId;

/// What Windows reports about a top-level window when Nimble decides whether
/// to manage it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub visible: bool,
    pub iconic: bool,
    /// The `DWMWA_CLOAKED` value. Windows on another virtual desktop are
    /// cloaked by the shell; every other cloak means the app hid itself.
    pub cloaked: u32,
    pub on_current_desktop: bool,
    pub owned: bool,
    pub tool_window: bool,
    pub no_activate: bool,
    pub app_window: bool,
    pub child: bool,
    pub titled: bool,
    pub class: String,
    pub own_process: bool,
    /// The window's process runs as administrator while Nimble does not.
    pub elevated: bool,
}

const GOES_TO_TRAY: Duration = Duration::from_millis(500);
const ARRIVAL: Duration = Duration::from_secs(1);

const SHORTEST_REFRESH: Duration = Duration::from_millis(1);
const LONGEST_REFRESH: Duration = Duration::from_millis(50);

pub(crate) fn until_next_refresh(
    now: i64,
    refreshed: i64,
    period: i64,
    per_second: i64,
) -> Option<Duration> {
    if period <= 0 || per_second <= 0 {
        return None;
    }
    let time = |ticks: i64| Duration::from_secs_f64(ticks as f64 / per_second as f64);
    if !(SHORTEST_REFRESH..=LONGEST_REFRESH).contains(&time(period)) {
        return None;
    }
    let left = period - now.checked_sub(refreshed)?.rem_euclid(period);
    let too_soon = left < period / 4;
    Some(time(if too_soon { left + period } else { left }))
}

pub(crate) const APP_FRAME: &str = "ApplicationFrameWindow";
pub(crate) const CORE_WINDOW: &str = "Windows.UI.Core.CoreWindow";

pub(crate) trait WindowOwner {
    fn class(&self) -> String;
    fn frame_id(&self) -> Option<String>;
    fn content_matches(&mut self, app: &AppId) -> bool;
    fn content_app(&mut self) -> Option<AppId>;
    fn process_matches(&mut self, app: &AppId) -> bool;
    fn process_app(&mut self) -> Option<AppId>;
}

pub(crate) fn window_matches(window: &mut impl WindowOwner, app: &AppId) -> bool {
    match window.class().as_str() {
        CORE_WINDOW => false,
        APP_FRAME => {
            let AppId::Aumid { id } = app else {
                return false;
            };
            match window.frame_id() {
                Some(frame_id) => frame_id.eq_ignore_ascii_case(id),
                None => window.content_matches(app),
            }
        }
        _ => window.process_matches(app),
    }
}

pub(crate) fn window_app(window: &mut impl WindowOwner) -> Option<AppId> {
    match window.class().as_str() {
        CORE_WINDOW => None,
        APP_FRAME => window
            .frame_id()
            .map(|id| AppId::Aumid { id })
            .or_else(|| window.content_app()),
        _ => window.process_app(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrameStyle {
    pub title_bar: bool,
    pub resize_border: bool,
    pub maximise_button: bool,
}

impl FrameStyle {
    pub(crate) fn fixed_size(self) -> bool {
        self.title_bar && !self.resizable()
    }

    fn resizable(self) -> bool {
        self.resize_border || self.maximise_button
    }

    pub(crate) fn may_open_before_the_main_window(self, fills_screen: bool) -> bool {
        !self.resizable() && !fills_screen
    }
}

pub(crate) fn app_settled(class: &str, app: Option<&AppId>) -> bool {
    class != APP_FRAME || matches!(app, Some(AppId::Aumid { .. }))
}

const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    CORE_WINDOW,
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
];

const PASSING_CLASSES: &[&str] = &["#32768", "tooltips_class32"];

pub(crate) fn passing(class: &str, tool_window: bool) -> bool {
    tool_window || PASSING_CLASSES.contains(&class)
}

pub(crate) fn part_of_shell(class: &str) -> bool {
    SHELL_CLASSES.contains(&class)
}

impl Candidate {
    /// A normal window: visible, on this virtual desktop, not a tool, popup
    /// or owned dialog, and not part of the shell or Nimble itself.
    pub(crate) fn normal(&self) -> bool {
        self.visible && self.cloaked == 0 && self.on_current_desktop && self.normal_shape()
    }

    /// A window recovery can still find: a normal window that may be
    /// minimised or on another virtual desktop, where the shell cloaks it. A
    /// window Nimble hid also stays findable after its app hides it, as apps
    /// that minimise to the tray do.
    pub(crate) fn recoverable(&self, hidden_by_nimble: bool) -> bool {
        let elsewhere = !self.on_current_desktop && self.cloaked & !SHELL_CLOAK == 0;
        (self.visible || hidden_by_nimble)
            && (self.cloaked == 0 || elsewhere || (hidden_by_nimble && self.iconic))
            && self.normal_shape()
    }

    pub(crate) fn arriving(&self, restored_ago: Option<Duration>) -> bool {
        restored_ago.is_some_and(|ago| ago < ARRIVAL)
            && self.visible
            && !self.iconic
            && self.cloaked & !SHELL_CLOAK == 0
            && self.normal_shape()
    }

    fn normal_shape(&self) -> bool {
        !self.own_process
            && !self.elevated
            && !self.child
            && !self.tool_window
            && (self.app_window || (!self.owned && !self.no_activate && self.titled))
            && !part_of_shell(&self.class)
    }
}

pub(crate) fn carried(dialog: Rect, from: Rect, to: Rect, area: Rect) -> Rect {
    let (was, now) = (from.centre(), to.centre());
    let within = |at: i32, size: i32, start: i32, room: i32| at.min(start + room - size).max(start);
    Rect {
        x: within(dialog.x + now.0 - was.0, dialog.width, area.x, area.width),
        y: within(dialog.y + now.1 - was.1, dialog.height, area.y, area.height),
        ..dialog
    }
}

/// What a window scan does with one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Listing {
    /// Listed for tiling and Workspaces.
    Listed,
    /// A normal window of an administrator app: left floating and named in
    /// the note.
    Elevated,
    Skipped,
}

/// Lists normal windows that are not minimised, and windows Nimble hid while
/// they stay minimised, hidden or on another virtual desktop. Windows you
/// minimised yourself are skipped.
pub(crate) fn listing(window: &Candidate, iconic: bool, hidden_by_nimble: bool) -> Listing {
    if window.elevated {
        let shape = Candidate {
            elevated: false,
            ..window.clone()
        };
        return if shape.normal() && !iconic {
            Listing::Elevated
        } else {
            Listing::Skipped
        };
    }
    if (window.normal() && !iconic) || (hidden_by_nimble && window.recoverable(true)) {
        Listing::Listed
    } else {
        Listing::Skipped
    }
}

/// How Nimble shows or hides a window when it switches Workspaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Showing {
    /// Shown again without taking the keyboard.
    Restore,
    /// Minimised, leaving the keyboard where it is.
    Minimise,
    /// Minimised, handing the keyboard to the next window. A window minimised
    /// without that keeps the keyboard while out of sight, so typing after a
    /// switch to an empty Workspace would go to an app on the hidden one.
    MinimiseFront,
}

pub(crate) fn showing(minimise: bool, front: bool) -> Showing {
    match (minimise, front) {
        (false, _) => Showing::Restore,
        (true, false) => Showing::Minimise,
        (true, true) => Showing::MinimiseFront,
    }
}

/// Whether a window Nimble hid is still out of sight: minimised, or hidden by
/// its app.
pub(crate) fn still_hidden(iconic: bool, visible: bool) -> bool {
    iconic || !visible
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hidden {
    Minimised(Instant),
    Kept,
    TakenByApp,
}

impl Hidden {
    pub(crate) fn seen(self, visible: bool, now: Instant) -> Self {
        match self {
            Self::Minimised(since) if visible && now.duration_since(since) >= GOES_TO_TRAY => {
                Self::Kept
            }
            Self::Kept if !visible => Self::TakenByApp,
            unchanged => unchanged,
        }
    }

    pub(crate) fn by_nimble(self) -> bool {
        self != Self::TakenByApp
    }
}

/// The windows one scan lists, and the administrator apps it left floating.
pub(crate) struct Scan<T> {
    pub listed: Vec<T>,
    elevated: std::collections::BTreeSet<String>,
}

impl<T> Default for Scan<T> {
    fn default() -> Self {
        Self {
            listed: Vec::new(),
            elevated: std::collections::BTreeSet::new(),
        }
    }
}

impl<T> Scan<T> {
    pub(crate) fn add(
        &mut self,
        app: &str,
        item: T,
        window: &Candidate,
        iconic: bool,
        hidden_by_nimble: bool,
    ) {
        match listing(window, iconic, hidden_by_nimble) {
            Listing::Listed => self.listed.push(item),
            Listing::Elevated => {
                self.elevated.insert(app.to_owned());
            }
            Listing::Skipped => {}
        }
    }

    pub(crate) fn note(&self) -> Option<String> {
        elevated_note(self.elevated.iter().map(String::as_str))
    }
}

/// `DWM_CLOAKED_SHELL`: the shell cloaks windows on other virtual desktops.
const SHELL_CLOAK: u32 = 0x2;

/// Why some windows stay floating: Windows does not let an app without
/// administrator rights move or minimise an administrator's windows.
pub(crate) fn elevated_note<'a>(apps: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let apps: Vec<&str> = apps.into_iter().collect();
    (!apps.is_empty()).then(|| {
        format!(
            "{} runs as administrator, so its windows stay floating: Windows doesn't let Nimble move them.",
            apps.join(", ")
        )
    })
}

/// The outer rectangle that makes a window's visible frame land on `target`.
/// Windows 10 and 11 draw invisible resize borders outside the visible frame,
/// and `SetWindowPos` places the outer rectangle.
pub(crate) fn outer_for(target: Rect, outer: Rect, visible: Rect) -> Rect {
    Insets::between(outer, visible).outer(target)
}

pub(crate) fn visible_size(outer_size: (i32, i32), outer: Rect, visible: Rect) -> (i32, i32) {
    (
        outer_size.0.saturating_sub(outer.width - visible.width),
        outer_size.1.saturating_sub(outer.height - visible.height),
    )
}

/// Tiling window managers that already move every window on Windows.
const MANAGERS: &[(&str, &str)] = &[
    ("komorebi.exe", "komorebi"),
    ("glazewm.exe", "GlazeWM"),
    ("glazewm-watcher.exe", "GlazeWM"),
];

/// The name of a tiling window manager among the running process names.
pub(crate) fn conflict<'a>(processes: impl IntoIterator<Item = &'a str>) -> Option<String> {
    processes.into_iter().find_map(|process| {
        let file = process.rsplit(['\\', '/']).next().unwrap_or(process);
        MANAGERS
            .iter()
            .find(|(executable, _)| file.eq_ignore_ascii_case(executable))
            .map(|(_, name)| (*name).to_owned())
    })
}

/// How far a window's outer rectangle reaches past its visible frame on each
/// side: the invisible resize borders of Windows 10 and 11.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Insets {
    pub(crate) fn between(outer: Rect, visible: Rect) -> Self {
        Self {
            left: visible.x - outer.x,
            top: visible.y - outer.y,
            right: (outer.x + outer.width) - (visible.x + visible.width),
            bottom: (outer.y + outer.height) - (visible.y + visible.height),
        }
    }

    /// The outer rectangle that puts the visible frame on `visible`.
    pub(crate) fn outer(self, visible: Rect) -> Rect {
        Rect {
            x: visible.x - self.left,
            y: visible.y - self.top,
            width: (visible.width + self.left + self.right).max(1),
            height: (visible.height + self.top + self.bottom).max(1),
        }
    }

    pub(crate) fn resize_border(border: i32, edge: i32) -> Self {
        let hidden = (border - edge).max(0);
        Self {
            left: hidden,
            top: 0,
            right: hidden,
            bottom: hidden,
        }
    }

    fn visible(self, outer: Rect) -> Rect {
        Rect {
            x: outer.x + self.left,
            y: outer.y + self.top,
            width: outer.width - self.left - self.right,
            height: outer.height - self.top - self.bottom,
        }
    }
}

/// The visible frame a minimised window comes back to. Windows keeps the
/// restored outer rectangle in workspace coordinates, which start at the
/// work area rather than the monitor, so a taskbar on the top or left moves
/// them; the invisible borders are the ones the window had when last shown.
pub(crate) fn restored_frame(normal: Rect, workspace_offset: (i32, i32), insets: Insets) -> Rect {
    insets.visible(Rect {
        x: normal.x + workspace_offset.0,
        y: normal.y + workspace_offset.1,
        ..normal
    })
}

pub(crate) fn picked_out(held: Rect, restored: Rect, grabbed: (i32, i32)) -> Rect {
    let along = |at: i32, start: i32, length: i32, restored: i32| {
        let share = i64::from(at - start) * i64::from(restored) / i64::from(length.max(1));
        at - share as i32
    };
    Rect {
        x: along(grabbed.0, held.x, held.width, restored.width),
        y: along(grabbed.1, held.y, held.height, restored.height),
        ..restored
    }
}

/// Whether a shown window fills its whole monitor without a title bar, the
/// way fullscreen games, videos and presentations do. A maximised window
/// keeps its title bar and is tiled as usual.
pub(crate) fn covers_monitor(titled_frame: bool, iconic: bool, outer: Rect, monitor: Rect) -> bool {
    !titled_frame
        && !iconic
        && outer.x <= monitor.x
        && outer.y <= monitor.y
        && outer.x + outer.width >= monitor.x + monitor.width
        && outer.y + outer.height >= monitor.y + monitor.height
}

/// Whether a window covers at least 32 by 32 pixels of an area.
pub(crate) fn overlaps(frame: Rect, area: Rect) -> bool {
    let width = (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x);
    let height = (frame.y + frame.height).min(area.y + area.height) - frame.y.max(area.y);
    width >= 32 && height >= 32
}

/// A short app name from an executable path or packaged app ID.
pub(crate) fn app_name(app: &AppId) -> String {
    match app {
        AppId::Exe { path } => {
            let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
            let lower = file.to_ascii_lowercase();
            lower
                .strip_suffix(".exe")
                .map_or(file, |stem| &file[..stem.len()])
                .to_owned()
        }
        AppId::Aumid { id } => id
            .split_once('!')
            .map_or(id.as_str(), |(family, _)| family)
            .split('_')
            .next()
            .unwrap_or(id)
            .to_owned(),
        AppId::BundleId { id } | AppId::DesktopId { id } => id.clone(),
    }
}

/// A Windows `FILETIME` as the `(seconds, nanoseconds)` pair recovery stores
/// for a process start.
pub(crate) fn start_time(filetime: u64) -> (u64, u64) {
    (filetime / 10_000_000, (filetime % 10_000_000) * 100)
}

/// Whether a window drag ended without a drop. Escape ends it with the
/// button still down, and puts the window back where it started.
pub(crate) fn drag_cancelled(button_down: bool, start: Option<Rect>, end: Option<Rect>) -> bool {
    button_down || end.is_none() || start == end
}

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;
const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
const EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
const EVENT_OBJECT_DESTROY: u32 = 0x8001;
const EVENT_OBJECT_SHOW: u32 = 0x8002;
const EVENT_OBJECT_HIDE: u32 = 0x8003;
const EVENT_OBJECT_CLOAKED: u32 = 0x8017;
const EVENT_OBJECT_UNCLOAKED: u32 = 0x8018;

/// Whether a WinEvent about a window should wake the manager: a top-level
/// window opening, closing, hiding, minimising, finishing a move or resize,
/// or coming to the front. Events about a window's parts are ignored.
pub(crate) fn wakes(event: u32, whole_window: bool, itself: bool) -> bool {
    let window_event = matches!(
        event,
        EVENT_SYSTEM_FOREGROUND
            | EVENT_SYSTEM_MOVESIZEEND
            | EVENT_SYSTEM_MINIMIZESTART
            | EVENT_SYSTEM_MINIMIZEEND
    );
    let object_event = matches!(
        event,
        EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_UNCLOAKED
    );
    window_event || (object_event && whole_window && itself)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Candidate {
        Candidate {
            visible: true,
            on_current_desktop: true,
            titled: true,
            class: "Notepad".into(),
            ..Candidate::default()
        }
    }

    #[test]
    fn the_next_step_waits_for_the_next_refresh() {
        let wait = |now| until_next_refresh(now, 1_000, 100, 10_000);
        assert_eq!(wait(1_000), Some(Duration::from_millis(10)));
        assert_eq!(wait(1_040), Some(Duration::from_millis(6)));
        assert_eq!(wait(1_340), Some(Duration::from_millis(6)));
    }

    #[test]
    fn a_step_never_lands_just_before_the_refresh_it_missed() {
        let wait = |now| until_next_refresh(now, 1_000, 100, 10_000);
        assert_eq!(wait(1_075), Some(Duration::from_micros(2_500)));
        assert_eq!(wait(1_090), Some(Duration::from_millis(11)));
    }

    #[test]
    fn a_refresh_reported_ahead_of_time_still_sets_the_pace() {
        let wait = until_next_refresh(950, 1_000, 100, 10_000);
        assert_eq!(wait, Some(Duration::from_millis(5)));
    }

    #[test]
    fn an_unusable_refresh_rate_leaves_the_pace_to_the_timer() {
        for (period, per_second) in [
            (0, 10_000),
            (-1, 10_000),
            (100, 0),
            (5, 10_000),
            (501, 10_000),
        ] {
            assert_eq!(until_next_refresh(1_000, 1_000, period, per_second), None);
        }
    }

    #[test]
    fn a_dialog_keeps_its_place_over_a_window_that_changes_display() {
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let (from, to) = (rect(8, 8, 1268, 1424), rect(2568, -224, 1064, 948));
        let area = rect(2560, -232, 1080, 1920);
        assert_eq!(
            carried(rect(522, 640, 240, 160), from, to, area),
            rect(2980, 170, 240, 160)
        );
        assert_eq!(
            carried(rect(10, 1200, 900, 200), from, to, area),
            rect(2560, 730, 900, 200),
            "it stays on the display"
        );
        assert_eq!(
            carried(rect(100, 100, 1200, 200), from, to, area).x,
            2560,
            "a wider dialog shows its left edge"
        );
    }

    #[test]
    fn insets_put_the_visible_frame_where_it_is_wanted() {
        let outer = Rect {
            x: 100,
            y: 50,
            width: 614,
            height: 407,
        };
        let visible = Rect {
            x: 107,
            y: 50,
            width: 600,
            height: 400,
        };
        let insets = Insets::between(outer, visible);
        assert_eq!(insets.outer(visible), outer);
        let wanted = Rect {
            x: 0,
            y: 8,
            width: 500,
            height: 704,
        };
        let placed = insets.outer(wanted);
        assert_eq!((placed.x, placed.y), (-7, 8));
        assert_eq!((placed.width, placed.height), (514, 711));
        assert_eq!(insets.visible(placed), wanted);
    }

    #[test]
    fn a_maximised_window_picked_up_with_the_move_key_stays_under_the_pointer() {
        let maximised = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let restored = Rect {
            x: 700,
            y: 500,
            width: 800,
            height: 600,
        };
        assert_eq!(
            picked_out(maximised, restored, (1440, 520)),
            Rect {
                x: 840,
                y: 220,
                ..restored
            }
        );
        assert_eq!(
            picked_out(maximised, restored, (0, 0)),
            Rect {
                x: 0,
                y: 0,
                ..restored
            }
        );
    }

    #[test]
    fn only_a_title_bar_without_resizing_or_maximising_is_fixed_size() {
        let dialog = FrameStyle {
            title_bar: true,
            ..FrameStyle::default()
        };
        assert!(dialog.fixed_size());
        assert!(!FrameStyle::default().fixed_size(), "borderless");
        for resizable in [
            FrameStyle {
                resize_border: true,
                ..dialog
            },
            FrameStyle {
                maximise_button: true,
                ..dialog
            },
        ] {
            assert!(!resizable.fixed_size(), "{resizable:?}");
        }
    }

    #[test]
    fn a_window_that_cannot_be_resized_may_open_before_the_main_one() {
        let borderless = FrameStyle::default();
        let titled = FrameStyle {
            title_bar: true,
            ..borderless
        };
        for updater in [borderless, titled] {
            assert!(
                updater.may_open_before_the_main_window(false),
                "{updater:?}"
            );
            assert!(
                !updater.may_open_before_the_main_window(true),
                "full screen: {updater:?}"
            );
            for main in [
                FrameStyle {
                    resize_border: true,
                    ..updater
                },
                FrameStyle {
                    maximise_button: true,
                    ..updater
                },
            ] {
                assert!(!main.may_open_before_the_main_window(false), "{main:?}");
            }
        }
    }

    struct FakeWindow {
        class: &'static str,
        frame_id: Option<&'static str>,
        content: Option<AppId>,
        process: AppId,
    }

    impl WindowOwner for FakeWindow {
        fn class(&self) -> String {
            self.class.into()
        }
        fn frame_id(&self) -> Option<String> {
            self.frame_id.map(Into::into)
        }
        fn content_matches(&mut self, app: &AppId) -> bool {
            self.content.as_ref() == Some(app)
        }
        fn content_app(&mut self) -> Option<AppId> {
            self.content.clone()
        }
        fn process_matches(&mut self, app: &AppId) -> bool {
            self.process == *app
        }
        fn process_app(&mut self) -> Option<AppId> {
            Some(self.process.clone())
        }
    }

    const CALCULATOR: &str = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";

    fn packaged(id: &str) -> AppId {
        AppId::Aumid { id: id.into() }
    }

    fn frame_host() -> AppId {
        AppId::Exe {
            path: "C:\\Windows\\System32\\ApplicationFrameHost.exe".into(),
        }
    }

    fn store_frame(frame_id: Option<&'static str>, content: Option<AppId>) -> FakeWindow {
        FakeWindow {
            class: APP_FRAME,
            frame_id,
            content,
            process: frame_host(),
        }
    }

    #[test]
    fn a_store_frame_belongs_to_the_app_it_names() {
        let mut frame = store_frame(Some(CALCULATOR), None);
        assert!(window_matches(&mut frame, &packaged(CALCULATOR)));
        assert!(window_matches(
            &mut frame,
            &packaged(&CALCULATOR.to_lowercase())
        ));
        assert!(!window_matches(&mut frame, &packaged("Vendor.Other_1!App")));
        assert!(!window_matches(&mut frame, &frame_host()));
        assert_eq!(window_app(&mut frame), Some(packaged(CALCULATOR)));
    }

    #[test]
    fn a_store_frame_without_a_name_belongs_to_the_app_inside_it() {
        let mut frame = store_frame(None, Some(packaged(CALCULATOR)));
        assert!(window_matches(&mut frame, &packaged(CALCULATOR)));
        assert!(!window_matches(&mut frame, &packaged("Vendor.Other_1!App")));
        assert_eq!(window_app(&mut frame), Some(packaged(CALCULATOR)));

        let mut empty = store_frame(None, None);
        assert!(!window_matches(&mut empty, &packaged(CALCULATOR)));
        assert!(!window_matches(&mut empty, &frame_host()));
        assert_eq!(window_app(&mut empty), None);
    }

    #[test]
    fn other_windows_belong_to_their_process_and_store_content_is_not_a_window() {
        let terminal = packaged("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App");
        let mut window = FakeWindow {
            class: "CASCADIA_HOSTING_WINDOW_CLASS",
            frame_id: None,
            content: None,
            process: terminal.clone(),
        };
        assert!(window_matches(&mut window, &terminal));
        assert!(!window_matches(&mut window, &packaged(CALCULATOR)));
        assert_eq!(window_app(&mut window), Some(terminal));

        let mut content = FakeWindow {
            class: CORE_WINDOW,
            frame_id: None,
            content: None,
            process: packaged(CALCULATOR),
        };
        assert!(!window_matches(&mut content, &packaged(CALCULATOR)));
        assert_eq!(window_app(&mut content), None);
    }

    #[test]
    fn a_store_app_is_known_once_its_frame_names_it() {
        let shared = AppId::Exe {
            path: "C:\\Windows\\System32\\ApplicationFrameHost.exe".into(),
        };
        let own = AppId::Aumid {
            id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into(),
        };
        assert!(!app_settled(APP_FRAME, Some(&shared)));
        assert!(!app_settled(APP_FRAME, None));
        assert!(app_settled(APP_FRAME, Some(&own)));
        assert!(app_settled("Notepad", Some(&shared)));
    }

    #[test]
    fn a_drag_is_a_drop_only_when_released_somewhere_new() {
        let start = Rect {
            x: 8,
            y: 8,
            width: 500,
            height: 704,
        };
        let moved = Rect { x: 300, ..start };
        let resized = Rect {
            width: 620,
            ..start
        };
        assert!(!drag_cancelled(false, Some(start), Some(moved)));
        assert!(!drag_cancelled(false, Some(start), Some(resized)));
        assert!(drag_cancelled(true, Some(start), Some(start)));
        assert!(drag_cancelled(true, Some(start), Some(moved)));
        assert!(drag_cancelled(false, Some(start), Some(start)));
        assert!(drag_cancelled(false, Some(start), None));
    }

    #[test]
    fn normal_windows_are_visible_titled_unowned_windows_on_this_desktop() {
        assert!(window().normal());
        for skipped in [
            Candidate {
                visible: false,
                ..window()
            },
            Candidate {
                tool_window: true,
                ..window()
            },
            Candidate {
                owned: true,
                ..window()
            },
            Candidate {
                titled: false,
                ..window()
            },
            Candidate {
                no_activate: true,
                ..window()
            },
            Candidate {
                child: true,
                ..window()
            },
            Candidate {
                own_process: true,
                ..window()
            },
            Candidate {
                cloaked: 2,
                ..window()
            },
            Candidate {
                on_current_desktop: false,
                ..window()
            },
            Candidate {
                class: "Shell_TrayWnd".into(),
                ..window()
            },
        ] {
            assert!(!skipped.normal(), "{skipped:?}");
        }
    }

    #[test]
    fn an_owned_window_that_asks_for_a_taskbar_button_is_normal() {
        let owned = Candidate {
            owned: true,
            app_window: true,
            ..window()
        };
        assert!(owned.normal());
        assert!(
            !Candidate {
                tool_window: true,
                ..owned
            }
            .normal()
        );
    }

    #[test]
    fn a_store_app_cloaked_while_nimble_keeps_it_minimised_can_come_back() {
        let suspended = Candidate {
            iconic: true,
            cloaked: 1,
            ..window()
        };
        assert!(suspended.recoverable(true));
        assert!(!suspended.recoverable(false), "minimised by the user");
        assert!(
            !Candidate {
                iconic: false,
                ..suspended
            }
            .recoverable(true),
            "closed by its app"
        );
    }

    #[test]
    fn menus_and_tooltips_never_wake_the_manager() {
        assert!(passing("#32768", false));
        assert!(passing("tooltips_class32", false));
        assert!(passing("AnyApp", true));
        assert!(!passing("Notepad", false));
    }

    #[test]
    fn a_window_first_seen_minimised_is_given_the_usual_hidden_borders() {
        let insets = Insets::resize_border(8, 1);
        assert_eq!(
            insets,
            Insets {
                left: 7,
                top: 0,
                right: 7,
                bottom: 7
            }
        );
        assert_eq!(Insets::resize_border(0, 1), Insets::default());
    }

    #[test]
    fn a_window_on_another_virtual_desktop_is_left_alone_but_can_be_recovered() {
        let elsewhere = Candidate {
            on_current_desktop: false,
            cloaked: SHELL_CLOAK,
            ..window()
        };
        assert!(!elsewhere.normal());
        assert!(elsewhere.recoverable(false));
        assert!(window().recoverable(false));
        assert!(
            !Candidate {
                cloaked: 1,
                ..elsewhere.clone()
            }
            .recoverable(false),
            "an app's own cloak is not another desktop"
        );
        assert!(
            !Candidate {
                on_current_desktop: true,
                ..elsewhere.clone()
            }
            .recoverable(false)
        );
        assert!(
            !Candidate {
                visible: false,
                ..window()
            }
            .recoverable(false)
        );
        assert!(
            !Candidate {
                tool_window: true,
                ..elsewhere
            }
            .recoverable(false)
        );
    }

    #[test]
    fn a_window_windows_is_still_bringing_to_this_desktop_has_not_closed() {
        let between_desktops = Candidate {
            cloaked: SHELL_CLOAK,
            ..window()
        };
        assert!(!between_desktops.recoverable(true));
        let just_restored = Some(Duration::from_millis(40));
        assert!(between_desktops.arriving(just_restored));
        assert!(
            !between_desktops.arriving(Some(ARRIVAL)),
            "a Store app its app closed"
        );
        assert!(
            !between_desktops.arriving(None),
            "a window Nimble did not bring back"
        );
        for gone in [
            Candidate {
                cloaked: 1,
                ..window()
            },
            Candidate {
                visible: false,
                ..between_desktops.clone()
            },
            Candidate {
                tool_window: true,
                ..between_desktops.clone()
            },
        ] {
            assert!(!gone.arriving(just_restored), "{gone:?}");
        }
    }

    #[test]
    fn administrator_windows_are_neither_tiled_nor_hidden() {
        let elevated = Candidate {
            elevated: true,
            ..window()
        };
        assert!(!elevated.normal());
        assert!(!elevated.recoverable(false));
        assert_eq!(elevated_note([]), None);
        assert_eq!(
            elevated_note(["Taskmgr"]).as_deref(),
            Some(
                "Taskmgr runs as administrator, so its windows stay floating: Windows doesn't let Nimble move them."
            )
        );
    }

    #[test]
    fn an_administrator_window_reaches_the_note_but_not_the_layout() {
        let elevated = Candidate {
            elevated: true,
            ..window()
        };
        assert_eq!(listing(&elevated, false, false), Listing::Elevated);
        assert_eq!(listing(&elevated, true, false), Listing::Skipped);
        assert_eq!(
            listing(
                &Candidate {
                    tool_window: true,
                    ..elevated
                },
                false,
                false
            ),
            Listing::Skipped
        );
        let mut scan = Scan::default();
        scan.add(
            "Taskmgr",
            "Taskmgr",
            &Candidate {
                elevated: true,
                ..window()
            },
            false,
            false,
        );
        scan.add("Notepad", "Notepad", &window(), false, false);
        assert_eq!(scan.listed, ["Notepad"]);
        assert_eq!(
            scan.note().as_deref(),
            Some(
                "Taskmgr runs as administrator, so its windows stay floating: Windows doesn't let Nimble move them."
            )
        );
    }

    #[test]
    fn a_window_that_is_not_shown_and_that_nimble_did_not_hide_is_never_recoverable() {
        for bits in 0u32..1 << 10 {
            let set = |bit: u32| bits & (1 << bit) != 0;
            for cloaked in [0, 1, SHELL_CLOAK, 4] {
                let unseen = Candidate {
                    visible: false,
                    iconic: set(0),
                    cloaked,
                    on_current_desktop: set(1),
                    owned: set(2),
                    tool_window: set(3),
                    no_activate: set(4),
                    app_window: set(5),
                    child: set(6),
                    titled: set(7),
                    class: "Notepad".into(),
                    own_process: set(8),
                    elevated: set(9),
                };
                assert!(!unseen.recoverable(false), "{unseen:?}");
            }
        }
    }

    #[test]
    fn a_window_its_app_puts_away_while_its_workspace_is_hidden_is_not_nimbles_to_show() {
        let minimised = Instant::now();
        let at = |ms| minimised + Duration::from_millis(ms);
        let closed_to_the_tray = Hidden::Minimised(minimised)
            .seen(true, at(20))
            .seen(true, at(1000))
            .seen(false, at(5000));
        assert!(!closed_to_the_tray.by_nimble());
        assert!(!closed_to_the_tray.seen(true, at(6000)).by_nimble());
        let still_minimised = Hidden::Minimised(minimised)
            .seen(true, at(1000))
            .seen(true, at(5000));
        assert!(still_minimised.by_nimble());
    }

    #[test]
    fn a_window_that_goes_to_the_tray_because_nimble_minimised_it_comes_back() {
        let minimised = Instant::now();
        let at = |ms| minimised + Duration::from_millis(ms);
        for goes_after in [0, 80, 400] {
            let to_the_tray = Hidden::Minimised(minimised)
                .seen(goes_after > 0, at(goes_after / 2))
                .seen(false, at(goes_after))
                .seen(false, at(5000));
            assert!(to_the_tray.by_nimble(), "after {goes_after} ms");
        }
    }

    #[test]
    fn a_window_nimble_hid_stays_listed_when_its_app_hides_it() {
        let tray = Candidate {
            visible: false,
            ..window()
        };
        assert!(tray.recoverable(true));
        assert!(!tray.recoverable(false));
        assert_eq!(listing(&tray, true, true), Listing::Listed);
        assert_eq!(listing(&tray, false, true), Listing::Listed);
        assert_eq!(listing(&tray, false, false), Listing::Skipped);
        assert!(still_hidden(true, true));
        assert!(still_hidden(false, false));
        assert!(!still_hidden(false, true));
        assert_eq!(listing(&window(), true, false), Listing::Skipped);
        assert_eq!(listing(&window(), true, true), Listing::Listed);
        assert_eq!(listing(&window(), false, false), Listing::Listed);
    }

    #[test]
    fn hiding_the_window_in_front_hands_the_keyboard_on() {
        assert_eq!(showing(true, true), Showing::MinimiseFront);
        assert_eq!(showing(true, false), Showing::Minimise);
        assert_eq!(showing(false, true), Showing::Restore);
        assert_eq!(showing(false, false), Showing::Restore);
    }

    #[test]
    fn a_minimised_window_reports_the_frame_it_will_come_back_to() {
        let outer = Rect {
            x: 93,
            y: 100,
            width: 814,
            height: 607,
        };
        let visible = Rect {
            x: 100,
            y: 100,
            width: 800,
            height: 600,
        };
        let insets = Insets::between(outer, visible);
        assert_eq!(
            insets,
            Insets {
                left: 7,
                top: 0,
                right: 7,
                bottom: 7
            }
        );
        // The same window minimised: Windows reports its restored outer
        // rectangle in workspace coordinates, here under a 48-pixel taskbar
        // at the top of the display.
        let normal = Rect { y: 52, ..outer };
        assert_eq!(restored_frame(normal, (0, 48), insets), visible);
        assert_eq!(restored_frame(outer, (0, 0), Insets::default()), outer);
        // Moving to a frame and reading it back agree.
        let target = Rect {
            x: 8,
            y: 8,
            width: 400,
            height: 300,
        };
        let placed = outer_for(target, outer, visible);
        assert_eq!(insets.visible(placed), target);
    }

    #[test]
    fn invisible_borders_are_added_around_the_target_frame() {
        let outer = Rect {
            x: 93,
            y: 100,
            width: 814,
            height: 607,
        };
        let visible = Rect {
            x: 100,
            y: 100,
            width: 800,
            height: 600,
        };
        let target = Rect {
            x: 10,
            y: 10,
            width: 400,
            height: 300,
        };
        assert_eq!(
            outer_for(target, outer, visible),
            Rect {
                x: 3,
                y: 10,
                width: 414,
                height: 307,
            }
        );
        assert_eq!(outer_for(target, visible, visible), target);
    }

    #[test]
    fn a_size_limit_counts_only_what_shows_of_the_window() {
        let outer = Rect {
            x: 93,
            y: 100,
            width: 814,
            height: 607,
        };
        let visible = Rect {
            x: 100,
            y: 100,
            width: 800,
            height: 600,
        };
        assert_eq!(visible_size((514, 407), outer, visible), (500, 400));
        assert_eq!(visible_size((514, 407), visible, visible), (514, 407));
        let unlimited = (i32::MAX, i32::MAX);
        assert_eq!(visible_size(unlimited, visible, outer), unlimited);
    }

    #[test]
    fn komorebi_and_glazewm_are_reported_as_conflicts() {
        assert_eq!(conflict(["explorer.exe", "notepad.exe"]), None);
        assert_eq!(
            conflict(["explorer.exe", "KOMOREBI.EXE"]),
            Some("komorebi".into())
        );
        assert_eq!(
            conflict([r"C:\Program Files\glzr.io\GlazeWM\glazewm.exe"]),
            Some("GlazeWM".into())
        );
        assert_eq!(conflict(["komorebic.exe", "komorebi-bar.exe"]), None);
    }

    #[test]
    fn app_names_come_from_the_executable_or_package() {
        assert_eq!(
            app_name(&AppId::Exe {
                path: r"C:\Windows\System32\Notepad.EXE".into()
            }),
            "Notepad"
        );
        assert_eq!(
            app_name(&AppId::Aumid {
                id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into()
            }),
            "Microsoft.WindowsCalculator"
        );
    }

    #[test]
    fn only_whole_window_events_wake_the_manager() {
        assert!(wakes(EVENT_SYSTEM_FOREGROUND, false, false));
        assert!(wakes(EVENT_SYSTEM_MOVESIZEEND, true, true));
        assert!(wakes(EVENT_SYSTEM_MINIMIZESTART, true, true));
        assert!(wakes(EVENT_OBJECT_SHOW, true, true));
        assert!(wakes(EVENT_OBJECT_DESTROY, true, true));
        assert!(wakes(EVENT_OBJECT_UNCLOAKED, true, true));
        assert!(!wakes(EVENT_OBJECT_SHOW, false, true));
        assert!(!wakes(EVENT_OBJECT_HIDE, true, false));
        assert!(!wakes(0x800B, true, true));
    }

    #[test]
    fn only_a_shown_window_without_a_title_bar_filling_its_monitor_covers_it() {
        let monitor = Rect {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        };
        assert!(covers_monitor(false, false, monitor, monitor));
        let beyond = Rect {
            x: -8,
            y: -8,
            width: 1040,
            height: 784,
        };
        assert!(covers_monitor(false, false, beyond, monitor));
        // A maximised window keeps its title bar.
        assert!(!covers_monitor(true, false, beyond, monitor));
        assert!(!covers_monitor(false, true, monitor, monitor));
        let work_area = Rect {
            y: 46,
            height: 722,
            ..monitor
        };
        assert!(!covers_monitor(false, false, work_area, monitor));
    }

    #[test]
    fn reference_windows_must_cover_part_of_the_display() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let frame = |x, y| Rect {
            x,
            y,
            width: 400,
            height: 300,
        };
        assert!(overlaps(frame(100, 100), area));
        assert!(overlaps(frame(1520 + 368, 100), area));
        assert!(!overlaps(frame(1920 - 31, 100), area));
        assert!(!overlaps(frame(2000, 100), area));
    }

    #[test]
    fn process_start_times_keep_their_precision() {
        assert_eq!(
            start_time(133_000_000_001_234_567),
            (13_300_000_000, 123_456_700)
        );
    }
}
