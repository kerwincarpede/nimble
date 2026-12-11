#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::{Deserialize, Serialize};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use crate::tiling::{LayoutChange, tree::Mode};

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
    style: NoticeStyle,
    stay_ms: u32,
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
impl LayoutNotice {
    pub(super) fn new(change: LayoutChange, settings: &LayoutNoticeSettings) -> Option<Self> {
        settings.enabled.then(|| Self {
            previous: change.previous,
            layout: change.layout,
            zone_layout_name: change.zone_layout_name,
            style: settings.style,
            stay_ms: settings.stay(),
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
        };
        let mut settings = LayoutNoticeSettings::default();
        assert_eq!(
            serde_json::to_value(LayoutNotice::new(change.clone(), &settings)).unwrap(),
            json!({
                "previous": "tiles",
                "layout": "zones",
                "zoneLayoutName": "Thirds",
                "style": "drop",
                "stayMs": 1200,
            })
        );
        settings.enabled = false;
        assert_eq!(LayoutNotice::new(change, &settings), None);
    }
}
