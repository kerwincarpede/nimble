use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

type Catalogue = BTreeMap<String, BTreeMap<String, Palette>>;

static PALETTES: LazyLock<Catalogue> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/bar/themes/palettes.json"))
        .expect("built-in bar palettes")
});

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Palette {
    pub dark: BTreeMap<String, String>,
    pub light: BTreeMap<String, String>,
    pub focus: Option<FocusPair>,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusPair {
    dark: u8,
    light: u8,
}

impl FocusPair {
    fn pick(self, dark: bool) -> u8 {
        if dark { self.dark } else { self.light }
    }
}

impl Palette {
    pub fn accent(&self, dark: bool) -> Option<&str> {
        let colours = if dark { &self.dark } else { &self.light };
        colours.get("accent").map(String::as_str)
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default)]
pub struct PaletteChoices {
    pub monolith: String,
    pub ember: String,
    pub halo: String,
    pub focus: String,
}

#[derive(Deserialize)]
pub struct PaletteChange {
    skin: String,
    name: String,
}

const WHICH_THEME: &str = "Choose Monolith, Ember or Halo.";

impl PaletteChoices {
    pub fn empty(&self) -> bool {
        self.monolith.is_empty()
            && self.ember.is_empty()
            && self.halo.is_empty()
            && self.focus.is_empty()
    }

    fn slot(&mut self, skin: &str) -> Option<&mut String> {
        match skin {
            "monolith" => Some(&mut self.monolith),
            "ember" => Some(&mut self.ember),
            "halo" => Some(&mut self.halo),
            _ => None,
        }
    }

    pub fn get(&self, skin: &str) -> Option<&'static Palette> {
        let name = match skin {
            "monolith" => &self.monolith,
            "ember" => &self.ember,
            "halo" => &self.halo,
            _ => return None,
        };
        if name.is_empty() {
            return None;
        }
        PALETTES.get(skin)?.get(name)
    }

    pub fn choose(&mut self, change: PaletteChange) -> Result<(), String> {
        let PaletteChange { skin, name } = change;
        if !name.is_empty()
            && !PALETTES
                .get(&skin)
                .is_some_and(|list| list.contains_key(&name))
        {
            return Err("Choose a palette for this theme.".into());
        }
        *self.slot(&skin).ok_or(WHICH_THEME)? = name;
        self.focus = skin;
        Ok(())
    }
}

impl PaletteChoices {
    /// The colour the focus highlight takes from the theme it follows: the
    /// chosen palette's accent, or the theme's own on its Original palette.
    pub fn focus_accent(&self, dark: bool) -> Option<&'static str> {
        if let Some(palette) = self.get(&self.focus) {
            return palette.accent(dark);
        }
        ORIGINAL_FOCUS
            .iter()
            .find(|(skin, _, _)| *skin == self.focus)
            .map(|(_, on_dark, on_light)| if dark { *on_dark } else { *on_light })
    }
}

/// Each theme's own focus colour, its accent, on dark and on light.
const ORIGINAL_FOCUS: [(&str, &str, &str); 3] = [
    ("monolith", "#ecedef", "#0e1014"),
    ("ember", "#f4a259", "#e48f3a"),
    ("halo", "#33ccff", "#087aad"),
];

/// How strongly the focus highlight draws in each theme's colour on dark and
/// on light, from 0 to 100, unless the user or the chosen palette says.
const DEFAULT_FOCUS_OPACITY: [(&str, u8, u8); 3] =
    [("monolith", 90, 90), ("ember", 55, 55), ("halo", 50, 75)];

/// The focus opacity the user chose for each theme, from 0 to 100.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default)]
pub struct FocusOpacity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monolith: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ember: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halo: Option<u8>,
}

/// Each theme's focus opacity in one appearance, defaults included, as the
/// page reads it.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusOpacities {
    pub monolith: u8,
    pub ember: u8,
    pub halo: u8,
}

#[derive(Deserialize)]
pub struct FocusOpacityChange {
    skin: String,
    opacity: f64,
}

impl FocusOpacity {
    pub fn empty(&self) -> bool {
        self.monolith.is_none() && self.ember.is_none() && self.halo.is_none()
    }

    fn chosen(&self, skin: &str) -> Option<u8> {
        match skin {
            "monolith" => self.monolith,
            "ember" => self.ember,
            "halo" => self.halo,
            _ => None,
        }
    }

