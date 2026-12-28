use std::cmp::Reverse;

use serde::Serialize;

use super::library::{Library, Snippet};
use super::recent::Used;
use super::text::placed;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Group {
    pub title: String,
    pub snippets: Vec<Choice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Selector {
    pub groups: Vec<Group>,
    pub total: usize,
}

fn listed(mut snippets: Vec<&Snippet>, used: &Used) -> Vec<Choice> {
    snippets.sort_by_key(|snippet| Reverse(used.get(&snippet.name).copied().unwrap_or(0)));
    snippets
        .into_iter()
        .map(|snippet| Choice {
            name: snippet.name.clone(),
            text: placed(&snippet.text).text,
        })
        .collect()
}

pub fn list(library: &Library, front: &[String], used: &Used) -> Selector {
    let of = |wanted: &dyn Fn(&&Snippet) -> bool| {
        listed(library.0.iter().filter(wanted).collect(), used)
    };
    let here = Group {
        title: front.first().cloned().unwrap_or_default(),
        snippets: of(&|snippet| snippet.works_in(front)),
    };
    let everywhere = Group {
        title: "Everywhere".into(),
        snippets: of(&|snippet| snippet.apps.is_empty()),
    };
    Selector {
        groups: [here, everywhere]
            .into_iter()
            .filter(|group| !group.snippets.is_empty())
            .collect(),
        total: library.0.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        let snippet = |name: &str, apps: &[&str]| Snippet {
            name: name.into(),
            text: format!("{name}{{cursor}}!"),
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
    fn the_front_app_s_snippets_come_first_and_other_apps_are_hidden() {
        let selector = list(&library(), &["Slack".into()], &Used::new());
        assert_eq!(
            names(&selector),
            [
                ("Slack", vec!["Standup", "Review"]),
                ("Everywhere", vec!["Email", "Address"])
            ]
        );
        assert_eq!(selector.total, 5);
        assert_eq!(selector.groups[0].snippets[0].text, "Standup!");
    }

    #[test]
    fn the_most_recently_used_comes_first_in_each_group() {
        let used = Used::from([
            ("Review".into(), 5),
            ("Address".into(), 9),
            ("Email".into(), 7),
        ]);
        assert_eq!(
            names(&list(&library(), &["Slack".into()], &used)),
            [
                ("Slack", vec!["Review", "Standup"]),
                ("Everywhere", vec!["Address", "Email"])
            ]
        );
    }

    #[test]
    fn an_unknown_front_app_lists_only_the_everywhere_snippets() {
        assert_eq!(
            names(&list(&library(), &[], &Used::new())),
            [("Everywhere", vec!["Email", "Address"])]
        );
    }
}
