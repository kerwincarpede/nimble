use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use toml_edit::visit_mut::VisitMut;
use toml_edit::{ArrayOfTables, DocumentMut, Formatted, Item, Table};

use super::action::fnv1a;
use crate::bar::bar_presets;

mod includes;
mod moves;

pub(super) use includes::watched_paths;

#[cfg(test)]
pub(crate) use includes::{UpgradeMoment, during_upgrade};

pub const CONFIG_VERSION: u32 = 1;

pub const FILES: &[(&str, &[&str])] = &[
    ("leaders", &["leader"]),
    (BENCHES, &["workspace"]),
    (LEGACY_BENCHES, &["workspace"]),
    ("tiling", &["tiling", "desks"]),
    ("settings", &["settings"]),
];

pub const BENCHES: &str = "benches";
pub const LEGACY_BENCHES: &str = "workspaces";

fn bench_file(name: &str) -> bool {
    matches!(name, BENCHES | LEGACY_BENCHES)
}

pub const NAMESPACES: &[&str] = &["leader", "workspace", "settings", "tiling", "desks"];

pub fn file_name(name: &str) -> String {
    format!("{name}.toml")
}

pub fn last_good_name(name: &str) -> String {
    format!("{name}.last-good.toml")
}

fn check_file(name: &str) -> Result<(), ConfigError> {
    if FILES.iter().any(|(file, _)| *file == name) {
        Ok(())
    } else {
        Err(ConfigError::Invalid(format!(
            "There is no {} configuration file.",
            file_name(name)
        )))
    }
}

pub fn file_of(namespace: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(_, held)| held.contains(&namespace))
        .map(|(name, _)| *name)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigDocument {
    pub version: u32,
    #[serde(default)]
    pub namespaces: BTreeMap<String, Value>,
}

impl Default for ConfigDocument {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            namespaces: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSnapshot {
    pub folder: String,
    pub revision: String,
    pub document: ConfigDocument,
    pub recovered_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bench_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrade_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    Io(String),
    ReadOnly(String),
    Invalid(String),
    Conflict { on_disk: String },
    UnknownNamespace(String),
    BenchFileConflict,
    NewerVersion(u32),
    Broken(String),
    NotUpgraded(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Could not read or write the configuration: {e}"),
            Self::Invalid(e) => write!(f, "The configuration is not valid: {e}"),
            Self::Conflict { .. } => write!(
                f,
                "The configuration changed outside Nimble. Reload it before saving."
            ),
            Self::BenchFileConflict => write!(
                f,
                "Keep only one Bench file in the folder: benches.toml or workspaces.toml."
            ),
            Self::UnknownNamespace(n) => write!(f, "There is no \"{n}\" configuration."),
            Self::NewerVersion(v) => write!(
                f,
                "The configuration was written by a newer Nimble (version {v}). Update Nimble to open it."
            ),
            Self::Broken(problem) => write!(
                f,
                "{problem} Fix it in your editor; Nimble saves nothing to it until then."
            ),
            Self::ReadOnly(reason) | Self::NotUpgraded(reason) => f.write_str(reason),
        }
    }
}

#[cfg(target_os = "windows")]
fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").map_or(text.clone(), Into::into)
}

#[cfg(target_os = "windows")]
fn ordinary(path: PathBuf) -> PathBuf {
    path.to_str()
        .map_or_else(|| path.clone(), |_| PathBuf::from(shown(&path)))
}

#[cfg(not(target_os = "windows"))]
fn ordinary(path: PathBuf) -> PathBuf {
    path
}

#[cfg(not(target_os = "windows"))]
fn shown(path: &Path) -> String {
    path.display().to_string()
}

fn nothing_to_import() -> ConfigError {
    ConfigError::Invalid("No Nimble configuration files were found there.".into())
}

fn io(error: std::io::Error) -> ConfigError {
    ConfigError::Io(error.to_string())
}

pub fn revision(bytes: Option<&[u8]>) -> String {
    bytes.map_or_else(|| "none".into(), |b| format!("{:016x}", fnv1a(b)))
}

pub fn revision_part(revision: &str, name: &str) -> String {
    revision
        .split(';')
        .filter_map(|part| part.split_once('='))
        .find(|(file, _)| *file == name)
        .map_or_else(|| "none".into(), |(_, rev)| rev.into())
}

pub fn with_revision_part(revision: &str, name: &str, value: &str) -> String {
    FILES
        .iter()
        .map(|(file, _)| {
            let part = if *file == name {
                value.to_owned()
            } else {
                revision_part(revision, file)
            };
            format!("{file}={part}")
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn check_namespace(name: &str) -> Result<(), ConfigError> {
    if NAMESPACES.contains(&name) {
        Ok(())
    } else {
        Err(ConfigError::UnknownNamespace(name.into()))
    }
}

const PARSE_CACHE_LIMIT: usize = 16;

struct CachedParse {
    name: String,
    hash: u64,
    bytes: Vec<u8>,
    result: Result<BTreeMap<String, Value>, ConfigError>,
}

static PARSE_CACHE: Mutex<Vec<CachedParse>> = Mutex::new(Vec::new());

// Counted per thread so tests running in parallel don't move each other's count.
#[cfg(test)]
thread_local! {
    static PARSE_UNCACHED_CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn parse_uncached(name: &str, bytes: &[u8]) -> Result<BTreeMap<String, Value>, ConfigError> {
    #[cfg(test)]
    PARSE_UNCACHED_CALLS.set(PARSE_UNCACHED_CALLS.get() + 1);
    let text = std::str::from_utf8(bytes).map_err(|e| ConfigError::Invalid(e.to_string()))?;
    let root: toml::Table = toml::from_str(text)
        .map_err(|e| ConfigError::Invalid(format!("{}: {e}", file_name(name))))?;
    split(name, root).map_err(|error| match error {
        ConfigError::Invalid(problem) => {
            ConfigError::Invalid(format!("{}: {problem}", file_name(name)))
        }
        error => error,
    })
}

fn parse(name: &str, bytes: &[u8]) -> Result<BTreeMap<String, Value>, ConfigError> {
    let hash = fnv1a(bytes);
    if let Some(hit) = PARSE_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|entry| entry.hash == hash && entry.name == name && entry.bytes.as_slice() == bytes)
        .map(|entry| entry.result.clone())
    {
        return hit;
    }
    let result = parse_uncached(name, bytes);
    let mut cache = PARSE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if !cache
        .iter()
        .any(|entry| entry.hash == hash && entry.name == name && entry.bytes.as_slice() == bytes)
    {
        if cache.len() >= PARSE_CACHE_LIMIT {
            cache.remove(0);
        }
        cache.push(CachedParse {
            name: name.to_owned(),
            hash,
            bytes: bytes.to_vec(),
            result: result.clone(),
        });
    }
    result
}

fn parse_namespace(
    name: &str,
    bytes: &[u8],
    namespace: &str,
) -> Result<Option<Value>, ConfigError> {
    let hash = fnv1a(bytes);
    if let Some(hit) = PARSE_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|entry| entry.hash == hash && entry.name == name && entry.bytes.as_slice() == bytes)
        .map(|entry| match &entry.result {
            Ok(parts) => Ok(parts.get(namespace).cloned()),
            Err(error) => Err(error.clone()),
        })
    {
        return hit;
    }
    Ok(parse(name, bytes)?.remove(namespace))
}

fn parse_workspace_config(
    name: &str,
    bytes: &[u8],
) -> Result<BTreeMap<String, Value>, ConfigError> {
    let namespaces = parse(name, bytes)?;
    if let Some(desks) = namespaces.get("desks") {
        crate::manager::check_desks(desks).map_err(ConfigError::Invalid)?;
    }
    Ok(namespaces)
}

fn held(name: &str) -> &'static [&'static str] {
    FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map_or(&[][..], |(_, held)| *held)
}

fn split(name: &str, mut root: toml::Table) -> Result<BTreeMap<String, Value>, ConfigError> {
    if let Some(version) = root.remove("version") {
        let version = version
            .as_integer()
            .ok_or_else(|| ConfigError::Invalid("version is not a number".into()))?;
        if version > i64::from(CONFIG_VERSION) {
            return Err(ConfigError::NewerVersion(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
    }
    normalize_names(name, &mut root)?;
    let held = held(name);
    let mut namespaces = BTreeMap::new();
    for secondary in held.iter().skip(1) {
        if let Some(value) = root.remove(*secondary) {
            let value =
                serde_json::to_value(value).map_err(|e| ConfigError::Invalid(e.to_string()))?;
            namespaces.insert((*secondary).to_owned(), value);
        }
    }
    if let Some(primary) = held.first()
        && !root.is_empty()
    {
        let mut value = if *primary == "leader" {
            super::leaders_file::from_file(root)
        } else {
            serde_json::to_value(root).map_err(|e| ConfigError::Invalid(e.to_string()))?
        };
        if *primary == "tiling" {
            super::leaders_file::workspace_shortcuts_from_file(&mut value);
        }
        namespaces.insert((*primary).to_owned(), value);
    }
    Ok(namespaces)
}

fn normalize_names(name: &str, root: &mut toml::Table) -> Result<(), ConfigError> {
    if name == "tiling"
        && let Some(workspaces) = root.remove("workspaces")
    {
        if root.contains_key("desks") {
            return Err(ConfigError::Invalid(
                "Use only one of `workspaces` and `desks`.".into(),
            ));
        }
        root.insert("desks".into(), workspaces);
    }
    super::workspace_names::read_aliases(name, root)
}

pub fn to_toml(value: &Value) -> Option<toml::Value> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => toml::Value::Integer(i),
            None => toml::Value::Float(n.as_f64().unwrap_or_default()),
        },
        Value::String(s) => toml::Value::String(s.clone()),
        Value::Array(values) => toml::Value::Array(values.iter().filter_map(to_toml).collect()),
        Value::Object(fields) => toml::Value::Table(
            fields
                .iter()
                .filter_map(|(k, v)| to_toml(v).map(|v| (k.clone(), v)))
                .collect(),
        ),
    })
}

fn join(
    name: &str,
    namespaces: &BTreeMap<String, Value>,
    existing: Option<&toml::Table>,
) -> Result<toml::Table, ConfigError> {
    let mut root = toml::Table::new();
    root.insert(
        "version".into(),
        toml::Value::Integer(CONFIG_VERSION.into()),
    );
    for (index, namespace) in held(name).iter().enumerate() {
        let Some(value) = namespaces.get(*namespace) else {
            continue;
        };
        let fields = if index == 0 && *namespace == "leader" {
            Some(super::leaders_file::to_file(value, existing))
        } else if index == 0 {
            let mut value = value.clone();
            if *namespace == "tiling" {
                super::leaders_file::workspace_shortcuts_to_file(&mut value);
            }
            match to_toml(&value) {
                Some(toml::Value::Table(fields)) => Some(fields),
                _ => None,
            }
        } else {
            None
        };
        match fields {
            Some(fields) => {
                for (key, field) in fields {
                    if key != "version" {
                        root.insert(key, field);
                    }
                }
            }
            None => {
                if let Some(value) = to_toml(value) {
                    root.insert((*namespace).to_owned(), value);
                }
            }
        }
    }
    normalize_names(name, &mut root)?;
    super::workspace_names::file_spelling(name, &mut root, existing);
    Ok(root)
}

fn validate_shortcut_edit(value: &Value, old_shortcuts: Option<&Value>) -> Result<(), ConfigError> {
    let config =
        crate::tiling::TilingConfig::from_namespace(Some(value)).map_err(ConfigError::Invalid)?;
    let old_direct = old_shortcuts.and_then(|shortcuts| shortcuts.get("direct"));
    for chord in config.shortcuts.direct.keys() {
        if old_direct.is_some_and(|direct| direct.get(chord).is_some()) {
            continue;
        }
        let key = crate::leader::shortcut::parse(chord).map_err(ConfigError::Invalid)?;
        if key.mods.is_empty() {
            return Err(ConfigError::Invalid(format!(
                "Direct shortcut {chord} needs a modifier."
            )));
        }
    }
    Ok(())
}

fn new_file(schema: &str) -> String {
    format!("#:schema {schema}\nversion = {CONFIG_VERSION}\n")
}

const INLINE_DEPTH: usize = 4;

const INLINE_KEYS: [&str; 3] = ["inner", "outer", "workspaceLayouts"];

pub fn render(
    name: &str,
    schema: &str,
    existing: Option<&str>,
    namespaces: &BTreeMap<String, Value>,
) -> Result<String, ConfigError> {
    let mut document = existing
        .and_then(|text| text.parse::<DocumentMut>().ok())
        .unwrap_or_else(|| {
            new_file(schema)
                .parse::<DocumentMut>()
                .expect("the new file template parses")
        });
    let before = existing.and_then(|text| toml::from_str::<toml::Table>(text).ok());
    merge_table(
        document.as_table_mut(),
        &join(name, namespaces, before.as_ref())?,
        1,
    );
    Ok(document_text(document, existing.unwrap_or_default()))
}

struct EscapeLineFeeds;

impl VisitMut for EscapeLineFeeds {
    fn visit_string_mut(&mut self, node: &mut Formatted<String>) {
        if !node.display_repr().replace("\r\n", "").contains('\n') {
            return;
        }
        let escaped = Value::from(node.value().as_str())
            .to_string()
            .replace('\u{7f}', "\\u007F");
        if let Ok(toml_edit::Value::String(mut line)) = escaped.parse() {
            *line.decor_mut() = node.decor().clone();
            *node = line;
        }
    }
}

fn document_text(mut document: DocumentMut, original: &str) -> String {
    let windows = original
        .split_once('\n')
        .is_some_and(|(first, _)| first.ends_with('\r'));
    if !windows {
        return document.to_string();
    }
    EscapeLineFeeds.visit_document_mut(&mut document);
    document
        .to_string()
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
}

fn merge_table(table: &mut Table, fields: &toml::Table, depth: usize) {
    let stale: Vec<String> = table
        .iter()
        .map(|(key, _)| key.to_owned())
        .filter(|key| !fields.contains_key(key))
        .collect();
    for key in stale {
        table.remove(&key);
    }
    for (key, value) in fields {
        match table.get_mut(key) {
            Some(Item::Table(old)) if !value.is_table() => {
                let (above, beside) = comments_of(old, value);
                let mut replacement = new_field(key, value, depth);
                if let (false, Item::Value(new)) = (beside.is_empty(), &mut replacement) {
                    new.decor_mut().set_suffix(format!(" {beside}"));
                }
                table.insert(key, replacement);
                if let Some(mut name) = table.key_mut(key) {
                    *name.leaf_decor_mut() = toml_edit::Decor::default();
                    *name.dotted_decor_mut() = toml_edit::Decor::default();
                    if !above.is_empty() {
                        name.leaf_decor_mut().set_prefix(above);
                    }
                }
            }
            Some(Item::Value(old))
                if value.is_table() && !old.is_inline_table() && !old.is_integer() =>
            {
                let beside = raw_text(old.decor().suffix()).trim_end().to_owned();
                let mut replacement = new_field(key, value, depth);
                if let Item::Value(new) = &mut replacement {
                    *new.decor_mut() = old.decor().clone();
                }
                if let (Item::Table(new), Some(mut name)) = (&mut replacement, table.key_mut(key)) {
                    let above = raw_text(name.leaf_decor().prefix()).trim_start_matches('\n');
                    new.decor_mut().set_prefix(format!("\n{above}"));
                    new.decor_mut().set_suffix(beside);
                    *name.leaf_decor_mut() = toml_edit::Decor::default();
                    *name.dotted_decor_mut() = toml_edit::Decor::default();
                }
                table[key] = replacement;
            }
            Some(item) => merge_item(item, value, depth),
            None => {
                table.insert(key, new_field(key, value, depth));
            }
        }
    }
}

fn comments_of(table: &Table, value: &toml::Value) -> (String, String) {
    let same = table.iter().find_map(|(key, item)| {
        (item_value(item).as_ref() == Some(value)).then(|| (table.key(key), item.as_value()))
    });
    let (key, kept) = same.unwrap_or_default();
    let above = [
        raw_text(table.decor().prefix()),
        raw_text(key.and_then(|key| key.leaf_decor().prefix())),
    ]
    .into_iter()
    .filter(|text| text.contains('#'))
    .map(|text| text.trim_start_matches('\n'))
    .collect();
    let beside = [
        raw_text(table.decor().suffix()),
        raw_text(kept.and_then(|kept| kept.decor().suffix())),
    ]
    .map(str::trim)
    .into_iter()
    .filter(|text| text.starts_with('#'))
    .collect::<Vec<_>>()
    .join(" ");
    (above, beside)
}

fn new_field(key: &str, value: &toml::Value, depth: usize) -> Item {
    if value.is_table() && INLINE_KEYS.contains(&key) {
        Item::Value(new_value(value))
    } else {
        new_item(value, depth)
    }
}

fn merge_item(item: &mut Item, value: &toml::Value, depth: usize) {
    match (item, value) {
        (Item::Table(table), toml::Value::Table(fields)) => merge_table(table, fields, depth + 1),
        (Item::ArrayOfTables(tables), toml::Value::Array(values))
            if !values.is_empty() && values.iter().all(toml::Value::is_table) =>
        {
            merge_tables(tables, values, depth + 1);
        }
        (Item::Value(old), value)
            if (value.is_table() && (old.is_inline_table() || old.is_integer()))
                || (value.is_array() && old.is_array()) =>
        {
            merge_value(old, value);
        }
        (item, value) => {
            if item_value(item).as_ref() == Some(value) {
                return;
            }
            let mut replacement = new_item(value, depth);
            if let (Item::Value(old), Item::Value(new)) = (&*item, &mut replacement) {
                *new.decor_mut() = old.decor().clone();
            }
            *item = replacement;
        }
    }
}

fn merge_value(old: &mut toml_edit::Value, value: &toml::Value) {
    if let (Some(table), toml::Value::Table(fields)) = (old.as_inline_table_mut(), value) {
        if merge_lines(table, fields) {
            return;
        }
        table.retain(|key, _| fields.contains_key(key));
        let closing = fields
            .keys()
            .any(|key| !table.contains_key(key))
            .then(|| table.iter_mut().last())
            .flatten()
            .and_then(|(_, last)| {
                let suffix = raw_text(last.decor().suffix()).to_owned();
                suffix.trim().is_empty().then(|| {
                    last.decor_mut().set_suffix("");
                    suffix
                })
            });
        for (key, field) in fields {
            if let Some(entry) = table.get_mut(key) {
                merge_value(entry, field);
            } else {
                table.insert(key, new_value(field));
            }
        }
        if let (Some(closing), Some((_, last))) = (closing, table.iter_mut().last()) {
            last.decor_mut().set_suffix(closing);
        }
    } else if let (Some(array), toml::Value::Array(values)) = (old.as_array_mut(), value) {
        merge_array(array, values);
    } else if plain_value(old).as_ref() != Some(value) {
        let mut replacement = new_value(value);
        *replacement.decor_mut() = old.decor().clone();
        *old = replacement;
    }
}

