use serde_json::{Map, Value, json};

use super::bar_presets::{Catalogue, DisplayKind, Edge, Rules};
use super::settings::WidgetSetting;
use super::styles;
use super::theme::{self, Source};
use crate::highlight::look::{FocusOverrides, FocusStyle, LOOK_KEYS, THEME_COLOUR};
use crate::highlight::{MIN_OPACITY, Mark, Roundness};
use crate::manager::desk_config::is_hex_color;
use crate::runtime::edits::apply_edits;

type Fields = Map<String, Value>;

const BEFORE_THEMES: &str = "nimble";
const CUSTOM_LOOK: &str = "Custom look";
const FULL_STRENGTH: u8 = 100;

fn fields(value: Option<Value>) -> Fields {
    match value {
        Some(Value::Object(fields)) => fields,
        _ => Fields::new(),
    }
}

fn table<'a>(of: &'a Fields, key: &str) -> Option<&'a Fields> {
    of.get(key).and_then(Value::as_object)
}

fn text<'a>(of: &'a Fields, key: &str) -> Option<&'a str> {
    of.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

pub(crate) fn up_to_date(
    bar: Option<Value>,
    highlight: Option<Value>,
    catalogue: &Catalogue,
) -> (Option<Value>, Option<Value>) {
    if bar.is_none() && highlight.is_none() {
        return (None, None);
    }
    let mut bar = fields(bar);
    let mut theme = fields(bar.remove("theme"));
    let leftovers = left_over(&bar, &theme);
    let old = leftovers || !theme.get("focus").is_some_and(Value::is_object);
    let mut overrides = fields(theme.remove("focus"));
    let mut highlight = highlight.map(|value| fields(Some(value)));
    let look = take_look(highlight.as_mut(), old, leftovers);
    let colouring = Colouring::take(&mut theme);
    if old {
        if text(&theme, "id").is_none()
            && let Some(id) = first_choice(&bar, catalogue)
        {
            theme.insert("id".into(), id.into());
        }
        let now = chosen_source(&theme, catalogue);
        let rules = rules_in(&bar);
        if let Some(displays) = bar.get_mut("displays").and_then(Value::as_object_mut) {
            for display in displays.values_mut().filter_map(Value::as_object_mut) {
                bring_up_to_date(display, &now, &rules, catalogue);
            }
        }
        share_palettes(&mut theme, catalogue);
    }
    for source in theme::gallery(catalogue) {
        let defaults = source.focus();
        let explicit = overrides
            .get(source.id())
            .map(FocusOverrides::read)
            .unwrap_or_default();
        let merged = explicit
            .clone()
            .or(colouring.carried(&source, look.as_ref()))
            .beyond(&defaults);
        if merged == explicit {
            continue;
        }
        let written = overrides.remove(source.id()).unwrap_or_else(|| json!({}));
        let changed = apply_edits(&written, &json!(explicit), json!(merged));
        if changed.as_object().is_none_or(|fields| !fields.is_empty()) {
            overrides.insert(source.id().into(), changed);
        }
    }
    theme.insert("focus".into(), Value::Object(overrides));
    bar.insert("theme".into(), Value::Object(theme));
    (
        Some(Value::Object(bar)),
        highlight.map(|fields| Value::Object(keep_custom_look(fields))),
    )
}

pub(crate) fn replace_bar(stored: Option<Value>, bar: Value) -> Value {
    let Value::Object(mut bar) = bar else {
        return bar;
    };
    let mut theme = fields(bar.remove("theme"));
    if !theme.contains_key("focus") {
        let kept = fields(fields(stored).remove("theme")).remove("focus");
        theme.insert("focus".into(), Value::Object(fields(kept)));
    }
    bar.insert("theme".into(), Value::Object(theme));
    Value::Object(bar)
}

fn left_over(bar: &Fields, theme: &Fields) -> bool {
    theme.contains_key("focusOpacity")
        || table(theme, "palettes").is_some_and(|palettes| followed(palettes).is_some())
        || table(bar, "displays").is_some_and(|displays| {
            displays
                .values()
                .filter_map(Value::as_object)
                .any(|display| {
                    ["preset", "layout", "shows", "drawnNotch"]
                        .iter()
                        .any(|key| display.contains_key(*key))
                })
        })
}

