mod library;
mod paste;
mod recent;
mod selector;
mod text;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager};

use crate::runtime::{self, RuntimeState, settings};
pub(crate) use library::Library;
use library::Snippet;
pub(crate) use paste::{Outcome, how_to_paste};
pub(crate) use selector::Selector;

pub(crate) const SETTING: &str = "snippets";

pub(crate) fn check(name: &str, entry: &toml::Value) -> Result<(), String> {
    let entry = serde_json::to_value(entry).map_err(|error| error.to_string())?;
    Snippet::read(name.to_owned(), entry).map(|_| ())
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SnippetRequest {
    Load,
    Save {
        previous: Option<String>,
        snippet: Snippet,
    },
    Delete {
        name: String,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavedSnippets {
    snippets: Vec<Snippet>,
}

fn used_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?
        .join(recent::FILE))
}

fn read(store: &runtime::config::ConfigStore) -> Result<Library, String> {
    Library::read(settings::resolve(store, SETTING))
}

fn change(
    store: &runtime::config::ConfigStore,
    edit: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>,
) -> Result<String, String> {
    let mut refused = None;
    let revision = store
        .modify_namespace(settings::SETTINGS, |current| {
            let mut fields = match current.take() {
                Some(Value::Object(fields)) => fields,
                _ => Map::new(),
            };
            let mut snippets = match fields.get(SETTING) {
                Some(Value::Object(snippets)) => snippets.clone(),
                _ => Map::new(),
            };
            match edit(&mut snippets) {
                Ok(()) if snippets.is_empty() => {
                    fields.remove(SETTING);
                }
                Ok(()) => {
                    fields.insert(SETTING.into(), Value::Object(snippets));
                }
                Err(error) => refused = Some(error),
            }
            *current = Some(Value::Object(fields));
        })
        .map_err(|error| error.to_string())?;
    refused.map_or(Ok(revision), Err)
}

#[tauri::command]
pub async fn snippets_request(
    app: AppHandle,
    request: SnippetRequest,
) -> Result<SavedSnippets, String> {
    runtime::blocking(move || {
        let state = app.state::<RuntimeState>();
        let store = state.store();
        let revision = match request {
            SnippetRequest::Load => None,
            SnippetRequest::Save { previous, snippet } => {
                let snippet = snippet.tidy();
                let revision = change(&store, |saved| {
                    library::put(saved, previous.as_deref(), &snippet)
                })?;
                if let Some(previous) = previous.filter(|previous| *previous != snippet.name) {
                    recent::rename(&used_file(&app)?, &previous, Some(&snippet.name));
                }
                Some(revision)
            }
            SnippetRequest::Delete { name } => {
                let revision = change(&store, |saved| {
                    saved.remove(&name);
                    Ok(())
                })?;
                recent::rename(&used_file(&app)?, &name, None);
                Some(revision)
            }
        };
        if let Some(revision) = revision {
            runtime::announce_change(&app, &revision);
        }
        Ok(SavedSnippets {
            snippets: read(&store)?.0,
        })
    })
    .await?
}

pub(crate) fn select(app: &AppHandle) -> Result<Selector, String> {
    let library = read(&app.state::<RuntimeState>().store())?;
    Ok(selector::list(
        &library,
        &crate::bar::front_app_names(),
        &recent::read(&used_file(app)?),
    ))
}

pub(crate) fn paste_named(app: &AppHandle, name: &str, held: bool) -> Result<Outcome, String> {
    let library = read(&app.state::<RuntimeState>().store())?;
    let snippet = library
        .find(name)
        .ok_or("That snippet was removed. Open the menu again.")?;
    let outcome = paste::paste(app, text::placed(&snippet.text), held)?;
    recent::note(&used_file(app)?, name);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(name: &str, text: &str, apps: &[&str]) -> Snippet {
        Snippet {
            name: name.into(),
            text: text.into(),
            apps: apps.iter().map(|app| (*app).into()).collect(),
        }
    }

    fn store(text: &str) -> (tempfile::TempDir, runtime::config::ConfigStore) {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        let store =
            runtime::config::ConfigStore::new(&config).with_local(folder.path().join("local"));
        std::fs::write(store.file("settings"), text).unwrap();
        (folder, store)
    }

    #[test]
    fn snippets_are_saved_in_settings_with_the_rest_of_the_file_kept() {
        let (_folder, store) = store(
            "version = 2\n\n[settings]\ntextScale = 110\n\n[snippets]\n# mine\n\"Email\" = \"me@example.com\"\n",
        );
        let file = store.file("settings");
        let review = snippet("PR review", "Thanks!\n{cursor}\nBye", &["Slack"]);
        change(&store, |saved| library::put(saved, None, &review)).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("# mine\n\"Email\" = \"me@example.com\""),
            "{text}"
        );
        assert!(text.contains("[snippets.\"PR review\"]"), "{text}");
        assert!(
            text.contains("\"\"\"\nThanks!\n{cursor}\nBye\"\"\""),
            "{text}"
        );
        assert!(text.contains("textScale = 110"), "{text}");
        assert_eq!(read(&store).unwrap().find("PR review"), Some(&review));

        let taken = change(&store, |saved| {
            library::put(saved, None, &snippet("Email", "x", &[]))
        });
        assert!(taken.unwrap_err().contains("already have"));
        assert_eq!(read(&store).unwrap().0.len(), 2);

        change(&store, |saved| {
            saved.clear();
            Ok(())
        })
        .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("Email") && text.contains("textScale"),
            "{text}"
        );
        assert_eq!(read(&store), Ok(Library::default()));
    }

    #[test]
    fn snippets_need_no_settings_section_and_can_be_in_a_file_of_their_own() {
        let (_folder, store) = store("version = 2\ninclude = [\"snippets.toml\"]\n");
        let own = store.file("settings").with_file_name("snippets.toml");
        std::fs::write(&own, "[snippets]\nEmail = \"me@example.com\"\n").unwrap();
        assert_eq!(read(&store).unwrap().0.len(), 1);
        change(&store, |saved| {
            library::put(saved, None, &snippet("Reply", "Hi", &[]))
        })
        .unwrap();
        let text = std::fs::read_to_string(&own).unwrap();
        assert!(text.contains("Reply = \"Hi\""), "{text}");
    }

    #[test]
    fn a_mistake_in_a_snippet_is_reported_on_its_line_with_its_name() {
        for (text, wanted) in [
            (
                "version = 2\n[snippets]\nEmail = \"me@example.com\"\n\"Sign off\" = 3\n",
                "line 4, column 14: The snippet \"Sign off\" must be",
            ),
            (
                "version = 2\n[settings.snippets]\nEmail = \"me@example.com\"\n",
                "Put your snippets under [snippets]",
            ),
        ] {
            let (_folder, store) = store(text);
            let error = store.load().unwrap_err().to_string();
            assert!(error.contains(wanted), "{error}");
        }
    }

    #[test]
    fn the_schema_describes_a_snippet() {
        let schema = runtime::schemas::schema("configuration");
        assert!(schema["properties"]["snippets"].is_object());
        let schema = schema.to_string();
        assert!(schema.contains("{cursor} marks where"));
    }
}
