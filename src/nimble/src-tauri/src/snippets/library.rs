use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use super::text::{CLIPBOARD, MARKER, TIME, TODAY, TODAY_LONG};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(schemars::JsonSchema)]
#[serde(untagged)]
#[allow(dead_code)]
enum Entry {
    Text(#[schemars(length(min = 1))] String),
    Detailed(Detailed),
}

#[derive(schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct Detailed {
    #[schemars(length(min = 1))]
    text: String,
    apps: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Library(pub Vec<Snippet>);

impl schemars::JsonSchema for Library {
    fn schema_name() -> Cow<'static, str> {
        "Snippets".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = generator.subschema_for::<BTreeMap<String, Entry>>();
        schema.insert(
            "description".into(),
            json!(format!(
                "Text to paste, by name. Each is the text itself, or a table with text and the apps it is for. {MARKER} marks where the cursor ends up, {TODAY} and {TODAY_LONG} become today's date, {TIME} the time, and {CLIPBOARD} the text you last copied. {{!today}} pastes {TODAY} as plain words."
            )),
        );
        schema
    }
}

impl<'de> Deserialize<'de> for Library {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Library;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("snippets by name")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Library, A::Error> {
                let mut snippets = Vec::new();
                while let Some((name, value)) = map.next_entry::<String, Value>()? {
                    snippets.push(Snippet::read(name, value).map_err(A::Error::custom)?);
                }
                Ok(Library(snippets))
            }
        }
        deserializer.deserialize_map(Entries)
    }
}

impl Library {
    pub fn read(saved: Option<Value>) -> Result<Self, String> {
        saved.map_or_else(
            || Ok(Self::default()),
            |value| serde_json::from_value(value).map_err(|error| error.to_string()),
        )
    }

    pub fn find(&self, name: &str) -> Option<&Snippet> {
        self.0.iter().find(|snippet| snippet.name == name)
    }
}

impl Snippet {
    pub(super) fn read(name: String, value: Value) -> Result<Self, String> {
        let refuse = |reason: &str| Err(format!("The snippet \"{name}\" {reason}"));
        let (text, apps) = match value {
            Value::String(text) => (text, Vec::new()),
            Value::Object(mut fields) => {
                let text = match fields.remove("text") {
                    Some(Value::String(text)) => text,
                    Some(_) => return refuse("needs its text in quotes."),
                    None => return refuse("has no text."),
                };
                let apps = match fields.remove("apps") {
                    None => Vec::new(),
                    Some(apps) => match serde_json::from_value::<Vec<String>>(apps) {
                        Ok(apps) => apps,
                        Err(_) => {
                            return refuse("needs apps as a list of names, such as [\"Slack\"].");
                        }
                    },
                };
                if let Some(field) = fields.keys().next() {
                    return refuse(&format!("has an unknown field, {field}."));
                }
                (text, apps)
            }
            _ => return refuse("must be text, or a table with text."),
        };
        let snippet = Self { name, text, apps };
        snippet.check()?;
        Ok(snippet)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Give the snippet a name.".into());
        }
        let refuse = |reason: &str| Err(format!("The snippet \"{}\" {reason}", self.name));
        if self.text.replace(MARKER, "").is_empty() {
            return refuse("has no text.");
        }
        if self.text.contains('\0') {
            return refuse("has a character that can't be pasted.");
        }
        if self.text.matches(MARKER).count() > 1 {
            return refuse(&format!("has more than one {MARKER}."));
        }
        if self.apps.iter().any(|app| app.trim().is_empty()) {
            return refuse("has an app without a name.");
        }
        Ok(())
    }

    pub fn tidy(mut self) -> Self {
        self.name = self.name.trim().to_owned();
        self.text = self.text.replace("\r\n", "\n");
        let mut apps: Vec<String> = Vec::new();
        for app in &self.apps {
            let app = app.trim();
            if !app.is_empty() && !apps.iter().any(|known| same_name(known, app)) {
                apps.push(app.to_owned());
            }
        }
        self.apps = apps;
        self
    }

    fn saved(&self) -> Value {
        if self.apps.is_empty() {
            json!(self.text)
        } else {
            json!({ "text": self.text, "apps": self.apps })
        }
    }

    pub fn works_in(&self, names: &[String]) -> bool {
        self.apps
            .iter()
            .any(|app| names.iter().any(|name| same_name(app, name)))
    }
}