fn merge_lines(table: &mut toml_edit::InlineTable, fields: &toml::Table) -> bool {
    let same_keys =
        table.len() == fields.len() && table.iter().all(|(key, _)| fields.contains_key(key));
    let names: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();
    let prefix_of = |table: &toml_edit::InlineTable, name: &str| {
        raw_text(table.key(name).and_then(|key| key.leaf_decor().prefix())).to_owned()
    };
    let mut ending = String::new();
    if !table.trailing_comma()
        && let Some((_, last)) = table.iter().last()
    {
        ending.push_str(raw_text(last.decor().suffix()));
    }
    ending.push_str(raw_text(Some(table.trailing())));
    let line = names
        .iter()
        .map(|name| prefix_of(table, name))
        .chain([ending.clone()])
        .find(|text| text.contains('\n'));
    let dotted = table.iter().any(|(_, value)| {
        value
            .as_inline_table()
            .is_some_and(|table| table.is_dotted())
    });
    let Some(line) = line.filter(|_| !same_keys && !dotted && !names.is_empty()) else {
        return false;
    };
    let line = format!("\n{}", line.rsplit('\n').next().unwrap_or_default());
    let mut opening = String::new();
    let mut old: Vec<(toml_edit::Key, toml_edit::Value, String, String)> = Vec::new();
    for name in &names {
        let prefix = prefix_of(table, name);
        let (beside, lead) = rest_of_line(&prefix);
        old.last_mut()
            .map_or(&mut opening, |(.., beside)| beside)
            .push_str(beside);
        if let Some((key, value)) = table.remove_entry(name) {
            old.push((key, value, lead.to_owned(), String::new()));
        }
    }
    let (beside, closing) = rest_of_line(&ending);
    if let Some((_, last, _, comment)) = old.last_mut() {
        if !table.trailing_comma() {
            last.decor_mut().set_suffix("");
        }
        comment.push_str(beside);
    }
    let mut entries: Vec<_> = old
        .into_iter()
        .filter_map(|(key, mut value, lead, beside)| {
            merge_value(&mut value, fields.get(key.get())?);
            Some((key, value, lead, beside))
        })
        .collect();
    for (name, field) in fields.iter().filter(|(name, _)| !names.contains(name)) {
        let mut value = new_value(field);
        value.decor_mut().set_suffix("");
        let key = toml_edit::Key::new(name);
        entries.push((key, value, line.clone(), String::new()));
    }
    let comma = table.trailing_comma() && !entries.is_empty();
    let mut before = opening;
    for (mut key, value, lead, beside) in entries {
        let lead = if before.contains('#') && !lead.contains('\n') {
            &line
        } else {
            &lead
        };
        key.leaf_decor_mut().set_prefix(format!("{before}{lead}"));
        before = beside;
        table.insert_formatted(&key, value);
    }
    let line_end = if before.contains('#') && !closing.contains('\n') {
        "\n"
    } else {
        ""
    };
    table.set_trailing(format!("{before}{line_end}{closing}"));
    table.set_trailing_comma(comma);
    true
}

struct ArrayEntry {
    lead: String,
    value: toml_edit::Value,
    beside: String,
}

fn raw_text(raw: Option<&toml_edit::RawString>) -> &str {
    raw.and_then(toml_edit::RawString::as_str)
        .unwrap_or_default()
}

fn rest_of_line(text: &str) -> (&str, &str) {
    match text.find('\n') {
        Some(end) => text.split_at(end),
        None => ("", text),
    }
}

fn row_name(value: &toml::Value) -> Option<(&str, &toml::Value)> {
    let row = value.as_table()?;
    ["id", "name"]
        .into_iter()
        .find_map(|key| Some((key, row.get(key)?)))
}

fn match_entries(old: &[Option<toml::Value>], values: &[toml::Value]) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    let mut found = vec![None; values.len()];
    let mut pair = |same: &dyn Fn(usize, usize) -> bool| {
        for (new, found) in found.iter_mut().enumerate() {
            if found.is_none()
                && let Some(entry) = (0..old.len()).find(|&entry| !used[entry] && same(entry, new))
            {
                used[entry] = true;
                *found = Some(entry);
            }
        }
    };
    let equal = |entry: usize, new: usize| old[entry].as_ref() == Some(&values[new]);
    pair(&|entry, new| entry == new && equal(entry, new));
    pair(&equal);
    pair(&|entry, new| {
        row_name(&values[new])
            .is_some_and(|name| old[entry].as_ref().and_then(row_name) == Some(name))
    });
    if old.len() == values.len() {
        pair(&|entry, new| entry == new);
    }
    found
}

fn merge_array(array: &mut toml_edit::Array, values: &[toml::Value]) {
    let plain: Vec<_> = array.iter().map(plain_value).collect();
    let found = match_entries(&plain, values);
    if array.len() == values.len() && found.iter().enumerate().all(|(i, at)| *at == Some(i)) {
        for (entry, value) in array.iter_mut().zip(values) {
            merge_value(entry, value);
        }
        return;
    }
    let mut opening = String::new();
    let mut old: Vec<ArrayEntry> = Vec::new();
    for value in array.iter() {
        let prefix = raw_text(value.decor().prefix());
        let (beside, lead) = rest_of_line(prefix);
        old.last_mut()
            .map_or(&mut opening, |entry| &mut entry.beside)
            .push_str(beside);
        old.push(ArrayEntry {
            lead: lead.to_owned(),
            value: value.clone(),
            beside: String::new(),
        });
    }
    let mut ending = String::new();
    if let Some(last) = old.last_mut().filter(|_| !array.trailing_comma()) {
        ending.push_str(raw_text(last.value.decor().suffix()));
        last.value.decor_mut().set_suffix("");
    }
    ending.push_str(raw_text(Some(array.trailing())));
    let (beside, closing) = rest_of_line(&ending);
    old.last_mut()
        .map_or(&mut opening, |entry| &mut entry.beside)
        .push_str(beside);
    let first_lead = old.first().map(|entry| entry.lead.clone());
    let line = old
        .iter()
        .map(|entry| entry.lead.as_str())
        .chain([closing])
        .find(|lead| lead.contains('\n'))
        .map(|lead| {
            let indent = lead.rsplit('\n').next().unwrap_or_default();
            let indent = if old.is_empty() { "  " } else { indent };
            format!("\n{indent}")
        });
    let mut old: Vec<_> = old.into_iter().map(Some).collect();
    let mut entries: Vec<ArrayEntry> = Vec::new();
    for (value, at) in values.iter().zip(found) {
        let mut entry = match at.and_then(|at| old[at].take()) {
            Some(mut entry) => {
                merge_value(&mut entry.value, value);
                entry
            }
            None => ArrayEntry {
                lead: line.clone().unwrap_or_else(|| " ".to_owned()),
                value: new_value(value),
                beside: String::new(),
            },
        };
        if !entry.lead.contains('\n') {
            entry.lead = match (&line, entries.last()) {
                (Some(line), Some(last)) if last.beside.contains('#') => line.clone(),
                (_, None) => first_lead.clone().unwrap_or_default(),
                (_, Some(_)) if entry.lead.is_empty() => " ".to_owned(),
                _ => entry.lead,
            };
        }
        entries.push(entry);
    }
    let comma = array.trailing_comma() && !entries.is_empty();
    array.clear();
    let mut beside = opening;
    for mut entry in entries {
        entry
            .value
            .decor_mut()
            .set_prefix(format!("{beside}{}", entry.lead));
        beside = entry.beside;
        array.push_formatted(entry.value);
    }
    let line_end = if beside.contains('#') && !closing.contains('\n') {
        "\n"
    } else {
        ""
    };
    array.set_trailing(format!("{beside}{line_end}{closing}"));
    array.set_trailing_comma(comma);
}

fn merge_tables(tables: &mut ArrayOfTables, values: &[toml::Value], depth: usize) {
    let mut old: Vec<Option<Table>> = tables.iter().cloned().map(Some).collect();
    let mut merged = ArrayOfTables::new();
    let mut added = Vec::new();
    let mut previous = None;
    let mut reordered = false;
    let names: Vec<&toml::Value> = values
        .iter()
        .filter_map(|value| value.as_table()?.get("name"))
        .collect();
    let unchanged = unchanged_rows(tables, values);
    for (index, value) in values.iter().enumerate() {
        let Some(fields) = value.as_table() else {
            continue;
        };
        let found = if unchanged[index].is_some() {
            unchanged[index]
        } else if let Some(id) = fields.get("id") {
            old.iter()
                .position(|table| {
                    table
                        .as_ref()
                        .and_then(|t| t.get("id"))
                        .and_then(item_value)
                        .as_ref()
                        == Some(id)
                })
                .or_else(|| {
                    // A row that just gained an `id`, such as a renamed Workspace, keeps its
                    // table by name, or by place when its old name is gone.
                    let name = fields.get("name")?;
                    old.iter()
                        .position(|table| {
                            table.as_ref().is_some_and(|t| {
                                t.get("id").is_none() && name_of(t).as_ref() == Some(name)
                            })
                        })
                        .or_else(|| {
                            old.get(index)
                                .and_then(Option::as_ref)
                                .is_some_and(|t| {
                                    t.get("id").is_none()
                                        && name_of(t).is_some_and(|name| !names.contains(&&name))
                                })
                                .then_some(index)
                        })
                })
        } else if let (Some(platform), Some(displays)) =
            (fields.get("platform"), fields.get("displays"))
        {
            old.iter().position(|table| {
                table.as_ref().is_some_and(|t| {
                    let old_platform = t.get("platform").and_then(item_value);
                    let old_displays = t.get("displays").and_then(item_value);
                    let old_areas = t.get("displayWorkAreas").and_then(table_item_value);
                    old_platform.as_ref() == Some(platform)
                        && old_displays
                            .as_ref()
                            .and_then(super::workspace_names::display_set)
                            == super::workspace_names::display_set(displays)
                        && super::workspace_names::same_layout_areas(
                            old_areas.as_ref(),
                            fields.get("displayWorkAreas"),
                        )
                })
            })
        } else if let Some(name) = fields.get("name").filter(|name| {
            old.iter()
                .flatten()
                .any(|t| t.get("id").is_none() && name_of(t).as_ref() == Some(*name))
        }) {
            old.iter().position(|table| {
                table
                    .as_ref()
                    .is_some_and(|t| t.get("id").is_none() && name_of(t).as_ref() == Some(name))
            })
        } else {
            old.get(index)
                .and_then(Option::as_ref)
                .is_some_and(|t| {
                    t.get("id").is_none() && name_of(t).is_none_or(|name| !names.contains(&&name))
                })
                .then_some(index)
                .filter(|index| !unchanged.contains(&Some(*index)))
        };
        let mut table = match found.and_then(|i| old[i].take()) {
            Some(table) => {
                reordered |= previous.is_some_and(|p| p > found.unwrap_or(0));
                previous = found;
                table
            }
            None => new_table_entry(),
        };
        added.push(found.is_none());
        merge_table(&mut table, fields, depth);
        merged.push(table);
    }
    if reordered {
        for table in merged.iter_mut() {
            clear_positions(table);
        }
    } else {
        let mut next = None;
        let rows = merged.iter_mut().zip(added).collect::<Vec<_>>();
        for (table, added) in rows.into_iter().rev() {
            if added {
                table.set_position(next);
            } else {
                next = table.position();
            }
        }
    }
    *tables = merged;
}

fn unchanged_rows(tables: &ArrayOfTables, values: &[toml::Value]) -> Vec<Option<usize>> {
    let unnamed = |row: &toml::Table| {
        !["id", "name", "platform"]
            .iter()
            .any(|key| row.contains_key(*key))
    };
    if !values.iter().filter_map(toml::Value::as_table).any(unnamed) {
        return vec![None; values.len()];
    }
    let mut old: Vec<Option<toml::Table>> = tables.iter().map(table_value).collect();
    values
        .iter()
        .map(|value| {
            let row = value.as_table().filter(|row| unnamed(row))?;
            let found = old.iter().position(|table| table.as_ref() == Some(row))?;
            old[found] = None;
            Some(found)
        })
        .collect()
}

fn new_table_entry() -> Table {
    let mut table = Table::new();
    table.decor_mut().set_prefix("\n");
    table
}

fn name_of(table: &Table) -> Option<toml::Value> {
    table.get("name").and_then(item_value)
}

fn clear_positions(table: &mut Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        clear_item_positions(item);
    }
}

pub(super) fn clear_item_positions(item: &mut Item) {
    match item {
        Item::Table(table) => clear_positions(table),
        Item::ArrayOfTables(tables) => tables.iter_mut().for_each(clear_positions),
        _ => {}
    }
}

fn new_item(value: &toml::Value, depth: usize) -> Item {
    match value {
        toml::Value::Table(fields) if depth < INLINE_DEPTH => {
            let mut table = Table::new();
            for (key, field) in fields {
                table.insert(key, new_field(key, field, depth + 1));
            }
            Item::Table(table)
        }
        toml::Value::Array(values)
            if depth < INLINE_DEPTH
                && !values.is_empty()
                && values.iter().all(toml::Value::is_table) =>
        {
            let mut tables = ArrayOfTables::new();
            for value in values {
                if let Item::Table(table) = new_item(value, depth) {
                    tables.push(table);
                }
            }
            Item::ArrayOfTables(tables)
        }
        other => Item::Value(new_value(other)),
    }
}

fn new_value(value: &toml::Value) -> toml_edit::Value {
    match value {
        toml::Value::Boolean(b) => (*b).into(),
        toml::Value::Integer(i) => (*i).into(),
        toml::Value::Float(f) => (*f).into(),
        toml::Value::String(s) => s.as_str().into(),
        toml::Value::Datetime(d) => (*d).into(),
        toml::Value::Array(values) => {
            toml_edit::Value::Array(values.iter().map(new_value).collect())
        }
        toml::Value::Table(fields) => {
            let mut table = toml_edit::InlineTable::new();
            for (key, field) in fields {
                table.insert(key, new_value(field));
            }
            toml_edit::Value::InlineTable(table)
        }
    }
}

fn item_value(item: &Item) -> Option<toml::Value> {
    plain_value(item.as_value()?)
}

fn table_item_value(item: &Item) -> Option<toml::Value> {
    match item {
        Item::Table(table) => table_value(table).map(toml::Value::Table),
        Item::ArrayOfTables(tables) => tables
            .iter()
            .map(|table| table_value(table).map(toml::Value::Table))
            .collect::<Option<Vec<_>>>()
            .map(toml::Value::Array),
        item => item_value(item),
    }
}

fn table_value(table: &Table) -> Option<toml::Table> {
    table
        .iter()
        .map(|(key, value)| Some((key.to_owned(), table_item_value(value)?)))
        .collect()
}

fn plain_value(value: &toml_edit::Value) -> Option<toml::Value> {
    let mut value = value.clone();
    value.decor_mut().clear();
    let mut parsed: toml::Table = toml::from_str(&format!("x = {value}")).ok()?;
    parsed.remove("x")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (line, column)
}

pub(crate) fn check_value(namespace: &str, value: &Value) -> Result<(), String> {
    match namespace {
        "leader" => crate::leader::read_config(Some(value))?.validate(),
        "workspace" => crate::workspace::check_namespace(value),
        "tiling" => crate::tiling::TilingConfig::from_namespace(Some(value)).map(|_| ()),
        "desks" => crate::manager::check_desks(value),
        "settings" => super::settings::check_settings(value),
        _ => Ok(()),
    }
}

fn line_of(text: &str, word: &str) -> usize {
    let meaningful = |line: &str| {
        let line = line.trim_start();
        !line.is_empty() && !line.starts_with('#')
    };
    text.lines()
        .position(|line| meaningful(line) && line.contains(word))
        .or_else(|| text.lines().position(meaningful))
        .map_or(1, |index| index + 1)
}

fn quoted(message: &str) -> Option<&str> {
    if message.contains("missing field") {
        return None;
    }
    let start = message.find(['`', '"'])?;
    let quote = message[start..].chars().next()?;
    let rest = &message[start + 1..];
    let word = &rest[..rest.find(quote)?];
    (!word.trim().is_empty()).then_some(word)
}

#[derive(Default)]
struct Found {
    keys: Vec<usize>,
    values: Vec<usize>,
}

impl Found {
    fn key(&mut self, key: &toml_edit::Key, word: &str) {
        if key.get() == word {
            self.keys.extend(key.span().map(|span| span.start));
        }
    }

    fn table(&mut self, text: &str, table: &Table, word: &str) {
        for (name, _) in table.iter() {
            let Some((key, item)) = table.get_key_value(name) else {
                continue;
            };
            self.key(key, word);
            match item {
                Item::Table(inner) => self.table(text, inner, word),
                Item::ArrayOfTables(tables) => {
                    for inner in tables.iter() {
                        self.table(text, inner, word);
                    }
                }
                Item::Value(value) => self.value(text, value, word),
                Item::None => {}
            }
        }
    }

    fn value(&mut self, text: &str, value: &toml_edit::Value, word: &str) {
        match value {
            toml_edit::Value::Array(values) => {
                for inner in values.iter() {
                    self.value(text, inner, word);
                }
            }
            toml_edit::Value::InlineTable(table) => {
                for (name, _) in table.iter() {
                    let Some((key, item)) = table.get_key_value(name) else {
                        continue;
                    };
                    self.key(key, word);
                    if let Some(inner) = item.as_value() {
                        self.value(text, inner, word);
                    }
                }
            }
            toml_edit::Value::String(string) => {
                if string.value() == word {
                    self.values.extend(value.span().map(|span| span.start));
                }
            }
            _ => {
                if let Some(span) = value.span()
                    && text.get(span.clone()).is_some_and(|raw| raw.trim() == word)
                {
                    self.values.push(span.start);
                }
            }
        }
    }
}

fn locate(text: &str, within: &str, message: &str) -> Option<(usize, usize)> {
    let word = quoted(message)?;
    let document = toml_edit::Document::parse(text).ok()?;
    let mut found = Found::default();
    if within.is_empty() {
        found.table(text, document.as_table(), word);
    } else {
        match document.as_table().get(within)? {
            Item::Table(table) => found.table(text, table, word),
            Item::Value(value) => found.value(text, value, word),
            _ => {}
        }
    }
    let (first, second) = if message.contains("field `") {
        (found.keys, found.values)
    } else {
        (found.values, found.keys)
    };
    let starts = if first.is_empty() { second } else { first };
    starts
        .into_iter()
        .min()
        .map(|start| line_column(text, start))
}

fn problem(name: &str, bytes: &[u8]) -> String {
    let first = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| check_text(name, text).into_iter().next());
    match first {
        Some(error) => {
            let message = error
                .message
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            format!(
                "{} has a mistake on line {}, column {}: {}.",
                file_name(name),
                error.line,
                error.column,
                message.trim_end_matches('.')
            )
        }
        None => format!("{} cannot be read as text.", file_name(name)),
    }
}

