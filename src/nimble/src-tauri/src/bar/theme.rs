use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::bar_presets::{self, Catalogue, Edge, Entry};
use super::colour::solid_hex;
use super::palettes::{self, Colours, Palette};
use super::preset::Preset;
use super::styles::{self, Style};
use crate::highlight::look::{FocusOverrides, FocusStyle};
use crate::manager::desk_config::is_hex_color;

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeSettings {
    #[serde(
        skip_serializing_if = "String::is_empty",
        deserialize_with = "lenient_id"
    )]
    #[schemars(with = "String")]
    pub id: String,
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "lenient_map"
    )]
    #[schemars(with = "BTreeMap<String, String>")]
    pub palettes: BTreeMap<String, String>,
    #[serde(deserialize_with = "lenient_map")]
    #[schemars(with = "BTreeMap<String, FocusOverrides>")]
    pub focus: BTreeMap<String, FocusOverrides>,
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "lenient_map"
    )]
    #[schemars(with = "BTreeMap<String, String>")]
    pub dark: Colours,
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "lenient_map"
    )]
    #[schemars(with = "BTreeMap<String, String>")]
    pub light: Colours,
}

fn lenient_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Value::deserialize(deserializer)?
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned())
}

fn lenient_map<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<BTreeMap<String, T>, D::Error> {
    let Value::Object(fields) = Value::deserialize(deserializer)? else {
        return Ok(BTreeMap::new());
    };
    Ok(fields
        .into_iter()
        .filter_map(|(key, value)| Some((key, serde_json::from_value(value).ok()?)))
        .collect())
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Source<'a> {
    Shipped(&'static Style),
    File(&'a Entry),
}

impl<'a> Source<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            Self::Shipped(style) => style.id,
            Self::File(entry) => &entry.id,
        }
    }

    pub fn skin(&self) -> Option<&'static Style> {
        match self {
            Self::Shipped(style) => Some(style),
            Self::File(entry) => styles::get(&entry.preset.style.skin),
        }
    }

    pub fn focus(&self) -> FocusStyle {
        self.skin()
            .map_or_else(FocusStyle::plain, |style| style.focus.clone())
    }

    pub fn around_notch(&self) -> &'static [&'static str] {
        self.skin().map_or(&[], |style| style.around_notch)
    }

    pub fn palette(&self, name: &str) -> Option<&'static Palette> {
        palettes::named(self.skin()?.id, name)
    }

    pub fn edge(&self, wanted: Option<Edge>) -> Edge {
        match self {
            Self::Shipped(style) => style.position(wanted),
            Self::File(entry) => entry.preset.bars.first().map_or(Edge::Top, |bar| bar.edge),
        }
    }

    pub fn fallback(&self, position: Edge) -> bar_presets::Fallback {
        match self {
            Self::Shipped(style) => style.template(position).fallback,
            Self::File(entry) => entry
                .preset
                .bars
                .first()
                .map_or(bar_presets::Fallback::Left, |bar| bar.fallback),
        }
    }
}

pub(super) fn chosen<'a>(id: &str, catalogue: &'a Catalogue) -> Option<Source<'a>> {
    if id.is_empty() {
        return None;
    }
    styles::get(id)
        .map(Source::Shipped)
        .or_else(|| catalogue.get(id).map(Source::File))
}

pub(super) fn lookup<'a>(
    id: &str,
    wanted: Option<Edge>,
    catalogue: &'a Catalogue,
) -> Option<(Source<'a>, Edge)> {
    chosen(id, catalogue)
        .map(|source| (source, source.edge(wanted)))
        .or_else(|| {
            styles::alias(id).map(|(style, position)| {
                (
                    Source::Shipped(style),
                    style.position(wanted.or(Some(position))),
                )
            })
        })
}

pub(super) fn gallery(catalogue: &Catalogue) -> impl Iterator<Item = Source<'_>> {
    styles::shipped()
        .iter()
        .map(Source::Shipped)
        .chain(catalogue.presets.iter().map(Source::File))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Accent {
    pub dark: String,
    pub light: String,
}

