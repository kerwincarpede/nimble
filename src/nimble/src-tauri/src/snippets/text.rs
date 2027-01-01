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
    pub over_lines: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Word(&'static str),
    Cursor,
    Clipboard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared(Vec<Piece>);

fn plain_word(from: &str) -> Option<&'static str> {
    let word = from.strip_prefix("{!")?;
    [MARKER, CLIPBOARD, TODAY, TODAY_LONG, TIME]
        .into_iter()
        .find(|name| word.starts_with(&name[1..]))
}

fn is_code(before: &str, after: &str) -> bool {
    before.ends_with('$') || before.ends_with('{') && after.starts_with('}')
}

pub fn prepared(text: &str, now: Option<Moment>) -> Prepared {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let whole = text.replace("\r\n", "\n");
    let mut rest = whole.as_str();
    while let Some(at) = rest.find('{') {
        plain.push_str(&rest[..at]);
        let from = &rest[at..];
        let before = &whole[..whole.len() - from.len()];
        let filled = |name: &str| {
            from.strip_prefix(name)
                .filter(|after| !is_code(before, after))
        };
        let moment = now.and_then(|now| {
            [
                (TODAY, Moment::date as fn(Moment) -> String),
                (TODAY_LONG, Moment::long_date),
                (TIME, Moment::time),
            ]
            .into_iter()
            .find_map(|(name, form)| Some((form(now), filled(name)?)))
        });
        let marked = from
            .strip_prefix(MARKER)
            .map(|after| (Piece::Cursor, after))
            .or_else(|| Some((Piece::Clipboard, filled(CLIPBOARD)?)))
            .or_else(|| {
                let word = plain_word(from)?;
                Some((Piece::Word(word), &from[word.len() + 1..]))
            });
        rest = if let Some((moment, after)) = moment {
            plain.push_str(&moment);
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
                Piece::Word(word) => text.push_str(word),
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
        let over_lines = cursor.is_some_and(|cursor| text[cursor..].contains('\n'));
        Placed {
            text,
            left,
            over_lines,
        }
    }
}

pub fn shown(text: &str, now: Option<Moment>) -> String {
    prepared(text, now)
        .0
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(plain) => plain,
            Piece::Word(word) => word.replacen('{', "{!", 1),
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
        let Placed { text, left, .. } = prepared(text, NOW).placed(clipboard);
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
    fn a_line_break_counts_only_after_the_cursor() {
        let over_lines = |text: &str| prepared(text, None).placed("x\ny").over_lines;
        assert!(over_lines("a{cursor}\nb"));
        assert!(over_lines("{cursor}{clipboard}"));
        assert!(!over_lines("a\nb{cursor}c"));
        assert!(!over_lines("a\nb"));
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
    }

    #[test]
    fn a_placeholder_written_with_an_exclamation_mark_pastes_its_own_name() {
        for (written, pasted) in [
            ("{!time}", ("{time}", 0)),
            ("{!today} {!today:long}", ("{today} {today:long}", 0)),
            ("{!cursor} {cursor}.", ("{cursor} .", 1)),
            ("{!clipboard}{!clipboard}", ("{clipboard}{clipboard}", 0)),
            (
                "{!other} {!Time} {!!time} {! time}",
                ("{!other} {!Time} {!!time} {! time}", 0),
            ),
            ("${!time} {{!time}}", ("${time} {{time}}", 0)),
        ] {
            assert_eq!(placed(written, "x"), (pasted.0.into(), pasted.1));
        }
        assert!(!prepared("{!clipboard}", NOW).uses_clipboard());
    }

    #[test]
    fn a_placeholder_that_is_part_of_code_stays_as_typed() {
        for code in [
            "${time}",
            "{{time}}",
            "${{time}}",
            "${today} {{today:long}} ${clipboard} {{clipboard}}",
        ] {
            assert_eq!(placed(code, "x"), (code.into(), 0));
            assert!(!prepared(code, NOW).uses_clipboard());
        }
        for (written, pasted) in [
            ("{{cursor}}", ("{}", 1)),
            ("${cursor}!", ("$!", 1)),
            ("{{time}", ("{14:05", 0)),
            ("{time}}", ("14:05}", 0)),
            ("R{time}", ("R14:05", 0)),
            ("$ {time}", ("$ 14:05", 0)),
            ("{{clipboard}", ("{x", 0)),
        ] {
            assert_eq!(placed(written, "x"), (pasted.0.into(), pasted.1));
        }
    }

    #[test]
    fn what_is_shown_keeps_plain_words_as_they_were_written() {
        for written in [
            "{!cursor}",
            "{!clipboard}",
            "{!today}",
            "{!today:long}",
            "{!time}",
            "{!other}",
            "${time} {{today}} ${clipboard}",
        ] {
            assert_eq!(shown(written, NOW), written);
        }
        assert_eq!(shown("{!time}{cursor} {time}", NOW), "{!time} 14:05");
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
