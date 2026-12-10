//! What this system's bar window backend supports. Settings, the display
//! map and tiling read it instead of checking the operating system.

use super::layout::{self, Reservation};
use crate::tiling::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Support {
    /// This system has a backend that can show the bar.
    pub shows_bar: bool,
    /// The system itself keeps the bar's space clear of other windows, so
    /// tiling must not take that space a second time.
    pub reserves_space: bool,
}

impl Support {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub(crate) const NONE: Self = Self {
        shows_bar: false,
        reserves_space: false,
    };
}

/// The backend for this build.
pub(crate) const fn support() -> Support {
    #[cfg(target_os = "macos")]
    return Support {
        shows_bar: true,
        reserves_space: false,
    };
    #[cfg(not(target_os = "macos"))]
    Support::NONE
}

/// The area left for tiled windows once the bar has taken its space.
pub(super) fn area_for_windows(
    visible: Rect,
    reservation: Option<&Reservation>,
    support: Support,
) -> Rect {
    match reservation {
        Some(reservation) if support.shows_bar && !support.reserves_space => {
            layout::reserve(visible, reservation)
        }
        _ => visible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0,
        y: 25,
        width: 1512,
        height: 957,
    };

    fn top(bottom: i32) -> Reservation {
        Reservation {
            top: Some(bottom),
            ..Reservation::default()
        }
    }

    #[test]
    fn tiling_leaves_room_for_a_bar_the_system_does_not_reserve() {
        let own = Support {
            shows_bar: true,
            reserves_space: false,
        };
        let area = area_for_windows(SCREEN, Some(&top(63)), own);
        assert_eq!(area.y, 63);
        assert_eq!(area.height, SCREEN.height - (63 - SCREEN.y));
        assert_eq!(area_for_windows(SCREEN, None, own), SCREEN);
    }

    #[test]
    fn space_the_system_already_reserves_is_not_taken_twice() {
        let system = Support {
            shows_bar: true,
            reserves_space: true,
        };
        assert_eq!(area_for_windows(SCREEN, Some(&top(63)), system), SCREEN);
    }

    #[test]
    fn without_a_bar_backend_tiling_keeps_the_whole_screen() {
        assert_eq!(
            area_for_windows(SCREEN, Some(&top(63)), Support::NONE),
            SCREEN
        );
    }

    #[test]
    fn only_the_macos_backend_shows_the_bar_for_now() {
        assert_eq!(support().shows_bar, cfg!(target_os = "macos"));
        assert!(!support().reserves_space);
    }
}