    /// The focus opacity of the theme `skin` in one appearance: the user's
    /// choice, else the chosen palette's, else the theme's own. None for
    /// anything that is not a theme.
    pub fn strength(&self, skin: &str, palettes: &PaletteChoices, dark: bool) -> Option<u8> {
        let (_, on_dark, on_light) = DEFAULT_FOCUS_OPACITY
            .iter()
            .find(|(id, _, _)| *id == skin)?;
        let palette = palettes
            .get(skin)
            .and_then(|palette| palette.focus)
            .map(|pair| pair.pick(dark));
        Some(
            self.chosen(skin)
                .or(palette)
                .unwrap_or(if dark { *on_dark } else { *on_light }),
        )
    }

    pub fn effective(&self, palettes: &PaletteChoices, dark: bool) -> FocusOpacities {
        let of = |skin: &str| self.strength(skin, palettes, dark).unwrap_or(100);
        FocusOpacities {
            monolith: of("monolith"),
            ember: of("ember"),
            halo: of("halo"),
        }
    }

    pub fn set(&mut self, change: FocusOpacityChange) -> Result<(), String> {
        let FocusOpacityChange { skin, opacity } = change;
        if !(0.0..=100.0).contains(&opacity) {
            return Err("Choose an opacity from 0 to 100%.".into());
        }
        // Checked to lie from 0 to 100 above.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let opacity = Some(opacity.round() as u8);
        match skin.as_str() {
            "monolith" => self.monolith = opacity,
            "ember" => self.ember = opacity,
            "halo" => self.halo = opacity,
            _ => return Err(WHICH_THEME.into()),
        }
        Ok(())
    }
}

