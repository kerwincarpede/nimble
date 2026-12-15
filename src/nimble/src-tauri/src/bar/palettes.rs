use super::settings::ThemeColours;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

type Catalogue = BTreeMap<String, BTreeMap<String, ThemeColours>>;

static PALETTES: LazyLock<Catalogue> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/bar/themes/palettes.json"))
        .expect("built-in bar palettes")
});

#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default)]
pub struct PaletteChoices {
    pub monolith: String,
    pub ember: String,
    pub focus: String,
}

#[derive(Deserialize)]
pub struct PaletteChange {
    skin: String,
    name: String,
}

impl PaletteChoices {
    pub fn empty(&self) -> bool {
        self.monolith.is_empty() && self.ember.is_empty() && self.focus.is_empty()
    }

    pub fn get(&self, skin: &str) -> Option<&'static ThemeColours> {
        let name = match skin {
            "monolith" => &self.monolith,
            "ember" => &self.ember,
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
        match skin.as_str() {
            "monolith" => self.monolith = name,
            "ember" => self.ember = name,
            _ => return Err("Choose Monolith or Ember.".into()),
        }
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
const ORIGINAL_FOCUS: [(&str, &str, &str); 2] = [
    ("monolith", "#ecedef", "#0e1014"),
    ("ember", "#f4a259", "#e48f3a"),
];

/// How strongly the focus highlight draws in each theme's colour, from 0
/// to 100, unless the user chose.
const DEFAULT_FOCUS_OPACITY: [(&str, u8); 2] = [("monolith", 90), ("ember", 55)];

/// The focus opacity the user chose for each theme, from 0 to 100.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default)]
pub struct FocusOpacity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monolith: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ember: Option<u8>,
}

/// Each theme's focus opacity, defaults included, as the page reads it.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusOpacities {
    pub monolith: u8,
    pub ember: u8,
}

#[derive(Deserialize)]
pub struct FocusOpacityChange {
    skin: String,
    opacity: f64,
}

impl FocusOpacity {
    pub fn empty(&self) -> bool {
        self.monolith.is_none() && self.ember.is_none()
    }

    fn chosen(&self, skin: &str) -> Option<u8> {
        match skin {
            "monolith" => self.monolith,
            "ember" => self.ember,
            _ => None,
        }
    }

    /// The focus opacity of the theme `skin`, or none for anything else.
    pub fn get(&self, skin: &str) -> Option<u8> {
        let (_, default) = DEFAULT_FOCUS_OPACITY.iter().find(|(id, _)| *id == skin)?;
        Some(self.chosen(skin).unwrap_or(*default))
    }

    pub fn effective(&self) -> FocusOpacities {
        FocusOpacities {
            monolith: self.get("monolith").unwrap_or(100),
            ember: self.get("ember").unwrap_or(100),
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
            _ => return Err("Choose Monolith or Ember.".into()),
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
    })
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn each_theme_has_a_focus_opacity_the_user_can_change() {
        let mut opacity = FocusOpacity::default();
        assert_eq!(
            opacity.effective(),
            FocusOpacities {
                monolith: 90,
                ember: 55
            }
        );
        assert_eq!(opacity.get("studio"), None);
        opacity.set(change("ember", 40.0)).unwrap();
        assert_eq!(opacity.get("ember"), Some(40));
        assert_eq!(opacity.get("monolith"), Some(90));
        assert!(opacity.set(change("ember", 101.0)).is_err());
        assert!(opacity.set(change("ember", -1.0)).is_err());
        assert!(opacity.set(change("studio", 50.0)).is_err());
        assert_eq!(
            opacity.get("ember"),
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
    fn a_hand_edited_focus_opacity_keeps_the_default_where_it_is_wrong() {
        let theme: ThemeColours = serde_json::from_value(serde_json::json!({
            "focusOpacity": { "monolith": 140, "ember": 30 }
        }))
        .unwrap();
        assert_eq!(theme.focus_opacity.effective().monolith, 90);
        assert_eq!(theme.focus_opacity.effective().ember, 30);
        let theme: ThemeColours = serde_json::from_value(serde_json::json!({
            "focusOpacity": "loud", "palettes": { "focus": "ember" }
        }))
        .unwrap();
        assert_eq!(theme.focus_strength(), 55);
    }
}
