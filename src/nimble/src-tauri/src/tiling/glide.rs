//! Moves windows to their tiles over the saved duration and easing.
//!
//! [`Glides`] owns the timing, the thread and the bookkeeping, and
//! `animation` the curves. A backend implements [`Glider`] for its windows
//! and forwards these [`Desktop`](super::Desktop) methods:
//!
//! - `apply_animated`: apply the moves at once unless
//!   `AnimationConfig::enabled` and the system allows motion. Otherwise call
//!   [`Glides::begin`] with each window's live frame, apply at once any move
//!   whose frame could not be read, then call [`Glides::run`].
//! - `apply` and `place`: call [`Glides::stop`] for each window first, so an
//!   instant move always wins over a glide.
//! - `land_glides`, `settle` and `complete_windows`: call [`Glides::land`]
//!   first where windows move in their own time. A Bench or a Workspace
//!   switch reads each window twice before it hides it, and gives up on one
//!   that moved in between.
//! - `gliding` and `finished_glides`: return the methods of the same name,
//!   so the engine waits for a glide and learns from where it ended.
//!
//! `support().animation` turns the glides and the **Animate retiling**
//! setting on. Each window keeps the timing it began with, so a Scrolling
//! strip and its **Animate scrolling** can glide beside tiles. A window that falls [`Glider::SLOW`] behind jumps to its tile,
//! and pressing the mouse button finishes every glide.

use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use super::{
    Rect, WindowId,
    animation::{Action, AnimationConfig, Animator, Step},
};

const FRAME: Duration = Duration::from_millis(16);

pub(super) trait Glider: Send + Sync + 'static {
    /// What it takes to move one window.
    type Window: Send + 'static;
    /// Kept until every window has landed.
    type Hold: Send + 'static;

    /// How far a window may fall behind before it jumps to its tile.
    const SLOW: Duration = Duration::from_millis(40);

    fn button_down(&self) -> bool;

    fn wait_for_display(&self) -> bool {
        false
    }

    /// Moves the window part of the way. Returns how far behind the window
    /// is: how long the move took where it blocks, or how long the window
    /// has ignored the moves where it doesn't (see [`Lag`]).
    fn write(&self, window: &mut Self::Window, frame: Rect) -> Duration;

    /// Whether the window has landed, asked once a frame from the end of the
    /// glide until it has. A system that moves windows in its own time sends
    /// the last move the first time, so many windows land together and none
    /// holds up the rest. Elsewhere [`Glider::finish`] does it all.
    fn landed(&self, _window: &mut Self::Window, _frame: Rect) -> bool {
        true
    }

    /// Puts the window exactly on its tile, unless `landed` has. Returns the
    /// frame it ended up with, so the engine can tell a window that refused
    /// its tile.
    fn finish(&self, window: &mut Self::Window, frame: Rect) -> Option<Rect>;
}

struct State<G: Glider> {
    machine: Animator,
    windows: HashMap<WindowId, G::Window>,
    finished: Vec<(WindowId, Rect)>,
    /// Windows at the end of their glide that have yet to land.
    landing: Vec<Step>,
    running: bool,
    jump_requested: bool,
    hold: Option<G::Hold>,
}

struct Shared<G: Glider> {
    glider: G,
    state: Mutex<State<G>>,
    wake: Condvar,
}

pub(super) struct Glides<G: Glider>(Arc<Shared<G>>);

pub(super) struct Paused<'a, G: Glider> {
    _state: MutexGuard<'a, State<G>>,
}

impl<G: Glider> Glides<G> {
    pub(super) fn new(glider: G) -> Self {
        Self(Arc::new(Shared {
            glider,
            state: Mutex::new(State {
                machine: Animator::default(),
                windows: HashMap::new(),
                finished: Vec::new(),
                landing: Vec::new(),
                running: false,
                jump_requested: false,
                hold: None,
            }),
            wake: Condvar::new(),
        }))
    }

    /// Aims a window at its tile, from where it is now or, mid-glide, from
    /// where the glide has reached. Returns `false` if it could not start.
    pub(super) fn begin(
        &self,
        id: WindowId,
        window: G::Window,
        (live, to): (Rect, Rect),
        config: &AnimationConfig,
        now: Instant,
    ) -> bool {
        let Ok(mut state) = self.0.state.lock() else {
            return false;
        };
        if state.machine.retarget(id, live, to, config, now).is_some() {
            state.windows.insert(id, window);
        } else {
            state.windows.remove(&id);
        }
        true
    }

