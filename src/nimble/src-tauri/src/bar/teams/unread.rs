use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Unread {
    any: bool,
    count: Option<u32>,
}

impl Unread {
    #[cfg(any(not(target_os = "windows"), test))]
    pub const NONE: Self = Self {
        any: false,
        count: None,
    };

    pub fn items(count: u32) -> Self {
        Self {
            any: count > 0,
            count: (count > 0).then_some(count),
        }
    }

    #[cfg(any(target_os = "macos", test))]
    pub fn on_dock(label: Option<&str>) -> Self {
        let Some(label) = label.map(str::trim).filter(|label| !label.is_empty()) else {
            return Self::NONE;
        };
        first_number(label).map_or(
            Self {
                any: true,
                count: None,
            },
            Self::items,
        )
    }

    #[cfg(any(target_os = "windows", test))]
    pub fn on_taskbar(status: &str) -> Option<Self> {
        let mut words = status.split_whitespace();
        let count = words.next()?;
        let count = count.strip_suffix('+').unwrap_or(count).parse().ok()?;
        let words: Vec<_> = words.map(str::to_lowercase).collect();
        let is_badge = words.is_empty()
            || words
                .iter()
                .any(|word| word == "unread" || word.starts_with("notification"));
        is_badge.then(|| Self::items(count))
    }

    #[cfg(target_os = "linux")]
    pub fn count(self) -> u32 {
        self.count.unwrap_or_default()
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn in_title(title: &str) -> Self {
        title
            .trim_start()
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(')'))
            .and_then(|(count, _)| count.strip_suffix('+').unwrap_or(count).parse().ok())
            .map_or(Self::NONE, Self::items)
    }
}

#[cfg(any(target_os = "macos", test))]
fn first_number(text: &str) -> Option<u32> {
    text.split(|character: char| !character.is_ascii_digit())
        .find(|digits| !digits.is_empty())?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: Unread = Unread {
        any: true,
        count: None,
    };

    #[test]
    fn a_dock_badge_gives_a_count_or_only_says_something_is_unread() {
        assert_eq!(Unread::on_dock(Some("3")), Unread::items(3));
        assert_eq!(Unread::on_dock(Some("99+")), Unread::items(99));
        assert_eq!(Unread::on_dock(Some("•")), DOT);
        assert_eq!(Unread::on_dock(Some(" ")), Unread::NONE);
        assert_eq!(Unread::on_dock(None), Unread::NONE);
    }

    #[test]
    fn only_a_taskbar_badge_count_says_how_many_items_are_unread() {
        assert_eq!(
            Unread::on_taskbar("4 unread notifications"),
            Some(Unread::items(4))
        );
        assert_eq!(Unread::on_taskbar("0"), Some(Unread::NONE));
        assert_eq!(Unread::on_taskbar("99+"), Some(Unread::items(99)));
        assert_eq!(Unread::on_taskbar("1 notification"), Some(Unread::items(1)));
        for other in [
            "Available",
            "Microsoft Teams - 2 running windows",
            "2 running windows",
            "Meeting at 9:30",
            "9:30 unread",
            "Version 25",
            "+",
            "",
        ] {
            assert_eq!(Unread::on_taskbar(other), None, "{other}");
        }
    }

    #[test]
    fn a_window_title_starts_with_its_unread_count() {
        let count = Unread::in_title;
        assert_eq!(count("(2) Chat | Microsoft Teams"), Unread::items(2));
        assert_eq!(count("(9+) Activity | Microsoft Teams"), Unread::items(9));
        assert_eq!(count("Chat | Microsoft Teams"), Unread::NONE);
        assert_eq!(count("(Sales) Chat | Microsoft Teams"), Unread::NONE);
        assert_eq!(count("Plan (3) | Microsoft Teams"), Unread::NONE);
    }
}
