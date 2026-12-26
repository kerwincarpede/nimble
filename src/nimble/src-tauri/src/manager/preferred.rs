use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::desk_config::Named;
use crate::tiling::{Screen, rules::named_display};

const MAIN: &str = "main";

#[derive(Clone, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(from = "OneOrMany", into = "OneOrMany")]
pub struct PreferredDisplays(Vec<String>);

impl From<OneOrMany> for PreferredDisplays {
    fn from(saved: OneOrMany) -> Self {
        match saved {
            OneOrMany::One(display) => [display].into_iter().collect(),
            OneOrMany::Many(displays) => displays.into_iter().collect(),
        }
    }
}

impl From<PreferredDisplays> for OneOrMany {
    fn from(preferred: PreferredDisplays) -> Self {
        let mut displays = preferred.0;
        if displays.len() > 1 {
            Self::Many(displays)
        } else {
            Self::One(displays.pop().unwrap_or_default())
        }
    }
}

impl From<&str> for PreferredDisplays {
    fn from(display: &str) -> Self {
        [display.to_owned()].into_iter().collect()
    }
}

impl FromIterator<String> for PreferredDisplays {
    fn from_iter<T: IntoIterator<Item = String>>(displays: T) -> Self {
        let mut kept: Vec<String> = Vec::new();
        for display in displays {
            let display = display.trim();
            if !display.is_empty() && !kept.iter().any(|known| known == display) {
                kept.push(display.to_owned());
            }
        }
        Self(kept)
    }
}

pub(super) fn preference(screen: &Screen, screens: &[Screen]) -> String {
    if screen.built_in && screens.iter().filter(|s| s.built_in).count() == 1 {
        return "built-in".into();
    }
    if named_display(&screen.name, screens, |s| &s.name).is_some_and(|s| s.id == screen.id) {
        return screen.name.trim().to_owned();
    }
    screen.id.clone()
}

pub(super) fn main_screen(screens: &[Screen]) -> Option<&Screen> {
    screens
        .iter()
        .find(|s| s.primary)
        .or_else(|| screens.first())
}

fn connected<'a>(wanted: &str, screens: &'a [Screen]) -> Option<&'a Screen> {
    screens
        .iter()
        .find(|s| s.id == wanted)
        .or_else(|| main_screen(screens).filter(|_| wanted == MAIN))
        .or_else(|| {
            let mut built_in = screens
                .iter()
                .filter(|s| wanted == "built-in" && s.built_in);
            let first = built_in.next()?;
            built_in.next().is_none().then_some(first)
        })
        .or_else(|| {
            screens.iter().find(|s| {
                s.former_name
                    .as_deref()
                    .is_some_and(|former| former.eq_ignore_ascii_case(wanted))
            })
        })
        .or_else(|| named_display(wanted, screens, |s| &s.name))
}

impl PreferredDisplays {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    pub(super) fn saved_for(overrides: Option<&Value>, workspace: &Named) -> Self {
        overrides
            .and_then(|all| all.get(&workspace.id).or_else(|| all.get(&workspace.name)))
            .and_then(|saved| Self::deserialize(saved).ok())
            .unwrap_or_default()
    }