    /// Ends these windows' glides where they are. Every other glide waits
    /// until the result is dropped, for a backend that must not place two
    /// windows at once.
    pub(super) fn stop(&self, ids: impl IntoIterator<Item = WindowId>) -> Option<Paused<'_, G>> {
        let mut state = self.0.state.lock().ok()?;
        for id in ids {
            state.machine.stop(id);
            state.windows.remove(&id);
        }
        if state.windows.is_empty() {
            self.0.wake.notify_all();
        }
        Some(Paused { _state: state })
    }

    /// Sends every gliding window straight to its tile, and waits for them to
    /// land for at most this long.
    pub(super) fn land(&self, within: Duration) {
        let Ok(mut state) = self.0.state.lock() else {
            return;
        };
        if state.windows.is_empty() {
            return;
        }
        state.machine.jump_all();
        state.jump_requested = true;
        self.0.wake.notify_all();
        let deadline = Instant::now() + within;
        while !state.windows.is_empty() {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let Ok((next, _)) = self.0.wake.wait_timeout(state, remaining) else {
                return;
            };
            state = next;
        }
    }

    pub(super) fn gliding(&self) -> BTreeSet<WindowId> {
        self.0
            .state
            .lock()
            .map(|state| state.windows.keys().copied().collect())
            .unwrap_or_default()
    }

    pub(super) fn finished_glides(&self) -> Vec<(WindowId, Rect)> {
        self.0
            .state
            .lock()
            .map(|mut state| std::mem::take(&mut state.finished))
            .unwrap_or_default()
    }

    /// Starts moving the windows, unless that is already under way.
    pub(super) fn run(&self, hold: G::Hold) {
        {
            let Ok(mut state) = self.0.state.lock() else {
                return;
            };
            if state.machine.is_empty() {
                return;
            }
            state.hold.get_or_insert(hold);
            if state.running {
                return;
            }
            state.running = true;
        }
        let spawned = std::thread::Builder::new()
            .name("nimble-retile-glide".into())
            .spawn({
                let shared = Arc::clone(&self.0);
                move || shared.fly()
            });
        if spawned.is_err()
            && let Ok(mut state) = self.0.state.lock()
        {
            state.running = false;
            state.hold = None;
        }
    }
}

impl<G: Glider> Shared<G> {
    fn fly(&self) {
        loop {
            let started = Instant::now();
            let pressed = self.glider.button_down();
            if !self.frame(started, pressed) {
                return;
            }
            if self.glider.wait_for_display() {
                continue;
            }
            let remaining = FRAME.saturating_sub(started.elapsed());
            if !remaining.is_zero()
                && let Ok(mut state) = self.state.lock()
                && !std::mem::take(&mut state.jump_requested)
            {
                let _ = self.wake.wait_timeout(state, remaining);
            }
        }
    }

    /// Moves every gliding window one step. Returns whether any are left.
    fn frame(&self, now: Instant, pressed: bool) -> bool {
        let steps = {
            let Ok(mut state) = self.state.lock() else {
                return false;
            };
            state.jump_requested = false;
            let mut steps = std::mem::take(&mut state.landing);
            state.machine.tick_into(now, pressed, &mut steps);
            if steps.is_empty() && state.machine.is_empty() {
                state.running = false;
                state.hold = None;
                self.wake.notify_all();
                return false;
            }
            steps
        };
        for step in steps {
            let Ok(mut state) = self.state.lock() else {
                return false;
            };
            let State {
                machine,
                windows,
                finished,
                landing,
                ..
            } = &mut *state;
            if !machine.current(step.id, step.generation) {
                continue;
            }
            let Some(window) = windows.get_mut(&step.id) else {
                continue;
            };
            match step.action {
                Action::Write(frame) => {
                    if self.glider.write(window, frame) > G::SLOW {
                        machine.jump(step.id, step.generation);
                    }
                }
                Action::Finish(target) => {
                    if !self.glider.landed(window, target) {
                        landing.push(step);
                        continue;
                    }
                    let landed = self.glider.finish(window, target);
                    if machine.complete(step.id, step.generation) {
                        windows.remove(&step.id);
                        finished.extend(landed.map(|frame| (step.id, frame)));
                        if windows.is_empty() {
                            self.wake.notify_all();
                        }
                    }
                }
            }
        }
        true
    }
}

