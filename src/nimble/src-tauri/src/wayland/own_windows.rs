use std::time::Duration;

use tauri::{Runtime, WebviewWindow};

use super::{Session, compositor, session};
use crate::tiling::{Rect, zone_overlay::ZoneReferenceWindow};

const ATTEMPTS: usize = 40;
const PAUSE: Duration = Duration::from_millis(50);

pub(crate) fn place_own_window<R: Runtime>(window: &WebviewWindow<R>, area: Rect) -> bool {
    if matches!(session(), None | Some(Session::Gnome)) {
        return false;
    }
    let Ok(title) = window.title() else {
        return false;
    };
    std::thread::spawn(move || {
        let Some(compositor) = compositor() else {
            return;
        };
        for _ in 0..ATTEMPTS {
            if compositor.place_surface(&title, area).is_ok() {
                return;
            }
            std::thread::sleep(PAUSE);
        }
    });
    true
}

pub(crate) fn give_focus_back() {
    if session() != Some(Session::Kde) {
        return;
    }
    std::thread::spawn(|| {
        if let Some(compositor) = compositor() {
            let _ = compositor.give_focus_back();
        }
    });
}

pub(crate) fn focus_main_window() {
    if !matches!(session(), Some(Session::Sway | Session::Hyprland)) {
        return;
    }
    std::thread::spawn(|| {
        let Some(compositor) = compositor() else {
            return;
        };
        for _ in 0..ATTEMPTS {
            let windows = compositor.windows().unwrap_or_default();
            if let Some(main) = windows.iter().find(|window| window.main_window_of_nimble()) {
                if let Err(error) = compositor.focus(main.id) {
                    eprintln!("Nimble could not focus its own window. {error}");
                }
                return;
            }
            std::thread::sleep(PAUSE);
        }
    });
}

pub(crate) fn zone_reference_windows(area: Rect) -> Vec<ZoneReferenceWindow> {
    let windows = compositor().and_then(|compositor| compositor.windows().ok());
    windows
        .unwrap_or_default()
        .into_iter()
        .filter(|window| window.manageable() && !window.minimised && window.on_current_workspace())
        .map(|window| ZoneReferenceWindow {
            app: window.app_name(),
            frame: window.frame.into(),
        })
        .filter(|window| crate::tiling::x11::overlaps(window.frame, area))
        .take(128)
        .collect()
}
