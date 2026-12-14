#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub theme: String,
    pub group: String,
    pub sleeve: String,
    pub ink: String,
    pub blur: i32,
    pub tint: i32,
    pub sat: i32,
    pub rim: i32,
    pub edge_a: i32,
    pub shadow: i32,
    pub spec: i32,
    pub pblur: i32,
    pub ptint: i32,
    pub cap_h: i32,
    pub cap_r: i32,
    pub gap: i32,
    pub cap_pad: i32,
    pub item_gap: i32,
    pub inset: i32,
    pub edge: i32,
    pub dividers: bool,
    pub panel_r: i32,
    pub flare: i32,
    pub sleeve_r: i32,
    pub sleeve_pad: i32,
    pub cam_pad: i32,
    pub slot: i32,
    pub slot_h: i32,
    pub slot_r: i32,
    pub cur: String,
    /// What fills the current Workspace's marker: `ink` or `accent`. The
    /// bar draws any other value as ink.
    pub cur_fill: String,
    pub ext_h: i32,
    pub ext_cam: bool,
    pub font: String,
    pub size: i32,
    pub weight: i32,
    pub tracking: i32,
    pub nums: String,
    pub speed: i32,
    pub bounce: i32,
    pub stagger: i32,
    pub open: String,
    pub sweep: bool,
    pub intro: bool,
    pub rail_align: String,
    pub ws_place: String,
    pub cap_align: String,
    /// The motion profile: how the bar opens, switches Workspaces and answers
    /// hover. Any value Nimble does not know, of any type, loads as `nimble`.
    #[serde(deserialize_with = "effects")]
    #[schemars(with = "String")]
    pub effects: String,
    /// The theme whose palettes, per-edge sizes and panel tokens the bar
    /// draws over this look: `monolith`, `ember`, or empty for the look alone.
    /// Older files leave it out, and any value Nimble does not know draws as
    /// empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skin: String,
    /// The theme wallpaper this look was made for, such as `ember-dusk`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wallpaper: String,
    /// Colours that replace the theme's dark palette, by token name
    /// (`surface`, `segment`, `segmentHigh`, `ink`, `inkMuted`, `accent`,
    /// `onAccent`, `ok`, `warn`, `bad`, `panel`). The bar ignores names and
    /// values it does not know.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub dark: BTreeMap<String, String>,
    /// Colours that replace the theme's light palette, as `dark` does.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub light: BTreeMap<String, String>,
    /// The panels' blur in hundredths of a point; zero keeps the theme's
    /// own. Their radius is `panel_r`.
    #[serde(skip_serializing_if = "is_zero")]
    pub panel_blur: i32,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// The themes that draw their own palettes and tokens over a look.
#[cfg(test)]
pub const SKINS: [&str; 2] = ["monolith", "ember"];

/// The motion profiles the bar draws.
pub const EFFECTS: [&str; 6] = ["nimble", "quiet", "slide", "rise", "spread", "morph"];

fn effects<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Loose {
        Text(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Loose::deserialize(deserializer)? {
        Loose::Text(name) if EFFECTS.contains(&name.trim()) => name.trim().to_owned(),
        Loose::Text(_) | Loose::Other(_) => EFFECTS[0].to_owned(),
    })
}

pub const SHADOW_ROOM: f64 = 8.0;

fn points(hundredths: i32, min: f64, max: f64) -> f64 {
    (f64::from(hundredths) / 100.0).clamp(min, max)
}

impl Preset {
    pub fn make_solid(&mut self) {
        self.tint = self.tint.max(95);
        self.ptint = self.ptint.max(100);
    }

    pub fn capsule_row(&self, notched: bool) -> f64 {
        let capsules = points(self.inset, 0.0, 12.0) + points(self.cap_h, 20.0, 36.0) + SHADOW_ROOM;
        if notched {
            capsules
        } else {
            capsules.max(points(self.ext_h, 24.0, 40.0))
        }
    }
}

const fn h(whole: i32) -> i32 {
    whole * 100
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            theme: "glass".into(),
            group: "grouped".into(),
            sleeve: "black".into(),
            ink: "auto".into(),
            blur: h(32),
            tint: 20,
            sat: 145,
            rim: 55,
            edge_a: 22,
            shadow: 70,
            spec: 50,
            pblur: h(40),
            ptint: 20,
            cap_h: h(32),
            cap_r: h(10),
            gap: h(6),
            cap_pad: h(3),
            item_gap: h(3),
            inset: h(6),
            edge: h(28),
            dividers: true,
            panel_r: h(16),
            flare: h(10),
            sleeve_r: h(12),
            sleeve_pad: h(7),
            cam_pad: h(8),
            slot: h(26),
            slot_h: h(22),
            slot_r: h(6),
            cur: "pill".into(),
            cur_fill: "ink".into(),
            ext_h: h(32),
            ext_cam: false,
            font: "geist".into(),
            size: h(13),
            weight: h(500),
            tracking: 0,
            nums: "tabular".into(),
            speed: 150,
            bounce: h(1),
            stagger: h(40),
            open: "grow".into(),
            sweep: true,
            intro: true,
            rail_align: "centre".into(),
            ws_place: "notch".into(),
            cap_align: "edges".into(),
            effects: EFFECTS[0].into(),
            skin: String::new(),
            wallpaper: String::new(),
            dark: BTreeMap::new(),
            light: BTreeMap::new(),
            panel_blur: 0,
        }
    }
}

