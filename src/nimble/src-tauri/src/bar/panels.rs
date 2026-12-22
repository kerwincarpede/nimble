use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;
use tauri::{Manager, WebviewWindow};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn is_open(app: &tauri::AppHandle, id: PanelId) -> bool {
    super::registry::is_panel_open(app, id)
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
        super::widgets::by_panel(self)
            .is_some_and(|widget| widget.reading == Some(super::widgets::ReadingKind::System))
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn is_device(self) -> bool {
        super::widgets::by_panel(self)
            .is_some_and(|widget| widget.reading == Some(super::widgets::ReadingKind::Device))
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub(crate) fn opens_on_windows(self) -> bool {
        super::widgets::by_panel(self).is_some_and(|widget| widget.windows)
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
    super::platform::open_panel(
        window.app_handle(),
        window.label(),
        id,
        hover.unwrap_or(false),
    )
    .await?;
    if let Some(command) = super::widgets::command_of(id) {
        crate::statistics::count_panel(command);
    }
    Ok(())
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
    super::platform::fit_panel(window.app_handle(), window.label(), session, fit)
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
    super::platform::place_drawn(window.app_handle(), window.label(), drawn)
}

#[tauri::command]
pub(crate) async fn bar_panel_closed(window: WebviewWindow, session: u64) -> Result<(), String> {
    super::platform::finish_close(window.app_handle(), window.label(), session)
}

#[tauri::command]
pub(crate) async fn bar_panel_close(window: WebviewWindow) -> Result<(), String> {
    super::platform::close_panel(window.app_handle(), window.label())
}

#[tauri::command]
pub(crate) async fn bar_panel_place(
    window: WebviewWindow,
    session: u64,
    start: f64,
) -> Result<(), String> {
    super::platform::place_card(window.app_handle(), window.label(), session, start)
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
    super::platform::place_notice(window.app_handle(), window.label(), card)
}

#[tauri::command]
pub(crate) async fn bar_parts_place(
    window: WebviewWindow,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    let parts = super::layout::checked_parts(parts)?;
    super::platform::place_parts(window.app_handle(), window.label(), parts)
}

#[tauri::command]
pub(crate) async fn bar_panel_pin(window: WebviewWindow) -> Result<(), String> {
    super::platform::pin_panel(window.app_handle(), window.label())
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