fn is_invisible(character: char) -> bool {
    matches!(character, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn same_name(one: &str, other: &str) -> bool {
    let plain = |name: &str| name.replace(is_invisible, "").trim().to_lowercase();
    plain(one) == plain(other)
}

pub fn put(
    saved: &mut Map<String, Value>,
    previous: Option<&str>,
    snippet: &Snippet,
) -> Result<(), String> {
    snippet.check()?;
    if previous != Some(snippet.name.as_str()) && saved.contains_key(&snippet.name) {
        return Err(format!(
            "You already have a snippet called \"{}\".",
            snippet.name
        ));
    }
    if let Some(previous) = previous
        && saved.remove(previous).is_none()
    {
        return Err(format!("The snippet \"{previous}\" was removed."));
    }
    saved.insert(snippet.name.clone(), snippet.saved());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(text: &str) -> Result<Library, String> {
        let table: toml::Table = toml::from_str(text).unwrap();
        Library::read(Some(serde_json::to_value(&table["snippets"]).unwrap()))
    }

    fn snippet(name: &str, text: &str, apps: &[&str]) -> Snippet {
        Snippet {
            name: name.into(),
            text: text.into(),
            apps: apps.iter().map(|app| (*app).into()).collect(),
        }
    }

    #[test]
    fn a_snippet_is_plain_text_or_a_table_with_its_apps() {
        let read = library(
            r#"
[snippets]
"Email address" = "me@example.com"

[snippets."PR review"]
text = """
Thanks!
{cursor}"""
apps = ["Slack", "Google Chrome"]
"#,
        )
        .unwrap();
        assert_eq!(
            read.find("Email address"),
            Some(&snippet("Email address", "me@example.com", &[]))
        );
        assert_eq!(
            read.find("PR review"),
            Some(&snippet(
                "PR review",
                "Thanks!\n{cursor}",
                &["Slack", "Google Chrome"]
            ))
        );
        assert_eq!(Library::read(None), Ok(Library::default()));
    }

    #[test]
    fn a_mistake_names_its_snippet() {
        for (entry, reason) in [
            ("3", "must be text"),
            ("{ apps = [\"Slack\"] }", "has no text"),
            ("{ text = 3 }", "text in quotes"),
            ("{ text = \"a\", apps = \"Slack\" }", "list of names"),
            ("{ text = \"a\", app = [] }", "unknown field, app"),
            ("\"\"", "has no text"),
            ("\"{cursor}\"", "has no text"),
            ("\"{!cursor} {cursor}{cursor}\"", "more than one {cursor}"),
            ("\"{cursor} and {cursor}\"", "more than one {cursor}"),
            ("{ text = \"a\", apps = [\" \"] }", "without a name"),
        ] {
            let error =
                library(&format!("[snippets]\nfine = \"a\"\n\"Sign off\" = {entry}")).unwrap_err();
            assert!(
                error.contains("\"Sign off\"") && error.contains(reason),
                "{error}"
            );
        }
    }

    #[test]
    fn app_names_match_whatever_their_case() {
        let slack = snippet("a", "a", &["slack "]);
        assert!(slack.works_in(&["com.tinyspeck.slackmacgap".into(), "Slack".into()]));
        assert!(!slack.works_in(&["Slackware".into()]));
        assert!(snippet("a", "a", &["WhatsApp"]).works_in(&["\u{200e}WhatsApp".into()]));
        assert!(!snippet("a", "a", &[]).works_in(&["Slack".into()]));
    }

    #[test]
    fn saving_changes_one_snippet_and_refuses_a_name_in_use() {
        let mut saved = Map::new();
        put(&mut saved, None, &snippet("One", "1", &[])).unwrap();
        put(&mut saved, None, &snippet("Two", "2", &["Slack"])).unwrap();
        put(&mut saved, Some("One"), &snippet("First", "1st", &[])).unwrap();
        assert_eq!(
            Value::Object(saved.clone()),
            json!({ "First": "1st", "Two": { "text": "2", "apps": ["Slack"] } })
        );
        let taken = put(&mut saved, Some("First"), &snippet("Two", "x", &[])).unwrap_err();
        assert!(taken.contains("already have"), "{taken}");
        assert!(put(&mut saved, None, &snippet("Two", "x", &[])).is_err());
        assert!(put(&mut saved, Some("Gone"), &snippet("New", "x", &[])).is_err());
        assert_eq!(saved.len(), 2);
    }

    #[test]
    fn a_saved_snippet_is_tidied() {
        assert_eq!(
            snippet(" Sign off ", "a\r\nb", &[" Slack", "slack", ""]).tidy(),
            snippet("Sign off", "a\nb", &["Slack"])
        );
    }
}