fn followed(palettes: &Fields) -> Option<&str> {
    text(palettes, "focus").filter(|id| styles::get(id).is_some())
}

fn chosen_source<'a>(theme: &Fields, catalogue: &'a Catalogue) -> Source<'a> {
    text(theme, "id")
        .and_then(|id| theme::lookup(id, None, catalogue))
        .map_or(Source::Shipped(styles::default_style()), |(source, _)| {
            source
        })
}

fn rules_in(bar: &Fields) -> Rules {
    bar.get("rules")
        .and_then(|rules| serde_json::from_value(rules.clone()).ok())
        .unwrap_or_default()
}

fn named_rules(rules: &Rules) -> [&str; 4] {
    [
        &rules.notched,
        &rules.builtin,
        &rules.external,
        &rules.ultrawide,
    ]
    .map(|rule| styles::split_rule(rule).0)
}

fn own_choice(display: &Fields) -> Option<(&str, Option<Edge>)> {
    if let Some(id) = text(display, "preset") {
        let position = text(display, "position").and_then(styles::parse_position);
        return Some((id, position));
    }
    let edge = match text(display, "layout")? {
        "capsules" | "wings" | "full" | "centre-wing" => Edge::Top,
        "rail-left" => Edge::Left,
        "rail-right" => Edge::Right,
        _ => return None,
    };
    Some((BEFORE_THEMES, Some(edge)))
}

fn own_theme<'a>(display: &Fields, catalogue: &'a Catalogue) -> Option<(Source<'a>, Edge)> {
    let (id, wanted) = own_choice(display)?;
    theme::lookup(id, wanted, catalogue)
}

fn first_choice(bar: &Fields, catalogue: &Catalogue) -> Option<String> {
    let of_a_display = table(bar, "displays").and_then(|displays| {
        displays
            .values()
            .filter_map(Value::as_object)
            .find_map(|display| own_theme(display, catalogue))
            .map(|(source, _)| source)
    });
    let rules = rules_in(bar);
    let of_a_rule = || {
        named_rules(&rules)
            .into_iter()
            .filter(|id| *id != styles::DEFAULT)
            .find_map(|id| theme::lookup(id, None, catalogue))
            .map(|(source, _)| source)
    };
    of_a_display
        .or_else(of_a_rule)
        .map(|source| source.id().to_owned())
}

pub(super) struct MainDisplay<'a> {
    pub key: Option<&'a str>,
    pub kind: DisplayKind,
    pub size: (f64, f64),
}

pub(super) fn unsettled(bar: &Value, catalogue: &Catalogue) -> bool {
    bar.as_object().is_some_and(|bar| {
        table(bar, "theme").is_none_or(|theme| text(theme, "id").is_none())
            && first_choice(bar, catalogue).is_some()
    })
}

pub(super) fn theme_of_the_main_display(
    bar: &Value,
    main: &MainDisplay<'_>,
    catalogue: &Catalogue,
) -> String {
    let own = main
        .key
        .and_then(|key| bar.get("displays")?.get(key)?.as_object())
        .and_then(|display| own_theme(display, catalogue));
    let ruled = || {
        let rules = rules_in(bar.as_object()?);
        rules.applying(main.kind, main.size, catalogue)
    };
    own.or_else(ruled)
        .map_or(styles::DEFAULT, |(source, _)| source.id())
        .to_owned()
}

