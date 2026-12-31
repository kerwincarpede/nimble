use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LEADER: &str = "leader";
const TILING: &str = "tiling";
const WORKSPACE_SHORTCUTS: &str = "/shortcuts/workspaceLayer/items";

type Namespaces = BTreeMap<String, Value>;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Removed {
    leader: Option<String>,
    menu: Vec<String>,
    at: usize,
    cut: Value,
}

fn leaders(namespaces: &mut Namespaces) -> impl Iterator<Item = &mut Value> {
    namespaces
        .get_mut(LEADER)
        .and_then(|leader| leader.get_mut("leaders"))
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}

fn workspace_shortcuts(namespaces: &mut Namespaces) -> Option<&mut Value> {
    namespaces
        .get_mut(TILING)
        .and_then(|tiling| tiling.pointer_mut(WORKSPACE_SHORTCUTS))
}

fn names(item: &Value, snippet: &str) -> bool {
    item["type"] == "snippet" && item["snippet"] == snippet
}

pub fn rename(namespaces: &mut Namespaces, from: &str, to: &str) {
    for leader in leaders(namespaces) {
        follow(leader.get_mut("items"), from, to);
    }
    follow(workspace_shortcuts(namespaces), from, to);
}

fn follow(items: Option<&mut Value>, from: &str, to: &str) {
    for item in items.and_then(Value::as_array_mut).into_iter().flatten() {
        if item["type"] == "submenu" {
            follow(item.get_mut("items"), from, to);
        } else if names(item, from) {
            if item["label"] == from && item["autoLabel"] != false {
                item["label"] = json!(to);
            }
            item["snippet"] = json!(to);
        }
    }
}

pub fn remove(namespaces: &mut Namespaces, snippet: &str) -> Vec<Removed> {
    let mut removed = Vec::new();
    for leader in leaders(namespaces) {
        let id = leader["id"].as_str().map(str::to_owned);
        take(
            leader.get_mut("items"),
            snippet,
            &id,
            &mut Vec::new(),
            &mut removed,
        );
    }
    take(
        workspace_shortcuts(namespaces),
        snippet,
        &None,
        &mut Vec::new(),
        &mut removed,
    );
    removed
}

fn take(
    items: Option<&mut Value>,
    snippet: &str,
    leader: &Option<String>,
    menu: &mut Vec<String>,
    removed: &mut Vec<Removed>,
) {
    let Some(items) = items.and_then(Value::as_array_mut) else {
        return;
    };
    for (at, mut item) in std::mem::take(items).into_iter().enumerate() {
        if names(&item, snippet) {
            removed.push(Removed {
                leader: leader.clone(),
                menu: menu.clone(),
                at,
                cut: item,
            });
            continue;
        }
        if item["type"] == "submenu" {
            menu.push(item["key"].as_str().unwrap_or_default().to_owned());
            take(item.get_mut("items"), snippet, leader, menu, removed);
            menu.pop();
        }
        items.push(item);
    }
}

pub fn restore(namespaces: &mut Namespaces, removed: Vec<Removed>) {
    for Removed {
        leader,
        menu,
        at,
        cut,
    } in removed
    {
        let namespace = if leader.is_some() { LEADER } else { TILING };
        let before = namespaces.get(namespace).cloned();
        let top = match leader {
            Some(id) => leaders(namespaces)
                .find(|leader| leader["id"] == *id)
                .and_then(|leader| leader.get_mut("items")),
            None => workspace_shortcuts(namespaces),
        };
        let Some(items) = menu_at(top, &menu) else {
            continue;
        };
        items.insert(at.min(items.len()), cut);
        let valid = namespaces
            .get(namespace)
            .is_some_and(|value| crate::runtime::config::check_value(namespace, value).is_ok());
        if !valid && let Some(before) = before {
            namespaces.insert(namespace.to_owned(), before);
        }
    }
}

