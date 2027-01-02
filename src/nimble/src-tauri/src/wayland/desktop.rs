use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use super::{Compositor, model::Window};
use crate::{
    backoff::{self, Clock, Rest, SystemClock},
    tiling::{
        Desktop, FocusedWindowApp, Hiding, Move, Observed, Rect, Support, WindowHandle, WindowId,
        isolation::{Identity, IdentityError, Topology},
    },
};

pub(crate) const SUPPORT: Support = Support {
    management: true,
    layout: true,
    drag: false,
    animation: false,
    automation: true,
};

const GNOME_POINTER: &str = "Update Nimble’s GNOME extension in Settings → Permissions, then sign out and in again to move the pointer.";
const SETTLING: Duration = Duration::from_secs(2);
const SETTLE: Rest = Rest {
    hold: Duration::from_millis(60),
    limit: Duration::from_millis(600),
    poll: Duration::from_millis(15),
};
const PLACED: Rest = Rest {
    hold: Duration::from_millis(200),
    ..SETTLE
};
const SIZE_STEP: i32 = 40;
const TAKING: Duration = Duration::from_secs(1);
const LATE_SIZE_CORRECTIONS: u8 = 3;

struct Asked {
    frame: Rect,
    /// On Sway, the size the window had before Nimble asked for this frame.
    /// Elsewhere a window that keeps its size can't take the new one.
    before: Option<(i32, i32)>,
    settled: Option<(i32, i32)>,
    arrived: bool,
    at: Instant,
    corrections: u8,
    resizes_since: Option<Instant>,
    own_size: Option<(i32, i32)>,
}

impl Asked {
    fn new(
        frame: Rect,
        before: Option<(i32, i32)>,
        goes_back: bool,
        last: Option<&Self>,
        at: Instant,
    ) -> Self {
        let last = last.filter(|last| last.frame == frame);
        Self {
            frame,
            before: before.filter(|_| goes_back),
            settled: None,
            arrived: false,
            at,
            corrections: 0,
            resizes_since: last.map_or_else(
                || (before != Some(size(frame))).then_some(at),
                |last| last.resizes_since,
            ),
            own_size: last.and_then(|last| last.own_size),
        }
    }

    fn reported(&mut self, real: Rect, now: Instant) -> Option<Rect> {
        let taken = size(real);
        let in_place = fits(real, self.frame);
        self.arrived |= in_place;
        if now.duration_since(self.at) < SETTLING && (in_place || self.settled != Some(taken)) {
            self.settled = (in_place && taken != size(self.frame)).then_some(taken);
        }
        let answering = self
            .resizes_since
            .is_some_and(|since| now.duration_since(since) < TAKING);
        if answering && taken != size(self.frame) {
            self.own_size = Some(taken);
        }
        (self.settled == Some(taken)).then_some(Rect {
            x: real.x,
            y: real.y,
            ..self.frame
        })
    }

    fn late(&self, real: Rect, now: Instant) -> bool {
        let (x, y) = real.centre();
        let shrank = self.arrived
            && (real.width + SIZE_STEP <= self.frame.width
                || real.height + SIZE_STEP <= self.frame.height);
        // Sway 1.9 can show a window that just floated at the asked size and
        // then at its old tile size, though it takes the asked size when
        // asked again.
        let size = (real.width, real.height);
        let went_back = self.before == Some(size) && size != (self.frame.width, self.frame.height);
        now.duration_since(self.at) < SETTLING
            && self.corrections < LATE_SIZE_CORRECTIONS
            && (real.x, real.y) == (self.frame.x, self.frame.y)
            && (shrank || went_back || !self.frame.contains(x, y))
    }
}

fn size(frame: Rect) -> (i32, i32) {
    (frame.width, frame.height)
}

fn fits(real: Rect, asked: Rect) -> bool {
    let short = |real: i32, asked: i32| (0..SIZE_STEP).contains(&(asked - real));
    (real.x, real.y) == (asked.x, asked.y)
        && short(real.width, asked.width)
        && short(real.height, asked.height)
}

pub(crate) struct WaylandDesktop {
    link: OnceLock<Arc<dyn Compositor>>,
    known: BTreeMap<WindowId, Window>,
    kept: BTreeSet<WindowId>,
    above: BTreeSet<WindowId>,
    asked: Mutex<BTreeMap<WindowId, Asked>>,
    released: bool,
    clock: Box<dyn Clock>,
    app: Option<tauri::AppHandle>,
    moves_pointer: Mutex<Option<bool>>,
    dialog_rules: crate::tiling::DialogRules,
    /// Each dialog's title from its first
    /// [`SETTLE`](crate::tiling::title_latch::SETTLE), so a later title
    /// change neither drops a dialog a rule brought in nor brings one in late.
    /// Held in memory only.
    dialog_titles: Mutex<BTreeMap<WindowId, (Instant, String)>>,
    reads: Mutex<Reads>,
}

#[derive(Default)]
struct Reads {
    held: bool,
    windows: Option<Vec<Window>>,
}

impl Default for WaylandDesktop {
    fn default() -> Self {
        Self {
            link: OnceLock::new(),
            known: BTreeMap::new(),
            kept: BTreeSet::new(),
            above: BTreeSet::new(),
            asked: Mutex::default(),
            released: false,
            clock: Box::new(SystemClock),
            app: None,
            moves_pointer: Mutex::default(),
            dialog_rules: Default::default(),
            dialog_titles: Mutex::default(),
            reads: Mutex::default(),
        }
    }
}

impl WaylandDesktop {
    pub(crate) fn with_app(app: tauri::AppHandle) -> Self {
        Self {
            app: Some(app),
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub(crate) fn new(compositor: Arc<dyn Compositor>) -> Self {
        Self::with_clock(compositor, Box::new(SystemClock))
    }

    #[cfg(test)]
    pub(crate) fn with_clock(compositor: Arc<dyn Compositor>, clock: Box<dyn Clock>) -> Self {
        Self {
            link: OnceLock::from(compositor),
            clock,
            ..Self::default()
        }
    }

    fn compositor(&self) -> Result<&Arc<dyn Compositor>, String> {
        if let Some(compositor) = self.link.get() {
            return Ok(compositor);
        }
        match super::connection() {
            Some(Ok(found)) => Ok(self.link.get_or_init(|| found)),
            Some(Err(refusal)) => Err(refusal.reason().to_owned()),
            None => Err("Tiling is unsupported in this session.".into()),
        }
    }

    fn changing(&self) -> Result<&Arc<dyn Compositor>, String> {
        self.reads().windows = None;
        self.compositor()
    }

    fn reads(&self) -> std::sync::MutexGuard<'_, Reads> {
        self.reads.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn read(&self) -> Result<Vec<Window>, String> {
        let mut reads = self.reads();
        if let Some(windows) = &reads.windows {
            return Ok(windows.clone());
        }
        let windows = self.read_now()?;
        if reads.held {
            reads.windows = Some(windows.clone());
        }
        Ok(windows)
    }

    fn read_now(&self) -> Result<Vec<Window>, String> {
        let mut windows = self.compositor()?.windows()?;
        let mut asked = self.asked.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        for window in &mut windows {
            if let Some(asked) = asked.get_mut(&window.id)
                && let Some(frame) = asked.reported(window.frame.into(), now)
            {
                window.frame = frame.into();
            }
        }
        Ok(windows)
    }

    fn refresh(&mut self) -> Result<&BTreeMap<WindowId, Window>, String> {
        let mut windows = self.read()?;
        self.correct_late_sizes(&mut windows);
        self.known = windows
            .into_iter()
            .map(|window| (window.id, window))
            .collect();
        let known = &self.known;
        self.kept.retain(|id| known.contains_key(id));
        self.above.retain(|id| known.contains_key(id));
        self.asked
            .get_mut()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|id, _| known.contains_key(id));
        self.dialog_titles
            .get_mut()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|id, _| known.contains_key(id));
        Ok(&self.known)
    }

