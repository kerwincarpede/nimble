mod apps;
mod windows;

use tauri::AppHandle;

use super::{super::device::recordings, Probe, launch, unread::Unread};
use crate::{
    manager::{DeskOutcome, show_leader_app},
    runtime::action::AppId,
};
use windows::{Desktop, Form, Window};

#[derive(Default)]
pub(super) struct Native {
    desktop: Desktop,
    windows: Vec<Window>,
    app: bool,
}

impl Native {
    pub fn start() -> Self {
        Self::default()
    }
}

impl Probe for Native {
    fn running(&mut self) -> Option<bool> {
        let windows = self.desktop.teams();
        let listed = windows.is_some();
        self.windows = windows.unwrap_or_default();
        self.app =
            self.windows.iter().any(|window| window.form == Form::App) || apps::app_is_running();
        let running = self.app || !self.windows.is_empty();
        (running || listed).then_some(running)
    }

    fn in_call(&mut self) -> Option<bool> {
        if !self.app {
            return None;
        }
        Some(
            recordings()?
                .iter()
                .any(|properties| apps::recorded_by_app(properties)),
        )
    }

    fn unread(&mut self) -> Option<Unread> {
        windows::unread(&self.windows)
    }
}

pub(super) fn open(_: &AppHandle) -> Result<(), String> {
    let mut desktop = Desktop::default();
    let windows = desktop.teams().unwrap_or_default();
    let window = windows.iter().min_by_key(|window| window.form);
    let in_tray = window.is_none_or(|window| window.form != Form::App) && apps::app_is_running();
    let entry = || apps::installed().map(|id| AppId::DesktopId { id });
    if in_tray && let Some(app) = entry() {
        return launch(app);
    }
    let Some(window) = window else {
        return launch(
            entry().ok_or("Microsoft Teams isn’t installed as an app. Open it in your browser.")?,
        );
    };
    let app = AppId::DesktopId {
        id: window.class.clone(),
    };
    if show_leader_app(&app, &[window.id])? == DeskOutcome::Done {
        return Ok(());
    }
    desktop.focus(window)
}