pub fn check_text(name: &str, text: &str) -> Vec<TextError> {
    match toml::from_str::<toml::Table>(text) {
        Err(error) => {
            let (line, column) = error
                .span()
                .map_or((1, 1), |span| line_column(text, span.start));
            vec![TextError {
                line,
                column,
                message: error.message().trim().to_owned(),
            }]
        }
        Ok(root) => match split(name, root.clone()) {
            Ok(namespaces) => namespaces
                .iter()
                .filter_map(|(namespace, value)| {
                    check_value(namespace, value).err().map(|e| (namespace, e))
                })
                .map(|(namespace, message)| {
                    let within = if held(name).first() == Some(&namespace.as_str()) {
                        ""
                    } else if namespace == "desks" && root.contains_key("workspaces") {
                        "workspaces"
                    } else {
                        namespace
                    };
                    let (line, column) = locate(text, within, &message)
                        .unwrap_or_else(|| (line_of(text, within), 1));
                    TextError {
                        line,
                        column,
                        message,
                    }
                })
                .collect(),
            Err(error) => {
                let offset = text
                    .lines()
                    .scan(0, |start, line| {
                        let here = *start;
                        *start += line.len() + 1;
                        Some((here, line))
                    })
                    .find(|(_, line)| line.trim_start().starts_with("version"))
                    .map_or(0, |(start, _)| start);
                let (line, column) = line_column(text, offset);
                vec![TextError {
                    line,
                    column,
                    message: error.to_string(),
                }]
            }
        },
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

static WRITE_LOCK: Mutex<()> = Mutex::new(());

static LAST_WRITTEN: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

static HELD_UPGRADES: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

const NOT_UPGRADED: &str = "Nimble hasn't upgraded this configuration to the current format yet, so it saves nothing to it.";

pub(crate) fn hold_upgrade(folder: &Path, reason: Option<String>) {
    let mut held = HELD_UPGRADES.lock().unwrap_or_else(|p| p.into_inner());
    match reason {
        Some(reason) => held.insert(folder.to_path_buf(), reason),
        None => held.remove(folder),
    };
}

pub(crate) fn held_upgrade(folder: &Path) -> Option<String> {
    HELD_UPGRADES
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(folder)
        .cloned()
}

fn write_guard() -> MutexGuard<'static, ()> {
    WRITE_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// The same file is named through a linked folder in one place and by its real
/// path in another.
fn real_path(file: &Path) -> PathBuf {
    fs::canonicalize(file).unwrap_or_else(|_| {
        file.parent()
            .and_then(|folder| fs::canonicalize(folder).ok())
            .zip(file.file_name())
            .map_or_else(|| file.to_path_buf(), |(folder, name)| folder.join(name))
    })
}

pub fn note_seen(file: &Path, revision: &str) {
    LAST_WRITTEN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(real_path(file), revision.to_owned());
}

pub fn last_written(file: &Path) -> Option<String> {
    LAST_WRITTEN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&real_path(file))
        .cloned()
}
pub(super) static WRITE_GENERATION: AtomicU64 = AtomicU64::new(0);

pub(super) fn note_disk_change() {
    WRITE_GENERATION.fetch_add(1, Ordering::Release);
}

#[cfg(target_os = "macos")]
fn locked_in_finder(path: &Path) -> bool {
    use std::os::macos::fs::MetadataExt;
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.st_flags() & (libc::UF_IMMUTABLE | libc::SF_IMMUTABLE) != 0)
}

#[cfg(not(target_os = "macos"))]
fn locked_in_finder(_path: &Path) -> bool {
    false
}

fn read_only(target: &Path, label: &str) -> ConfigError {
    if locked_in_finder(target) {
        return ConfigError::ReadOnly(format!(
            "{label} is locked. Unlock it in Finder, then try again."
        ));
    }
    if let Some(folder) = target.parent().filter(|folder| locked_in_finder(folder)) {
        return ConfigError::ReadOnly(format!(
            "The folder {} is locked. Unlock it in Finder, then try again.",
            shown(folder)
        ));
    }
    ConfigError::ReadOnly(format!(
        "{label} can't be written. Check that it and its folder aren't read-only."
    ))
}

fn check_file_writable(target: &Path, label: &str) -> Result<(), ConfigError> {
    let Ok(metadata) = fs::metadata(target) else {
        return Ok(());
    };
    let refused = metadata.permissions().readonly()
        || (cfg!(unix) && fs::OpenOptions::new().write(true).open(target).is_err());
    if refused {
        Err(read_only(target, label))
    } else {
        Ok(())
    }
}

fn check_link_writable(path: &Path) -> Result<(), ConfigError> {
    check_file_writable(&resolve_link(path)?, &shown(path))
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    let resolved = resolve_link(path)?;
    let path = resolved.as_path();
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder).map_err(io)?;
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = folder.join(format!(
        ".{}.{}.{unique}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("nimble"),
        std::process::id()
    ));
    let written = fs::File::create(&temporary).and_then(|mut file| {
        #[cfg(unix)]
        if let Ok(replaced) = fs::metadata(path) {
            file.set_permissions(replaced.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()
    });
    let result = written
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|error| ConfigError::Io(format!("{}: {error}", shown(path))));
    if result.is_ok() {
        note_disk_change();
    } else {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn resolve_link(path: &Path) -> Result<PathBuf, ConfigError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::canonicalize(path).map_err(io),
        Ok(_) => Ok(path.to_path_buf()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path.to_path_buf()),
        Err(error) => Err(io(error)),
    }
}

pub fn home_folder() -> Option<PathBuf> {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.filter(|h| !h.is_empty()).map(PathBuf::from)
}

pub fn default_folder(home: &Path) -> PathBuf {
    home.join(".config").join("nimble")
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    folder: PathBuf,
    local: Option<PathBuf>,
}

type Loaded = (BTreeMap<String, Value>, Option<String>);
pub(crate) type Recovered = (Option<Value>, Option<String>);

