use tauri::AppHandle;

use crate::runtime::action::AppId;
use crate::tiling::{WindowHandle, WindowId};

use super::{
    Display, Rect, RunningApp, Window, WindowAccess,
    leader::{LeaderWindow, MinimiseRequest},
    managed, wayland, x11,
};

pub(in crate::workspace) enum Desktop {
    X11(Box<x11::Desktop>),
    Wayland(wayland::Desktop),
}

macro_rules! each {
    ($self:expr, $desktop:ident => $call:expr) => {
        match $self {
            Desktop::X11($desktop) => $call,
            Desktop::Wayland($desktop) => $call,
        }
    };
}

static INSPECT_X11: std::sync::Mutex<Option<(String, x11::Desktop)>> = std::sync::Mutex::new(None);

pub(super) fn inspect_displays(app: &AppHandle) -> Result<(Vec<Display>, Option<String>), String> {
    if let Some(wayland) = wayland::Desktop::open() {
        let displays = wayland.displays()?;
        return Ok((displays, wayland.check_access().err()));
    }
    let display = std::env::var("DISPLAY").unwrap_or_default();
    if super::wayland() || !display.starts_with(':') {
        return Err("Native placement needs a local X11 display.".into());
    }
    let mut cached = INSPECT_X11.lock().unwrap_or_else(|p| p.into_inner());
    let reuse = cached.as_ref().is_some_and(|(held, _)| *held == display);
    if !reuse {
        *cached = None;
    }
    if let Some((_, desktop)) = cached.as_ref()
        && let Ok(displays) = desktop.displays()
    {
        return Ok((displays, desktop.check_access().err()));
    }
    *cached = None;
    let desktop = x11::Desktop::open(app)?;
    let displays = desktop.displays()?;
    let access = desktop.check_access().err();
    *cached = Some((display, desktop));
    Ok((displays, access))
}

impl Desktop {
    pub(super) fn has_local_display() -> bool {
        x11::Desktop::has_local_display() || super::compositor_ready()
    }

    pub(in crate::workspace) fn open(app: &AppHandle) -> Result<Self, String> {
        if let Some(wayland) = wayland::Desktop::open() {
            return Ok(Self::Wayland(wayland));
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

    pub(super) fn leader_owner(&self, window: LeaderWindow) -> u64 {
        each!(self, d => d.leader_owner(window))
    }

    fn pid(&self, window: u32) -> Option<u32> {
        each!(self, d => d.pid(window))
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

    fn show_window(&self, id: WindowId) -> Result<(), String> {
        each!(self, d => d.show_window(id))
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        each!(self, d => d.running_apps())
    }

    pub(in crate::workspace) fn window_key(&self, handle: &(u32, String)) -> Option<String> {
        each!(self, d => d.window_key(handle))
    }
}

pub(crate) fn show_window(app: &AppHandle, id: WindowId) -> Result<(), String> {
    Desktop::open(app)?.show_window(id)
}

fn managed_handle(window: u32) -> WindowHandle {
    WindowHandle::new(WindowId::from(window))
}

pub(super) fn hidden_by_nimble(window: u32) -> bool {
    crate::manager::hidden_windows()
        .minimised
        .contains(&WindowId::from(window))
}

impl WindowAccess for Desktop {
    type Handle = (u32, String);

    fn capture_assignment(
        &self,
        (window, _): &Self::Handle,
    ) -> (super::CapturedAssignment, Option<Rect>) {
        managed::capture(&managed_handle(*window))
    }

    fn connected_displays(&self) -> Option<Vec<Display>> {
        self.displays().ok()
    }

    fn hidden_by_nimble(&self, (window, _): &Self::Handle) -> bool {
        hidden_by_nimble(*window)
    }

    fn kind(&self, window: &Self::Handle) -> super::WindowKind {
        each!(self, d => d.kind(window))
    }

    fn send_to_desk(&self, (window, _): &Self::Handle, desk: &str) -> Result<(), String> {
        let pid = self
            .pid(*window)
            .ok_or("The window does not say which app it belongs to.")?;
        managed::send(pid as i32, &managed_handle(*window), desk)
    }

    fn order_desk(&self, desk: &str, windows: &[Self::Handle]) -> Result<(), String> {
        let windows: Vec<_> = windows
            .iter()
            .filter_map(|(window, _)| Some((self.pid(*window)? as i32, managed_handle(*window))))
            .collect();
        managed::order(desk, &windows)
    }

    fn place_bench_frame(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        let place = || self.place(window, app, rect);
        match self.pid(window.0) {
            Some(pid) => managed::place(pid as i32, &managed_handle(window.0), rect, place),
            None => place(),
        }
    }

    fn routes_desks(&self) -> bool {
        true
    }

    fn manages_desks(&self) -> bool {
        managed::available()
    }

    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        managed::note(desk)
    }

    fn select_desk(&self, desk: &str) -> Result<(), String> {
        managed::select(desk)
    }

    fn set_desk_layout(&self, desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
        managed::set_layout(desk, mode)
    }

    fn focus_visible(&self) {
        crate::manager::focus_visible_after_bench();
    }

    fn app_identity(&self, app: &AppId) -> super::WindowIdentity {
        each!(self, d => d.app_identity(app))
    }

    fn window_identity(&self, window: &Self::Handle, app: &AppId) -> super::WindowIdentity {
        each!(self, d => d.window_identity(window, app))
    }

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        each!(self, d => d.windows(app))
    }

    fn restore(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        match self {
            Self::X11(_) => Ok(()),
            Self::Wayland(desktop) => desktop.restore(window, app),
        }
    }

    fn place(&self, window: &Self::Handle, app: &AppId, rect: Rect) -> Result<(), String> {
        each!(self, d => d.place(window, app, rect))
    }

    fn focus(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        each!(self, d => d.focus(window, app))
    }
}
