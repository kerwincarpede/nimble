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
    let mut top = work.top;
    loop {
        let Some(strip) = own.iter().find(|strip| {
            strip.top < top
                && strip.bottom == top
                && strip.left < monitor.right
                && strip.right > monitor.left
        }) else {
            return ScreenRect { top, ..work };
        };
        top = strip.top.max(monitor.top);
    }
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
}
