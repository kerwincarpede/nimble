//! Glides windows to their tiles on Windows. Each move is posted to the
//! window's own thread, so an app that has stopped answering never holds up
//! Nimble or the other windows.

use std::time::{Duration, Instant};

use windows::{
    Win32::{
        Graphics::Dwm::DwmFlush,
        UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        },
    },
    core::BOOL,
};

use super::{
    Rect, WindowId,
    glide::{Glider, Lag},
    win32::Insets,
    win32_desktop::{Post, hwnd, move_outer, outer_frame, visible_frame},
    win32_drag::button_down,
};

/// How long a window that can't reach its tile must hold still to count as
/// landed, and the longest to wait for any window.
const STILL: Duration = Win32Glider::SLOW;
const LANDING: Duration = Duration::from_millis(300);
const SHORTEST_WAIT: Duration = Duration::from_micros(500);
const CATCH_UP: Duration = Duration::from_millis(4);

pub(super) struct Win32Glider;

pub(super) struct Flying {
    id: WindowId,
    insets: Insets,
    lag: Lag,
    landing: Option<Landing>,
}

/// A window sent to its tile: when, and where it was last seen since when.
struct Landing {
    sent: Instant,
    last: Rect,
    since: Instant,
}

/// Has the manager look at the windows as soon as the last one lands.
pub(super) struct Landed;

impl Drop for Landed {
    fn drop(&mut self) {
        crate::manager::window_settled();
    }
}

impl Flying {
    pub(super) fn new(id: WindowId, insets: Insets) -> Self {
        Self {
            id,
            insets,
            lag: Lag::default(),
            landing: None,
        }
    }

    fn send(&mut self, frame: Rect, live: Rect) {
        let now = Instant::now();
        move_outer(hwnd(self.id), self.insets.outer(frame), Post::Queued);
        self.landing = Some(Landing {
            sent: now,
            last: live,
            since: now,
        });
    }
}

impl Glider for Win32Glider {
    type Window = Flying;
    type Hold = Landed;

    fn button_down(&self) -> bool {
        button_down()
    }

    fn wait_for_display(&self) -> bool {
        let started = Instant::now();
        if unsafe { DwmFlush() }.is_err() {
            return false;
        }
        if started.elapsed() < SHORTEST_WAIT {
            std::thread::sleep(CATCH_UP);
        }
        true
    }

    fn write(&self, flying: &mut Flying, frame: Rect) -> Duration {
        let window = hwnd(flying.id);
        let Some(live) = outer_frame(window) else {
            return Duration::ZERO;
        };
        let asked = flying.insets.outer(frame);
        let behind = flying.lag.note(live, asked, Instant::now());
        // A window that has not answered the last move gets no more of them,
        // or it would replay them all once it does.
        if behind.is_zero() {
            move_outer(window, asked, Post::Queued);
        }
        behind
    }

    fn landed(&self, flying: &mut Flying, frame: Rect) -> bool {
        let window = hwnd(flying.id);
        let Some((outer, live)) = outer_frame(window).zip(visible_frame(window)) else {
            return true;
        };
        let now = Instant::now();
        let Some(landing) = &mut flying.landing else {
            flying.send(frame, live);
            return false;
        };
        if live == frame {
            return true;
        }
        if live != landing.last {
            (landing.last, landing.since) = (live, now);
        }
        if now.duration_since(landing.since) < STILL && now.duration_since(landing.sent) < LANDING {
            return false;
        }
        // A display with another scale changes the window's borders.
        let insets = Insets::between(outer, live);
        if insets == flying.insets {
            return true;
        }
        flying.insets = insets;
        flying.send(frame, live);
        false
    }

    fn finish(&self, flying: &mut Flying, _: Rect) -> Option<Rect> {
        visible_frame(hwnd(flying.id))
    }
}

/// Whether **Animation effects** is off in the Windows settings.
pub(super) fn reduced_motion() -> bool {
    let mut animated = BOOL::from(true);
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animated).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && !animated.as_bool()
}
