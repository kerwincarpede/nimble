use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value as Json, json};
use toml::{Table, Value};
use toml_edit::{DocumentMut, Item, Key};

const SNIPPETS: &str = "snippets";
const SNIPPETS_LABEL: &str = "Snippets";
const SNIPPET: &str = "snippet";
const WORKSPACE_SHORTCUTS: &str = "/shortcuts/workspaceLayer/items";

pub fn to_file(namespace: &Json, existing: Option<&Table>) -> Table {
    let Some(leaders) = namespace.get("leaders").and_then(Json::as_array) else {
        return match super::config::to_toml(namespace) {
            Some(Value::Table(table)) => table,
            _ => Table::new(),
        };
    };
    let mut tables = Table::new();
    for leader in leaders {
        let Some(fields) = leader.as_object() else {
            continue;
        };
        let Some(id) = fields.get("id").and_then(Json::as_str) else {
            continue;
        };
        let mut table = Table::new();
        for (key, value) in fields {
            if key == "id" || key == "items" {
                continue;
            }
            if let Some(value) = super::config::to_toml(value) {
                table.insert(key.clone(), value);
            }
        }
        let mut menus = Table::new();
        let mut keys = Table::new();
        let old_keys = existing
            .and_then(|root| root.get("leaders"))
            .and_then(|leaders| leaders.get(id))
            .and_then(|leader| leader.get("keys"))
            .and_then(Value::as_table);
        if let Some(items) = fields.get("items").and_then(Json::as_array) {
            let mut out = Flat {
                leader: id,
                old_keys,
                menus: &mut menus,
                keys: &mut keys,
            };
            out.flatten(items, "");
        }
        if !menus.is_empty() {
            table.insert("menus".into(), Value::Table(menus));
        }
        if !keys.is_empty() {
            table.insert("keys".into(), Value::Table(keys));
        }
        tables.insert(id.to_owned(), Value::Table(table));
    }
    let mut root = Table::new();
    root.insert("leaders".into(), Value::Table(tables));
    root
}

struct Flat<'a> {
    leader: &'a str,
    old_keys: Option<&'a Table>,
    menus: &'a mut Table,
    keys: &'a mut Table,
}

impl Flat<'_> {
    fn kept(&self, chord: &str, long: &Map<String, Json>) -> Option<Value> {
        let old_keys = self.old_keys?;
        let read = |from: &str, old: &Value| {
            let Ok(Json::Object(entry)) = serde_json::to_value(old) else {
                return None;
            };
            if long.get("type") == Some(&json!(SNIPPET)) && !earlier_versions_read(&entry) {
                return None;
            }
            (expand(self.leader, from, entry.clone()) == *long).then_some(entry)
        };
        if let Some(old) = old_keys.get(chord)
            && read(chord, old).is_some()
        {
            return Some(old.clone());
        }
        let (old, mut entry) = old_keys
            .iter()
            .find_map(|(from, old)| Some((old, read(from, old)?)))?;
        if expand(self.leader, chord, entry.clone()) == *long {
            return Some(old.clone());
        }
        let named = long.get("action").and_then(Json::as_object).unwrap_or(long);
        for key in ["id", "label"] {
            if let Some(value) = named.get(key) {
                entry.entry(key).or_insert_with(|| value.clone());
            }
        }
        (expand(self.leader, chord, entry.clone()) == *long)
            .then(|| super::config::to_toml(&Json::Object(entry)))?
    }

    fn flatten(&mut self, items: &[Json], prefix: &str) {
        for item in items {
            let Some(fields) = item.as_object() else {
                continue;
            };
            let Some(key) = fields.get("key").and_then(Json::as_str) else {
                continue;
            };
            let path = if prefix.is_empty() {
                key.to_owned()
            } else {
                format!("{prefix} {key}")
            };
            if fields.get("type").and_then(Json::as_str) == Some("submenu") {
                let label = fields
                    .get("label")
                    .and_then(Json::as_str)
                    .unwrap_or(key)
                    .to_owned();
                let entry = match fields.get("autoLabel").and_then(Json::as_bool) {
                    Some(auto) => {
                        let mut table = Table::new();
                        table.insert("label".into(), Value::String(label));
                        table.insert("autoLabel".into(), Value::Boolean(auto));
                        Value::Table(table)
                    }
                    None => Value::String(label),
                };
                let children = fields
                    .get("items")
                    .and_then(Json::as_array)
                    .filter(|c| !c.is_empty());
                match children {
                    Some(children) => {
                        self.menus.insert(path.clone(), entry);
                        self.flatten(children, &path);
                    }
                    None => {
                        let mut table = match entry {
                            Value::Table(table) => table,
                            label => {
                                let mut table = Table::new();
                                table.insert("label".into(), label);
                                table
                            }
                        };
                        table.insert("type".into(), Value::String("submenu".into()));
                        self.keys.insert(path, Value::Table(table));
                    }
                }
            } else {
                let mut rest = fields.clone();
                rest.remove("key");
                let value = self
                    .kept(&path, &rest)
                    .or_else(|| super::config::to_toml(&Json::Object(short(rest))));
                if let Some(value) = value {
                    self.keys.insert(path, value);
                }
            }
        }
    }
}