impl ConfigStore {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            local: None,
        }
    }

    pub(crate) fn with_local(mut self, local: impl Into<PathBuf>) -> Self {
        self.local = Some(local.into());
        self
    }

    fn schema(&self, name: &str) -> String {
        let folder = self.local.as_deref().map(super::schemas::folder);
        super::schemas::reference(folder.as_deref(), name)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.folder.join(file_name(name))
    }

    fn present(&self, name: &str) -> Result<bool, ConfigError> {
        match fs::symlink_metadata(self.file(name)) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io(e)),
        }
    }

    pub fn bench_file(&self) -> Result<&'static str, ConfigError> {
        if self.present(LEGACY_BENCHES)? {
            if self.present(BENCHES)? {
                return Err(ConfigError::BenchFileConflict);
            }
            return Ok(LEGACY_BENCHES);
        }
        Ok(BENCHES)
    }

    fn active_files(
        benches: Option<&str>,
    ) -> impl Iterator<Item = (&'static str, &'static [&'static str])> + Clone {
        FILES
            .iter()
            .copied()
            .filter(move |(name, _)| !bench_file(name) || Some(*name) == benches)
    }

    fn benches_if_unambiguous(&self) -> Result<Option<&'static str>, ConfigError> {
        match self.bench_file() {
            Ok(name) => Ok(Some(name)),
            Err(ConfigError::BenchFileConflict) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn namespace_file(&self, namespace: &str) -> Result<&'static str, ConfigError> {
        match file_of(namespace) {
            Some(BENCHES) => self.bench_file(),
            Some(file) => Ok(file),
            None => Err(ConfigError::UnknownNamespace(namespace.into())),
        }
    }

    fn last_good(&self, name: &str) -> PathBuf {
        match &self.local {
            Some(local) => local
                .join("last-good")
                .join(format!(
                    "{:016x}",
                    fnv1a(self.folder.to_string_lossy().as_bytes())
                ))
                .join(last_good_name(name)),
            None => self.folder.join(last_good_name(name)),
        }
    }

    pub(crate) fn has_no_files(&self) -> bool {
        FILES
            .iter()
            .all(|(name, _)| matches!(self.present(name), Ok(false)))
    }

    pub fn is_new(&self) -> bool {
        self.has_no_files() && FILES.iter().all(|(name, _)| !self.last_good(name).exists())
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, ConfigError> {
        match fs::read(self.file(name)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !self.present(name)? => Ok(None),
            Err(e) => Err(io(e)),
        }
    }

    pub fn file_revision(&self, name: &str) -> Result<String, ConfigError> {
        match self.read(name) {
            Ok(bytes) => Ok(revision(bytes.as_deref())),
            Err(_) if self.present(name)? => Ok("unreadable".into()),
            Err(error) => Err(error),
        }
    }

    pub fn current_revision(&self) -> Result<String, ConfigError> {
        if self.uses_includes() {
            return Ok(self.include_revision());
        }
        let mut combined = String::new();
        for (name, _) in FILES {
            combined = with_revision_part(&combined, name, &self.file_revision(name)?);
        }
        Ok(combined)
    }

    fn load_file(&self, name: &str, refresh_backup: bool) -> Result<Loaded, ConfigError> {
        let bytes = self.read(name);
        let parsed = match &bytes {
            Ok(None) => return Ok((BTreeMap::new(), None)),
            Ok(Some(bytes)) => parse_workspace_config(name, bytes),
            Err(error) => Err(error.clone()),
        };
        match parsed {
            Ok(namespaces) => {
                if let (true, Ok(Some(bytes))) = (refresh_backup, bytes) {
                    let _ = write_atomic(&self.last_good(name), &bytes);
                }
                Ok((namespaces, None))
            }
            Err(ConfigError::NewerVersion(v)) => Err(ConfigError::NewerVersion(v)),
            Err(error) => {
                let backup = fs::read(self.last_good(name)).map_err(|_| error.clone())?;
                let namespaces =
                    parse_workspace_config(name, &backup).map_err(|_| error.clone())?;
                let message = match bytes {
                    Ok(Some(bytes)) => problem(name, &bytes),
                    _ => format!("{} could not be read. {error}", file_name(name)),
                };
                Ok((namespaces, Some(message)))
            }
        }
    }

    pub fn load(&self) -> Result<ConfigSnapshot, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return self.include_snapshot(true).map(|snapshot| ConfigSnapshot {
                upgrade_error: held_upgrade(&self.folder),
                ..snapshot
            });
        }
        let upgrade_error = held_upgrade(&self.folder);
        let revision = self.current_revision()?;
        let mut document = ConfigDocument::default();
        let mut recovered = Vec::new();
        let benches = self.benches_if_unambiguous()?;
        for (name, _) in Self::active_files(benches) {
            let (namespaces, recovered_from) = self.load_file(name, upgrade_error.is_none())?;
            document.namespaces.extend(namespaces);
            recovered.extend(recovered_from);
        }
        Ok(ConfigSnapshot {
            folder: self.folder.display().to_string(),
            revision,
            document,
            recovered_from: (!recovered.is_empty()).then(|| recovered.join(" ")),
            bench_error: benches
                .is_none()
                .then(|| ConfigError::BenchFileConflict.to_string()),
            upgrade_error,
        })
    }

    pub(crate) fn problem_with(&self, namespaces: &[&str]) -> Result<Option<String>, ConfigError> {
        if let Some(reason) = held_upgrade(&self.folder) {
            return Ok(Some(reason));
        }
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return Ok(self.include_snapshot(false)?.recovered_from);
        }
        let mut files = Vec::new();
        let mut problems = Vec::new();
        for namespace in namespaces {
            match self.namespace_file(namespace) {
                Ok(file) if !files.contains(&file) => files.push(file),
                Ok(_) => {}
                Err(error @ ConfigError::BenchFileConflict) => problems.push(error.to_string()),
                Err(error) => return Err(error),
            }
        }
        for file in files {
            problems.extend(self.load_file(file, false)?.1);
        }
        Ok((!problems.is_empty()).then(|| problems.join(" ")))
    }

    pub fn peek(&self) -> Result<ConfigDocument, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return Ok(ConfigDocument {
                namespaces: self.included().1?,
                ..ConfigDocument::default()
            });
        }
        let mut document = ConfigDocument::default();
        for (name, _) in Self::active_files(self.benches_if_unambiguous()?) {
            if let Some(bytes) = self.read(name)? {
                document.namespaces.extend(parse(name, &bytes)?);
            }
        }
        Ok(document)
    }

    pub fn peek_namespace(&self, namespace: &str) -> Result<Option<Value>, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return self.included_namespace(namespace);
        }
        let file = self.namespace_file(namespace)?;
        Ok(match self.read(file)? {
            None => None,
            Some(bytes) => parse_namespace(file, &bytes, namespace)?,
        })
    }

    pub fn read_namespace(&self, namespace: &str) -> Result<Option<Value>, ConfigError> {
        Ok(self.namespace_or_last_good(namespace, false)?.0)
    }

    pub fn reread_namespace(&self, namespace: &str) -> Result<Option<Value>, ConfigError> {
        Ok(self.namespace_or_last_good(namespace, true)?.0)
    }

    pub(crate) fn recover_namespace(&self, namespace: &str) -> Result<Recovered, ConfigError> {
        self.namespace_or_last_good(namespace, false)
    }

    fn namespace_or_last_good(
        &self,
        namespace: &str,
        trust_unchanged: bool,
    ) -> Result<Recovered, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return self.read_included_namespace(namespace, trust_unchanged);
        }
        let file = self.namespace_file(namespace)?;
        let (mut namespaces, recovered_from) = self.load_file(file, false)?;
        Ok((namespaces.remove(namespace), recovered_from))
    }

    pub fn modify_namespace(
        &self,
        namespace: &str,
        change: impl FnOnce(&mut Option<Value>),
    ) -> Result<String, ConfigError> {
        check_namespace(namespace)?;
        self.modify_namespaces(|namespaces| {
            let mut value = namespaces.remove(namespace);
            change(&mut value);
            if let Some(value) = value {
                namespaces.insert(namespace.to_owned(), value);
            }
        })
    }

    pub(crate) fn modify_namespaces(
        &self,
        change: impl FnOnce(&mut BTreeMap<String, Value>),
    ) -> Result<String, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        self.check_upgraded()?;
        self.include_edit(
            None,
            &[],
            self.local.as_deref(),
            |namespaces| {
                change(namespaces);
                Ok(())
            },
            || Ok(None),
        )
    }

    #[cfg(test)]
    pub(crate) fn upgraded(self) -> Self {
        self.upgrade_configuration()
            .expect("the test configuration upgrades");
        self
    }

    pub(crate) fn check_upgraded(&self) -> Result<(), ConfigError> {
        if let Some(reason) = held_upgrade(&self.folder) {
            return Err(ConfigError::NotUpgraded(reason));
        }
        if self.uses_includes() {
            Ok(())
        } else {
            Err(ConfigError::NotUpgraded(NOT_UPGRADED.into()))
        }
    }

    fn writable(&self, name: &str) -> Result<BTreeMap<String, Value>, ConfigError> {
        let Some(bytes) = self.read(name)? else {
            return Ok(BTreeMap::new());
        };
        parse(name, &bytes).map_err(|error| match error {
            ConfigError::NewerVersion(v) => ConfigError::NewerVersion(v),
            _ => ConfigError::Broken(problem(name, &bytes)),
        })
    }

    pub fn save(&self, document: &ConfigDocument, based_on: &str) -> Result<String, ConfigError> {
        for name in document.namespaces.keys() {
            check_namespace(name)?;
        }
        let _guard = write_guard();
        self.check_workspace_edit()?;
        self.check_upgraded()?;
        self.include_edit(
            Some(based_on),
            &[],
            self.local.as_deref(),
            |namespaces| {
                *namespaces = document.namespaces.clone();
                Ok(())
            },
            || Ok(None),
        )
    }

    pub fn save_namespace(
        &self,
        name: &str,
        value: Value,
        based_on: &str,
    ) -> Result<String, ConfigError> {
        self.update_namespace(name, based_on, |_| Ok(value))
    }

    pub fn save_tiling_with_leader_revision(
        &self,
        value: Value,
        based_on: &str,
    ) -> Result<String, ConfigError> {
        self.update_namespace_with_related("tiling", based_on, &["leaders"], |_| Ok(value), |_| {})
    }

    pub fn update_namespace(
        &self,
        name: &str,
        based_on: &str,
        update: impl FnOnce(Option<Value>) -> Result<Value, ConfigError>,
    ) -> Result<String, ConfigError> {
        self.update_namespace_with_related(name, based_on, &[], update, |_| {})
    }

    pub fn update_namespace_and(
        &self,
        name: &str,
        based_on: &str,
        update: impl FnOnce(Option<Value>) -> Result<Value, ConfigError>,
        follow: impl FnOnce(&mut BTreeMap<String, Value>),
    ) -> Result<String, ConfigError> {
        self.update_namespace_with_related(name, based_on, &[], update, follow)
    }

    fn update_namespace_with_related(
        &self,
        name: &str,
        based_on: &str,
        extra: &[&str],
        update: impl FnOnce(Option<Value>) -> Result<Value, ConfigError>,
        follow: impl FnOnce(&mut BTreeMap<String, Value>),
    ) -> Result<String, ConfigError> {
        check_namespace(name)?;
        let _guard = write_guard();
        self.check_workspace_edit()?;
        self.check_upgraded()?;
        let file = file_of(name).ok_or_else(|| ConfigError::UnknownNamespace(name.into()))?;
        let related = [file]
            .into_iter()
            .chain(extra.iter().copied())
            .collect::<Vec<_>>();
        self.include_edit(
            Some(based_on),
            &related,
            self.local.as_deref(),
            |namespaces| {
                let old = namespaces.remove(name);
                let shortcuts = (name == "tiling")
                    .then(|| old.as_ref().and_then(|old| old.get("shortcuts")).cloned())
                    .flatten();
                let value = update(old)?;
                if name == "tiling" && shortcuts.as_ref() != value.get("shortcuts") {
                    validate_shortcut_edit(&value, shortcuts.as_ref())?;
                }
                namespaces.insert(name.into(), value);
                follow(namespaces);
                Ok(())
            },
            || Ok(None),
        )
    }

    fn files(&self) -> Result<BTreeMap<&'static str, Vec<u8>>, ConfigError> {
        let mut files = BTreeMap::new();
        for (name, _) in Self::active_files(Some(self.bench_file()?)) {
            if let Some(bytes) = self.read(name)? {
                files.insert(name, bytes);
            }
        }
        Ok(files)
    }

    pub fn export(&self, path: &Path) -> Result<(), ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return self.export_includes(path);
        }
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut archive = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, bytes) in self.files()? {
                archive
                    .start_file(file_name(name), options)
                    .map_err(|e| ConfigError::Io(e.to_string()))?;
                archive.write_all(&bytes).map_err(io)?;
            }
            archive
                .finish()
                .map_err(|e| ConfigError::Io(e.to_string()))?;
        }
        write_atomic(path, &buffer.into_inner())
    }

    pub fn import(&self, path: &Path, based_on: &str) -> Result<String, ConfigError> {
        self.check_upgraded()?;
        if let Some(revision) = self.bundled_import(path, based_on)? {
            return Ok(revision);
        }
        let file = fs::File::open(path).map_err(io)?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| ConfigError::Invalid(format!("The file is not a zip: {e}")))?;
        let mut files = BTreeMap::new();
        for (name, _) in FILES {
            if let Some(bytes) = includes::read_zip(&mut archive, &file_name(name))? {
                files.insert(*name, bytes);
            }
        }
        self.replace_files(&files, based_on)
    }

    pub fn import_folder(&self, folder: &Path, based_on: &str) -> Result<String, ConfigError> {
        self.check_upgraded()?;
        if let Some(revision) = self.import_included_folder(folder, based_on)? {
            return Ok(revision);
        }
        let files = ConfigStore::new(folder).files()?;
        self.replace_files(&files, based_on)
    }

    fn replace_files(
        &self,
        files: &BTreeMap<&'static str, Vec<u8>>,
        based_on: &str,
    ) -> Result<String, ConfigError> {
        if files.is_empty() {
            return Err(nothing_to_import());
        }
        if files.contains_key(BENCHES) && files.contains_key(LEGACY_BENCHES) {
            return Err(ConfigError::BenchFileConflict);
        }
        for (name, bytes) in files {
            parse(name, bytes)?;
        }
        self.replace_with_legacy_bundle(files, based_on)
    }

    pub fn is_link(&self, name: &str) -> bool {
        fs::symlink_metadata(self.file(name)).is_ok_and(|m| m.file_type().is_symlink())
    }

    fn copy_themes(&self, target: &Self) -> Result<(), ConfigError> {
        let to = bar_presets::folder(&target.folder);
        for file in bar_presets::files(&self.folder) {
            let Some(name) = file.file_name() else {
                continue;
            };
            let copy = to.join(name);
            if fs::symlink_metadata(&copy).is_err() {
                write_atomic(&copy, &fs::read(&file).map_err(io)?)?;
            }
        }
        Ok(())
    }

    pub fn relocate(&self, to: &Path) -> Result<ConfigStore, ConfigError> {
        let target = ConfigStore {
            folder: to.to_path_buf(),
            local: self.local.clone(),
        };
        let _guard = write_guard();
        self.check_workspace_edit()?;
        target.check_root_arrived()?;
        let copied = target.has_no_files();
        let finish = |target: Self, included: Option<PathBuf>| {
            if copied && let Err(error) = self.copy_themes(&target) {
                for (name, _) in FILES {
                    let _ = fs::remove_file(target.file(name));
                }
                if let Some(folder) = included {
                    let _ = fs::remove_dir_all(folder);
                }
                note_disk_change();
                return Err(error);
            }
            Ok(target)
        };
        if self.deleted() && target.has_no_files() {
            self.write_last_good_into(&target)?;
            let target = finish(target, None)?;
            note_restored(&target.folder);
            drop(_guard);
            target.load()?;
            return Ok(target);
        }
        if self.uses_includes() || (target.uses_includes() && !target.has_no_files()) {
            let included = if self.uses_includes() {
                self.relocate_included(&target)?
            } else {
                None
            };
            let target = finish(target, included)?;
            drop(_guard);
            target.load()?;
            return Ok(target);
        }
        let from = Self::active_files(Some(self.bench_file()?));
        let target_benches = target.bench_file()?;
        if target.has_no_files() {
            target.forget_last_good();
        }
        for (name, _) in from {
            if (bench_file(name) && target.present(target_benches)?) || target.present(name)? {
                continue;
            }
            if let Some(bytes) = self.read(name)? {
                write_atomic(&target.file(name), &bytes)?;
            }
        }
        let target = finish(target, None)?;
        drop(_guard);
        target.load()?;
        Ok(target)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct WorkspaceWrite {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct WorkspaceIntent {
    folder: PathBuf,
    writes: Vec<WorkspaceWrite>,
}

const WORKSPACE_EDITS: &str = "workspace-edit.json";
const RECOVERY_JOURNAL: &str = "desk-recovery.json";

static EDIT_NOTICE: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn workspace_edit_notice() -> Option<String> {
    EDIT_NOTICE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
}

static RESTORED: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

pub(crate) fn note_restored(folder: &Path) {
    let notice = format!(
        "Your configuration files were gone, so Nimble wrote your last working configuration to {}. It is one file, without your comments.",
        shown(&folder.join(file_name("settings")))
    );
    RESTORED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(folder.to_path_buf(), notice);
}

pub(crate) fn restored_notice(folder: &Path) -> Option<String> {
    RESTORED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(folder)
        .cloned()
}

fn set_edit_notice(notice: Option<String>) {
    *EDIT_NOTICE.lock().unwrap_or_else(|p| p.into_inner()) = notice;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Replay {
    Finish,
    Undo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    Before,
    After,
    Outside,
}

#[cfg(test)]
thread_local! {
    static WRITE_FAULTS: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn fail_durable_writes(faults: Option<(usize, usize)>) {
    WRITE_FAULTS.with(|cell| cell.set(faults));
}

#[cfg(test)]
fn write_fault() -> bool {
    WRITE_FAULTS.with(|cell| match cell.get() {
        None | Some((0, 0)) => {
            cell.set(None);
            false
        }
        Some((0, failures)) => {
            cell.set(Some((0, failures - 1)));
            true
        }
        Some((allowed, failures)) => {
            cell.set(Some((allowed - 1, failures)));
            false
        }
    })
}

impl WorkspaceWrite {
    fn label(&self) -> String {
        if let Some(path) = &self.path {
            shown(path)
        } else if self.name == RECOVERY_JOURNAL {
            "The parked-window record".into()
        } else {
            file_name(&self.name)
        }
    }
}

impl ConfigStore {
    pub(crate) fn has_workspace_edit(&self) -> bool {
        self.local
            .as_ref()
            .is_some_and(|local| fs::symlink_metadata(local.join(WORKSPACE_EDITS)).is_ok())
    }

    fn check_workspace_edit(&self) -> Result<(), ConfigError> {
        let Some(local) = &self.local else {
            return Ok(());
        };
        if !self.has_workspace_edit() {
            return Ok(());
        }
        let notice = settle_workspace_edit(local, Replay::Undo)?;
        if notice.is_some() {
            set_edit_notice(notice);
        }
        Ok(())
    }

    pub(crate) fn recover_workspace_edit(&self) -> Result<Option<String>, ConfigError> {
        let Some(local) = &self.local else {
            return Ok(None);
        };
        let _guard = write_guard();
        let notice = settle_workspace_edit(local, Replay::Finish)?;
        if notice.is_some() {
            set_edit_notice(notice.clone());
        }
        Ok(notice)
    }

    fn workspace_path(&self, write: &WorkspaceWrite, data: &Path) -> Result<PathBuf, ConfigError> {
        if let Some(path) = &write.path {
            return Ok(path.clone());
        }
        let name = &write.name;
        if name == RECOVERY_JOURNAL {
            return Ok(data.join(RECOVERY_JOURNAL));
        }
        check_file(name)?;
        Ok(self.file(name))
    }

    fn found(&self, write: &WorkspaceWrite, data: &Path) -> Holds {
        match self
            .workspace_path(write, data)
            .and_then(|path| read_optional(&path))
        {
            Ok(current) if current == write.before => Holds::Before,
            Ok(Some(current)) if current == write.after => Holds::After,
            _ => Holds::Outside,
        }
    }

    fn finish_workspace_edit(
        &self,
        data: &Path,
        writes: &[WorkspaceWrite],
        mut after_write: impl FnMut() -> Result<(), ConfigError>,
    ) -> Result<(), ConfigError> {
        for write in writes {
            let path = self.workspace_path(write, data)?;
            let current = read_optional(&path)?;
            if current.as_deref() == Some(write.after.as_slice()) {
                continue;
            }
            if current != write.before {
                return Err(ConfigError::Conflict {
                    on_disk: revision(current.as_deref()),
                });
            }
            note_seen(&path, &revision(Some(&write.after)));
            write_durable(&path, &write.after)?;
            after_write()?;
        }
        for write in writes
            .iter()
            .filter(|write| write.path.is_none() && write.name != RECOVERY_JOURNAL)
        {
            let _ = write_atomic(&self.last_good(&write.name), &write.after);
        }
        Ok(())
    }

    fn undo_workspace_edit(
        &self,
        data: &Path,
        writes: &[WorkspaceWrite],
    ) -> Result<(), ConfigError> {
        let mut failure = None;
        for write in writes {
            if self.found(write, data) != Holds::After {
                continue;
            }
            let path = self.workspace_path(write, data)?;
            let result = match &write.before {
                Some(before) => {
                    note_seen(&path, &revision(Some(before)));
                    write_durable(&path, before).map(|()| {
                        if write.path.is_none() && write.name != RECOVERY_JOURNAL {
                            let _ = write_atomic(&self.last_good(&write.name), before);
                        }
                    })
                }
                None => {
                    note_seen(&path, &revision(None));
                    let removed = fs::remove_file(&path).map_err(io);
                    if removed.is_ok() {
                        note_disk_change();
                    }
                    removed
                }
            };
            if let Err(error) = result {
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    fn check_writable(&self, data: &Path, writes: &[WorkspaceWrite]) -> Result<(), ConfigError> {
        for write in writes {
            let target = resolve_link(&self.workspace_path(write, data)?)?;
            let label = write.label();
            let refused = || read_only(&target, &label);
            check_file_writable(&target, &label)?;
            let folder = target.parent().unwrap_or(Path::new("."));
            fs::create_dir_all(folder).map_err(|_| refused())?;
            let probe = folder.join(format!(
                ".{}.{}.{}.probe",
                target
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("nimble"),
                std::process::id(),
                TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&probe)
                .map_err(|_| refused())?;
            let _ = fs::remove_file(&probe);
        }
        Ok(())
    }

    pub(crate) fn edit_workspaces(
        &self,
        based_on: &str,
        related: &[&str],
        data: &Path,
        edit: impl FnOnce(&mut BTreeMap<String, Value>) -> Result<(), ConfigError>,
        prepare: impl FnOnce() -> Result<Option<Vec<u8>>, ConfigError>,
    ) -> Result<String, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        self.check_upgraded()?;
        let files = related
            .iter()
            .filter_map(|namespace| file_of(namespace))
            .collect::<Vec<_>>();
        let revision = self.include_edit(Some(based_on), &files, Some(data), edit, prepare)?;
        RESTORED
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.folder);
        Ok(revision)
    }

    pub(crate) fn seed_earlier_workspaces(
        &self,
        data: &Path,
        edit: impl FnOnce(&mut BTreeMap<String, Value>) -> Result<(), ConfigError>,
    ) -> Result<String, ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        let on_disk = self.current_revision()?;
        if self.uses_includes() {
            return Ok(on_disk);
        }
        self.check_root_arrived()?;
        let name = "tiling";
        let before = self.writable(name)?;
        let mut after = before.clone();
        edit(&mut after)?;
        if held(name)
            .iter()
            .all(|key| before.get(*key) == after.get(*key))
        {
            return Ok(on_disk);
        }
        let old = self.read(name)?;
        let existing = old
            .clone()
            .map(String::from_utf8)
            .transpose()
            .map_err(|error| ConfigError::Invalid(error.to_string()))?
            .map(|text| align_workspace_tables(text, after.get("desks")));
        let text = render(name, &self.schema(name), existing.as_deref(), &after)?;
        resolve_link(&self.file(name))?;
        let writes = vec![WorkspaceWrite {
            name: name.into(),
            path: None,
            before: old,
            after: text.into_bytes(),
        }];
        if self.current_revision()? != on_disk {
            return Err(ConfigError::Conflict {
                on_disk: self.current_revision()?,
            });
        }
        self.check_writable(data, &writes)?;
        let intent = WorkspaceIntent {
            folder: self.folder.clone(),
            writes,
        };
        if let Err(error) = self.commit_workspace_edit(data, &intent, || Ok(())) {
            let _ = settle_workspace_edit(data, Replay::Undo);
            return Err(error);
        }
        set_edit_notice(None);
        self.current_revision()
    }

    fn commit_workspace_edit(
        &self,
        data: &Path,
        intent: &WorkspaceIntent,
        after_write: impl FnMut() -> Result<(), ConfigError>,
    ) -> Result<(), ConfigError> {
        let record =
            serde_json::to_vec(intent).map_err(|error| ConfigError::Invalid(error.to_string()))?;
        write_durable(&data.join(WORKSPACE_EDITS), &record)?;
        self.finish_workspace_edit(data, &intent.writes, after_write)?;
        fs::remove_file(data.join(WORKSPACE_EDITS)).map_err(io)
    }
}

fn settle_workspace_edit(local: &Path, replay: Replay) -> Result<Option<String>, ConfigError> {
    let record = local.join(WORKSPACE_EDITS);
    let bytes = match fs::read(&record) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io(error)),
    };
    let Ok(intent) = serde_json::from_slice::<WorkspaceIntent>(&bytes) else {
        fs::remove_file(&record).map_err(io)?;
        return Ok(Some(
            "Nimble set aside an unreadable record of an unfinished Workspace edit. Check your Workspaces."
                .into(),
        ));
    };
    let store = ConfigStore::new(&intent.folder);
    let found: Vec<_> = intent
        .writes
        .iter()
        .map(|write| store.found(write, local))
        .collect();
    let outside: Vec<_> = intent
        .writes
        .iter()
        .zip(&found)
        .filter(|(write, found)| **found == Holds::Outside && write.name != RECOVERY_JOURNAL)
        .map(|(write, _)| write.label())
        .collect();
    let notice = if found.iter().all(|found| *found == Holds::Before) {
        None
    } else if !outside.is_empty() {
        store.undo_workspace_edit(local, &intent.writes)?;
        Some(format!(
            "{} changed outside Nimble before a Workspace edit finished. Nimble kept that change and undid the rest of the edit. Check your Workspaces.",
            outside.join(", ")
        ))
    } else if replay == Replay::Finish && !found.contains(&Holds::Outside) {
        match store.finish_workspace_edit(local, &intent.writes, || Ok(())) {
            Ok(()) => None,
            Err(error) => {
                store.undo_workspace_edit(local, &intent.writes)?;
                Some(format!(
                    "Nimble could not finish an interrupted Workspace edit, so it undid it. {error}"
                ))
            }
        }
    } else {
        store.undo_workspace_edit(local, &intent.writes)?;
        Some("Nimble undid a Workspace edit that could not finish.".into())
    };
    fs::remove_file(&record).map_err(io)?;
    Ok(notice)
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, ConfigError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound
                && matches!(fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound) =>
        {
            Ok(None)
        }
        Err(error) => Err(io(error)),
    }
}

fn write_durable(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    #[cfg(test)]
    if write_fault() {
        return Err(ConfigError::Io("simulated write failure".into()));
    }
    let target = resolve_link(path)?;
    write_atomic(path, bytes)?;
    #[cfg(unix)]
    if let Some(folder) = target.parent() {
        fs::File::open(folder)
            .and_then(|directory| directory.sync_all())
            .map_err(io)?;
    }
    #[cfg(not(unix))]
    let _ = target;
    Ok(())
}

fn align_workspace_tables(text: String, desks: Option<&Value>) -> String {
    let Some(named) = desks.and_then(|desks| desks["named"].as_array()) else {
        return text;
    };
    let Ok(mut doc) = text.parse::<DocumentMut>() else {
        return text;
    };
    let key = if doc.contains_key("workspaces") {
        "workspaces"
    } else {
        "desks"
    };
    let Some(item) = doc.get_mut(key).and_then(|desks| desks.get_mut("named")) else {
        return text;
    };
    let old_name = |row: &Value| row["name"].as_str().unwrap_or_default().to_owned();
    if let Some(tables) = item.as_array_of_tables_mut() {
        let mut rows = BTreeMap::new();
        for table in tables.iter() {
            if let Some(name) = table.get("name").and_then(Item::as_str) {
                rows.insert(name, table.clone());
            }
        }
        let entries = named
            .iter()
            .map(|row| {
                rows.remove(old_name(row).as_str())
                    .unwrap_or_else(new_table_entry)
            })
            .collect::<Vec<_>>();
        *tables = place_workspace_tables(entries);
        return if named.is_empty() {
            *item = toml_edit::value(toml_edit::Array::new());
            document_text(doc, &text)
        } else {
            let values = to_toml(&Value::Array(named.clone())).expect("named rows are TOML");
            merge_item(item, &values, 2);
            document_text(doc, &text)
        };
    }
    if let Some(array) = item.as_array_mut() {
        let mut rows = BTreeMap::new();
        for entry in array.iter() {
            if let Some(name) = entry
                .as_inline_table()
                .and_then(|table| table.get("name"))
                .and_then(toml_edit::Value::as_str)
            {
                rows.insert(name.to_owned(), entry.clone());
            }
        }
        array.clear();
        for row in named {
            let fields = to_toml(row).expect("a named row is TOML");
            if let Some(mut entry) = rows.remove(&old_name(row)) {
                merge_value(&mut entry, &fields);
                array.push_formatted(entry);
            } else {
                array.push(new_value(&fields));
            }
        }
        return document_text(doc, &text);
    }
    text
}

fn place_workspace_tables(mut entries: Vec<Table>) -> ArrayOfTables {
    let mut positions: Vec<_> = entries.iter().filter_map(Table::position).collect();
    if !positions.is_sorted() {
        positions.sort_unstable();
        for (table, position) in entries
            .iter_mut()
            .filter(|table| table.position().is_some())
            .zip(positions.iter().copied())
        {
            clear_positions(table);
            table.set_position(Some(position));
        }
    }

    let mut previous = positions.first().copied();
    let mut result = ArrayOfTables::new();
    for mut table in entries {
        if table.position().is_some() {
            previous = last_table_position(&table);
        } else {
            table.set_position(previous);
        }
        result.push(table);
    }
    result
}

fn last_table_position(table: &Table) -> Option<isize> {
    table.iter().fold(table.position(), |position, (_, item)| {
        let child = match item {
            Item::Table(table) => last_table_position(table),
            Item::ArrayOfTables(tables) => tables.iter().filter_map(last_table_position).max(),
            _ => None,
        };
        position.max(child)
    })
}

pub const LOCATION_FILE: &str = "config-location.json";

#[derive(Debug, Serialize, Deserialize)]
struct Location {
    folder: PathBuf,
}

pub fn read_location(app_config: &Path, default: &Path) -> PathBuf {
    fs::read(app_config.join(LOCATION_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Location>(&b).ok())
        .map_or_else(|| default.to_path_buf(), |l| l.folder)
}

pub fn write_location(app_config: &Path, folder: &Path) -> Result<(), ConfigError> {
    let bytes = serde_json::to_vec(&Location {
        folder: folder.to_path_buf(),
    })
    .map_err(|e| ConfigError::Invalid(e.to_string()))?;
    write_atomic(&app_config.join(LOCATION_FILE), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list_after(text: &str, values: Value) -> String {
        let mut document = text.parse::<DocumentMut>().unwrap();
        let fields = to_toml(&json!({ "list": values })).unwrap();
        merge_table(document.as_table_mut(), fields.as_table().unwrap(), 1);
        let written = document.to_string();
        assert_eq!(
            toml::from_str::<toml::Table>(&written).unwrap(),
            *fields.as_table().unwrap(),
            "{written}"
        );
        written
    }

    #[test]
    fn an_inline_table_over_several_lines_keeps_each_comment_beside_its_entry() {
        let merged = |text: &str, fields: &str| {
            let mut doc = text.parse::<DocumentMut>().unwrap();
            merge_table(doc.as_table_mut(), &fields.parse().unwrap(), 1);
            let saved = doc.to_string();
            assert_eq!(
                saved.parse::<toml::Table>().unwrap(),
                fields.parse().unwrap()
            );
            saved
        };
        for comma in ["", ","] {
            let text = format!("a = {{ # all\n  one = 1, # first\n  two = 2{comma} # second\n}}\n");
            assert_eq!(
                merged(&text, "a = { one = 1, two = 2, three = 3 }"),
                format!(
                    "a = {{ # all\n  one = 1, # first\n  two = 2, # second\n  three = 3{comma}\n}}\n"
                )
            );
            assert_eq!(
                merged(&text, "a = { two = 2 }"),
                format!("a = {{ # all\n  two = 2{comma} # second\n}}\n")
            );
            assert_eq!(
                merged(&text, "a = { one = 5 }"),
                format!("a = {{ # all\n  one = 5{comma} # first\n}}\n")
            );
        }
    }

    #[test]
    fn changing_a_list_keeps_the_layout_and_comments_of_its_other_entries() {
        let list =
            "list = [ # Work\n  # the API\n  \"o/api\",\n  \"o/web\", # the site\n\n  # last\n]\n";
        assert_eq!(
            list_after(list, json!(["o/api", "o/web", "o/new"])),
            "list = [ # Work\n  # the API\n  \"o/api\",\n  \"o/web\", # the site\n  \"o/new\",\n\n  # last\n]\n"
        );
        assert_eq!(
            list_after(list, json!(["o/web"])),
            "list = [ # Work\n  \"o/web\", # the site\n\n  # last\n]\n"
        );
        assert_eq!(
            list_after(list, json!(["o/api"])),
            "list = [ # Work\n  # the API\n  \"o/api\",\n\n  # last\n]\n"
        );
        assert_eq!(
            list_after(list, json!(["o/web", "o/api"])),
            "list = [ # Work\n  \"o/web\", # the site\n  # the API\n  \"o/api\",\n\n  # last\n]\n"
        );
        assert_eq!(
            list_after(list, json!([])),
            "list = [ # Work\n\n  # last\n]\n"
        );
    }

    #[test]
    fn changing_a_list_leaves_every_way_of_writing_it_valid() {
        for (before, values, after) in [
            ("[]", json!(["a"]), "[\"a\"]"),
            ("[\"a\"]", json!(["a", "b"]), "[\"a\", \"b\"]"),
            ("[\"a\", \"b\"]", json!(["b", "c"]), "[\"b\", \"c\"]"),
            ("[ \"a\", \"b\" ]", json!(["b"]), "[ \"b\" ]"),
            (
                "[\n  \"a\", # one\n  \"b\" # two\n]",
                json!(["a", "b", "c"]),
                "[\n  \"a\", # one\n  \"b\", # two\n  \"c\"\n]",
            ),
            (
                "[\n  \"a\", # one\n  \"b\"]",
                json!(["a"]),
                "[\n  \"a\" # one\n]",
            ),
            ("[ # none\n  \"a\"]", json!([]), "[ # none\n]"),
            (
                "[\n  # \"o/example\",\n]",
                json!(["a"]),
                "[\n  \"a\"\n  # \"o/example\",\n]",
            ),
            (
                "[\n  { id = \"x\", n = 1 }, # x\n  { id = \"y\", n = 1 }, # y\n]",
                json!([{ "id": "y", "n": 2 }]),
                "[\n  { id = \"y\", n = 2 }, # y\n]",
            ),
        ] {
            assert_eq!(
                list_after(&format!("list = {before}\n"), values),
                format!("list = {after}\n")
            );
        }
    }

    fn store() -> (tempfile::TempDir, ConfigStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        (dir, store)
    }

    fn write_text(store: &ConfigStore, name: &str, text: &str) -> String {
        write_atomic(&store.file(name), text.as_bytes()).unwrap();
        store.upgrade_configuration().unwrap();
        store.current_revision().unwrap()
    }

    fn file_text(store: &ConfigStore, name: &str) -> String {
        fs::read_to_string(store.file(name)).unwrap()
    }

    #[test]
    fn problems_are_reported_only_for_the_files_asked_about() {
        let (_dir, store) = store();
        fs::write(store.file("leaders"), "version = 1\n").unwrap();
        fs::write(store.file("tiling"), "version = 1\n").unwrap();
        store.load().unwrap();
        fs::write(store.file("leaders"), "version = 1\n[leaders\n").unwrap();
        assert_eq!(
            store
                .problem_with(&["desks", "workspace", "settings"])
                .unwrap(),
            None
        );
        assert!(
            store
                .problem_with(&["leader"])
                .unwrap()
                .unwrap()
                .contains("leaders.toml")
        );
        fs::write(store.file("tiling"), "version = 1\n[hooks\n").unwrap();
        let problem = store.problem_with(&["desks", "tiling"]).unwrap().unwrap();
        assert!(problem.contains("tiling.toml"));
        assert_eq!(Some(problem), store.problem_with(&["tiling"]).unwrap());
    }

    fn rename_edit(store: &ConfigStore, local: &Path) -> WorkspaceIntent {
        let mut writes = Vec::new();
        for (name, before, after) in [
            (
                "tiling",
                "[workspaces]\nnamed = [{ name = 'Code' }]\n",
                "[workspaces]\nnamed = [{ name = 'Review' }]\n",
            ),
            (
                "benches",
                "profiles = [{ id = 'dev', landingWorkspace = 'Code' }]\n",
                "profiles = [{ id = 'dev', landingWorkspace = 'Review' }]\n",
            ),
            (
                "settings",
                "[workspaceDisplays]\nCode = 'DELL'\n",
                "[workspaceDisplays]\nReview = 'DELL'\n",
            ),
            (
                RECOVERY_JOURNAL,
                r#"[1,{"entries":[{"desk":"Code","identity":{"pid":123,"number":5},"parked":{"x":999,"y":900}}],"pending":[]}]"#,
                r#"[1,{"entries":[{"desk":"Review","identity":{"pid":123,"number":5},"parked":{"x":999,"y":900}}],"pending":[]}]"#,
            ),
        ] {
            let path = if name == RECOVERY_JOURNAL {
                local.join(name)
            } else {
                store.file(name)
            };
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, before).unwrap();
            writes.push(WorkspaceWrite {
                name: name.into(),
                path: None,
                before: Some(before.as_bytes().to_vec()),
                after: after.as_bytes().to_vec(),
            });
        }
        WorkspaceIntent {
            folder: store.folder().to_path_buf(),
            writes,
        }
    }

    fn upgraded_rename_edit(store: &ConfigStore, local: &Path) -> WorkspaceIntent {
        let legacy = rename_edit(store, local);
        fs::write(
            store.file("benches"),
            "profiles = [{ id = 'dev', name = 'Dev', items = [], landingWorkspace = 'Code' }]\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        let writes = legacy
            .writes
            .into_iter()
            .map(|write| {
                let path = store.workspace_path(&write, local).unwrap();
                let before = fs::read(path).unwrap();
                let after = String::from_utf8(before.clone())
                    .unwrap()
                    .replace("Code", "Review")
                    .into_bytes();
                WorkspaceWrite {
                    before: Some(before),
                    after,
                    ..write
                }
            })
            .collect();
        WorkspaceIntent {
            folder: legacy.folder,
            writes,
        }
    }

    fn crash_after(store: &ConfigStore, local: &Path, intent: &WorkspaceIntent, files: usize) {
        let mut written = 0;
        let _lock = write_guard();
        let result = store.commit_workspace_edit(local, intent, || {
            written += 1;
            if written == files {
                Err(ConfigError::Io("simulated process interruption".into()))
            } else {
                Ok(())
            }
        });
        assert!(result.is_err());
    }

    fn holds(store: &ConfigStore, local: &Path, intent: &WorkspaceIntent) -> Vec<Holds> {
        intent
            .writes
            .iter()
            .map(|write| store.found(write, local))
            .collect()
    }

    #[test]
    fn workspace_rename_replays_after_each_interrupted_write_with_window_geometry_intact() {
        for interrupt_at in 1..=4 {
            let (dir, store) = store();
            let local = tempfile::tempdir().unwrap();
            let intent = rename_edit(&store, local.path());
            crash_after(&store, local.path(), &intent, interrupt_at);
            assert!(local.path().join(WORKSPACE_EDITS).exists());
            assert!(
                !dir.path().join(WORKSPACE_EDITS).exists(),
                "the record stays on this computer"
            );
            let reopened = ConfigStore::new(dir.path()).with_local(local.path());
            assert!(reopened.has_workspace_edit());
            assert_eq!(reopened.recover_workspace_edit().unwrap(), None);
            assert_eq!(reopened.recover_workspace_edit().unwrap(), None);
            assert!(!reopened.has_workspace_edit());
            assert_eq!(
                holds(&reopened, local.path(), &intent),
                [Holds::After; 4],
                "interrupted after {interrupt_at}"
            );
            assert_eq!(
                fs::read(store.last_good("tiling")).unwrap(),
                intent.writes[0].after
            );
        }
    }

    #[test]
    fn a_read_while_running_undoes_an_unfinished_edit_instead_of_serving_part_of_it() {
        for interrupt_at in 1..=4 {
            let (dir, store) = store();
            let local = tempfile::tempdir().unwrap();
            let intent = rename_edit(&store, local.path());
            crash_after(&store, local.path(), &intent, interrupt_at);
            let running = ConfigStore::new(dir.path()).with_local(local.path());
            let desks = running.peek_namespace("desks").unwrap().unwrap();
            assert_eq!(desks["named"][0]["name"], "Code");
            assert!(!running.has_workspace_edit());
            assert_eq!(holds(&running, local.path(), &intent), [Holds::Before; 4]);
        }
    }

    #[test]
    fn replay_keeps_an_outside_change_and_undoes_the_rest() {
        for outside in ["tiling", "settings"] {
            let (dir, store) = store();
            let local = tempfile::tempdir().unwrap();
            let intent = rename_edit(&store, local.path());
            crash_after(&store, local.path(), &intent, 2);
            let pulled = "[workspaces]\nnamed = [{ name = 'Pulled' }]\n# from dotfiles\n";
            fs::write(store.file(outside), pulled).unwrap();
            let reopened = ConfigStore::new(dir.path()).with_local(local.path());
            let notice = reopened.recover_workspace_edit().unwrap().unwrap();
            assert!(notice.contains(&format!("{outside}.toml changed outside Nimble")));
            assert!(!reopened.has_workspace_edit());
            assert_eq!(fs::read_to_string(store.file(outside)).unwrap(), pulled);
            for (write, found) in intent
                .writes
                .iter()
                .zip(holds(&reopened, local.path(), &intent))
            {
                if write.name != outside {
                    assert!(found == Holds::Before, "{} is undone", write.name);
                }
            }
            assert!(reopened.load().is_ok(), "the configuration opens again");
        }
    }

    #[test]
    fn replay_discards_an_edit_that_wrote_nothing() {
        let (dir, store) = store();
        let local = tempfile::tempdir().unwrap();
        let intent = rename_edit(&store, local.path());
        write_durable(
            &local.path().join(WORKSPACE_EDITS),
            &serde_json::to_vec(&intent).unwrap(),
        )
        .unwrap();
        let reopened = ConfigStore::new(dir.path()).with_local(local.path());
        assert_eq!(reopened.recover_workspace_edit().unwrap(), None);
        assert!(!reopened.has_workspace_edit());
        assert_eq!(holds(&reopened, local.path(), &intent), [Holds::Before; 4]);

        fs::write(local.path().join(WORKSPACE_EDITS), "not json").unwrap();
        assert!(reopened.recover_workspace_edit().unwrap().is_some());
        assert!(!reopened.has_workspace_edit());
    }

    #[test]
    fn replay_retries_while_nothing_can_be_written_then_finishes() {
        let (dir, store) = store();
        let local = tempfile::tempdir().unwrap();
        let intent = rename_edit(&store, local.path());
        crash_after(&store, local.path(), &intent, 2);
        let reopened = ConfigStore::new(dir.path()).with_local(local.path());
        fail_durable_writes(Some((0, usize::MAX)));
        assert!(reopened.recover_workspace_edit().is_err());
        assert!(
            reopened.has_workspace_edit(),
            "the record waits for a retry"
        );
        fail_durable_writes(None);
        assert_eq!(reopened.recover_workspace_edit().unwrap(), None);
        assert_eq!(holds(&reopened, local.path(), &intent), [Holds::After; 4]);
    }

    #[cfg(unix)]
    fn read_only_link(store: &ConfigStore, name: &str, root: &Path) -> Option<PathBuf> {
        use std::os::unix::fs::PermissionsExt;
        let locked = root.join("locked");
        fs::create_dir_all(&locked).unwrap();
        let target = locked.join(file_name(name));
        fs::rename(store.file(name), &target).unwrap();
        std::os::unix::fs::symlink(&target, store.file(name)).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::File::create(locked.join("probe")).is_ok() {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return None;
        }
        Some(locked)
    }

    #[cfg(unix)]
    fn unlock(locked: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(locked, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn replay_undoes_an_edit_when_a_file_stays_unwritable() {
        let (dir, store) = store();
        let local = tempfile::tempdir().unwrap();
        let intent = rename_edit(&store, local.path());
        crash_after(&store, local.path(), &intent, 2);
        let Some(locked) = read_only_link(&store, "settings", local.path()) else {
            return;
        };
        let reopened = ConfigStore::new(dir.path()).with_local(local.path());
        let notice = reopened.recover_workspace_edit().unwrap().unwrap();
        unlock(&locked);
        assert!(notice.contains("could not finish"), "{notice}");
        assert!(!reopened.has_workspace_edit());
        assert_eq!(holds(&reopened, local.path(), &intent), [Holds::Before; 4]);
        assert!(store.file("settings").is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_refuses_a_workspace_edit_before_it_is_recorded() {
        let (dir, store) = store();
        let local = tempfile::tempdir().unwrap();
        let intent = upgraded_rename_edit(&store, local.path());
        let Some(locked) = read_only_link(&store, "tiling", local.path()) else {
            return;
        };
        let store = ConfigStore::new(dir.path()).with_local(local.path());
        let result = store.edit_workspaces(
            &store.current_revision().unwrap(),
            &["desks", "settings"],
            local.path(),
            |values| {
                values.insert(
                    "desks".into(),
                    serde_json::json!({"named": [{"name": "Mail"}]}),
                );
                values.insert("settings".into(), serde_json::json!({"textScale": 100}));
                Ok(())
            },
            || Ok(None),
        );
        unlock(&locked);
        let error = result.unwrap_err().to_string();
        assert!(error.contains("tiling.toml can't be written"), "{error}");
        assert!(!store.has_workspace_edit());
        assert_eq!(holds(&store, local.path(), &intent), [Holds::Before; 4]);
    }

    #[cfg(unix)]
    #[test]
    fn saving_keeps_a_private_file_private_and_refuses_a_read_only_one() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, store) = store();
        write_text(
            &store,
            "settings",
            "version = 2\n[settings]\ntextScale = 100\n",
        );
        let local = tempfile::tempdir().unwrap();
        for store in [store, ConfigStore::new(dir.path()).with_local(local.path())] {
            let file = store.file("settings");
            let mode = |mode| {
                fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
            };
            let held = || fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            let save = |theme: &str| super::super::settings::save(&store, "theme", json!(theme));
            mode(0o600);
            save("dark").unwrap();
            assert_eq!(held(), 0o600);
            let before = fs::read(&file).unwrap();
            mode(0o444);
            let error = save("light").unwrap_err().to_string();
            assert!(error.contains("settings.toml can't be written"), "{error}");
            assert_eq!(held(), 0o444);
            assert_eq!(fs::read(&file).unwrap(), before);
            mode(0o644);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_file_locked_in_finder_is_named_with_how_to_unlock_it() {
        let (_dir, store) = store();
        write_text(
            &store,
            "settings",
            "version = 2\n[settings]\ntextScale = 100\n",
        );
        let file = store.file("settings");
        let flags = |flags: &str| {
            assert!(
                std::process::Command::new("/usr/bin/chflags")
                    .arg(flags)
                    .arg(&file)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        flags("uchg");
        let saved = super::super::settings::save(&store, "theme", json!("dark"));
        flags("nouchg");
        let error = saved.unwrap_err().to_string();
        assert!(
            error.ends_with("settings.toml is locked. Unlock it in Finder, then try again."),
            "{error}"
        );
    }

    #[test]
    fn workspace_table_edits_round_trip_with_blank_lines() {
        let (_dir, store) = store();
        let local = tempfile::tempdir().unwrap();
        let start = "version = 1\n\n[workspaces]\nmode = 'focus'\n\n\
                     # Status bar\n[hooks]\nworkspaceChanged = 'one'\n";
        let code = "\n\n# For development\n[[workspaces.named]]\nname = 'Code'\n";
        let notes = "\n[[workspaces.named]]\nname = 'Notes'\n\n\
                     [[workspaces.named.enter]]\ncommand = 'true' # keep\n";
        let mail = "\n[[workspaces.named]]\nname = \"Mail\"\n";
        let end = "\n# End of file\n";
        let original = format!("{start}{code}{notes}{end}");
        fs::write(store.file("tiling"), &original).unwrap();
        store.upgrade_configuration().unwrap();

        let save = |named: Value| {
            store
                .edit_workspaces(
                    &store.current_revision().unwrap(),
                    &["desks"],
                    local.path(),
                    |namespaces| {
                        namespaces.get_mut("desks").unwrap()["named"] = named;
                        Ok(())
                    },
                    || Ok(None),
                )
                .unwrap();
            fs::read_to_string(store.file("tiling")).unwrap()
        };
        let code_row = json!({"name": "Code"});
        let notes_row = json!({"name": "Notes", "enter": [{"command": "true"}]});
        let mail_row = json!({"name": "Mail"});
        assert_eq!(
            save(json!([code_row, mail_row, notes_row])),
            format!("{start}{code}{mail}{notes}{end}")
        );
        let moved = save(json!([mail_row, code_row, notes_row]));
        assert!(moved.contains(&format!("{mail}{code}{notes}")), "{moved}");
        assert!(moved.contains("# Status bar\n[hooks]"), "{moved}");
        assert_eq!(
            store.peek_namespace("desks").unwrap().unwrap()["named"],
            json!([mail_row, code_row, notes_row])
        );
        let removed = save(json!([code_row, notes_row]));
        assert!(removed.contains(&format!("{code}{notes}")), "{removed}");
        assert!(!removed.contains("Mail"), "{removed}");
    }

    #[test]
    fn a_failed_edit_is_undone_at_once_or_on_the_next_read() {
        let (dir, _) = store();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).with_local(local.path());
        let intent = upgraded_rename_edit(&store, local.path());
        let rename = |store: &ConfigStore| {
            store.edit_workspaces(
                &store.current_revision().unwrap(),
                &["desks"],
                local.path(),
                |values| {
                    values.insert(
                        "desks".into(),
                        serde_json::json!({"named": [{"name": "Mail"}]}),
                    );
                    Ok(())
                },
                || Ok(Some(intent.writes[3].after.clone())),
            )
        };
        fail_durable_writes(Some((2, 1)));
        assert!(rename(&store).is_err());
        assert!(!store.has_workspace_edit(), "undone at once");
        assert_eq!(holds(&store, local.path(), &intent), [Holds::Before; 4]);

        fail_durable_writes(Some((2, usize::MAX)));
        assert!(rename(&store).is_err());
        assert!(store.has_workspace_edit());
        assert!(store.peek_namespace("desks").is_err());
        fail_durable_writes(None);
        let desks = store.peek_namespace("desks").unwrap().unwrap();
        assert_eq!(desks["named"][0]["name"], "Code");
        assert!(!store.has_workspace_edit());
        assert_eq!(holds(&store, local.path(), &intent), [Holds::Before; 4]);
    }

    fn legacy_fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/workspace-names")
    }

    #[test]
    fn v1_exports_import_into_an_upgraded_folder_in_the_current_format() {
        let fixture = legacy_fixture().join("v1");
        let (dir, store) = store();
        let store = store.upgraded();
        let before = store.current_revision().unwrap();
        let refused = store.import_folder(&fixture, &before).unwrap_err();
        assert!(refused.to_string().contains("leaders.toml"), "{refused}");
        assert!(
            store
                .import(&legacy_fixture().join("v1.zip"), &before)
                .is_err()
        );
        assert_eq!(store.current_revision().unwrap(), before);

        let (source, _) = self::store();
        for file in ["tiling", LEGACY_BENCHES] {
            fs::copy(
                fixture.join(file_name(file)),
                source.path().join(file_name(file)),
            )
            .unwrap();
        }
        let rev = store.import_folder(source.path(), &before).unwrap();
        let imported = store.load().unwrap().document;
        assert_eq!(
            imported.namespaces["workspace"]["profiles"][0]["id"],
            "bench-code"
        );
        assert_eq!(imported.namespaces["desks"]["named"][0]["name"], "Code");
        assert!(file_text(&store, "settings").contains("include"));
        assert!(!store.file(LEGACY_BENCHES).exists());

        let output = dir.path().join("export.zip");
        store.export(&output).unwrap();
        let (_other_dir, other) = self::store();
        let other = other.upgraded();
        other
            .import(&output, &other.current_revision().unwrap())
            .unwrap();
        assert_eq!(other.load().unwrap().document, imported);
        assert_ne!(store.current_revision().unwrap(), before);
        assert_eq!(store.current_revision().unwrap(), rev);
    }

    #[test]
    fn mixed_bench_filenames_fail_without_replacing_either_file() {
        let (dir, store) = store();
        let (_other_dir, other) = self::store();
        fs::write(store.file(BENCHES), "version = 1").unwrap();
        fs::write(store.file(LEGACY_BENCHES), "version = 1").unwrap();
        fs::write(store.file("settings"), "theme = 'dark'").unwrap();
        fs::write(store.file("tiling"), "inner = 8").unwrap();
        let mut snapshot = store.load().unwrap();
        assert_eq!(
            snapshot.bench_error,
            Some(ConfigError::BenchFileConflict.to_string())
        );
        assert_eq!(snapshot.document.namespaces["tiling"]["inner"], 8);
        assert!(!snapshot.document.namespaces.contains_key("workspace"));
        assert_eq!(store.peek().unwrap(), snapshot.document);
        assert!(store.peek_namespace("workspace").is_err());
        assert!(
            store
                .save_namespace("workspace", json!({}), &snapshot.revision)
                .is_err()
        );

        assert_eq!(
            store.upgrade_configuration(),
            Err(ConfigError::BenchFileConflict)
        );
        snapshot.document.namespaces.get_mut("tiling").unwrap()["inner"] = json!(10);
        assert!(matches!(
            store.save(&snapshot.document, &snapshot.revision),
            Err(ConfigError::NotUpgraded(_))
        ));
        assert_eq!(store.peek_namespace("tiling").unwrap().unwrap()["inner"], 8);
        let exported = dir.path().join("export.zip");
        assert_eq!(store.export(&exported), Err(ConfigError::BenchFileConflict));
        assert!(!exported.exists());
        fs::write(&exported, b"previous backup").unwrap();
        assert_eq!(store.export(&exported), Err(ConfigError::BenchFileConflict));
        assert_eq!(fs::read(&exported).unwrap(), b"previous backup");
        for file in [BENCHES, LEGACY_BENCHES] {
            assert_eq!(fs::read_to_string(store.file(file)).unwrap(), "version = 1");
        }
        assert!(other.import_folder(dir.path(), "none").is_err());

        let output = dir.path().join("mixed.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&output).unwrap());
        for name in [BENCHES, LEGACY_BENCHES] {
            zip.start_file(file_name(name), zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"version = 1").unwrap();
        }
        zip.finish().unwrap();
        assert!(other.import(&output, "none").is_err());
        assert!(!other.file(BENCHES).exists());
    }

    #[test]
    fn alias_pairs_are_rejected_in_their_declaring_tables() {
        for (name, text) in [
            ("tiling", "[workspaces]\n[desks]"),
            (
                "tiling",
                "[hooks]\ndeskChanged = 'one'\nworkspaceChanged = 'two'",
            ),
            ("settings", "deskDisplays = {}\nworkspaceDisplays = {}"),
            (
                BENCHES,
                "[[profiles]]\nlandingWorkspace = 'one'\nlandingDesk = 'two'",
            ),
            (
                LEGACY_BENCHES,
                "[[profiles]]\n[[profiles.layouts]]\n[[profiles.layouts.placements]]\nworkspace = 'one'\ndesk = 'two'",
            ),
        ] {
            let errors = check_text(name, text);
            assert!(errors[0].message.contains("Use only one"), "{errors:?}");
        }
    }

    #[test]
    fn tiling_gap_namespace_round_trips_both_shapes_with_comments() {
        let (_dir, store) = store();
        let text = r#"version = 1
inner = 8 # same on both axes
outer = 10

[[displays]]
name = 'HISENSE'
inner = { vertical = 12 } # room between rows

[[displays]]
name = 'Built-in'
inner.horizontal = 4 # keep dotted spelling
"#;
        let revision = write_text(&store, "tiling", text);
        let mut namespace = store.load().unwrap().document.namespaces["tiling"].clone();
        assert_eq!(namespace["inner"], 8);
        assert_eq!(namespace["displays"][0]["inner"], json!({"vertical": 12}));
        assert_eq!(namespace["displays"][1]["inner"], json!({"horizontal": 4}));

        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert_eq!(file_text(&store, "tiling"), text);

        namespace["inner"] = json!(10);
        namespace["displays"][0]["inner"]["vertical"] = json!(14);
        namespace["displays"][1]["inner"]["horizontal"] = json!(6);
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        let edited = text
            .replace("inner = 8", "inner = 10")
            .replace("vertical = 12", "vertical = 14")
            .replace("horizontal = 4", "horizontal = 6");
        assert_eq!(file_text(&store, "tiling"), edited);
        assert_eq!(
            store.peek_namespace("tiling").unwrap(),
            Some(namespace.clone())
        );

        namespace["inner"] = json!({"horizontal": 10, "vertical": 16});
        store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        let saved = file_text(&store, "tiling");
        assert!(
            saved.contains("inner = { horizontal = 10, vertical = 16 } # same on both axes"),
            "{saved}"
        );
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(namespace));
    }

    #[cfg(unix)]
    #[test]
    fn setup_screen_saves_keep_unedited_keys_hooks_gaps_and_links() {
        let (dir, store) = store();
        let dotfiles = dir.path().join("dotfiles");
        fs::create_dir_all(&dotfiles).unwrap();
        let text = r#"version = 1
inner = { horizontal = 8, vertical = 12 } # gaps
outer = 10

[shortcuts.direct]
"Alt+J" = "focus left" # window keys stay
"Alt+1" = "workspace-switch Code"
"Alt+Shift+1" = "workspace-send-and-follow Code"
"Alt+Return" = { run = "open -a Terminal" }

[shortcuts.service]
R = "reload"

[hooks]
workspaceChanged = "sketchybar --trigger nimble" # bar
"#;
        fs::write(dotfiles.join("tiling.toml"), text).unwrap();
        std::os::unix::fs::symlink(dotfiles.join("tiling.toml"), store.file("tiling")).unwrap();
        store.upgrade_configuration().unwrap();
        let revision = store.current_revision().unwrap();
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        let direct = namespace["shortcuts"]["direct"].as_object_mut().unwrap();
        direct.insert("Alt+2".into(), json!("workspace-switch Web"));
        direct.insert("Alt+Shift+2".into(), json!("workspace-send-and-follow Web"));
        direct.insert("Alt+1".into(), json!("workspace-switch Mail"));
        namespace["hooks"]["focusChanged"] = json!("echo $NIMBLE_FOCUSED_APP");
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert!(store.is_link("tiling"));
        let saved = fs::read_to_string(dotfiles.join("tiling.toml")).unwrap();
        assert_eq!(
            saved,
            text.replace("switch Code\"", "switch Mail\"")
                .replace(
                    "{ run = \"open -a Terminal\" }\n",
                    "{ run = \"open -a Terminal\" }\n\"Alt+2\" = \"workspace-switch Web\"\n\"Alt+Shift+2\" = \"workspace-send-and-follow Web\"\n"
                )
                .replace("# bar\n", "# bar\nfocusChanged = \"echo $NIMBLE_FOCUSED_APP\"\n")
        );
        assert_eq!(
            store.peek_namespace("tiling").unwrap(),
            Some(namespace.clone())
        );
        store
            .save_namespace("tiling", namespace, &revision)
            .unwrap();
        assert_eq!(
            fs::read_to_string(dotfiles.join("tiling.toml")).unwrap(),
            saved
        );
    }

    #[test]
    fn new_display_gaps_are_written_inline() {
        let (_dir, store) = store();
        let text = "version = 1
outer = 10

[[displays]]
name = 'HISENSE' # main
";
        let revision = write_text(&store, "tiling", text);
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        namespace["displays"][0]["inner"] = json!({"vertical": 16});
        namespace["displays"][0]["outer"] = json!({"top": 50});
        namespace["displays"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": "37D8832A", "inner": {"horizontal": 4}}));
        store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        let saved = file_text(&store, "tiling");
        assert_eq!(
            saved,
            format!(
                "{text}inner = {{ vertical = 16 }}\nouter = {{ top = 50 }}\n\n\
                 [[displays]]\nid = \"37D8832A\"\ninner = {{ horizontal = 4 }}\n"
            )
        );
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(namespace));
    }

    #[test]
    fn removing_a_named_display_keeps_the_next_one_s_comments() {
        let (_dir, store) = store();
        let text = "version = 1

# Left screen
[[displays]]
name = 'DELL' # by name
inner = 4

# Right screen
[[displays]]
name = 'HISENSE' # by name
inner = 6 # tight
";
        let revision = write_text(&store, "tiling", text);
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        namespace["displays"].as_array_mut().unwrap().remove(0);
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert_eq!(
            file_text(&store, "tiling"),
            "version = 1

# Right screen
[[displays]]
name = 'HISENSE' # by name
inner = 6 # tight
"
        );
        namespace["displays"][0]["name"] = json!("HISENSE 55");
        store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        let saved = file_text(&store, "tiling");
        assert!(saved.contains("# Right screen"), "{saved}");
        assert!(saved.contains("inner = 6 # tight"), "{saved}");
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(namespace));
    }

    #[test]
    fn linking_separate_gaps_writes_one_clean_assignment() {
        let (_dir, store) = store();
        let text = "version = 1
outer = 10

[inner] # gaps in points
horizontal = 8 # columns
vertical = 12 # rows

[[displays]]
name = 'HISENSE'
inner.horizontal = 4 # dotted
inner.vertical = 6
";
        let revision = write_text(&store, "tiling", text);
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        namespace["inner"] = json!(5);
        namespace["displays"][0]["inner"] = json!(7);
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert_eq!(
            file_text(&store, "tiling"),
            "version = 1
outer = 10
inner = 5 # gaps in points

[[displays]]
name = 'HISENSE'
inner = 7
"
        );
        assert_eq!(
            store.peek_namespace("tiling").unwrap(),
            Some(namespace.clone())
        );

        namespace["inner"] = json!({"horizontal": 5, "vertical": 9});
        namespace["displays"][0]["inner"] = json!({"vertical": 3});
        store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert_eq!(
            file_text(&store, "tiling"),
            "version = 1
outer = 10
inner = { horizontal = 5, vertical = 9 } # gaps in points

[[displays]]
name = 'HISENSE'
inner = { vertical = 3 }
"
        );
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(namespace));
    }

    #[test]
    fn tiling_gap_edits_keep_the_existing_table_header_and_comments() {
        let (_dir, store) = store();
        let text = "version = 1

[inner] # gaps in points
horizontal = 8 # columns
vertical = 12 # rows
";
        let revision = write_text(&store, "tiling", text);
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        namespace["inner"]["horizontal"] = json!(6);
        store
            .save_namespace("tiling", namespace, &revision)
            .unwrap();
        assert_eq!(file_text(&store, "tiling"), text.replace("= 8", "= 6"));
    }

    #[test]
    fn canonical_raw_toml_loads_and_ordinary_edits_keep_its_spelling() {
        let (_dir, store) = store();
        let tiling = "[workspaces]\nmode = 'focus'\n[hooks]\nworkspaceChanged = 'one' # keep\n[shortcuts.direct]\n'Alt+1' = 'workspace-switch 1'\n";
        let rev = write_text(&store, "tiling", tiling);
        assert_eq!(file_text(&store, "tiling"), tiling);
        let parsed = store.peek().unwrap();
        let config =
            crate::tiling::TilingConfig::from_namespace(parsed.namespaces.get("tiling")).unwrap();
        assert_eq!(config.hooks.desk_changed.as_deref(), Some("one"));
        assert_eq!(
            config.shortcuts.direct["Alt+1"],
            "workspace-switch 1".into()
        );
        store
            .save_namespace("desks", json!({"mode": "isolated"}), &rev)
            .unwrap();
        let saved = file_text(&store, "tiling");
        assert!(saved.contains("workspaceChanged = 'one' # keep"), "{saved}");
        assert!(saved.contains("[workspaces]"), "{saved}");
        assert!(!saved.contains("[desks]"), "{saved}");

        let root = format!(
            "{}\n[settings]\nworkspaceDisplays = {{ Code = 'DELL' }}\n",
            file_text(&store, "settings")
        );
        fs::write(store.file("settings"), root).unwrap();
        assert_eq!(
            super::super::settings::resolve(&store, "deskDisplays"),
            Some(json!({"Code":"DELL"}))
        );
        super::super::settings::save(&store, "deskDisplays", json!({"Code":"built-in"})).unwrap();
        assert!(file_text(&store, "settings").contains("workspaceDisplays"));
    }

    #[test]
    fn ui_edits_keep_legacy_spellings_in_existing_files_without_a_desk_table() {
        let fixture =
            include_str!("../../tests/fixtures/workspace-names/v1-tiling-without-desks.toml");
        for (before, expected_table, expected_hook) in [
            (Some(fixture), "[desks]", "deskChanged"),
            (
                Some("version = 1\ninner = 8\n"),
                "[workspaces]",
                "workspaceChanged",
            ),
            (
                Some("[hooks]\ndeskChanged = 'true'\n"),
                "[desks]",
                "deskChanged",
            ),
            (
                Some("[shortcuts.service]\nD = 'workspace-next'\n"),
                "[workspaces]",
                "workspaceChanged",
            ),
            (None, "[tiling.workspaces]", "workspaceChanged"),
        ] {
            let (_dir, store) = store();
            if let Some(text) = before {
                fs::write(store.file("tiling"), text).unwrap();
            }
            store.upgrade_configuration().unwrap();
            let mut snapshot = store.load().unwrap();
            let namespaces = &mut snapshot.document.namespaces;
            namespaces.insert("desks".into(), json!({"mode": "focus"}));
            let tiling = namespaces
                .entry("tiling".into())
                .or_insert_with(|| json!({}));
            tiling["hooks"] = json!({"deskChanged": "true"});
            store.save(&snapshot.document, &snapshot.revision).unwrap();
            let saved = file_text(
                &store,
                if before.is_some() {
                    "tiling"
                } else {
                    "settings"
                },
            );
            assert!(saved.contains(expected_table), "{saved}");
            assert!(saved.contains(expected_hook), "{saved}");
        }

        let (_dir, store) = store();
        fs::write(store.file("settings"), "deskDisplays = { Code = 'DELL' }").unwrap();
        store.upgrade_configuration().unwrap();
        super::super::settings::save(&store, "deskDisplays", json!({"Code":"built-in"})).unwrap();
        let saved = file_text(&store, "settings");
        assert!(saved.contains("deskDisplays"), "{saved}");
        assert!(!saved.contains("workspaceDisplays"), "{saved}");

        let (_dir, store) = self::store();
        let store = store.upgraded();
        super::super::settings::save(&store, "deskDisplays", json!({"Code":"built-in"})).unwrap();
        let saved = file_text(&store, "settings");
        assert!(saved.contains("workspaceDisplays"), "{saved}");
    }

    #[test]
    fn a_section_without_either_spelling_gets_the_documented_names() {
        let (_dir, store) = store();
        fs::write(
            store.file("settings"),
            "version = 2\n\n[settings]\ntheme = \"dark\"\n\n[tiling]\ninner = 4\n",
        )
        .unwrap();
        super::super::settings::save(&store, "deskDisplays", json!({"1": "DELL"})).unwrap();
        store
            .modify_namespaces(|namespaces| {
                namespaces.insert("desks".into(), json!({"mode": "focus"}));
                namespaces.get_mut("tiling").unwrap()["hooks"] = json!({"deskChanged": "true"});
            })
            .unwrap();
        let saved = file_text(&store, "settings");
        assert!(saved.contains("[settings.workspaceDisplays]"), "{saved}");
        assert!(saved.contains("[tiling.workspaces]"), "{saved}");
        assert!(saved.contains("workspaceChanged"), "{saved}");
        assert!(!saved.contains("desk"), "{saved}");

        fs::write(
            store.file("settings"),
            saved.replace(
                "[settings.workspaceDisplays]\n",
                "[settings.workspaceDisplays]\n2 = \"Studio Display\"\n",
            ),
        )
        .unwrap();
        super::super::settings::save(&store, "theme", json!("light")).unwrap();
        assert_eq!(
            super::super::settings::resolve(&store, "deskDisplays"),
            Some(json!({"1": "DELL", "2": "Studio Display"}))
        );
    }

    #[test]
    fn two_spellings_of_one_name_are_blamed_on_the_file_that_holds_them() {
        let (_dir, store) = store();
        for text in [
            "version = 2\n[tiling.workspaces]\n[tiling.desks]\n",
            "version = 2\n[settings.workspaceDisplays]\n[settings.deskDisplays]\n",
        ] {
            fs::write(store.file("settings"), text).unwrap();
            let error = store.load().unwrap_err().to_string();
            assert!(error.contains("Use only one of"), "{error}");
            assert!(error.contains("settings.toml"), "{error}");
            assert!(!error.contains("tiling.toml"), "{error}");
        }
    }

    #[test]
    fn broken_or_unreadable_legacy_file_recovers_using_its_own_last_good() {
        let (_dir, store) = store();
        let original = fs::read(legacy_fixture().join("v1/workspaces.toml")).unwrap();
        let path = store.file(LEGACY_BENCHES);
        fs::write(&path, original).unwrap();
        let saved = store.load().unwrap().document;
        fs::write(
            &path,
            b"version = 1\n[[profiles]]\nlandingWorkspace='one'\nlandingDesk='two'",
        )
        .unwrap();
        assert_eq!(store.load().unwrap().document, saved);
        assert!(
            store
                .load()
                .unwrap()
                .recovered_from
                .unwrap()
                .contains("workspaces.toml")
        );
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let recovered = store.load().unwrap();
        assert_eq!(recovered.document, saved);
        assert!(
            recovered
                .recovered_from
                .unwrap()
                .contains("workspaces.toml")
        );
        assert!(
            store
                .save_namespace("workspace", json!({}), &recovered.revision)
                .is_err()
        );
        assert!(!store.file(BENCHES).exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_legacy_bench_file_keeps_its_link_through_saves_and_imports() {
        let (_dir, store) = store();
        let (source, fresh) = self::store();
        let original = source.path().join("linked-recipes.toml");
        fs::copy(legacy_fixture().join("v1/workspaces.toml"), &original).unwrap();
        let link = store.file(LEGACY_BENCHES);
        std::os::unix::fs::symlink(&original, &link).unwrap();
        store.upgrade_configuration().unwrap();
        let snapshot = store.load().unwrap();
        let mut benches = snapshot.document.namespaces["workspace"].clone();
        benches["profiles"][0]["name"] = json!("Edited");
        let rev = store
            .save_namespace("workspace", benches, &snapshot.revision)
            .unwrap();
        assert_eq!(fs::read_link(&link).unwrap(), original);
        assert!(
            fs::read_to_string(&original)
                .unwrap()
                .contains("landingDesk = \"Code\" # Keep")
        );
        let linked = fs::read(&original).unwrap();
        fs::write(fresh.file(BENCHES), "version = 1\nprofiles = []\n").unwrap();
        store.import_folder(source.path(), &rev).unwrap();
        assert!(!store.file(BENCHES).exists());
        assert_eq!(fs::read_link(&link).unwrap(), original);
        assert_eq!(fs::read(&original).unwrap(), linked);
    }

    #[test]
    fn new_sections_of_an_upgraded_folder_go_into_settings_toml() {
        let (dir, store) = store();
        let store = store.upgraded();
        let rev = store
            .save_namespace(
                "leader",
                json!({"leaders": []}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let rev = store
            .save_namespace("tiling", json!({"inner": 4}), &rev)
            .unwrap();
        store
            .save_namespace("desks", json!({"named": [{"name": "1"}]}), &rev)
            .unwrap();
        let root = file_text(&store, "settings");
        assert!(root.contains("version = 2"), "{root}");
        assert!(root.contains("inner = 4"), "{root}");
        for file in ["tiling", "leaders", LEGACY_BENCHES, BENCHES] {
            assert!(!dir.path().join(file_name(file)).exists(), "{file}");
        }
        let document = store.peek().unwrap();
        assert_eq!(document.namespaces["tiling"], json!({"inner": 4}));
        assert_eq!(
            document.namespaces["desks"],
            json!({"named": [{"name": "1"}]})
        );
    }

    #[test]
    fn saves_keep_comments_and_omit_unset_values() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("settings.toml"),
            "# My settings\nversion = 1\n# Big text\ntextSize = 2 # kept\ntheme = \"dark\"\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        let rev = store.load().unwrap().revision;
        store
            .save_namespace(
                "settings",
                json!({"textSize": 2, "theme": "light", "unset": null}),
                &rev,
            )
            .unwrap();
        let text = fs::read_to_string(dir.path().join("settings.toml")).unwrap();
        assert!(text.contains("# My settings"));
        assert!(text.contains("# Big text\ntextSize = 2 # kept"));
        assert!(text.contains("theme = \"light\""));
        assert!(!text.contains("unset"));
    }

    #[test]
    fn leaders_are_saved_as_flat_chords_and_keep_comments() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("leaders.toml"),
            "version = 1\n\n[leaders.main]\nname = \"Main\"\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        let leaders = json!({"leaders": [{"id": "main", "name": "Main", "items": [
            {"type": "submenu", "key": "o", "label": "Open", "items": [
                {"type": "workspace", "key": "w", "label": "W", "profileId": "p", "mode": "switch"}
            ]}
        ]}]});
        store
            .save_namespace(
                "leader",
                leaders.clone(),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let path = dir.path().join("leaders.toml");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[leaders.main.keys]"), "{text}");
        assert!(text.contains("\"o w\" = {"), "{text}");
        fs::write(
            &path,
            text.replace("[leaders.main.keys]", "# My keys\n[leaders.main.keys]"),
        )
        .unwrap();
        let rev = store.load().unwrap().revision;
        let mut renamed = leaders.clone();
        renamed["leaders"][0]["name"] = json!("Renamed");
        store
            .save_namespace("leader", renamed.clone(), &rev)
            .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# My keys"), "{text}");
        assert_eq!(store.peek().unwrap().namespaces["leader"], renamed);
    }

    fn leader_items(store: &ConfigStore) -> Vec<String> {
        fn list(items: &Value, prefix: &str, out: &mut Vec<String>) {
            for item in items.as_array().unwrap() {
                let path = format!("{prefix}{}", item["key"].as_str().unwrap());
                if item["type"] == "submenu" {
                    list(&item["items"], &format!("{path} "), out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        let leaders = store.peek_namespace("leader").unwrap().unwrap();
        list(&leaders["leaders"][0]["items"], "", &mut out);
        out
    }

    fn reorder_leader(
        leaders: &str,
        change: impl FnOnce(&mut Vec<Value>),
    ) -> (Vec<String>, String) {
        let (dir, store) = store();
        let path = dir.path().join("leaders.toml");
        fs::write(&path, format!("version = 1\n\n{leaders}")).unwrap();
        store.upgrade_configuration().unwrap();
        store
            .modify_namespace("leader", |value| {
                let value = value.as_mut().unwrap();
                change(value["leaders"][0]["items"].as_array_mut().unwrap());
            })
            .unwrap();
        (leader_items(&store), fs::read_to_string(path).unwrap())
    }

    #[test]
    fn a_new_order_of_leader_cuts_is_saved_with_its_comments() {
        let text = "[leaders.main]\nname = \"Main\"\n\n[leaders.main.keys]\n# First\na = { url = \"https://a.example\" }\nb = { url = \"https://b.example\" } # Second\nc = { url = \"https://c.example\" }\n";
        let (items, saved) = reorder_leader(text, |items| items.swap(0, 2));
        assert_eq!(items, ["c", "b", "a"], "{saved}");
        assert!(
            saved.contains("# First\na = { url = \"https://a.example\" }"),
            "{saved}"
        );
        assert!(
            saved.contains("b = { url = \"https://b.example\" } # Second"),
            "{saved}"
        );

        let (items, saved) = reorder_leader(text, |items| {
            items.swap(0, 2);
            items[1]["action"]["label"] = json!("Renamed");
        });
        assert_eq!(items, ["c", "b", "a"], "{saved}");
        assert!(saved.contains("Renamed"), "{saved}");
    }

    #[test]
    fn a_leader_cut_moved_in_or_out_of_a_menu_keeps_its_place() {
        let text = "[leaders.main]\nname = \"Main\"\n[leaders.main.menus]\nm = \"More\"\n[leaders.main.keys]\na = { url = \"https://a.example\" }\n\"m x\" = { url = \"https://x.example\" }\n\"m y\" = { url = \"https://y.example\" }\nz = { url = \"https://z.example\" }\n";
        let (items, saved) = reorder_leader(text, |items| {
            let cut = items.remove(0);
            items[0]["items"].as_array_mut().unwrap().insert(1, cut);
        });
        assert_eq!(items, ["m x", "m a", "m y", "z"], "{saved}");
        let (items, saved) = reorder_leader(text, |items| items.swap(1, 2));
        assert_eq!(items, ["a", "z", "m x", "m y"], "{saved}");
    }

    #[test]
    fn a_new_order_is_saved_for_cuts_with_their_own_tables() {
        let own = "[leaders.main]\nname = \"Main\"\n\n# First\n[leaders.main.keys.a]\nurl = \"https://a.example\"\n\n# Second\n[leaders.main.keys.b]\nurl = \"https://b.example\"\n";
        let (items, saved) = reorder_leader(own, |items| items.swap(0, 1));
        assert_eq!(items, ["b", "a"], "{saved}");
        assert!(saved.contains("# First\n[leaders.main.keys.a]"), "{saved}");

        let mixed = "[leaders.main]\nname = \"Main\"\n\n[leaders.main.keys]\n# First\na = { url = \"https://a.example\" } # Beside\nc.url = \"https://c.example\"\n\n# Second\n[leaders.main.keys.b]\nurl = \"https://b.example\"\n";
        let (items, saved) = reorder_leader(mixed, |items| items.reverse());
        assert_eq!(items, ["b", "c", "a"], "{saved}");
        for comment in ["# First", "# Beside", "# Second"] {
            assert!(saved.contains(comment), "{saved}");
        }
    }

    #[test]
    fn saving_a_leader_keeps_the_file_order_when_the_menu_order_is_the_same() {
        let text = "[leaders.main]\nname = \"Main\"\n[leaders.main.menus]\nm = \"More\"\n[leaders.main.keys]\n\"m x\" = { url = \"https://x.example\" }\na = { url = \"https://a.example\" }\n\"m y\" = { url = \"https://y.example\" }\n";
        let (items, saved) = reorder_leader(text, |items| items[1]["action"]["label"] = json!("A"));
        assert_eq!(items, ["m x", "m y", "a"]);
        let at = |key: &str| saved.find(key).unwrap();
        assert!(
            at("\"m x\" =") < at("\na =") && at("\na =") < at("\"m y\" ="),
            "{saved}"
        );
    }

    #[test]
    fn array_of_tables_entries_match_by_id() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("workspaces.toml"),
            "version = 1\n\n# First\n[[profiles]]\nid = \"a\"\nname = \"A\"\nitems = []\n\n# Second\n[[profiles]]\nid = \"b\"\nname = \"B\"\nitems = []\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        let rev = store.load().unwrap().revision;
        store
            .save_namespace(
                "workspace",
                json!({"profiles": [{"id": "b", "name": "B2", "items": []}, {"id": "a", "name": "A", "items": []}]}),
                &rev,
            )
            .unwrap();
        let text = fs::read_to_string(dir.path().join("workspaces.toml")).unwrap();
        let b = text.find("# Second").unwrap();
        let a = text.find("# First").unwrap();
        assert!(b < a, "{text}");
        assert!(text.contains("name = \"B2\""));
    }

    #[test]
    fn peeking_reads_the_files_without_writing_a_backup() {
        let (dir, store) = store();
        assert_eq!(store.peek().unwrap(), ConfigDocument::default());
        fs::write(dir.path().join("tiling.toml"), "version = 1\ninner = 4\n").unwrap();
        assert_eq!(
            store.peek().unwrap().namespaces["tiling"],
            json!({"inner": 4})
        );
        assert!(!dir.path().join(last_good_name("tiling")).exists());
        fs::write(dir.path().join("tiling.toml"), "inner = ").unwrap();
        assert!(store.peek().is_err());
    }

    #[test]
    fn saving_another_namespace_keeps_the_desk_configuration() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("tiling.toml"),
            "version = 1\n[[desks.named]]\nname = \"1\"\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        let based_on = store.load().unwrap().revision;
        store
            .save_namespace("tiling", json!({"inner": 2}), &based_on)
            .unwrap();
        let document = store.peek().unwrap();
        assert_eq!(
            document.namespaces["desks"],
            json!({"named":[{"name":"1"}]})
        );
        assert_eq!(document.namespaces["tiling"], json!({"inner": 2}));
    }

    #[test]
    fn workspace_shortcuts_round_trip_and_reject_conflicting_actions() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let value = json!({"shortcuts": {
            "direct": {"Alt+1":"workspace-switch Code"},
            "workspaceLayer": {"enabled": false, "items": [{"type":"submenu","label":"Tools","key":"t","items":[{"type":"bench","key":"b","label":"Last Bench","run":"back"}]}]}
        }});
        let based_on = store.current_revision().unwrap();
        let revision = store
            .save_tiling_with_leader_revision(value.clone(), &based_on)
            .unwrap();
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(value.clone()));
        let mut clashing = value.clone();
        clashing["shortcuts"]["direct"]["Option+T"] = json!("workspace-back");
        assert!(matches!(
            store.save_namespace("tiling", clashing, &revision),
            Err(ConfigError::Invalid(_))
        ));
        let mut unsupported = value.clone();
        unsupported["shortcuts"]["direct"]["Alt+IntlBackslash"] = json!("workspace-back");
        assert!(matches!(
            store.save_tiling_with_leader_revision(unsupported, &revision),
            Err(ConfigError::Invalid(message)) if message.contains("Alt+IntlBackslash")
        ));
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(value));
    }

    #[test]
    fn a_suggested_key_save_checks_if_the_leader_file_changed() {
        let (_dir, store) = store();
        let store = store.upgraded();
        let before = store.load().unwrap().revision;
        let new_leader = json!({"leaders": [{"id":"main", "name":"Main", "trigger":{"mode":"shortcut", "key":"Alt+H"}}]});
        store.save_namespace("leader", new_leader, &before).unwrap();
        let root = file_text(&store, "settings");
        let tiling = json!({"shortcuts":{"direct":{"Alt+H":"focus left"}}});
        assert!(matches!(
            store.save_tiling_with_leader_revision(tiling, &before),
            Err(ConfigError::Conflict { .. })
        ));
        assert_eq!(file_text(&store, "settings"), root);
        let current = store.current_revision().unwrap();
        let tiling = json!({"shortcuts":{"direct":{"Alt+J":"focus down"}}});
        store
            .save_tiling_with_leader_revision(tiling.clone(), &current)
            .unwrap();
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(tiling));
    }

    #[test]
    fn a_folder_is_new_until_it_is_upgraded() {
        let (dir, store) = store();
        assert!(store.is_new());
        store.upgrade_configuration().unwrap();
        assert!(!store.is_new());
        fs::remove_file(dir.path().join("settings.toml")).unwrap();
        assert!(store.is_new());
    }

    #[test]
    fn a_missing_folder_is_an_empty_document() {
        let (_dir, store) = store();
        let snapshot = store.load().unwrap();
        assert_eq!(snapshot.revision, store.current_revision().unwrap());
        assert_eq!(revision_part(&snapshot.revision, "leaders"), "none");
        assert!(snapshot.document.namespaces.is_empty());
    }

    #[test]
    fn saving_one_namespace_keeps_the_others() {
        let (_dir, store) = store();
        let store = store.upgraded();
        let rev = store
            .save_namespace(
                "settings",
                json!({"theme": "dark"}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let rev = store
            .save_namespace("tiling", json!({"inner": 4}), &rev)
            .unwrap();
        let doc = store.load().unwrap();
        assert_eq!(doc.revision, rev);
        assert_eq!(
            doc.document.namespaces["settings"],
            json!({"theme": "dark"})
        );
        assert_eq!(doc.document.namespaces["tiling"], json!({"inner": 4}));
    }

    #[test]
    fn an_outside_edit_conflicts_only_with_saves_to_that_file() {
        let (dir, store) = store();
        fs::write(dir.path().join("tiling.toml"), "version = 1\ninner = 1\n").unwrap();
        let store = store.upgraded();
        let rev = store.current_revision().unwrap();
        fs::write(dir.path().join("tiling.toml"), "version = 1\ninner = 2\n").unwrap();
        let error = store
            .save_namespace("tiling", json!({"inner": 3}), &rev)
            .unwrap_err();
        assert!(matches!(error, ConfigError::Conflict { .. }));
        assert_eq!(
            store.load().unwrap().document.namespaces["tiling"],
            json!({"inner": 2})
        );
        let saved = store
            .save_namespace("settings", json!({"theme": "dark"}), &rev)
            .unwrap();
        assert_eq!(saved, store.current_revision().unwrap());
    }

    #[test]
    fn two_saves_on_one_revision_give_one_success_and_one_conflict() {
        let (_dir, store) = store();
        let store = store.upgraded();
        let rev = store
            .save_namespace(
                "tiling",
                json!({"inner": 0}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let results: Vec<_> = (0..8)
            .map(|i| {
                let store = store.clone();
                let rev = rev.clone();
                std::thread::spawn(move || {
                    store.save_namespace("tiling", json!({"inner": i + 1}), &rev)
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert!(
            results
                .iter()
                .filter_map(|r| r.as_ref().err())
                .all(|e| matches!(e, ConfigError::Conflict { .. }))
        );
    }

    #[test]
    fn a_broken_file_recovers_its_last_good_copy() {
        let (dir, store) = store();
        fs::write(dir.path().join("tiling.toml"), "version = 1\ninner = 1\n").unwrap();
        let store = store.upgraded();
        let rev = store
            .save_namespace(
                "tiling",
                json!({"inner": 4}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        store
            .save_namespace("settings", json!({"theme": "dark"}), &rev)
            .unwrap();
        fs::write(dir.path().join("tiling.toml"), "inner = ").unwrap();
        let snapshot = store.load().unwrap();
        assert!(
            snapshot
                .recovered_from
                .is_some_and(|m| m.contains("tiling.toml"))
        );
        assert_eq!(snapshot.document.namespaces["tiling"], json!({"inner": 4}));
        assert_eq!(
            snapshot.document.namespaces["settings"],
            json!({"theme": "dark"})
        );
    }

    #[test]
    fn a_broken_file_is_refused_rather_than_overwritten() {
        let (dir, store) = store();
        let path = dir.path().join("tiling.toml");
        fs::write(&path, "version = 1\ninner = 1\n").unwrap();
        let store = store.upgraded();
        let good = fs::read_to_string(&path).unwrap();
        let broken = format!("{good}# Mine\nbroken = = \n");
        fs::write(&path, &broken).unwrap();
        let root = file_text(&store, "settings");

        let snapshot = store.load().unwrap();
        let recovered = snapshot.recovered_from.unwrap();
        assert!(recovered.contains("tiling.toml"), "{recovered}");
        assert_eq!(snapshot.document.namespaces["tiling"], json!({"inner": 1}));

        let refused = store.save_namespace("tiling", json!({"inner": 2}), &snapshot.revision);
        assert!(
            matches!(&refused, Err(ConfigError::Broken(_))),
            "{refused:?}"
        );
        assert!(matches!(
            store.modify_namespace("tiling", |_| {}),
            Err(ConfigError::Broken(_))
        ));
        let mut document = ConfigDocument::default();
        document
            .namespaces
            .insert("settings".into(), json!({"theme": "dark"}));
        assert!(matches!(
            store.save(&document, &snapshot.revision),
            Err(ConfigError::Broken(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        assert_eq!(file_text(&store, "settings"), root);

        fs::write(&path, format!("{good}# Mine\n")).unwrap();
        store
            .save_namespace(
                "tiling",
                json!({"inner": 2}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("# Mine"));
    }

    #[test]
    fn a_complaint_points_at_the_value_it_quotes() {
        let text = "#:schema ./leaders.schema.json\nversion = 1\n\n[leaders]\n\n# My main leader\n[leaders.main]\nhelpDelayMs = 2000\nhelpMode = \"delayedx\"\nname = \"Main\" # inline\n\n[leaders.main.trigger]\nholdMs = 300\nkey = \"\"\nmode = \"shortcut\"\n";
        let errors = check_text("leaders", text);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!((errors[0].line, errors[0].column), (9, 12), "{errors:?}");
        assert!(errors[0].message.contains("delayedx"));
        assert_eq!(quoted("missing field `name`"), None);
        assert_eq!(
            quoted("invalid type: string \"x\", expected u32"),
            Some("x")
        );
        assert_eq!(
            locate(
                "a = 1\n[t]\nb = -5\nc = \"-5\"\n",
                "t",
                "invalid value: integer `-5`"
            ),
            Some((3, 5))
        );
        assert_eq!(
            locate(
                "a = 1\n[t]\nfoo = 1\n",
                "",
                "unknown field `foo`, expected `bar`"
            ),
            Some((3, 1))
        );
    }

    #[test]
    fn unknown_namespaces_and_newer_versions_are_refused() {
        let (dir, store) = store();
        assert!(matches!(
            store.save_namespace("other", json!(1), "none"),
            Err(ConfigError::UnknownNamespace(_))
        ));
        fs::write(dir.path().join("settings.toml"), "version = 99\n").unwrap();
        assert_eq!(store.load().unwrap_err(), ConfigError::NewerVersion(99));
    }

    #[test]
    fn relocating_copies_only_the_missing_files() {
        let (dir, store) = store();
        fs::write(dir.path().join("leaders.toml"), "version = 1\na = 1\n").unwrap();
        fs::write(dir.path().join("workspaces.toml"), "version = 1\nb = 2\n").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(
            elsewhere.path().join("leaders.toml"),
            "version = 1\na = \"theirs\"\n",
        )
        .unwrap();
        let moved = store.relocate(elsewhere.path()).unwrap();
        let doc = moved.load().unwrap().document;
        assert_eq!(doc.namespaces["leader"], json!({"a": "theirs"}));
        assert_eq!(doc.namespaces["workspace"], json!({"b": 2}));
    }

    #[test]
    fn export_then_import_round_trips_every_file_with_its_comments() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("settings.toml"),
            "# Mine\nversion = 1\ntheme = 'dark'\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("tiling.toml"),
            "version = 1\n# Gaps\ninner = 4\n",
        )
        .unwrap();
        let store = store.upgraded();
        let file = dir.path().join("export.zip");
        store.export(&file).unwrap();
        let (fresh_dir, fresh) = self::store();
        let fresh = fresh.upgraded();
        fresh
            .import(&file, &fresh.current_revision().unwrap())
            .unwrap();
        assert_eq!(
            fresh.load().unwrap().document,
            store.load().unwrap().document
        );
        assert!(file_text(&fresh, "settings").contains("# Mine"));
        let bundled = fs::read_dir(fresh_dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .flat_map(|entry| fs::read_dir(entry.path()).unwrap().filter_map(Result::ok))
            .any(|entry| {
                fs::read_to_string(entry.path()).is_ok_and(|text| text.contains("# Gaps"))
            });
        assert!(bundled);
    }

    #[test]
    fn a_folder_imports_and_a_broken_file_imports_nothing() {
        let (_dir, store) = store();
        let store = store.upgraded();
        let source = tempfile::tempdir().unwrap();
        fs::write(
            source.path().join("tiling.toml"),
            "version = 1\ninner = 1\n",
        )
        .unwrap();
        let rev = store.current_revision().unwrap();
        let rev = store.import_folder(source.path(), &rev).unwrap();
        assert_eq!(
            store.peek().unwrap().namespaces["tiling"],
            json!({"inner": 1})
        );
        let root = file_text(&store, "settings");
        fs::write(source.path().join("settings.toml"), "broken = ").unwrap();
        assert!(matches!(
            store.import_folder(source.path(), &rev),
            Err(ConfigError::Invalid(_))
        ));
        assert_eq!(file_text(&store, "settings"), root);
        let empty = tempfile::tempdir().unwrap();
        assert!(store.import_folder(empty.path(), &rev).is_err());
    }

    #[test]
    fn text_problems_name_their_line_and_column() {
        assert!(check_text("leaders", "version = 1\n").is_empty());
        let errors = check_text("leaders", "version = 1\n[leaders.main]\nname = \n");
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, 3);
        let errors = check_text("settings", "# top\nversion = 7\n");
        assert_eq!((errors[0].line, errors[0].column), (2, 1));
        assert!(errors[0].message.contains("newer Nimble"));
        assert_eq!(line_column("ab\ncdé", 7), (2, 4));
    }

    #[test]
    fn text_that_its_feature_cannot_read_is_a_problem() {
        let missing_action = "version = 1\n[leaders.main]\nname = \"Main\"\n[leaders.main.keys]\n\"o b\" = { type = \"action\" }\n";
        let errors = check_text("leaders", missing_action);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].line, 1);
        let errors = check_text("tiling", "version = 1\ninner = 4\n[desks]\nnamed = 3\n");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!((errors[0].line, errors[0].column), (4, 9), "{errors:?}");
    }

    #[test]
    fn a_broken_file_does_not_stop_peeking_another() {
        let (dir, store) = store();
        fs::write(dir.path().join("tiling.toml"), "version = 1\ninner = 4\n").unwrap();
        fs::write(dir.path().join("leaders.toml"), "broken = ").unwrap();
        assert_eq!(
            store.peek_namespace("tiling").unwrap(),
            Some(json!({"inner": 4}))
        );
        assert_eq!(store.peek_namespace("desks").unwrap(), None);
        assert!(store.peek_namespace("leader").is_err());
    }

    #[test]
    fn a_snippet_on_a_workspace_shortcut_is_saved_so_earlier_versions_can_read_it() {
        let (_dir, store) = store();
        let shortcuts = |kind: &str| {
            format!(
                "[[tiling.shortcuts.workspaceLayer.items]]\ntype = \"{kind}\"\nkey = \"e\"\nlabel = \"Email\" # mine\nsnippet = \"Email\"\n\n[[tiling.shortcuts.workspaceLayer.items]]\ntype = \"submenu\"\nkey = \"t\"\nlabel = \"Text\"\nitems = [{{ type = \"{kind}\", key = \"m\", label = \"Mail\", snippet = \"Email\" }}]\n"
            )
        };
        for kind in ["snippet", "snippets"] {
            fs::write(
                store.file("settings"),
                format!("version = 2\n\n[tiling]\ninner = 4\n\n{}", shortcuts(kind)),
            )
            .unwrap();
            let mut tiling = store.peek_namespace("tiling").unwrap().unwrap();
            let items = &tiling["shortcuts"]["workspaceLayer"]["items"];
            assert_eq!(items[0]["type"], "snippet");
            assert_eq!(items[1]["items"][0]["type"], "snippet");
            tiling["inner"] = json!(6);
            store
                .modify_namespace("tiling", |value| *value = Some(tiling.clone()))
                .unwrap();
            assert_eq!(store.peek_namespace("tiling").unwrap(), Some(tiling));
            assert_eq!(
                file_text(&store, "settings"),
                format!(
                    "version = 2\n\n[tiling]\ninner = 6\n\n{}",
                    shortcuts("snippets")
                )
            );
        }
    }

    fn zip_of(
        path: &Path,
        method: zip::CompressionMethod,
        files: &[(&str, &[u8])],
    ) -> Result<(), zip::result::ZipError> {
        let options = zip::write::SimpleFileOptions::default().compression_method(method);
        let mut archive = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, bytes) in files {
            archive.start_file(*name, options)?;
            archive.write_all(bytes).unwrap();
        }
        archive.finish().map(drop)
    }

    #[test]
    fn another_programs_settings_file_is_not_imported() {
        let (dir, store) = store();
        let store = store.upgraded();
        super::super::settings::save(&store, "theme", json!("dark")).unwrap();
        let revision = store.current_revision().unwrap();
        let before = file_text(&store, "settings");
        for text in [
            "[server]\nport = 8080\n",
            "",
            "version = 1\n",
            "version = 2\n",
            "version = 2\n[server]\nport = 8080\n",
            "version = 2\n[settings]\n[tiling]\n[leaders]\n",
            "version = 2\n[settings]\nserver = 8080\n",
        ] {
            let source = tempfile::tempdir().unwrap();
            fs::write(source.path().join("settings.toml"), text).unwrap();
            let archive = dir.path().join("other.zip");
            zip_of(
                &archive,
                zip::CompressionMethod::Stored,
                &[("settings.toml", text.as_bytes())],
            )
            .unwrap();
            for result in [
                store.import_folder(source.path(), &revision),
                store.import(&archive, &revision),
            ] {
                let error = result.unwrap_err().to_string();
                assert!(
                    error.contains("No Nimble configuration files were found there."),
                    "{text}: {error}"
                );
            }
            assert_eq!(file_text(&store, "settings"), before);
            assert_eq!(store.current_revision().unwrap(), revision);
        }
        assert_eq!(store.load().unwrap().revision, revision);
    }

    #[test]
    fn an_import_keeps_what_nimble_does_not_know_beside_what_it_does() {
        for (name, text) in [
            (
                "settings",
                "version = 2\n[server]\nport = 1\n[settings]\ntheme = \"dark\"\nmine = 1\n",
            ),
            ("settings", "theme = \"dark\"\nmine = 1\n"),
            ("settings", "deskDisplays = { Code = \"DELL\" }\n"),
            (
                "settings",
                "version = 2\n[settings.workspaceDisplays]\nCode = \"DELL\"\n",
            ),
            ("settings", "version = 2\n[snippets]\nEmail = \"me\"\n"),
            ("settings", "version = 2\n[leaders.main]\nname = \"Main\"\n"),
            (
                "settings",
                "version = 2\n[tiling.desks]\nmode = \"focus\"\n",
            ),
            ("tiling", "version = 1\ninner = 6\nmine = 1\n"),
            (
                BENCHES,
                "version = 1\n[[profiles]]\nid = \"a\"\nname = \"A\"\nitems = []\n",
            ),
            ("leaders", "version = 1\n[leaders.main]\nname = \"Main\"\n"),
        ] {
            let (_dir, store) = store();
            let store = store.upgraded();
            let source = tempfile::tempdir().unwrap();
            fs::write(source.path().join(file_name(name)), text).unwrap();
            store
                .import_folder(source.path(), &store.current_revision().unwrap())
                .unwrap_or_else(|error| panic!("{text}: {error}"));
            let kept = store
                .load()
                .unwrap()
                .document
                .namespaces
                .values()
                .any(|value| value.as_object().is_some_and(|fields| !fields.is_empty()));
            assert!(kept, "{text}");
        }
    }

    #[test]
    fn every_import_leaves_a_copy_of_the_settings_file_it_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path())
            .with_local(local.path())
            .upgraded();
        super::super::settings::save(&store, "textScale", json!(120)).unwrap();
        let mut replaced = Vec::new();
        for theme in ["dark", "light"] {
            replaced.push(file_text(&store, "settings"));
            let source = tempfile::tempdir().unwrap();
            fs::write(
                source.path().join("settings.toml"),
                format!("version = 2\n[settings]\ntheme = \"{theme}\"\n"),
            )
            .unwrap();
            store
                .import_folder(source.path(), &store.current_revision().unwrap())
                .unwrap();
        }
        fs::write(store.file("settings"), "broken = ").unwrap();
        replaced.push("broken = ".into());
        let source = tempfile::tempdir().unwrap();
        fs::write(source.path().join("settings.toml"), "theme = \"dark\"\n").unwrap();
        store
            .import_folder(source.path(), &store.current_revision().unwrap())
            .unwrap();
        let mut copies = fs::read_dir(local.path().join("before-import"))
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect::<Vec<_>>();
        copies.sort();
        replaced.sort();
        assert_eq!(copies, replaced);
    }

    #[test]
    fn a_compressed_zip_imports_in_either_layout() {
        for files in [
            &[
                (
                    "settings.toml",
                    b"version = 2\ninclude = [\"parts/1-keys.toml\"]\n[settings]\ntheme = \"dark\"\n"
                        .as_slice(),
                ),
                ("parts/1-keys.toml", b"[tiling]\ninner = 6 # Mine\n"),
            ],
            &[
                ("settings.toml", b"version = 1\ntheme = \"dark\"\n".as_slice()),
                ("tiling.toml", b"version = 1\ninner = 6 # Mine\n"),
            ],
        ] {
            let (dir, store) = store();
            let store = store.upgraded();
            let archive = dir.path().join("again.zip");
            zip_of(&archive, zip::CompressionMethod::DEFLATE, files).unwrap();
            store
                .import(&archive, &store.current_revision().unwrap())
                .unwrap();
            let saved = store.load().unwrap().document.namespaces;
            assert_eq!(saved["settings"]["theme"], "dark");
            assert_eq!(saved["tiling"]["inner"], 6);
        }
    }

    #[test]
    fn a_zip_that_unpacks_to_more_than_the_limit_is_refused() {
        let filler = "#\n".repeat(5 * 1024 * 1024);
        for (name, text) in [
            (
                "settings.toml",
                format!("version = 2\n{filler}[settings]\ntheme = \"dark\"\n"),
            ),
            ("settings.toml", format!("{filler}theme = \"dark\"\n")),
            ("tiling.toml", format!("{filler}inner = 6\n")),
        ] {
            let (dir, store) = store();
            let store = store.upgraded();
            let revision = store.current_revision().unwrap();
            let archive = dir.path().join("large.zip");
            zip_of(
                &archive,
                zip::CompressionMethod::DEFLATE,
                &[(name, text.as_bytes())],
            )
            .unwrap();
            assert!(fs::metadata(&archive).unwrap().len() < 100_000);
            let error = store.import(&archive, &revision).unwrap_err().to_string();
            assert!(error.contains("too large"), "{error}");
            assert_eq!(store.current_revision().unwrap(), revision);
        }
    }

    #[test]
    fn an_export_stays_uncompressed_so_earlier_versions_can_import_it() {
        let (dir, store) = store();
        fs::write(store.file("tiling"), "version = 1\ninner = 8\n").unwrap();
        for store in [store.clone(), store.upgraded()] {
            let output = dir.path().join("export.zip");
            store.export(&output).unwrap();
            let mut archive = zip::ZipArchive::new(fs::File::open(&output).unwrap()).unwrap();
            for index in 0..archive.len() {
                assert_eq!(
                    archive.by_index(index).unwrap().compression(),
                    zip::CompressionMethod::Stored
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn importing_without_a_linked_file_keeps_its_link() {
        let (dir, store) = store();
        let dotfiles = tempfile::tempdir().unwrap();
        let real = dotfiles.path().join("workspaces.toml");
        fs::write(&real, "version = 1\nprofiles = []\n").unwrap();
        let link = dir.path().join("workspaces.toml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let store = store.upgraded();
        let source = tempfile::tempdir().unwrap();
        fs::write(
            source.path().join("tiling.toml"),
            "version = 1\ninner = 8\n",
        )
        .unwrap();
        let rev = store.current_revision().unwrap();
        store.import_folder(source.path(), &rev).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(&real).unwrap(),
            "version = 1\nprofiles = []\n"
        );
    }

    #[test]
    fn last_good_copies_live_in_the_local_data_folder_not_the_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path())
            .with_local(local.path())
            .upgraded();
        store
            .save_namespace(
                "settings",
                json!({"theme": "dark"}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        assert!(store.last_good("configuration").starts_with(local.path()));
        assert!(store.last_good("configuration").exists());
        assert!(!dir.path().join(last_good_name("configuration")).exists());
        let elsewhere = tempfile::tempdir().unwrap();
        let other = ConfigStore::new(elsewhere.path()).with_local(local.path());
        assert_ne!(
            store.last_good("configuration"),
            other.last_good("configuration")
        );
        assert!(other.is_new());
        assert!(!store.is_new());
        fs::write(store.file("settings"), "version = ").unwrap();
        assert!(store.load().unwrap().recovered_from.is_some());
    }

    #[test]
    fn revisions_name_every_file() {
        let combined = with_revision_part("", "tiling", "abc");
        assert_eq!(
            combined,
            "leaders=none;benches=none;workspaces=none;tiling=abc;settings=none"
        );
        assert_eq!(revision_part(&combined, "tiling"), "abc");
        assert_eq!(revision_part("none", "tiling"), "none");
    }

    #[test]
    fn the_default_folder_is_dot_config_nimble_in_home() {
        assert_eq!(
            default_folder(Path::new("/home/me")),
            Path::new("/home/me").join(".config").join("nimble")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_folder_is_used_as_given() {
        let home = tempfile::tempdir().unwrap();
        let dotfiles = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join(".config")).unwrap();
        let linked = default_folder(home.path());
        std::os::unix::fs::symlink(dotfiles.path(), &linked).unwrap();
        let store = ConfigStore::new(&linked).upgraded();
        store
            .save_namespace(
                "settings",
                json!({"theme": "dark"}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        assert_eq!(store.folder(), linked);
        assert!(
            fs::symlink_metadata(&linked)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::read_to_string(dotfiles.path().join("settings.toml"))
                .unwrap()
                .contains("theme = \"dark\"")
        );
    }

    #[cfg(unix)]
    #[test]
    fn saving_a_symlinked_file_keeps_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("real.toml");
        fs::write(&target, b"old").unwrap();
        let link = dir.path().join("link.toml");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        write_atomic(&link, b"new").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&target).unwrap(), b"new");
    }

    #[cfg(windows)]
    #[test]
    fn full_windows_paths_are_shown_the_way_people_write_them() {
        for (path, text) in [
            (r"\\?\C:\config\rules.toml", r"C:\config\rules.toml"),
            (
                r"\\?\UNC\server\share\rules.toml",
                r"\\server\share\rules.toml",
            ),
            (r"C:\config\rules.toml", r"C:\config\rules.toml"),
        ] {
            assert_eq!(shown(Path::new(path)), text);
            assert_eq!(ordinary(path.into()), Path::new(text));
        }
    }

    #[test]
    fn a_save_that_cannot_replace_its_file_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("settings.toml");
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join("kept"), "").unwrap();
        assert!(write_atomic(&blocked, b"version = 2\n").is_err());
        let left = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(left, ["settings.toml"]);
    }

    #[test]
    fn the_chosen_folder_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let default = dir.path().join("default");
        assert_eq!(read_location(dir.path(), &default), default);
        write_location(dir.path(), Path::new("/somewhere")).unwrap();
        assert_eq!(
            read_location(dir.path(), &default),
            PathBuf::from("/somewhere")
        );
    }

    #[test]
    fn parse_cache_reuses_identical_bytes_and_invalidates_on_any_change() {
        let content = b"version = 1\ninner = 6\nouter = 8\n";
        let first = parse("tiling", content).unwrap();
        let before = PARSE_UNCACHED_CALLS.get();
        let second = parse("tiling", content).unwrap();
        assert_eq!(first, second);
        assert_eq!(PARSE_UNCACHED_CALLS.get(), before);

        let updated = b"version = 1\ninner = 9\nouter = 8\n";
        let third = parse("tiling", updated).unwrap();
        assert_eq!(third["tiling"]["inner"], 9);
        assert_ne!(first, third);

        let broken = b"version = [broken";
        assert!(parse("tiling", broken).is_err());
        let before_err = PARSE_UNCACHED_CALLS.get();
        assert!(parse("tiling", broken).is_err());
        assert_eq!(PARSE_UNCACHED_CALLS.get(), before_err);
    }

    #[test]
    fn removing_or_adding_an_app_rule_keeps_every_other_rule_s_comments() {
        let (_dir, store) = store();
        let first = "# Calculator is tiny
[[rules]]
bundleId = \"com.apple.calculator\"
manage = \"float\" # calc

";
        let rest = "# Slack goes to chat
[[rules]]
bundleId = \"com.slack\"
manage = \"tile\" # slack

# OBS stays out
[[rules]]
bundleId = \"com.obs\"
manage = \"exclude\" # obs
";
        let revision = write_text(&store, "tiling", &format!("version = 1\n\n{first}{rest}"));
        let mut namespace = store.peek_namespace("tiling").unwrap().unwrap();
        let removed = namespace["rules"].as_array_mut().unwrap().remove(0);
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        assert_eq!(
            file_text(&store, "tiling"),
            format!("version = 1\n\n{rest}")
        );

        namespace["rules"]
            .as_array_mut()
            .unwrap()
            .insert(0, removed);
        let revision = store
            .save_namespace("tiling", namespace.clone(), &revision)
            .unwrap();
        let saved = file_text(&store, "tiling");
        assert!(saved.ends_with(rest), "{saved}");
        assert_eq!(
            store.peek_namespace("tiling").unwrap(),
            Some(namespace.clone())
        );

        namespace["rules"][1]["manage"] = json!("float");
        store
            .save_namespace("tiling", namespace, &revision)
            .unwrap();
        assert!(file_text(&store, "tiling").ends_with(&rest.replace("\"tile\"", "\"float\"")));
    }
}
