use std::sync::Mutex;

use gio::glib::{KeyFile, KeyFileFlags};
use tauri::{AppHandle, Emitter, Manager};

use super::{FrontApp, shown_after};
use crate::bar::registry::State;
use crate::runtime::action::AppId;
use crate::wayland::model::Window;

static LAST: Mutex<Option<(String, FrontApp)>> = Mutex::new(None);

fn is_running(pid: i32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn installed_name(id: &str) -> Option<String> {
    let entry = KeyFile::new();
    entry
        .load_from_data_dirs(format!("applications/{id}.desktop"), KeyFileFlags::NONE)
        .ok()?;
    entry
        .locale_string("Desktop Entry", "Name", None)
        .ok()
        .map(Into::into)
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
