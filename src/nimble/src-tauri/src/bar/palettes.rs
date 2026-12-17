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

    #[test]
    fn overdrive_palettes_give_every_colour_in_both_appearances() {
        let overdrive = &PALETTES["overdrive"];
        let names: Vec<_> = overdrive.keys().map(String::as_str).collect();
        assert_eq!(names, ["Afterglow", "Chrome", "Gulf", "Paddock", "Volt"]);
        let keys: Vec<_> = overdrive["Gulf"].dark.keys().collect();
        for (name, palette) in overdrive {
            for colours in [&palette.dark, &palette.light] {
                assert_eq!(colours.keys().collect::<Vec<_>>(), keys, "{name}");
            }
        }
    }

    #[test]
    fn halo_palettes_carry_a_gradient_pair_in_both_appearances() {
        let halo = &PALETTES["halo"];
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
        }
        assert_eq!(named("halo", "Frost").unwrap().dark["accent"], "#8ab4ff");
        assert_eq!(named("halo", "Frost").unwrap().dark["accent2"], "#c6a8ff");
        assert!(named("halo", "Lagoon").is_none(), "Lagoon is Monolith's");
    }

    #[test]
    fn dynamic_capsule_palettes_are_whole_in_both_appearances() {
        let capsule = &PALETTES["capsule"];
        let names: Vec<_> = capsule.keys().map(String::as_str).collect();
        assert_eq!(names, ["Fern", "Fjord", "Mauve", "Neon", "Rosewood"]);
        for (name, palette) in capsule {
            for colours in [&palette.dark, &palette.light] {
                for key in [
                    "surface", "panel", "segment", "ink", "inkMuted", "accent", "accent2",
                    "onAccent", "ok", "warn", "bad", "line", "track", "fill", "pace",
                ] {
                    assert!(colours.contains_key(key), "{name} {key}");
                }
            }
        }
        assert_eq!(named("capsule", "Mauve").unwrap().dark["accent"], "#cba6f7");
    }

    #[test]
    fn orchid_palettes_carry_three_colours_and_every_token_in_both_appearances() {
        let orchid = &PALETTES["orchid"];
        let names: Vec<_> = orchid.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["Anemone", "Eucalyptus", "Hydrangea", "Marigold", "Sakura"]
        );
        for (name, palette) in orchid {
            for colours in [&palette.dark, &palette.light] {
                for key in [
                    "surface",
                    "segment",
                    "segmentHigh",
                    "ink",
                    "inkMuted",
                    "accent",
                    "accent2",
                    "accent3",
                    "onAccent",
                    "ok",
                    "warn",
                    "bad",
                    "panel",
                ] {
                    assert!(colours.contains_key(key), "{name} {key}");
                }
            }
        }
    }
}
