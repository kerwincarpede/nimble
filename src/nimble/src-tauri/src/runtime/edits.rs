use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::workspace::{DisplayWorkArea, same_display_areas};

pub(crate) fn apply_edits(raw: &Value, previous: &Value, edited: Value) -> Value {
    if *previous == edited {
        return raw.clone();
    }
    match (raw, previous, edited) {
        (Value::Object(raw), Value::Object(previous), Value::Object(edited)) => {
            Value::Object(edit_fields(raw, previous, edited))
        }
        (Value::Array(raw), Value::Array(previous), Value::Array(edited)) => {
            Value::Array(edit_entries(raw, previous, edited))
        }
        (_, _, edited) => edited,
    }
}

fn edit_fields(
    raw: &Map<String, Value>,
    previous: &Map<String, Value>,
    edited: Map<String, Value>,
) -> Map<String, Value> {
    let mut result = raw.clone();
    for (key, old) in previous {
        if edited.contains_key(key) {
            continue;
        }
        let unread = match (raw.get(key), old) {
            (Some(Value::Array(raw)), Value::Array(old)) => edit_entries(raw, old, Vec::new()),
            _ => Vec::new(),
        };
        if unread.is_empty() {
            result.remove(key);
        } else {
            result.insert(key.clone(), Value::Array(unread));
        }
    }
    for (key, value) in edited {
        let old = previous.get(&key);
        if old == Some(&value) {
            continue;
        }
        let value = match (raw.get(&key), old, value) {
            (Some(raw), Some(old), value) => apply_edits(raw, old, value),
            (Some(Value::Array(raw)), None, Value::Array(value)) => {
                Value::Array(edit_entries(raw, &[], value))
            }
            (_, _, value) => value,
        };
        result.insert(key, value);
    }
    result
}

fn edit_entries(raw: &[Value], previous: &[Value], edited: Vec<Value>) -> Vec<Value> {
    let read = places(raw, previous);
    let mut result: Vec<(Option<usize>, Value)> = edited
        .into_iter()
        .map(|entry| {
            let old = previous.iter().position(|old| same_entry(&entry, old));
            match old.and_then(|old| Some((read.get(old).copied()??, &previous[old]))) {
                Some((place, old)) => (Some(place), apply_edits(&raw[place], old, entry)),
                None => (None, entry),
            }
        })
        .collect();
    for (place, unread) in raw.iter().enumerate() {
        if read.contains(&Some(place)) {
            continue;
        }
        let after = result
            .iter()
            .enumerate()
            .filter_map(|(index, (from, _))| Some((index, (*from)?)))
            .filter(|(_, from)| *from < place)
            .max_by_key(|(_, from)| *from)
            .map_or(0, |(index, _)| index + 1);
        result.insert(after, (Some(place), unread.clone()));
    }
    result.into_iter().map(|(_, entry)| entry).collect()
}

fn places(raw: &[Value], previous: &[Value]) -> Vec<Option<usize>> {
    if raw.len() == previous.len() {
        return (0..raw.len()).map(Some).collect();
    }
    let mut next = 0;
    previous
        .iter()
        .map(|old| {
            let found = next
                + raw
                    .get(next..)?
                    .iter()
                    .position(|entry| reads_as(entry, old))?;
            next = found + 1;
            Some(found)
        })
        .collect()
}

fn reads_as(raw: &Value, read: &Value) -> bool {
    match (raw, read) {
        (Value::Object(raw), Value::Object(read)) => {
            same_entry(&Value::Object(raw.clone()), &Value::Object(read.clone()))
                && read
                    .iter()
                    .all(|(key, value)| raw.get(key).is_none_or(|raw| raw == value))
        }
        _ => raw == read,
    }
}

fn same_entry(entry: &Value, old: &Value) -> bool {
    if let Some(id) = entry.get("id") {
        return old.get("id") == Some(id);
    }
    if let Some(key) = entry.get("key") {
        return old.get("key") == Some(key) && old.get("type") == entry.get("type");
    }
    fn topology(value: &Value) -> Option<BTreeSet<&str>> {
        value
            .get("displays")?
            .as_array()?
            .iter()
            .map(Value::as_str)
            .collect()
    }
    let areas = |value: &Value| {
        value.get("displayWorkAreas").map_or_else(
            || Some(BTreeMap::new()),
            |value| serde_json::from_value::<BTreeMap<String, DisplayWorkArea>>(value.clone()).ok(),
        )
    };
    entry
        .get("platform")
        .is_some_and(|platform| old.get("platform") == Some(platform))
        && topology(entry).is_some_and(|displays| topology(old).as_ref() == Some(&displays))
        && areas(entry)
            .zip(areas(old))
            .is_some_and(|(left, right)| same_display_areas(&left, &right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_entry_that_cannot_be_read_keeps_its_place_through_every_edit() {
        let raw = json!({ "widgets": [
            { "id": "cpu", "note": "mine" },
            { "id": "battery", "enabled": "no" },
            { "id": "clock" }
        ] });
        let cpu = json!({ "id": "cpu", "enabled": true });
        let clock = json!({ "id": "clock", "enabled": true });
        let previous = json!({ "widgets": [cpu, clock] });
        let widgets = |edited: Value| apply_edits(&raw, &previous, edited)["widgets"].clone();
        let broken = json!({ "id": "battery", "enabled": "no" });
        assert_eq!(
            widgets(json!({ "widgets": [{ "id": "cpu", "enabled": false }, clock] })),
            json!([{ "id": "cpu", "note": "mine", "enabled": false }, broken, { "id": "clock" }])
        );
        assert_eq!(
            widgets(json!({ "widgets": [clock, { "id": "ai", "enabled": true }] })),
            json!([broken, { "id": "clock" }, { "id": "ai", "enabled": true }])
        );
        assert_eq!(widgets(json!({})), json!([broken]));
    }

    #[test]
    fn a_list_nimble_could_read_none_of_keeps_what_was_there() {
        let raw = json!({ "widgets": [{ "id": "battery", "enabled": "no" }] });
        let edited = json!({ "widgets": [{ "id": "cpu", "enabled": true }] });
        assert_eq!(
            apply_edits(&raw, &json!({}), edited),
            json!({ "widgets": [
                { "id": "battery", "enabled": "no" },
                { "id": "cpu", "enabled": true }
            ] })
        );
    }
}