/// How long a window has ignored the moves sent to it, for systems where
/// asking a window to move doesn't wait for it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Lag {
    ignored: Option<(Rect, Instant)>,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl Lag {
    /// Less than this is too little to tell a slow window from one whose
    /// size only changes in steps, such as a terminal.
    const NOTICEABLE: (i32, i32) = (2, 24);

    /// Notes where the window is as it is asked to move to `asked`, and
    /// returns how long it has stayed there despite earlier moves.
    pub(super) fn note(&mut self, live: Rect, asked: Rect, now: Instant) -> Duration {
        let (position, size) = Self::NOTICEABLE;
        let noticeable = (live.x - asked.x).abs() > position
            || (live.y - asked.y).abs() > position
            || (live.width - asked.width).abs() > size
            || (live.height - asked.height).abs() > size;
        match self.ignored {
            Some((before, since)) if before == live => now.saturating_duration_since(since),
            _ => {
                self.ignored = noticeable.then_some((live, now));
                Duration::ZERO
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Rect = Rect {
        x: 0,
        y: 0,
        width: 400,
        height: 300,
    };
    const TO: Rect = Rect {
        x: 1000,
        y: 0,
        width: 600,
        height: 300,
    };

    #[derive(Default)]
    struct Recorder {
        writes: Mutex<Vec<(u8, Rect)>>,
        lag: Mutex<Duration>,
        refuses: bool,
        airborne: Mutex<u32>,
        display_waits: Option<Mutex<usize>>,
    }

    impl Glider for Recorder {
        type Window = u8;
        type Hold = Arc<()>;

        fn button_down(&self) -> bool {
            false
        }
        fn wait_for_display(&self) -> bool {
            let Some(waits) = &self.display_waits else {
                return false;
            };
            std::thread::sleep(Duration::from_millis(1));
            *waits.lock().unwrap() += 1;
            true
        }
        fn write(&self, window: &mut u8, frame: Rect) -> Duration {
            self.writes.lock().unwrap().push((*window, frame));
            *self.lag.lock().unwrap()
        }
        fn landed(&self, _window: &mut u8, _frame: Rect) -> bool {
            let mut airborne = self.airborne.lock().unwrap();
            let landed = *airborne == 0;
            *airborne = airborne.saturating_sub(1);
            landed
        }
        fn finish(&self, window: &mut u8, frame: Rect) -> Option<Rect> {
            self.writes.lock().unwrap().push((*window, frame));
            Some(if self.refuses { FROM } else { frame })
        }
    }

    fn config() -> AnimationConfig {
        AnimationConfig {
            retile: true,
            duration: 100,
            easing: super::super::animation::Easing::Linear,
        }
    }

    fn started(glider: Recorder) -> (Glides<Recorder>, Instant) {
        let (glides, now) = (Glides::new(glider), Instant::now());
        assert!(glides.begin(7, 1, (FROM, TO), &config(), now));
        (glides, now)
    }

    fn at(now: Instant, ms: u64) -> Instant {
        now + Duration::from_millis(ms)
    }

    fn writes(glides: &Glides<Recorder>) -> Vec<(u8, Rect)> {
        std::mem::take(&mut glides.0.glider.writes.lock().unwrap())
    }

    #[test]
    fn a_window_follows_the_curve_then_reports_where_it_landed() {
        let (glides, now) = started(Recorder::default());
        assert!(glides.gliding().contains(&7));
        assert!(glides.0.frame(at(now, 50), false));
        let halfway = Rect {
            x: 500,
            width: 500,
            ..FROM
        };
        assert_eq!(writes(&glides), [(1, halfway)]);
        assert!(glides.finished_glides().is_empty());
        assert!(glides.0.frame(at(now, 100), false));
        assert_eq!(writes(&glides), [(1, TO)]);
        assert!(glides.gliding().is_empty());
        assert_eq!(glides.finished_glides(), [(7, TO)]);
        assert!(glides.finished_glides().is_empty());
        assert!(!glides.0.frame(at(now, 116), false));
    }

    #[test]
    fn a_slow_window_jumps_to_its_tile_on_the_next_frame() {
        let (glides, now) = started(Recorder {
            lag: Mutex::new(Recorder::SLOW + Duration::from_millis(1)),
            ..Recorder::default()
        });
        glides.0.frame(at(now, 10), false);
        assert_ne!(writes(&glides), [(1, TO)]);
        glides.0.frame(at(now, 26), false);
        assert_eq!(writes(&glides), [(1, TO)]);
        assert!(glides.gliding().is_empty());
    }

    #[test]
    fn pressing_the_button_lands_every_window_at_once() {
        let (glides, now) = started(Recorder::default());
        glides.begin(8, 2, (TO, FROM), &config(), now);
        glides.0.frame(at(now, 10), true);
        assert_eq!(writes(&glides), [(1, TO), (2, FROM)]);
        assert!(glides.gliding().is_empty());
    }

    #[test]
    fn landing_sends_every_window_to_its_tile_and_never_waits_for_long() {
        let (glides, now) = started(Recorder::default());
        glides.begin(8, 2, (TO, FROM), &config(), now);
        let waited = Instant::now();
        glides.land(Duration::from_millis(20));
        assert!(waited.elapsed() >= Duration::from_millis(20));
        assert_eq!(glides.gliding().len(), 2);
        glides.0.frame(at(now, 10), false);
        assert_eq!(writes(&glides), [(1, TO), (2, FROM)]);
        assert!(glides.gliding().is_empty());
        glides.land(Duration::from_secs(60));
    }

    #[test]
    fn a_window_that_refuses_its_tile_reports_the_frame_it_kept() {
        let (glides, now) = started(Recorder {
            refuses: true,
            ..Recorder::default()
        });
        glides.0.frame(at(now, 100), false);
        assert_eq!(glides.finished_glides(), [(7, FROM)]);
    }

    #[test]
    fn a_window_late_to_land_holds_up_no_other() {
        let (glides, now) = started(Recorder {
            airborne: Mutex::new(1),
            ..Recorder::default()
        });
        glides.begin(8, 2, (TO, FROM), &config(), now);
        assert!(glides.0.frame(at(now, 100), false));
        assert_eq!(glides.finished_glides(), [(8, FROM)]);
        assert!(glides.gliding().contains(&7));
        assert!(glides.0.frame(at(now, 116), false));
        assert_eq!(glides.finished_glides(), [(7, TO)]);
        assert!(glides.gliding().is_empty());
    }

    #[test]
    fn a_window_aimed_elsewhere_as_it_lands_starts_a_new_glide() {
        let (glides, now) = started(Recorder {
            airborne: Mutex::new(1),
            ..Recorder::default()
        });
        glides.0.frame(at(now, 100), false);
        glides.begin(7, 1, (TO, FROM), &config(), at(now, 110));
        glides.0.frame(at(now, 116), false);
        assert!(glides.finished_glides().is_empty());
        glides.0.frame(at(now, 210), false);
        assert_eq!(glides.finished_glides(), [(7, FROM)]);
    }

    #[test]
    fn an_instant_move_stops_the_glide() {
        let (glides, now) = started(Recorder::default());
        drop(glides.stop([7]));
        assert!(glides.gliding().is_empty());
        assert!(!glides.0.frame(at(now, 50), false));
        assert!(writes(&glides).is_empty());
        assert!(glides.begin(7, 1, (TO, TO), &config(), now));
        assert!(glides.gliding().is_empty());
    }

    #[test]
    fn a_run_lands_the_window_and_then_lets_go_of_the_hold() {
        let (glides, _) = started(Recorder::default());
        let hold = Arc::new(());
        glides.run(Arc::clone(&hold));
        glides.run(Arc::clone(&hold));
        let deadline = Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&hold) > 1 {
            assert!(Instant::now() < deadline, "the glide never landed");
            std::thread::sleep(FRAME);
        }
        assert!(glides.gliding().is_empty());
        assert_eq!(writes(&glides).last(), Some(&(1, TO)));
        glides.run(Arc::clone(&hold));
        assert_eq!(Arc::strong_count(&hold), 1);
    }

    #[test]
    fn every_step_waits_for_the_display_where_it_sets_the_pace() {
        let (glides, _) = started(Recorder {
            display_waits: Some(Mutex::default()),
            ..Recorder::default()
        });
        let hold = Arc::new(());
        glides.run(Arc::clone(&hold));
        let deadline = Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&hold) > 1 {
            assert!(Instant::now() < deadline, "the glide never landed");
            std::thread::sleep(FRAME);
        }
        let steps = writes(&glides);
        assert_eq!(steps.last(), Some(&(1, TO)));
        let waits = glides.0.glider.display_waits.as_ref().unwrap();
        assert_eq!(*waits.lock().unwrap(), steps.len());
    }

    #[test]
    fn lag_counts_from_the_first_ignored_move() {
        let now = Instant::now();
        let mut lag = Lag::default();
        assert_eq!(lag.note(FROM, TO, now), Duration::ZERO);
        assert_eq!(lag.note(FROM, TO, at(now, 30)), Duration::from_millis(30));
        let moved = Rect { x: 40, ..FROM };
        assert_eq!(lag.note(moved, TO, at(now, 46)), Duration::ZERO);
        assert_eq!(lag.note(moved, TO, at(now, 60)), Duration::from_millis(14));
    }

    #[test]
    fn a_terminal_that_resizes_in_steps_is_not_slow() {
        let now = Instant::now();
        let mut lag = Lag::default();
        let wider = |by: i32| Rect {
            width: FROM.width + by,
            ..FROM
        };
        assert_eq!(lag.note(FROM, wider(4), now), Duration::ZERO);
        assert_eq!(lag.note(FROM, wider(8), at(now, 100)), Duration::ZERO);
    }
}
