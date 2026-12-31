mod cuts;
mod library;
mod paste;
mod recent;
mod selector;
mod text;
mod today;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager};

use crate::runtime::{self, RuntimeState, settings};
pub(crate) use library::Library;
use library::Snippet;
pub(crate) use paste::{Outcome, Start, clock, how_to_paste, paste, waits_for_the_app};
use selector::Selector;
pub(crate) use text::Placed;

pub(crate) const SETTING: &str = "snippets";
const LAST_GOOD: &str =
    "Nimble can't read your configuration, so these are the last good snippets.";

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
#[serde(rename_all = "camelCase")]
pub struct SavedSnippets {
    snippets: Vec<Snippet>,
    recovered_from: Option<String>,
}

fn used_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?
        .join(recent::FILE))
}

fn read(store: &runtime::config::ConfigStore) -> Result<(Library, Option<String>), String> {
    let (settings, recovered_from) = store
        .recover_namespace(settings::SETTINGS)
        .map_err(|error| error.to_string())?;
    let saved = match settings {
        Some(Value::Object(mut fields)) => fields.remove(SETTING),
        _ => None,
    };
    Ok((Library::read(saved)?, recovered_from))
}

fn saved(store: &runtime::config::ConfigStore) -> Result<SavedSnippets, String> {
    let (library, recovered_from) = read(store)?;
    Ok(SavedSnippets {
        snippets: library.0,
        recovered_from,
    })
}

fn change(
    store: &runtime::config::ConfigStore,
    edit: impl FnOnce(&mut Map<String, Value>, &mut BTreeMap<String, Value>) -> Result<(), String>,
) -> Result<String, String> {
    let mut refused = None;
    let revision = store
        .modify_namespaces(|namespaces| {
            let mut fields = match namespaces.remove(settings::SETTINGS) {
                Some(Value::Object(fields)) => fields,
                _ => Map::new(),
            };
            let mut snippets = match fields.get(SETTING) {
                Some(Value::Object(snippets)) => snippets.clone(),
                _ => Map::new(),
            };
            match edit(&mut snippets, namespaces) {
                Ok(()) if snippets.is_empty() => {
                    fields.remove(SETTING);
                }
                Ok(()) => {
                    fields.insert(SETTING.into(), Value::Object(snippets));
                }
                Err(error) => refused = Some(error),
            }
            namespaces.insert(settings::SETTINGS.into(), Value::Object(fields));
        })
        .map_err(|error| error.to_string())?;
    refused.map_or(Ok(revision), Err)
}

fn save(
    store: &runtime::config::ConfigStore,
    previous: Option<&str>,
    snippet: &Snippet,
) -> Result<String, String> {
    change(store, |saved, namespaces| {
        library::put(saved, previous, snippet)?;
        if let Some(previous) = previous {
            cuts::rename(namespaces, previous, &snippet.name);
        }
        Ok(())
    })
}

fn delete(store: &runtime::config::ConfigStore, name: &str) -> Result<String, String> {
    change(store, |saved, _| {
        saved.remove(name);
        Ok(())
    })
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
                let revision = save(&store, previous.as_deref(), &snippet)?;
                if let Some(previous) = previous.filter(|previous| *previous != snippet.name) {
                    recent::rename(&used_file(&app)?, &previous, Some(&snippet.name));
                }
                Some(revision)
            }
            SnippetRequest::Delete { name } => {
                let revision = delete(&store, &name)?;
                recent::rename(&used_file(&app)?, &name, None);
                Some(revision)
            }
        };
        if let Some(revision) = revision {
            runtime::announce_change(&app, &revision);
        }
        saved(&store)
    })
    .await?
}

pub fn choices(
    store: &runtime::config::ConfigStore,
    front: &[String],
    used: &Path,
) -> Result<Selector, String> {
    let (library, recovered_from) = read(store)?;
    Ok(Selector {
        problem: recovered_from.map(|_| LAST_GOOD.into()),
        ..selector::list(&library, front, &recent::read(used), &today::today())
    })
}

pub fn prepared(
    store: &runtime::config::ConfigStore,
    name: &str,
) -> Result<Option<Placed>, String> {
    let (library, _) = read(store)?;
    Ok(library
        .find(name)
        .map(|snippet| text::placed(&snippet.text, &today::today())))
}

pub(crate) fn select(app: &AppHandle) -> Result<Selector, String> {
    choices(
        &app.state::<RuntimeState>().store(),
        &crate::bar::front_app_names(),
        &used_file(app)?,
    )
}

pub(crate) fn find(app: &AppHandle, name: &str) -> Result<Option<Placed>, String> {
    prepared(&app.state::<RuntimeState>().store(), name)
}

