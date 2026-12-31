use std::cmp::Reverse;

use serde::Serialize;

use super::library::{Library, Snippet};
use super::moment::Moment;
use super::recent::Used;
use super::text::shown;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub name: String,
    pub text: String,
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Group {
    pub title: String,
    pub snippets: Vec<Choice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Selector {
    pub groups: Vec<Group>,
    pub elsewhere: Vec<Choice>,
    pub total: usize,
    pub problem: Option<String>,
}

fn listed(mut snippets: Vec<&Snippet>, used: &Used, now: Option<Moment>) -> Vec<Choice> {
    snippets.sort_by_key(|snippet| Reverse(used.get(&snippet.name).copied().unwrap_or(0)));
    snippets
        .into_iter()
        .map(|snippet| Choice {
            name: snippet.name.clone(),
            text: shown(&snippet.text, now),
            apps: snippet.apps.clone(),
        })
        .collect()
}

pub fn list(library: &Library, front: &[String], used: &Used, now: Option<Moment>) -> Selector {
    let (everywhere, others): (Vec<_>, Vec<_>) = library
        .0
        .iter()
        .partition(|snippet| snippet.apps.is_empty());
    let (here, elsewhere): (Vec<_>, Vec<_>) = others
        .into_iter()
        .partition(|snippet| snippet.works_in(front));
    let here = Group {
        title: front.first().cloned().unwrap_or_default(),
        snippets: listed(here, used, now),
    };
    let everywhere = Group {
        title: "Everywhere".into(),
        snippets: listed(everywhere, used, now),
    };
    Selector {
        groups: [here, everywhere]
            .into_iter()
            .filter(|group| !group.snippets.is_empty())
            .collect(),
        elsewhere: listed(elsewhere, used, now),
        total: library.0.len(),
        problem: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        let snippet = |name: &str, apps: &[&str]| Snippet {
            name: name.into(),
            text: format!("{name}{{cursor}} {{today}}!"),
            apps: apps.iter().map(|app| (*app).into()).collect(),
        };
        Library(vec![
            snippet("Email", &[]),
            snippet("Address", &[]),
            snippet("Standup", &["slack"]),
            snippet("Review", &["Slack", "Teams"]),
            snippet("Commit", &["Terminal"]),
        ])
    }

    fn list(front: &[&str], used: &Used) -> Selector {
        let front: Vec<String> = front.iter().map(|name| (*name).into()).collect();
        let now = Moment {
            year: 2026,
            month: 12,
            day: 31,
            hour: 14,
            minute: 5,
        };
        super::list(&library(), &front, used, Some(now))
    }

    fn elsewhere(selector: &Selector) -> Vec<&str> {
        selector
            .elsewhere
            .iter()
            .map(|snippet| snippet.name.as_str())
            .collect()
    }

    fn names(selector: &Selector) -> Vec<(&str, Vec<&str>)> {
        selector
            .groups
            .iter()
            .map(|group| {
                (
                    group.title.as_str(),
                    group
                        .snippets
                        .iter()
                        .map(|snippet| snippet.name.as_str())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_front_app_s_snippets_come_first_and_other_apps_are_kept_apart() {
        let selector = list(&["Slack"], &Used::new());
        assert_eq!(
            names(&selector),
            [
                ("Slack", vec!["Standup", "Review"]),
                ("Everywhere", vec!["Email", "Address"])
            ]
        );
        assert_eq!(selector.total, 5);
        assert_eq!(elsewhere(&selector), ["Commit"]);
        assert_eq!(
            selector.groups[0].snippets[1],
            Choice {
                name: "Review".into(),
                text: "Review 2026-12-31!".into(),
                apps: vec!["Slack".into(), "Teams".into()]
            }
        );
    }

    #[test]
    fn the_most_recently_used_comes_first_in_each_group() {
        let used = Used::from([
            ("Review".into(), 5),
            ("Address".into(), 9),
            ("Email".into(), 7),
        ]);
        assert_eq!(
            names(&list(&["Slack"], &used)),
            [
                ("Slack", vec!["Review", "Standup"]),
                ("Everywhere", vec!["Address", "Email"])
            ]
        );
    }

    #[test]
    fn an_unknown_front_app_still_offers_every_app_s_snippets_most_recent_first() {
        let selector = list(
            &[],
            &Used::from([("Commit".into(), 5), ("Review".into(), 3)]),
        );
        assert_eq!(names(&selector), [("Everywhere", vec!["Email", "Address"])]);
        assert_eq!(elsewhere(&selector), ["Commit", "Review", "Standup"]);
    }
}
