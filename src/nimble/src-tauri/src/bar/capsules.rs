// Shared capsule settings and the per-preset overrides on top of them.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::ai_usage::{AiUsageDisplay, AiUsageSettings};
use super::bar_presets::BarPreset;

pub const AI_USAGE: &str = "aiUsage";
const INTERVALS: [u8; 6] = [1, 2, 5, 10, 15, 30];

/// Each capsule's settings that every preset uses unless it overrides them,
/// keyed by capsule ID.
pub type Shared = BTreeMap<String, Map<String, Value>>;

pub(super) fn toml_to_json(table: &toml::Table) -> Map<String, Value> {
    serde_json::to_value(table)
        .ok()
        .and_then(|value| match value {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

/// One capsule's settings in one preset: the shared defaults with the
/// preset's overrides on top.
pub fn effective(capsule: &str, shared: &Shared, preset: &BarPreset) -> Map<String, Value> {
    let mut settings = shared.get(capsule).cloned().unwrap_or_default();
    if let Some(overrides) = preset.overrides.get(capsule) {
        settings.extend(toml_to_json(overrides));
    }
    settings
}

/// The fields a preset overrides for one capsule.
pub fn overridden(capsule: &str, preset: &BarPreset) -> Vec<String> {
    preset
        .overrides
        .get(capsule)
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn shows(preset: &BarPreset, capsule: &str) -> bool {
    preset.bars.iter().any(|bar| {
        [&bar.start, &bar.centre, &bar.end]
            .iter()
            .any(|zone| zone.iter().any(|id| id == capsule))
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiUsageView {
    pub display: AiUsageDisplay,
    pub interval_minutes: u8,
    /// The accounts this preset shows, or every account when `None`.
    pub accounts: Option<Vec<String>>,
}

fn interval(value: Option<&Value>) -> Option<u8> {
    value
        .and_then(Value::as_u64)
        .and_then(|minutes| u8::try_from(minutes).ok())
        .filter(|minutes| INTERVALS.contains(minutes))
}

/// AI usage display settings: the account list and sign-ins stay in
/// `aiUsage`; a preset can change only display mode, check interval and the
/// accounts it shows. Settings saved before presets stand in for the shared
/// defaults until those are saved.
pub fn ai_usage(
    legacy: &AiUsageSettings,
    shared: &Shared,
    preset: Option<&BarPreset>,
) -> AiUsageView {
    let settings = match preset {
        Some(preset) => effective(AI_USAGE, shared, preset),
        None => shared.get(AI_USAGE).cloned().unwrap_or_default(),
    };
    AiUsageView {
        display: settings
            .get("display")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or(legacy.display),
        interval_minutes: interval(settings.get("intervalMinutes"))
            .unwrap_or(legacy.interval_minutes),
        accounts: settings.get("accounts").and_then(|value| {
            value.as_array().map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
        }),
    }
}

/// AI usage is checked once for the whole app, at the shortest interval among
/// `visible`: the presets of the bars now showing AI usage. With none, the
/// shared interval stands.
pub fn ai_check_interval<'a>(
    legacy: &AiUsageSettings,
    shared: &Shared,
    visible: impl IntoIterator<Item = &'a BarPreset>,
) -> u8 {
    visible
        .into_iter()
        .map(|preset| ai_usage(legacy, shared, Some(preset)).interval_minutes)
        .min()
        .unwrap_or_else(|| ai_usage(legacy, shared, None).interval_minutes)
}

/// The app-wide AI usage settings the checker uses: accounts as saved, with
/// the check interval and display mode presets choose.
pub fn ai_settings<'a>(
    mut legacy: AiUsageSettings,
    shared: &Shared,
    visible: impl IntoIterator<Item = &'a BarPreset>,
) -> AiUsageSettings {
    let view = ai_usage(&legacy, shared, None);
    legacy.interval_minutes = ai_check_interval(&legacy, shared, visible);
    legacy.display = view.display;
    legacy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::bar_presets::built_ins;
    use serde_json::json;

    fn preset(id: &str) -> BarPreset {
        built_ins()
            .into_iter()
            .find(|entry| entry.id == id)
            .unwrap()
            .preset
    }

    fn shared(value: Value) -> Shared {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_preset_override_wins_over_the_shared_default_field_by_field() {
        let shared = shared(json!({"clock": {"format": "dayAndTime", "seconds": false}}));
        let mut islands = preset("islands");
        islands
            .overrides
            .insert("clock".into(), toml::toml! { seconds = true });
        let clock = effective("clock", &shared, &islands);
        assert_eq!(clock["format"], "dayAndTime");
        assert_eq!(clock["seconds"], true);
        assert_eq!(overridden("clock", &islands), ["seconds"]);
        assert_eq!(
            effective("clock", &shared, &preset("notch"))["seconds"],
            false
        );
    }

    #[test]
    fn ai_usage_display_settings_move_into_the_capsule_and_old_ones_still_count() {
        let legacy = AiUsageSettings {
            interval_minutes: 10,
            display: AiUsageDisplay::Lowest,
            ..AiUsageSettings::default()
        };
        let none = Shared::new();
        let view = ai_usage(&legacy, &none, Some(&preset("notch")));
        assert_eq!(view.interval_minutes, 10);
        assert_eq!(view.display, AiUsageDisplay::Lowest);
        let moved = shared(json!({"aiUsage": {"intervalMinutes": 5, "display": "byProvider"}}));
        let mut notch = preset("notch");
        notch.overrides.insert(
            AI_USAGE.into(),
            toml::toml! { intervalMinutes = 2
            accounts = ["work"] },
        );
        let view = ai_usage(&legacy, &moved, Some(&notch));
        assert_eq!(view.interval_minutes, 2);
        assert_eq!(view.display, AiUsageDisplay::ByProvider);
        assert_eq!(view.accounts, Some(vec!["work".to_string()]));
        let bad = shared(json!({"aiUsage": {"intervalMinutes": 3}}));
        assert_eq!(ai_usage(&legacy, &bad, None).interval_minutes, 10);
    }

    #[test]
    fn ai_usage_is_checked_at_the_shortest_interval_among_visible_presets() {
        let legacy = AiUsageSettings::default();
        let moved = shared(json!({"aiUsage": {"intervalMinutes": 15}}));
        let mut notch = preset("notch");
        notch
            .overrides
            .insert(AI_USAGE.into(), toml::toml! { intervalMinutes = 2 });
        let mut strip = preset("centre-pill");
        strip
            .overrides
            .insert(AI_USAGE.into(), toml::toml! { intervalMinutes = 1 });
        assert!(!shows(&strip, AI_USAGE));
        let islands = preset("islands");
        assert_eq!(ai_check_interval(&legacy, &moved, [&islands]), 15);
        assert_eq!(
            ai_check_interval(&legacy, &moved, [&islands, &notch, &strip]),
            1
        );
        assert_eq!(ai_check_interval(&legacy, &moved, [&islands, &notch]), 2);
        assert_eq!(ai_check_interval(&legacy, &moved, []), 15);
        let settings = ai_settings(legacy, &moved, [&notch]);
        assert_eq!(settings.interval_minutes, 2);
    }
}
