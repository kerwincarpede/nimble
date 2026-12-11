//! Glides windows to their tiles on X11. The window manager moves a window
//! in its own time, so one that stays put is told apart by reading its frame
//! before each step.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use gtk::prelude::*;

use super::{
    Rect,
    glide::{Glider, Lag},
    x11,
    x11_desktop::{Connected, connect},
};

/// How long a window that can't reach its tile must hold still to count as
/// landed, and the longest to wait for any window.
const LANDED: Duration = Duration::from_millis(40);
const LANDING: Duration = Duration::from_millis(150);
const POLL: Duration = Duration::from_millis(8);

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Keeps up with the desktop's animation setting, which GTK reads from the
/// GNOME, KDE or Xfce settings, or from its own `settings.ini`.
pub(super) fn follow_reduced_motion(app: &tauri::AppHandle) {
    let _ = app.run_on_main_thread(|| {
        let Some(settings) = gtk::Settings::default() else {
            return;
        };
        let store = |settings: &gtk::Settings| {
            REDUCED.store(!settings.is_gtk_enable_animations(), Ordering::Relaxed);
        };
        store(&settings);
        settings.connect_gtk_enable_animations_notify(store);
    });
}

pub(super) fn reduced_motion() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Its own connection, so a glide never waits for the manager's.
#[derive(Default)]
pub(super) struct X11Glider(Mutex<Option<Connected>>);

pub(super) struct Flying {
    window: u32,
    extents: [i32; 4],
    steps: (i32, i32),
    lag: Lag,
}

impl Flying {
    pub(super) fn new(window: u32, extents: [i32; 4], steps: (i32, i32)) -> Self {
        Self {
            window,
            extents,
            steps,
            lag: Lag::default(),
        }
    }
}

impl X11Glider {
    fn with<T>(&self, run: impl FnOnce(&Connected) -> Option<T>) -> Option<T> {
        let mut x = self.0.lock().ok()?;
        if x.is_none() {
            *x = connect().map(Connected::new);
        }
        run(x.as_ref()?)
    }
}

impl Glider for X11Glider {
    type Window = Flying;
    type Hold = ();

    /// Moves don't wait for the window, so a late one holds up no other, and
    /// a busy window manager can take a few frames to make one.
    const SLOW: Duration = Duration::from_millis(120);

    fn button_down(&self) -> bool {
        self.with(Connected::pointer)
            .is_some_and(|(_, state)| x11::button_down(state))
    }

    fn write(&self, flying: &mut Flying, frame: Rect) -> Duration {
        self.with(|x| {
            let live = x.frame_within(flying.window, flying.extents)?;
            x.move_to(flying.window, frame, flying.extents);
            Some(flying.lag.note(live, frame, Instant::now()))
        })
        .unwrap_or_default()
    }

    fn finish(&self, flying: &mut Flying, frame: Rect) -> Option<Rect> {
        self.with(|x| {
            x.move_to(flying.window, frame, flying.extents);
            let asked = Some((frame.width, frame.height));
            let reported = |live| x11::rounded_up(live, asked, flying.steps);
            let mut last = x.frame_within(flying.window, flying.extents)?;
            let mut still = Instant::now();
            crate::backoff::wait_until(
                || {
                    let Some(now) = x.frame_within(flying.window, flying.extents) else {
                        return true;
                    };
                    if now != last {
                        (last, still) = (now, Instant::now());
                    }
                    reported(now).near(frame, super::TOLERANCE) || still.elapsed() >= LANDED
                },
                LANDING,
                POLL,
            );
            Some(reported(last))
        })
    }
}
