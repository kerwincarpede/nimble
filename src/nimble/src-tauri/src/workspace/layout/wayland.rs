use std::{collections::BTreeMap, sync::Arc, thread, time::Duration};

use crate::runtime::action::AppId;
use crate::wayland::{
    Compositor,
    model::{Frame, Window as ShellWindow},
};

use super::{
    Display, Rect, RunningApp, Screen, Window, WindowAccess,
    leader::{LeaderWindow, MinimiseRequest},
};

pub(in crate::workspace) struct Desktop {
    compositor: Arc<dyn Compositor>,
}

struct App<'a> {
    id: &'a str,
    class: Option<String>,
}

impl<'a> App<'a> {
    fn of(app: &'a AppId) -> Option<Self> {
        let AppId::DesktopId { id } = app else {
            return None;
        };
        let id = id.strip_suffix(".desktop").unwrap_or(id);
        Some(Self {
            id,
            class: super::x11::startup_class(id),
        })
    }
}

fn belongs(window: &ShellWindow, app: Option<&App>) -> bool {
    let Some(App { id, class }) = app else {
        return false;
    };
    let named = |name: &str| {
        !name.is_empty()
            && class
                .as_ref()
                .is_some_and(|class| class.eq_ignore_ascii_case(name))
    };
    named(&window.wm_class)
        || named(&window.app_id)
        || window
            .desktop_id()
            .is_some_and(|own| own.eq_ignore_ascii_case(id))
        || (!window.wm_class.is_empty() && window.wm_class.eq_ignore_ascii_case(id))
        || id
            .rsplit('.')
            .next()
            .is_some_and(|last| window.wm_class.eq_ignore_ascii_case(last))
}

fn rect(frame: Frame) -> Rect {
    Rect {
        x: frame.x,
        y: frame.y,
        width: frame.width,
        height: frame.height,
    }
}