    fn correct_late_sizes(&mut self, windows: &mut [Window]) {
        let now = Instant::now();
        let asked = self.asked.get_mut().unwrap_or_else(|p| p.into_inner());
        let late: Vec<WindowId> = windows
            .iter()
            .filter(|window| !window.minimised)
            .filter(|window| {
                let asked = asked.get(&window.id);
                asked.is_some_and(|asked| asked.late(window.frame.into(), now))
            })
            .map(|window| window.id)
            .collect();
        if late.is_empty() {
            return;
        }
        let dragged = self.button_down();
        let asked = self.asked.get_mut().unwrap_or_else(|p| p.into_inner());
        let mut again = Vec::new();
        for window in windows.iter_mut().filter(|w| late.contains(&w.id)) {
            let Some(asked) = asked.get_mut(&window.id) else {
                continue;
            };
            if dragged {
                asked.corrections = LATE_SIZE_CORRECTIONS;
                continue;
            }
            asked.corrections += 1;
            window.frame = asked.frame.into();
            again.push(Move {
                id: window.id,
                frame: asked.frame,
            });
        }
        if !again.is_empty() {
            let _ = self
                .changing()
                .and_then(|compositor| compositor.move_windows(&again));
        }
    }

    fn elsewhere(&self, id: WindowId) -> bool {
        self.known.get(&id).is_some_and(Window::left_alone)
    }

    fn fresh(&self, id: WindowId) -> Result<Window, String> {
        self.read()?
            .into_iter()
            .find(|window| window.id == id)
            .ok_or_else(|| "The window closed.".into())
    }

    fn frames(&self, of: impl Fn(&Window) -> bool) -> Result<BTreeMap<WindowId, Rect>, String> {
        let windows = self.read_now()?.into_iter().filter(of);
        Ok(windows
            .filter(|window| !window.minimised && window.on_current_workspace())
            .map(|window| (window.id, window.frame.into()))
            .collect())
    }

    /// A window to manage: a normal one, or a dialog a float rule brings in
    /// or that Nimble hid.
    fn listable(&self, window: &Window) -> bool {
        window.manageable()
            || (window.dialog() && (window.hidden_by_nimble || self.dialog_floats(window)))
    }

    /// Whether a float rule brings in a dialog, judged by the title it had
    /// in its first [`SETTLE`](crate::tiling::title_latch::SETTLE).
    fn dialog_floats(&self, window: &Window) -> bool {
        if self.dialog_rules.is_empty() {
            return false;
        }
        let now = self.clock.now();
        let mut held = self.dialog_titles.lock().unwrap_or_else(|p| p.into_inner());
        let (first, title) = held
            .entry(window.id)
            .or_insert_with(|| (now, window.title.clone()));
        if now.saturating_duration_since(*first) < crate::tiling::title_latch::SETTLE {
            title.clone_from(&window.title);
        }
        let mut observed = super::apps::observed(window);
        observed.traits.title.clone_from(title);
        self.dialog_rules.floats(observed.app())
    }

    fn full_screen(window: &Window) -> bool {
        window.fullscreen
            && window.normal
            && !window.transient
            && !window.nimble
            && !window.left_alone()
            && (!window.minimised || window.hidden_by_nimble)
    }

    fn is_full_screen(&self, id: WindowId) -> bool {
        self.known.get(&id).is_some_and(|window| window.fullscreen)
    }

    fn started(&self, pid: i32) -> Option<(u64, u64)> {
        let compositor = self.compositor().ok()?;
        Some((compositor.process_start(pid)?, compositor.session_started()))
    }
}

impl Desktop for WaylandDesktop {
    fn support(&self) -> Support {
        SUPPORT
    }

    fn hold_reads(&mut self, hold: bool) {
        *self.reads.get_mut().unwrap_or_else(|p| p.into_inner()) = Reads {
            held: hold,
            windows: None,
        };
    }

    fn hiding(&self) -> Hiding {
        Hiding::Minimise
    }

    fn minimised(&self, id: WindowId) -> Result<bool, String> {
        Ok(self.fresh(id)?.minimised)
    }

    fn set_minimised(&mut self, id: WindowId, minimised: bool) -> Result<(), String> {
        if minimised && self.elsewhere(id) {
            return Ok(());
        }
        self.released = false;
        self.changing()?.set_minimised(id, minimised)
    }

