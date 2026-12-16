use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;

pub type Colours = BTreeMap<String, String>;

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub dark: Colours,
    pub light: Colours,
}

static PALETTES: LazyLock<BTreeMap<String, BTreeMap<String, Palette>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/bar/themes/palettes.json"))
        .expect("built-in bar palettes")
});

pub fn named(skin: &str, name: &str) -> Option<&'static Palette> {
    PALETTES.get(skin)?.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::styles;

    #[test]
    fn every_palette_belongs_to_a_theme_and_gives_its_accent_in_both_appearances() {
        for (skin, list) in PALETTES.iter() {
            assert!(styles::get(skin).is_some(), "{skin} ships");
            assert!(!list.is_empty(), "{skin}");
            for (name, palette) in list {
                for colours in [&palette.dark, &palette.light] {
                    assert!(
                        crate::manager::desk_config::is_hex_color(&colours["accent"]),
                        "{skin} {name}"
                    );
                }
            }
        }
        assert!(named("ember", "Garnet").is_some());
        assert!(named("ember", "Lagoon").is_none(), "Lagoon is Monolith's");
    }
}
