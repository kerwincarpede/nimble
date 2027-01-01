mod cuts;
mod library;
mod moment;
mod paste;
mod recent;
mod selector;
mod text;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, Runtime};

use crate::runtime::{self, RuntimeState, settings};
pub(crate) use library::Library;
use library::Snippet;
pub(crate) use paste::{
    Outcome, Start, Waiting, clock, front, how_to_paste, menu_seen_with_keys, paste,
    waits_for_the_app,
};
use selector::Selector;
pub use text::Prepared;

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
    Restore {
        undo: Undo,
    },
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Undo {
    name: String,
    snippet: Value,
    cuts: Vec<cuts::Removed>,
    used: Option<u64>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Changed {
    Renamed {
        from: String,
        to: String,
    },
    Removed {
        name: String,
    },
    Restored {
        name: String,
        cuts: Vec<cuts::Removed>,
    },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSnippets {
    snippets: Vec<Snippet>,
    recent: Vec<String>,
    undo: Option<Undo>,
    recovered_from: Option<String>,
}

fn used_file<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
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

fn saved(store: &runtime::config::ConfigStore, used: &Path) -> Result<SavedSnippets, String> {
    let (library, recovered_from) = read(store)?;
    Ok(SavedSnippets {
        recent: recent::newest_first(&recent::read(used), |name| library.find(name).is_some()),
        undo: None,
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

fn delete(
    store: &runtime::config::ConfigStore,
    used: &Path,
    name: &str,
) -> Result<(String, Option<Undo>), String> {
    let mut undo = None;
    let revision = change(store, |saved, namespaces| {
        undo = saved.remove(name).map(|snippet| Undo {
            name: name.to_owned(),
            snippet,
            cuts: cuts::remove(namespaces, name),
            used: None,
        });
        Ok(())
    })?;
    if let Some(undo) = &mut undo {
        undo.used = recent::forget(used, name);
    }
    Ok((revision, undo))
}

fn restore(
    store: &runtime::config::ConfigStore,
    used: &Path,
    undo: Undo,
) -> Result<String, String> {
    let snippet = Snippet::read(undo.name, undo.snippet)?;
    let revision = change(store, |saved, namespaces| {
        library::put(saved, None, &snippet)?;
        cuts::restore(namespaces, undo.cuts);
        Ok(())
    })?;
    if let Some(at) = undo.used {
        recent::remember(used, &snippet.name, at);
    }
    Ok(revision)
}

#[tauri::command]
pub async fn snippets_request(
    app: AppHandle,
    request: SnippetRequest,
) -> Result<SavedSnippets, String> {
    runtime::blocking(move || {
        let store = app.state::<RuntimeState>().store();
        answer(&app, &store, &used_file(&app)?, request)
    })
    .await?
}

fn answer<R: Runtime>(
    app: &AppHandle<R>,
    store: &runtime::config::ConfigStore,
    used: &Path,
    request: SnippetRequest,
) -> Result<SavedSnippets, String> {
    let mut undone = None;
    let mut changed = None;
    let revision = match request {
        SnippetRequest::Load => None,
        SnippetRequest::Save { previous, snippet } => {
            let snippet = snippet.tidy();
            let revision = save(store, previous.as_deref(), &snippet)?;
            if let Some(previous) = previous.filter(|previous| *previous != snippet.name) {
                recent::rename(used, &previous, &snippet.name);
                changed = Some(Changed::Renamed {
                    from: previous,
                    to: snippet.name,
                });
            }
            Some(revision)
        }
        SnippetRequest::Delete { name } => {
            let (revision, undo) = delete(store, used, &name)?;
            undone = undo;
            changed = Some(Changed::Removed { name });
            Some(revision)
        }
        SnippetRequest::Restore { undo } => {
            let restored = Changed::Restored {
                name: undo.name.clone(),
                cuts: undo.cuts.clone(),
            };
            let revision = restore(store, used, undo)?;
            changed = Some(restored);
            Some(revision)
        }
    };
    if let Some(revision) = revision {
        match changed.and_then(|changed| serde_json::to_value(changed).ok()) {
            Some(changed) => runtime::announce_snippet_change(app, &revision, &changed),
            None => runtime::announce_change(app, &revision),
        }
    }
    Ok(SavedSnippets {
        undo: undone,
        ..saved(store, used)?
    })
}

pub fn choices(
    store: &runtime::config::ConfigStore,
    front: &[String],
    used: &Path,
) -> Result<Selector, String> {
    let (library, recovered_from) = read(store)?;
    Ok(Selector {
        problem: recovered_from.map(|_| LAST_GOOD.into()),
        ..selector::list(&library, front, &recent::read(used), moment::now())
    })
}

pub fn prepared(
    store: &runtime::config::ConfigStore,
    name: &str,
) -> Result<Option<Prepared>, String> {
    let (library, _) = read(store)?;
    Ok(library
        .find(name)
        .map(|snippet| text::prepared(&snippet.text, moment::now())))
}

pub(crate) fn select(app: &AppHandle) -> Result<Selector, String> {
    #[cfg(target_os = "linux")]
    std::thread::spawn(paste::warm);
    choices(
        &app.state::<RuntimeState>().store(),
        &crate::bar::front_app_names(),
        &used_file(app)?,
    )
}

#[cfg(target_os = "linux")]
pub(crate) fn warm<R: tauri::Runtime>(app: &AppHandle<R>) {
    let saved = read(&app.state::<RuntimeState>().store());
    if saved.is_ok_and(|(library, _)| !library.0.is_empty()) {
        paste::warm();
    }
}

pub(crate) fn find(app: &AppHandle, name: &str) -> Result<Option<Prepared>, String> {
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
        let good = saved(&store, &used).unwrap();
        assert_eq!(good.recovered_from, None);
        assert_eq!(choices(&store, &[], &used).unwrap().problem, None);

        std::fs::write(store.file("settings"), format!("{GOOD}\"Sign off\" = 3\n")).unwrap();
        let recovered = saved(&store, &used).unwrap();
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
            prepared(&store, "Email").unwrap().unwrap().placed("").text,
            "me@example.com"
        );
    }

    #[test]
    fn a_mistake_with_no_last_good_copy_is_an_error_and_not_an_empty_list() {
        let (folder, store) = store("version = 2\n[snippets]\nEmail = 3\n");
        let used = folder.path().join(recent::FILE);
        for error in [
            saved(&store, &used).unwrap_err(),
            choices(&store, &[], &used).unwrap_err(),
            prepared(&store, "Email").unwrap_err(),
        ] {
            assert!(error.contains("The snippet \"Email\" must be"), "{error}");
        }
    }

    #[test]
    fn a_snippet_given_a_new_name_keeps_its_cuts() {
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
            "# mine\ne = { snippet = \"Address\", label = \"Address\", type = \"snippets\" }",
            "\"t e\" = { snippet = \"Address\", label = \"Work\", type = \"snippets\" }",
            "s = { snippets = true }",
        ] {
            assert!(text.contains(kept), "{text}");
        }
    }

    #[test]
    fn a_deleted_snippet_takes_its_cuts_and_undo_puts_everything_back() {
        let (folder, store) = store(
            "version = 2\n\n[snippets]\nEmail = \"me@example.com\"\nLink = \"https://example.com\"\nBye = \"Bye\"\n\n[leaders.main]\nname = \"Main\"\n\n[leaders.main.menus]\nt = \"Text\"\n\n[leaders.main.keys]\ne = { snippet = \"Link\" }\n\"t e\" = { snippet = \"Link\", label = \"Work\" }\ns = { snippets = true }\n",
        );
        let tiling = json!({ "shortcuts": { "workspaceLayer": { "items": [
            { "type": "snippet", "key": "e", "label": "Link", "snippet": "Link" }
        ] } } });
        store
            .save_tiling_with_leader_revision(tiling, &store.current_revision().unwrap())
            .unwrap();
        let used = folder.path().join(recent::FILE);
        recent::note(&used, "Link");
        recent::note(&used, "Email");
        let before = store.load().unwrap().document.namespaces;
        let all = saved(&store, &used).unwrap();
        assert_eq!(all.recent, ["Email", "Link"]);
        assert_eq!(all.undo, None);

        let (_, undo) = delete(&store, &used, "Link").unwrap();
        let text = std::fs::read_to_string(store.file("settings")).unwrap();
        assert!(
            !text.contains("Link") && !text.contains("example.com\"\nLink"),
            "{text}"
        );
        assert!(text.contains("s = { snippets = true }"), "{text}");
        assert_eq!(saved(&store, &used).unwrap().recent, ["Email"]);
        assert_eq!(prepared(&store, "Link"), Ok(None));

        let undo = serde_json::to_value(undo.unwrap()).unwrap();
        let undo: Undo = serde_json::from_value(undo).unwrap();
        restore(&store, &used, undo).unwrap();
        assert_eq!(store.load().unwrap().document.namespaces, before);
        let back = saved(&store, &used).unwrap();
        assert_eq!(back.recent, all.recent);
        assert_eq!(back.snippets.len(), 3);
        assert_eq!(delete(&store, &used, "Gone").unwrap().1, None);
    }

    #[test]
    fn a_snippet_keeps_its_comments_when_it_is_renamed_or_gains_and_loses_apps() {
        let text =
            "version = 2\n\n[snippets]\n# Work\nBye = \"Bye\"\n# Personal\nEmail = \"me\" # home\n";
        let (_folder, store) = store(text);
        let saved = |previous: &str, next: &Snippet| {
            save(&store, Some(previous), next).unwrap();
            std::fs::read_to_string(store.file("settings")).unwrap()
        };
        let renamed = text.replace("Email", "Another");
        assert_eq!(saved("Email", &snippet("Another", "me", &[])), renamed);
        let edited = renamed.replace("Another = \"me\"", "Mail = \"you\"");
        assert_eq!(saved("Another", &snippet("Mail", "you", &[])), edited);
        assert_eq!(
            saved("Mail", &snippet("Mail", "you", &["Slack"])),
            "version = 2\n\n[snippets]\n# Work\nBye = \"Bye\"\n\n# Personal\n[snippets.Mail] # home\napps = [\"Slack\"]\ntext = \"you\"\n"
        );
        assert_eq!(
            saved("Mail", &snippet("Mail", "me", &["Slack", "Mail"])),
            "version = 2\n\n[snippets]\n# Work\nBye = \"Bye\"\n\n# Personal\n[snippets.Mail] # home\napps = [\"Slack\", \"Mail\"]\ntext = \"me\"\n"
        );
        assert_eq!(
            saved("Mail", &snippet("Email", "me", &[])),
            text.replace("Mail", "Email")
        );
    }

    #[test]
    fn undoing_a_deleted_snippet_puts_its_comments_and_cuts_back_as_they_were() {
        for text in [
            "version = 2\n\n# All mine\n[snippets] # here\n# Personal\nEmail = \"me\" # home\n",
            "version = 2\n\n[snippets]\n# Personal\nEmail = \"me\" # home\nBye = \"Bye\"\n\n[leaders.main]\nname = \"Main\"\n\n[leaders.main.keys]\n# Often\ne = { snippet = \"Email\" } # quick\ns = { snippets = true }\n",
        ] {
            let (folder, store) = store(text);
            let used = folder.path().join(recent::FILE);
            let (_, undo) = delete(&store, &used, "Email").unwrap();
            assert!(
                !std::fs::read_to_string(store.file("settings"))
                    .unwrap()
                    .contains("Email")
            );
            restore(&store, &used, undo.unwrap()).unwrap();
            assert_eq!(
                std::fs::read_to_string(store.file("settings")).unwrap(),
                text
            );
        }
    }

    #[test]
    fn a_change_to_a_snippet_tells_the_window_which_cuts_it_touched() {
        use tauri::Listener;
        let (folder, store) = store(
            "version = 2\n\n[snippets]\nMail = \"me\"\n\n[leaders.main]\nname = \"Main\"\n\n[leaders.main.keys]\ne = { snippet = \"Mail\" }\n",
        );
        let used = folder.path().join(recent::FILE);
        let app = tauri::test::mock_app();
        let (told, changes) = std::sync::mpsc::channel();
        app.listen(runtime::CONFIG_CHANGED_EVENT, move |event| {
            told.send(serde_json::from_str::<Value>(event.payload()).unwrap())
                .unwrap();
        });
        let ask = |request: Value| {
            let request = serde_json::from_value(request).unwrap();
            let answer = answer(app.handle(), &store, &used, request).unwrap();
            let change = changes.try_recv().unwrap();
            assert_eq!(change["revision"], store.current_revision().unwrap());
            (answer, change["snippet"].clone())
        };
        let email = json!({ "name": "Email", "text": "me", "apps": [] });
        let (_, renamed) = ask(json!({ "kind": "save", "previous": "Mail", "snippet": email }));
        assert_eq!(
            renamed,
            json!({ "kind": "renamed", "from": "Mail", "to": "Email" })
        );
        let (answer, removed) = ask(json!({ "kind": "delete", "name": "Email" }));
        assert_eq!(removed, json!({ "kind": "removed", "name": "Email" }));
        let (_, restored) = ask(json!({ "kind": "restore", "undo": answer.undo.unwrap() }));
        assert_eq!(
            restored,
            json!({ "kind": "restored", "name": "Email", "cuts": [{
                "leader": "main", "menu": [], "at": 0,
                "cut": { "type": "snippet", "key": "e", "label": "Email", "snippet": "Email" }
            }] })
        );
    }

    #[test]
    fn undo_brings_comments_back_after_edits_to_another_configuration() {
        let text = "version = 2\n\n[snippets]\n# Personal\nEmail = \"me\" # home\n";
        let (folder, mine) = store(text);
        let used = folder.path().join(recent::FILE);
        let (_, undo) = delete(&mine, &used, "Email").unwrap();
        let (_other, other) = store("version = 2\n");
        for name in ["A", "B", "C", "D", "E"] {
            save(&other, None, &snippet(name, "x", &[])).unwrap();
        }
        restore(&mine, &used, undo.unwrap()).unwrap();
        assert_eq!(
            std::fs::read_to_string(mine.file("settings")).unwrap(),
            text
        );
    }

    #[test]
    fn undo_keeps_a_change_made_to_the_file_since() {
        let text = "version = 2\n\n[snippets]\nEmail = \"me\"\nBye = \"Bye\"\n";
        let (folder, store) = store(text);
        let used = folder.path().join(recent::FILE);
        let (_, undo) = delete(&store, &used, "Email").unwrap();
        let file = store.file("settings");
        let left = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, left.replace("Bye = ", "# Since\nBye = ")).unwrap();
        restore(&store, &used, undo.unwrap()).unwrap();
        let back = std::fs::read_to_string(&file).unwrap();
        assert!(back.contains("# Since\nBye"), "{back}");
        assert_eq!(library(&store).0.len(), 2);
    }

    #[test]
    fn a_snippet_stays_in_its_own_file_when_two_files_have_snippets() {
        let root = "version = 2\ninclude = [\"own.toml\"]\n\n[snippets]\nBye = \"Bye\"\n";
        let own = "[snippets]\n# Personal\nEmail = \"me\" # home\n";
        let (folder, store) = store(root);
        let own_file = store.file("settings").with_file_name("own.toml");
        std::fs::write(&own_file, own).unwrap();
        let used = folder.path().join(recent::FILE);
        let (_, undo) = delete(&store, &used, "Email").unwrap();
        restore(&store, &used, undo.unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(&own_file).unwrap(), own);
        save(&store, Some("Email"), &snippet("Mail", "you", &[])).unwrap();
        assert_eq!(
            std::fs::read_to_string(&own_file).unwrap(),
            "[snippets]\n# Personal\nMail = \"you\" # home\n"
        );
        assert_eq!(
            std::fs::read_to_string(store.file("settings")).unwrap(),
            root
        );
    }

    #[test]
    fn undo_never_replaces_a_snippet_made_since_with_the_same_name() {
        let (folder, store) = store("version = 2\n\n[snippets]\nEmail = \"old\"\n");
        let used = folder.path().join(recent::FILE);
        let (_, undo) = delete(&store, &used, "Email").unwrap();
        save(&store, None, &snippet("Email", "new", &[])).unwrap();
        let refused = restore(&store, &used, undo.unwrap()).unwrap_err();
        assert!(refused.contains("already have"), "{refused}");
        assert_eq!(library(&store).find("Email").unwrap().text, "new");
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
        let (folder, store) = store(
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

        let used = folder.path().join(recent::FILE);
        delete(&store, &used, "Email").unwrap();
        delete(&store, &used, "PR review").unwrap();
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
        assert!(schema.contains("{cursor} marks where") && schema.contains("{clipboard} the text"));
    }
}
