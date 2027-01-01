use std::sync::{Condvar, Mutex};
use std::time::Duration;

use gio::glib::{KeyFile, KeyFileFlags};
use tauri::{AppHandle, Emitter, Manager};

use super::{FrontApp, shown_after};
use crate::bar::registry::State;
use crate::runtime::action::AppId;
use crate::wayland::model::Window;

const MAX_INSTALLED_NAMES: usize = 64;

static LAST: Mutex<Option<(String, FrontApp)>> = Mutex::new(None);
static INSTALLED_NAMES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn is_running(pid: i32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn installed_name(id: &str) -> Option<String> {
    if id.is_empty() {
        return None;
    }
    {
        let mut cache = INSTALLED_NAMES
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(index) = cache.iter().position(|(key, _)| key == id) {
            let entry = cache.remove(index);
            let value = entry.1.clone();
            cache.push(entry);
            return Some(value);
        }
    }
    let entry = KeyFile::new();
    let name = entry
        .load_from_data_dirs(format!("applications/{id}.desktop"), KeyFileFlags::NONE)
        .ok()
        .and_then(|_| {
            entry
                .locale_string("Desktop Entry", "Name", None)
                .ok()
                .map(String::from)
        })?;
    let mut cache = INSTALLED_NAMES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some(index) = cache.iter().position(|(key, _)| key == id) {
        cache.remove(index);
    } else if cache.len() >= MAX_INSTALLED_NAMES {
        cache.remove(0);
    }
    cache.push((id.to_owned(), name.clone()));
    Some(name)
}

fn read(window: &Window) -> FrontApp {
    let id = crate::wayland::apps::entry_id(window)
        .or_else(|| window.desktop_id())
        .unwrap_or_default();
    let mut last = LAST.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some((known, app)) = last.as_ref()
        && *known == id
        && app.pid == window.pid
    {
        return app.clone();
    }
    let entry = AppId::DesktopId { id: id.clone() };
    let app = FrontApp {
        pid: window.pid,
        name: installed_name(&id).unwrap_or_else(|| window.app_name()),
        bundle_id: None,
        icon: crate::app_icon::of(&entry),
    };
    *last = Some((id, app.clone()));
    app
}

const NOTE_LIMIT: Duration = Duration::from_millis(300);

enum Noted {
    Never,
    Reading,
    Read(Option<Window>),
}

static BEFORE_MENU: Mutex<Noted> = Mutex::new(Noted::Never);
static NOTED: Condvar = Condvar::new();

fn before_menu() -> std::sync::MutexGuard<'static, Noted> {
    BEFORE_MENU
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

pub(crate) fn front_window() -> Option<Window> {
    if crate::x11_client::local_display().is_some() {
        return x11_window();
    }
    crate::wayland::compositor()?.focused_window().ok()?
}

fn x11_window() -> Option<Window> {
    use x11rb::protocol::xproto::AtomEnum;

    use crate::x11_client::{Atoms, bytes, connect, local_display, values};

    let (conn, root) = connect(local_display().as_deref()).ok()?;
    let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
    let window = *values(&conn, root, atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
        .ok()?
        .first()?;
    let class = bytes(
        &conn,
        window,
        AtomEnum::WM_CLASS.into(),
        AtomEnum::STRING.into(),
    );
    let title = bytes(&conn, window, atoms._NET_WM_NAME, atoms.UTF8_STRING);
    let pid = values(&conn, window, atoms._NET_WM_PID, AtomEnum::CARDINAL)
        .ok()
        .and_then(|found| i32::try_from(*found.first()?).ok());
    let mut parts = class
        .split(|byte| *byte == 0)
        .map(|part| String::from_utf8_lossy(part).into_owned());
    let instance = parts.next().unwrap_or_default();
    Some(Window {
        wm_class: parts.next().unwrap_or_default(),
        app_id: instance,
        title: String::from_utf8_lossy(&title).into_owned(),
        pid: pid.unwrap_or_default(),
        ..Window::default()
    })
}

pub(crate) fn note() {
    *before_menu() = Noted::Reading;
    std::thread::spawn(|| {
        let window = front_window().filter(|window| !window.nimble);
        *before_menu() = Noted::Read(window);
        NOTED.notify_all();
    });
}

pub(super) fn front_names() -> Vec<String> {
    let (noted, _) = NOTED
        .wait_timeout_while(before_menu(), NOTE_LIMIT, |noted| {
            matches!(noted, Noted::Reading)
        })
        .unwrap_or_else(|poison| poison.into_inner());
    let window = match &*noted {
        Noted::Never => None,
        Noted::Read(window) => Some(window.clone()),
        Noted::Reading => return Vec::new(),
    };
    drop(noted);
    names_of(window.unwrap_or_else(front_window))
}

fn names_of(window: Option<Window>) -> Vec<String> {
    let Some(window) = window else {
        return Vec::new();
    };
    let entry = crate::wayland::apps::entry_id(&window);
    [
        entry.as_deref().and_then(installed_name),
        Some(window.app_name()),
        Some(window.app_id.clone()),
        window.desktop_id(),
        entry,
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(crate) fn wanted(app: &AppHandle) -> bool {
    !app.state::<State>()
        .registry
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .panels
        .is_empty()
}

pub(crate) fn report(app: &AppHandle, window: Option<&Window>) {
    if !wanted(app) {
        return;
    }
    let state = app.state::<State>();
    let current = window.map(read);
    let snapshots = {
        let mut registry = state
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let next = shown_after(
            &registry.front_app,
            current,
            i32::try_from(std::process::id()).unwrap_or(i32::MAX),
            is_running,
        );
        registry.set_front_app(next)
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, crate::bar::registry::STATE_CHANGED, snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_without_a_desktop_entry_goes_by_its_own_names() {
        let names = names_of(Some(Window {
            wm_class: "Nimble-Test-Notes".into(),
            app_id: "org.example.nimble-test-notes".into(),
            ..Window::default()
        }));
        assert_eq!(names[0], "Nimble-Test-Notes");
        assert!(names.contains(&"org.example.nimble-test-notes".to_owned()));
        assert!(names_of(None).is_empty());
    }
}