/// The saved look named `selected`, or the Default look.
pub fn active(selected: &str, presets: &BTreeMap<String, Preset>) -> Preset {
    presets.get(selected).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{Preset, active};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn studio_default() -> Value {
        let text = include_str!("../../../../../docs/design/workspace-bar-studio/settings.json");
        serde_json::from_str::<Value>(text).unwrap()["default"].clone()
    }

    #[test]
    fn a_solid_bar_keeps_its_ink_readable_over_black() {
        let mut preset = Preset::default();
        preset.make_solid();
        assert_eq!((preset.tint, preset.ptint), (95, 100));
        assert_eq!(preset.ink, Preset::default().ink);
    }

    #[test]
    fn the_default_preset_matches_the_studio() {
        let mut studio = studio_default();
        studio["edge"] = json!(28);
        studio["inset"] = json!(6);
        studio["capAlign"] = json!("edges");
        studio["curFill"] = json!("ink");
        studio["effects"] = json!("nimble");
        let ours = serde_json::to_value(Preset::default()).unwrap();
        let studio = studio.as_object().unwrap();
        let ours = ours.as_object().unwrap();
        assert_eq!(studio.len(), ours.len());
        for (key, value) in studio {
            let stored = &ours[key];
            match value {
                Value::Number(number) => {
                    let scale = if key == "tracking" { 10_000.0 } else { 100.0 };
                    let whole = (number.as_f64().unwrap() * scale).round() as i64;
                    assert_eq!(stored.as_i64(), Some(whole), "{key}");
                }
                other => assert_eq!(stored, other, "{key}"),
            }
        }
    }

    #[test]
    fn the_capsule_row_fits_the_preset() {
        assert_eq!(Preset::default().capsule_row(true), 46.0);
        let tall = Preset {
            cap_h: 3600,
            inset: 1200,
            ..Preset::default()
        };
        assert_eq!(tall.capsule_row(true), 56.0);
        let tab = Preset {
            ext_h: 4000,
            cap_h: 2000,
            inset: 0,
            ..Preset::default()
        };
        assert_eq!(tab.capsule_row(false), 40.0);
        assert_eq!(tab.capsule_row(true), 28.0);
        let typed = Preset {
            cap_h: 28,
            inset: 5000,
            ..Preset::default()
        };
        assert_eq!(typed.capsule_row(true), 12.0 + 20.0 + 8.0);
    }

    #[test]
    fn a_partial_preset_fills_from_default() {
        let parsed: Preset =
            serde_json::from_value(json!({"theme": "black", "capH": 2800})).unwrap();
        assert_eq!(parsed.theme, "black");
        assert_eq!(parsed.cap_h, 2800);
        assert_eq!(parsed.ws_place, Preset::default().ws_place);
    }

    #[test]
    fn a_look_without_effects_or_with_an_unknown_one_moves_as_nimble() {
        let old: Preset = toml::from_str("theme = \"black\"").unwrap();
        assert_eq!(old.effects, "nimble");
        let known: Preset = toml::from_str("effects = \"morph\"").unwrap();
        assert_eq!(known.effects, "morph");
        for odd in [
            "effects = \"wobble\"",
            "effects = 3",
            "effects = [\"quiet\"]",
        ] {
            let parsed: Preset =
                toml::from_str(odd).unwrap_or_else(|error| panic!("{odd}: {error}"));
            assert_eq!(parsed.effects, "nimble", "{odd}");
        }
        let json: Preset =
            serde_json::from_value(json!({"effects": null, "theme": "black"})).unwrap();
        assert_eq!(
            (json.effects.as_str(), json.theme.as_str()),
            ("nimble", "black")
        );
    }

    #[test]
    fn a_look_without_a_theme_reads_and_writes_as_before() {
        let old: Preset = toml::from_str("theme = \"black\"").unwrap();
        assert_eq!(old.skin, "");
        let written = serde_json::to_value(&old).unwrap();
        assert!(
            written.get("skin").is_none(),
            "older readers see no new field"
        );
        let file: Preset = toml::from_str(
            "skin = \"ember\"\nwallpaper = \"ember-dusk\"\npanelBlur = 1200\n[dark]\naccent = \"#ff9900\"\n[light]\nink = \"#101010\"\n",
        )
        .unwrap();
        assert_eq!(file.wallpaper, "ember-dusk");
        assert_eq!(file.dark.get("accent").map(String::as_str), Some("#ff9900"));
        assert_eq!(file.light.get("ink").map(String::as_str), Some("#101010"));
        assert_eq!(file.panel_blur, 1200);
        let written = serde_json::to_value(&file).unwrap();
        assert_eq!(written["dark"]["accent"], "#ff9900");
        assert_eq!(written["panelBlur"], 1200);
        let ember: Preset = toml::from_str("skin = \"ember\"").unwrap();
        assert_eq!(ember.skin, "ember");
        assert!(super::SKINS.contains(&ember.skin.as_str()));
    }

    #[test]
    fn a_saved_look_is_used_by_name_and_a_missing_one_gives_the_default() {
        let black = Preset {
            theme: "black".into(),
            ..Preset::default()
        };
        let presets = BTreeMap::from([("Night".to_string(), black.clone())]);
        assert_eq!(active("Night", &presets), black);
        assert_eq!(active("Gone", &presets), Preset::default());
        assert_eq!(active("", &presets), Preset::default());
    }
}