fn menu_at<'a>(items: Option<&'a mut Value>, menu: &[String]) -> Option<&'a mut Vec<Value>> {
    let items = items?.as_array_mut()?;
    let Some((key, deeper)) = menu.split_first() else {
        return Some(items);
    };
    let submenu = items
        .iter_mut()
        .find(|item| item["type"] == "submenu" && item["key"] == **key)?;
    menu_at(submenu.get_mut("items"), deeper)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(key: &str, name: &str, label: &str) -> Value {
        json!({ "type": "snippet", "key": key, "snippet": name, "label": label })
    }

    fn namespaces(name: &str) -> Namespaces {
        let mut typed = cut("b", name, "Email");
        typed["autoLabel"] = json!(false);
        let leader = json!({ "leaders": [
            { "id": "main", "name": "Main", "trigger": { "key": "Tab", "mode": "hold" }, "items": [
                cut("a", name, name),
                { "type": "submenu", "key": "t", "label": "Email", "items": [cut("a", name, "Work"), typed] },
                cut("z", "Other", "Other")
            ] },
            { "id": "text", "name": "Text", "trigger": { "key": "F2", "mode": "tap" }, "items": [
                cut("a", "Other", "Other"),
                cut("e", name, name),
                { "type": "snippets", "key": "s", "label": "Email" }
            ] },
            { "id": "empty", "name": "Empty", "trigger": { "key": "F3", "mode": "tap" } }
        ] });
        let tiling = json!({ "shortcuts": { "workspaceLayer": { "items": [
            cut("a", name, name),
            { "type": "submenu", "key": "t", "label": "Email", "items": [cut("a", name, "Work")] }
        ] } } });
        BTreeMap::from([(LEADER.to_owned(), leader), (TILING.to_owned(), tiling)])
    }

    #[test]
    fn a_new_name_reaches_every_cut_and_only_labels_that_followed_the_old_one() {
        let mut renamed = namespaces("Email");
        rename(&mut renamed, "Email", "Address");
        assert_eq!(renamed, namespaces("Address"));
        let mut none = BTreeMap::new();
        rename(&mut none, "Email", "Address");
        assert!(none.is_empty());
    }

    #[test]
    fn a_removed_snippet_takes_every_cut_with_it_and_brings_them_all_back() {
        let mut changed = namespaces("Email");
        let removed = remove(&mut changed, "Email");
        assert_eq!(removed.len(), 6);
        assert!(
            !changed[LEADER]
                .to_string()
                .contains("\"snippet\":\"Email\"")
        );
        assert!(
            !changed[TILING]
                .to_string()
                .contains("\"snippet\":\"Email\"")
        );
        assert_eq!(changed[LEADER]["leaders"][0]["items"][1]["key"], "z");
        assert_eq!(changed[LEADER]["leaders"][1]["items"][1]["key"], "s");
        restore(&mut changed, removed);
        assert_eq!(changed, namespaces("Email"));
        assert_eq!(remove(&mut changed, "Gone"), []);
    }

    #[test]
    fn a_cut_stays_out_when_its_key_or_its_menu_is_no_longer_there() {
        let mut changed = namespaces("Email");
        let removed = remove(&mut changed, "Email");
        let main = &mut changed.get_mut(LEADER).unwrap()["leaders"][0]["items"];
        *main = json!([cut("a", "Other", "Mine")]);
        let layer = &mut changed.get_mut(TILING).unwrap()["shortcuts"];
        layer["direct"] = json!({ "Alt+A": "workspace-back" });
        restore(&mut changed, removed);
        assert_eq!(
            changed[LEADER]["leaders"][0]["items"],
            json!([cut("a", "Other", "Mine")])
        );
        assert_eq!(changed[LEADER]["leaders"][1]["items"][1]["key"], "e");
        let layer = &changed[TILING]["shortcuts"]["workspaceLayer"]["items"];
        assert_eq!(layer.as_array().unwrap().len(), 1);
        assert_eq!(layer[0]["items"][0]["snippet"], "Email");
    }
}