pub fn generated_id(leader: &str, chord: &str) -> String {
    format!("{leader}:{}", chord.replace(' ', "+"))
}

fn lists_snippets(entry: &Map<String, Json>) -> bool {
    match entry.get("type") {
        Some(kind) => kind == SNIPPETS,
        None => entry.get(SNIPPETS) == Some(&Json::Bool(true)),
    }
}

fn earlier_versions_read(snippet_cut: &Map<String, Json>) -> bool {
    lists_snippets(snippet_cut)
        && (!snippet_cut.contains_key("type") || snippet_cut.contains_key("label"))
}

fn short(mut fields: Map<String, Json>) -> Map<String, Json> {
    let mut short = Map::new();
    match fields.get("type").and_then(Json::as_str) {
        Some(SNIPPETS) => {
            fields.remove("type");
            if fields.get("label") == Some(&json!(SNIPPETS_LABEL)) {
                fields.remove("label");
            }
            short.insert(SNIPPETS.into(), Json::Bool(true));
        }
        Some(SNIPPET) => {
            fields.remove("type");
            let name = fields.remove(SNIPPET).unwrap_or_default();
            let label = fields.remove("label").unwrap_or_else(|| name.clone());
            short.insert("type".into(), json!(SNIPPETS));
            short.insert("label".into(), label);
            short.insert(SNIPPET.into(), name);
        }
        _ => {}
    }
    short.extend(fields);
    short
}

fn retype_snippet_cuts(items: Option<&mut Json>, from: &str, to: &str) {
    for item in items.and_then(Json::as_array_mut).into_iter().flatten() {
        if item["type"] == from && item[SNIPPET].is_string() {
            item["type"] = json!(to);
        }
        retype_snippet_cuts(item.get_mut("items"), from, to);
    }
}

pub fn workspace_shortcuts_from_file(tiling: &mut Json) {
    retype_snippet_cuts(tiling.pointer_mut(WORKSPACE_SHORTCUTS), SNIPPETS, SNIPPET);
}

pub fn workspace_shortcuts_to_file(tiling: &mut Json) {
    retype_snippet_cuts(tiling.pointer_mut(WORKSPACE_SHORTCUTS), SNIPPET, SNIPPETS);
}

fn everywhere(target: Json) -> Json {
    json!({ "windows": target.clone(), "macos": target.clone(), "linux": target })
}