    fn set_all_minimised(&mut self, ids: &[WindowId], minimise: bool) -> Result<(), String> {
        let ids: Vec<WindowId> = ids
            .iter()
            .copied()
            .filter(|&id| !(minimise && self.elsewhere(id)))
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        self.released = false;
        self.changing()?.set_all_minimised(&ids, minimise)
    }

    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.known
            .keys()
            .map(|&id| (id, WindowHandle::new(id)))
            .collect()
    }

    fn identify(&mut self, pid: i32, handle: &WindowHandle) -> Result<WindowId, String> {
        let id = *handle
            .native::<WindowId>()
            .ok_or("Window identity is unavailable.")?;
        self.refresh()?
            .get(&id)
            .filter(|window| window.pid == pid)
            .map(|window| window.id)
            .ok_or_else(|| "The window closed.".into())
    }

    fn settle(&mut self) -> Result<bool, String> {
        backoff::wait_still(&*self.clock, &SETTLE, || self.frames(Window::manageable))?;
        Ok(true)
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        self.refresh()?;
        Ok(self
            .known
            .values()
            .filter(|window| {
                self.listable(window)
                    && (!window.minimised || window.hidden_by_nimble)
                    && !window.left_alone()
            })
            .map(super::apps::observed)
            .collect())
    }
    fn focused(&self) -> Result<WindowId, String> {
        match self.compositor()?.focused()? {
            0 => Err("No eligible focused window.".into()),
            id if self
                .known
                .get(&id)
                .cloned()
                .or_else(|| self.fresh(id).ok())
                .is_some_and(|window| self.listable(&window)) =>
            {
                Ok(id)
            }
            _ => Err("No eligible focused window.".into()),
        }
    }

    fn focused_unlisted(&self) -> Option<Observed> {
        let id = self.compositor().ok()?.focused().ok()?;
        let window = self.fresh(id).ok()?;
        (window.dialog() && !self.listable(&window)).then(|| super::apps::observed(&window))
    }

    fn full_screen_outside_layout(&self) -> Vec<Observed> {
        self.known
            .values()
            .filter(|window| Self::full_screen(window))
            .map(super::apps::observed)
            .collect()
    }

    fn focused_full_screen(&self) -> Option<WindowId> {
        if !self.known.values().any(Self::full_screen) {
            return None;
        }
        let id = self.compositor().ok()?.focused().ok()?;
        self.known
            .get(&id)
            .is_some_and(Self::full_screen)
            .then_some(id)
    }

    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        let id = self
            .compositor()
            .ok()?
            .focused()
            .ok()
            .filter(|id| *id != 0)?;
        let window = self.fresh(id).ok()?;
        Some(FocusedWindowApp {
            window: self.listable(&window).then_some(id),
            name: Some(window.app_name()),
            bundle_id: None,
            app_ids: super::apps::observed(&window).app_ids,
        })
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        self.compositor().ok()?.pointer().ok()
    }

    fn pointer_moves(&self) -> Result<(), String> {
        let compositor = self.compositor()?;
        let mut known = self.moves_pointer.lock().unwrap_or_else(|p| p.into_inner());
        let moves = match *known {
            Some(moves) => moves,
            None => *known.insert(compositor.pointer_moves()?),
        };
        if moves {
            return Ok(());
        }
        Err(match compositor.session() {
            super::Session::Gnome => GNOME_POINTER.into(),
            session => format!("{} doesn't let apps move the pointer.", session.name()),
        })
    }

    fn move_pointer(&self, at: (i32, i32)) -> Result<(), String> {
        self.compositor()?.move_pointer(at)
    }

    fn button_down(&self) -> bool {
        self.compositor()
            .and_then(|compositor| compositor.button_held())
            .unwrap_or(false)
    }

    /// Nimble leaves windows alone while the screen is locked, and puts the
    /// layout back once it is unlocked.
    fn away(&mut self) -> bool {
        self.compositor()
            .and_then(|compositor| compositor.locked())
            .unwrap_or(false)
    }

    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        Ok(self.fresh(id)?.frame.into())
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        self.changing()?.focus(id)
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        self.changing()?.raise(id)
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.changing()?.close(id)
    }

    fn covering(&self) -> BTreeSet<WindowId> {
        let asked = self.asked.lock().unwrap_or_else(|p| p.into_inner());
        self.known
            .values()
            .filter(|window| window.maximised && asked.contains_key(&window.id))
            .map(|window| window.id)
            .collect()
    }

    fn resized_by_hand(&self) -> Option<BTreeSet<WindowId>> {
        let asked = self.asked.lock().unwrap_or_else(|p| p.into_inner());
        let by_hand = |window: &&Window| {
            window.resized_by_hand.unwrap_or_else(|| {
                asked
                    .get(&window.id)
                    .is_none_or(|asked| asked.own_size != Some(size(window.frame.into())))
            })
        };
        Some(
            self.known
                .values()
                .filter(by_hand)
                .map(|window| window.id)
                .collect(),
        )
    }

    fn unshown(&self) -> BTreeSet<WindowId> {
        self.known
            .values()
            .filter(|window| !window.shown())
            .map(|window| window.id)
            .collect()
    }

    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        let displays = self.compositor()?.displays()?;
        if displays.is_empty() {
            return Err("No display is available for Workspace recovery.".into());
        }
        Ok(displays
            .iter()
            .map(|display| {
                (
                    u32::try_from(display.index).unwrap_or(u32::MAX),
                    display.frame.into(),
                )
            })
            .collect())
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let number = u32::try_from(id).map_err(|_| IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        let window = self.fresh(id).map_err(|_| IdentityError::Window {
            number: Some(number),
            reason: "The window closed.",
        })?;
        let started = self.started(window.pid).ok_or(IdentityError::Window {
            number: Some(number),
            reason: "This window has no recoverable identity.",
        })?;
        Ok(Identity {
            pid: window.pid,
            started,
            bundle_id: window
                .desktop_id()
                .unwrap_or_else(|| format!("process-{}", window.pid)),
            identifier: window.wm_class.clone(),
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        let id = WindowId::from(identity.number);
        let Some(window) = self
            .refresh()
            .map_err(IdentityError::Read)?
            .get(&id)
            .cloned()
        else {
            return Ok(None);
        };
        if window.pid != identity.pid
            || self.started(window.pid) != Some(identity.started)
            || window.wm_class != identity.identifier
        {
            return Ok(None);
        }
        Ok(Some((id, window.frame.into())))
    }

    fn isolation_window_visible(&self, identity: &Identity, _: &Topology) -> bool {
        self.fresh(WindowId::from(identity.number))
            .is_ok_and(|window| !window.minimised)
    }

    fn set_dialog_rules(&mut self, rules: crate::tiling::DialogRules) {
        self.dialog_rules = rules;
    }

    fn keeps(&self) -> bool {
        true
    }

    fn keep(&mut self, windows: &[WindowId]) {
        self.released = false;
        let new: Vec<WindowId> = windows
            .iter()
            .filter(|id| !self.kept.contains(id))
            .copied()
            .collect();
        if new.is_empty() {
            return;
        }
        match self.changing().and_then(|compositor| compositor.keep(&new)) {
            Ok(()) => {
                self.above.retain(|id| !new.contains(id));
                self.kept.extend(new);
            }
            Err(error) => eprintln!("Nimble could not take over a window. {error}"),
        }
    }

    fn release(&mut self, windows: Option<&[WindowId]>) {
        let result = match windows {
            None if self.released => return,
            None => {
                self.kept.clear();
                self.above.clear();
                let result = self
                    .changing()
                    .and_then(|compositor| compositor.release(None));
                self.released = result.is_ok();
                result
            }
            Some(windows) => {
                let kept: Vec<WindowId> = windows
                    .iter()
                    .filter(|id| self.kept.remove(id))
                    .copied()
                    .collect();
                if kept.is_empty() {
                    return;
                }
                self.changing()
                    .and_then(|compositor| compositor.release(Some(&kept)))
            }
        };
        if let Err(error) = result {
            eprintln!("Nimble could not give a window back. {error}");
        }
    }

    fn leave_out(&mut self, windows: &[WindowId]) {
        self.release(Some(windows));
        let above: Vec<WindowId> = self
            .known
            .values()
            .filter(|window| window.main_window_of_nimble() || windows.contains(&window.id))
            .filter(|window| {
                !window.fullscreen
                    && !window.minimised
                    && window.on_current_workspace()
                    && !self.above.contains(&window.id)
            })
            .map(|window| window.id)
            .collect();
        if above.is_empty() {
            return;
        }
        match self
            .changing()
            .and_then(|compositor| compositor.float_above_tiles(&above))
        {
            Ok(()) => {
                self.released = false;
                self.above.extend(above);
            }
            Err(error) => eprintln!("Nimble could not keep a window above the tiles. {error}"),
        }
    }

    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        let targets: BTreeMap<WindowId, Rect> = moves
            .iter()
            .filter(|change| !self.elsewhere(change.id) && !self.is_full_screen(change.id))
            .map(|change| (change.id, change.frame))
            .collect();
        let placed = |window: &Window| targets.contains_key(&window.id);
        let before = self.frames(placed)?;
        self.apply(moves);
        let reached =
            |now: &BTreeMap<WindowId, Rect>| now.iter().all(|(id, at)| targets[id] == *at);
        backoff::wait_placed(&*self.clock, &PLACED, &before, reached, || {
            self.frames(placed)
        })
    }

    fn layout_change(&self) -> Option<crate::highlight::LayoutChange> {
        self.app.as_ref().map(crate::highlight::begin_layout_change)
    }

    fn apply(&mut self, moves: &[Move]) {
        let moves: Vec<Move> = moves
            .iter()
            .filter(|change| !self.elsewhere(change.id) && !self.is_full_screen(change.id))
            .copied()
            .collect();
        if moves.is_empty() {
            return;
        }
        self.released = false;
        let at = Instant::now();
        let known = &self.known;
        let goes_back = self
            .link
            .get()
            .is_some_and(|compositor| compositor.session() == super::Session::Sway);
        let held = self.asked.get_mut().unwrap_or_else(|p| p.into_inner());
        for change in &moves {
            let before = known
                .get(&change.id)
                .map(|window| size(window.frame.into()));
            let asked = Asked::new(change.frame, before, goes_back, held.get(&change.id), at);
            held.insert(change.id, asked);
        }
        self.kept.extend(moves.iter().map(|change| change.id));
        if let Err(error) = self
            .changing()
            .and_then(|compositor| compositor.move_windows(&moves))
        {
            eprintln!("Nimble could not move a window. {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::fake::{Step, desktop, frame, window};

    #[test]
    fn lays_out_only_ordinary_windows_on_this_gnome_workspace() {
        let mut elsewhere = window(3, 40, "files");
        elsewhere.current_workspace = Some(false);
        let mut hidden = window(4, 40, "files");
        hidden.minimised = true;
        let mut nimble = window(5, 41, "nimble");
        nimble.nimble = true;
        let mut dialog = window(6, 40, "files");
        dialog.transient = true;
        let (_, mut desktop) = desktop(vec![
            window(1, 40, "editor"),
            window(2, 41, "terminal"),
            elsewhere,
            hidden,
            nimble,
            dialog,
        ]);
        let ids: Vec<_> = desktop.windows().unwrap().iter().map(|w| w.id).collect();
        assert_eq!(ids, vec![1, 2]);
        // Windows on other GNOME workspaces stay Workspace members.
        assert_eq!(
            desktop.known_ids(),
            Some(BTreeSet::from([1, 2, 3, 4, 5, 6]))
        );
        assert_eq!(desktop.hiding(), Hiding::Minimise);
        assert!(!desktop.support().drag && desktop.support().layout);
    }

    #[test]
    fn lists_a_dialog_only_when_a_float_rule_matches_it_or_nimble_hid_it() {
        use crate::tiling::{DialogRules, TilingConfig};
        let dialog = |id, title: &str| {
            let mut dialog = window(id, 40, "files");
            dialog.transient = true;
            dialog.title = title.into();
            dialog
        };
        let mut hidden = dialog(4, "Rename");
        hidden.minimised = true;
        hidden.hidden_by_nimble = true;
        let (fake, mut desktop) = desktop(vec![
            window(1, 40, "files"),
            dialog(2, "Save as"),
            dialog(3, "Rename"),
            hidden,
        ]);
        let ids = |desktop: &mut WaylandDesktop| -> Vec<_> {
            desktop.windows().unwrap().iter().map(|w| w.id).collect()
        };
        assert_eq!(ids(&mut desktop), vec![1, 4], "no rule: dialogs left alone");
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({"rules": [
            {"title": "Save", "kind": "dialog", "manage": "float"},
        ]})))
        .unwrap();
        desktop.set_dialog_rules(DialogRules::from_config(&config));
        let listed = desktop.windows().unwrap();
        assert_eq!(
            listed.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![1, 2, 4]
        );
        assert!(listed[1].traits.dialog && config.floats_app(listed[1].app()));
        assert!(
            config.excludes(listed[2].app()),
            "a hidden dialog without a rule is released"
        );
        let unlisted = |id| {
            *fake.focused.lock().unwrap() = id;
            desktop
                .focused_unlisted()
                .map(|window| (window.traits.title, window.traits.dialog))
        };
        assert_eq!(unlisted(3), Some(("Rename".into(), true)));
        assert_eq!(unlisted(2), None);
        assert_eq!(unlisted(1), None);
    }

    #[test]
    fn a_dialog_keeps_the_decision_its_first_title_made() {
        use crate::tiling::{DialogRules, TilingConfig};
        let dialog = |id, title: &str| {
            let mut dialog = window(id, 40, "files");
            dialog.transient = true;
            dialog.title = title.into();
            dialog
        };
        let (fake, mut desktop) = desktop(vec![
            window(1, 40, "files"),
            dialog(2, "Copying 3 files"),
            dialog(3, "Rename"),
        ]);
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({"rules": [
            {"title": "Copying", "manage": "float"},
        ]})))
        .unwrap();
        desktop.set_dialog_rules(DialogRules::from_config(&config));
        let ids = |desktop: &mut WaylandDesktop| -> Vec<_> {
            desktop.windows().unwrap().iter().map(|w| w.id).collect()
        };
        assert_eq!(ids(&mut desktop), vec![1, 2]);
        // Both dialogs have been open for longer than 2 seconds.
        let past = Instant::now() - Duration::from_secs(3);
        for (first, _) in desktop.dialog_titles.get_mut().unwrap().values_mut() {
            *first = past;
        }
        *fake.windows.lock().unwrap() = vec![
            window(1, 40, "files"),
            dialog(2, "Finishing"),
            dialog(3, "Copying 1 file"),
        ];
        assert_eq!(ids(&mut desktop), vec![1, 2], "the decision stays");
        *fake.focused.lock().unwrap() = 2;
        assert_eq!(desktop.focused(), Ok(2));
        *fake.focused.lock().unwrap() = 3;
        assert!(
            desktop.focused().is_err(),
            "a late matching title is ignored"
        );
    }

    #[test]
    fn a_locked_screen_moves_nothing_and_unlocking_puts_the_layout_back() {
        use crate::tiling::{Command, Screen, Tiler, TilingConfig};
        let (fake, desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
        *fake.focused.lock().unwrap() = 1;
        let screens = [Screen {
            id: "monitor-0".into(),
            name: "Display 1".into(),
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 800,
            },
            primary: true,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
        }];
        let config: TilingConfig =
            serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0})).unwrap();
        let mut tiler = Tiler::new(Box::new(desktop));
        let mut tick = || {
            for _ in 0..3 {
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
        };
        let frames = || -> Vec<_> {
            let windows = fake.windows.lock().unwrap();
            windows.iter().map(|w| (w.id, w.frame)).collect()
        };
        tick();
        let tiled = frames();
        assert_eq!(
            tiled,
            [(1, frame(0, 0, 500, 800)), (2, frame(500, 0, 500, 800))]
        );

        // A display that came back while locked resized and moved a window.
        *fake.locked.lock().unwrap() = true;
        tick();
        fake.windows.lock().unwrap()[0].frame = frame(40, 60, 300, 200);
        *fake.focused.lock().unwrap() = 0;
        fake.moves.lock().unwrap().clear();
        tick();
        assert!(fake.moves.lock().unwrap().is_empty());

        *fake.locked.lock().unwrap() = false;
        tick();
        assert_eq!(frames(), tiled);
    }

    #[test]
    fn a_bench_identifies_a_window_and_waits_for_it_to_hold_still() {
        let (_, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        let handle = WindowHandle::new(WindowId::from(1u32));
        assert_eq!(desktop.identify(40, &handle), Ok(1));
        assert!(desktop.identify(41, &handle).is_err());
        let gone = WindowHandle::new(WindowId::from(9u32));
        assert!(desktop.identify(40, &gone).is_err());
        assert_eq!(desktop.window_handles(), [(1, handle)]);
    }

    #[test]
    fn settling_waits_for_the_last_move_before_a_window_holds_still() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        *fake.steps.lock().unwrap() = (1..=20)
            .map(|step| Step::Frame(1, frame(step, 10, 300, 200)))
            .collect();
        assert_eq!(desktop.settle(), Ok(true));
        assert!(fake.steps.lock().unwrap().is_empty());
        assert!(*fake.reads.lock().unwrap() > 20);
        assert_eq!(desktop.live_frame(1).unwrap().x, 20);
    }

    #[test]
    fn settling_stops_at_the_first_failed_read() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        *fake.steps.lock().unwrap() = [Step::Same, Step::Fails].into();
        assert!(desktop.settle().is_err());
        assert_eq!(*fake.reads.lock().unwrap(), 2);
    }

    #[test]
    fn placing_waits_for_the_app_to_draw_the_window_at_its_new_size() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        *fake.redraw.lock().unwrap() = 12;
        let target = Rect {
            x: 1000,
            y: 0,
            width: 600,
            height: 400,
        };
        let moves = [Move {
            id: 1,
            frame: target,
        }];
        desktop.place(&moves).unwrap();
        assert_eq!(desktop.live_frame(1), Ok(target));
        assert_eq!(fake.moves.lock().unwrap().len(), 1);

        let before = *fake.reads.lock().unwrap();
        fake.steps.lock().unwrap().push_back(Step::Fails);
        assert!(desktop.place(&moves).is_err());
        assert_eq!(*fake.reads.lock().unwrap() - before, 1);
    }

    #[test]
    fn placing_leaves_a_window_that_rests_at_another_size() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        *fake.redraw.lock().unwrap() = usize::MAX;
        let smallest = frame(1000, 0, 700, 500);
        *fake.steps.lock().unwrap() = [Step::Same, Step::Same, Step::Frame(1, smallest)].into();
        let target = Rect {
            x: 1000,
            y: 0,
            width: 600,
            height: 400,
        };
        desktop
            .place(&[Move {
                id: 1,
                frame: target,
            }])
            .unwrap();
        assert_eq!(desktop.live_frame(1), Ok(smallest.into()));
        assert!(*fake.reads.lock().unwrap() < 40, "stops once it rests");
    }

    fn scrolling(desktop: WaylandDesktop) -> impl FnMut() {
        use crate::tiling::{Command, Screen, Tiler, TilingConfig};
        let screens = [Screen {
            id: "monitor-0".into(),
            name: "Display 1".into(),
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 800,
            },
            primary: true,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
        }];
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "layout": "scrolling", "inner": 0, "outer": 0, "scrolling": {"peek": 10}
        }))
        .unwrap();
        let mut tiler = Tiler::new(Box::new(desktop));
        move || {
            for _ in 0..3 {
                tiler
                    .run(Command::Tick { active: true }, &screens, &config)
                    .unwrap();
            }
        }
    }

    fn tiling(desktop: WaylandDesktop) -> impl FnMut() {
        use crate::tiling::{Command, Screen, Tiler, TilingConfig};
        let screens = [Screen {
            id: "monitor-0".into(),
            name: "Display 1".into(),
            work_area: frame(0, 0, 1000, 800).into(),
            primary: true,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
        }];
        let config: TilingConfig =
            serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0})).unwrap();
        let mut tiler = Tiler::new(Box::new(desktop));
        move || {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .unwrap();
        }
    }

    fn frames(fake: &crate::wayland::fake::Fake) -> Vec<super::super::model::Frame> {
        let windows = fake.windows.lock().unwrap();
        windows.iter().map(|window| window.frame).collect()
    }

    fn change(fake: &crate::wayland::fake::Fake, id: WindowId, change: impl FnOnce(&mut Window)) {
        let mut windows = fake.windows.lock().unwrap();
        change(windows.iter_mut().find(|window| window.id == id).unwrap());
    }

    #[test]
    fn a_window_that_takes_its_own_size_a_moment_late_leaves_the_tiles_even() {
        let (fake, desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
        *fake.focused.lock().unwrap() = 1;
        let mut tick = tiling(desktop);
        for _ in 0..3 {
            tick();
        }
        let even = frames(&fake);
        assert_eq!(even, [frame(0, 0, 500, 800), frame(500, 0, 500, 800)]);
        for (width, height) in [(360, 180), (600, 800), (200, 800)] {
            let mut prompt = window(3, 40, "zenity");
            prompt.frame = frame(300, 200, width, height);
            fake.windows.lock().unwrap().push(prompt);
            for _ in 0..30 {
                tick();
                change(&fake, 3, |window| {
                    window.frame.width = width;
                    window.frame.height = height;
                });
            }
            fake.moves.lock().unwrap().clear();
            tick();
            assert!(fake.moves.lock().unwrap().is_empty(), "{width} x {height}");
            fake.windows.lock().unwrap().pop();
            for _ in 0..3 {
                tick();
            }
            let now = frames(&fake);
            assert!(
                now.iter()
                    .zip(&even)
                    .all(|(now, even)| now.width.abs_diff(even.width) <= 2),
                "{width} x {height}: {now:?}"
            );
        }
    }

    #[test]
    fn a_terminal_that_rounds_its_size_snaps_back_when_dragged_by_its_title_bar() {
        for told in [None, Some(false)] {
            let (fake, desktop) = desktop(vec![window(1, 40, "foot"), window(2, 41, "foot")]);
            *fake.focused.lock().unwrap() = 1;
            let mut tick = tiling(desktop);
            for _ in 0..3 {
                tick();
                change(&fake, 2, |window| {
                    window.resized_by_hand = told;
                    window.frame.width = 493;
                    window.frame.height = 789;
                });
            }
            for x in [80, 430] {
                change(&fake, 2, |window| {
                    window.frame = frame(x, 30, 493, 789);
                });
                for _ in 0..3 {
                    tick();
                }
                let now = frames(&fake);
                assert_eq!(now[0], frame(0, 0, 500, 800), "dragged to {x}");
                assert_eq!((now[1].x, now[1].y), (500, 0), "dragged to {x}");
                change(&fake, 2, |window| {
                    window.frame.width = 493;
                    window.frame.height = 789;
                });
                tick();
            }
        }
    }

    #[test]
    fn the_desktops_own_tile_and_maximise_keys_leave_the_neighbour_alone() {
        let told = |id, class| Window {
            resized_by_hand: Some(false),
            ..window(id, 40 + id as i32, class)
        };
        let (fake, desktop) = desktop(vec![told(1, "editor"), told(2, "terminal")]);
        *fake.focused.lock().unwrap() = 2;
        let mut tick = tiling(desktop);
        for _ in 0..3 {
            tick();
        }
        let tiles = frames(&fake);
        change(&fake, 2, |window| window.frame = frame(0, 0, 400, 800));
        for _ in 0..3 {
            tick();
        }
        assert_eq!(frames(&fake), tiles, "tiled to the other side");

        let whole = frame(0, 0, 1000, 800);
        change(&fake, 2, |window| {
            window.maximised = true;
            window.frame = whole;
        });
        for _ in 0..3 {
            tick();
        }
        assert_eq!(frames(&fake), [tiles[0], whole], "maximised");
        change(&fake, 2, |window| {
            window.maximised = false;
            window.frame = frame(480, 10, 480, 700);
        });
        for _ in 0..3 {
            tick();
        }
        assert_eq!(frames(&fake), tiles, "no longer maximised");
    }

    #[test]
    fn dragging_a_border_still_resizes_the_neighbour() {
        for told in [None, Some(true)] {
            let (fake, desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
            *fake.focused.lock().unwrap() = 1;
            let mut tick = tiling(desktop);
            for _ in 0..3 {
                tick();
            }
            if told.is_none() {
                std::thread::sleep(TAKING);
            }
            for width in [540, 620, 700] {
                change(&fake, 1, |window| {
                    window.resized_by_hand = told;
                    window.frame.width = width;
                });
                for _ in 0..3 {
                    tick();
                }
                assert_eq!(
                    frames(&fake),
                    [frame(0, 0, width, 800), frame(width, 0, 1000 - width, 800)],
                    "{told:?}"
                );
            }
        }
    }

    #[test]
    fn a_window_is_not_tiled_until_it_has_been_shown() {
        let (fake, desktop) = desktop(vec![window(1, 40, "editor")]);
        *fake.focused.lock().unwrap() = 1;
        let mut tick = tiling(desktop);
        for _ in 0..3 {
            tick();
        }
        fake.moves.lock().unwrap().clear();
        let mut slow = window(2, 41, "slow");
        slow.shown = Some(false);
        slow.frame = frame(0, 0, 0, 0);
        fake.windows.lock().unwrap().push(slow);
        for _ in 0..3 {
            tick();
        }
        assert!(fake.moves.lock().unwrap().is_empty());
        change(&fake, 2, |window| {
            window.shown = Some(true);
            window.resized_by_hand = Some(false);
            window.frame = frame(200, 100, 640, 480);
        });
        for _ in 0..3 {
            tick();
        }
        let widths: Vec<_> = frames(&fake).iter().map(|frame| frame.width).collect();
        assert_eq!(widths, [500, 500]);
    }

    #[test]
    fn scrolling_centres_a_clicked_side_window_once_the_button_is_up() {
        let (fake, desktop) = desktop(vec![
            window(1, 40, "editor"),
            window(2, 41, "terminal"),
            window(3, 41, "terminal"),
        ]);
        *fake.focused.lock().unwrap() = 1;
        let mut tick = scrolling(desktop);
        let frames = || -> Vec<_> {
            let windows = fake.windows.lock().unwrap();
            windows.iter().map(|w| (w.frame.x, w.frame.width)).collect()
        };
        tick();
        let first = frames();
        assert_eq!(first, [(100, 800), (900, 800), (100, 800)]);
        assert_eq!(*fake.raised.lock().unwrap(), [1]);

        *fake.focused.lock().unwrap() = 2;
        *fake.held.lock().unwrap() = true;
        tick();
        assert_eq!(frames(), first);
        *fake.held.lock().unwrap() = false;
        tick();
        assert_eq!(frames(), [(0, 800), (100, 800), (900, 800)]);
    }

    #[test]
    fn an_old_smaller_size_that_arrives_late_does_not_resize_the_strip() {
        let (fake, desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
        *fake.focused.lock().unwrap() = 1;
        let mut tick = scrolling(desktop);
        let frames = || -> Vec<_> {
            let windows = fake.windows.lock().unwrap();
            windows.iter().map(|w| (w.frame.x, w.frame.width)).collect()
        };
        tick();
        let first = frames();
        assert_eq!(first[0], (100, 800));
        fake.windows.lock().unwrap()[0].frame.width = 320;
        tick();
        assert_eq!(frames(), first);
    }

    #[test]
    fn only_a_window_that_reached_its_size_is_put_back_when_it_shrinks() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor")]);
        desktop.windows().unwrap();
        let target = Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 800,
        };
        let changes = [Move {
            id: 1,
            frame: target,
        }];
        let shrink = |height| fake.windows.lock().unwrap()[0].frame.height = height;
        desktop.apply(&changes);
        shrink(450);
        assert_eq!(desktop.windows().unwrap()[0].frame.height, 450);

        desktop.apply(&changes);
        assert_eq!(desktop.windows().unwrap()[0].frame, target);
        shrink(450);
        assert_eq!(desktop.windows().unwrap()[0].frame, target);
        assert_eq!(desktop.live_frame(1), Ok(target));

        *fake.held.lock().unwrap() = true;
        shrink(600);
        assert_eq!(desktop.windows().unwrap()[0].frame.height, 600);
        *fake.held.lock().unwrap() = false;
        assert_eq!(desktop.windows().unwrap()[0].frame.height, 600);
    }

    #[test]
    fn an_old_size_that_arrives_late_does_not_change_a_windows_display() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), window(2, 40, "editor")]);
        desktop.windows().unwrap();
        let target = |x| Rect {
            x,
            y: 0,
            width: 400,
            height: 800,
        };
        let changes = [1, 2].map(|id| Move {
            id,
            frame: target(600 * (id as i32 - 1)),
        });
        desktop.apply(&changes);
        fake.moves.lock().unwrap().clear();
        let late = |id: usize| {
            fake.windows.lock().unwrap()[id - 1].frame.width = 1280;
        };
        late(2);
        assert_eq!(desktop.windows().unwrap()[1].frame, target(600));
        assert_eq!(*fake.moves.lock().unwrap(), [(2, target(600))]);
        assert_eq!(desktop.live_frame(2).unwrap(), target(600));

        for _ in 1..LATE_SIZE_CORRECTIONS {
            late(2);
            assert_eq!(desktop.windows().unwrap()[1].frame, target(600));
        }
        late(2);
        assert_eq!(desktop.windows().unwrap()[1].frame.width, 1280);

        fake.windows.lock().unwrap()[0].frame = frame(900, 0, 400, 800);
        let moved = desktop.windows().unwrap();
        assert_eq!(moved[0].frame, frame(900, 0, 400, 800).into());
    }

    #[test]
    fn a_window_back_at_its_old_size_is_asked_again_before_tiling_sees_it() {
        let mut tiled = window(2, 40, "editor");
        tiled.frame = frame(427, 8, 427, 800);
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), tiled]);
        *fake.session.lock().unwrap() = Some(crate::wayland::Session::Sway);
        desktop.windows().unwrap();
        let target = Rect {
            x: 432,
            y: 8,
            width: 416,
            height: 784,
        };
        desktop.apply(&[Move {
            id: 2,
            frame: target,
        }]);
        assert_eq!(desktop.windows().unwrap()[1].frame, target);
        fake.moves.lock().unwrap().clear();
        // Sway 1.9 shows a window that just floated at the asked size, then
        // at its old tile size where it was asked to go.
        let old_size = || {
            fake.windows.lock().unwrap()[1].frame = frame(432, 8, 427, 800);
        };

        old_size();
        assert_eq!(desktop.windows().unwrap()[1].frame, target);
        assert_eq!(*fake.moves.lock().unwrap(), [(2, target)]);

        for _ in 1..LATE_SIZE_CORRECTIONS {
            old_size();
            assert_eq!(desktop.windows().unwrap()[1].frame, target);
        }
        old_size();
        assert_eq!(
            desktop.windows().unwrap()[1].frame,
            frame(432, 8, 427, 800).into()
        );
    }

    #[test]
    fn the_other_tiles_make_room_for_a_window_too_wide_for_its_tile() {
        use crate::{
            tiling::{Command, Screen, Tiler, TilingConfig},
            wayland::Session,
        };
        for session in [Session::Kde, Session::Gnome] {
            let mut wide = window(4, 43, "editor");
            wide.frame = frame(300, 100, 360, 300);
            let (fake, desktop) = desktop(vec![
                window(1, 40, "terminal"),
                window(2, 41, "terminal"),
                window(3, 42, "terminal"),
                wide,
            ]);
            *fake.session.lock().unwrap() = Some(session);
            fake.narrowest.lock().unwrap().insert(4, 360);
            let screens: Vec<Screen> = serde_json::from_value(serde_json::json!([{
                "id": "display", "name": "Display", "primary": true,
                "workArea": {"x": 0, "y": 0, "width": 1280, "height": 800},
            }]))
            .unwrap();
            let config: TilingConfig =
                serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0})).unwrap();
            let mut tiler = Tiler::new(Box::new(desktop));
            let mut tick = |times| {
                for _ in 0..times {
                    tiler
                        .run(Command::Tick { active: true }, &screens, &config)
                        .unwrap();
                }
            };
            tick(20);
            let last = fake.windows.lock().unwrap()[3].frame;
            assert_eq!((last.x, last.width), (920, 360), "{session:?}");
            fake.moves.lock().unwrap().clear();
            tick(20);
            assert!(fake.moves.lock().unwrap().is_empty(), "{session:?}");
        }
    }

    #[test]
    fn a_window_resized_to_another_size_after_it_arrived_is_left_alone() {
        let mut tiled = window(2, 40, "editor");
        tiled.frame = frame(427, 8, 427, 800);
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), tiled]);
        *fake.session.lock().unwrap() = Some(crate::wayland::Session::Sway);
        desktop.windows().unwrap();
        let target = Rect {
            x: 432,
            y: 8,
            width: 416,
            height: 784,
        };
        desktop.apply(&[Move {
            id: 2,
            frame: target,
        }]);
        desktop.windows().unwrap();
        fake.moves.lock().unwrap().clear();

        fake.windows.lock().unwrap()[1].frame = frame(432, 8, 500, 784);

        assert_eq!(
            desktop.windows().unwrap()[1].frame,
            frame(432, 8, 500, 784).into()
        );
        assert!(fake.moves.lock().unwrap().is_empty());
    }

    #[test]
    fn workspace_switches_leave_other_gnome_workspaces_alone() {
        let mut elsewhere = window(3, 40, "files");
        elsewhere.current_workspace = Some(false);
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), elsewhere]);
        desktop.windows().unwrap();
        let target = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        desktop.apply(&[
            Move {
                id: 1,
                frame: target,
            },
            Move {
                id: 3,
                frame: target,
            },
        ]);
        assert_eq!(
            fake.moves
                .lock()
                .unwrap()
                .iter()
                .map(|m| m.0)
                .collect::<Vec<_>>(),
            vec![1]
        );
        desktop.set_minimised(3, true).unwrap();
        assert!(!desktop.minimised(3).unwrap());
        desktop.set_minimised(1, true).unwrap();
        assert!(desktop.minimised(1).unwrap());
        // Crash recovery may still show a hidden window there.
        fake.windows.lock().unwrap()[1].minimised = true;
        desktop.set_minimised(3, false).unwrap();
        assert!(!desktop.minimised(3).unwrap());
    }

    #[test]
    fn moves_focuses_hides_and_closes_through_the_extension() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
        let target = Rect {
            x: 0,
            y: 0,
            width: 500,
            height: 800,
        };
        desktop.apply(&[Move {
            id: 1,
            frame: target,
        }]);
        assert_eq!(desktop.live_frame(1).unwrap(), target);
        desktop.focus(2).unwrap();
        assert_eq!(desktop.focused().unwrap(), 2);
        let app = desktop.focused_window_app().unwrap();
        assert_eq!(app.window, Some(2));
        assert_eq!(app.name.as_deref(), Some("terminal"));
        desktop.set_minimised(1, true).unwrap();
        assert!(desktop.minimised(1).unwrap());
        // Hidden for another Workspace, it stays observed so a switch back
        // can focus it; a window the user hid is not.
        assert_eq!(desktop.windows().unwrap().len(), 2);
        assert_eq!(desktop.live_frame(1).unwrap(), target);
        fake.hide_for_user(2).unwrap();
        assert_eq!(
            desktop
                .windows()
                .unwrap()
                .iter()
                .map(|w| w.id)
                .collect::<Vec<_>>(),
            vec![1]
        );
        desktop.focus(1).unwrap();
        assert!(!desktop.minimised(1).unwrap());
        fake.windows.lock().unwrap()[1].minimised = false;
        desktop.close(2).unwrap();
        assert!(desktop.live_frame(2).is_err());
        assert_eq!(fake.moves.lock().unwrap().len(), 1);
        assert_eq!(desktop.pointer(), Some((1, 2)));
        *fake.focused.lock().unwrap() = 0;
        assert!(desktop.focused().is_err());
        assert!(desktop.focused_window_app().is_none());
        // Nimble's own window is never the focus a Workspace remembers.
        let mut own = window(9, 50, "nimble");
        own.nimble = true;
        fake.windows.lock().unwrap().push(own);
        *fake.focused.lock().unwrap() = 9;
        assert!(desktop.focused().is_err());
    }

    #[test]
    fn recovers_hidden_windows_after_a_crash_on_any_gnome_workspace() {
        let mut hidden = window(7, 40, "editor");
        hidden.minimised = true;
        hidden.current_workspace = Some(false);
        let (fake, desktop) = desktop(vec![hidden]);
        let identity = desktop.isolation_identity(7).unwrap();
        assert_eq!((identity.pid, identity.started.0), (40, 900));
        assert_eq!(identity.identifier, "editor");
        let topology = desktop.isolation_topology().unwrap();
        assert!(!desktop.isolation_window_visible(&identity, &topology));

        // A new Nimble finds the same window and can show it again.
        let mut fresh = WaylandDesktop::new(fake.clone());
        let (id, _) = fresh.resolve_isolation(&identity).unwrap().unwrap();
        assert_eq!(id, 7);
        fresh.set_minimised(id, false).unwrap();
        assert!(fresh.isolation_window_visible(&identity, &topology));

        // A different process that reused the window id is not recovered.
        let stranger = Identity {
            started: (1, 0),
            ..identity.clone()
        };
        assert_eq!(fresh.resolve_isolation(&stranger).unwrap(), None);
        let other_class = Identity {
            identifier: "other".into(),
            ..identity
        };
        assert_eq!(fresh.resolve_isolation(&other_class).unwrap(), None);
        assert!(fresh.isolation_identity(99).is_err());
    }

    #[test]
    fn a_held_read_lasts_until_nimble_changes_a_window_or_lets_go() {
        let (fake, mut desktop) = desktop(vec![window(1, 40, "editor"), window(2, 41, "terminal")]);
        let reads = || *fake.reads.lock().unwrap();
        desktop.hold_reads(true);
        assert!(!desktop.minimised(1).unwrap());
        assert!(!desktop.minimised(2).unwrap());
        assert_eq!(reads(), 1);
        desktop.set_minimised(1, true).unwrap();
        assert!(desktop.minimised(1).unwrap());
        assert!(!desktop.minimised(2).unwrap());
        assert_eq!(reads(), 2);
        desktop.hold_reads(false);
        fake.windows.lock().unwrap()[1].minimised = true;
        assert!(desktop.minimised(2).unwrap());
        assert!(desktop.minimised(1).unwrap());
        assert_eq!(reads(), 4);
    }

    #[test]
    fn a_workspace_switch_reads_the_windows_no_more_often_when_there_are_more() {
        use crate::tiling::{DeskView, Screen, isolation};
        let reads_for = |count: WindowId| {
            let (fake, mut desktop) =
                desktop((1..=count * 2).map(|id| window(id, 40, "editor")).collect());
            let folder = tempfile::tempdir().unwrap();
            let mut isolation = isolation::Isolation::open(Ok(folder.path().join("recovery.json")));
            let windows = desktop.windows().unwrap();
            let screens = [Screen {
                id: "A".into(),
                name: "A".into(),
                work_area: frame(0, 0, 1000, 800).into(),
                primary: true,
                built_in: false,
                app_kit_screen_index: None,
                former_name: None,
                dpi: None,
                bounds: None,
            }];
            let mut view = DeskView {
                members: (1..=count * 2)
                    .map(|id| (id, if id <= count { "1" } else { "2" }.to_owned()))
                    .collect(),
                displays: [("1", "A"), ("2", "A")]
                    .map(|(desk, display)| (desk.to_owned(), display.to_owned()))
                    .into(),
                ..DeskView::default()
            };
            let topology = desktop.isolation_topology().unwrap();
            let mut reads = 0;
            for desk in ["1", "2", "1"] {
                view.selected.insert("A".into(), desk.into());
                let before = *fake.reads.lock().unwrap();
                isolation
                    .switch(
                        &mut desktop,
                        isolation::Switch {
                            topology: topology.clone(),
                            screens: &screens,
                            view: &view,
                            windows: &windows,
                            display: "A",
                            selection_only: true,
                            unparked_transfers: &[],
                            transfers: &[],
                        },
                    )
                    .unwrap();
                reads = *fake.reads.lock().unwrap() - before;
                for window in fake.windows.lock().unwrap().iter() {
                    assert_eq!(window.minimised, view.members[&window.id] != desk);
                }
            }
            reads
        };
        let few = reads_for(1);
        assert_eq!(reads_for(6), few);
        assert!(few <= 9, "{few} reads");
    }
}
