//! The Linux desktop for Benches and Leader app cuts: Nimble's GNOME
//! extension on GNOME Wayland, X11 elsewhere.

use tauri::AppHandle;

use crate::runtime::action::AppId;

use super::{
    Display, Rect, RunningApp, Window, WindowAccess, gnome,
    leader::{LeaderWindow, MinimiseRequest},
    x11,
};

pub(in crate::workspace) enum Desktop {
    X11(Box<x11::Desktop>),
    Gnome(gnome::Desktop),
}

macro_rules! each {
    ($self:expr, $desktop:ident => $call:expr) => {
        match $self {
            Desktop::X11($desktop) => $call,
            Desktop::Gnome($desktop) => $call,
        }
    };
}

impl Desktop {
    /// A local X11 display, or GNOME with Nimble's extension running.
    pub(super) fn has_local_display() -> bool {
        x11::Desktop::has_local_display() || super::gnome_ready()
    }

    pub(in crate::workspace) fn open(app: &AppHandle) -> Result<Self, String> {
        if let Some(gnome) = gnome::Desktop::open() {
            return Ok(Self::Gnome(gnome));
        }
        x11::Desktop::open(app).map(|desktop| Self::X11(Box::new(desktop)))
    }

    pub(in crate::workspace) fn foreground(&self) -> Option<usize> {
        each!(self, d => d.foreground())
    }

    pub(in crate::workspace) fn cut_key(&self, handle: &(u32, String)) -> usize {
        each!(self, d => d.cut_key(handle))
    }

    pub(in crate::workspace) fn recent_windows(
        &self,
        app: &AppId,
    ) -> Result<Vec<Window<(u32, String)>>, String> {
        each!(self, d => d.recent_windows(app))
    }

    pub(in crate::workspace) fn check_access(&self) -> Result<(), String> {
        each!(self, d => d.check_access())
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        each!(self, d => d.displays())
    }

    pub(super) fn leader_windows(&self, app: &AppId) -> Result<Vec<LeaderWindow>, String> {
        each!(self, d => d.leader_windows(app))
    }

    pub(super) fn leader_front(&self) -> Option<u64> {
        each!(self, d => d.leader_front())
    }

    pub(super) fn leader_minimised(&self, selected: LeaderWindow) -> bool {
        each!(self, d => d.leader_minimised(selected))
    }

    pub(super) fn leader_minimising(&self, selected: LeaderWindow) -> bool {
        each!(self, d => d.leader_minimising(selected))
    }

    pub(super) fn set_leader_minimised(
        &self,
        selected: LeaderWindow,
        minimise: bool,
    ) -> Result<MinimiseRequest, String> {
        each!(self, d => d.set_leader_minimised(selected, minimise))
    }

    pub(super) fn focus_leader_window(&self, selected: LeaderWindow) -> Result<(), String> {
        each!(self, d => d.focus_leader_window(selected))
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        each!(self, d => d.running_apps())
    }

    pub(in crate::workspace) fn window_key(&self, handle: &(u32, String)) -> Option<String> {
        each!(self, d => d.window_key(handle))
    }
}

impl WindowAccess for Desktop {
    type Handle = (u32, String);

    fn app_identity(&self, app: &AppId) -> super::WindowIdentity {
        each!(self, d => d.app_identity(app))
    }

    fn window_identity(&self, window: &Self::Handle, app: &AppId) -> super::WindowIdentity {
        each!(self, d => d.window_identity(window, app))
    }

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        each!(self, d => d.windows(app))
    }

    fn place(&self, window: &Self::Handle, app: &AppId, rect: Rect) -> Result<(), String> {
        each!(self, d => d.place(window, app, rect))
    }

    fn focus(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        each!(self, d => d.focus(window, app))
    }
}