pub fn expand(leader: &str, chord: &str, mut entry: Map<String, Json>) -> Map<String, Json> {
    if lists_snippets(&entry) && entry.get(SNIPPET).is_some_and(Json::is_string) {
        entry.remove(SNIPPETS);
        entry.insert("type".into(), json!(SNIPPET));
    }
    if !entry.contains_key("type") && entry.get(SNIPPETS) == Some(&Json::Bool(true)) {
        entry.remove(SNIPPETS);
        entry.insert("type".into(), json!(SNIPPETS));
        entry
            .entry("label")
            .or_insert_with(|| json!(SNIPPETS_LABEL));
        return entry;
    }
    if !entry.contains_key("type") && !entry.contains_key("action") && entry.contains_key(SNIPPET) {
        entry.insert("type".into(), json!(SNIPPET));
    }
    if !entry.contains_key("type") && !entry.contains_key("action") {
        let short = ["url", "run", "app", "folder"]
            .into_iter()
            .find_map(|kind| entry.remove(kind).map(|value| (kind, value)));
        if let Some((kind, value)) = short {
            let text = value.as_str().unwrap_or_default().to_owned();
            let target = match kind {
                "url" => json!({ "type": "url", "url": text }),
                "folder" => json!({ "type": "folder", "path": text }),
                "run" => json!({ "type": "command", "command": {
                    "mode": "shell", "script": text, "cwd": null, "env": [],
                    "timeoutMs": 60000, "maxOutputBytes": 65536
                }}),
                _ => {
                    let app = |kind: &str, field: &str| json!({ "type": "app", "app": { "kind": kind, field: text } });
                    let targets = json!({
                        "macos": app("bundleId", "id"),
                        "windows": app("exe", "path"),
                        "linux": app("desktopId", "id"),
                    });
                    let mut action = Map::new();
                    if let Some(id) = entry.remove("id") {
                        action.insert("id".into(), id);
                    }
                    if let Some(label) = entry.remove("label") {
                        action.insert("label".into(), label);
                    }
                    action.insert("targets".into(), targets);
                    entry.insert("type".into(), json!("action"));
                    entry.insert("action".into(), Json::Object(action));
                    return expand(leader, chord, entry);
                }
            };
            let mut action = Map::new();
            if let Some(id) = entry.remove("id") {
                action.insert("id".into(), id);
            }
            if let Some(label) = entry.remove("label") {
                action.insert("label".into(), label);
            }
            action.insert("targets".into(), everywhere(target));
            entry.insert("type".into(), json!("action"));
            entry.insert("action".into(), Json::Object(action));
        }
    }
    let key = || Json::String(chord.rsplit(' ').next().unwrap_or(chord).to_owned());
    let kind = entry.get("type").and_then(Json::as_str);
    if matches!(kind, Some("workspace" | "bench")) {
        entry.entry("label").or_insert_with(key);
    } else if kind == Some(SNIPPET) {
        let name = entry.get(SNIPPET).cloned().unwrap_or_else(key);
        entry.entry("label").or_insert(name);
    } else if kind == Some("action")
        && let Some(Json::Object(action)) = entry.get_mut("action")
    {
        action
            .entry("id")
            .or_insert_with(|| Json::String(generated_id(leader, chord)));
        action.entry("label").or_insert_with(key);
    }
    entry
}

enum Node {
    Menu {
        key: String,
        label: Option<Json>,
        auto_label: Option<Json>,
        children: Vec<Node>,
    },
    Item(String, Map<String, Json>),
}

impl Node {
    fn key(&self) -> &str {
        match self {
            Self::Menu { key, .. } | Self::Item(key, _) => key,
        }
    }

    fn into_json(self) -> Json {
        match self {
            Self::Item(key, mut fields) => {
                fields.insert("key".into(), Json::String(key));
                Json::Object(fields)
            }
            Self::Menu {
                key,
                label,
                auto_label,
                children,
            } => {
                let mut fields = Map::new();
                fields.insert("type".into(), Json::String("submenu".into()));
                fields.insert("key".into(), Json::String(key.clone()));
                if let Some(auto) = auto_label {
                    fields.insert("autoLabel".into(), auto);
                }
                fields.insert("label".into(), label.unwrap_or(Json::String(key)));
                fields.insert(
                    "items".into(),
                    Json::Array(children.into_iter().map(Node::into_json).collect()),
                );
                Json::Object(fields)
            }
        }
    }
}

