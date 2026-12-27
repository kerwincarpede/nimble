//! Glides windows to their tiles on Windows. Each move is posted to the
//! window's own thread, so an app that has stopped answering never holds up
//! Nimble or the other windows.

use std::time::{Duration, Instant};

use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, WAIT_OBJECT_0},
        Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo},
        System::{
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            Threading::{
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SetWaitableTimer,
                TIMER_ALL_ACCESS, WaitForSingleObject,
            },
        },
        UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        },
    },
    core::{BOOL, Owned, PCWSTR},
};

use super::{
    Rect, WindowId,
    glide::{Glider, Lag},
    win32::{self, Insets},
    win32_desktop::{Post, hwnd, move_outer, outer_frame, visible_frame},
    win32_drag::button_down,
};

/// How long a window that can't reach its tile must hold still to count as
/// landed, and the longest to wait for any window.
const STILL: Duration = Win32Glider::SLOW;
const LANDING: Duration = Duration::from_millis(300);
const TIMER_LIMIT_MS: u32 = 100;

thread_local! {
    static TIMER: Option<Owned<HANDLE>> = precise_timer();
}

fn precise_timer() -> Option<Owned<HANDLE>> {
    let timer = unsafe {
        CreateWaitableTimerExW(
            None,
            PCWSTR::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS.0,
        )
    };
    timer.ok().map(|timer| unsafe { Owned::new(timer) })
}

fn until_next_refresh() -> Option<Duration> {
    let mut timing = DWM_TIMING_INFO {
        cbSize: size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    let (mut now, mut per_second) = (0, 0);
    unsafe {
        DwmGetCompositionTimingInfo(HWND::default(), &raw mut timing).ok()?;
        QueryPerformanceCounter(&raw mut now).ok()?;
        QueryPerformanceFrequency(&raw mut per_second).ok()?;
    }
    win32::until_next_refresh(
        now,
        i64::try_from(timing.qpcVBlank).ok()?,
        i64::try_from(timing.qpcRefreshPeriod).ok()?,
        per_second,
    )
}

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
        let Some(wait) = until_next_refresh() else {
            return false;
        };
        let due = -i64::try_from(wait.as_nanos().div_ceil(100)).unwrap_or(i64::MAX);
        TIMER.with(|timer| {
            timer.as_ref().is_some_and(|timer| unsafe {
                SetWaitableTimer(**timer, &raw const due, 0, None, None, false).is_ok()
                    && WaitForSingleObject(**timer, TIMER_LIMIT_MS) == WAIT_OBJECT_0
            })
        })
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
