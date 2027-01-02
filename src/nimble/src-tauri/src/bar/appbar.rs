//! The geometry a Windows bar needs from the shell's app bar interface.
//!
//! Windows places app bars in screen pixels with the origin at the top left
//! of the primary display. A bar asks for a strip along the top of its
//! monitor, the shell answers with the strip it may have (moved below any
//! taskbar or other app bar already on that edge), and the bar then sets its
//! own height inside that answer. The shell takes the strip out of the work
//! area itself, so tiling reads the space as already reserved.
//!
//! These rules are kept free of Win32 calls so every system can test them;
//! the Windows backend feeds them what `SHAppBarMessage` and
//! `MonitorFromWindow` report.

#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use super::island::{Drawn, DrawnRect};
use super::layout::{BENCH_MIN_WIDTH, Frame, Layout, SHADOW_BELOW};
use super::panels::OpenPanel;
use super::placement::{self, Room, SHADOW_MARGIN};

/// A rectangle in screen pixels, top-left origin, right and bottom exclusive,
/// matching Win32's `RECT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub(super) const fn width(self) -> i32 {
        self.right - self.left
    }

    pub(super) const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub monitor: ScreenRect,
    pub scale: f64,
    pub layout: Layout,
    pub closed: Frame,
    pub visible: Frame,
}

impl Place {
    pub(super) fn keeps_panel(self, before: Option<Self>, shown: bool) -> bool {
        shown && before == Some(self)
    }

    pub(super) fn refit(self, room: Room, open: &OpenPanel, rows: usize) -> (Frame, OpenPanel) {
        let (frame, detail) = placement::fitted_frame(
            self.closed,
            self.visible,
            room,
            open.id,
            open.session,
            rows,
            Some(open.height),
            true,
        );
        (
            frame,
            OpenPanel {
                overview: open.overview.clone(),
                ..detail
            },
        )
    }
}

/// The monitor edge a bar's strip sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

pub(super) fn strip_for(
    layout: Layout,
    window: ScreenRect,
    clear: ScreenRect,
    scale: f64,
    gap: f64,
) -> Option<(Edge, i32)> {
    #[allow(clippy::cast_possible_truncation)]
    let gap = (gap * scale).round() as i32;
    match layout {
        Layout::RailLeft => Some((Edge::Left, window.right - clear.left + gap)),
        Layout::RailRight => Some((Edge::Right, clear.right - window.left + gap)),
        // A bottom bar keeps its shadow room above its row. Its window
        // already sits above the taskbar, so the strip is only the row.
        Layout::Bottom => {
            #[allow(clippy::cast_possible_truncation)]
            let room = ((SHADOW_BELOW * scale).round() as i32).min(window.height());
            Some((Edge::Bottom, window.height() - room + gap))
        }
        _ => {
            let room = if layout == Layout::Capsules {
                // A shadow is a few dozen pixels, far inside i32.
                #[allow(clippy::cast_possible_truncation)]
                let room = (SHADOW_BELOW * scale).round() as i32;
                room.min(window.height())
            } else {
                0
            };
            Some((Edge::Top, window.bottom - room - clear.top + gap))
        }
    }
    .filter(|(_, thickness)| *thickness > 0)
}

/// Whether `point`, relative to a bar window, lands on a part of the bar
/// that takes clicks.
pub(super) fn inside_hits((x, y): (i32, i32), hits: &[ScreenRect]) -> bool {
    hits.iter()
        .any(|hit| x >= hit.left && x < hit.right && y >= hit.top && y < hit.bottom)
}

/// Narrows the bar row's hit area to the parts of a bar the page drew, such
/// as a pill, three islands or a rail's capsules, so a click in the empty row
/// beside or between them reaches the window beneath. Each part is a span
/// along the bar in points: `(left, right)` from the window's left edge, or
/// `(top, bottom)` from its top edge when `vertical`, on a side rail. No
/// parts leaves the row as it is.
pub(super) fn part_hits(
    mut rects: Vec<ScreenRect>,
    parts: &[(f64, f64)],
    scale: f64,
    vertical: bool,
) -> Vec<ScreenRect> {
    #[allow(clippy::cast_possible_truncation)]
    let px = |value: f64| (value * scale).round() as i32;
    if parts.is_empty() || rects.is_empty() {
        return rects;
    }
    let row = rects.remove(0);
    let drawn = parts
        .iter()
        .map(|&(start, end)| {
            if vertical {
                ScreenRect {
                    top: px(start).max(row.top),
                    bottom: px(end).min(row.bottom),
                    ..row
                }
            } else {
                ScreenRect {
                    left: px(start).max(row.left),
                    right: px(end).min(row.right),
                    ..row
                }
            }
        })
        .filter(|part| part.right > part.left && part.bottom > part.top);
    drawn.chain(rects).collect()
}

pub(super) type NoticeCard = (f64, f64, f64, f64);