impl Accent {
    pub fn on(&self, dark: bool) -> &str {
        if dark { &self.dark } else { &self.light }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusLook {
    pub style: FocusStyle,
    pub accent: Accent,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeFocus {
    pub defaults: FocusStyle,
    pub overrides: FocusOverrides,
    pub accent: Accent,
}

#[derive(Deserialize)]
pub struct PaletteChange {
    theme: String,
    name: String,
}

#[derive(Deserialize)]
pub struct FocusChange {
    theme: String,
    overrides: Value,
}

fn hex(colours: &Colours) -> Option<&str> {
    colours
        .get("accent")
        .map(String::as_str)
        .filter(|value| is_hex_color(value))
}

fn known<'a>(id: &str, catalogue: &'a Catalogue) -> Result<Source<'a>, String> {
    chosen(id, catalogue).ok_or_else(|| "Nimble can’t find that theme.".into())
}

impl ThemeSettings {
    pub(super) fn source<'a>(&self, catalogue: &'a Catalogue) -> Source<'a> {
        if self.id.is_empty() {
            return Source::Shipped(styles::default_style());
        }
        chosen(&self.id, catalogue)
            .or_else(|| styles::alias(&self.id).map(|(style, _)| Source::Shipped(style)))
            .unwrap_or(Source::Shipped(styles::default_style()))
    }

    fn palette(&self, source: &Source<'_>) -> Option<&'static Palette> {
        source.palette(self.palettes.get(source.id())?)
    }

    pub(super) fn apply(&self, source: &Source<'_>, look: &mut Preset) {
        if let Some(palette) = self.palette(source) {
            look.dark.extend(palette.dark.clone());
            look.light.extend(palette.light.clone());
        }
        for (palette, overrides) in [(&mut look.dark, &self.dark), (&mut look.light, &self.light)] {
            for (name, value) in overrides {
                if is_hex_color(value) {
                    palette.insert(name.clone(), value.clone());
                }
            }
        }
    }

    pub(super) fn accent(&self, source: &Source<'_>) -> Accent {
        let palette = self.palette(source);
        let file = match source {
            Source::File(entry) => Some(&entry.preset.style),
            Source::Shipped(_) => None,
        };
        let (dark, light) = source.skin().unwrap_or(styles::default_style()).accent;
        let pick = |own: &Colours,
                    palette: Option<&'static Colours>,
                    file: Option<&Colours>,
                    original: &str| {
            hex(own)
                .or_else(|| palette.and_then(hex))
                .map(str::to_owned)
                .or_else(|| solid_hex(file?.get("accent")?))
                .unwrap_or_else(|| original.to_owned())
        };
        Accent {
            dark: pick(
                &self.dark,
                palette.map(|palette| &palette.dark),
                file.map(|look| &look.dark),
                dark,
            ),
            light: pick(
                &self.light,
                palette.map(|palette| &palette.light),
                file.map(|look| &look.light),
                light,
            ),
        }
    }

    pub(super) fn focus_of(&self, source: &Source<'_>) -> ThemeFocus {
        let defaults = source.focus();
        let saved = self.focus.get(source.id()).cloned().unwrap_or_default();
        ThemeFocus {
            overrides: saved.beyond(&defaults),
            defaults,
            accent: self.accent(source),
        }
    }

    pub(super) fn choose(&mut self, id: &str, catalogue: &Catalogue) -> Result<(), String> {
        known(id, catalogue)?.id().clone_into(&mut self.id);
        Ok(())
    }

    pub(super) fn choose_palette(
        &mut self,
        change: PaletteChange,
        catalogue: &Catalogue,
    ) -> Result<(), String> {
        let PaletteChange { theme, name } = change;
        let source = known(&theme, catalogue)?;
        if name.is_empty() {
            self.palettes.remove(&theme);
        } else if source.palette(&name).is_some() {
            self.palettes.insert(theme, name);
        } else {
            return Err("Choose a palette this theme has.".into());
        }
        Ok(())
    }

    pub(super) fn change_focus(
        &mut self,
        change: FocusChange,
        catalogue: &Catalogue,
    ) -> Result<(), String> {
        let source = known(&change.theme, catalogue)?;
        let overrides = FocusOverrides::checked(&change.overrides)?.beyond(&source.focus());
        if overrides.is_empty() {
            self.focus.remove(&change.theme);
        } else {
            self.focus.insert(change.theme, overrides);
        }
        Ok(())
    }
}