    pub(super) fn screen<'a>(&self, screens: &'a [Screen]) -> Option<&'a Screen> {
        self.0.iter().find_map(|wanted| connected(wanted, screens))
    }

    pub(super) fn waiting(&self, screens: &[Screen]) -> bool {
        !screens.is_empty()
            && !self.0.is_empty()
            && !self.0.iter().any(|wanted| wanted == MAIN)
            && self.screen(screens).is_none()
    }

    pub(super) fn preferring(&self, target: &Screen, screens: &[Screen]) -> Self {
        let is_target = |wanted: &String| {
            wanted != MAIN && connected(wanted, screens).is_some_and(|s| s.id == target.id)
        };
        let is_here = |wanted: &String| connected(wanted, screens).is_some();
        let saved = self.0.iter().position(is_target);
        let entry = saved.map_or_else(
            || preference(target, screens),
            |index| self.0[index].clone(),
        );
        if target.built_in {
            let (ahead, after) = self.0.split_at(saved.unwrap_or(self.0.len()));
            let (here, elsewhere): (Vec<String>, Vec<String>) =
                ahead.iter().cloned().partition(is_here);
            return elsewhere
                .into_iter()
                .chain([entry])
                .chain(here)
                .chain(after.iter().filter(|wanted| !is_target(wanted)).cloned())
                .collect();
        }
        let mut displays: Vec<String> = self
            .0
            .iter()
            .filter(|wanted| !is_target(wanted))
            .cloned()
            .collect();
        let first_here = displays.iter().position(is_here).unwrap_or(displays.len());
        displays.insert(first_here, entry);
        Self(displays)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn desk(names: &[&str]) -> Vec<Screen> {
        let displays: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                json!({
                    "id": format!("id-{name}"), "name": name, "primary": index == 0,
                    "builtIn": *name == "Laptop",
                    "workArea": {"x": index * 1000, "y": 0, "width": 1000, "height": 800},
                })
            })
            .collect();
        crate::tiling::screens(&json!(displays))
    }

    fn list(displays: &[&str]) -> PreferredDisplays {
        displays
            .iter()
            .map(|display| (*display).to_owned())
            .collect()
    }

    fn goes_to(displays: &PreferredDisplays, screens: &[Screen]) -> Option<String> {
        displays.screen(screens).map(|screen| screen.name.clone())
    }

    fn moved(displays: &PreferredDisplays, to: &str, screens: &[Screen]) -> PreferredDisplays {
        let target = screens.iter().find(|screen| screen.name == to).unwrap();
        displays.preferring(target, screens)
    }

    #[test]
    fn a_workspace_uses_the_first_preferred_display_that_is_connected() {
        let preferred = list(&["Samsung", "Right"]);
        assert_eq!(
            goes_to(&preferred, &desk(&["Laptop", "Samsung"])).as_deref(),
            Some("Samsung")
        );
        assert_eq!(
            goes_to(&preferred, &desk(&["Left", "Right"])).as_deref(),
            Some("Right")
        );
        assert_eq!(goes_to(&preferred, &desk(&["Laptop"])), None);
    }

    #[test]
    fn a_move_at_one_desk_keeps_the_choice_at_the_others() {
        let home = desk(&["Laptop", "Samsung"]);
        let office = desk(&["Left", "Right", "Laptop"]);
        let names = ["Laptop", "Samsung", "Left", "Right"];
        let starts = [
            list(&["Samsung"]),
            list(&["built-in", "Samsung"]),
            list(&["Samsung", "built-in"]),
            list(&["Samsung", "Left", "Right"]),
            list(&["Left", "built-in", "Samsung"]),
            list(&["built-in", "Samsung", "Right"]),
            list(&["Left", "Samsung", "built-in", "Right"]),
        ];
        for start in &starts {
            for (here, there) in [(&home, &office), (&office, &home)] {
                for name in names {
                    if !here.iter().any(|screen| screen.name == name) {
                        continue;
                    }
                    let next = moved(start, name, here);
                    assert_eq!(goes_to(&next, here).as_deref(), Some(name), "{start:?}");
                    if let Some(before) = goes_to(start, there) {
                        assert_eq!(
                            goes_to(&next, there),
                            Some(before),
                            "{start:?} to {name} gave {next:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_adds_the_display_once_and_keeps_the_ones_not_connected() {
        let office = desk(&["Left", "Right"]);
        let right = moved(&list(&["Samsung"]), "Right", &office);
        assert_eq!(right, list(&["Samsung", "Right"]));
        let left = moved(&right, "Left", &office);
        assert_eq!(left, list(&["Samsung", "Left", "Right"]));
        assert_eq!(moved(&left, "Left", &office), left);
        assert_eq!(
            moved(&left, "Right", &office),
            list(&["Samsung", "Right", "Left"])
        );
    }

    #[test]
    fn the_main_display_is_a_preference_that_follows_whichever_is_main() {
        let home = desk(&["Laptop", "Samsung"]);
        let office = desk(&["Left", "Right", "Laptop"]);
        let preferred = list(&["Samsung", "main"]);
        assert_eq!(goes_to(&preferred, &home).as_deref(), Some("Samsung"));
        assert_eq!(goes_to(&preferred, &office).as_deref(), Some("Left"));
        assert_eq!(goes_to(&preferred, &[]), None);

        let right = moved(&preferred, "Right", &office);
        assert_eq!(right, list(&["Samsung", "Right", "main"]));
        assert_eq!(
            moved(&right, "Left", &office),
            list(&["Samsung", "Left", "Right", "main"])
        );
        assert_eq!(
            moved(&list(&["main"]), "Laptop", &home),
            list(&["built-in", "main"])
        );
    }

    #[test]
    fn one_display_is_saved_as_text_and_several_as_a_list() {
        let read = |value: Value| serde_json::from_value::<PreferredDisplays>(value).unwrap();
        assert_eq!(read(json!("DELL")), list(&["DELL"]));
        assert_eq!(
            read(json!([" DELL ", "", "DELL", "LG"])),
            list(&["DELL", "LG"])
        );
        assert_eq!(read(json!("")), PreferredDisplays::default());
        assert_eq!(json!(list(&["DELL"])), json!("DELL"));
        assert_eq!(json!(list(&["DELL", "LG"])), json!(["DELL", "LG"]));
    }

    #[test]
    fn a_workspace_put_on_one_of_two_twins_again_stays_there_from_then_on() {
        use crate::runtime::config::ConfigStore;
        use crate::runtime::known_displays::Noted;
        use crate::runtime::settings;

        for chosen in ["one", "two"] {
            for later in [["one", "two"], ["two", "one"]] {
                let dir = tempfile::tempdir().unwrap();
                let store = ConfigStore::new(dir.path()).upgraded();
                let connected = |ids: &[&str]| {
                    let list: Vec<Value> = ["laptop"]
                        .iter()
                        .chain(ids)
                        .enumerate()
                        .map(|(index, id)| {
                            json!({
                                "id": id, "primary": index == 0,
                                "name": if index == 0 { "Laptop" } else { "DELL" },
                                "workArea": {"x": index * 1000, "y": 0, "width": 1000, "height": 800},
                            })
                        })
                        .collect();
                    json!(list)
                };
                let both = connected(&["one", "two"]);
                Noted::default().note(&store, &both).unwrap();
                let save = |displays: &PreferredDisplays| {
                    settings::save(
                        &store,
                        super::super::DESK_DISPLAYS,
                        json!({"Code": displays}),
                    )
                    .unwrap();
                };
                let goes = |displays: &Value| {
                    let saved = settings::resolve(&store, super::super::DESK_DISPLAYS).unwrap();
                    let saved: PreferredDisplays =
                        serde_json::from_value(saved["Code"].clone()).unwrap();
                    let screens = crate::tiling::screens(displays);
                    saved.screen(&screens).map(|screen| screen.id.clone())
                };
                save(&"DELL".into());
                let mut noted = Noted::default();
                noted.note(&store, &both).unwrap();
                assert_eq!(goes(&both), None);
                let screens = crate::tiling::screens(&both);
                let target = screens.iter().find(|screen| screen.id == chosen).unwrap();
                save(&PreferredDisplays::from("DELL").preferring(target, &screens));
                for left in later {
                    noted.note(&store, &connected(&[left])).unwrap();
                    noted.note(&store, &both).unwrap();
                    assert_eq!(
                        goes(&both).as_deref(),
                        Some(chosen),
                        "{left} left connected"
                    );
                    let mut restarted = Noted::default();
                    restarted.note(&store, &connected(&[left])).unwrap();
                    restarted.note(&store, &both).unwrap();
                    assert_eq!(goes(&both).as_deref(), Some(chosen), "started with {left}");
                }
            }
        }
    }
}