fn menu_at<'a>(nodes: &'a mut Vec<Node>, path: &[&str]) -> &'a mut Vec<Node> {
    let Some((first, rest)) = path.split_first() else {
        return nodes;
    };
    let index = match nodes
        .iter()
        .position(|n| matches!(n, Node::Menu { .. }) && n.key() == *first)
    {
        Some(index) => index,
        None => {
            nodes.push(Node::Menu {
                key: (*first).to_owned(),
                label: None,
                auto_label: None,
                children: Vec::new(),
            });
            nodes.len() - 1
        }
    };
    match &mut nodes[index] {
        Node::Menu { children, .. } => menu_at(children, rest),
        Node::Item(..) => unreachable!("only menus are matched"),
    }
}

pub fn from_file(root: Table) -> Json {
    let Some(Value::Table(leaders)) = root.get("leaders").cloned() else {
        return serde_json::to_value(root).unwrap_or(Json::Null);
    };
    let mut list = Vec::new();
    for (id, leader) in leaders {
        let Value::Table(mut table) = leader else {
            continue;
        };
        let menus = table.remove("menus");
        let keys = table.remove("keys");
        let mut fields = Map::new();
        fields.insert("id".into(), Json::String(id.clone()));
        for (key, value) in table {
            fields.insert(key, serde_json::to_value(value).unwrap_or(Json::Null));
        }
        let mut items = Vec::new();
        if let Some(Value::Table(keys)) = keys {
            for (chord, entry) in keys {
                let parts: Vec<&str> = chord.split_whitespace().collect();
                let Some((last, parents)) = parts.split_last() else {
                    continue;
                };
                let Ok(Json::Object(entry)) = serde_json::to_value(entry) else {
                    continue;
                };
                let entry = expand(&id, &chord, entry);
                if entry.get("type").and_then(Json::as_str) == Some("submenu") {
                    let siblings = menu_at(&mut items, parents);
                    menu_at(siblings, &[*last]);
                    if let Some(Node::Menu {
                        label, auto_label, ..
                    }) = siblings
                        .iter_mut()
                        .find(|n| matches!(n, Node::Menu { .. }) && n.key() == *last)
                    {
                        *label = entry.get("label").cloned();
                        *auto_label = entry.get("autoLabel").cloned();
                    }
                    continue;
                }
                menu_at(&mut items, parents).push(Node::Item((*last).to_owned(), entry));
            }
        }
        if let Some(Value::Table(menus)) = menus {
            for (chord, entry) in menus {
                let parts: Vec<&str> = chord.split_whitespace().collect();
                let Some((last, parents)) = parts.split_last() else {
                    continue;
                };
                let siblings = menu_at(&mut items, parents);
                menu_at(siblings, &[*last]);
                let Some(Node::Menu {
                    label, auto_label, ..
                }) = siblings
                    .iter_mut()
                    .find(|n| matches!(n, Node::Menu { .. }) && n.key() == *last)
                else {
                    continue;
                };
                match entry {
                    Value::Table(entry) => {
                        *label = entry
                            .get("label")
                            .and_then(|l| serde_json::to_value(l).ok());
                        *auto_label = entry
                            .get("autoLabel")
                            .and_then(|a| serde_json::to_value(a).ok());
                    }
                    other => *label = serde_json::to_value(other).ok(),
                }
            }
        }
        fields.insert(
            "items".into(),
            Json::Array(items.into_iter().map(Node::into_json).collect()),
        );
        list.push(Json::Object(fields));
    }
    let mut namespace = Map::new();
    namespace.insert("leaders".into(), Json::Array(list));
    Json::Object(namespace)
}

fn menu_order<'a>(chords: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut first = HashMap::new();
    let mut placed = Vec::new();
    for (index, chord) in chords.enumerate() {
        let mut path = String::new();
        let mut place = Vec::new();
        for key in chord.split_whitespace() {
            path.push(' ');
            path.push_str(key);
            place.push(*first.entry(path.clone()).or_insert(index));
        }
        placed.push((place, chord));
    }
    placed.sort_by(|a, b| a.0.cmp(&b.0));
    placed.into_iter().map(|(_, chord)| chord).collect()
}

type Cut = Map<String, Json>;

