#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::{Deserialize, Serialize};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use crate::tiling::{LayoutChange, SentWindow, tree::Mode};

const MIN_STAY_MS: u32 = 500;
const MAX_STAY_MS: u32 = 5000;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum NoticeStyle {
    #[default]
    Drop,
    Bar,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct LayoutNoticeSettings {
    pub enabled: bool,
    pub style: NoticeStyle,
    #[schemars(range(min = 500, max = 5000))]
    pub stay_ms: u32,
}

impl Default for LayoutNoticeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            style: NoticeStyle::Drop,
            stay_ms: 1200,
        }
    }
}

impl LayoutNoticeSettings {
    pub(super) fn stay(&self) -> u32 {
        self.stay_ms.clamp(MIN_STAY_MS, MAX_STAY_MS)
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LayoutNotice {
    previous: Mode,
    layout: Mode,
    zone_layout_name: Option<String>,
    cycle: Vec<Mode>,
    style: NoticeStyle,
    stay_ms: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    sent: Option<SentWindow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<String>,
}

/// How long a notice naming where a window went stays, at least: long enough
/// to read it and choose it.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
const SENT_STAY_MS: u32 = 4000;

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
impl LayoutNotice {
    /// A layout change shows only while the notice is on; a window a rule
    /// sent elsewhere is always named, since otherwise it seems lost.
    pub(super) fn new(change: LayoutChange, settings: &LayoutNoticeSettings) -> Option<Self> {
        let sent = change.sent.is_some();
        (settings.enabled || sent || change.refused.is_some()).then(|| Self {
            previous: change.previous,
            layout: change.layout,
            zone_layout_name: change.zone_layout_name,
            cycle: change.cycle,
            style: settings.style,
            stay_ms: if sent {
                settings.stay().max(SENT_STAY_MS)
            } else {
                settings.stay()
            },
            sent: change.sent,
            step: change.refused.or(change.step),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_notice_is_on_as_a_drop_for_1200_ms_until_someone_changes_it() {
        let settings: LayoutNoticeSettings = serde_json::from_value(json!({})).unwrap();
        assert_eq!(
            serde_json::to_value(&settings).unwrap(),
            json!({"enabled": true, "style": "drop", "stayMs": 1200})
        );
    }

    #[test]
    fn a_hand_edited_stay_keeps_to_sensible_limits() {
        for (stored, expected) in [(0, 500), (800, 800), (60_000, 5000)] {
            let settings = LayoutNoticeSettings {
                stay_ms: stored,
                ..LayoutNoticeSettings::default()
            };
            assert_eq!(settings.stay(), expected);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_change_is_announced_only_while_the_notice_is_on() {
        let change = LayoutChange {
            display: "built-in".into(),
            previous: Mode::Tiles,
            layout: Mode::Zones,
            zone_layout_name: Some("Thirds".into()),
            cycle: vec![Mode::Tiles, Mode::Zones],
            sent: None,
            step: None,
            refused: None,
        };
        let mut settings = LayoutNoticeSettings::default();
        assert_eq!(
            serde_json::to_value(LayoutNotice::new(change.clone(), &settings)).unwrap(),
            json!({
                "previous": "tiles",
                "layout": "zones",
                "zoneLayoutName": "Thirds",
                "cycle": ["tiles", "zones"],
                "style": "drop",
                "stayMs": 1200,
            })
        );
        settings.enabled = false;
        assert_eq!(LayoutNotice::new(change, &settings), None);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_window_sent_elsewhere_is_named_even_while_layout_notices_are_off() {
        let change = LayoutChange {
            display: "built-in".into(),
            previous: Mode::Tiles,
            layout: Mode::Tiles,
            zone_layout_name: None,
            cycle: Vec::new(),
            sent: Some(SentWindow {
                window: 7,
                app: "Slack".into(),
                workspace: "Chat".into(),
            }),
            step: None,
            refused: None,
        };
        let settings = LayoutNoticeSettings {
            enabled: false,
            ..LayoutNoticeSettings::default()
        };
        assert_eq!(
            serde_json::to_value(LayoutNotice::new(change, &settings)).unwrap(),
            json!({
                "previous": "tiles",
                "layout": "tiles",
                "zoneLayoutName": null,
                "cycle": [],
                "style": "drop",
                "stayMs": 4000,
                "sent": {"window": 7, "app": "Slack", "workspace": "Chat"},
            })
        );
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn an_undo_names_the_step_it_took_back() {
        let change = LayoutChange {
            display: "built-in".into(),
            previous: Mode::Tiles,
            layout: Mode::Tiles,
            zone_layout_name: None,
            cycle: Vec::new(),
            sent: None,
            step: Some("Undid Move left".into()),
            refused: None,
        };
        let mut settings = LayoutNoticeSettings::default();
        assert_eq!(
            serde_json::to_value(LayoutNotice::new(change.clone(), &settings)).unwrap()["step"],
            json!("Undid Move left")
        );
        settings.enabled = false;
        assert_eq!(LayoutNotice::new(change, &settings), None);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_refused_workspace_key_says_why_even_while_layout_notices_are_off() {
        let change = LayoutChange {
            display: "built-in".into(),
            previous: Mode::Tiles,
            layout: Mode::Tiles,
            zone_layout_name: None,
            cycle: Vec::new(),
            sent: None,
            step: None,
            refused: Some("T needs Studio Display".into()),
        };
        let settings = LayoutNoticeSettings {
            enabled: false,
            ..LayoutNoticeSettings::default()
        };
        assert_eq!(
            serde_json::to_value(LayoutNotice::new(change, &settings)).unwrap()["step"],
            json!("T needs Studio Display")
        );
    }
}
