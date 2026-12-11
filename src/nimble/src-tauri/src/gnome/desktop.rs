//! The tiling backend for GNOME Wayland, carried out by Nimble's extension.
//! Hidden Workspace windows are minimised, so they stay reachable from the
//! dock and overview if Nimble or the extension stops.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use super::{
    PROTOCOL, Window,
    client::{Extension, Shell},
};
use crate::{
    backoff::{self, Clock, Rest, SystemClock},
    tiling::{
        Desktop, FocusedWindowApp, Hiding, Move, Observed, Rect, Support, WindowHandle, WindowId,
        isolation::{Identity, IdentityError, Topology},
    },
};

const SETTLE: Rest = Rest {
    hold: Duration::from_millis(60),
    limit: Duration::from_millis(600),
    poll: Duration::from_millis(15),
};
const PLACED: Rest = Rest {
    hold: Duration::from_millis(200),
    ..SETTLE
};

pub struct GnomeDesktop {
    shell: Arc<dyn Extension>,
    known: BTreeMap<WindowId, Window>,
    clock: Box<dyn Clock>,
}

impl GnomeDesktop {
    /// The backend, when the extension is running and speaks this protocol.
    pub fn connect() -> Option<Self> {
        if !super::in_gnome_wayland() {
            return None;
        }
        let shell = Shell::shared().ok()?;
        (shell.protocol().ok()? == PROTOCOL).then(|| Self::new(shell))
    }

    pub fn new(shell: Arc<dyn Extension>) -> Self {
        Self::with_clock(shell, Box::new(SystemClock))
    }

    pub(crate) fn with_clock(shell: Arc<dyn Extension>, clock: Box<dyn Clock>) -> Self {
        Self {
            shell,
            known: BTreeMap::new(),
            clock,
        }
    }

    fn refresh(&mut self) -> Result<&BTreeMap<WindowId, Window>, String> {
        self.known = self
            .shell
            .windows()?
            .into_iter()
            .map(|window| (window.id, window))
            .collect();
        Ok(&self.known)
    }

    /// A known window on another GNOME workspace. Nimble keeps it as a
    /// Workspace member but never hides or moves it from there.
    fn elsewhere(&self, id: WindowId) -> bool {
        self.known
            .get(&id)
            .is_some_and(|window| !window.on_current_workspace())
    }

    fn fresh(&self, id: WindowId) -> Result<Window, String> {
        self.shell
            .windows()?
            .into_iter()
            .find(|window| window.id == id)
            .ok_or_else(|| "The window closed.".into())
    }
}

impl Desktop for GnomeDesktop {
    fn support(&self) -> Support {
        // Dragging tiled windows and retiling animation are out of scope here.
        Support {
            management: true,
            layout: true,
            drag: false,
            animation: false,
            automation: true,
        }
    }

    fn hiding(&self) -> Hiding {
        Hiding::Minimise
    }

    fn minimised(&self, id: WindowId) -> Result<bool, String> {
        Ok(self.fresh(id)?.minimised)
    }

    fn set_minimised(&mut self, id: WindowId, minimised: bool) -> Result<(), String> {
        // Showing a window again is always safe and lets crash recovery bring
        // back hidden windows wherever they are; hiding leaves other GNOME
        // workspaces alone.
        if minimised && self.elsewhere(id) {
            return Ok(());
        }
        self.shell.set_minimised(id, minimised)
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
        backoff::wait_still(&*self.clock, &SETTLE, || {
            let windows = self.shell.windows()?.into_iter().filter(|window| {
                window.manageable() && !window.minimised && window.on_current_workspace()
            });
            let frames: Vec<_> = windows.map(|window| (window.id, window.frame)).collect();
            Ok::<_, String>(frames)
        })?;
        Ok(true)
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        Ok(self
            .refresh()?
            .values()
            // As on Windows, windows Nimble hid for another Workspace stay
            // observed, at the frame they come back to, so switching to their
            // Workspace can focus them. Windows the user minimised do not.
            .filter(|window| {
                window.manageable()
                    && (!window.minimised || window.hidden_by_nimble)
                    && window.on_current_workspace()
            })
            .map(Window::observed)
            .collect())
    }