pub(super) fn notice_area(
    (left, top, right, bottom): NoticeCard,
    window: ScreenRect,
    scale: f64,
) -> ScreenRect {
    #[allow(clippy::cast_possible_truncation)]
    let px = |value: f64, room: i32| (value * scale).round().clamp(0.0, f64::from(room)) as i32;
    ScreenRect {
        left: px(left, window.width()),
        top: px(top, window.height()),
        right: px(right, window.width()),
        bottom: px(bottom, window.height()),
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn resting_hits(
    layout: Layout,
    window: ScreenRect,
    closed: ScreenRect,
    parts: &[(f64, f64)],
    bench: bool,
    notice: Option<NoticeCard>,
) -> Vec<ScreenRect> {
    let row =
        hit_rects(layout, window, closed, 1.0, None, None, bench).unwrap_or_else(|| vec![window]);
    let mut hits = part_hits(row, parts, 1.0, layout.is_rail());
    hits.extend(notice.map(|card| notice_area(card, window, 1.0)));
    hits
}

pub(super) fn island_hits(
    layout: Layout,
    window: ScreenRect,
    closed: ScreenRect,
    scale: f64,
    parts: &[(f64, f64)],
    drawn: &[DrawnRect],
) -> Vec<ScreenRect> {
    #[allow(clippy::cast_possible_truncation)]
    let px = |value: f64| (value * scale).round() as i32;
    let (width, height) = (window.width(), window.height());
    let rect = |left: i32, top: i32, right: i32, bottom: i32| ScreenRect {
        left: left.clamp(0, width),
        top: top.clamp(0, height),
        right: right.clamp(0, width),
        bottom: bottom.clamp(0, height),
    };
    let room = if matches!(layout, Layout::Capsules | Layout::Bottom) {
        px(SHADOW_BELOW).min(closed.height())
    } else {
        0
    };
    let row = match layout {
        Layout::RailLeft => rect(0, 0, closed.width(), height),
        Layout::RailRight => rect(width - closed.width(), 0, width, height),
        Layout::Bottom => rect(0, height - (closed.height() - room), width, height),
        _ => rect(0, 0, width, closed.height() - room),
    };
    let drawn = drawn.iter().map(|part| {
        rect(
            px(part.x),
            px(part.y),
            px(part.x + part.width),
            px(part.y + part.height),
        )
    });
    part_hits(vec![row], parts, scale, layout.is_rail())
        .into_iter()
        .chain(drawn)
        .filter(|hit| hit.right > hit.left && hit.bottom > hit.top)
        .collect()
}

pub(super) fn island_open_hits(
    layout: Layout,
    window: ScreenRect,
    closed: ScreenRect,
    scale: f64,
    panel: &OpenPanel,
    parts: &[(f64, f64)],
    drawn: Option<&Drawn>,
) -> Vec<ScreenRect> {
    let rects = drawn.map_or(&[][..], |drawn| &drawn.rects[..]);
    let mut hits = island_hits(layout, window, closed, scale, parts, rects);
    if drawn.is_none_or(|drawn| drawn.session != panel.session) {
        let card =
            hit_rects(layout, window, closed, scale, Some(panel), None, false).unwrap_or_default();
        hits.extend(card.into_iter().skip(1));
    }
    hits
}

/// Whether a bar in `layout` lets the page narrow its row to the parts it
/// drew: a row along the top or bottom, or a rail.
pub(super) const fn narrows_to_parts(layout: Layout) -> bool {
    matches!(
        layout,
        Layout::Capsules | Layout::Bottom | Layout::RailLeft | Layout::RailRight
    )
}

/// The window style a bar keeps: every caption, frame and system-menu bit
/// removed, so Windows never draws a title strip over it, and a popup.
pub(super) const fn bar_style(style: u32) -> u32 {
    const CHROME: u32 = 0x00C0_0000 // WS_CAPTION
        | 0x0008_0000 // WS_SYSMENU
        | 0x0004_0000 // WS_THICKFRAME
        | 0x0002_0000 // WS_MINIMIZEBOX
        | 0x0001_0000 // WS_MAXIMIZEBOX
        | 0x0080_0000 // WS_BORDER
        | 0x0040_0000; // WS_DLGFRAME
    (style & !CHROME) | 0x8000_0000 // WS_POPUP
}

/// The strip a bar on `edge` asks the shell for: `thickness` pixels along
/// that edge of its monitor.
pub(super) const fn request_edge(monitor: ScreenRect, edge: Edge, thickness: i32) -> ScreenRect {
    match edge {
        Edge::Top => request(monitor, thickness),
        Edge::Bottom => ScreenRect {
            top: monitor.bottom - thickness,
            ..monitor
        },
        Edge::Left => ScreenRect {
            right: monitor.left + thickness,
            ..monitor
        },
        Edge::Right => ScreenRect {
            left: monitor.right - thickness,
            ..monitor
        },
    }
}

/// The final strip on `edge` once the shell has answered, kept inside the
/// monitor at the bar's own thickness.
pub(super) fn settle_edge(
    monitor: ScreenRect,
    edge: Edge,
    answer: ScreenRect,
    thickness: i32,
) -> ScreenRect {
    let top = answer.top.clamp(monitor.top, monitor.bottom);
    let bottom = answer.bottom.clamp(top, monitor.bottom);
    match edge {
        Edge::Top => settle(monitor, answer, thickness),
        // Above the taskbar when the shell moved the strip up for it.
        Edge::Bottom => {
            let bottom = answer.bottom.clamp(monitor.top, monitor.bottom);
            ScreenRect {
                left: monitor.left,
                top: (bottom - thickness).max(monitor.top),
                right: monitor.right,
                bottom,
            }
        }
        Edge::Left => {
            let left = answer.left.clamp(monitor.left, monitor.right);
            ScreenRect {
                left,
                top,
                right: (left + thickness).min(monitor.right),
                bottom,
            }
        }
        Edge::Right => {
            let right = answer.right.clamp(monitor.left, monitor.right);
            ScreenRect {
                left: (right - thickness).max(monitor.left),
                top,
                right,
                bottom,
            }
        }
    }
}

pub(super) const fn shift(clear: ScreenRect, edge: Edge, strip: ScreenRect) -> (i32, i32) {
    match edge {
        Edge::Top => (0, strip.top - clear.top),
        Edge::Bottom => (0, strip.bottom - clear.bottom),
        Edge::Left => (strip.left - clear.left, 0),
        Edge::Right => (strip.right - clear.right, 0),
    }
}

/// The parts of a bar window that take clicks, relative to the window:
/// the bar row or rail, an open panel's card with its shadow, and Bench
/// progress while it shows. Everything else, such as the Capsules shadow
/// room, the space beside a card or below a layout notice, lets clicks reach
/// the windows beneath, as macOS does. `closed` is the size of the window
/// with nothing open. `None` means the whole window takes clicks.
pub(super) fn hit_rects(
    layout: Layout,
    window: ScreenRect,
    closed: ScreenRect,
    scale: f64,
    panel: Option<&OpenPanel>,
    card_start: Option<f64>,
    bench: bool,
) -> Option<Vec<ScreenRect>> {
    #[allow(clippy::cast_possible_truncation)]
    let px = |value: f64| (value * scale).round() as i32;
    let (width, height) = (window.width(), window.height());
    let rect = |left: i32, top: i32, right: i32, bottom: i32| ScreenRect {
        left: left.clamp(0, width),
        top: top.clamp(0, height),
        right: right.clamp(0, width),
        bottom: bottom.clamp(0, height),
    };
    // The page places the card under its widget and reports where; until
    // then the card may sit anywhere from its inset to its last start.
    let span = |panel: &OpenPanel| {
        card_start.map_or((panel.inset, panel.last_start), |start| (start, start))
    };
    if layout.is_rail() {
        let panel = panel?;
        let rail = closed.width().min(width);
        let (first, last) = span(panel);
        let (top, bottom) = (
            px(first) - px(SHADOW_MARGIN),
            px(last + panel.height) + px(SHADOW_MARGIN),
        );
        return Some(if layout == Layout::RailLeft {
            vec![rect(0, 0, rail, height), rect(rail, top, width, bottom)]
        } else {
            vec![
                rect(width - rail, 0, width, height),
                rect(0, top, width - rail, bottom),
            ]
        });
    }
    if layout == Layout::Bottom {
        // The row sits on the window's bottom edge and a panel opens above it.
        let row = (closed.height() - px(SHADOW_BELOW).min(closed.height())).clamp(0, height);
        let above = height - row;
        let mut rects = vec![rect(0, above, width, height)];
        if let Some(panel) = panel {
            let (first, last) = span(panel);
            rects.push(rect(
                px(first) - px(SHADOW_MARGIN),
                0,
                px(last + panel.width) + px(SHADOW_MARGIN),
                above,
            ));
        } else if bench {
            let band = px(BENCH_MIN_WIDTH + 2.0 * SHADOW_MARGIN).min(width);
            let left = (width - band) / 2;
            rects.push(rect(left, 0, left + band, above));
        }
        return Some(rects);
    }
    let room = if layout == Layout::Capsules {
        px(SHADOW_BELOW).min(closed.height())
    } else {
        0
    };
    let row = (closed.height() - room).clamp(0, height);
    let mut rects = vec![rect(0, 0, width, row)];
    if let Some(panel) = panel {
        let (first, last) = span(panel);
        rects.push(rect(
            px(first) - px(SHADOW_MARGIN),
            row,
            px(last + panel.width) + px(SHADOW_MARGIN),
            height,
        ));
    } else if bench {
        let band = px(BENCH_MIN_WIDTH + 2.0 * SHADOW_MARGIN).min(width);
        let left = (width - band) / 2;
        rects.push(rect(left, row, left + band, height));
    }
    Some(rects)
}

/// The strip a bar asks the shell for: the full width of its monitor, at the
/// top, `pixels` tall.
pub(super) const fn request(monitor: ScreenRect, pixels: i32) -> ScreenRect {
    ScreenRect {
        left: monitor.left,
        top: monitor.top,
        right: monitor.right,
        bottom: monitor.top + pixels,
    }
}

/// The bar's final strip once the shell has answered a request. The shell
/// may move the top edge down below a taskbar or another app bar; the bar
/// keeps its own height from there and stays inside the monitor.
pub(super) fn settle(monitor: ScreenRect, answer: ScreenRect, pixels: i32) -> ScreenRect {
    let top = answer.top.clamp(monitor.top, monitor.bottom);
    let bottom = (top + pixels).min(monitor.bottom);
    ScreenRect {
        left: answer.left.max(monitor.left),
        top,
        right: answer.right.min(monitor.right),
        bottom,
    }
}

/// The work area as it would be without Nimble's own strips, which the
/// shell has already taken from it. A bar placed against the plain work area
/// would sit below its own strip and push itself down on every pass.
pub(super) fn without_own(monitor: ScreenRect, work: ScreenRect, own: &[ScreenRect]) -> ScreenRect {
    let mut area = work;
    loop {
        let before = area;
        for strip in own {
            let across = strip.left < monitor.right && strip.right > monitor.left;
            let down = strip.top < monitor.bottom && strip.bottom > monitor.top;
            if across && strip.top < area.top && strip.bottom == area.top {
                area.top = strip.top.max(monitor.top);
            }
            if across && strip.bottom > area.bottom && strip.top == area.bottom {
                area.bottom = strip.bottom.min(monitor.bottom);
            }
            if down && strip.left < area.left && strip.right == area.left {
                area.left = strip.left.max(monitor.left);
            }
            if down && strip.right > area.right && strip.left == area.right {
                area.right = strip.right.min(monitor.right);
            }
        }
        if area == before {
            return area;
        }
    }
}

pub(super) const fn area_for_bar(monitor: ScreenRect, clear: ScreenRect) -> ScreenRect {
    ScreenRect {
        bottom: monitor.bottom,
        ..clear
    }
}

pub(super) trait Shell {
    fn forgot(&self) -> bool;
    fn add(&mut self) -> bool;
    fn query(&mut self, edge: Edge, strip: ScreenRect) -> ScreenRect;
    fn set(&mut self, edge: Edge, strip: ScreenRect);
    fn remove(&mut self);
}

pub(super) fn hold(
    shell: &mut impl Shell,
    monitor: ScreenRect,
    wanted: Option<(Edge, i32)>,
    mut held: Option<(Edge, ScreenRect)>,
) -> Option<(Edge, ScreenRect)> {
    let moves = |edge: Edge| wanted.is_none_or(|(next, _)| next != edge);
    if held.is_some_and(|(edge, _)| moves(edge) || shell.forgot()) {
        shell.remove();
        held = None;
    }
    let (edge, thickness) = wanted?;
    if held.is_none() && !shell.add() {
        return None;
    }
    let answer = shell.query(edge, request_edge(monitor, edge, thickness));
    let strip = settle_edge(monitor, edge, answer, thickness);
    if held != Some((edge, strip)) {
        shell.set(edge, strip);
    }
    Some((edge, strip))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    pub window: isize,
    pub frame: ScreenRect,
    pub seen: ScreenRect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pushed {
    window: isize,
    from: ScreenRect,
    to: ScreenRect,
}

#[derive(Debug, Default)]
pub(super) struct Displaced {
    pushed: Vec<Pushed>,
    returning: Vec<Pushed>,
}

impl Displaced {
    pub(super) fn reserve(&mut self, windows: &[Placed], work: ScreenRect) {
        let at = |list: &[Pushed], placed: &Placed| {
            list.iter()
                .find(|moved| moved.window == placed.window && moved.to == placed.frame)
                .map(|moved| moved.from)
        };
        self.pushed = windows
            .iter()
            .filter_map(|placed| {
                let returning = at(&self.returning, placed);
                let start = returning.unwrap_or(placed.frame);
                let from = at(&self.pushed, placed).unwrap_or(start);
                let to = fitted(placed, start, work);
                (to != from).then_some(Pushed {
                    window: placed.window,
                    from,
                    to,
                })
            })
            .collect();
        self.returning.clear();
    }

    pub(super) fn release(
        &mut self,
        now: impl Fn(isize) -> Option<ScreenRect>,
    ) -> Vec<(isize, ScreenRect)> {
        self.returning = std::mem::take(&mut self.pushed);
        self.returning
            .retain(|moved| now(moved.window) == Some(moved.to));
        self.returning
            .iter()
            .map(|moved| (moved.window, moved.from))
            .collect()
    }
}

fn fitted(placed: &Placed, start: ScreenRect, work: ScreenRect) -> ScreenRect {
    let (frame, seen) = (placed.frame, placed.seen);
    let (left, right) = fit_span(
        start.left + seen.left - frame.left,
        start.right + seen.right - frame.right,
        (work.left, work.right),
    );
    let (top, bottom) = fit_span(
        start.top + seen.top - frame.top,
        start.bottom + seen.bottom - frame.bottom,
        (work.top, work.bottom),
    );
    ScreenRect {
        left: left + frame.left - seen.left,
        top: top + frame.top - seen.top,
        right: right + frame.right - seen.right,
        bottom: bottom + frame.bottom - seen.bottom,
    }
}

fn fit_span(start: i32, end: i32, (low, high): (i32, i32)) -> (i32, i32) {
    let length = (end - start).min(high - low);
    let start = start.min(high - length).max(low);
    (start, start + length)
}

pub(super) fn beside(clear: ScreenRect, edge: Edge, strip: ScreenRect) -> ScreenRect {
    let mut work = clear;
    match edge {
        Edge::Top => work.top = work.top.max(strip.bottom),
        Edge::Bottom => work.bottom = work.bottom.min(strip.top),
        Edge::Left => work.left = work.left.max(strip.right),
        Edge::Right => work.right = work.right.min(strip.left),
    }
    work
}

/// Windows the shell draws itself: the desktop, taskbars, the taskbar's
/// thumbnail previews, Start, Task View and the notification area.
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "TaskListThumbnailWnd",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "NotifyIconOverflowWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
];

/// Whether the front window is part of the shell rather than an app: one of
/// the shell's own classes, or a tool window such as a taskbar preview,
/// which never has a taskbar button and so is never a fullscreen app.
pub(super) fn is_shell_window(class: &str, tool_window: bool) -> bool {
    tool_window || SHELL_CLASSES.contains(&class)
}

pub(super) const CORE_WINDOW: &str = "Windows.UI.Core.CoreWindow";

pub(super) fn is_app_core_window(class: &str, executable: Option<&str>) -> bool {
    class == CORE_WINDOW
        && executable.is_some_and(|path| !path.to_ascii_lowercase().contains("\\windows\\"))
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AppWindow {
    pub monitor: ScreenRect,
    pub frame: ScreenRect,
    pub topmost: bool,
    pub titled_and_maximised: bool,
}

pub(super) const fn is_titled_and_maximised(style: u32) -> bool {
    const WS_MAXIMIZE: u32 = 0x0100_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const BOTH: u32 = WS_MAXIMIZE | WS_CAPTION;
    style & BOTH == BOTH
}

const fn overhangs_every_edge(window: ScreenRect, monitor: ScreenRect) -> bool {
    window.left < monitor.left
        && window.top < monitor.top
        && window.right > monitor.right
        && window.bottom > monitor.bottom
}

fn is_fullscreen_app(window: &AppWindow) -> bool {
    let only_maximised =
        window.titled_and_maximised && overhangs_every_edge(window.frame, window.monitor);
    !only_maximised && is_fullscreen(window.frame, window.monitor, false)
}

pub(super) fn with_store_apps(listed: Vec<isize>, frames: Vec<isize>) -> Vec<isize> {
    let mut windows: Vec<isize> = frames
        .into_iter()
        .filter(|frame| !listed.contains(frame))
        .collect();
    windows.extend(listed);
    windows
}

pub(super) fn covered(monitor: ScreenRect, front_to_back: &[AppWindow]) -> bool {
    front_to_back
        .iter()
        .filter(|window| window.monitor == monitor)
        .map(|window| (window, is_fullscreen_app(window)))
        .find(|(window, full)| *full || !window.topmost)
        .is_some_and(|(_, full)| full)
}

/// Whether the front window fills its monitor the way fullscreen games,
/// videos and presentations do, so the bar steps out of the way. The desktop
/// and the shell's own windows also cover the monitor but are never
/// fullscreen apps.
pub(super) fn is_fullscreen(window: ScreenRect, monitor: ScreenRect, shell_window: bool) -> bool {
    !shell_window
        && window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom
}

/// Whether the work area still has a strip taken from the top that no
/// running bar asked for: what Explorer can keep after Nimble is killed,
/// until another app bar changes. `bars` are the strips this Nimble holds.
///
/// Pass `taskbar` only when the taskbar sits at the top and reserves space;
/// an auto-hide taskbar reserves none, so it is passed as `None`. The band
/// between the monitor top and the work area top counts as explained only
/// when the strips cover all of it together; overlapping strips count once.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn leftover_reservation(
    monitor: ScreenRect,
    work: ScreenRect,
    taskbar: Option<ScreenRect>,
    bars: &[ScreenRect],
) -> bool {
    if work.top <= monitor.top {
        return false;
    }
    let mut spans: Vec<(i32, i32)> = taskbar
        .into_iter()
        .chain(bars.iter().copied())
        .map(|strip| (strip.top.max(monitor.top), strip.bottom.min(work.top)))
        .filter(|(top, bottom)| top < bottom)
        .collect();
    spans.sort_unstable();
    let mut covered = monitor.top;
    for (top, bottom) in spans {
        if top > covered {
            return true;
        }
        covered = covered.max(bottom);
    }
    covered < work.top
}

#[cfg(test)]
mod tests {
    use super::super::layout::{Rail, fit_rail, geometry_with_row};
    use super::super::overview::Overview;
    use super::super::panels::PanelId;
    use super::super::screens;
    use super::super::settings::BarSettings;
    use super::super::window::DisplayArea;
    use super::*;

    const MONITOR: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1440,
    };

    const SECOND: ScreenRect = ScreenRect {
        left: 2560,
        top: -200,
        right: 4480,
        bottom: 880,
    };

    fn window(top: i32, bottom: i32) -> ScreenRect {
        ScreenRect {
            top,
            bottom,
            ..MONITOR
        }
    }

    #[test]
    fn a_video_stays_uncovered_while_another_display_has_the_focus() {
        let app = |monitor: ScreenRect, frame: ScreenRect, topmost| AppWindow {
            monitor,
            frame,
            topmost,
            titled_and_maximised: false,
        };
        let small = ScreenRect {
            right: SECOND.left + 400,
            bottom: SECOND.top + 300,
            ..SECOND
        };
        let editor = app(MONITOR, window(48, 1400), false);
        let video = app(SECOND, SECOND, false);
        assert!(covered(SECOND, &[editor, video]));
        assert!(!covered(MONITOR, &[editor, video]));
        assert!(!covered(SECOND, &[app(SECOND, small, false), video]));
        assert!(
            covered(SECOND, &[app(SECOND, small, true), video]),
            "a floating player on top"
        );
        assert!(!covered(SECOND, &[]));
    }

    const ORDINARY: u32 = 0x14CF_0000;
    const MAXIMISED: u32 = ORDINARY | 0x0100_0000;
    const BORDERLESS: u32 = 0x9400_0000;
    const BORDERLESS_MAXIMISED: u32 = BORDERLESS | 0x0100_0000;

    fn styled(monitor: ScreenRect, overhang: i32, style: u32) -> AppWindow {
        AppWindow {
            monitor,
            frame: ScreenRect {
                left: monitor.left - overhang,
                top: monitor.top - overhang,
                right: monitor.right + overhang,
                bottom: monitor.bottom + overhang,
            },
            topmost: false,
            titled_and_maximised: is_titled_and_maximised(style),
        }
    }

    #[test]
    fn a_maximised_window_never_counts_as_fullscreen_where_no_space_is_reserved() {
        for monitor in [MONITOR, SECOND] {
            for overhang in [1, 7, 8, 12, 16] {
                assert!(
                    !covered(monitor, &[styled(monitor, overhang, MAXIMISED)]),
                    "{overhang} pixels past {monitor:?}"
                );
            }
        }
        let video = styled(SECOND, 0, BORDERLESS);
        let browser = styled(SECOND, 8, MAXIMISED);
        assert!(!covered(SECOND, &[browser, video]));
        assert!(covered(SECOND, &[video, browser]));
    }

    #[test]
    fn a_fullscreen_window_covers_its_display_whatever_its_style_says() {
        for monitor in [MONITOR, SECOND] {
            for (overhang, style, app) in [
                (0, BORDERLESS, "a game or video"),
                (8, BORDERLESS, "a borderless window past every edge"),
                (0, BORDERLESS_MAXIMISED, "a browser kept maximised in F11"),
                (8, BORDERLESS_MAXIMISED, "a borderless maximised window"),
                (0, MAXIMISED, "an app that keeps its title bar style"),
                (8, ORDINARY, "a titled window that is not maximised"),
            ] {
                assert!(
                    covered(monitor, &[styled(monitor, overhang, style)]),
                    "{app} on {monitor:?}"
                );
            }
        }
    }

    fn bar_window(height: i32) -> ScreenRect {
        ScreenRect {
            left: 0,
            top: 0,
            right: 1512,
            bottom: height,
        }
    }

    #[test]
    fn clicks_in_the_shadow_above_a_bottom_bar_reach_the_window_there() {
        let closed = bar_window(28 + 24);
        let hits = resting_hits(Layout::Bottom, closed, closed, &[], false, None);
        for y in [0, 12, 23] {
            assert!(!inside_hits((700, y), &hits), "{y} points down");
        }
        assert!(inside_hits((700, 24), &hits));
        assert!(inside_hits((700, 51), &hits));

        let grown = bar_window(214);
        let notice = Some((640.0, 144.0, 872.0, 180.0));
        let hits = resting_hits(Layout::Bottom, grown, closed, &[], false, notice);
        assert!(!inside_hits((700, 100), &hits), "above the notice");
        assert!(!inside_hits((300, 160), &hits), "beside the notice");
        assert!(inside_hits((700, 160), &hits), "on the notice");
        assert!(inside_hits((300, 200), &hits), "on the bar");
    }

    #[test]
    fn a_notice_under_the_bar_takes_clicks_and_the_room_round_it_does_not() {
        let grown = bar_window(214);
        for (layout, closed) in [
            (Layout::Capsules, bar_window(42 + 24)),
            (Layout::Full, bar_window(42)),
        ] {
            let notice = Some((640.0, 42.0, 872.0, 78.0));
            let hits = resting_hits(layout, grown, closed, &[(400.0, 1100.0)], false, notice);
            for y in [43, 54, 66, 77] {
                assert!(inside_hits((756, y), &hits), "{layout:?} {y} points down");
            }
            assert!(!inside_hits((756, 90), &hits), "{layout:?} below it");
            assert!(!inside_hits((600, 60), &hits), "{layout:?} beside it");
            assert!(inside_hits((500, 20), &hits), "{layout:?} on the bar");
            assert!(!inside_hits((200, 20), &hits), "{layout:?} beside the bar");
        }
    }

    #[test]
    fn a_bench_card_takes_clicks_only_in_its_own_band() {
        let grown = bar_window(214);
        for (layout, room, row) in [
            (Layout::Capsules, 24, 20),
            (Layout::Full, 0, 20),
            (Layout::Bottom, 24, 200),
        ] {
            let hits = resting_hits(layout, grown, bar_window(42 + room), &[], true, None);
            assert!(inside_hits((756, 100), &hits), "{layout:?} on the card");
            assert!(inside_hits((100, row), &hits), "{layout:?} on the bar");
            for x in [100, 1400] {
                assert!(!inside_hits((x, 100), &hits), "{layout:?} beside the card");
            }
        }
    }

    #[test]
    fn a_resting_rail_takes_clicks_only_on_its_drawn_parts() {
        let rail = ScreenRect {
            left: 0,
            top: 0,
            right: 48,
            bottom: 900,
        };
        let all = resting_hits(Layout::RailLeft, rail, rail, &[], false, None);
        assert!(inside_hits((20, 450), &all));
        let parts = [(100.0, 300.0)];
        let hits = resting_hits(Layout::RailLeft, rail, rail, &parts, false, None);
        assert!(inside_hits((20, 200), &hits));
        assert!(!inside_hits((20, 450), &hits));
    }

    #[test]
    fn clicks_beside_a_pill_or_between_islands_reach_the_window_beneath() {
        let closed = ScreenRect {
            right: 2560,
            ..bar_window(46 + 24)
        };
        let hits = |parts: &[(f64, f64)]| {
            resting_hits(Layout::Capsules, closed, closed, parts, false, None)
        };
        let pill = hits(&[(1080.0, 1480.0)]);
        assert!(!inside_hits((300, 20), &pill), "beside the pill");
        assert!(inside_hits((1200, 20), &pill), "on the pill");
        assert!(!inside_hits((1200, 50), &pill), "in its shadow room");
        let islands = hits(&[(8.0, 380.0), (1180.0, 1380.0), (2200.0, 2552.0)]);
        assert!(!inside_hits((900, 20), &islands), "between islands");
        assert!(inside_hits((2300, 20), &islands));
        assert!(inside_hits((300, 20), &hits(&[])), "no parts");
    }

    #[test]
    fn clicks_beside_an_islands_drawn_shape_reach_the_window_beneath() {
        let open = ScreenRect {
            left: 0,
            top: 0,
            right: 1512,
            bottom: 32 + 640 + 24,
        };
        let closed = ScreenRect {
            bottom: 32 + 24,
            ..open
        };
        let body = [
            DrawnRect {
                x: 546.0,
                y: 32.0,
                width: 400.0,
                height: 300.0,
            },
            DrawnRect {
                x: 532.0,
                y: 32.0,
                width: 428.0,
                height: 14.0,
            },
        ];
        let hits = island_hits(
            Layout::Capsules,
            open,
            closed,
            1.0,
            &[(400.0, 1100.0)],
            &body,
        );
        assert!(inside_hits((700, 200), &hits), "inside the body");
        assert!(inside_hits((538, 40), &hits), "in a fillet");
        assert!(!inside_hits((530, 60), &hits), "the shadow beside the body");
        assert!(
            !inside_hits((530, 200), &hits),
            "beside the body, farther down"
        );
        assert!(
            !inside_hits((700, 500), &hits),
            "below the body, in room the window kept"
        );
        assert!(inside_hits((840, 20), &hits), "the island's row");
        assert!(!inside_hits((300, 20), &hits), "beside the island");
        let doubled = island_hits(
            Layout::Capsules,
            ScreenRect {
                right: 3024,
                bottom: 1392,
                ..open
            },
            ScreenRect {
                right: 3024,
                bottom: 112,
                ..open
            },
            2.0,
            &[],
            &body,
        );
        assert!(inside_hits((1400, 400), &doubled));
        assert!(!inside_hits((1060, 400), &doubled));

        let left = ScreenRect {
            right: 44 + 380 + 24,
            bottom: 900,
            ..open
        };
        let rail = ScreenRect { right: 44, ..left };
        let card = [DrawnRect {
            x: 44.0,
            y: 300.0,
            width: 380.0,
            height: 245.0,
        }];
        let hits = island_hits(Layout::RailLeft, left, rail, 1.0, &[], &card);
        assert!(inside_hits((20, 10), &hits));
        assert!(inside_hits((200, 400), &hits));
        assert!(!inside_hits((200, 200), &hits), "above the body on a rail");
        let bottom = island_hits(Layout::Bottom, open, closed, 1.0, &[], &[]);
        assert_eq!(bottom.len(), 1);
        assert_eq!(bottom[0].top, open.bottom - 32);
    }

    #[test]
    fn a_switching_island_keeps_its_outgoing_details_drawn_until_the_page_reports_the_new_ones() {
        let window = ScreenRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 42 + 600 + 24,
        };
        let closed = ScreenRect {
            bottom: 42 + 24,
            ..window
        };
        let overview = Drawn {
            session: 1,
            rects: vec![DrawnRect {
                x: 600.0,
                y: 42.0,
                width: 720.0,
                height: 600.0,
            }],
        };
        let clock = OpenPanel {
            id: super::super::panels::PanelId::Clock,
            session: 2,
            width: 312.0,
            height: 360.0,
            inset: SHADOW_MARGIN,
            last_start: 1920.0 - SHADOW_MARGIN - 312.0,
            overview: None,
        };
        let midway = island_open_hits(
            Layout::Capsules,
            window,
            closed,
            1.0,
            &clock,
            &[],
            Some(&overview),
        );
        assert!(
            inside_hits((610, 600), &midway),
            "the outgoing Overview's corner still draws"
        );
        assert!(
            inside_hits((960, 100), &midway),
            "and so does the incoming Clock"
        );
        let settled = Drawn {
            session: 2,
            rects: vec![DrawnRect {
                x: 804.0,
                y: 42.0,
                width: 312.0,
                height: 360.0,
            }],
        };
        let after = island_open_hits(
            Layout::Capsules,
            window,
            closed,
            1.0,
            &clock,
            &[],
            Some(&settled),
        );
        assert!(!inside_hits((610, 600), &after));
        assert!(
            !inside_hits((790, 100), &after),
            "no shadow room beside the Clock"
        );
        assert!(inside_hits((960, 100), &after));
    }

    #[test]
    fn a_store_app_windows_leaves_out_of_its_list_still_covers_its_display() {
        const STORE_APP: u32 = 0x940B_0000;
        let (editor, maximised, full) = (1, 2, 3);
        let window = |handle: isize| match handle {
            1 => styled(MONITOR, -200, ORDINARY),
            2 => styled(MONITOR, 8, MAXIMISED),
            _ => AppWindow {
                topmost: true,
                ..styled(MONITOR, 0, STORE_APP)
            },
        };
        let covers = |listed: &[isize], frames: &[isize]| {
            let windows: Vec<AppWindow> = with_store_apps(listed.to_vec(), frames.to_vec())
                .into_iter()
                .map(window)
                .collect();
            covered(MONITOR, &windows)
        };
        assert!(covers(&[editor, maximised], &[full, maximised]));
        assert!(!covers(&[editor, maximised], &[maximised]));
        assert!(!covers(&[maximised, editor], &[maximised]));
        assert_eq!(with_store_apps(vec![1, 2], vec![2, 3]), [3, 1, 2]);
    }

    #[test]
    fn a_store_app_can_fill_the_screen_but_start_cannot() {
        let start = r"C:\Windows\SystemApps\StartMenu\StartMenuExperienceHost.exe";
        let game = r"C:\Program Files\WindowsApps\Game\game.exe";
        assert!(is_app_core_window(CORE_WINDOW, Some(game)));
        assert!(!is_app_core_window(CORE_WINDOW, Some(start)));
        assert!(!is_app_core_window(CORE_WINDOW, None));
        assert!(!is_app_core_window("Progman", Some(game)));
    }

    #[test]
    fn each_layout_reserves_only_its_own_edge() {
        assert_eq!(
            strip_for(Layout::Full, window(0, 48), MONITOR, 1.5, 0.0),
            Some((Edge::Top, 48))
        );
        assert_eq!(
            strip_for(Layout::Full, window(0, 48), MONITOR, 1.5, 8.0),
            Some((Edge::Top, 60)),
            "a theme file's gap"
        );
        // The Capsules window keeps 24pt of shadow room below its row.
        assert_eq!(
            strip_for(Layout::Capsules, window(0, 102), MONITOR, 1.5, 0.0),
            Some((Edge::Top, 66))
        );
        let rail = ScreenRect {
            left: 0,
            top: 0,
            right: 72,
            bottom: 1440,
        };
        assert_eq!(
            strip_for(Layout::RailLeft, rail, MONITOR, 1.5, 0.0),
            Some((Edge::Left, 72))
        );
        let right = ScreenRect {
            left: 2488,
            right: 2560,
            ..rail
        };
        assert_eq!(
            strip_for(Layout::RailRight, right, MONITOR, 1.5, 0.0),
            Some((Edge::Right, 72))
        );
        let bottom = ScreenRect {
            top: MONITOR.bottom - 102,
            bottom: MONITOR.bottom,
            ..MONITOR
        };
        assert_eq!(
            strip_for(Layout::Bottom, bottom, MONITOR, 1.5, 0.0),
            Some((Edge::Bottom, 66))
        );
        let asked = request_edge(MONITOR, Edge::Bottom, 66);
        assert_eq!(asked.top, MONITOR.bottom - 66);
        // The shell moves the strip above a 48-pixel taskbar.
        let answer = ScreenRect {
            top: asked.top - 48,
            bottom: MONITOR.bottom - 48,
            ..asked
        };
        let strip = settle_edge(MONITOR, Edge::Bottom, answer, 66);
        assert_eq!(
            (strip.top, strip.bottom),
            (MONITOR.bottom - 114, MONITOR.bottom - 48)
        );
        assert_eq!(shift(bottom, Edge::Bottom, strip), (0, -48));
    }

    #[test]
    fn a_press_counts_as_away_only_outside_the_bar_s_hit_areas() {
        let hits = [
            ScreenRect {
                left: 0,
                top: 0,
                right: 1024,
                bottom: 32,
            },
            ScreenRect {
                left: 700,
                top: 32,
                right: 1024,
                bottom: 340,
            },
        ];
        assert!(inside_hits((10, 10), &hits));
        assert!(inside_hits((800, 200), &hits));
        assert!(!inside_hits((100, 200), &hits));
        assert!(!inside_hits((1024, 10), &hits));
        assert!(!inside_hits((10, 10), &[]));
    }

    #[test]
    fn a_pill_or_islands_take_clicks_only_where_drawn_and_the_row_beside_them_lets_them_through() {
        // A 2560-point top row, 46 points tall, with an open panel's card below it.
        let row = ScreenRect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 46,
        };
        let card = ScreenRect {
            left: 1100,
            top: 46,
            right: 1460,
            bottom: 400,
        };
        let pill = part_hits(vec![row, card], &[(1080.0, 1480.0)], 1.0, false);
        assert_eq!(
            pill,
            vec![
                ScreenRect {
                    left: 1080,
                    top: 0,
                    right: 1480,
                    bottom: 46,
                },
                card,
            ]
        );
        assert!(inside_hits((1200, 20), &pill), "on the pill");
        assert!(!inside_hits((300, 20), &pill), "beside the pill");
        // At 150% the drawn points become more pixels.
        let wide = ScreenRect {
            right: 3840,
            bottom: 69,
            ..row
        };
        let islands = part_hits(
            vec![wide],
            &[(8.0, 380.0), (1180.0, 1380.0), (2200.0, 2570.0)],
            1.5,
            false,
        );
        assert_eq!(islands.len(), 3);
        assert_eq!((islands[1].left, islands[1].right), (1770, 2070));
        assert!(!inside_hits((1350, 20), &islands), "between two islands");
        assert_eq!(islands[2].right, 3840, "kept inside the row");
        assert_eq!(
            part_hits(vec![row], &[], 1.0, false),
            vec![row],
            "no parts: the whole row"
        );
        assert!(part_hits(vec![row], &[(3000.0, 3100.0)], 1.0, false).is_empty());
        // A left rail's capsules run down it; the gap between them passes.
        let rail = ScreenRect {
            left: 0,
            top: 0,
            right: 48,
            bottom: 1424,
        };
        let capsules = part_hits(vec![rail], &[(0.0, 160.0), (1200.0, 1424.0)], 1.0, true);
        assert_eq!(
            capsules
                .iter()
                .map(|part| (part.top, part.bottom))
                .collect::<Vec<_>>(),
            vec![(0, 160), (1200, 1424)]
        );
        assert!(inside_hits((30, 100), &capsules), "on the top capsule");
        assert!(
            !inside_hits((30, 400), &capsules),
            "in the rail's empty run"
        );
        assert!(narrows_to_parts(Layout::Capsules) && narrows_to_parts(Layout::Bottom));
        assert!(narrows_to_parts(Layout::RailLeft));
        assert!(!narrows_to_parts(Layout::Full));
    }

    #[test]
    fn bar_windows_carry_no_caption_frame_or_system_menu() {
        // What Windows gave both bar windows in the test pass.
        let style = bar_style(0x14cb_0000);
        for chrome in [
            0x00C0_0000u32,
            0x0008_0000,
            0x0004_0000,
            0x0002_0000,
            0x0001_0000,
        ] {
            assert_eq!(style & chrome, 0, "{chrome:#x}");
        }
        // Visible and clipping siblings stay; it becomes a popup.
        assert_eq!(style, 0x9400_0000);
    }

    #[test]
    fn a_rail_asks_for_its_side_and_never_the_top() {
        let left = request_edge(MONITOR, Edge::Left, 72);
        assert_eq!((left.left, left.right, left.height()), (0, 72, 1440));
        let answer = ScreenRect { left: 60, ..left };
        let strip = settle_edge(MONITOR, Edge::Left, answer, 72);
        assert_eq!((strip.left, strip.right), (60, 132));
        assert_eq!(shift(MONITOR, Edge::Left, strip), (60, 0));
        let right = settle_edge(
            MONITOR,
            Edge::Right,
            request_edge(MONITOR, Edge::Right, 72),
            72,
        );
        assert_eq!((right.left, right.right), (2488, 2560));
        assert_eq!(shift(MONITOR, Edge::Right, right), (0, 0));
    }

    fn open(inset: f64, width: f64, height: f64) -> OpenPanel {
        OpenPanel {
            id: super::super::panels::PanelId::Clock,
            session: 1,
            width,
            height,
            inset,
            last_start: 0.0,
            overview: None,
        }
    }

    #[test]
    fn clicks_beside_a_panel_and_in_the_shadow_room_pass_through() {
        let bar = window(0, 102);
        assert_eq!(
            hit_rects(Layout::Capsules, bar, bar, 1.5, None, None, false),
            Some(vec![window(0, 66)])
        );
        let full = window(0, 48);
        assert_eq!(
            hit_rects(Layout::Full, full, full, 1.5, None, None, false),
            Some(vec![full])
        );
        // A 312pt Clock card 300pt tall under a 32pt row at 100%.
        let closed = window(0, 32);
        let grown = window(0, 32 + 300 + 6 + 24);
        let clock = open(10.0, 312.0, 300.0);
        let rects = hit_rects(
            Layout::Full,
            grown,
            closed,
            1.0,
            Some(&clock),
            Some(2000.0),
            false,
        )
        .unwrap();
        assert_eq!(rects[0], closed);
        assert_eq!(
            rects[1],
            ScreenRect {
                left: 1976,
                top: 32,
                right: 2336,
                bottom: 362,
            }
        );
        let unplaced =
            hit_rects(Layout::Full, grown, closed, 1.0, Some(&clock), None, false).unwrap();
        assert_eq!((unplaced[1].left, unplaced[1].right), (0, 312 + 24));
    }

    #[test]
    fn bench_progress_takes_clicks_only_in_the_centre_and_a_notice_below_the_row_none() {
        let closed = window(0, 32);
        let grown = window(0, 124);
        let bench = hit_rects(Layout::Full, grown, closed, 1.0, None, None, true).unwrap();
        assert_eq!(bench[0], closed);
        assert_eq!(
            bench[1],
            ScreenRect {
                left: (2560 - 516) / 2,
                top: 32,
                right: (2560 - 516) / 2 + 516,
                bottom: 124,
            }
        );
        assert_eq!(
            hit_rects(Layout::Full, grown, closed, 1.0, None, None, false),
            Some(vec![closed])
        );
    }

    #[test]
    fn a_notice_is_drawn_where_the_page_put_it_and_never_outside_the_window() {
        let grown = window(0, 186);
        assert_eq!(
            notice_area((600.0, 0.0, 800.0, 70.0), grown, 1.5),
            ScreenRect {
                left: 900,
                top: 0,
                right: 1200,
                bottom: 105,
            }
        );
        assert_eq!(
            notice_area((-20.0, 60.0, 5000.0, 400.0), grown, 1.5),
            ScreenRect {
                left: 0,
                top: 90,
                right: 2560,
                bottom: 186,
            }
        );
    }

    #[test]
    fn a_rail_takes_clicks_on_the_rail_and_card_only() {
        let rail = ScreenRect {
            left: 0,
            top: 0,
            right: 48,
            bottom: 1440,
        };
        assert_eq!(
            hit_rects(Layout::RailLeft, rail, rail, 1.0, None, None, false),
            None
        );
        let grown = ScreenRect {
            right: 48 + 6 + 312 + 24,
            ..rail
        };
        let clock = open(0.0, 312.0, 300.0);
        let left = hit_rects(
            Layout::RailLeft,
            grown,
            rail,
            1.0,
            Some(&clock),
            Some(400.0),
            false,
        )
        .unwrap();
        assert_eq!(left[0], rail);
        assert_eq!(
            left[1],
            ScreenRect {
                left: 48,
                top: 376,
                right: 390,
                bottom: 724,
            }
        );
        let right = hit_rects(
            Layout::RailRight,
            grown,
            rail,
            1.0,
            Some(&clock),
            Some(400.0),
            false,
        )
        .unwrap();
        assert_eq!((right[0].left, right[0].right), (342, 390));
        assert_eq!((right[1].left, right[1].right), (0, 342));
    }

    #[test]
    fn placing_a_rail_again_with_its_own_strip_in_place_requests_the_same_strip() {
        let place = |work: ScreenRect, own: &[ScreenRect]| {
            let visible = without_own(MONITOR, work, own);
            let window = ScreenRect {
                left: visible.left,
                right: visible.left + 48,
                ..MONITOR
            };
            let (edge, depth) = strip_for(Layout::RailLeft, window, MONITOR, 1.0, 0.0).unwrap();
            settle_edge(MONITOR, edge, request_edge(MONITOR, edge, depth), depth)
        };
        let first = place(MONITOR, &[]);
        assert_eq!((first.left, first.right), (0, 48));
        let narrowed = ScreenRect {
            left: 48,
            ..MONITOR
        };
        assert_eq!(place(narrowed, &[first]), first);
        let right = request_edge(MONITOR, Edge::Right, 48);
        let both = ScreenRect {
            left: 48,
            right: 2512,
            ..MONITOR
        };
        assert_eq!(without_own(MONITOR, both, &[first, right]), MONITOR);
    }

    #[test]
    fn a_bottom_bar_sits_on_the_taskbar_and_asks_for_the_same_strip_again() {
        let taskbar = 48;
        // The shell keeps a strip on the bottom edge above the taskbar.
        let shell = |asked: ScreenRect| ScreenRect {
            top: asked.top - taskbar,
            bottom: asked.bottom - taskbar,
            ..asked
        };
        let place = |work: ScreenRect, own: &[ScreenRect]| {
            let visible = without_own(MONITOR, work, own);
            let window = window(visible.bottom - 102, visible.bottom);
            let (edge, thickness) = strip_for(Layout::Bottom, window, MONITOR, 1.5, 0.0).unwrap();
            let asked = request_edge(MONITOR, edge, thickness);
            let strip = settle_edge(MONITOR, edge, shell(asked), thickness);
            (strip, shift(window, edge, strip))
        };
        let beside_taskbar = ScreenRect {
            bottom: MONITOR.bottom - taskbar,
            ..MONITOR
        };
        let (first, moved) = place(beside_taskbar, &[]);
        assert_eq!(
            (first.top, first.bottom),
            (MONITOR.bottom - taskbar - 66, MONITOR.bottom - taskbar),
            "only the row, right on the taskbar"
        );
        assert_eq!(moved, (0, 0));
        let narrowed = ScreenRect {
            bottom: first.top,
            ..MONITOR
        };
        assert_eq!(without_own(MONITOR, narrowed, &[first]), beside_taskbar);
        assert_eq!(place(narrowed, &[first]).0, first);
    }

    fn frame(rect: ScreenRect) -> Frame {
        Frame {
            x: f64::from(rect.left),
            y: f64::from(MONITOR.bottom - rect.bottom),
            width: f64::from(rect.width()),
            height: f64::from(rect.height()),
        }
    }

    fn on_screen(frame: Frame) -> ScreenRect {
        #[allow(clippy::cast_possible_truncation)]
        let px = |value: f64| value.round() as i32;
        ScreenRect {
            left: px(frame.x),
            top: MONITOR.bottom - px(frame.y + frame.height),
            right: px(frame.x + frame.width),
            bottom: MONITOR.bottom - px(frame.y),
        }
    }

    #[test]
    fn a_bar_on_any_edge_leaves_a_taskbar_on_any_edge_uncovered() {
        for clear in [
            ScreenRect { top: 48, ..MONITOR },
            ScreenRect {
                left: 72,
                ..MONITOR
            },
            ScreenRect {
                right: MONITOR.right - 72,
                ..MONITOR
            },
            ScreenRect {
                bottom: MONITOR.bottom - 48,
                ..MONITOR
            },
        ] {
            let (full, visible) = (frame(area_for_bar(MONITOR, clear)), frame(clear));
            for (layout, edge, thickness) in [
                (Layout::Full, Edge::Top, 32),
                (Layout::Capsules, Edge::Top, 40),
                (Layout::Bottom, Edge::Bottom, 40),
                (Layout::RailLeft, Edge::Left, 48),
                (Layout::RailRight, Edge::Right, 48),
            ] {
                let geometry = geometry_with_row(layout, full, visible, 0.0, 1440.0, 40.0);
                let window = on_screen(geometry.frame);
                assert!(
                    window.left >= clear.left
                        && window.top >= clear.top
                        && window.right <= clear.right
                        && window.bottom <= clear.bottom,
                    "{layout:?} covers the taskbar beside {clear:?}: {window:?}"
                );
                assert_eq!(
                    strip_for(layout, window, clear, 1.0, 0.0),
                    Some((edge, thickness)),
                    "{layout:?} beside {clear:?}"
                );
            }
        }
    }

    #[test]
    fn a_floating_rail_stands_off_its_edge_and_keeps_windows_past_its_gap() {
        for clear in [
            MONITOR,
            ScreenRect {
                left: 72,
                right: MONITOR.right - 72,
                ..MONITOR
            },
        ] {
            let (full, visible) = (frame(area_for_bar(MONITOR, clear)), frame(clear));
            for (layout, left) in [
                (Layout::RailLeft, clear.left + 8),
                (Layout::RailRight, clear.right - 56),
            ] {
                let geometry = fit_rail(
                    geometry_with_row(layout, full, visible, 0.0, 1440.0, 40.0),
                    layout,
                    visible,
                    Rail {
                        thickness: 48.0,
                        gap: 6.0,
                        margin: 8.0,
                        above: 0.0,
                        below: 0.0,
                    },
                );
                let window = on_screen(geometry.frame);
                let (edge, depth) = strip_for(layout, window, clear, 1.0, 6.0).unwrap();
                assert_eq!(depth, 62, "{layout:?}: margin, rail and gap");
                let strip = settle_edge(MONITOR, edge, request_edge(clear, edge, depth), depth);
                let (dx, dy) = shift(clear, edge, strip);
                assert_eq!((window.left + dx, dy), (left, 0), "{layout:?}");
                assert_eq!(window.width(), 48);
            }
        }
    }

    #[test]
    fn a_bar_asks_for_the_top_of_its_own_monitor() {
        assert_eq!(
            request(SECOND, 48),
            ScreenRect {
                left: 2560,
                top: -200,
                right: 4480,
                bottom: -152,
            }
        );
        assert_eq!(request(MONITOR, 32).width(), 2560);
    }

    #[test]
    fn a_bar_sits_below_a_taskbar_already_at_the_top() {
        let answer = ScreenRect {
            top: 48,
            ..request(MONITOR, 32)
        };
        let strip = settle(MONITOR, answer, 32);
        assert_eq!(strip.top, 48);
        assert_eq!(strip.height(), 32);
        assert_eq!(strip.width(), 2560);
    }

    #[test]
    fn a_shell_answer_never_moves_the_bar_off_its_monitor() {
        let answer = ScreenRect {
            left: -10,
            top: -50,
            right: 9000,
            bottom: 0,
        };
        let strip = settle(MONITOR, answer, 32);
        assert_eq!(
            strip,
            ScreenRect {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 32,
            }
        );
        let low = settle(
            MONITOR,
            ScreenRect {
                top: 1430,
                ..MONITOR
            },
            32,
        );
        assert_eq!(low.bottom, 1440);
    }

    #[test]
    fn nimbles_own_strip_is_given_back_before_placing_its_bar() {
        let taskbar_and_bar = ScreenRect { top: 80, ..MONITOR };
        let bar = ScreenRect {
            top: 48,
            bottom: 80,
            ..MONITOR
        };
        assert_eq!(without_own(MONITOR, taskbar_and_bar, &[bar]).top, 48);
        assert_eq!(without_own(MONITOR, taskbar_and_bar, &[]).top, 80);
        let elsewhere = request(SECOND, 32);
        assert_eq!(without_own(MONITOR, taskbar_and_bar, &[elsewhere]).top, 80);
    }

    const TASKBAR: i32 = 48;

    #[derive(Default)]
    struct FakeShell {
        refuses: bool,
        added: bool,
        restarted: bool,
        taskbar_hides: bool,
        strip: Option<(Edge, ScreenRect)>,
    }

    impl FakeShell {
        fn work(&self) -> ScreenRect {
            let mut work = ScreenRect {
                bottom: MONITOR.bottom - TASKBAR,
                ..MONITOR
            };
            match self.strip {
                Some((Edge::Top, strip)) => work.top = strip.bottom,
                Some((Edge::Bottom, strip)) => work.bottom = strip.top,
                Some((Edge::Left, strip)) => work.left = strip.right,
                Some((Edge::Right, strip)) => work.right = strip.left,
                None => {}
            }
            work
        }
    }

    impl Shell for FakeShell {
        fn forgot(&self) -> bool {
            self.restarted
        }

        fn add(&mut self) -> bool {
            let accepted = !self.added && !self.refuses;
            self.added |= accepted;
            self.restarted &= !accepted;
            accepted
        }

        fn query(&mut self, edge: Edge, strip: ScreenRect) -> ScreenRect {
            let taskbar = if self.taskbar_hides { 0 } else { TASKBAR };
            let raised = if edge == Edge::Bottom { taskbar } else { 0 };
            ScreenRect {
                top: strip.top - raised,
                bottom: strip.bottom.min(MONITOR.bottom - taskbar),
                ..strip
            }
        }

        fn set(&mut self, edge: Edge, strip: ScreenRect) {
            if self.added {
                self.strip = Some((edge, strip));
            }
        }

        fn remove(&mut self) {
            self.added = false;
            self.strip = None;
        }
    }

    #[test]
    fn a_bar_gets_its_space_back_after_explorer_restarts() {
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            let wanted = Some((edge, 40));
            let mut before = FakeShell::default();
            let held = hold(&mut before, MONITOR, wanted, None);
            let mut after = FakeShell {
                restarted: true,
                ..FakeShell::default()
            };
            let again = hold(&mut after, MONITOR, wanted, held);
            assert_eq!(again, held, "{edge:?}");
            assert_eq!(after.strip, held, "{edge:?}");
        }
    }

    #[test]
    fn a_bottom_bar_moves_with_a_taskbar_that_hides_and_comes_back() {
        let wanted = Some((Edge::Bottom, 40));
        let mut shell = FakeShell::default();
        let beside_taskbar = hold(&mut shell, MONITOR, wanted, None);
        shell.taskbar_hides = true;
        let at_the_edge = hold(&mut shell, MONITOR, wanted, beside_taskbar);
        assert_eq!(
            at_the_edge.map(|(_, strip)| strip.bottom),
            Some(MONITOR.bottom)
        );
        assert_eq!(shell.strip, at_the_edge);
        shell.taskbar_hides = false;
        assert_eq!(
            hold(&mut shell, MONITOR, wanted, at_the_edge),
            beside_taskbar
        );
        assert_eq!(shell.strip, beside_taskbar);
    }

    #[test]
    fn a_bar_windows_refuses_can_ask_again() {
        let wanted = Some((Edge::Top, 40));
        let mut shell = FakeShell {
            refuses: true,
            ..FakeShell::default()
        };
        let refused = hold(&mut shell, MONITOR, wanted, None);
        assert_eq!((refused, shell.strip), (None, None));
        shell.refuses = false;
        let held = hold(&mut shell, MONITOR, wanted, refused);
        assert!(held.is_some());
        assert_eq!(shell.strip, held);
        assert_eq!(hold(&mut shell, MONITOR, wanted, held), held);
    }

    fn placed(window: isize, left: i32, top: i32, width: i32, height: i32) -> Placed {
        let seen = ScreenRect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        Placed {
            window,
            frame: ScreenRect {
                left: seen.left - 7,
                right: seen.right + 7,
                bottom: seen.bottom + 7,
                ..seen
            },
            seen,
        }
    }

    fn strip_at(edge: Edge, thickness: i32) -> ScreenRect {
        request_edge(MONITOR, edge, thickness)
    }

    fn work_beside(edge: Edge, thickness: i32) -> ScreenRect {
        beside(MONITOR, edge, strip_at(edge, thickness))
    }

    #[test]
    fn windows_pushed_out_of_a_strip_go_back_when_the_bar_lets_it_go() {
        for (edge, near, to) in [
            (Edge::Left, (16, 300, 500, 400), (64, 300, 500, 400)),
            (Edge::Left, (0, 0, 2560, 1400), (64, 0, 2496, 1400)),
            (Edge::Left, (-293, 200, 586, 293), (64, 200, 586, 293)),
            (Edge::Right, (2044, 300, 500, 400), (1996, 300, 500, 400)),
            (Edge::Right, (2307, 300, 486, 293), (2010, 300, 486, 293)),
            (Edge::Top, (900, 16, 500, 400), (900, 64, 500, 400)),
            (Edge::Bottom, (900, 1024, 500, 400), (900, 976, 500, 400)),
            (Edge::Bottom, (0, 0, 1280, 1440), (0, 0, 1280, 1376)),
        ] {
            let window = |(left, top, width, height)| placed(1, left, top, width, height);
            let (near, to) = (window(near), window(to));
            let clear = placed(2, 900, 400, 500, 400);
            let mut displaced = Displaced::default();
            displaced.reserve(&[near, clear], work_beside(edge, 64));
            let now = |window| Some(if window == 1 { to.frame } else { clear.frame });
            assert_eq!(displaced.release(now), [(1, near.frame)], "{edge:?}");
            assert!(displaced.release(now).is_empty(), "{edge:?}");
        }
    }

    #[test]
    fn a_window_the_user_moved_or_closed_since_stays_as_it_is() {
        let windows = [
            placed(1, 0, 300, 500, 400),
            placed(2, 10, 300, 500, 400),
            placed(3, 20, 300, 500, 400),
        ];
        let mut displaced = Displaced::default();
        displaced.reserve(&windows, work_beside(Edge::Left, 64));
        let moved = placed(1, 700, 300, 500, 400).frame;
        let resized = placed(2, 64, 300, 800, 400).frame;
        let back = displaced.release(|window| match window {
            1 => Some(moved),
            2 => Some(resized),
            _ => None,
        });
        assert!(back.is_empty(), "{back:?}");
    }

    #[test]
    fn a_pushed_window_goes_back_to_where_it_began_after_the_strip_changes() {
        let start = placed(1, 10, 10, 500, 400);
        let at_64 = placed(1, 64, 10, 500, 400);
        let at_80 = placed(1, 80, 10, 500, 400);
        let mut displaced = Displaced::default();
        displaced.reserve(&[start], work_beside(Edge::Left, 64));
        displaced.reserve(&[at_64], work_beside(Edge::Left, 80));
        displaced.reserve(&[at_80], work_beside(Edge::Left, 48));
        assert_eq!(displaced.release(|_| Some(at_80.frame)), [(1, start.frame)]);

        for read_as in [at_80, start] {
            let mut displaced = Displaced::default();
            displaced.reserve(&[start], work_beside(Edge::Left, 80));
            displaced.release(|_| Some(at_80.frame));
            displaced.reserve(&[read_as], work_beside(Edge::Top, 42));
            let below = placed(1, 10, 42, 500, 400).frame;
            assert_eq!(displaced.release(|_| Some(below)), [(1, start.frame)]);
        }
    }

    #[test]
    fn a_bar_gives_back_the_edge_it_leaves() {
        let mut shell = FakeShell::default();
        let top = hold(&mut shell, MONITOR, Some((Edge::Top, 40)), None);
        let left = hold(&mut shell, MONITOR, Some((Edge::Left, 48)), top);
        assert_eq!(shell.work().top, MONITOR.top);
        assert_eq!(shell.work().left, 48);
        assert_eq!(hold(&mut shell, MONITOR, None, left), None);
        assert!(!shell.added);
    }

    #[test]
    fn only_an_app_covering_the_whole_monitor_is_fullscreen() {
        assert!(is_fullscreen(MONITOR, MONITOR, false));
        let borderless = ScreenRect {
            left: -8,
            top: -8,
            right: 2568,
            bottom: 1448,
        };
        assert!(is_fullscreen(borderless, MONITOR, false));
        let maximised = ScreenRect {
            top: 32,
            bottom: 1392,
            ..MONITOR
        };
        assert!(!is_fullscreen(maximised, MONITOR, false));
        assert!(!is_fullscreen(MONITOR, MONITOR, true));
        assert!(!is_fullscreen(MONITOR, SECOND, false));
    }

    #[test]
    fn taskbar_previews_and_shell_windows_are_not_fullscreen_apps() {
        for class in [
            "Progman",
            "Shell_TrayWnd",
            "TaskListThumbnailWnd",
            "XamlExplorerHostIslandWindow",
        ] {
            assert!(is_shell_window(class, false), "{class}");
        }
        // A tool window, such as a thumbnail preview of any class.
        assert!(is_shell_window("Preview", true));
        assert!(!is_shell_window("Notepad", false));
        assert!(!is_shell_window("Chrome_WidgetWin_1", false));
    }

    #[test]
    fn space_held_by_a_killed_bar_counts_as_left_over() {
        let work = ScreenRect { top: 32, ..MONITOR };
        assert!(leftover_reservation(MONITOR, work, None, &[]));
        assert!(!leftover_reservation(
            MONITOR,
            work,
            None,
            &[request(MONITOR, 32)]
        ));
    }

    #[test]
    fn a_top_taskbar_and_running_bars_explain_their_space() {
        let taskbar = request(MONITOR, 48);
        let bar = ScreenRect {
            top: 48,
            bottom: 80,
            ..MONITOR
        };
        let work = ScreenRect { top: 80, ..MONITOR };
        assert!(!leftover_reservation(MONITOR, work, Some(taskbar), &[bar]));
        assert!(leftover_reservation(MONITOR, work, Some(taskbar), &[]));
        assert!(!leftover_reservation(MONITOR, MONITOR, None, &[]));
    }

    #[test]
    fn an_auto_hide_taskbar_does_not_hide_space_a_killed_bar_left() {
        let work = ScreenRect { top: 32, ..MONITOR };
        assert!(leftover_reservation(MONITOR, work, None, &[]));
        let bar = request(MONITOR, 32);
        let overlapping = request(MONITOR, 20);
        let deeper = ScreenRect { top: 64, ..MONITOR };
        assert!(leftover_reservation(
            MONITOR,
            deeper,
            Some(bar),
            &[overlapping]
        ));
        let gap = ScreenRect {
            top: 40,
            bottom: 64,
            ..MONITOR
        };
        assert!(leftover_reservation(MONITOR, deeper, Some(bar), &[gap]));
        let joined = ScreenRect { top: 32, ..gap };
        assert!(!leftover_reservation(MONITOR, deeper, Some(bar), &[joined]));
    }

    const THEMES: [&str; 9] = [
        "monolith",
        "ember",
        "halo",
        "capsule",
        "overdrive",
        "orchid",
        "folio",
        "transit",
        "tide",
    ];

    fn themed(theme: &str) -> (Place, Room) {
        let full = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let area = DisplayArea {
            id: "a".into(),
            name: "Display".into(),
            full,
            bar_area: None,
            visible: Frame {
                y: 48.0,
                height: 1032.0,
                ..full
            },
            notch_height: 0.0,
            notch_left: 0.0,
            notch_right: 0.0,
            primary: true,
            full_screen: false,
            built_in: false,
        };
        let mut saved = BarSettings {
            enabled: true,
            ..BarSettings::default()
        };
        saved.theme.id = theme.into();
        let screen = screens::plan(vec![area], 1080.0, &saved, false, |_, _, _| None).remove(0);
        assert_eq!(screen.display.preset.skin, theme);
        let room = Room::of(&screen.display);
        let place = Place {
            monitor: ScreenRect {
                right: 1920,
                bottom: 1080,
                ..MONITOR
            },
            scale: 1.0,
            layout: room.layout,
            closed: screen.frame,
            visible: screen.visible,
        };
        (place, room)
    }

    #[test]
    fn a_panel_stays_open_only_while_its_bar_stays_in_place() {
        let (place, _) = themed("monolith");
        assert!(place.keeps_panel(Some(place), true));
        assert!(!place.keeps_panel(Some(place), false), "the bar hides");
        assert!(!place.keeps_panel(None, true), "a new bar has no panel");
        let taller = Frame {
            height: place.closed.height + 8.0,
            ..place.closed
        };
        for moved in [
            Place {
                closed: taller,
                ..place
            },
            Place {
                visible: taller,
                ..place
            },
            Place {
                monitor: SECOND,
                ..place
            },
            Place {
                scale: 1.5,
                ..place
            },
            Place {
                layout: Layout::Bottom,
                ..place
            },
        ] {
            assert!(!moved.keeps_panel(Some(place), true), "{moved:?}");
        }
    }

    #[test]
    fn a_kept_panel_is_whole_in_every_theme() {
        for theme in THEMES {
            let (place, room) = themed(theme);
            for id in [
                PanelId::Overview,
                PanelId::Cpu,
                PanelId::Memory,
                PanelId::Battery,
                PanelId::Volume,
            ] {
                let (frame, open) = placement::fitted_frame(
                    place.closed,
                    place.visible,
                    room,
                    id,
                    7,
                    1,
                    Some(280.0),
                    true,
                );
                let open = OpenPanel {
                    overview: (id == PanelId::Overview).then(Overview::default),
                    ..open
                };
                assert_eq!(open.height, 280.0, "{theme}");
                assert_eq!(
                    place.refit(room, &open, 1),
                    (frame, open.clone()),
                    "{theme} {id:?}"
                );
                let other = Room {
                    island: !room.island,
                    ..room
                };
                let (refitted, detail) = place.refit(other, &open, 1);
                assert_eq!(
                    (detail.session, detail.height, detail.overview.as_ref()),
                    (7, 280.0, open.overview.as_ref()),
                    "{theme} {id:?}"
                );
                assert!(
                    refitted.height >= place.closed.height + 280.0 - SHADOW_BELOW,
                    "{theme} {id:?} clips its panel: {refitted:?}"
                );
            }
        }
    }
}
