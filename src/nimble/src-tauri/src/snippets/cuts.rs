use std::collections::BTreeMap;

use serde_json::{Value, json};

pub fn rename(namespaces: &mut BTreeMap<String, Value>, from: &str, to: &str) {
    let leaders = namespaces
        .get_mut("leader")
        .and_then(|leader| leader.get_mut("leaders"))
        .and_then(Value::as_array_mut);
    for leader in leaders.into_iter().flatten() {
        follow(leader.get_mut("items"), from, to);
    }
    let workspace_shortcuts = namespaces
        .get_mut("tiling")
        .and_then(|tiling| tiling.pointer_mut("/shortcuts/workspaceLayer/items"));
    follow(workspace_shortcuts, from, to);
}

fn follow(items: Option<&mut Value>, from: &str, to: &str) {
    for item in items.and_then(Value::as_array_mut).into_iter().flatten() {
        match item["type"].as_str() {
            Some("submenu") => follow(item.get_mut("items"), from, to),
            Some("snippet") if item["snippet"] == from => {
                if item["label"] == from && item["autoLabel"] != false {
                    item["label"] = json!(to);
                }
                item["snippet"] = json!(to);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_name_reaches_every_cut_and_only_labels_that_followed_the_old_one() {
        let cut =
            |name: &str, label: &str| json!({ "type": "snippet", "snippet": name, "label": label });
        let typed = |name: &str| json!({ "type": "snippet", "snippet": name, "label": "Email", "autoLabel": false });
        let namespaces = |name: &str| {
            let leader = json!({ "leaders": [
                { "items": [
                    cut(name, name),
                    { "type": "submenu", "label": "Email", "items": [cut(name, "Work"), typed(name)] }
                ] },
                { "items": [cut(name, name), cut("Other", "Other"), { "type": "snippets", "label": "Email" }] },
                { "id": "empty" }
            ] });
            let tiling = json!({ "gap": 8, "shortcuts": { "workspaceLayer": { "items": [
                cut(name, name),
                { "type": "submenu", "label": "Email", "items": [cut(name, "Work")] }
            ] } } });
            BTreeMap::from([("leader".to_owned(), leader), ("tiling".to_owned(), tiling)])
        };
        let mut renamed = namespaces("Email");
        rename(&mut renamed, "Email", "Address");
        assert_eq!(renamed, namespaces("Address"));
        let mut none = BTreeMap::new();
        rename(&mut none, "Email", "Address");
        assert!(none.is_empty());
    }
}
