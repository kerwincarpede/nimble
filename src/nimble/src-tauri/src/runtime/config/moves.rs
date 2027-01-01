use std::collections::BTreeMap;

use toml_edit::{DocumentMut, InlineTable, Item, Table};

use crate::runtime::leaders_file;

pub(super) struct Moved {
    pub within: Vec<String>,
    pub names: BTreeMap<String, String>,
}

fn table_at<'a>(root: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Table> {
    path.iter()
        .try_fold(root, |table, key| table.get(*key)?.as_table())
}

fn renamed(old: &toml::Table, new: &toml::Table) -> BTreeMap<String, String> {
    let mut gone: Vec<&String> = old.keys().filter(|key| !new.contains_key(*key)).collect();
    let mut names = BTreeMap::new();
    for key in new.keys().filter(|key| !old.contains_key(*key)) {
        if let Some(at) = gone.iter().position(|from| old[*from] == new[key]) {
            names.insert(gone.remove(at).clone(), key.clone());
        }
    }
    names
}

fn renamed_snippet(old: &toml::Table, new: &toml::Table) -> BTreeMap<String, String> {
    let mut gone = old.keys().filter(|key| !new.contains_key(*key));
    let mut added = new.keys().filter(|key| !old.contains_key(*key));
    match (gone.next(), added.next(), gone.next(), added.next()) {
        (Some(from), Some(to), None, None) => BTreeMap::from([(from.clone(), to.clone())]),
        _ => renamed(old, new),
    }
}

pub(super) fn moves(old: &toml::Table, new: &toml::Table) -> Vec<Moved> {
    let mut moves = Vec::new();
    let mut note = |path: &[&str], names: &dyn Fn(&toml::Table, &toml::Table) -> _| {
        if let (Some(old), Some(new)) = (table_at(old, path), table_at(new, path)) {
            let names: BTreeMap<String, String> = names(old, new);
            if !names.is_empty() {
                moves.push(Moved {
                    within: path.iter().map(|key| (*key).to_owned()).collect(),
                    names,
                });
            }
        }
    };
    note(&[crate::snippets::SETTING], &renamed_snippet);
    for id in table_at(new, &["leaders"])
        .into_iter()
        .flat_map(toml::Table::keys)
    {
        note(&["leaders", id, "keys"], &|old, new| {
            leaders_file::moved_cuts(id, old, new)
        });
        note(&["leaders", id, "menus"], &renamed);
    }
    moves
}

impl Moved {
    fn new_name(&self, key: &str) -> Option<String> {
        match self.names.get(key) {
            Some(to) => Some(to.clone()),
            None if self.names.values().any(|to| to == key) => None,
            None => Some(key.to_owned()),
        }
    }

    pub fn apply(&self, root: &mut toml::Table, within: &[String]) {
        let table = within.iter().try_fold(root, |table, key| {
            table.get_mut(key).and_then(toml::Value::as_table_mut)
        });
        if let Some(table) = table {
            *table = std::mem::take(table)
                .into_iter()
                .filter_map(|(key, value)| Some((self.new_name(&key)?, value)))
                .collect();
        }
    }

    pub fn apply_to_document(&self, doc: &mut DocumentMut, within: &[String]) {
        let item = within
            .iter()
            .try_fold(doc.as_item_mut(), |item, key| item.get_mut(key.as_str()));
        match item {
            Some(Item::Table(table)) => self.rename_table(table),
            Some(Item::Value(toml_edit::Value::InlineTable(table))) => self.rename_inline(table),
            _ => {}
        }
    }

    fn new_key(&self, key: &toml_edit::Key) -> Option<toml_edit::Key> {
        let name = self.new_name(key.get())?;
        if name == key.get() {
            return Some(key.clone());
        }
        Some(
            toml_edit::Key::new(name)
                .with_leaf_decor(key.leaf_decor().clone())
                .with_dotted_decor(key.dotted_decor().clone()),
        )
    }

    fn rename_table(&self, table: &mut Table) {
        let names: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();
        let entries: Vec<_> = names
            .iter()
            .filter_map(|name| table.remove_entry(name))
            .collect();
        for (key, item) in entries {
            if let Some(key) = self.new_key(&key) {
                table.insert_formatted(&key, item);
            }
        }
    }

    fn rename_inline(&self, table: &mut InlineTable) {
        let names: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();
        let entries: Vec<_> = names
            .iter()
            .filter_map(|name| table.remove_entry(name))
            .collect();
        for (key, value) in entries {
            if let Some(key) = self.new_key(&key) {
                table.insert_formatted(&key, value);
            }
        }
    }
}