fn bring_up_to_date(display: &mut Fields, now: &Source<'_>, rules: &Rules, catalogue: &Catalogue) {
    let used = own_theme(display, catalogue);
    let wanted = own_choice(display).and_then(|(_, wanted)| wanted);
    let chosen = own_choice(display).map(|(id, _)| id.to_owned());
    if let Some((_, edge)) = &used
        && (wanted.is_some() || !rules.is_default() || *edge != now.edge(None))
    {
        display.insert("position".into(), styles::position_name(*edge).into());
    }
    let named = named_rules(rules);
    let used = used.map_or_else(
        || ruled(&named, now, catalogue).id().to_owned(),
        |(source, _)| source.id().to_owned(),
    );
    let mut preferred: Vec<&str> = chosen.iter().map(String::as_str).collect();
    preferred.extend(named);
    preferred.push(BEFORE_THEMES);
    for id in styles::retired() {
        preferred.push(id);
    }
    let written = display.remove("widgets");
    let lists = Lists {
        shows: fields(display.remove("shows")),
        before_themes: written.clone().and_then(readable),
    };
    let widgets = lists
        .of(&used, &preferred)
        .or_else(|| lists.before_themes.clone())
        .or_else(|| lists.of(now.id(), &preferred))
        .or(written);
    if let Some(widgets) = widgets {
        display.insert("widgets".into(), widgets);
    }
    if display.remove("drawnNotch") == Some(Value::Bool(true)) && !display.contains_key("notch") {
        display.insert("notch".into(), "notch".into());
    }
    display.remove("preset");
    display.remove("layout");
}

fn ruled<'a>(named: &[&str; 4], now: &Source<'a>, catalogue: &'a Catalogue) -> Source<'a> {
    let mut themes = named
        .iter()
        .filter_map(|id| theme::lookup(id, None, catalogue))
        .map(|(source, _)| source);
    match themes.next() {
        Some(first) if themes.all(|other| other.id() == first.id()) => first,
        _ => *now,
    }
}

struct Lists {
    shows: Fields,
    before_themes: Option<Value>,
}

impl Lists {
    fn of(&self, theme: &str, preferred: &[&str]) -> Option<Value> {
        self.list(theme).or_else(|| {
            preferred
                .iter()
                .filter(|id| styles::alias(id).is_some_and(|(style, _)| style.id == theme))
                .find_map(|id| {
                    (*id == BEFORE_THEMES)
                        .then(|| self.before_themes.clone())
                        .flatten()
                        .or_else(|| self.list(id))
                })
        })
    }

    fn list(&self, id: &str) -> Option<Value> {
        self.shows.get(id).cloned().and_then(readable)
    }
}

fn readable(list: Value) -> Option<Value> {
    list.as_array()?
        .iter()
        .any(|item| serde_json::from_value::<WidgetSetting>(item.clone()).is_ok())
        .then_some(list)
}

fn share_palettes(theme: &mut Fields, catalogue: &Catalogue) {
    let mut palettes = fields(theme.remove("palettes"));
    palettes.retain(|id, name| {
        name.as_str().is_some_and(|name| !name.is_empty())
            && (id != "focus" || catalogue.get(id).is_some())
    });
    for source in theme::gallery(catalogue) {
        if let Some(skin) = source.skin()
            && let Some(name) = palettes.get(skin.id).cloned()
        {
            palettes.entry(source.id()).or_insert(name);
        }
    }
    if !palettes.is_empty() {
        theme.insert("palettes".into(), Value::Object(palettes));
    }
}

enum Look {
    Whole(FocusOverrides),
    Given(FocusOverrides),
}

const OLD_ROUNDNESS: Roundness = Roundness::Pixels(16);

fn take_look(highlight: Option<&mut Fields>, old: bool, leftovers: bool) -> Option<Look> {
    let highlight = highlight?;
    let enabled = highlight.get("enabled") == Some(&Value::Bool(true));
    let given: Fields = LOOK_KEYS
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), highlight.remove(key)?)))
        .collect();
    let written = !given.is_empty();
    let mut own = FocusOverrides::read(&Value::Object(given));
    if old {
        own.roundness = own.roundness.filter(|own| *own != OLD_ROUNDNESS);
        (written || (enabled && leftovers))
            .then(|| Look::Whole(own.or(FocusOverrides::all_of(&FocusStyle::plain()))))
    } else {
        written.then_some(Look::Given(own))
    }
}

struct Colouring {
    follows: bool,
    coloured: bool,
    opacity: Fields,
}

impl Colouring {
    fn take(theme: &mut Fields) -> Self {
        let follows = match theme.get_mut("palettes") {
            Some(Value::Object(palettes)) if followed(palettes).is_some() => {
                palettes.remove("focus");
                true
            }
            _ => false,
        };
        let by_hand = ["dark", "light"].iter().any(|appearance| {
            table(theme, appearance)
                .and_then(|colours| text(colours, "accent"))
                .is_some_and(is_hex_color)
        });
        Self {
            follows,
            coloured: follows || by_hand,
            opacity: fields(theme.remove("focusOpacity")),
        }
    }