fn shell_rect(rect: Rect) -> crate::tiling::Rect {
    crate::tiling::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// Checks per placement request, 60 ms apart.
const PLACE_CHECKS: usize = 8;

/// The window is where it was asked to go. Apps with size steps or a fixed
/// size, such as Calculator, may stop a little short, as on X11.
fn landed(frame: Rect, target: Rect) -> bool {
    frame.near(target, 2)
        || (frame.x.abs_diff(target.x) <= 2
            && frame.y.abs_diff(target.y) <= 2
            && frame.width <= target.width
            && frame.height <= target.height
            && frame.width.abs_diff(target.width) <= 24
            && frame.height.abs_diff(target.height) <= 24)
}

fn handle(window: &ShellWindow) -> (u32, String) {
    (
        u32::try_from(window.id).unwrap_or(u32::MAX),
        window.title.clone(),
    )
}

impl Desktop {
    pub(in crate::workspace) fn open() -> Option<Self> {
        crate::wayland::compositor().map(Self::new)
    }

    fn name(&self) -> &'static str {
        self.compositor.session().name()
    }

    pub(in crate::workspace) fn new(compositor: Arc<dyn Compositor>) -> Self {
        Self { compositor }
    }

    fn all(&self) -> Result<Vec<ShellWindow>, String> {
        self.compositor.windows()
    }

    fn window(&self, id: u64) -> Option<ShellWindow> {
        self.all().ok()?.into_iter().find(|window| window.id == id)
    }

    fn app_windows(&self, app: &AppId) -> Result<Vec<ShellWindow>, String> {
        let app = App::of(app);
        Ok(self
            .all()?
            .into_iter()
            .filter(|window| window.manageable() && window.on_current_workspace() && window.shown())
            .filter(|window| belongs(window, app.as_ref()))
            .collect())
    }

    pub(in crate::workspace) fn foreground(&self) -> Option<usize> {
        let id = self.compositor.focused().ok().filter(|id| *id != 0)?;
        usize::try_from(id).ok()
    }

    pub(in crate::workspace) fn cut_key(&self, handle: &(u32, String)) -> usize {
        handle.0 as usize
    }

    /// The app's windows, the one in front first.
    pub(in crate::workspace) fn recent_windows(
        &self,
        app: &AppId,
    ) -> Result<Vec<Window<(u32, String)>>, String> {
        let front = self.foreground();
        let mut windows = self.windows(app)?;
        windows.sort_by_key(|window| Some(window.handle.0 as usize) != front);
        Ok(windows)
    }

    pub(in crate::workspace) fn check_access(&self) -> Result<(), String> {
        self.compositor.displays().map(|_| ())
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(self
            .compositor
            .displays()?
            .iter()
            .map(|display| Display {
                id: display.id.clone(),
                name: display.name.clone(),
                work_area: rect(display.work_area),
                primary: display.primary,
                former_name: None,
                screen: Screen {
                    built_in: false,
                    bounds: Some(rect(display.frame)),
                    resolution: Some((
                        (f64::from(display.frame.width) * display.scale).round() as i32,
                        (f64::from(display.frame.height) * display.scale).round() as i32,
                    )),
                },
            })
            .collect())
    }

    pub(super) fn leader_windows(&self, app: &AppId) -> Result<Vec<LeaderWindow>, String> {
        let app = App::of(app);
        Ok(self
            .all()?
            .into_iter()
            .filter(|window| {
                window.normal
                    && !window.transient
                    && !window.nimble
                    && belongs(window, app.as_ref())
            })
            .map(|window| LeaderWindow {
                id: window.id,
                pid: u32::try_from(window.pid).unwrap_or_default(),
            })
            .collect())
    }

    pub(super) fn leader_owner(&self, window: LeaderWindow) -> u64 {
        window.id
    }

    pub(super) fn pid(&self, window: u32) -> Option<u32> {
        let found = self.window(u64::from(window))?;
        u32::try_from(found.pid).ok()
    }

    pub(super) fn leader_front(&self) -> Option<u64> {
        self.compositor.focused().ok().filter(|id| *id != 0)
    }

    fn same(&self, selected: LeaderWindow) -> Option<ShellWindow> {
        self.window(selected.id)
            .filter(|window| u32::try_from(window.pid).unwrap_or_default() == selected.pid)
    }

    pub(super) fn leader_minimised(&self, selected: LeaderWindow) -> bool {
        self.window(selected.id)
            .is_some_and(|window| window.minimised)
    }

    pub(super) fn leader_minimising(&self, _: LeaderWindow) -> bool {
        false
    }

    pub(super) fn set_leader_minimised(
        &self,
        selected: LeaderWindow,
        minimise: bool,
    ) -> Result<MinimiseRequest, String> {
        if self.same(selected).is_none() {
            return Err("The application window closed or changed.".into());
        }
        if minimise {
            self.compositor.hide_for_user(selected.id)?;
        } else {
            self.compositor.set_minimised(selected.id, false)?;
            self.compositor.focus(selected.id)?;
        }
        let observed = crate::backoff::wait_until(
            || self.leader_minimised(selected) == minimise,
            Duration::from_millis(450),
            Duration::from_millis(15),
        );
        if observed {
            Ok(MinimiseRequest { observed })
        } else {
            Err(format!(
                "{} did not change the application's minimised state.",
                self.name()
            ))
        }
    }

    pub(super) fn focus_leader_window(&self, selected: LeaderWindow) -> Result<(), String> {
        if self.same(selected).is_none() {
            return Err("The window changed before it could be focused.".into());
        }
        // GNOME brings the window's workspace forward as it activates it.
        self.compositor.focus(selected.id)?;
        if crate::backoff::wait_until(
            || self.leader_front() == Some(selected.id),
            Duration::from_millis(450),
            Duration::from_millis(15),
        ) {
            Ok(())
        } else {
            Err(format!(
                "{} did not focus the application window.",
                self.name()
            ))
        }
    }

    pub(super) fn show_window(&self, id: u64) -> Result<(), String> {
        let window = self
            .window(id)
            .ok_or("The window closed before it could be shown.")?;
        if window.minimised {
            self.compositor.set_minimised(id, false)?;
        }
        self.compositor.focus(id)
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        let mut apps: BTreeMap<String, String> = BTreeMap::new();
        for window in self.all().unwrap_or_default() {
            if !window.normal || window.nimble {
                continue;
            }
            let Some(id) = crate::wayland::apps::entry_id(&window).or_else(|| window.desktop_id())
            else {
                continue;
            };
            apps.entry(id).or_insert_with(|| window.app_name());
        }
        apps.into_iter()
            .map(|(id, name)| RunningApp {
                name,
                app: AppId::DesktopId { id },
            })
            .collect()
    }

    pub(in crate::workspace) fn window_key(&self, (window, _): &(u32, String)) -> Option<String> {
        self.window(u64::from(*window))
            .filter(|found| found.manageable() && (!found.minimised || found.hidden_by_nimble))
            .map(|_| window.to_string())
    }

    fn verify(&self, (window, title): &(u32, String), app: &AppId) -> Result<ShellWindow, String> {
        let app = App::of(app);
        self.window(u64::from(*window))
            .filter(|found| &found.title == title && belongs(found, app.as_ref()))
            .ok_or_else(|| super::WINDOW_CHANGED.into())
    }
}

