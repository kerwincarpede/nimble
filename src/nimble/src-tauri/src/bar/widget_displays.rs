use std::collections::BTreeMap;

use serde::Serialize;

use super::settings::{BarSettings, DisplaySettings, WidgetSetting};
use crate::runtime::known_displays::display_label;

#[derive(Clone, Copy, Debug)]
pub(super) struct Connected<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub main: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OnlyOn {
    pub value: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Home {
    only_on: OnlyOn,
    shows_on: Option<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Homes {
    homes: BTreeMap<String, Home>,
}

impl Homes {
    pub fn of(saved: &BarSettings, displays: &[Connected<'_>]) -> Self {
        let main = displays
            .iter()
            .find(|display| display.main)
            .or_else(|| displays.first())
            .map(|display| display.id.to_owned());
        let homes = saved
            .widget_displays
            .iter()
            .flatten()
            .filter(|(_, value)| !value.trim().is_empty())
            .map(|(widget, value)| {
                let own = own_display(value, displays, saved);
                let name = own
                    .and_then(|id| displays.iter().find(|display| display.id == id))
                    .map(|display| display.name.to_owned())
                    .or_else(|| saved_name(saved, value))
                    .unwrap_or_else(|| value.clone());
                let home = Home {
                    only_on: OnlyOn {
                        value: value.clone(),
                        name,
                        id: own.map(str::to_owned),
                    },
                    shows_on: own.map(str::to_owned).or_else(|| main.clone()),
                };
                (widget.clone(), home)
            })
            .collect();
        Self { homes }
    }

    pub fn is_empty(&self) -> bool {
        self.homes.is_empty()
    }

    pub fn only_on(&self, widget: &str) -> Option<&OnlyOn> {
        self.homes.get(widget).map(|home| &home.only_on)
    }

    pub fn shows_on(&self, widget: &str, display: &str) -> Option<bool> {
        self.homes
            .get(widget)
            .map(|home| home.shows_on.as_deref() == Some(display))
    }

    pub fn apply(&self, mut widgets: Vec<WidgetSetting>, display: &str) -> Vec<WidgetSetting> {
        for (id, home) in &self.homes {
            let here = home.shows_on.as_deref() == Some(display);
            match widgets.iter_mut().find(|widget| &widget.id == id) {
                Some(widget) => widget.enabled = here,
                None => widgets.push(WidgetSetting {
                    id: id.clone(),
                    enabled: here,
                    zone: None,
                }),
            }
        }
        widgets
    }
}

fn saved_name(saved: &BarSettings, key: &str) -> Option<String> {
    saved
        .displays
        .get(key)
        .and_then(|choice| choice.name.clone())
}

fn own_display<'a>(
    value: &str,
    displays: &[Connected<'a>],
    saved: &BarSettings,
) -> Option<&'a str> {
    if let Some(display) = displays.iter().find(|display| display.id == value) {
        return Some(display.id);
    }
    let label = display_label(&saved_name(saved, value).unwrap_or_else(|| value.to_owned()));
    if label.is_empty() {
        return None;
    }
    let mut named = displays
        .iter()
        .filter(|display| display_label(display.name) == label);
    let first = named.next()?;
    named.next().is_none().then_some(first.id)
}

pub(super) fn value_for(id: &str, connected: &[(String, String, bool)]) -> String {
    let Some((_, name, _)) = connected.iter().find(|(screen, _, _)| screen == id) else {
        return id.to_owned();
    };
    let label = display_label(name);
    let unique = !label.is_empty()
        && connected
            .iter()
            .filter(|(_, other, _)| display_label(other) == label)
            .count()
            == 1;
    if unique { name.clone() } else { id.to_owned() }
}

pub(super) fn from_lists(displays: &BTreeMap<String, DisplaySettings>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    if displays.len() < 2 {
        return found;
    }
    let shown_on = |choice: &DisplaySettings, id: &str| {
        choice
            .widgets
            .iter()
            .find(|widget| widget.id == id)
            .map(|widget| widget.enabled)
    };
    let names: Vec<String> = displays
        .values()
        .filter_map(|choice| choice.name.as_deref().map(display_label))
        .collect();
    for (key, choice) in displays {
        for widget in choice.widgets.iter().filter(|widget| widget.enabled) {
            let only_here = displays
                .iter()
                .filter(|(other, _)| *other != key)
                .all(|(_, other)| shown_on(other, &widget.id) == Some(false));
            if !only_here {
                continue;
            }
            let label = choice.name.as_deref().map(display_label);
            let value = match (&choice.name, label) {
                (Some(name), Some(label))
                    if !label.is_empty()
                        && names.iter().filter(|seen| **seen == label).count() == 1 =>
                {
                    name.clone()
                }
                _ => key.clone(),
            };
            found.insert(widget.id.clone(), value);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> BarSettings {
        toml::from_str(text).unwrap()
    }

    const TWO: &str = r#"
[displays.laptop]
name = "Built-in Retina Display"
widgets = [{ id = "cpu", enabled = false }, { id = "clock", enabled = true }, { id = "teams", enabled = false }, { id = "memory", enabled = true }]

[displays.tv]
name = "HISENSE"
widgets = [{ id = "cpu", enabled = true }, { id = "clock", enabled = true }, { id = "teams", enabled = false }]
"#;

    #[test]
    fn a_widget_shown_on_one_display_and_hidden_on_the_others_belongs_to_that_display() {
        let found = from_lists(&settings(TWO).displays);
        assert_eq!(
            found,
            BTreeMap::from([("cpu".to_owned(), "HISENSE".to_owned())]),
            "memory isn't listed on the HISENSE, so it may show there"
        );
    }

    #[test]
    fn one_display_or_two_with_the_same_name_keep_nothing_by_name() {
        let mut one = settings(TWO);
        one.displays.remove("tv");
        assert!(from_lists(&one.displays).is_empty());

        let mut twins = settings(TWO);
        twins.displays.get_mut("laptop").unwrap().name = Some("hisense".into());
        assert_eq!(from_lists(&twins.displays)["cpu"], "tv");
    }

    #[test]
    fn a_display_is_saved_by_name_unless_another_connected_display_shares_it() {
        let connected = [
            ("a".to_owned(), "DELL".to_owned(), false),
            ("b".to_owned(), "DELL".to_owned(), false),
            ("c".to_owned(), "HISENSE".to_owned(), false),
        ];
        assert_eq!(value_for("a", &connected), "a");
        assert_eq!(value_for("c", &connected), "HISENSE");
        assert_eq!(value_for("gone", &connected), "gone");
    }

    #[test]
    fn a_widget_whose_display_is_unplugged_reports_where_it_belongs() {
        let mut saved = settings(TWO);
        saved.widget_displays = Some(BTreeMap::from([
            ("cpu".to_owned(), "tv".to_owned()),
            ("clock".to_owned(), " ".to_owned()),
        ]));
        let laptop = Connected {
            id: "laptop",
            name: "Built-in Retina Display",
            main: true,
        };
        let homes = Homes::of(&saved, &[laptop]);
        assert_eq!(
            homes.only_on("cpu"),
            Some(&OnlyOn {
                value: "tv".into(),
                name: "HISENSE".into(),
                id: None,
            })
        );
        assert_eq!(homes.shows_on("cpu", "laptop"), Some(true));
        assert_eq!(
            homes.only_on("clock"),
            None,
            "a blank display means every display"
        );
        let applied = homes.apply(Vec::new(), "laptop");
        assert_eq!(
            applied,
            [WidgetSetting {
                id: "cpu".into(),
                enabled: true,
                zone: None,
            }]
        );
        assert!(Homes::of(&saved, &[]).shows_on("cpu", "laptop") == Some(false));
    }
}
