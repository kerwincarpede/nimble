use unicode_segmentation::UnicodeSegmentation;

pub const MARKER: &str = "{cursor}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub text: String,
    pub left: usize,
}

pub fn placed(text: &str) -> Placed {
    let text = text.replace("\r\n", "\n");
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

    fn left(text: &str) -> usize {
        placed(text).left
    }

    #[test]
    fn the_marker_is_removed_and_the_cursor_goes_back_to_it() {
        assert_eq!(
            placed("Hi {cursor}, thanks"),
            Placed {
                text: "Hi , thanks".into(),
                left: 8
            }
        );
        assert_eq!(
            placed("No marker"),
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
}
