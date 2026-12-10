//! Bench capture and placement, and Leader app cuts, on GNOME Wayland through
//! Nimble's extension. It offers the same calls as the X11 desktop.

use std::{collections::BTreeMap, sync::Arc, thread, time::Duration};

use crate::gnome::{
    PROTOCOL, Window as ShellWindow,
    client::{Extension, Shell},
};
use crate::runtime::action::AppId;

use super::{
    Display, Rect, RunningApp, Screen, Window, WindowAccess,
    leader::{LeaderWindow, MinimiseRequest},
};

pub(in crate::workspace) struct Desktop {
    shell: Arc<dyn Extension>,
}

/// The windows of an app: its desktop id, or its window class.
fn belongs(window: &ShellWindow, app: &AppId) -> bool {
    let AppId::DesktopId { id } = app else {
        return false;
    };
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    window
        .desktop_id()
        .is_some_and(|own| own.eq_ignore_ascii_case(id))
        || (!window.wm_class.is_empty() && window.wm_class.eq_ignore_ascii_case(id))
        || id
            .rsplit('.')
            .next()
            .is_some_and(|last| window.wm_class.eq_ignore_ascii_case(last))
}

fn rect(frame: crate::gnome::Frame) -> Rect {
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

fn handle(window: &ShellWindow) -> (u32, String) {
    (
        u32::try_from(window.id).unwrap_or(u32::MAX),
        window.title.clone(),
    )
}

impl Desktop {
    /// The desktop, when GNOME's extension is running and speaks this protocol.
    pub(in crate::workspace) fn open() -> Option<Self> {
        if !crate::gnome::in_gnome_wayland() {
            return None;
        }
        let shell = Shell::shared().ok()?;
        (shell.protocol().ok()? == PROTOCOL).then(|| Self::new(shell))
    }

    pub(in crate::workspace) fn new(shell: Arc<dyn Extension>) -> Self {
        Self { shell }
    }

    fn all(&self) -> Result<Vec<ShellWindow>, String> {
        self.shell.windows()
    }

    fn window(&self, id: u64) -> Option<ShellWindow> {
        self.all().ok()?.into_iter().find(|window| window.id == id)
    }

    fn app_windows(&self, app: &AppId) -> Result<Vec<ShellWindow>, String> {
        Ok(self
            .all()?
            .into_iter()
            .filter(|window| window.manageable() && window.on_current_workspace())
            .filter(|window| belongs(window, app))
            .collect())
    }

    pub(in crate::workspace) fn foreground(&self) -> Option<usize> {
        let id = self.shell.focused().ok().filter(|id| *id != 0)?;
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
        self.shell.displays().map(|_| ())
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(self
            .shell
            .displays()?
            .iter()
            .map(|display| Display {
                id: display.id.clone(),
                name: display.name.clone(),
                work_area: rect(display.work_area),
                primary: display.primary,
                screen: Screen {
                    built_in: false,
                    resolution: Some((
                        (f64::from(display.frame.width) * display.scale).round() as i32,
                        (f64::from(display.frame.height) * display.scale).round() as i32,
                    )),
                },
            })
            .collect())
    }

    pub(super) fn leader_windows(&self, app: &AppId) -> Result<Vec<LeaderWindow>, String> {
        Ok(self
            .all()?
            .into_iter()
            .filter(|window| {
                window.normal && !window.transient && !window.nimble && belongs(window, app)
            })
            .map(|window| LeaderWindow {
                id: window.id,
                pid: u32::try_from(window.pid).unwrap_or_default(),
            })
            .collect())
    }

    pub(super) fn leader_front(&self) -> Option<u64> {
        self.shell.focused().ok().filter(|id| *id != 0)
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
            self.shell.set_minimised(selected.id, true)?;
        } else {
            self.shell.set_minimised(selected.id, false)?;
            self.shell.focus(selected.id)?;
        }
        let observed = crate::backoff::wait_until(
            || self.leader_minimised(selected) == minimise,
            Duration::from_millis(450),
            Duration::from_millis(15),
        );
        if observed {
            Ok(MinimiseRequest { observed })
        } else {
            Err("GNOME did not change the application's minimised state.".into())
        }
    }

    pub(super) fn focus_leader_window(&self, selected: LeaderWindow) -> Result<(), String> {
        if self.same(selected).is_none() {
            return Err("The window changed before it could be focused.".into());
        }
        // GNOME brings the window's workspace forward as it activates it.
        self.shell.focus(selected.id)?;
        if crate::backoff::wait_until(
            || self.leader_front() == Some(selected.id),
            Duration::from_millis(450),
            Duration::from_millis(15),
        ) {
            Ok(())
        } else {
            Err("GNOME did not focus the application window.".into())
        }
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        let mut apps: BTreeMap<String, String> = BTreeMap::new();
        for window in self.all().unwrap_or_default() {
            if !window.normal || window.nimble {
                continue;
            }
            if let Some(id) = window.desktop_id() {
                apps.entry(id).or_insert_with(|| window.app_name());
            }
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
            .filter(|found| found.manageable() && !found.minimised)
            .map(|_| window.to_string())
    }

    fn verify(&self, (window, title): &(u32, String), app: &AppId) -> Result<ShellWindow, String> {
        self.window(u64::from(*window))
            .filter(|found| &found.title == title && belongs(found, app))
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

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        Ok(self
            .app_windows(app)?
            .iter()
            .filter(|window| !window.minimised)
            .map(|window| Window {
                handle: handle(window),
                title: window.title.clone(),
                frame: rect(window.frame),
            })
            .collect())
    }

    fn place(&self, window: &Self::Handle, app: &AppId, target: Rect) -> Result<(), String> {
        let found = self.verify(window, app)?;
        if found.fullscreen || found.minimised {
            return Err(
                "Leave full screen or restore the minimised window, then try again.".into(),
            );
        }
        self.shell.move_window(found.id, shell_rect(target))?;
        for _ in 0..5 {
            if self
                .window(found.id)
                .is_some_and(|now| rect(now.frame).near(target, 2))
            {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(60));
        }
        Err("GNOME or the application did not accept the requested placement. Leave full screen and check its minimum window size.".into())
    }

    fn focus(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        let found = self.verify(window, app)?;
        self.shell.focus(found.id)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::gnome::{Display as ShellDisplay, Frame};
    use crate::tiling::WindowId;

    #[derive(Default)]
    struct Fake {
        windows: Mutex<Vec<ShellWindow>>,
        focused: Mutex<WindowId>,
    }

    impl Extension for Fake {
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
        fn move_window(&self, id: WindowId, rect: crate::tiling::Rect) -> Result<(), String> {
            let mut windows = self.windows.lock().unwrap();
            let window = windows.iter_mut().find(|w| w.id == id).ok_or("gone")?;
            window.frame = Frame {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            };
            Ok(())
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            *self.focused.lock().unwrap() = id;
            let mut windows = self.windows.lock().unwrap();
            if let Some(window) = windows.iter_mut().find(|w| w.id == id) {
                window.minimised = false;
            }
            Ok(())
        }
        fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
            let mut windows = self.windows.lock().unwrap();
            windows
                .iter_mut()
                .find(|w| w.id == id)
                .ok_or("gone")?
                .minimised = minimised;
            Ok(())
        }
        fn close(&self, _: WindowId) -> Result<(), String> {
            Ok(())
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
    fn apps_match_by_desktop_id_or_window_class() {
        let editor = window(1, "org.gnome.TextEditor", true);
        assert!(belongs(&editor, &app("org.gnome.TextEditor")));
        assert!(belongs(&editor, &app("org.gnome.TextEditor.desktop")));
        assert!(!belongs(&editor, &app("org.gnome.Nautilus")));
        let firefox = ShellWindow {
            wm_class: "firefox".into(),
            ..ShellWindow::default()
        };
        assert!(belongs(&firefox, &app("firefox")));
        assert!(belongs(&firefox, &app("org.mozilla.firefox")));
        assert!(!belongs(
            &firefox,
            &AppId::Exe {
                path: "firefox".into()
            }
        ));
    }
}