fn look_in(bar: Option<&Value>, catalogue: &Catalogue) -> FocusLook {
    let theme = bar
        .and_then(|bar| bar.get("theme"))
        .and_then(|theme| serde_json::from_value::<ThemeSettings>(theme.clone()).ok())
        .unwrap_or_default();
    let ThemeFocus {
        defaults,
        overrides,
        accent,
    } = theme.focus_of(&theme.source(catalogue));
    FocusLook {
        style: overrides.over(&defaults),
        accent,
    }
}

pub(crate) fn focus_look(bar: Option<&Value>) -> FocusLook {
    look_in(bar, &bar_presets::current())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::bar_presets::BarPreset;
    use serde_json::json;

    fn files() -> Catalogue {
        let file = |id: &str, style: Value| Entry {
            id: id.into(),
            preset: BarPreset {
                name: id.into(),
                style: serde_json::from_value(style).unwrap(),
                ..BarPreset::default()
            },
        };
        Catalogue {
            presets: vec![
                file("plain", json!({})),
                file(
                    "dusk",
                    json!({ "skin": "ember", "dark": { "accent": "#ffb000" } }),
                ),
            ],
            problems: Vec::new(),
        }
    }

    fn look(theme: Value) -> FocusLook {
        look_in(Some(&json!({ "theme": theme })), &files())
    }

    fn change<T: serde::de::DeserializeOwned>(value: Value) -> T {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_saved_value_the_theme_now_starts_with_is_not_a_change() {
        let theme: ThemeSettings = change(json!({
            "id": "ember",
            "focus": { "ember": { "roundness": "auto", "width": 4 } }
        }));
        let catalogue = files();
        let focus = theme.focus_of(&theme.source(&catalogue));
        assert_eq!(
            serde_json::to_value(&focus.overrides).unwrap(),
            json!({ "width": 4 })
        );
    }

    #[test]
    fn each_theme_starts_with_its_own_focus_style_and_accent() {
        let fresh = look_in(None, &files());
        assert_eq!(fresh.style, FocusStyle::themed(90));
        assert_eq!(
            (fresh.accent.on(true), fresh.accent.on(false)),
            ("#ecedef", "#0e1014")
        );
        let ember = look(json!({ "id": "ember" }));
        assert_eq!(ember.style, FocusStyle::themed(55));
        assert_eq!(ember.accent.on(true), "#f4a259");
        let dusk = look(json!({ "id": "dusk" }));
        assert_eq!(
            dusk.style,
            FocusStyle::themed(55),
            "a file takes the defaults of the skin it draws"
        );
        assert_eq!(
            (dusk.accent.on(true), dusk.accent.on(false)),
            ("#ffb000", "#e48f3a")
        );
        assert_eq!(look(json!({ "id": "plain" })).style, FocusStyle::plain());
        assert_eq!(
            look(json!({ "id": "deleted" })),
            fresh,
            "a theme that is gone gives way to Monolith"
        );
    }

    #[test]
    fn the_accent_follows_the_palette_and_a_colour_written_by_hand_wins() {
        let garnet = palettes::named("ember", "Garnet").unwrap();
        let chosen = look(json!({ "id": "ember", "palettes": { "ember": "Garnet" } }));
        assert_eq!(chosen.accent.on(true), garnet.dark["accent"]);
        assert_eq!(chosen.accent.on(false), garnet.light["accent"]);
        let by_hand = look(json!({
            "id": "ember",
            "palettes": { "ember": "Garnet" },
            "dark": { "accent": "#73e5cf" },
            "light": { "accent": "invalid" }
        }));
        assert_eq!(by_hand.accent.on(true), "#73e5cf");
        assert_eq!(by_hand.accent.on(false), garnet.light["accent"]);
        let other = look(json!({ "id": "monolith", "palettes": { "ember": "Garnet" } }));
        assert_eq!(
            other.accent.on(true),
            "#ecedef",
            "a palette stays with its theme"
        );
    }

    #[test]
    fn the_focus_mark_takes_a_theme_file_s_accent_however_it_is_written() {
        let accent = |written: &str| {
            let mut files = files();
            for entry in &mut files.presets {
                entry
                    .preset
                    .style
                    .dark
                    .insert("accent".into(), written.into());
            }
            let theme: ThemeSettings = change(json!({ "id": "dusk" }));
            theme.accent(&theme.source(&files)).dark
        };
        assert_eq!(accent("#ffb000"), "#ffb000");
        assert_eq!(accent("rgb(255 176 0)"), "#ffb000");
        assert_eq!(accent("#fb0"), "#ffbb00");
        assert_eq!(accent("tomato"), "#f4a259");
    }

    #[test]
    fn a_theme_s_overrides_apply_only_to_it_and_a_bad_one_is_left_out() {
        let focus = json!({
            "ember": { "opacity": 40, "color": "#336699", "mark": "neon" },
            "monolith": "loud"
        });
        let ember = look(json!({ "id": "ember", "focus": focus })).style;
        assert_eq!((ember.opacity, ember.color.as_ref()), (40, "#336699"));
        assert_eq!(ember.mark, crate::highlight::Mark::Frame);
        assert_eq!(
            look(json!({ "id": "monolith", "focus": focus })).style,
            FocusStyle::themed(90)
        );
    }

    #[test]
    fn a_hand_edited_theme_table_never_fails_the_settings() {
        for theme in [
            json!({ "id": 3, "palettes": "Garnet", "focus": 7, "dark": ["red"], "light": null }),
            json!({ "palettes": { "ember": 4 }, "focus": { "ember": 4 } }),
        ] {
            let read: ThemeSettings = serde_json::from_value(theme).unwrap();
            assert_eq!(read.source(&files()).id(), "monolith");
            assert!(read.palettes.is_empty());
        }
    }

    #[test]
    fn choices_are_checked_and_saved_only_where_they_differ() {
        let files = files();
        let mut theme = ThemeSettings::default();
        assert!(theme.choose("nope", &files).is_err());
        assert!(
            theme.choose("strip", &files).is_err(),
            "a retired name is no theme"
        );
        theme.choose("dusk", &files).unwrap();
        assert_eq!(theme.id, "dusk");

        let palette = |theme: &str, name: &str| change(json!({ "theme": theme, "name": name }));
        assert!(
            theme
                .choose_palette(palette("ember", "Lagoon"), &files)
                .is_err()
        );
        assert!(
            theme
                .choose_palette(palette("plain", "Garnet"), &files)
                .is_err()
        );
        theme
            .choose_palette(palette("ember", "Garnet"), &files)
            .unwrap();
        theme
            .choose_palette(palette("dusk", "Garnet"), &files)
            .unwrap();
        theme.choose_palette(palette("dusk", ""), &files).unwrap();
        assert_eq!(
            theme.palettes,
            BTreeMap::from([("ember".into(), "Garnet".into())])
        );

        let focus = |overrides: Value| change(json!({ "theme": "ember", "overrides": overrides }));
        theme
            .change_focus(focus(json!({ "opacity": 40, "width": 2 })), &files)
            .unwrap();
        assert_eq!(
            serde_json::to_value(&theme.focus).unwrap(),
            json!({ "ember": { "opacity": 40 } })
        );
        theme
            .change_focus(focus(json!({ "width": 4 })), &files)
            .unwrap();
        assert_eq!(
            serde_json::to_value(&theme.focus).unwrap(),
            json!({ "ember": { "width": 4 } }),
            "a change replaces the whole set"
        );
        assert!(
            theme
                .change_focus(focus(json!({ "color": "red" })), &files)
                .is_err()
        );
        theme.change_focus(focus(json!({})), &files).unwrap();
        assert!(theme.focus.is_empty());
    }

    #[test]
    fn a_palette_and_colours_written_by_hand_reach_the_bar_s_look() {
        let theme: ThemeSettings = change(json!({
            "id": "ember",
            "palettes": { "ember": "Garnet" },
            "dark": { "accent": "#72e3cc" },
            "light": { "accent": "invalid" }
        }));
        let files = Catalogue::default();
        let source = theme.source(&files);
        let mut look = styles::get("ember").unwrap().look();
        theme.apply(&source, &mut look);
        let garnet = palettes::named("ember", "Garnet").unwrap();
        assert_eq!(look.dark["accent"], "#72e3cc");
        assert_eq!(look.light["accent"], garnet.light["accent"]);
        assert_eq!(look.dark["surface"], garnet.dark["surface"]);
    }
}