pub fn moved_cuts(leader: &str, old: &Table, new: &Table) -> BTreeMap<String, String> {
    let read = |keys: &Table| -> Vec<(String, Cut)> {
        keys.iter()
            .filter_map(|(chord, entry)| {
                let Ok(Json::Object(entry)) = serde_json::to_value(entry) else {
                    return None;
                };
                Some((chord.clone(), expand(leader, chord, entry)))
            })
            .collect()
    };
    let same_cut = |one: &Cut, other: &Cut| {
        let id = |cut: &Cut| cut.get("action")?.get("id").cloned();
        if let (Some(one), Some(other)) = (id(one), id(other)) {
            return one == other;
        }
        let what = |cut: &Cut| {
            let mut cut = cut.clone();
            cut.remove("label");
            cut.remove("autoLabel");
            cut
        };
        one.get("type") != Some(&json!("submenu")) && what(one) == what(other)
    };
    let (mut before, mut after) = (read(old), read(new));
    let stays = |chord: &str, cut: &Cut, others: &[(String, Cut)]| {
        others
            .iter()
            .any(|(other, kept)| other == chord && same_cut(cut, kept))
    };
    let all = before.clone();
    before.retain(|(chord, cut)| !stays(chord, cut, &after));
    after.retain(|(chord, cut)| !stays(chord, cut, &all));
    let mut moved = BTreeMap::new();
    for same in [
        &(|one: &Cut, other: &Cut| one == other) as &dyn Fn(&Cut, &Cut) -> bool,
        &same_cut,
    ] {
        after.retain(|(to, cut)| {
            let found = before.iter().position(|(_, old)| same(old, cut));
            if let Some(found) = found {
                moved.insert(before.remove(found).0, to.clone());
            }
            found.is_none()
        });
    }
    moved
}

pub fn moved_keys(before: &Table, after: &Table) -> Vec<(Vec<String>, Vec<String>)> {
    let keys_of = |root: &Table, id: &str| {
        root.get("leaders")?
            .get(id)?
            .get("keys")?
            .as_table()
            .cloned()
    };
    let leaders = after.get("leaders").and_then(Value::as_table);
    leaders
        .into_iter()
        .flat_map(Table::keys)
        .filter_map(|id| {
            let old = keys_of(before, id)?;
            let new = keys_of(after, id)?;
            let kept = old.keys().filter(|chord| new.contains_key(*chord));
            let added = new.keys().filter(|chord| !old.contains_key(*chord));
            let wanted = menu_order(new.keys());
            (menu_order(kept.chain(added)) != wanted).then(|| {
                (
                    vec!["leaders".into(), id.clone(), "keys".into()],
                    wanted.into_iter().cloned().collect(),
                )
            })
        })
        .collect()
}

fn in_order(doc: &DocumentMut, path: &[String], order: &[String]) -> bool {
    let Ok(root) = toml::from_str::<Table>(&doc.to_string()) else {
        return true;
    };
    let mut keys = &root;
    for name in path {
        match keys.get(name).and_then(Value::as_table) {
            Some(table) => keys = table,
            None => return true,
        }
    }
    let listed = keys.keys().filter(|chord| order.contains(chord));
    menu_order(listed)
        .into_iter()
        .eq(order.iter().filter(|chord| keys.contains_key(*chord)))
}

pub fn order_keys(doc: &mut DocumentMut, path: &[String], order: &[String]) {
    if in_order(doc, path, order) {
        return;
    }
    sort_keys(doc, path, order, false);
    if !in_order(doc, path, order) {
        sort_keys(doc, path, order, true);
    }
}

fn sort_keys(doc: &mut DocumentMut, path: &[String], order: &[String], as_tables: bool) {
    let mut item = doc.as_item_mut();
    for name in path {
        match item.get_mut(name) {
            Some(next) => item = next,
            None => return,
        }
    }
    let place = |key: &Key| order.iter().position(|chord| chord == key.get());
    if let Some(keys) = item.as_inline_table_mut() {
        keys.sort_values_by(|a, _, b, _| place(a).cmp(&place(b)));
    } else if let Some(keys) = item.as_table_mut() {
        if as_tables {
            for chord in order {
                give_own_table(keys, chord);
            }
        }
        keys.sort_values_by(|a, _, b, _| place(a).cmp(&place(b)));
        for (_, entry) in keys.iter_mut() {
            super::config::clear_item_positions(entry);
        }
    }
}