    fn chosen_strength(&self, source: &Source<'_>) -> Option<u8> {
        self.opacity
            .get(source.skin()?.id)
            .and_then(Value::as_u64)
            .filter(|opacity| *opacity <= 100)
            .and_then(|opacity| u8::try_from(opacity).ok())
    }

    fn carried(&self, source: &Source<'_>, look: Option<&Look>) -> FocusOverrides {
        match look {
            Some(Look::Given(own)) => own.clone(),
            Some(Look::Whole(own)) if self.coloured => {
                let strength = if self.follows {
                    self.chosen_strength(source)
                        .unwrap_or_else(|| source.focus().opacity)
                } else {
                    FULL_STRENGTH
                };
                FocusOverrides {
                    color: Some(THEME_COLOUR.into()),
                    opacity: Some(scaled(own.opacity.unwrap_or(FULL_STRENGTH), strength)),
                    ..own.clone()
                }
            }
            Some(Look::Whole(own)) => own.clone(),
            None => FocusOverrides {
                opacity: self
                    .chosen_strength(source)
                    .map(|opacity| opacity.max(MIN_OPACITY)),
                ..FocusOverrides::default()
            },
        }
    }
}

fn scaled(own: u8, strength: u8) -> u8 {
    let product = (u16::from(own) * u16::from(strength) + 50) / 100;
    u8::try_from(product)
        .unwrap_or(FULL_STRENGTH)
        .max(MIN_OPACITY)
}

