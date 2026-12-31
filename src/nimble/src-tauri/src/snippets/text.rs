use unicode_segmentation::UnicodeSegmentation;

use super::moment::Moment;
use super::paste::MOST_LEFT;

pub const MARKER: &str = "{cursor}";
pub const CLIPBOARD: &str = "{clipboard}";
pub const TODAY: &str = "{today}";
pub const TODAY_LONG: &str = "{today:long}";
pub const TIME: &str = "{time}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub text: String,
    pub left: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Cursor,
    Clipboard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared(Vec<Piece>);

pub fn prepared(text: &str, now: Option<Moment>) -> Prepared {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let whole = text.replace("\r\n", "\n");
    let mut rest = whole.as_str();
    while let Some(at) = rest.find('{') {
        let (before, from) = rest.split_at(at);
        plain.push_str(before);
        let filled = now.and_then(|now| {
            [
                (TODAY, Moment::date as fn(Moment) -> String),
                (TODAY_LONG, Moment::long_date),
                (TIME, Moment::time),
            ]
            .into_iter()
            .find_map(|(name, form)| Some((form(now), from.strip_prefix(name)?)))
        });
        let marked = [(MARKER, Piece::Cursor), (CLIPBOARD, Piece::Clipboard)]
            .into_iter()
            .find_map(|(name, piece)| Some((piece, from.strip_prefix(name)?)));
        rest = if let Some((filled, after)) = filled {
            plain.push_str(&filled);
            after
        } else if let Some((piece, after)) = marked {
            pieces.push(Piece::Text(std::mem::take(&mut plain)));
            pieces.push(piece);
            after
        } else {
            plain.push('{');
            &from[1..]
        };
    }
    plain.push_str(rest);
    pieces.push(Piece::Text(plain));
    Prepared(pieces)
}

impl Prepared {
    pub fn uses_clipboard(&self) -> bool {
        self.0.contains(&Piece::Clipboard)
    }

    pub fn placed(&self, clipboard: &str) -> Placed {
        let clipboard = clipboard.replace("\r\n", "\n");
        let mut text = String::new();
        let mut cursor = None;
        for piece in &self.0 {
            match piece {
                Piece::Text(plain) => text.push_str(plain),
                Piece::Clipboard => text.push_str(&clipboard),
                Piece::Cursor => cursor = cursor.or(Some(text.len())),
            }
        }
        let left = cursor.map_or(0, |cursor| {
            text.grapheme_indices(true)
                .rev()
                .take_while(|(at, character)| at + character.len() > cursor)
                .take(MOST_LEFT + 1)
                .count()
        });
        Placed { text, left }
    }
}

pub fn shown(text: &str, now: Option<Moment>) -> String {
    prepared(text, now)
        .0
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(plain) => plain,
            Piece::Clipboard => CLIPBOARD.to_owned(),
            Piece::Cursor => String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Option<Moment> = Some(Moment {
        year: 2026,
        month: 12,
        day: 31,
        hour: 14,
        minute: 5,
    });

    fn placed(text: &str, clipboard: &str) -> (String, usize) {
        let Placed { text, left } = prepared(text, NOW).placed(clipboard);
        (text, left)
    }

    fn left(text: &str) -> usize {
        placed(text, "").1
    }

    #[test]
    fn the_marker_is_removed_and_the_cursor_goes_back_to_it() {
        assert_eq!(placed("Hi {cursor}, thanks", ""), ("Hi , thanks".into(), 8));
        assert_eq!(placed("No marker", ""), ("No marker".into(), 0));
        assert_eq!(left("At the end{cursor}"), 0);
    }

    #[test]
    fn a_visible_character_and_a_line_break_each_count_once() {
        assert_eq!(left("{cursor}a\nb"), 3);
        assert_eq!(left("{cursor}a\r\nb"), 3);
        assert_eq!(left("{cursor}👩‍👩‍👧"), 1);
        assert_eq!(left("{cursor}🇿🇦!"), 2);
        assert_eq!(left("{cursor}e\u{301}é"), 2);
    }

    #[test]
    fn dates_and_times_are_filled_in_and_the_cursor_still_finds_its_place() {
        assert_eq!(
            placed("{today}: {cursor}by {today}", ""),
            ("2026-12-31: by 2026-12-31".into(), 13)
        );
        assert_eq!(
            placed("{today:long} at {time}", ""),
            ("31 December 2026 at 14:05".into(), 0)
        );
        for other in [
            "{Today} {to day}",
            "{today:short}",
            "{{}} { {time",
            "a{\r{é}",
        ] {
            assert_eq!(placed(other, "").0, other);
        }
        assert_eq!(placed("{{time}}", "").0, "{14:05}");
    }

    #[test]
    fn the_clipboard_goes_in_as_it_is() {
        assert_eq!(
            placed("Re {clipboard}: {cursor}{clipboard}!", "{cursor} {today}"),
            ("Re {cursor} {today}: {cursor} {today}!".into(), 17)
        );
        assert_eq!(placed("{clipboard}{cursor}", "a\r\nb"), ("a\nb".into(), 0));
        assert_eq!(placed("<{clipboard}>", ""), ("<>".into(), 0));
        assert!(prepared("{clipboard}", NOW).uses_clipboard());
        assert!(!prepared("{clip board} {today}", NOW).uses_clipboard());
    }

    #[test]
    fn a_long_clipboard_is_counted_only_as_far_as_the_cursor_can_go() {
        let long = "x".repeat(MOST_LEFT * 3);
        assert_eq!(placed("{cursor}{clipboard}", &long).1, MOST_LEFT + 1);
    }

    #[test]
    fn what_is_shown_has_its_dates_and_keeps_the_clipboard_s_name() {
        assert_eq!(
            shown("On {today}{cursor}\r\nRe {clipboard}, {time}", NOW),
            "On 2026-12-31\nRe {clipboard}, 14:05"
        );
        assert_eq!(shown("{today}", None), "{today}");
    }
}