impl WindowAccess for Desktop {
    type Handle = (u32, String);

    fn app_identity(&self, app: &AppId) -> super::WindowIdentity {
        super::x11::app_identity(app)
    }

    fn window_identity(&self, (window, _): &Self::Handle, _: &AppId) -> super::WindowIdentity {
        super::WindowIdentity {
            wm_class: self
                .window(u64::from(*window))
                .map(|found| found.wm_class)
                .filter(|class| !class.is_empty()),
            ..super::WindowIdentity::default()
        }
    }

    fn kind(&self, (window, _): &Self::Handle) -> super::WindowKind {
        match self.window(u64::from(*window)) {
            Some(found) if found.minimised && !found.hidden_by_nimble => {
                super::WindowKind::Minimised
            }
            Some(found) if found.manageable() => super::WindowKind::Main,
            _ => super::WindowKind::Other,
        }
    }

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        // A window the user minimised, as a Leader Cut hide does, is still
        // the Bench's to place.
        Ok(self
            .app_windows(app)?
            .iter()
            .map(|window| Window {
                handle: handle(window),
                title: window.title.clone(),
                frame: rect(window.frame),
            })
            .collect())
    }

    fn restore(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        let found = self.verify(window, app)?;
        if found.minimised && !found.hidden_by_nimble {
            self.compositor.set_minimised(found.id, false)?;
        }
        Ok(())
    }

    fn place(&self, window: &Self::Handle, app: &AppId, target: Rect) -> Result<(), String> {
        let found = self.verify(window, app)?;
        if found.fullscreen {
            return Err("Leave full screen, then try again.".into());
        }
        if found.hidden_by_nimble {
            return Err("The window is in a hidden Workspace.".into());
        }
        if found.minimised {
            self.compositor.set_minimised(found.id, false)?;
        }
        // A new window can still resize itself after its first frame, so ask
        // again if it has not landed half way through the wait.
        for attempt in 0..2 {
            self.compositor
                .place_bench_window(found.id, shell_rect(target))?;
            for _ in 0..PLACE_CHECKS {
                if self
                    .window(found.id)
                    .is_some_and(|now| landed(rect(now.frame), target))
                {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(60));
            }
            if attempt == 0 && self.verify(window, app)?.minimised {
                break;
            }
        }
        Err(format!(
            "{} or the application did not accept the requested placement. Leave full screen and check its minimum window size.",
            self.name()
        ))
    }

    fn focus(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        let found = self.verify(window, app)?;
        self.compositor.focus(found.id)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{
        tiling::{Move, WindowId},
        wayland::{Session, model::Display as ShellDisplay},
    };

    #[derive(Default)]
    struct Fake {
        windows: Mutex<Vec<ShellWindow>>,
        focused: Mutex<WindowId>,
    }

    impl Compositor for Fake {
        fn session(&self) -> Session {
            Session::Gnome
        }
        fn displays(&self) -> Result<Vec<ShellDisplay>, String> {
            Ok(vec![ShellDisplay {
                id: "monitor-0".into(),
                name: "Display 1".into(),
                work_area: Frame {
                    x: 0,
                    y: 32,
                    width: 1000,
                    height: 768,
                },
                primary: true,
                ..ShellDisplay::default()
            }])
        }
        fn windows(&self) -> Result<Vec<ShellWindow>, String> {
            Ok(self.windows.lock().unwrap().clone())
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(*self.focused.lock().unwrap())
        }
        fn pointer(&self) -> Result<(i32, i32), String> {
            Ok((0, 0))
        }
        fn raise(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
        fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
            let mut windows = self.windows.lock().unwrap();
            for change in moves {
                let window = windows
                    .iter_mut()
                    .find(|w| w.id == change.id)
                    .ok_or("gone")?;
                window.frame = change.frame.into();
            }
            Ok(())
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            *self.focused.lock().unwrap() = id;
            let mut windows = self.windows.lock().unwrap();
            if let Some(window) = windows.iter_mut().find(|w| w.id == id) {
                window.minimised = false;
                window.hidden_by_nimble = false;
            }
            Ok(())
        }
        // Like the extension: Workspace hiding marks the window as hidden by
        // Nimble, a Leader Cut hide does not.
        fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
            let mut windows = self.windows.lock().unwrap();
            let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
            window.minimised = minimised;
            window.hidden_by_nimble = minimised;
            Ok(())
        }
        fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
            let mut windows = self.windows.lock().unwrap();
            let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
            window.minimised = true;
            window.hidden_by_nimble = false;
            Ok(())
        }
        fn close(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
    }

    impl Fake {
        /// The app shows its window again, as activating it does. Like the
        /// extension, this keeps any mark Nimble's Workspace hiding left.
        fn app_shows(&self, id: WindowId) {
            let mut windows = self.windows.lock().unwrap();
            let window = windows.iter_mut().find(|w| w.id == id).unwrap();
            window.minimised = false;
        }

        fn hidden_by_nimble(&self, id: WindowId) -> bool {
            self.windows
                .lock()
                .unwrap()
                .iter()
                .any(|w| w.id == id && w.hidden_by_nimble)
        }
    }

    fn window(id: WindowId, app_id: &str, current: bool) -> ShellWindow {
        ShellWindow {
            id,
            pid: 40,
            title: format!("Window {id}"),
            wm_class: app_id.rsplit('.').next().unwrap().to_lowercase(),
            app_id: app_id.into(),
            frame: Frame {
                x: 5,
                y: 5,
                width: 300,
                height: 200,
            },
            normal: true,
            current_workspace: Some(current),
            ..ShellWindow::default()
        }
    }

    fn desktop(windows: Vec<ShellWindow>) -> (Arc<Fake>, Desktop) {
        let fake = Arc::new(Fake {
            windows: Mutex::new(windows),
            ..Fake::default()
        });
        (fake.clone(), Desktop::new(fake))
    }

    fn app(id: &str) -> AppId {
        AppId::DesktopId { id: id.into() }
    }

    #[test]
    fn captures_and_places_bench_windows_on_this_gnome_workspace() {
        let (_, desktop) = desktop(vec![
            window(1, "org.gnome.TextEditor", true),
            window(2, "org.gnome.TextEditor", false),
            window(3, "org.gnome.Nautilus", true),
        ]);
        let editor = app("org.gnome.TextEditor");
        let windows = desktop.windows(&editor).unwrap();
        assert_eq!(windows.len(), 1);
        let target = Rect {
            x: 0,
            y: 32,
            width: 500,
            height: 768,
        };
        desktop.place(&windows[0].handle, &editor, target).unwrap();
        assert_eq!(desktop.windows(&editor).unwrap()[0].frame, target);
        // A window that changed title is not moved by mistake.
        let stale = (1, "Old title".to_string());
        assert!(desktop.place(&stale, &editor, target).is_err());
        let displays = desktop.displays().unwrap();
        assert_eq!(displays[0].work_area.y, 32);
        assert!(displays[0].primary);
        let running = desktop.running_apps();
        assert_eq!(running.len(), 2);
        assert!(running.iter().any(|r| r.app == editor));
        assert_eq!(desktop.window_key(&(3, String::new())), Some("3".into()));
        assert_eq!(
            desktop
                .window_identity(&(3, String::new()), &editor)
                .wm_class
                .as_deref(),
            Some("nautilus")
        );
    }

    #[test]
    fn a_bench_places_a_window_a_leader_cut_hid_once_the_app_shows_it() {
        let (fake, desktop) = desktop(vec![window(1, "org.gnome.Calculator", true)]);
        let calculator = app("org.gnome.Calculator");
        let selected = desktop.leader_windows(&calculator).unwrap()[0];
        desktop.set_leader_minimised(selected, true).unwrap();
        // The Leader Cut hide is the user's, not a hidden Workspace window.
        assert!(!fake.hidden_by_nimble(1));
        fake.app_shows(1);
        let windows = desktop.windows(&calculator).unwrap();
        assert_eq!(windows.len(), 1);
        let target = Rect {
            x: 0,
            y: 32,
            width: 500,
            height: 768,
        };
        desktop
            .place(&windows[0].handle, &calculator, target)
            .unwrap();
        assert_eq!(desktop.windows(&calculator).unwrap()[0].frame, target);
    }

    #[test]
    fn leader_cuts_focus_and_hide_an_app() {
        let (fake, desktop) = desktop(vec![
            window(1, "org.gnome.TextEditor", true),
            window(3, "org.gnome.Nautilus", true),
        ]);
        let editor = app("org.gnome.TextEditor");
        let windows = desktop.leader_windows(&editor).unwrap();
        assert_eq!(windows, vec![LeaderWindow { id: 1, pid: 40 }]);
        desktop.focus_leader_window(windows[0]).unwrap();
        assert_eq!(desktop.leader_front(), Some(1));
        assert_eq!(desktop.foreground(), Some(1));
        assert!(
            desktop
                .set_leader_minimised(windows[0], true)
                .unwrap()
                .observed
        );
        assert!(desktop.leader_minimised(windows[0]));
        assert!(
            desktop
                .set_leader_minimised(windows[0], false)
                .unwrap()
                .observed
        );
        assert!(!desktop.leader_minimised(windows[0]));
        let stranger = LeaderWindow { id: 1, pid: 99 };
        assert!(desktop.focus_leader_window(stranger).is_err());
        *fake.focused.lock().unwrap() = 3;
        assert_eq!(desktop.recent_windows(&editor).unwrap().len(), 1);
    }

    #[test]
    fn showing_a_window_reads_again_whether_it_is_minimised() {
        let (fake, desktop) = desktop(vec![
            window(1, "teams-for-linux", true),
            window(3, "org.gnome.Nautilus", true),
        ]);
        *fake.focused.lock().unwrap() = 3;
        fake.windows.lock().unwrap()[0].minimised = true;
        desktop.show_window(1).unwrap();
        assert_eq!(desktop.leader_front(), Some(1));
        assert!(!fake.windows.lock().unwrap()[0].minimised);
        assert!(desktop.show_window(9).is_err(), "a closed window");
    }

    #[test]
    fn bench_waits_until_gnome_has_shown_a_new_window() {
        let mut new = window(1, "org.gnome.Calculator", true);
        new.shown = Some(false);
        let (fake, desktop) = desktop(vec![new]);
        let calculator = app("org.gnome.Calculator");
        assert!(desktop.windows(&calculator).unwrap().is_empty());
        fake.windows.lock().unwrap()[0].shown = Some(true);
        assert_eq!(desktop.windows(&calculator).unwrap().len(), 1);
    }

    #[test]
    fn a_bench_shows_and_places_a_window_a_leader_cut_hid() {
        let (fake, desktop) = desktop(vec![window(1, "org.gnome.Calculator", true)]);
        let calculator = app("org.gnome.Calculator");
        let selected = desktop.leader_windows(&calculator).unwrap()[0];
        desktop.set_leader_minimised(selected, true).unwrap();
        let windows = desktop.windows(&calculator).unwrap();
        assert_eq!(windows.len(), 1);
        let target = Rect {
            x: 0,
            y: 32,
            width: 500,
            height: 768,
        };
        desktop
            .place(&windows[0].handle, &calculator, target)
            .unwrap();
        let now = fake.windows.lock().unwrap()[0].clone();
        assert!(!now.minimised);
        assert_eq!(rect(now.frame), target);
    }

    #[test]
    fn bench_restores_a_window_you_minimised_but_not_one_nimble_hid() {
        let (fake, desktop) = desktop(vec![
            window(1, "org.gnome.Calculator", true),
            window(2, "org.gnome.TextEditor", true),
        ]);
        fake.hide_for_user(1).unwrap();
        fake.set_minimised(2, true).unwrap();
        for (id, name) in [(1, "org.gnome.Calculator"), (2, "org.gnome.TextEditor")] {
            let app = app(name);
            let found = desktop.windows(&app).unwrap();
            desktop.restore(&found[0].handle, &app).unwrap();
            let minimised = fake.windows.lock().unwrap()[id - 1].minimised;
            assert_eq!(minimised, id == 2);
        }
    }

    #[test]
    fn bench_never_shows_a_window_hidden_for_another_workspace_by_placing_it() {
        let (fake, desktop) = desktop(vec![
            window(1, "org.gnome.Calculator", true),
            window(2, "org.gnome.TextEditor", true),
        ]);
        // Hidden for Beta, then unminimised by the app as it was launched again.
        fake.set_minimised(1, true).unwrap();
        fake.app_shows(1);
        assert!(fake.hidden_by_nimble(1));
        let calculator = app("org.gnome.Calculator");
        let found = desktop.windows(&calculator).unwrap();
        let target = Rect {
            x: 0,
            y: 32,
            width: 500,
            height: 768,
        };
        assert!(
            desktop
                .place(&found[0].handle, &calculator, target)
                .is_err()
        );
        fake.set_minimised(1, true).unwrap();
        assert!(
            desktop
                .place(&found[0].handle, &calculator, target)
                .is_err()
        );
        assert!(fake.windows.lock().unwrap()[0].minimised);
        assert_eq!(desktop.window_key(&found[0].handle), Some("1".into()));
        assert_eq!(desktop.pid(1), Some(40));
        // Showing it from Nimble, as switching to Beta does, clears the mark.
        fake.set_minimised(1, false).unwrap();
        desktop
            .place(&found[0].handle, &calculator, target)
            .unwrap();
    }

    #[test]
    fn a_window_that_stops_a_little_short_counts_as_placed() {
        let target = Rect {
            x: 0,
            y: 32,
            width: 500,
            height: 400,
        };
        let short = Rect {
            width: 490,
            height: 380,
            ..target
        };
        assert!(landed(short, target));
        assert!(!landed(Rect { x: 40, ..target }, target));
        assert!(!landed(
            Rect {
                width: 520,
                ..target
            },
            target
        ));
    }

    #[test]
    fn apps_match_by_desktop_id_or_window_class() {
        let owns = |window: &ShellWindow, app: AppId| belongs(window, App::of(&app).as_ref());
        let editor = window(1, "org.gnome.TextEditor", true);
        assert!(owns(&editor, app("org.gnome.TextEditor")));
        assert!(owns(&editor, app("org.gnome.TextEditor.desktop")));
        assert!(!owns(&editor, app("org.gnome.Nautilus")));
        let firefox = ShellWindow {
            wm_class: "firefox".into(),
            ..ShellWindow::default()
        };
        assert!(owns(&firefox, app("firefox")));
        assert!(owns(&firefox, app("org.mozilla.firefox")));
        assert!(!owns(
            &firefox,
            AppId::Exe {
                path: "firefox".into()
            }
        ));
        let code = App {
            id: "code",
            class: Some("Code-OSS".into()),
        };
        let editor = ShellWindow {
            app_id: "code-oss".into(),
            ..ShellWindow::default()
        };
        assert!(belongs(&editor, Some(&code)));
        assert!(!belongs(&ShellWindow::default(), Some(&code)));
    }
}