pub(crate) fn note_use(app: &AppHandle, name: String) {
    let Ok(file) = used_file(app) else {
        return;
    };
    std::thread::spawn(move || recent::note(&file, &name));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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

    fn library(store: &runtime::config::ConfigStore) -> Library {
        read(store).unwrap().0
    }

    #[test]
    fn a_mistake_in_the_file_keeps_the_last_good_snippets_and_says_so() {
        const GOOD: &str = "version = 2\n[snippets]\nEmail = \"me@example.com\"\n";
        let (folder, store) = store(GOOD);
        let used = folder.path().join(recent::FILE);
        let good = saved(&store).unwrap();
        assert_eq!(good.recovered_from, None);
        assert_eq!(choices(&store, &[], &used).unwrap().problem, None);

        std::fs::write(store.file("settings"), format!("{GOOD}\"Sign off\" = 3\n")).unwrap();
        let recovered = saved(&store).unwrap();
        assert_eq!(recovered.snippets, good.snippets);
        assert_eq!(
            recovered.recovered_from,
            store.load().unwrap().recovered_from
        );
        assert!(recovered.recovered_from.unwrap().contains("Sign off"));
        let selector = choices(&store, &[], &used).unwrap();
        assert_eq!(selector.problem.as_deref(), Some(LAST_GOOD));
        assert_eq!(selector.total, 1);
        assert_eq!(
            prepared(&store, "Email").unwrap().unwrap().text,
            "me@example.com"
        );
    }

    #[test]
    fn a_mistake_with_no_last_good_copy_is_an_error_and_not_an_empty_list() {
        let (folder, store) = store("version = 2\n[snippets]\nEmail = 3\n");
        for error in [
            saved(&store).unwrap_err(),
            choices(&store, &[], &folder.path().join(recent::FILE)).unwrap_err(),
            prepared(&store, "Email").unwrap_err(),
        ] {
            assert!(error.contains("The snippet \"Email\" must be"), "{error}");
        }
    }

    #[test]
    fn a_snippet_given_a_new_name_keeps_its_cuts_and_a_deleted_one_leaves_them() {
        let (_folder, store) = store(
            "version = 2\n\n[snippets]\nEmail = \"me@example.com\"\n\n[leaders.main]\nname = \"Main\"\n\n[leaders.main.keys]\n# mine\ne = { snippet = \"Email\" }\n\"t e\" = { snippet = \"Email\", label = \"Work\" }\ns = { snippets = true }\n",
        );
        save(
            &store,
            Some("Email"),
            &snippet("Address", "me@example.com", &[]),
        )
        .unwrap();
        let text = std::fs::read_to_string(store.file("settings")).unwrap();
        for kept in [
            "[snippets]\nAddress = \"me@example.com\"",
            "# mine\ne = { snippet = \"Address\" }",
            "\"t e\" = { snippet = \"Address\", label = \"Work\" }",
            "s = { snippets = true }",
        ] {
            assert!(text.contains(kept), "{text}");
        }
        delete(&store, "Address").unwrap();
        let text = std::fs::read_to_string(store.file("settings")).unwrap();
        assert!(text.contains("e = { snippet = \"Address\" }"), "{text}");
        assert_eq!(prepared(&store, "Address"), Ok(None));
    }

    #[test]
    fn a_workspace_shortcut_can_paste_a_snippet_and_follows_its_new_name() {
        let (_folder, store) = store("version = 2\n\n[snippets]\nEmail = \"me@example.com\"\n");
        let tiling = |name: &str| {
            json!({ "shortcuts": { "workspaceLayer": { "items": [
                { "type": "snippet", "key": "e", "label": name, "snippet": name },
                { "type": "submenu", "key": "t", "label": "Text", "items": [
                    { "type": "snippet", "key": "w", "label": "Work", "snippet": name }
                ] }
            ] } } })
        };
        let before = store.current_revision().unwrap();
        store
            .save_tiling_with_leader_revision(tiling("Email"), &before)
            .unwrap();
        save(
            &store,
            Some("Email"),
            &snippet("Address", "me@example.com", &[]),
        )
        .unwrap();
        assert_eq!(
            store.read_namespace("tiling").unwrap(),
            Some(tiling("Address"))
        );
        assert_eq!(store.load().unwrap().recovered_from, None);
        let layer = crate::tiling::TilingConfig::from_namespace(Some(&tiling("Address")))
            .unwrap()
            .shortcuts
            .workspace_layer;
        assert!(matches!(
            &layer.items[0],
            crate::leader::model::MenuItem::Snippet { snippet, .. } if snippet == "Address"
        ));
    }

    #[test]
    fn snippets_are_saved_in_settings_with_the_rest_of_the_file_kept() {
        let (_folder, store) = store(
            "version = 2\n\n[settings]\ntextScale = 110\n\n[snippets]\n# mine\n\"Email\" = \"me@example.com\"\n",
        );
        let file = store.file("settings");
        let review = snippet("PR review", "Thanks!\n{cursor}\nBye", &["Slack"]);
        save(&store, None, &review).unwrap();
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
        assert_eq!(library(&store).find("PR review"), Some(&review));

        let taken = save(&store, None, &snippet("Email", "x", &[]));
        assert!(taken.unwrap_err().contains("already have"));
        assert_eq!(library(&store).0.len(), 2);

        delete(&store, "Email").unwrap();
        delete(&store, "PR review").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("Email") && text.contains("textScale"),
            "{text}"
        );
        assert_eq!(library(&store), Library::default());
    }

    #[test]
    fn snippets_need_no_settings_section_and_can_be_in_a_file_of_their_own() {
        let (_folder, store) = store("version = 2\ninclude = [\"snippets.toml\"]\n");
        let own = store.file("settings").with_file_name("snippets.toml");
        std::fs::write(&own, "[snippets]\nEmail = \"me@example.com\"\n").unwrap();
        assert_eq!(library(&store).0.len(), 1);
        save(&store, None, &snippet("Reply", "Hi", &[])).unwrap();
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
        assert!(schema.contains("{cursor} marks where") && schema.contains("{today} becomes"));
    }
}