/// Reads `focusOpacity` without ever failing: a theme whose value is not a
/// whole number from 0 to 100 keeps its default.
pub fn lenient_focus_opacity<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<FocusOpacity, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let read = |skin: &str| {
        value
            .get(skin)
            .and_then(serde_json::Value::as_u64)
            .filter(|opacity| *opacity <= 100)
            .and_then(|opacity| u8::try_from(opacity).ok())
    };
    Ok(FocusOpacity {
        monolith: read("monolith"),
        ember: read("ember"),
        halo: read("halo"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::settings::ThemeColours;
    use super::*;

    #[test]
    fn palettes_stay_with_their_skin_and_focus_follows_the_latest_choice() {
        let mut theme = ThemeColours::default();
        for (skin, list) in PALETTES.iter() {
            assert_eq!(list.len(), if skin == "ember" { 6 } else { 5 });
            for (name, colours) in list {
                theme
                    .palettes
                    .choose(PaletteChange {
                        skin: skin.clone(),
                        name: name.clone(),
                    })
                    .unwrap();
                for dark in [true, false] {
                    assert!(colours.accent(dark).is_some());
                    assert_eq!(theme.accent(dark), colours.accent(dark));
                }
            }
        }
        let before = theme.clone();
        assert!(
            theme
                .palettes
                .choose(PaletteChange {
                    skin: "ember".into(),
                    name: "Lagoon".into()
                })
                .is_err()
        );
        assert_eq!(theme, before);
        theme
            .palettes
            .choose(PaletteChange {
                skin: "monolith".into(),
                name: String::new(),
            })
            .unwrap();
        assert!(theme.palettes.get("ember").is_some());
        assert_eq!(
            (theme.accent(true), theme.accent(false)),
            (Some("#ecedef"), Some("#0e1014")),
            "the Original palette gives Monolith's own focus colour"
        );
        theme
            .palettes
            .choose(PaletteChange {
                skin: "ember".into(),
                name: String::new(),
            })
            .unwrap();
        assert_eq!(
            (theme.accent(true), theme.accent(false)),
            (Some("#f4a259"), Some("#e48f3a"))
        );
        assert_eq!(
            ThemeColours::default().accent(true),
            None,
            "no theme chosen yet leaves the highlight's own colour"
        );
    }

    #[test]
    fn choosing_an_original_palette_saves_the_theme_the_focus_follows() {
        let mut theme = ThemeColours::default();
        theme
            .palettes
            .choose(PaletteChange {
                skin: "ember".into(),
                name: String::new(),
            })
            .unwrap();
        let saved = serde_json::to_value(&theme).unwrap();
        assert_eq!(saved["palettes"]["focus"], "ember");
        let loaded: ThemeColours = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.accent(true), Some("#f4a259"));
    }

    fn change(skin: &str, opacity: f64) -> FocusOpacityChange {
        FocusOpacityChange {
            skin: skin.into(),
            opacity,
        }
    }

    fn pick(skin: &str, name: &str) -> PaletteChange {
        PaletteChange {
            skin: skin.into(),
            name: name.into(),
        }
    }

    #[test]
    fn each_theme_has_a_focus_opacity_the_user_can_change() {
        let mut opacity = FocusOpacity::default();
        let originals = PaletteChoices::default();
        assert_eq!(
            opacity.effective(&originals, true),
            FocusOpacities {
                monolith: 90,
                ember: 55,
                halo: 50
            }
        );
        assert_eq!(opacity.strength("studio", &originals, true), None);
        opacity.set(change("ember", 40.0)).unwrap();
        assert_eq!(opacity.strength("ember", &originals, true), Some(40));
        assert_eq!(opacity.strength("ember", &originals, false), Some(40));
        assert_eq!(opacity.strength("monolith", &originals, true), Some(90));
        assert!(opacity.set(change("ember", 101.0)).is_err());
        assert!(opacity.set(change("ember", -1.0)).is_err());
        assert!(opacity.set(change("studio", 50.0)).is_err());
        assert_eq!(
            opacity.strength("ember", &originals, true),
            Some(40),
            "a refused change keeps the last"
        );
        assert_eq!(
            serde_json::to_value(&opacity).unwrap(),
            serde_json::json!({ "ember": 40 }),
            "only a chosen value is saved"
        );
    }

    #[test]
    fn halo_draws_its_focus_lighter_on_dark_than_on_light_and_each_palette_has_its_own() {
        let mut theme = ThemeColours::default();
        theme.palettes.choose(pick("halo", "")).unwrap();
        assert_eq!(
            (theme.accent(true), theme.accent(false)),
            (Some("#33ccff"), Some("#087aad"))
        );
        assert_eq!(
            (theme.focus_strength(true), theme.focus_strength(false)),
            (50, 75)
        );
        for (name, dark, light) in [
            ("Orchid", 60, 70),
            ("Dusk", 55, 75),
            ("Frost", 55, 80),
            ("Moss", 50, 80),
            ("Graphite", 60, 70),
        ] {
            theme.palettes.choose(pick("halo", name)).unwrap();
            assert_eq!(
                (theme.focus_strength(true), theme.focus_strength(false)),
                (dark, light),
                "{name}"
            );
        }
        theme.focus_opacity.set(change("halo", 35.0)).unwrap();
        assert_eq!(
            (theme.focus_strength(true), theme.focus_strength(false)),
            (35, 35),
            "the user's choice wins in both appearances"
        );
        assert_eq!(
            theme.focus_opacity.effective(&theme.palettes, false).halo,
            35
        );
    }

    #[test]
    fn halo_palettes_carry_a_gradient_pair_in_both_appearances() {
        let halo = PALETTES.get("halo").expect("Halo palettes");
        let names: Vec<_> = halo.keys().map(String::as_str).collect();
        assert_eq!(names, ["Dusk", "Frost", "Graphite", "Moss", "Orchid"]);
        for (name, palette) in halo {
            for colours in [&palette.dark, &palette.light] {
                for key in [
                    "surface", "panel", "accent", "accent2", "onAccent", "warn", "bad",
                ] {
                    assert!(colours.contains_key(key), "{name} {key}");
                }
            }
            assert!(palette.focus.is_some(), "{name}");
        }
        assert_eq!(halo["Frost"].accent(true), Some("#8ab4ff"));
        assert_eq!(halo["Frost"].dark["accent2"], "#c6a8ff");
        let mut choices = PaletteChoices::default();
        assert!(
            choices.choose(pick("halo", "Lagoon")).is_err(),
            "a Monolith palette"
        );
        assert!(choices.choose(pick("aurora", "")).is_err());
        choices.choose(pick("halo", "Moss")).unwrap();
        assert_eq!(
            (choices.halo.as_str(), choices.focus.as_str()),
            ("Moss", "halo")
        );
        assert_eq!(choices.focus_accent(false), Some("#557f16"));
    }

    #[test]
    fn a_hand_edited_focus_opacity_keeps_the_default_where_it_is_wrong() {
        let theme: ThemeColours = serde_json::from_value(serde_json::json!({
            "focusOpacity": { "monolith": 140, "ember": 30, "halo": "dim" }
        }))
        .unwrap();
        let originals = PaletteChoices::default();
        assert_eq!(theme.focus_opacity.effective(&originals, true).monolith, 90);
        assert_eq!(theme.focus_opacity.effective(&originals, true).ember, 30);
        assert_eq!(theme.focus_opacity.effective(&originals, false).halo, 75);
        let theme: ThemeColours = serde_json::from_value(serde_json::json!({
            "focusOpacity": "loud", "palettes": { "focus": "ember" }
        }))
        .unwrap();
        assert_eq!(theme.focus_strength(true), 55);
    }
}