    /// Like Windows and X11, Nimble's own windows, dialogs and other windows
    /// it does not tile are not an eligible focus.
    fn focused(&self) -> Result<WindowId, String> {
        match self.shell.focused()? {
            0 => Err("No eligible focused window.".into()),
            id if self
                .known
                .get(&id)
                .cloned()
                .or_else(|| self.fresh(id).ok())
                .is_some_and(|window| window.manageable()) =>
            {
                Ok(id)
            }
            _ => Err("No eligible focused window.".into()),
        }
    }

    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        let id = self.shell.focused().ok().filter(|id| *id != 0)?;
        let window = self.fresh(id).ok()?;
        Some(FocusedWindowApp {
            window: window.manageable().then_some(id),
            name: Some(window.app_name()),
            bundle_id: None,
            app_ids: window.observed().app_ids,
        })
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        self.shell.pointer().ok()
    }

    fn button_down(&self) -> bool {
        self.shell.button_held().unwrap_or(false)
    }

    /// Nimble leaves windows alone while the screen is locked, and puts the
    /// layout back once it is unlocked.
    fn away(&mut self) -> bool {
        self.shell.locked().unwrap_or(false)
    }

    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        Ok(self.fresh(id)?.frame.into())
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        self.shell.focus(id)
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        self.shell.raise(id)
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.shell.close(id)
    }

    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        let displays = self.shell.displays()?;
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
        let started = self
            .shell
            .process_start(window.pid)
            .ok_or(IdentityError::Window {
                number: Some(number),
                reason: "This window has no recoverable identity.",
            })?;
        Ok(Identity {
            pid: window.pid,
            started: (started, 0),
            bundle_id: window.desktop_id().unwrap_or_default(),
            identifier: window.wm_class.clone(),
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        // Mutter keeps window ids for the whole session, so after a crash the
        // same id still names the same window if its process is unchanged.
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
            || self.shell.process_start(window.pid) != Some(identity.started.0)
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

    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        let targets: BTreeMap<WindowId, Rect> = moves
            .iter()
            .filter(|change| !self.elsewhere(change.id))
            .map(|change| (change.id, change.frame))
            .collect();
        let shell = self.shell.clone();
        let frames = || -> Result<BTreeMap<WindowId, Rect>, String> {
            let windows = shell.windows()?.into_iter();
            Ok(windows
                .filter(|window| targets.contains_key(&window.id))
                .map(|window| (window.id, window.frame.into()))
                .collect())
        };
        let before = frames()?;
        self.apply(moves);
        let reached =
            |now: &BTreeMap<WindowId, Rect>| now.iter().all(|(id, at)| targets[id] == *at);
        backoff::wait_placed(&*self.clock, &PLACED, &before, reached, frames)
    }

    fn apply(&mut self, moves: &[Move]) {
        for change in moves.iter().filter(|change| !self.elsewhere(change.id)) {
            if let Err(error) = self.shell.move_window(change.id, change.frame) {
                eprintln!("Nimble could not move a GNOME window. {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gnome::fake::{Step, desktop, frame, window};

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

    #[test]
    fn scrolling_centres_a_clicked_side_window_once_the_button_is_up() {
        use crate::tiling::{Command, Screen, Tiler, TilingConfig};
        let (fake, desktop) = desktop(vec![
            window(1, 40, "editor"),
            window(2, 41, "terminal"),
            window(3, 41, "terminal"),
        ]);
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
            dpi: None,
            bounds: None,
        }];
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "layout": "scrolling", "inner": 0, "outer": 0, "scrolling": {"peek": 10}
        }))
        .unwrap();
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
        let mut fresh = GnomeDesktop::new(fake.clone());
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
}
