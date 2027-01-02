use crate::x11_shortcuts::keysym;

pub(crate) const PLACES: [(u8, &str); 48] = [
    (10, "Digit1"),
    (11, "Digit2"),
    (12, "Digit3"),
    (13, "Digit4"),
    (14, "Digit5"),
    (15, "Digit6"),
    (16, "Digit7"),
    (17, "Digit8"),
    (18, "Digit9"),
    (19, "Digit0"),
    (20, "Minus"),
    (21, "Equal"),
    (24, "KeyQ"),
    (25, "KeyW"),
    (26, "KeyE"),
    (27, "KeyR"),
    (28, "KeyT"),
    (29, "KeyY"),
    (30, "KeyU"),
    (31, "KeyI"),
    (32, "KeyO"),
    (33, "KeyP"),
    (34, "BracketLeft"),
    (35, "BracketRight"),
    (38, "KeyA"),
    (39, "KeyS"),
    (40, "KeyD"),
    (41, "KeyF"),
    (42, "KeyG"),
    (43, "KeyH"),
    (44, "KeyJ"),
    (45, "KeyK"),
    (46, "KeyL"),
    (47, "Semicolon"),
    (48, "Quote"),
    (49, "Backquote"),
    (51, "Backslash"),
    (52, "KeyZ"),
    (53, "KeyX"),
    (54, "KeyC"),
    (55, "KeyV"),
    (56, "KeyB"),
    (57, "KeyN"),
    (58, "KeyM"),
    (59, "Comma"),
    (60, "Period"),
    (61, "Slash"),
    (94, "IntlBackslash"),
];

pub(crate) fn unshifted_symbol(symbol: u32) -> u32 {
    match symbol {
        0x41..=0x5a => symbol + 0x20,
        _ => symbol,
    }
}

pub(crate) fn accent(symbol: u32) -> Option<char> {
    Some(match symbol {
        0xfe50 => '`',
        0xfe51 => '´',
        0xfe52 => '^',
        0xfe53 => '~',
        0xfe54 => '¯',
        0xfe55 => '˘',
        0xfe56 => '˙',
        0xfe57 => '¨',
        0xfe58 => '°',
        0xfe59 => '˝',
        0xfe5a => 'ˇ',
        0xfe5b => '¸',
        0xfe5c => '˛',
        _ => return None,
    })
}

pub(crate) fn accent_key(symbol: u32, on_another_key: impl Fn(u32) -> bool) -> Option<char> {
    const ACUTE: u32 = 0xfe51;
    const DIAERESIS: u32 = 0xfe57;
    let quote = match symbol {
        ACUTE => '\'',
        DIAERESIS => '"',
        _ => return accent(symbol),
    };
    if on_another_key(u32::from(quote)) {
        accent(symbol)
    } else {
        Some(quote)
    }
}

pub(crate) struct Mapping<'a> {
    pub first_keycode: u8,
    pub keysyms: &'a [u32],
    pub columns: usize,
}

impl Mapping<'_> {
    pub fn keys(&self) -> impl Iterator<Item = (u8, &[u32])> {
        (self.first_keycode..=u8::MAX).zip(self.keysyms.chunks(self.columns.max(1)))
    }

    pub fn keycode(&self, symbol: u32) -> Option<u8> {
        (0..self.columns).find_map(|level| {
            self.keys()
                .find(|(_, symbols)| symbols.get(level) == Some(&symbol))
                .map(|(keycode, _)| keycode)
        })
    }

    pub fn recorded_names(&self) -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
        let grabbed: Vec<_> = PLACES
            .iter()
            .filter_map(|&(_, name)| {
                let symbol = keysym(name.parse().ok()?)?;
                Some((name, symbol, self.keycode(symbol)?))
            })
            .collect();
        let unshifted: Vec<_> = self.keys().map(|(_, symbols)| symbols[0]).collect();
        PLACES.into_iter().map(move |(keycode, place)| {
            let own = keycode
                .checked_sub(self.first_keycode)
                .and_then(|index| unshifted.get(usize::from(index)));
            let named = || {
                grabbed
                    .iter()
                    .filter(|(.., grabbed)| *grabbed == keycode)
                    .copied()
            };
            let name = named()
                .find(|(_, symbol, _)| own == Some(&unshifted_symbol(*symbol)))
                .or_else(|| named().find(|(name, ..)| *name == place))
                .or_else(|| named().next())
                .map(|(name, ..)| name);
            (place, name)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accent_key_is_the_quote_it_is_marked_with_where_no_other_key_has_one() {
        for (symbol, international, german) in [
            (0xfe51, '\'', '´'),
            (0xfe57, '"', '¨'),
            (0xfe52, '^', '^'),
            (0xfe50, '`', '`'),
        ] {
            assert_eq!(accent_key(symbol, |_| false), Some(international));
            assert_eq!(accent_key(symbol, |_| true), Some(german));
        }
        assert_eq!(accent_key(0x61, |_| false), None);
    }

    fn mapping(keysyms: &[u32], columns: usize) -> Mapping<'_> {
        Mapping {
            first_keycode: 29,
            keysyms,
            columns,
        }
    }

    #[test]
    fn a_letter_is_found_on_the_first_layout_before_the_second() {
        let mut keysyms = vec![0; 24 * 4];
        keysyms[..4].copy_from_slice(&[0x79, 0x59, 0x7a, 0x5a]);
        keysyms[23 * 4..].copy_from_slice(&[0x7a, 0x5a, 0x79, 0x59]);
        let keys = mapping(&keysyms, 4);
        assert_eq!(keys.keycode(0x5a), Some(52));
        assert_eq!(keys.keycode(0x59), Some(29));
        let recorded: Vec<_> = keys
            .recorded_names()
            .filter(|(_, name)| name.is_some())
            .collect();
        assert_eq!(recorded, [("KeyY", Some("KeyY")), ("KeyZ", Some("KeyZ"))]);
    }

    #[test]
    fn a_character_is_found_unshifted_before_shifted() {
        let keys = [0x37, 0x2f, 0x2f, 0x3f];
        assert_eq!(mapping(&keys, 2).keycode(0x2f), Some(30));
    }

    #[test]
    fn a_keyboard_without_keys_has_no_names() {
        assert_eq!(mapping(&[], 0).keycode(0x61), None);
        assert!(
            mapping(&[], 0)
                .recorded_names()
                .all(|(_, name)| name.is_none())
        );
    }
}
