use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;
use tauri::WebviewWindow;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn is_open(app: &tauri::AppHandle, id: PanelId) -> bool {
    #[cfg(target_os = "macos")]
    return super::macos::is_detail_open(app, id);
    #[cfg(target_os = "linux")]
    return super::session::is_panel_open(app, id);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (app, id);
        false
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PanelId {
    Overview,
    Cpu,
    Memory,
    AiUsage,
    Battery,
    Volume,
    Clock,
    Network,
    Bluetooth,
    Teams,
    Github,
}

impl PanelId {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn is_system(self) -> bool {
        matches!(self, Self::Cpu | Self::Memory)
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn is_device(self) -> bool {
        matches!(self, Self::Battery | Self::Volume | Self::Clock)
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub(crate) fn opens_on_windows(self) -> bool {
        self != Self::AiUsage
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OpenPanel {
    pub id: PanelId,
    pub session: u64,
    pub width: f64,
    pub height: f64,
    pub inset: f64,
    pub last_start: f64,
    pub overview: Option<super::overview::Overview>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Default)]
pub(super) struct Panels(BTreeMap<String, OpenPanel>);

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Panels {
    pub fn get(&self, label: &str) -> Option<&OpenPanel> {
        self.0.get(label)
    }

    pub fn get_session(&self, label: &str, session: u64) -> Option<&OpenPanel> {
        self.get(label).filter(|panel| panel.session == session)
    }

    pub fn open(&mut self, label: &str, panel: OpenPanel) {
        self.0.insert(label.to_owned(), panel);
    }

    pub fn close(&mut self, label: &str) -> bool {
        self.0.remove(label).is_some()
    }

    pub fn is_open(&self, id: PanelId) -> bool {
        self.0.values().any(|panel| panel.id == id)
    }

    pub fn any_system(&self) -> bool {
        self.0.values().any(|panel| panel.id.is_system())
    }

    pub fn sessions(&self, id: PanelId) -> Vec<(String, u64)> {
        self.0
            .iter()
            .filter(|(_, panel)| panel.id == id)
            .map(|(label, panel)| (label.clone(), panel.session))
            .collect()
    }

    pub fn update(
        &mut self,
        label: &str,
        session: u64,
        overview: &super::overview::Overview,
    ) -> bool {
        let Some(panel) = self.0.get_mut(label) else {
            return false;
        };
        if panel.session != session || panel.overview.as_ref() == Some(overview) {
            return false;
        }
        panel.overview = Some(overview.clone());
        true
    }
}

#[tauri::command]
pub(crate) async fn bar_panel_open(
    window: WebviewWindow,
    id: PanelId,
    hover: Option<bool>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::open_detail(
            window.app_handle(),
            window.label(),
            id,
            hover.unwrap_or(false),
        )
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::open_detail(
            window.app_handle(),
            window.label(),
            id,
            hover.unwrap_or(false),
        )
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::open_panel(
            window.app_handle(),
            window.label(),
            id,
            hover.unwrap_or(false),
        )
        .await
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = (window, id, hover);
        Err(crate::bar::window::UNSUPPORTED.into())
    }
}

#[tauri::command]
pub(crate) async fn bar_panel_fit(
    window: WebviewWindow,
    session: u64,
    height: f64,
    phase: Option<super::island::FitPhase>,
    seq: Option<u64>,
) -> Result<(), String> {
    let fit = super::island::Fit {
        height,
        phase: phase.unwrap_or_default(),
        seq,
    };
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::fit_detail(window.app_handle(), window.label(), session, fit)
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::fit_detail(window.app_handle(), window.label(), session, fit)
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::fit_panel(window.app_handle(), window.label(), session, fit)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = (window, session, fit);
        Err(crate::bar::window::UNSUPPORTED.into())
    }
}

#[tauri::command]
pub(crate) async fn bar_island_draw(
    window: WebviewWindow,
    session: u64,
    seq: u64,
    rects: Vec<(f64, f64, f64, f64)>,
) -> Result<(), String> {
    let rects = super::island::checked_drawn(rects)?;
    if !super::island::fresh_drawing(window.label(), session, seq) {
        return Ok(());
    }
    let drawn = super::island::Drawn { session, rects };
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::place_drawn(window.app_handle(), window.label(), drawn)
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::place_drawn(window.app_handle(), window.label(), drawn)
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::place_drawn(window.app_handle(), window.label(), drawn)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = (window, drawn);
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_panel_closed(window: WebviewWindow, session: u64) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::finish_close(window.app_handle(), window.label(), session)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, session);
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_panel_close(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::close_detail_command(window.app_handle(), window.label())
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::close_detail_command(window.app_handle(), window.label())
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::close_panel(window.app_handle(), window.label())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = window;
        Err(crate::bar::window::UNSUPPORTED.into())
    }
}

/// The page reports where it put the open panel's card. Windows and X11 need
/// it, to let clicks beside the card through; elsewhere it does nothing.
#[tauri::command]
pub(crate) async fn bar_panel_place(
    window: WebviewWindow,
    session: u64,
    start: f64,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::place_card(window.app_handle(), window.label(), session, start)
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::place_card(window.app_handle(), window.label(), session, start)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (window, session, start);
        Ok(())
    }
}