fn give_own_table(keys: &mut toml_edit::Table, chord: &str) {
    let Some((key, item)) = keys.get_key_value(chord) else {
        return;
    };
    let above = key.leaf_decor().prefix().and_then(|above| above.as_str());
    let above = format!("\n{}", above.unwrap_or_default().trim_start_matches('\n'));
    let mut table = match item.clone() {
        Item::Value(toml_edit::Value::InlineTable(inline)) => {
            let beside = inline.decor().suffix().and_then(|beside| beside.as_str());
            let beside = beside.unwrap_or_default().to_owned();
            let mut table = inline.into_table();
            table.decor_mut().set_suffix(beside);
            table
        }
        Item::Table(table) if table.is_dotted() => table,
        _ => return,
    };
    table.set_dotted(false);
    table.decor_mut().set_prefix(above);
    keys.insert(chord, Item::Table(table));
    if let Some(mut key) = keys.key_mut(chord) {
        *key.leaf_decor_mut() = toml_edit::Decor::default();
        *key.dotted_decor_mut() = toml_edit::Decor::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::leader::model::MenuItem;
    use serde_json::json;

    fn sample() -> Json {
        json!({"leaders": [
            {"id": "main", "name": "Main", "helpDelayMs": 400, "items": [
                {"type": "submenu", "key": "o", "label": "Open", "items": [
                    {"type": "action", "key": "b", "action": {"id": "a1", "label": "Browser"}},
                    {"type": "submenu", "key": "d", "label": "Docs", "autoLabel": false, "items": []}
                ]},
                {"type": "workspace", "key": "w", "label": "Work", "profileId": "p1", "mode": "launch"}
            ]},
            {"id": "alt", "name": "Alt", "items": []}
        ]})
    }

    #[test]
    fn a_snippets_cut_is_written_the_short_way() {
        let root: Table = toml::from_str(
            "[leaders.main]\nname = \"Main\"\n[leaders.main.keys]\ns = { snippets = true }\n\"t s\" = { snippets = true, label = \"Replies\" }\n",
        )
        .unwrap();
        let read = from_file(root.clone());
        assert_eq!(
            read["leaders"][0]["items"][0],
            json!({ "type": "snippets", "key": "s", "label": "Snippets" })
        );
        assert_eq!(
            read["leaders"][0]["items"][1]["items"][0]["label"],
            "Replies"
        );
        assert_eq!(
            to_file(&read, None)["leaders"]["main"]["keys"],
            root["leaders"]["main"]["keys"]
        );
    }

    fn read_by_the_version_before_snippet_cuts(key: &str, entry: &Value) -> MenuItem {
        let mut entry = entry.as_table().unwrap().clone();
        entry.insert("key".into(), Value::String(key.into()));
        serde_json::from_value(serde_json::to_value(entry).unwrap()).unwrap()
    }

    #[test]
    fn a_cut_that_pastes_one_snippet_is_written_so_earlier_versions_can_read_it() {
        let root: Table = toml::from_str(
            "[leaders.main]\nname = \"Main\"\n[leaders.main.keys]\ne = { snippet = \"Email address\" }\n\"t e\" = { snippet = \"Email address\", label = \"Work\" }\nl = { type = \"snippet\", snippet = \"Link\" }\nm = { type = \"snippets\", label = \"Email address\", snippet = \"Email address\" }\nn = { snippets = true, label = \"Mine\", snippet = \"Link\" }\n",
        )
        .unwrap();
        let read = from_file(root.clone());
        let items = &read["leaders"][0]["items"];
        assert_eq!(
            items[0],
            json!({ "type": "snippet", "key": "e", "label": "Email address", "snippet": "Email address" })
        );
        assert_eq!(items[1]["items"][0]["label"], "Work");
        assert_eq!(items[2]["label"], "Link");
        assert_eq!(
            items[3],
            json!({ "type": "snippet", "key": "m", "label": "Email address", "snippet": "Email address" })
        );
        assert_eq!(
            items[4],
            json!({ "type": "snippet", "key": "n", "label": "Mine", "snippet": "Link" })
        );
        for existing in [None, Some(&root)] {
            let written = to_file(&read, existing);
            let keys = written["leaders"]["main"]["keys"].as_table().unwrap();
            for key in ["e", "t e", "l", "m"] {
                assert!(
                    matches!(
                        read_by_the_version_before_snippet_cuts(key, &keys[key]),
                        MenuItem::Snippets { .. }
                    ),
                    "{keys}"
                );
            }
            assert_eq!(
                keys["e"], root["leaders"]["main"]["keys"]["m"],
                "the label is always written, because earlier versions need it"
            );
            assert_eq!(from_file(written), read);
        }
        assert_eq!(
            to_file(&read, Some(&root))["leaders"]["main"]["keys"]["n"],
            root["leaders"]["main"]["keys"]["n"]
        );
        assert!(
            crate::leader::read_config(Some(&read))
                .unwrap()
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn a_label_the_user_typed_stays_with_its_snippet_cut() {
        let namespace = json!({ "leaders": [{ "id": "main", "name": "Main", "items": [
            { "type": "snippet", "key": "e", "autoLabel": false, "label": "Email", "snippet": "Email" },
            { "type": "snippet", "key": "f", "autoLabel": true, "label": "Email", "snippet": "Email" }
        ] }] });
        let written = to_file(&namespace, None);
        let keys = &written["leaders"]["main"]["keys"];
        for (key, auto) in [("e", false), ("f", true)] {
            assert_eq!(keys[key]["label"].as_str(), Some("Email"));
            assert_eq!(keys[key]["autoLabel"].as_bool(), Some(auto));
        }
        assert_eq!(from_file(written), namespace);
    }

    #[test]
    fn chords_are_flat_and_round_trip_in_order() {
        let file = to_file(&sample(), None);
        let main = file["leaders"]["main"].as_table().unwrap();
        assert_eq!(main["menus"]["o"].as_str(), Some("Open"));
        assert_eq!(main["keys"]["o d"]["autoLabel"].as_bool(), Some(false));
        assert_eq!(main["keys"]["o d"]["type"].as_str(), Some("submenu"));
        assert_eq!(main["keys"]["o b"]["type"].as_str(), Some("action"));
        assert!(main["keys"]["o b"].get("key").is_none());
        let keys: Vec<&String> = file["leaders"].as_table().unwrap().keys().collect();
        assert_eq!(keys, ["main", "alt"]);
        assert_eq!(from_file(file), sample());
    }

    #[test]
    fn an_empty_submenu_keeps_its_place_before_an_item() {
        let namespace = json!({"leaders": [{"id": "main", "name": "Main", "items": [
            {"type": "submenu", "key": "d", "label": "Docs", "items": []},
            {"type": "workspace", "key": "w", "label": "Work", "profileId": "p1", "mode": "launch"},
            {"type": "submenu", "key": "o", "label": "Open", "items": [
                {"type": "submenu", "key": "e", "label": "Empty", "items": []},
                {"type": "workspace", "key": "x", "label": "X", "profileId": "p2", "mode": "launch"}
            ]}
        ]}]});
        assert_eq!(from_file(to_file(&namespace, None)), namespace);
    }

    #[test]
    fn short_forms_and_missing_ids_expand_and_are_kept_on_save() {
        let text = "[leaders.main]\nname = \"Main\"\n[leaders.main.keys]\nb = { url = \"https://example.com\" }\nr = { run = \"make\", label = \"Build\" }\na = { app = \"com.app\" }\nf = { type = \"action\", action = { label = \"F\", targets = { windows = { type = \"unavailable\" }, macos = { type = \"folder\", path = \"/f\" }, linux = { type = \"unavailable\" } } } }\n";
        let root: Table = toml::from_str(text).unwrap();
        let namespace = from_file(root.clone());
        let items = &namespace["leaders"][0]["items"];
        assert_eq!(items[0]["action"]["id"], "main:b");
        assert_eq!(
            items[0]["action"]["targets"]["linux"],
            json!({"type": "url", "url": "https://example.com"})
        );
        assert_eq!(items[1]["action"]["label"], "Build");
        assert_eq!(
            items[1]["action"]["targets"]["macos"]["command"]["script"],
            "make"
        );
        assert_eq!(
            items[2]["action"]["targets"]["macos"]["app"],
            json!({"kind": "bundleId", "id": "com.app"})
        );
        assert_eq!(items[3]["action"]["id"], "main:f");
        let config = crate::leader::read_config(Some(&namespace)).unwrap();
        assert!(config.validate().is_ok());

        let written = to_file(&namespace, Some(&root));
        assert_eq!(
            written["leaders"]["main"]["keys"],
            root["leaders"]["main"]["keys"]
        );
        let mut changed = namespace.clone();
        changed["leaders"][0]["items"][0]["action"]["label"] = json!("Example");
        let written = to_file(&changed, Some(&root));
        let b = &written["leaders"]["main"]["keys"]["b"];
        assert_eq!(b["action"]["label"].as_str(), Some("Example"));
        assert_eq!(b["action"]["id"].as_str(), Some("main:b"));
    }

    #[test]
    fn a_bench_entry_without_a_label_shows_its_key() {
        let text = "[leaders.main]\nname = \"Main\"\n[leaders.main.keys]\n\"w b\" = { type = \"bench\", run = \"back\" }\nd = { type = \"workspace\", profileId = \"desk\" }\ne = { type = \"submenu\" }\n";
        let root: Table = toml::from_str(text).unwrap();
        let namespace = from_file(root.clone());
        let items = &namespace["leaders"][0]["items"];
        assert_eq!(items[0]["items"][0]["label"], "b");
        assert_eq!(items[1]["label"], "d");
        assert_eq!(items[2]["label"], "e");
        let config = crate::leader::read_config(Some(&namespace)).unwrap();
        assert!(config.validate().is_ok());
        let written = to_file(&namespace, Some(&root));
        for key in ["w b", "d"] {
            assert_eq!(
                written["leaders"]["main"]["keys"][key],
                root["leaders"]["main"]["keys"][key]
            );
        }
    }

    #[test]
    fn a_chord_without_a_menu_gets_one_labelled_by_its_key() {
        let mut root = Table::new();
        root.insert(
            "leaders".into(),
            toml::from_str::<Value>(
                "main = { name = \"M\", keys = { \"x y\" = { type = \"action\" } } }",
            )
            .unwrap(),
        );
        let namespace = from_file(root);
        assert_eq!(
            namespace["leaders"][0]["items"][0],
            json!({"type": "submenu", "key": "x", "label": "x", "items": [{"type": "action", "key": "y"}]})
        );
    }

    #[test]
    fn a_namespace_without_leaders_is_kept_as_it_is() {
        let legacy = json!({"items": []});
        assert_eq!(from_file(to_file(&legacy, None)), legacy);
    }

    #[test]
    fn switch_and_bench_items_round_trip_through_leaders_toml() {
        let namespace = json!({"leaders": [{
            "id": "main",
            "name": "Main",
            "items": [
                {"type": "workspace", "key": "s", "label": "Work", "profileId": "p1", "mode": "switch"},
                {"type": "bench", "key": "p", "label": "Previous bench", "run": "back"},
                {"type": "bench", "key": "r", "label": "Reapply bench", "run": "reapply"}
            ]
        }]});
        let file = to_file(&namespace, None);
        let keys = file["leaders"]["main"]["keys"].as_table().unwrap();
        assert_eq!(keys["s"]["mode"].as_str(), Some("switch"));
        assert_eq!(keys["p"]["type"].as_str(), Some("bench"));
        assert_eq!(keys["p"]["run"].as_str(), Some("back"));
        assert_eq!(keys["r"]["run"].as_str(), Some("reapply"));
        assert_eq!(from_file(file), namespace);
        assert!(
            crate::leader::read_config(Some(&namespace))
                .unwrap()
                .validate()
                .is_ok()
        );
    }
}
