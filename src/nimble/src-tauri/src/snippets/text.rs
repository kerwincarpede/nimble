use unicode_segmentation::UnicodeSegmentation;

pub const MARKER: &str = "{cursor}";
pub const TODAY: &str = "{today}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub text: String,
    pub left: usize,
}

fn filled(text: &str, today: &str) -> String {
    text.replace("\r\n", "\n").replace(TODAY, today)
}

pub fn shown(text: &str, today: &str) -> String {
    filled(text, today).replace(MARKER, "")
}

pub fn placed(text: &str, today: &str) -> Placed {
    let text = filled(text, today);
    match text.split_once(MARKER) {
        Some((before, after)) => {
            let whole = format!("{before}{after}");
            let left = whole
                .grapheme_indices(true)
                .filter(|(at, character)| at + character.len() > before.len())
                .count();
            Placed { text: whole, left }
        }
        None => Placed { text, left: 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATE: &str = "2026-12-31";

    fn left(text: &str) -> usize {
        placed(text, DATE).left
    }

    #[test]
    fn the_marker_is_removed_and_the_cursor_goes_back_to_it() {
        assert_eq!(
            placed("Hi {cursor}, thanks", DATE),
            Placed {
                text: "Hi , thanks".into(),
                left: 8
            }
        );
        assert_eq!(
            placed("No marker", DATE),
            Placed {
                text: "No marker".into(),
                left: 0
            }
        );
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
    fn every_today_becomes_the_date_and_the_cursor_still_finds_its_place() {
        assert_eq!(
            placed("{today}: {cursor}by {today}", DATE),
            Placed {
                text: "2026-12-31: by 2026-12-31".into(),
                left: 13
            }
        );
        assert_eq!(placed("{Today} {to day}", DATE).text, "{Today} {to day}");
        assert_eq!(
            shown("On {today}{cursor}\r\nBye", DATE),
            "On 2026-12-31\nBye"
        );
    }
}