/// The page reports where it drew the Workspace tab. Windows and X11 need it,
/// to let clicks on the rest of the tab's window through.
#[tauri::command]
pub(crate) async fn bar_tab_place(
    window: WebviewWindow,
    left: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::place_tab(window.app_handle(), window.label(), (left, width, height))
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::place_tab(window.app_handle(), window.label(), (left, width, height))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (window, left, width, height);
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_notice_place(
    window: WebviewWindow,
    card: (f64, f64, f64, f64),
) -> Result<(), String> {
    let (left, top, right, bottom) = card;
    if ![left, top, right, bottom]
        .iter()
        .all(|side| side.is_finite())
    {
        return Err("The notice must have a place.".into());
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::place_notice(window.app_handle(), window.label(), card)
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::place_notice(window.app_handle(), window.label(), card)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = window;
        Ok(())
    }
}

/// The page reports the parts of a top or bottom bar it drew, such as a pill
/// or three islands, each `(left, right)` in points from the window's left
/// edge, so a click in the empty row beside or between them reaches the
/// window beneath on every system. An empty list gives the whole row back.
#[tauri::command]
pub(crate) async fn bar_parts_place(
    window: WebviewWindow,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    let parts = super::layout::checked_parts(parts)?;
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::place_parts(window.app_handle(), window.label(), parts)
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::place_parts(window.app_handle(), window.label(), parts)
    }
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        super::macos::place_parts(window.app_handle(), window.label(), parts)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = (window, parts);
        Ok(())
    }
}

/// A click pins a panel the pointer opened. Windows and X11 have no pointer
/// watch to close a pinned panel, so the bar takes the keyboard as a clicked
/// panel does and closes on Escape or click-away; elsewhere it does nothing.
#[tauri::command]
pub(crate) async fn bar_panel_pin(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        super::windows::pin_detail(window.app_handle(), window.label())
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        super::session::pin_panel(window.app_handle(), window.label())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = window;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(session: u64) -> OpenPanel {
        OpenPanel {
            id: PanelId::Overview,
            session,
            width: 400.0,
            height: 300.0,
            inset: 0.0,
            last_start: 100.0,
            overview: None,
        }
    }

    #[test]
    fn closes_by_display_and_ignores_unchanged_or_stale_payloads() {
        let mut panels = Panels::default();
        let overview = super::super::overview::Overview::default();
        assert!(!panels.is_open(PanelId::Overview));
        panels.open("local", panel(1));
        assert!(panels.is_open(PanelId::Overview));
        panels.open("external", panel(2));
        assert!(panels.update("local", 1, &overview));
        assert!(!panels.update("local", 1, &overview));
        assert_eq!(
            panels.get("local").unwrap().overview.as_ref(),
            Some(&overview)
        );
        assert!(panels.close("local"));
        assert!(!panels.update("local", 1, &overview));
        assert_eq!(
            panels.sessions(PanelId::Overview),
            vec![("external".into(), 2)]
        );
        panels.open("local", panel(3));
        assert!(!panels.update("local", 1, &overview));
        assert!(panels.update("local", 3, &overview));
    }

    #[test]
    fn a_fit_from_an_old_session_finds_no_open_panel() {
        let mut panels = Panels::default();
        panels.open("local", panel(1));
        assert!(panels.get_session("local", 1).is_some());
        panels.open("local", panel(2));
        assert!(panels.get_session("local", 1).is_none());
        assert!(panels.get_session("local", 2).is_some());
        assert!(panels.get_session("other", 2).is_none());
    }

    #[test]
    fn readings_each_have_a_panel_and_share_their_samplers() {
        let ids: Vec<PanelId> = ["cpu", "memory", "battery", "volume", "clock"]
            .iter()
            .map(|id| serde_json::from_str(&format!("\"{id}\"")).unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                PanelId::Cpu,
                PanelId::Memory,
                PanelId::Battery,
                PanelId::Volume,
                PanelId::Clock
            ]
        );
        assert!(ids[..2].iter().all(|id| id.is_system() && !id.is_device()));
        assert!(ids[2..].iter().all(|id| id.is_device() && !id.is_system()));
        assert!(!PanelId::Overview.is_system() && !PanelId::AiUsage.is_device());
        assert!(serde_json::from_str::<PanelId>("\"system\"").is_err());

        let mut panels = Panels::default();
        assert!(!panels.any_system());
        panels.open(
            "local",
            OpenPanel {
                id: PanelId::Memory,
                ..panel(1)
            },
        );
        assert!(panels.any_system());
        assert!(!panels.is_open(PanelId::Cpu));
    }

    #[test]
    fn windows_opens_every_panel_but_ai_usage() {
        let refused: Vec<PanelId> = [
            PanelId::Overview,
            PanelId::Cpu,
            PanelId::Memory,
            PanelId::AiUsage,
            PanelId::Battery,
            PanelId::Volume,
            PanelId::Clock,
            PanelId::Network,
            PanelId::Bluetooth,
            PanelId::Teams,
            PanelId::Github,
        ]
        .into_iter()
        .filter(|id| !id.opens_on_windows())
        .collect();
        assert_eq!(refused, [PanelId::AiUsage]);
    }
}