fn keep_custom_look(mut highlight: Fields) -> Fields {
    let Some(custom) = highlight.remove("custom").filter(Value::is_object) else {
        return highlight;
    };
    let frame = FocusStyle::plain();
    let aura = FocusStyle {
        mark: Mark::Aura,
        width: 4,
        opacity: 65,
        ..frame.clone()
    };
    let look = |value: &Value| FocusOverrides::read(value).over(&frame);
    let mut custom = look(&custom);
    if custom.roundness == OLD_ROUNDNESS {
        custom.roundness = frame.roundness;
    }
    let mut saved = match highlight.remove("presets") {
        Some(Value::Array(saved)) => saved,
        _ => Vec::new(),
    };
    let known = saved.iter().any(|preset| {
        look(preset) == custom
            || preset
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| name.trim().eq_ignore_ascii_case(CUSTOM_LOOK))
    });
    if custom != frame && custom != aura && !known {
        let mut preset = fields(Some(json!(custom)));
        preset.insert("name".into(), CUSTOM_LOOK.into());
        saved.push(Value::Object(preset));
    }
    highlight.insert("presets".into(), Value::Array(saved));
    highlight
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::bar_presets::{Bar, BarPreset, Entry};
    use crate::bar::settings::BarSettings;

    fn files() -> Catalogue {
        let file = |id: &str, edge: Edge, style: Value| Entry {
            id: id.into(),
            preset: BarPreset {
                name: id.into(),
                bars: vec![Bar {
                    edge,
                    ..Bar::default()
                }],
                style: serde_json::from_value(style).unwrap(),
            },
        };
        Catalogue {
            presets: vec![
                file("studio", Edge::Bottom, json!({})),
                file("dusk", Edge::Top, json!({ "skin": "ember" })),
            ],
            problems: Vec::new(),
        }
    }

    fn read(bar: Value, highlight: Value) -> (Value, Value) {
        let given = |value: Value| (!value.is_null()).then_some(value);
        let (bar, highlight) = up_to_date(given(bar), given(highlight), &files());
        let again = up_to_date(bar.clone(), highlight.clone(), &files());
        assert_eq!(again, (bar.clone(), highlight.clone()), "reading twice");
        (bar.unwrap_or_default(), highlight.unwrap_or_default())
    }

    fn of_the_shipped_themes(bar: &Value) -> Value {
        let mut focus = bar["theme"]["focus"].clone();
        focus
            .as_object_mut()
            .unwrap()
            .retain(|id, _| styles::get(id).is_some());
        focus
    }

    fn widget(id: &str, enabled: bool) -> Value {
        json!({ "id": id, "enabled": enabled })
    }

    const NOTCHED: (DisplayKind, (f64, f64)) = (DisplayKind::NotchedBuiltIn, (1512.0, 982.0));
    const EXTERNAL: (DisplayKind, (f64, f64)) = (DisplayKind::External, (3840.0, 2160.0));

    fn settled(bar: &Value, key: Option<&str>, (kind, size): (DisplayKind, (f64, f64))) -> String {
        assert!(unsettled(bar, &files()), "{bar}");
        theme_of_the_main_display(bar, &MainDisplay { key, kind, size }, &files())
    }

    fn owner() -> (Value, Value) {
        let bar = json!({
            "enabled": true,
            "theme": {
                "palettes": { "monolith": "", "ember": "Garnet", "focus": "monolith" },
                "focusOpacity": { "ember": 40 }
            },
            "displays": {
                "macbook": {
                    "name": "Built-in Retina Display",
                    "preset": "monolith",
                    "position": "top",
                    "shows": {
                        "monolith": [widget("cpu", true), widget("clock", true)],
                        "ember": [widget("battery", true)]
                    }
                },
                "hisense": {
                    "name": "HISENSE",
                    "preset": "ember",
                    "position": "bottom",
                    "drawnNotch": true,
                    "shows": {
                        "ember": [{ "id": "clock", "enabled": true, "zone": "centre" }],
                        "monolith": [widget("cpu", false)]
                    }
                }
            },
            "layoutNotice": { "enabled": true, "style": "all", "stayMs": 800 }
        });
        let highlight = json!({
            "enabled": true, "mark": "frame", "color": "accent", "blend": 0, "width": 3,
            "opacity": 100, "roundness": 16, "placement": "outside", "motion": "glide",
            "signals": true, "hideInFullScreen": true, "hideWhileMoving": true,
            "ignore": ["Finder"],
            "presets": [{ "name": "Loud", "mark": "aura", "color": "#ff0000", "width": 6 }],
            "custom": {
                "mark": "frame", "color": "#00ff00", "blend": 0, "width": 5, "opacity": 80,
                "roundness": "auto", "placement": "inside", "motion": "jump"
            }
        });
        (bar, highlight)
    }

    #[test]
    fn two_displays_with_their_own_themes_take_the_main_one_and_keep_their_sides_and_widgets() {
        let (mut bar, highlight) = owner();
        assert_eq!(settled(&bar, Some("macbook"), NOTCHED), "monolith");
        assert_eq!(settled(&bar, Some("hisense"), EXTERNAL), "ember");
        bar["theme"]["id"] = "monolith".into();
        assert!(!unsettled(&bar, &files()));
        let (bar, highlight) = read(bar, highlight);
        assert_eq!(
            bar["displays"],
            json!({
                "macbook": {
                    "name": "Built-in Retina Display",
                    "position": "top",
                    "widgets": [widget("cpu", true), widget("clock", true)]
                },
                "hisense": {
                    "name": "HISENSE",
                    "position": "bottom",
                    "notch": "notch",
                    "widgets": [{ "id": "clock", "enabled": true, "zone": "centre" }]
                }
            })
        );
        assert_eq!(bar["theme"]["id"], "monolith");
        assert_eq!(
            bar["theme"]["palettes"],
            json!({ "ember": "Garnet", "dusk": "Garnet" }),
            "a file that draws Ember keeps the palette it showed"
        );
        assert!(bar["theme"].get("focusOpacity").is_none());
        assert_eq!(
            of_the_shipped_themes(&bar),
            json!({
                "monolith": { "width": 3, "motion": "glide" },
                "ember": { "width": 3, "motion": "glide", "opacity": 40 },
                "halo": { "width": 3, "motion": "glide" },
                "capsule": { "width": 3, "motion": "glide" },
                "overdrive": { "width": 3, "motion": "glide" },
                "orchid": { "width": 3, "motion": "glide" },
                "folio": { "width": 3, "motion": "glide" },
                "transit": { "width": 3, "motion": "glide" },
                "tide": { "width": 3, "motion": "glide" }
            }),
            "the theme still colours the highlight, as strongly as before"
        );
        assert_eq!(bar["enabled"], true);
        assert_eq!(bar["layoutNotice"]["stayMs"], 800);
        assert_eq!(
            highlight,
            json!({
                "enabled": true, "signals": true, "hideInFullScreen": true,
                "hideWhileMoving": true, "ignore": ["Finder"],
                "presets": [
                    { "name": "Loud", "mark": "aura", "color": "#ff0000", "width": 6 },
                    {
                        "name": "Custom look", "mark": "frame", "color": "#00ff00", "blend": 0,
                        "width": 5, "opacity": 80, "roundness": "auto", "placement": "inside",
                        "motion": "jump"
                    }
                ]
            })
        );
        let typed: BarSettings = serde_json::from_value(bar.clone()).unwrap();
        let written = serde_json::to_value(typed).unwrap();
        let (again, _) = read(written.clone(), Value::Null);
        assert_eq!(again, written, "what Nimble writes reads back the same");
    }

    #[test]
    fn a_highlight_of_the_user_s_own_stays_the_same_on_every_theme() {
        let (bar, highlight) = read(
            Value::Null,
            json!({ "enabled": true, "color": "#3366FF", "width": 2, "opacity": 100 }),
        );
        assert!(bar["theme"].get("id").is_none());
        let blue = json!({ "color": "#3366ff", "opacity": 100 });
        assert_eq!(
            bar["theme"]["focus"],
            json!({ "monolith": blue, "ember": blue, "halo": blue, "capsule": blue, "overdrive": blue, "orchid": blue, "folio": blue, "transit": blue, "tide": blue, "studio": { "color": "#3366ff" }, "dusk": blue })
        );
        assert_eq!(highlight, json!({ "enabled": true }));
        let (bar, _) = read(Value::Null, json!({ "enabled": true }));
        assert_eq!(
            bar["theme"]["focus"],
            json!({}),
            "a highlight that is only switched on takes the theme's own look"
        );
        let (bar, highlight) = read(Value::Null, json!({ "enabled": false, "signals": false }));
        assert_eq!(bar["theme"]["focus"], json!({}));
        assert_eq!(highlight, json!({ "enabled": false, "signals": false }));
    }

    #[test]
    fn a_highlight_that_followed_the_other_theme_s_colour_now_follows_each_theme() {
        let bar = json!({
            "enabled": true,
            "theme": { "palettes": { "focus": "ember" } },
            "displays": { "d": { "preset": "monolith" } }
        });
        let (bar, _) = read(
            bar,
            json!({ "enabled": true, "opacity": 80, "color": "system" }),
        );
        assert_eq!(bar["theme"]["id"], "monolith");
        assert!(bar["theme"].get("palettes").is_none());
        assert_eq!(
            of_the_shipped_themes(&bar),
            json!({ "monolith": { "opacity": 72 }, "ember": { "opacity": 44 }, "halo": { "opacity": 48 }, "capsule": { "opacity": 64 }, "overdrive": { "opacity": 56 }, "orchid": { "opacity": 48 }, "folio": { "opacity": 68 }, "transit": { "opacity": 56 }, "tide": { "opacity": 52 } })
        );
        let faint = json!({ "theme": { "palettes": { "focus": "ember" }, "focusOpacity": { "ember": 0 } } });
        let (bar, _) = read(faint, json!({ "enabled": true }));
        assert_eq!(bar["theme"]["focus"]["ember"], json!({ "opacity": 10 }));
    }

    #[test]
    fn a_theme_colour_written_by_hand_still_colours_the_highlight_at_its_own_opacity() {
        let bar = json!({ "theme": { "dark": { "accent": "#73e5cf" } } });
        let (bar, _) = read(bar, json!({ "enabled": true, "opacity": 80 }));
        assert_eq!(bar["theme"]["dark"], json!({ "accent": "#73e5cf" }));
        assert_eq!(
            of_the_shipped_themes(&bar),
            json!({ "monolith": { "opacity": 80 }, "ember": { "opacity": 80 }, "halo": { "opacity": 80 }, "overdrive": { "opacity": 80 }, "orchid": { "opacity": 80 }, "folio": { "opacity": 80 }, "transit": { "opacity": 80 }, "tide": { "opacity": 80 } })
        );
    }

    #[test]
    fn an_old_focus_opacity_alone_becomes_that_theme_s_opacity() {
        let opacity = |value: Value| {
            let (bar, _) = read(json!({ "theme": { "focusOpacity": value } }), Value::Null);
            of_the_shipped_themes(&bar)
        };
        assert_eq!(
            opacity(json!({ "ember": 40 })),
            json!({ "ember": { "opacity": 40 } })
        );
        assert_eq!(
            opacity(json!({ "monolith": 90, "ember": 3 })),
            json!({ "ember": { "opacity": 10 } }),
            "the usual opacity is no choice, and none is fainter than 10"
        );
        assert_eq!(
            opacity(json!({ "ember": "faint", "monolith": 400 })),
            json!({})
        );
    }

    #[test]
    fn a_focus_style_written_for_a_theme_wins_over_the_old_highlight() {
        let bar = json!({ "theme": {
            "palettes": { "focus": "ember" },
            "focus": { "ember": { "opacity": 30, "width": 2 } }
        } });
        let (bar, highlight) = read(bar, json!({ "enabled": true, "width": 6 }));
        assert_eq!(
            of_the_shipped_themes(&bar),
            json!({ "ember": { "opacity": 30 }, "monolith": { "width": 6 }, "halo": { "width": 6 }, "capsule": { "width": 6 }, "overdrive": { "width": 6 }, "orchid": { "width": 6 }, "folio": { "width": 6 }, "transit": { "width": 6 }, "tide": { "width": 6 } })
        );
        assert_eq!(highlight, json!({ "enabled": true }));
    }

    #[test]
    fn retired_presets_keep_their_side_and_the_widgets_arranged_for_them() {
        let mine = json!([widget("ai", true), widget("cpu", false)]);
        let others = json!([widget("clock", false)]);
        let (bar, _) = read(
            json!({
                "theme": { "id": "monolith" },
                "displays": {
                    "card": { "preset": "card", "position": "bottom", "shows": { "card": mine } },
                    "rail": { "preset": "rail", "shows": { "rail": mine, "islands": others } },
                    "outer": { "preset": "outer-rail", "position": "right" },
                    "strip": { "preset": "bottom-bar", "shows": { "strip": mine, "ember": others } },
                    "pill": { "preset": "centre-pill", "shows": { "pill": mine } },
                    "follows": { "shows": { "strip": mine } },
                    "full": { "layout": "full", "widgets": mine },
                    "wing": { "layout": "centre-wing", "widgets": mine },
                    "left": { "layout": "rail-left" },
                    "auto": { "layout": "auto", "widgets": mine },
                    "file": { "preset": "studio", "shows": { "studio": others, "monolith": mine } },
                    "gone": { "preset": "deleted", "shows": { "deleted": mine } }
                }
            }),
            Value::Null,
        );
        for (id, position, widgets) in [
            ("card", Some("bottom"), Some(&mine)),
            ("rail", Some("outer"), Some(&mine)),
            ("outer", Some("right"), None),
            ("strip", Some("bottom"), Some(&others)),
            ("pill", None, Some(&mine)),
            ("follows", None, None),
            ("full", Some("top"), Some(&mine)),
            ("wing", Some("top"), Some(&mine)),
            ("left", Some("left"), None),
            ("auto", None, Some(&mine)),
            ("file", Some("bottom"), Some(&others)),
            ("gone", None, None),
        ] {
            let display = &bar["displays"][id];
            assert_eq!(
                display.get("position").and_then(Value::as_str),
                position,
                "{id}"
            );
            assert_eq!(display.get("widgets"), widgets, "{id}");
            for old in ["preset", "shows", "layout", "drawnNotch"] {
                assert!(display.get(old).is_none(), "{id} {old}");
            }
        }
    }

    #[test]
    fn a_list_for_another_theme_stands_in_only_when_the_display_had_none() {
        let (bar, _) = read(
            json!({
                "theme": { "id": "ember" },
                "displays": {
                    "plain": { "preset": "monolith", "shows": { "ember": [widget("clock", true)] } },
                    "nimble": { "preset": "ember", "widgets": [widget("cpu", true)], "shows": { "ember": "loud" } },
                    "unreadable": { "preset": "ember", "shows": { "ember": [{ "id": 3 }, 4] } }
                }
            }),
            Value::Null,
        );
        assert_eq!(
            bar["displays"]["plain"]["widgets"],
            json!([widget("clock", true)])
        );
        assert_eq!(
            bar["displays"]["nimble"]["widgets"],
            json!([widget("cpu", true)])
        );
        assert_eq!(bar["displays"]["unreadable"], json!({}));
    }

    #[test]
    fn rules_settle_the_theme_and_keep_placing_the_displays_that_followed_them() {
        let bar = json!({
            "rules": { "external": "ember:bottom", "notched": "monolith:left" },
            "displays": {
                "own": { "preset": "monolith" },
                "follows": { "shows": { "monolith": [widget("cpu", true)] } }
            }
        });
        assert_eq!(settled(&bar, None, EXTERNAL), "ember");
        assert_eq!(settled(&bar, None, NOTCHED), "monolith");
        assert_eq!(settled(&bar, Some("own"), EXTERNAL), "monolith");
        let mut saved = bar.clone();
        saved["theme"] = json!({ "id": "ember" });
        let (read_back, _) = read(saved, Value::Null);
        assert_eq!(read_back["rules"], bar["rules"]);
        assert_eq!(
            read_back["displays"]["own"]["position"], "top",
            "its own choice kept it off the rule's side"
        );
        assert!(read_back["displays"]["follows"].get("position").is_none());
        let typed: BarSettings = serde_json::from_value(read_back).unwrap();
        let catalogue = files();
        let follows = crate::bar::settings::resolve_display(
            &typed.displays["follows"],
            EXTERNAL.0,
            EXTERNAL.1,
            &typed,
            &catalogue,
        );
        assert_eq!(follows.position, Edge::Bottom);
    }

    #[test]
    fn until_the_displays_are_known_the_theme_is_the_first_one_saved() {
        let first = |bar: Value| read(bar, Value::Null).0["theme"]["id"].clone();
        assert_eq!(
            first(json!({ "displays": {
                "a": { "name": "Plain" }, "b": { "preset": "strip" }, "c": { "preset": "monolith" }
            } })),
            "ember"
        );
        assert_eq!(
            first(json!({ "rules": { "external": "studio" } })),
            "studio"
        );
        assert_eq!(first(json!({ "enabled": true })), Value::Null);
        assert!(!unsettled(&json!({ "enabled": true }), &files()));
        assert!(!unsettled(
            &json!({ "rules": { "external": "deleted" } }),
            &files()
        ));
    }

    #[test]
    fn a_new_user_gets_nothing_and_the_built_in_looks_are_not_saved_again() {
        assert_eq!(up_to_date(None, None, &files()), (None, None));
        for custom in [
            json!({ "mark": "frame" }),
            json!({ "mark": "aura", "width": 4, "opacity": 65 }),
            json!({ "width": 9 }),
            json!(null),
            json!("loud"),
        ] {
            let (_, highlight) = read(
                Value::Null,
                json!({ "custom": custom, "presets": [{ "name": "Wide", "width": 9 }] }),
            );
            assert_eq!(
                highlight,
                json!({ "presets": [{ "name": "Wide", "width": 9 }] }),
                "{custom}"
            );
        }
        let (_, highlight) = read(
            Value::Null,
            json!({ "custom": { "width": 7 }, "presets": [{ "name": "custom LOOK", "width": 9 }] }),
        );
        assert_eq!(highlight["presets"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_hand_edited_file_never_fails() {
        for (bar, highlight) in [
            (json!(3), json!("on")),
            (json!({ "theme": 4, "displays": 5, "rules": 6 }), json!([])),
            (
                json!({ "displays": { "d": 1 }, "theme": { "focus": 2, "palettes": 3 } }),
                json!({ "width": {} }),
            ),
        ] {
            let (bar, highlight) = read(bar, highlight);
            assert!(bar["theme"]["focus"].is_object());
            assert!(highlight.is_object());
        }
    }
}
