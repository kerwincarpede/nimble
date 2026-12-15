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
        self.monolith.is_empty() && self.ember.is_empty()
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
        assert_eq!(theme.accent(true), None);
    }
}
