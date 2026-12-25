use std::collections::BTreeMap;

use gtk::gdk;
use serde::Serialize;

use crate::{
    x11_keys::{PLACES, unshifted_symbol},
    x11_shortcuts::keysym,
};

const PLACES_OF_OTHER_KEYBOARDS: [(u8, &str); 2] = [(97, "IntlRo"), (132, "IntlYen")];
const DEAD_KEYS: std::ops::RangeInclusive<u32> = 0xfe50..=0xfe9f;
const DIGITS: std::ops::RangeInclusive<u32> = 0x30..=0x39;
const LETTERS: std::ops::RangeInclusive<u32> = 0x61..=0x7a;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TypedKey {
    pub types: Vec<String>,
    pub name: Option<&'static str>,
}

pub(crate) type Layout = BTreeMap<u8, Vec<u32>>;

fn places() -> impl Iterator<Item = (u8, &'static str)> {
    PLACES.into_iter().chain(PLACES_OF_OTHER_KEYBOARDS)
}

pub(crate) fn current() -> Option<BTreeMap<&'static str, Vec<TypedKey>>> {
    let keymap = gdk::Keymap::for_display(&gdk::Display::default()?)?;
    let mut layouts: BTreeMap<i32, Layout> = BTreeMap::new();
    for (keycode, _) in places() {
        for (key, _) in keymap.entries_for_keycode(keycode.into()) {
            layouts
                .entry(key.group())
                .or_default()
                .entry(keycode)
                .or_default()
                .push(keymap.lookup_key(&key).map_or(0, |symbol| *symbol));
        }
    }
    Some(read(&layouts.into_values().collect::<Vec<_>>()))
}

pub(crate) fn read(layouts: &[Layout]) -> BTreeMap<&'static str, Vec<TypedKey>> {
    let mut keys: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for layout in layouts {
        let types_latin = LETTERS.into_iter().all(|letter| {
            layout
                .values()
                .any(|symbols| symbols.first() == Some(&letter))
        });
        for (keycode, place) in places() {
            let Some(symbols) = layout.get(&keycode) else {
                continue;
            };
            let on_a_us_keyboard = || (!types_latin && symbol(place).is_some()).then_some(place);
            keys.entry(place).or_default().push(TypedKey {
                types: symbols.iter().filter_map(|symbol| typed(*symbol)).collect(),
                name: name(symbols).or_else(on_a_us_keyboard),
            });
        }
    }
    keys
}

fn symbol(name: &str) -> Option<u32> {
    keysym(name.parse().ok()?).map(unshifted_symbol)
}

fn name(symbols: &[u32]) -> Option<&'static str> {
    let named = |wanted: u32| {
        PLACES
            .into_iter()
            .map(|(_, name)| name)
            .find(|name| symbol(name) == Some(wanted))
    };
    let shifted_digit = || symbols.get(1).copied().filter(|key| DIGITS.contains(key));
    named(*symbols.first()?).or_else(|| named(shifted_digit()?))
}

fn typed(symbol: u32) -> Option<String> {
    if DEAD_KEYS.contains(&symbol) {
        return Some("Dead".into());
    }
    gdk::keys::Key::from(symbol).to_unicode().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUSSIAN_EF: u32 = 0x6c6;
    const RUSSIAN_HA: u32 = 0x6c8;

    #[test]
    fn a_keyboard_without_latin_letters_keeps_the_places_of_a_us_keyboard() {
        let russian = Layout::from([
            (38, vec![RUSSIAN_EF, 0x6e6]),
            (34, vec![RUSSIAN_HA, 0x6e8]),
            (61, vec![0x2e, 0x2c]),
            (94, vec![0x2f, 0x7c]),
        ]);
        let keys = read(&[russian]);
        assert_eq!(keys["KeyA"][0].types, ["ф", "Ф"]);
        assert_eq!(keys["KeyA"][0].name, Some("KeyA"));
        assert_eq!(keys["BracketLeft"][0].name, Some("BracketLeft"));
        assert_eq!(keys["Slash"][0].name, Some("Period"));
        assert_eq!(keys["IntlBackslash"][0].name, Some("Slash"));
        assert!(!keys.contains_key("KeyB"));
    }

    #[test]
    fn a_key_only_other_keyboards_have_is_named_by_what_it_types() {
        let keys = read(&[Layout::from([
            (97, vec![0x2f, 0x3f]),
            (132, vec![0xa5, 0x7c]),
        ])]);
        assert_eq!(keys["IntlRo"][0].name, Some("Slash"));
        assert_eq!(keys["IntlYen"][0].name, None);
    }
}
