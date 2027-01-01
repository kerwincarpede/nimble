use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Component;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::moves::{Moved, moves};
use super::*;
use crate::bar::bar_presets;

pub(super) const ROOT: &str = "settings.toml";
pub(super) const VERSION: i64 = 2;
const SNIPPETS: &str = crate::snippets::SETTING;
const LAST_GOOD: &str = "configuration";
const LAST_GOOD_ASIDE: &str = "configuration-before-upgrade";
const LIMIT: usize = 8 * 1024 * 1024;
const TOO_LARGE: &str = "The configuration is too large.";
const MAX_FILES: usize = 128;
const MAX_DEPTH: usize = 32;
const MAX_LINKS: usize = 128;

type Parts = BTreeMap<String, Value>;

#[derive(Deserialize)]
#[serde(untagged)]
enum Include {
    Path(String),
    Section { path: String, into: String },
}

impl Include {
    fn path(&self) -> &str {
        match self {
            Self::Path(path) | Self::Section { path, .. } => path,
        }
    }

    fn mount(&self) -> Result<Vec<String>, ConfigError> {
        match self {
            Self::Path(_) => Ok(Vec::new()),
            Self::Section { into, .. } => {
                let keys = into.split('.').map(str::to_owned).collect::<Vec<_>>();
                if keys.iter().any(|key| key.is_empty()) {
                    return Err(ConfigError::Invalid(format!(
                        "Invalid include section {into:?}."
                    )));
                }
                Ok(keys)
            }
        }
    }
}

#[derive(Clone)]
struct Source {
    path: PathBuf,
    bytes: Vec<u8>,
    table: Arc<toml::Table>,
    mount: Vec<String>,
    children: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Graph {
    sources: Vec<Source>,
    pub(super) dependencies: BTreeSet<PathBuf>,
    observed: BTreeMap<PathBuf, String>,
    total: usize,
    merged: Arc<toml::Table>,
    revision: Option<String>,
    merged_text: Option<Arc<str>>,
}

struct PastEdit {
    before: Parts,
    merged: Arc<toml::Table>,
    writes: Vec<WorkspaceWrite>,
}

const PAST_EDIT_LIMIT: usize = 4;
static PAST_EDITS: std::sync::Mutex<BTreeMap<PathBuf, Vec<PastEdit>>> =
    std::sync::Mutex::new(BTreeMap::new());

fn remember_edit(root: PathBuf, edit: PastEdit) {
    let mut edits = PAST_EDITS.lock().unwrap_or_else(|p| p.into_inner());
    let edits = edits.entry(root).or_default();
    edits.push(edit);
    let extra = edits.len().saturating_sub(PAST_EDIT_LIMIT);
    edits.drain(..extra);
}

const CACHE_LIMIT: usize = if cfg!(test) { 1024 } else { 16 };
const STAT_SETTLE: Duration = Duration::from_millis(50);

#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
    #[cfg(unix)]
    ctime: i64,
    #[cfg(unix)]
    ctime_nsec: i64,
}

impl FileStamp {
    fn from_metadata(meta: &fs::Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            dev: meta.dev(),
            #[cfg(unix)]
            ino: meta.ino(),
            #[cfg(unix)]
            ctime: meta.ctime(),
            #[cfg(unix)]
            ctime_nsec: meta.ctime_nsec(),
        }
    }

    fn settled(&self, captured_at: SystemTime) -> bool {
        self.modified
            .and_then(|mtime| captured_at.duration_since(mtime).ok())
            .is_some_and(|age| age >= STAT_SETTLE)
    }
}

#[derive(Clone)]
struct SourceStamp {
    path: PathBuf,
    link: FileStamp,
    target: Option<FileStamp>,
}

impl SourceStamp {
    fn capture(path: &Path) -> Option<Self> {
        let link_meta = fs::symlink_metadata(path).ok()?;
        let link = FileStamp::from_metadata(&link_meta);
        if link_meta.file_type().is_symlink() {
            let target_meta = fs::metadata(path).ok()?;
            if !target_meta.is_file() {
                return None;
            }
            Some(Self {
                path: path.to_path_buf(),
                link,
                target: Some(FileStamp::from_metadata(&target_meta)),
            })
        } else if link_meta.is_file() {
            Some(Self {
                path: path.to_path_buf(),
                link,
                target: None,
            })
        } else {
            None
        }
    }

    fn matches(&self, captured_at: SystemTime) -> bool {
        let Ok(link_meta) = fs::symlink_metadata(&self.path) else {
            return false;
        };
        if !self.link.settled(captured_at) || FileStamp::from_metadata(&link_meta) != self.link {
            return false;
        }
        match &self.target {
            Some(expected) => {
                if !link_meta.file_type().is_symlink() {
                    return false;
                }
                let Ok(target_meta) = fs::metadata(&self.path) else {
                    return false;
                };
                target_meta.is_file()
                    && expected.settled(captured_at)
                    && FileStamp::from_metadata(&target_meta) == *expected
            }
            None => !link_meta.file_type().is_symlink() && link_meta.is_file(),
        }
    }
}

struct Parsed {
    raw: toml::Table,
    table: Arc<toml::Table>,
    version: Option<toml::Value>,
    include: Option<toml::Value>,
}

type CachedTable = (u64, Vec<u8>, Arc<Parsed>);

static TABLES: Mutex<Vec<CachedTable>> = Mutex::new(Vec::new());

type SourceKey = Vec<(PathBuf, Vec<String>, Vec<u8>)>;

struct CachedGraph {
    root: Option<PathBuf>,
    write_gen: u64,
    captured_at: SystemTime,
    stamps: Vec<SourceStamp>,
    dependencies: BTreeSet<PathBuf>,
    observed: BTreeMap<PathBuf, String>,
    sources: SourceKey,
    merged: Arc<toml::Table>,
    parts: Arc<Result<Parts, ConfigError>>,
    revision: String,
    merged_text: Option<Arc<str>>,
}

static GRAPHS: Mutex<Vec<CachedGraph>> = Mutex::new(Vec::new());

type HeldLastGood = (Arc<str>, Option<(FileStamp, SystemTime)>);
static LAST_GOOD_HOLDS: Mutex<BTreeMap<PathBuf, HeldLastGood>> = Mutex::new(BTreeMap::new());

#[cfg(test)]
thread_local! {
    static GRAPH_BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn remember<T>(cache: &Mutex<Vec<T>>, entry: T) {
    let mut cache = cache.lock().unwrap_or_else(|p| p.into_inner());
    if cache.len() >= CACHE_LIMIT {
        cache.remove(0);
    }
    cache.push(entry);
}

type ReadSource<'a> = dyn FnMut(&Path) -> Result<(PathBuf, Vec<u8>), ConfigError> + 'a;

fn invalid(path: &Path, error: impl std::fmt::Display) -> ConfigError {
    ConfigError::Invalid(format!("{}: {error}", shown(path)))
}

fn parsed(path: &Path, bytes: &[u8]) -> Result<Arc<Parsed>, ConfigError> {
    let hash = fnv1a(bytes);
    if let Some(hit) = TABLES
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|(cached_hash, cached, _)| *cached_hash == hash && cached.as_slice() == bytes)
        .map(|(_, _, parsed)| parsed.clone())
    {
        return Ok(hit);
    }
    let text = std::str::from_utf8(bytes).map_err(|e| invalid(path, e))?;
    let raw: toml::Table = toml::from_str(text).map_err(|e| invalid(path, e))?;
    let mut table = raw.clone();
    let version = table.remove("version");
    let include = table.remove("include");
    let parsed = Arc::new(Parsed {
        raw,
        table: Arc::new(table),
        version,
        include,
    });
    remember(&TABLES, (hash, bytes.to_vec(), parsed.clone()));
    Ok(parsed)
}

fn table(path: &Path, bytes: &[u8]) -> Result<toml::Table, ConfigError> {
    Ok(parsed(path, bytes)?.raw.clone())
}

fn local_path(path: &Path) -> bool {
    match path.components().next() {
        #[cfg(windows)]
        Some(Component::Prefix(prefix)) => {
            use std::path::Prefix;
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) && path.is_absolute()
        }
        _ => !path.to_string_lossy().contains("://"),
    }
}

fn read_disk(path: &Path) -> Result<(PathBuf, Vec<u8>), ConfigError> {
    if !local_path(path) {
        return Err(invalid(path, "Use a local file path."));
    }
    let resolved = fs::canonicalize(path).map_err(|e| invalid(path, e))?;
    let size = if local_path(&resolved) {
        fs::metadata(&resolved)
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|found| found.len())
    } else {
        None
    };
    let Some(size) = size else {
        return Err(invalid(path, "Expected a regular local file."));
    };
    let file = fs::File::open(&resolved).map_err(|e| invalid(path, e))?;
    let mut bytes = Vec::with_capacity(size.min(LIMIT as u64) as usize + 1);
    file.take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(path, e))?;
    Ok((resolved, bytes))
}

fn get<'a>(table: &'a toml::Table, path: &[String]) -> Option<&'a toml::Value> {
    let (key, rest) = path.split_first()?;
    let value = table.get(key)?;
    if rest.is_empty() {
        Some(value)
    } else {
        get(value.as_table()?, rest)
    }
}

fn set(table: &mut toml::Table, at: &[String], value: Option<toml::Value>) {
    let (key, rest) = at.split_first().expect("a key path");
    if rest.is_empty() {
        if let Some(value) = value {
            table.insert(key.clone(), value);
        } else {
            table.remove(key);
        }
        return;
    }
    let child = table
        .entry(key.clone())
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let child = child.as_table_mut().expect("the key has a table parent");
    set(child, rest, value);
    if child.is_empty() {
        table.remove(key);
    }
}

fn holds_nothing(value: &toml::Value) -> bool {
    value
        .as_table()
        .is_some_and(|table| table.values().all(holds_nothing))
}

fn merge(
    merged: &mut toml::Table,
    incoming: &toml::Table,
    prefix: &mut Vec<String>,
) -> Result<(), Vec<String>> {
    for (key, value) in incoming {
        prefix.push(key.clone());
        if let Some(previous) = merged.get_mut(key) {
            match (previous.as_table_mut(), value.as_table()) {
                (Some(previous), Some(incoming)) => merge(previous, incoming, prefix)?,
                _ => return Err(prefix.clone()),
            }
        } else {
            merged.insert(key.clone(), value.clone());
        }
        prefix.pop();
    }
    Ok(())
}

impl Source {
    fn owns(&self, path: &[String]) -> bool {
        if path.starts_with(&self.mount) {
            let relative = &path[self.mount.len()..];
            relative.is_empty() || get(&self.table, relative).is_some()
        } else {
            self.mount.starts_with(path)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Key(String),
    Index(usize),
}

fn steps_in(value: &toml::Value) -> Vec<Step> {
    match value {
        toml::Value::Table(fields) => fields.keys().rev().cloned().map(Step::Key).collect(),
        toml::Value::Array(values) => (0..values.len()).rev().map(Step::Index).collect(),
        _ => Vec::new(),
    }
}

fn step_into<'a>(value: &'a mut toml::Value, step: &Step) -> Option<&'a mut toml::Value> {
    match step {
        Step::Key(key) => value.get_mut(key.as_str()),
        Step::Index(index) => value.get_mut(*index),
    }
}

fn without(value: &toml::Value, place: &[Step]) -> Option<toml::Value> {
    let mut rest = value.clone();
    let (last, parents) = place.split_last()?;
    let parent = parents
        .iter()
        .try_fold(&mut rest, |value, step| step_into(value, step))?;
    match (parent, last) {
        (toml::Value::Table(fields), Step::Key(key)) => drop(fields.remove(key)),
        (toml::Value::Array(values), Step::Index(index)) => drop(values.remove(*index)),
        _ => return None,
    }
    Some(rest)
}

fn place_of_mistake(
    section: &str,
    name: &str,
    value: &toml::Value,
    namespace: &str,
    error: &str,
) -> Vec<Step> {
    let whole = toml::Value::Table([(section.to_owned(), value.clone())].into_iter().collect());
    let blame = |rest: toml::Value| {
        let fields = match rest {
            toml::Value::Table(fields) if section == "leaders" => fields,
            rest => match rest.get(section) {
                Some(toml::Value::Table(fields)) => fields.clone(),
                _ => return Some(0),
            },
        };
        let left = match split(name, fields) {
            Ok(parts) => parts
                .get(namespace)
                .and_then(|value| check_value(namespace, value).err()),
            Err(error) => Some(error.to_string()),
        };
        match left {
            None => Some(0),
            Some(left) if left == error => None,
            Some(left) => Some(1 + u8::from(left.contains("missing field"))),
        }
    };
    let mut place = vec![Step::Key(section.to_owned())];
    let mut held = value.clone();
    loop {
        let found = steps_in(&held)
            .into_iter()
            .filter_map(|step| {
                let inner = [place.as_slice(), std::slice::from_ref(&step)].concat();
                Some((blame(without(&whole, &inner)?)?, step))
            })
            .min_by_key(|(blame, _)| *blame);
        let Some((_, step)) = found else {
            return place;
        };
        let Some(inner) = step_into(&mut held, &step).cloned() else {
            return place;
        };
        held = inner;
        place.push(step);
    }
}

fn start_of(table: &Table, place: &[Step]) -> Option<usize> {
    let (Step::Key(name), rest) = place.split_first()? else {
        return None;
    };
    let (key, item) = table.get_key_value(name)?;
    let named = || key.span().map(|span| span.start);
    match (item, rest) {
        (Item::Table(inner), [_, ..]) => start_of(inner, rest).or_else(named),
        (Item::ArrayOfTables(tables), [Step::Index(index), rest @ ..]) => {
            let inner = tables.get(*index)?;
            start_of(inner, rest).or_else(|| inner.span().map(|span| span.start))
        }
        (Item::Value(value), _) => start_of_value(value, rest),
        _ => named(),
    }
}

fn start_of_value(value: &toml_edit::Value, place: &[Step]) -> Option<usize> {
    let inner = match place.first() {
        Some(Step::Key(key)) => value.as_inline_table().and_then(|table| table.get(key)),
        Some(Step::Index(index)) => value.as_array().and_then(|array| array.get(*index)),
        None => None,
    };
    inner
        .and_then(|inner| start_of_value(inner, &place[1..]))
        .or_else(|| value.span().map(|span| span.start))
}

impl Graph {
    fn read(&mut self, root: &Path, source: &mut ReadSource<'_>) -> Result<Parts, ConfigError> {
        (*self.read_shared(root, source)).clone()
    }

    fn read_shared(
        &mut self,
        root: &Path,
        source: &mut ReadSource<'_>,
    ) -> Arc<Result<Parts, ConfigError>> {
        self.read_shared_with_stamps(root, source, None)
    }

    fn read_shared_with_stamps(
        &mut self,
        root: &Path,
        source: &mut ReadSource<'_>,
        disk_root: Option<&Path>,
    ) -> Arc<Result<Parts, ConfigError>> {
        let write_gen = WRITE_GENERATION.load(Ordering::Acquire);
        let captured_at = SystemTime::now();
        if let Err(error) = self.visit(root, Vec::new(), &mut Vec::new(), source) {
            return Arc::new(Err(error));
        }
        let stamps = disk_root
            .map(|_| {
                self.dependencies
                    .iter()
                    .map(|path| SourceStamp::capture(path))
                    .collect::<Option<Vec<_>>>()
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let same = |cached: &SourceKey| {
            cached.len() == self.sources.len()
                && cached
                    .iter()
                    .zip(&self.sources)
                    .all(|((path, mount, bytes), source)| {
                        *path == source.path && *mount == source.mount && *bytes == source.bytes
                    })
        };
        {
            let mut graphs = GRAPHS.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(hit) = graphs.iter_mut().find(|cached| same(&cached.sources)) {
                if let Some(disk_root) = disk_root
                    && !stamps.is_empty()
                {
                    hit.root = Some(disk_root.to_path_buf());
                    hit.write_gen = write_gen;
                    hit.captured_at = captured_at;
                    hit.stamps = stamps;
                    hit.dependencies = self.dependencies.clone();
                    hit.observed = self.observed.clone();
                }
                self.merged = hit.merged.clone();
                self.revision = Some(hit.revision.clone());
                self.merged_text.clone_from(&hit.merged_text);
                return hit.parts.clone();
            }
        }
        #[cfg(test)]
        GRAPH_BUILDS.set(GRAPH_BUILDS.get() + 1);
        let parts = Arc::new(self.merge_sources());
        let revision = self.revision(&parts);
        let merged_text: Option<Arc<str>> = (*parts).as_ref().ok().and_then(|_| {
            let mut merged = (*self.merged).clone();
            merged.insert("version".into(), toml::Value::Integer(VERSION));
            toml::to_string(&merged).ok().map(Arc::from)
        });
        remember(
            &GRAPHS,
            CachedGraph {
                root: disk_root
                    .filter(|_| !stamps.is_empty())
                    .map(Path::to_path_buf),
                write_gen,
                captured_at,
                stamps,
                dependencies: self.dependencies.clone(),
                observed: self.observed.clone(),
                sources: self
                    .sources
                    .iter()
                    .map(|source| {
                        (
                            source.path.clone(),
                            source.mount.clone(),
                            source.bytes.clone(),
                        )
                    })
                    .collect(),
                merged: self.merged.clone(),
                parts: parts.clone(),
                revision: revision.clone(),
                merged_text: merged_text.clone(),
            },
        );
        self.revision = Some(revision);
        self.merged_text = merged_text;
        parts
    }

    fn fast_cached(root: &Path) -> Option<(Self, Arc<Result<Parts, ConfigError>>)> {
        if !local_path(root) {
            return None;
        }
        let write_gen = WRITE_GENERATION.load(Ordering::Acquire);
        let graphs = GRAPHS.lock().unwrap_or_else(|p| p.into_inner());
        let hit = graphs.iter().rev().find(|cached| {
            cached.root.as_deref() == Some(root)
                && cached.write_gen == write_gen
                && !cached.stamps.is_empty()
        })?;
        if !hit
            .stamps
            .iter()
            .all(|stamp| stamp.matches(hit.captured_at))
        {
            return None;
        }
        let graph = Self {
            sources: Vec::new(),
            dependencies: hit.dependencies.clone(),
            observed: hit.observed.clone(),
            total: 0,
            merged: hit.merged.clone(),
            revision: Some(hit.revision.clone()),
            merged_text: hit.merged_text.clone(),
        };
        Some((graph, hit.parts.clone()))
    }

    fn merge_sources(&mut self) -> Result<Parts, ConfigError> {
        for (index, entry) in self.sources.iter().enumerate() {
            let mut item = toml::Value::Table((*entry.table).clone());
            for key in entry.mount.iter().rev() {
                item = toml::Value::Table([(key.clone(), item)].into_iter().collect());
            }
            if let Err(path) = merge(
                Arc::make_mut(&mut self.merged),
                item.as_table().unwrap(),
                &mut Vec::new(),
            ) {
                let previous = self.sources[..index]
                    .iter()
                    .find(|source| source.owns(&path));
                return Err(invalid(
                    &entry.path,
                    format!(
                        "{} is also defined in {}.",
                        path.join("."),
                        previous.map_or_else(|| ROOT.into(), |source| shown(&source.path))
                    ),
                ));
            }
        }
        self.drop_emptied_leaders();
        self.parts()
    }

    fn drop_emptied_leaders(&mut self) {
        for source in &self.sources {
            if source.mount.len() < 2 || source.mount[0] != "leaders" {
                continue;
            }
            let leader = &source.mount[..2];
            if get(&self.merged, leader).is_some_and(holds_nothing) {
                set(Arc::make_mut(&mut self.merged), leader, None);
            }
        }
    }

    fn visit(
        &mut self,
        path: &Path,
        mount: Vec<String>,
        stack: &mut Vec<PathBuf>,
        source: &mut ReadSource<'_>,
    ) -> Result<usize, ConfigError> {
        if stack.len() >= MAX_DEPTH || self.sources.len() >= MAX_FILES {
            return Err(invalid(path, "Too many included files."));
        }
        self.dependencies.insert(path.into());
        let (resolved, bytes) = source(path)?;
        self.dependencies.insert(resolved.clone());
        self.observed
            .insert(resolved.clone(), revision(Some(&bytes)));
        if stack.contains(&resolved) {
            let cycle = stack
                .iter()
                .chain([&resolved])
                .map(|path| shown(path))
                .collect::<Vec<_>>();
            return Err(invalid(
                path,
                format!("Include cycle: {}.", cycle.join(" → ")),
            ));
        }
        if self.sources.iter().any(|s| s.path == resolved) {
            return Err(invalid(path, "This file is included more than once."));
        }
        self.total += bytes.len();
        if self.total > LIMIT {
            return Err(invalid(path, TOO_LARGE));
        }

        let parsed = parsed(&resolved, &bytes)?;
        let version = parsed.version.as_ref();
        if let Some(version) = version {
            let number = version
                .as_integer()
                .ok_or_else(|| invalid(path, "Expected a version number."))?;
            if number > VERSION {
                return Err(ConfigError::NewerVersion(
                    u32::try_from(number).unwrap_or(u32::MAX),
                ));
            }
        }
        if stack.is_empty() && version.and_then(|v| v.as_integer()) != Some(VERSION) {
            return Err(invalid(path, "Expected version = 2 in settings.toml."));
        }
        let includes = parsed
            .include
            .clone()
            .map(|value| value.try_into::<Vec<Include>>())
            .transpose()
            .map_err(|e| invalid(path, e))?
            .unwrap_or_default();
        let index = self.sources.len();
        self.sources.push(Source {
            path: resolved.clone(),
            bytes,
            table: parsed.table.clone(),
            mount: mount.clone(),
            children: Vec::new(),
        });
        let parent = resolved.parent().unwrap_or(Path::new(""));
        stack.push(resolved.clone());
        for include in includes {
            let child_path = Path::new(include.path());
            if child_path.as_os_str().is_empty() || !local_path(child_path) {
                return Err(invalid(path, "Each include needs a local file path."));
            }
            let mut child_mount = mount.clone();
            child_mount.extend(include.mount().map_err(|e| invalid(path, e))?);
            let child = self.visit(&parent.join(child_path), child_mount, stack, source)?;
            self.sources[index].children.push(child);
        }
        stack.pop();
        Ok(index)
    }

    fn parts(&self) -> Result<Parts, ConfigError> {
        let mut result = BTreeMap::new();
        let mut snippets = self.snippets()?;
        for (section, name) in [
            ("settings", "settings"),
            ("tiling", "tiling"),
            ("benches", "benches"),
            ("leaders", "leaders"),
        ] {
            let empty = toml::Value::Table(toml::Table::new());
            let snippets = snippets.take_if(|_| section == "settings");
            let Some(value) = self
                .merged
                .get(section)
                .or(snippets.as_ref().map(|_| &empty))
            else {
                continue;
            };
            let keys = [section.to_owned()];
            let location = self
                .sources
                .iter()
                .find(|source| source.owns(&keys))
                .map(|source| source.path.as_path())
                .unwrap_or(Path::new(ROOT));
            let mut fields = if section == "leaders" {
                [(section.into(), value.clone())].into_iter().collect()
            } else {
                value
                    .as_table()
                    .cloned()
                    .ok_or_else(|| invalid(location, format!("{section} must be a table.")))?
            };
            if section == "settings" && fields.contains_key(SNIPPETS) {
                let place = [
                    Step::Key(section.to_owned()),
                    Step::Key(SNIPPETS.to_owned()),
                ];
                let error = "Put your snippets under [snippets], not [settings.snippets].";
                return Err(self.mistake_at(&place, location, error));
            }
            if let Some(snippets) = snippets {
                fields.insert(SNIPPETS.into(), snippets);
            }
            for (namespace, found) in split(name, fields).map_err(|e| invalid(location, e))? {
                if let Err(error) = check_value(&namespace, &found) {
                    let place = place_of_mistake(section, name, value, &namespace, &error);
                    return Err(self.mistake_at(&place, location, &error));
                }
                result.insert(namespace, found);
            }
        }
        Ok(result)
    }

    fn snippets(&self) -> Result<Option<toml::Value>, ConfigError> {
        let Some(saved) = self.merged.get(SNIPPETS) else {
            return Ok(None);
        };
        let Some(entries) = saved.as_table() else {
            let place = [Step::Key(SNIPPETS.to_owned())];
            return Err(self.mistake_at(&place, Path::new(ROOT), "snippets must be a table."));
        };
        for (name, entry) in entries {
            if let Err(error) = crate::snippets::check(name, entry) {
                let place = [Step::Key(SNIPPETS.to_owned()), Step::Key(name.clone())];
                return Err(self.mistake_at(&place, Path::new(ROOT), &error));
            }
        }
        Ok(Some(saved.clone()))
    }

    fn mistake_at(&self, place: &[Step], location: &Path, error: &str) -> ConfigError {
        let keys = place
            .iter()
            .map_while(|step| match step {
                Step::Key(key) => Some(key.clone()),
                Step::Index(_) => None,
            })
            .collect::<Vec<_>>();
        let Some(source) = self.sources.iter().find(|source| source.owns(&keys)) else {
            return invalid(location, error);
        };
        let start = place
            .get(source.mount.len()..)
            .filter(|place| !place.is_empty())
            .and_then(|place| {
                let text = std::str::from_utf8(&source.bytes).ok()?;
                let document = toml_edit::Document::parse(text).ok()?;
                Some(line_column(text, start_of(document.as_table(), place)?))
            });
        match start {
            Some((line, column)) => invalid(
                &source.path,
                format!("line {line}, column {column}: {error}"),
            ),
            None => invalid(&source.path, error),
        }
    }

    fn revision(&self, result: &Result<Parts, ConfigError>) -> String {
        if let Some(revision) = &self.revision {
            return revision.clone();
        }
        let mut stamp = Vec::new();
        for (path, revision) in &self.observed {
            stamp.extend_from_slice(path.as_os_str().as_encoded_bytes());
            stamp.push(0);
            stamp.extend_from_slice(revision.as_bytes());
            stamp.push(0);
        }
        if let Err(error) = result {
            stamp.extend_from_slice(error.to_string().as_bytes());
        }
        let whole = revision(Some(&stamp));
        let parts = result.as_ref().ok();
        let mut output = format!("graph={whole}");
        for (file, namespaces) in FILES {
            let value = if let Some(parts) = parts {
                let values = namespaces
                    .iter()
                    .map(|name| parts.get(*name))
                    .collect::<Vec<_>>();
                let bytes =
                    serde_json::to_vec(&values).expect("configuration values are serializable");
                revision(Some(&bytes))
            } else {
                whole.clone()
            };
            output.push_str(&format!(";{file}={value}"));
        }
        output
    }

    fn owner(&self, path: &[String], exists: bool) -> usize {
        let start = if exists { path.len() } else { path.len() - 1 };
        for len in (1..=start).rev() {
            let mut owners = self.sources.iter().enumerate().filter(|(_, source)| {
                path[..len].starts_with(&source.mount) && source.owns(&path[..len])
            });
            if let Some((owner, _)) = owners.next() {
                return if owners.next().is_none() { owner } else { 0 };
            }
        }
        0
    }

    fn writes(
        &self,
        root: &Path,
        before: &Parts,
        after: &Parts,
    ) -> Result<Vec<WorkspaceWrite>, ConfigError> {
        let mut desired = (*self.merged).clone();
        for (section, name) in [
            ("settings", "settings"),
            ("tiling", "tiling"),
            ("benches", "benches"),
            ("leaders", "leaders"),
        ] {
            if held(name)
                .iter()
                .all(|key| before.get(*key) == after.get(*key))
            {
                continue;
            }
            let existing = if name == "leaders" {
                Some(&*self.merged)
            } else {
                self.merged.get(section).and_then(toml::Value::as_table)
            };
            let mut fields = join(name, after, existing)?;
            fields.remove("version");
            if name == "settings" {
                match fields.remove(SNIPPETS) {
                    Some(snippets) => desired.insert(SNIPPETS.into(), snippets),
                    None => desired.remove(SNIPPETS),
                };
            }
            if name == "leaders" {
                if let Some(leaders) = fields.remove(section) {
                    desired.insert(section.into(), leaders);
                } else {
                    desired.remove(section);
                }
            } else if fields.is_empty() {
                desired.remove(section);
            } else {
                desired.insert(section.into(), toml::Value::Table(fields));
            }
        }
        let mut moves = moves(&self.merged, &desired);
        moves.retain(|moved| {
            !self.sources.iter().any(|source| {
                source.mount.len() > moved.within.len() && source.mount.starts_with(&moved.within)
            })
        });
        let renamed = self.with_moves(&moves);
        let mut tables = renamed
            .sources
            .iter()
            .map(|entry| (*entry.table).clone())
            .collect::<Vec<_>>();
        renamed.distribute(&renamed.merged, &desired, &mut Vec::new(), &mut tables);
        let moved = crate::runtime::leaders_file::moved_keys(&renamed.merged, &desired);
        let writes = self
            .sources
            .iter()
            .zip(tables)
            .filter(|(entry, fields)| !moved.is_empty() || *entry.table != *fields)
            .map(|(entry, mut fields)| {
                let text =
                    std::str::from_utf8(&entry.bytes).map_err(|e| invalid(&entry.path, e))?;
                let mut doc = text
                    .parse::<DocumentMut>()
                    .map_err(|e| invalid(&entry.path, e))?;
                let mut raw = table(&entry.path, &entry.bytes)?;
                for key in ["version", "include"] {
                    if let Some(value) = raw.remove(key) {
                        fields.insert(key.into(), value);
                    }
                }
                for moved in &moves {
                    if let Some(within) = moved.within.strip_prefix(entry.mount.as_slice()) {
                        moved.apply_to_document(&mut doc, within);
                    }
                }
                merge_table(doc.as_table_mut(), &fields, 1);
                for (path, order) in &moved {
                    if let Some(within) = path.strip_prefix(entry.mount.as_slice()) {
                        crate::runtime::leaders_file::order_keys(&mut doc, within, order);
                    }
                }
                Ok(WorkspaceWrite {
                    name: entry.path.display().to_string(),
                    path: Some(entry.path.clone()),
                    before: Some(entry.bytes.clone()),
                    after: document_text(doc, text).into_bytes(),
                })
            })
            .filter(|write: &Result<WorkspaceWrite, ConfigError>| {
                !write
                    .as_ref()
                    .is_ok_and(|write| write.before.as_ref() == Some(&write.after))
            })
            .collect::<Result<Vec<_>, ConfigError>>()?;
        self.verify_writes(&writes, root, desired)?;
        Ok(writes)
    }

    fn with_moves(&self, moves: &[Moved]) -> Self {
        let mut merged = (*self.merged).clone();
        for moved in moves {
            moved.apply(&mut merged, &moved.within);
        }
        let sources = self
            .sources
            .iter()
            .map(|source| {
                let mut table = (*source.table).clone();
                for moved in moves {
                    if let Some(within) = moved.within.strip_prefix(source.mount.as_slice()) {
                        moved.apply(&mut table, within);
                    }
                }
                Source {
                    path: source.path.clone(),
                    bytes: Vec::new(),
                    table: Arc::new(table),
                    mount: source.mount.clone(),
                    children: source.children.clone(),
                }
            })
            .collect();
        Self {
            sources,
            merged: Arc::new(merged),
            ..Self::default()
        }
    }

    fn take_back(&self, root: &Path, after: &Parts) -> Option<Vec<WorkspaceWrite>> {
        let edits = PAST_EDITS.lock().unwrap_or_else(|p| p.into_inner());
        edits.get(root)?.iter().rev().find_map(|edit| {
            if edit.before != *after {
                return None;
            }
            let writes = edit
                .writes
                .iter()
                .map(|write| {
                    let as_left = self.sources.iter().any(|source| {
                        write.path.as_ref() == Some(&source.path) && source.bytes == write.after
                    });
                    let original = write.before.clone().filter(|bytes| !bytes.is_empty())?;
                    as_left.then(|| WorkspaceWrite {
                        name: write.name.clone(),
                        path: write.path.clone(),
                        before: Some(write.after.clone()),
                        after: original,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            self.verify_writes(&writes, root, (*edit.merged).clone())
                .is_ok()
                .then_some(writes)
        })
    }

    fn distribute(
        &self,
        old: &toml::Table,
        new: &toml::Table,
        prefix: &mut Vec<String>,
        tables: &mut [toml::Table],
    ) {
        let keys = new
            .keys()
            .chain(old.keys().filter(|key| !new.contains_key(*key)));
        for key in keys {
            let previous = old.get(key);
            let next = new.get(key);
            if previous == next {
                continue;
            }
            prefix.push(key.clone());
            let empty = toml::Table::new();
            match (previous, next) {
                (Some(toml::Value::Table(before)), Some(toml::Value::Table(after))) => {
                    self.distribute(before, after, prefix, tables);
                }
                (Some(toml::Value::Table(before)), None) if !before.is_empty() => {
                    self.distribute(before, &empty, prefix, tables);
                }
                _ => {
                    let owner = self.owner(prefix, previous.is_some());
                    let mount = &self.sources[owner].mount;
                    if prefix.starts_with(mount) && prefix.len() > mount.len() {
                        set(&mut tables[owner], &prefix[mount.len()..], next.cloned());
                    } else if prefix == mount {
                        tables[owner] = next
                            .and_then(toml::Value::as_table)
                            .cloned()
                            .unwrap_or_default();
                    }
                }
            }
            prefix.pop();
        }
    }
}

impl ConfigStore {
    pub(crate) fn uses_includes(&self) -> bool {
        if self.last_good(LAST_GOOD).exists() {
            return true;
        }
        let root = self.folder.join(ROOT);
        read_disk(&root)
            .ok()
            .and_then(|(_, bytes)| parsed(&root, &bytes).ok())
            .is_some_and(|parsed| {
                parsed.include.is_some()
                    || parsed
                        .version
                        .as_ref()
                        .and_then(toml::Value::as_integer)
                        .is_some_and(|version| version >= VERSION)
            })
    }

    pub(super) fn included(&self) -> (Graph, Result<Parts, ConfigError>) {
        let root = self.folder.join(ROOT);
        let mut graph = Graph::default();
        let result = graph.read_shared_with_stamps(&root, &mut read_disk, Some(&root));
        (graph, (*result).clone())
    }

    fn included_shared(&self) -> (Graph, Arc<Result<Parts, ConfigError>>) {
        let root = self.folder.join(ROOT);
        if let Some(cached) = Graph::fast_cached(&root) {
            return cached;
        }
        let mut graph = Graph::default();
        let result = graph.read_shared_with_stamps(&root, &mut read_disk, Some(&root));
        (graph, result)
    }

    pub(super) fn included_namespace(&self, namespace: &str) -> Result<Option<Value>, ConfigError> {
        match &*self.included_shared().1 {
            Ok(parts) => Ok(parts.get(namespace).cloned()),
            Err(error) => Err(error.clone()),
        }
    }

    pub(super) fn read_included_namespace(
        &self,
        namespace: &str,
        trust_unchanged: bool,
    ) -> Result<super::Recovered, ConfigError> {
        let (graph, result) = self.included_shared();
        match &*result {
            Ok(parts) => {
                self.refresh_last_good(graph, trust_unchanged)?;
                Ok((parts.get(namespace).cloned(), None))
            }
            Err(_) => {
                let mut snapshot = self.include_snapshot(true)?;
                let value = snapshot.document.namespaces.remove(namespace);
                Ok((value, snapshot.recovered_from))
            }
        }
    }

    fn refresh_last_good(&self, graph: Graph, trust_unchanged: bool) -> Result<(), ConfigError> {
        let text: Arc<str> = match graph.merged_text {
            Some(text) => text,
            None => {
                let mut merged = Arc::unwrap_or_clone(graph.merged);
                merged.insert("version".into(), toml::Value::Integer(VERSION));
                toml::to_string(&merged)
                    .map_err(|e| invalid(Path::new(ROOT), e))?
                    .into()
            }
        };
        let backup = self.last_good(LAST_GOOD);
        let mut holds = LAST_GOOD_HOLDS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((held, stamp)) = holds.get(&backup)
            && **held == *text
        {
            if trust_unchanged {
                return Ok(());
            }
            if let Some((expected, captured_at)) = stamp
                && expected.settled(*captured_at)
                && fs::metadata(&backup)
                    .ok()
                    .filter(fs::Metadata::is_file)
                    .is_some_and(|meta| FileStamp::from_metadata(&meta) == *expected)
            {
                return Ok(());
            }
        }
        if fs::read(&backup).ok().as_deref() == Some(text.as_bytes())
            || write_atomic(&backup, text.as_bytes()).is_ok()
        {
            let stamp = fs::metadata(&backup)
                .ok()
                .filter(fs::Metadata::is_file)
                .map(|meta| (FileStamp::from_metadata(&meta), SystemTime::now()));
            holds.insert(backup, (text, stamp));
        } else {
            holds.remove(&backup);
        }
        Ok(())
    }

    pub(super) fn include_snapshot(&self, refresh: bool) -> Result<ConfigSnapshot, ConfigError> {
        let (graph, result) = self.included();
        let revision = graph.revision(&result);
        let (namespaces, recovered_from) = match result {
            Ok(parts) => {
                if refresh {
                    self.refresh_last_good(graph, false)?;
                }
                (parts, None)
            }
            Err(error @ ConfigError::NewerVersion(_)) => return Err(error),
            Err(error) => {
                let backup = self.last_good(LAST_GOOD);
                let (path, bytes) = read_disk(&backup).map_err(|_| error.clone())?;
                let mut graph = Graph::default();
                let parts = graph
                    .read(&path, &mut |_| Ok((path.clone(), bytes.clone())))
                    .map_err(|_| error.clone())?;
                (parts, Some(error.to_string()))
            }
        };
        Ok(ConfigSnapshot {
            folder: self.folder.display().to_string(),
            revision,
            document: ConfigDocument {
                namespaces,
                ..ConfigDocument::default()
            },
            recovered_from,
            bench_error: None,
            upgrade_error: None,
        })
    }

    pub(super) fn include_revision(&self) -> String {
        let (graph, result) = self.included_shared();
        graph.revision(&result)
    }

    pub(crate) fn include_watch_state(&self) -> (BTreeSet<PathBuf>, String, bool) {
        let (graph, result) = self.included_shared();
        let revision = graph.revision(&result);
        (watched_paths(graph.dependencies), revision, result.is_ok())
    }

    pub(super) fn include_edit(
        &self,
        based_on: Option<&str>,
        related: &[&str],
        data: Option<&Path>,
        edit: impl FnOnce(&mut Parts) -> Result<(), ConfigError>,
        prepare: impl FnOnce() -> Result<Option<Vec<u8>>, ConfigError>,
    ) -> Result<String, ConfigError> {
        let (graph, result) = self.included();
        let on_disk = graph.revision(&result);
        if based_on.is_some_and(|old| {
            if related.is_empty() {
                old != on_disk
            } else {
                related
                    .iter()
                    .any(|name| revision_part(old, name) != revision_part(&on_disk, name))
            }
        }) {
            return Err(ConfigError::Conflict { on_disk });
        }
        let before = result.map_err(|e| ConfigError::Broken(e.to_string()))?;
        let mut after = before.clone();
        edit(&mut after)?;
        let root = self.folder.join(ROOT);
        let mut writes = match graph.take_back(&root, &after) {
            Some(writes) => writes,
            None => graph.writes(&root, &before, &after)?,
        };
        let past = PastEdit {
            before,
            merged: graph.merged.clone(),
            writes: writes.clone(),
        };
        if let (Some(data), Some(after)) = (data, prepare()?) {
            writes.push(WorkspaceWrite {
                name: RECOVERY_JOURNAL.into(),
                path: None,
                before: read_optional(&data.join(RECOVERY_JOURNAL))?,
                after,
            });
        }
        if writes.is_empty() {
            return Ok(on_disk);
        }
        let latest = self.include_revision();
        if latest != on_disk {
            return Err(ConfigError::Conflict { on_disk: latest });
        }
        self.check_writable(data.unwrap_or(&self.folder), &writes)?;
        if let Some(data) = data {
            let intent = WorkspaceIntent {
                folder: self.folder.clone(),
                writes,
            };
            if let Err(error) = self.commit_workspace_edit(data, &intent, || Ok(())) {
                let _ = settle_workspace_edit(data, Replay::Undo);
                return Err(error);
            }
        } else {
            self.finish_workspace_edit(&self.folder, &writes, || Ok(()))?;
        }
        remember_edit(root, past);
        set_edit_notice(None);
        Ok(self.include_snapshot(true)?.revision)
    }
}

impl Graph {
    fn verify_writes(
        &self,
        writes: &[WorkspaceWrite],
        root: &Path,
        mut expected: toml::Table,
    ) -> Result<(), ConfigError> {
        if writes.is_empty() && *self.merged == expected {
            return Ok(());
        }
        let mut candidate = Graph::default();
        candidate.read(root, &mut |path| {
            let resolved = fs::canonicalize(path).map_err(io)?;
            let source = self
                .sources
                .iter()
                .find(|entry| entry.path == resolved)
                .ok_or_else(|| invalid(path, "The include changed while saving."))?;
            let bytes = writes
                .iter()
                .find(|write| write.path.as_ref() == Some(&resolved))
                .map_or(&source.bytes, |write| &write.after);
            Ok((resolved, bytes.clone()))
        })?;
        fn remove_empty_tables(table: &mut toml::Table) {
            table.retain(|_, value| {
                if let Some(table) = value.as_table_mut() {
                    remove_empty_tables(table);
                    !table.is_empty()
                } else {
                    true
                }
            });
        }
        remove_empty_tables(Arc::make_mut(&mut candidate.merged));
        remove_empty_tables(&mut expected);
        if *candidate.merged != expected {
            return Err(invalid(
                root,
                "Could not save the changes to their source files.",
            ));
        }
        Ok(())
    }
}

pub(crate) fn watched_paths(mut paths: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    let mut waiting = paths.iter().cloned().collect::<Vec<_>>();
    let mut links = BTreeSet::new();
    while let Some(path) = waiting.pop() {
        for step in path.ancestors() {
            let Some(folder) = step
                .parent()
                .filter(|folder| folder.parent().is_some() && links.len() < MAX_LINKS)
            else {
                break;
            };
            if let Ok(target) = fs::read_link(step)
                && links.insert(step.to_path_buf())
            {
                waiting.push(folder.join(target));
            }
        }
    }
    paths.extend(links);
    let resolved = paths
        .iter()
        .filter_map(|path| {
            path.ancestors().skip(1).find_map(|parent| {
                let directory = fs::canonicalize(parent).ok()?;
                let suffix = path.strip_prefix(parent).ok()?;
                Some(directory.join(suffix))
            })
        })
        .collect::<Vec<_>>();
    paths.extend(resolved);
    paths
}

type Bundle = BTreeMap<PathBuf, Vec<u8>>;

fn legacy_root(
    root: &Path,
    bytes: Option<&[u8]>,
    files: impl IntoIterator<Item = (String, Option<&'static str>)>,
    schema: &str,
) -> Result<Vec<u8>, ConfigError> {
    let text = std::str::from_utf8(bytes.unwrap_or_default()).map_err(|e| invalid(root, e))?;
    let mut old = text.parse::<DocumentMut>().map_err(|e| invalid(root, e))?;
    let trailing = old.trailing().as_str().unwrap_or_default().to_owned();
    let version_key = old.key("version").cloned();
    let version_value = old.remove("version");
    let mut doc = format!("#:schema {schema}\nversion = {VERSION}\n")
        .parse::<DocumentMut>()
        .expect("root template is TOML");
    let mut doc_version = doc.key_mut("version").expect("the template has a version");
    if let Some(key) = version_key {
        let prior = key
            .leaf_decor()
            .prefix()
            .and_then(|part| part.as_str())
            .unwrap_or_default();
        let mut prefix = format!("#:schema {schema}\n");
        prefix.extend(
            prior
                .split_inclusive('\n')
                .filter(|line| !line.trim_start().starts_with("#:schema")),
        );
        doc_version.leaf_decor_mut().set_prefix(prefix);
    }
    if let Some(Item::Value(old)) = version_value
        && let Some(Item::Value(new)) = doc.get_mut("version")
    {
        *new.decor_mut() = old.decor().clone();
    }
    let mut includes = toml_edit::Array::new();
    for (path, into) in files {
        if let Some(into) = into {
            let mut entry = toml_edit::InlineTable::new();
            entry.insert("path", path.into());
            entry.insert("into", into.into());
            includes.push(entry);
        } else {
            includes.push(path);
        }
    }
    if !includes.is_empty() {
        doc.insert("include", toml_edit::value(includes));
    }
    if !old.is_empty() {
        let mut settings = old.into_table();
        settings.decor_mut().set_prefix("\n");
        doc.insert("settings", Item::Table(settings));
    }
    doc.set_trailing(
        trailing
            .lines()
            .filter(|line| !line.starts_with("#:schema"))
            .map(|line| format!("{line}\n"))
            .collect::<String>(),
    );
    Ok(document_text(doc, text).into_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpgradeMoment {
    BeforeReading,
    BeforeWriting,
    AfterWriting,
}

#[cfg(test)]
type UpgradeHook = Box<dyn FnOnce() -> Result<(), ConfigError>>;

#[cfg(test)]
thread_local! {
    static UPGRADE_HOOK: std::cell::RefCell<Option<(UpgradeMoment, UpgradeHook)>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn during_upgrade(
    moment: UpgradeMoment,
    hook: impl FnOnce() -> Result<(), ConfigError> + 'static,
) {
    UPGRADE_HOOK.with(|cell| *cell.borrow_mut() = Some((moment, Box::new(hook))));
}

#[cfg(test)]
fn upgrade_moment(moment: UpgradeMoment) -> Result<(), ConfigError> {
    let hook = UPGRADE_HOOK.with(|cell| {
        let mut slot = cell.borrow_mut();
        match slot.take() {
            Some((at, hook)) if at == moment => Some(hook),
            other => {
                *slot = other;
                None
            }
        }
    });
    hook.map_or(Ok(()), |hook| hook())
}

#[cfg(not(test))]
fn upgrade_moment(_moment: UpgradeMoment) -> Result<(), ConfigError> {
    Ok(())
}

fn changed_sections(expected: &Parts, actual: &Parts) -> String {
    let changed = expected
        .keys()
        .chain(actual.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|key| expected.get(*key) != actual.get(*key))
        .map(|key| format!("[{key}]"))
        .collect::<Vec<_>>();
    format!(
        "The upgrade would change {} {}, so Nimble left the files as they are.",
        if changed.len() == 1 {
            "the section"
        } else {
            "the sections"
        },
        changed.join(", ")
    )
}

fn legacy_mount(name: &str) -> Option<&'static str> {
    match name {
        "tiling" => Some("tiling"),
        BENCHES | LEGACY_BENCHES => Some("benches"),
        _ => None,
    }
}

fn relative_to(path: &Path, parent: &Path) -> PathBuf {
    let shared = path
        .components()
        .zip(parent.components())
        .take_while(|(left, right)| left == right)
        .count();
    if shared == 0 {
        return path.to_path_buf();
    }
    let mut relative = parent
        .components()
        .skip(shared)
        .map(|_| "..")
        .collect::<PathBuf>();
    relative.extend(path.components().skip(shared));
    relative
}

impl ConfigStore {
    pub(crate) fn upgrade_configuration(&self) -> Result<(), ConfigError> {
        let _guard = write_guard();
        self.check_workspace_edit()?;
        if self.uses_includes() {
            return Ok(());
        }
        let root = self.folder.join(ROOT);
        let original = read_optional(&root)?;
        let root_target = if original.is_some() {
            fs::canonicalize(&root).map_err(io)?
        } else {
            fs::create_dir_all(&self.folder).map_err(io)?;
            fs::canonicalize(&self.folder).map_err(io)?.join(ROOT)
        };
        let parent = root_target.parent().unwrap_or(&self.folder);
        let legacy = Self::active_files(Some(self.bench_file()?));
        let mut paths = Vec::new();
        let mut expected = Parts::new();
        let carried = if original.is_none() {
            self.settings_set_aside()
        } else {
            None
        };
        if let Some(settings) = &carried {
            expected.extend(parse("settings", settings)?);
        }
        for (name, _) in legacy {
            if let Some(bytes) = self.read(name)? {
                expected.extend(parse(name, &bytes).map_err(|error| match error {
                    ConfigError::NewerVersion(version) => ConfigError::NewerVersion(version),
                    _ => ConfigError::Invalid(problem(name, &bytes)),
                })?);
                if name != "settings" {
                    let path = fs::canonicalize(self.file(name)).map_err(io)?;
                    let relative = relative_to(&path, parent);
                    paths.push((relative.to_string_lossy().into_owned(), legacy_mount(name)));
                }
            }
        }
        let contents = legacy_root(
            &root,
            original.as_deref().or(carried.as_deref()),
            paths,
            &self.include_schema(),
        )?;
        upgrade_moment(UpgradeMoment::BeforeReading)?;
        let mut graph = Graph::default();
        let actual = graph.read(&root, &mut |path| {
            if path == root {
                Ok((root_target.clone(), contents.clone()))
            } else {
                read_disk(path)
            }
        })?;
        if actual != expected {
            return Err(ConfigError::NotUpgraded(changed_sections(
                &expected, &actual,
            )));
        }
        if let Some(original) = &original {
            write_atomic(&self.last_good("settings-before-includes"), original)?;
        }
        check_link_writable(&root)?;
        upgrade_moment(UpgradeMoment::BeforeWriting)?;
        if read_optional(&root)? != original {
            return Err(ConfigError::Conflict {
                on_disk: self.current_revision()?,
            });
        }
        note_seen(&root, &revision(Some(&contents)));
        write_atomic(&root, &contents)?;
        if let Err(error) =
            upgrade_moment(UpgradeMoment::AfterWriting).and_then(|()| self.include_snapshot(true))
        {
            self.restore_root(&root, &contents, original.as_deref());
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn deleted(&self) -> bool {
        self.last_good(LAST_GOOD).exists() && matches!(self.present("settings"), Ok(false))
    }

    fn holds_other_files(&self) -> bool {
        let known = |name: &str| {
            FILES.iter().any(|(file, _)| name == file_name(file))
                || name.ends_with(".schema.json")
                || name.ends_with(".last-good.toml")
                || [
                    bar_presets::FOLDER,
                    "computers.toml",
                    ".DS_Store",
                    "desktop.ini",
                    "Thumbs.db",
                ]
                .contains(&name)
        };
        match fs::read_dir(&self.folder) {
            Ok(entries) => entries
                .into_iter()
                .any(|entry| entry.is_ok_and(|entry| !known(&entry.file_name().to_string_lossy()))),
            Err(_) => fs::symlink_metadata(&self.folder).is_ok(),
        }
    }

    fn part_arrived_in(folder: &Path, subfolders: bool) -> bool {
        let Ok(entries) = fs::read_dir(folder) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                return subfolders
                    && [format!(".{ROOT}."), format!(".syncthing.{ROOT}.")]
                        .iter()
                        .any(|arriving| name.starts_with(arriving));
            }
            let path = entry.path();
            if path.is_dir() {
                return subfolders
                    && name != bar_presets::FOLDER
                    && Self::part_arrived_in(&path, false);
            }
            name.ends_with(".toml")
                && !(subfolders
                    && (name == "computers.toml"
                        || name.ends_with(".last-good.toml")
                        || FILES.iter().any(|(file, _)| name == file_name(file))))
        })
    }

    pub(crate) fn check_root_arrived(&self) -> Result<(), ConfigError> {
        if self.present("settings")? {
            return Ok(());
        }
        let synced = || {
            self.folder
                .ancestors()
                .any(|folder| folder.join(".stfolder").exists())
        };
        let earlier =
            !self.has_no_files() && FILES.iter().any(|(name, _)| self.last_good(name).exists());
        if earlier
            || !(Self::part_arrived_in(&self.folder, true) || !self.has_no_files() && synced())
        {
            return Ok(());
        }
        Err(ConfigError::NotUpgraded(format!(
            "{} holds configuration files but no settings.toml, so Nimble saves nothing there. If the folder is still syncing, wait until settings.toml arrives. To start a new setup in it, add a settings.toml that holds version = 2.",
            shown(&self.folder)
        )))
    }

    pub(crate) fn nothing_left(&self) -> bool {
        self.has_no_files() && !self.holds_other_files()
    }

    pub(crate) fn missing_reason(&self) -> String {
        let folder = shown(&self.folder);
        let (problem, fix) = if self.nothing_left() {
            (
                "is empty or missing",
                "Connect its drive or put the folder back",
            )
        } else {
            ("has no settings.toml", "Put the file back")
        };
        format!(
            "{folder} {problem}, so Nimble is using your last working configuration and saves nothing. {fix}, or choose another folder in Settings → Configuration."
        )
    }

    pub(crate) fn holds_earlier_version(&self) -> bool {
        if !self.last_good(LAST_GOOD).exists() {
            return false;
        }
        if matches!(self.present("settings"), Ok(false)) {
            return !self.has_no_files() && !self.holds_other_files();
        }
        let root = self.folder.join(ROOT);
        read_disk(&root)
            .and_then(|(_, bytes)| parsed(&root, &bytes))
            .is_ok_and(|parsed| {
                parsed.include.is_none()
                    && match &parsed.version {
                        Some(version) => version.as_integer().is_some_and(|v| v < VERSION),
                        None => {
                            !parsed.table.is_empty()
                                && !["settings", "tiling", "benches", "leaders", SNIPPETS]
                                    .iter()
                                    .any(|section| parsed.table.contains_key(*section))
                        }
                    }
            })
    }

    pub(super) fn forget_last_good(&self) {
        let _ = fs::remove_file(self.last_good(LAST_GOOD));
    }

    pub(crate) fn set_last_good_aside(&self) -> Result<(), ConfigError> {
        fs::rename(self.last_good(LAST_GOOD), self.last_good(LAST_GOOD_ASIDE)).map_err(io)
    }

    pub(crate) fn forget_last_good_aside(&self) {
        let _ = fs::remove_file(self.last_good(LAST_GOOD_ASIDE));
    }

    fn settings_set_aside(&self) -> Option<Vec<u8>> {
        let (path, bytes) = read_disk(&self.last_good(LAST_GOOD_ASIDE)).ok()?;
        let parsed = parsed(&path, &bytes).ok()?;
        let settings = toml::to_string(parsed.table.get("settings")?).ok()?;
        Some(settings.into_bytes())
    }

    pub(crate) fn put_last_good_back(&self) {
        let _ = fs::rename(self.last_good(LAST_GOOD_ASIDE), self.last_good(LAST_GOOD));
    }

    pub(crate) fn restore_last_good(&self) -> Result<(), ConfigError> {
        let _guard = write_guard();
        self.write_last_good_into(self)?;
        self.include_snapshot(true).map(drop)
    }

    pub(super) fn write_last_good_into(&self, target: &Self) -> Result<(), ConfigError> {
        let (backup, bytes) = read_disk(&self.last_good(LAST_GOOD))?;
        Graph::default().read(&backup, &mut |_| Ok((backup.clone(), bytes.clone())))?;
        let mut contents = format!("#:schema {}\n", self.include_schema()).into_bytes();
        contents.extend(bytes);
        let root = target.folder.join(ROOT);
        if target.present("settings")? {
            return Ok(());
        }
        note_seen(&root, &revision(Some(&contents)));
        write_atomic(&root, &contents)
    }

    fn restore_root(&self, root: &Path, written: &[u8], original: Option<&[u8]>) {
        if read_optional(root).ok().flatten().as_deref() != Some(written) {
            return;
        }
        note_seen(root, &revision(original));
        let _ = match original {
            Some(original) => write_atomic(root, original),
            None => {
                let removed = fs::remove_file(root).map_err(io);
                if removed.is_ok() {
                    note_disk_change();
                }
                removed
            }
        };
    }

    pub(crate) fn include_schema(&self) -> String {
        self.schema("configuration")
    }

    pub(super) fn export_includes(&self, path: &Path) -> Result<(), ConfigError> {
        let (graph, parts) = self.included();
        parts?;
        let files = graph.bundle("parts")?;
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut archive = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (path, bytes) in files {
                archive
                    .start_file(archive_name(&path)?, options)
                    .map_err(|e| invalid(&path, e))?;
                archive.write_all(&bytes).map_err(io)?;
            }
            archive.finish().map_err(|e| invalid(path, e))?;
        }
        write_atomic(path, &cursor.into_inner())
    }

    pub(super) fn bundled_import(
        &self,
        path: &Path,
        based_on: &str,
    ) -> Result<Option<String>, ConfigError> {
        let mut archive = zip::ZipArchive::new(fs::File::open(path).map_err(io)?)
            .map_err(|e| invalid(path, e))?;
        let Some(root) = read_zip(&mut archive, ROOT)? else {
            return Ok(None);
        };
        let root_table = table(Path::new(ROOT), &root)?;
        if !root_table.contains_key("include")
            && root_table
                .get("version")
                .and_then(toml::Value::as_integer)
                .unwrap_or(1)
                < VERSION
        {
            return Ok(None);
        }
        let mut graph = Graph::default();
        graph.read(Path::new(ROOT), &mut |path| {
            let name = archive_name(path)?;
            let bytes = read_zip(&mut archive, &name)?
                .ok_or_else(|| invalid(path, "Missing from the ZIP."))?;
            Ok((PathBuf::from(name), bytes))
        })?;
        self.install_graph(&graph, based_on).map(Some)
    }

    pub(super) fn import_included_folder(
        &self,
        folder: &Path,
        based_on: &str,
    ) -> Result<Option<String>, ConfigError> {
        let source = ConfigStore::new(folder);
        if !source.uses_includes() {
            return Ok(None);
        }
        let (graph, parts) = source.included();
        parts?;
        self.install_graph(&graph, based_on).map(Some)
    }

    pub(super) fn replace_with_legacy_bundle(
        &self,
        files: &BTreeMap<&'static str, Vec<u8>>,
        based_on: &str,
    ) -> Result<String, ConfigError> {
        let root = Path::new(ROOT);
        let includes = files
            .keys()
            .filter(|&&name| name != "settings")
            .map(|&name| (file_name(name), legacy_mount(name)));
        let bytes = legacy_root(
            root,
            files.get("settings").map(Vec::as_slice),
            includes,
            &self.include_schema(),
        )?;
        let mut graph = Graph::default();
        graph.read(root, &mut |path| {
            let entry = if path == root {
                Some(&bytes)
            } else {
                path.file_stem()
                    .and_then(|name| name.to_str())
                    .and_then(|name| files.get(name))
            };
            Ok((
                path.into(),
                entry
                    .ok_or_else(|| invalid(path, "Missing from the import."))?
                    .clone(),
            ))
        })?;
        self.install_graph(&graph, based_on)
    }

    fn keep_settings_before_import(&self) -> Result<(), ConfigError> {
        let (Some(local), Some(settings)) = (&self.local, read_optional(&self.folder.join(ROOT))?)
        else {
            return Ok(());
        };
        let folder = local.join("before-import");
        let copy = (1..)
            .map(|count| folder.join(format!("settings-{count}.toml")))
            .find(|path| !path.exists())
            .expect("a free name");
        write_atomic(&copy, &settings)
    }

    fn install_graph(&self, graph: &Graph, based_on: &str) -> Result<String, ConfigError> {
        if !graph.holds_configuration() {
            return Err(nothing_to_import());
        }
        let _guard = write_guard();
        self.check_workspace_edit()?;
        let on_disk = self.current_revision()?;
        if on_disk != based_on {
            return Err(ConfigError::Conflict { on_disk });
        }
        self.keep_settings_before_import()?;
        self.write_bundle(graph)?;
        Ok(self.include_snapshot(true)?.revision)
    }

    fn point_at_own_schema(&self, bytes: &mut Vec<u8>) {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        let (line, rest) = text.split_at(text.find(['\r', '\n']).unwrap_or(text.len()));
        let name = line
            .strip_prefix("#:schema ")
            .and_then(|reference| super::super::schemas::referenced(reference.trim()));
        if let Some(name) = name {
            *bytes = format!("#:schema {}{rest}", self.schema(name)).into_bytes();
        }
    }

    fn write_bundle(&self, graph: &Graph) -> Result<PathBuf, ConfigError> {
        let root = self.folder.join(ROOT);
        check_link_writable(&root)?;
        let parent = resolve_link(&root)?
            .parent()
            .unwrap_or(&self.folder)
            .to_owned();
        fs::create_dir_all(&parent).map_err(io)?;
        let prefix = loop {
            let suffix = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let name = format!("includes-{}-{suffix}", std::process::id());
            if graph.sources.len() == 1 {
                break name;
            }
            match fs::create_dir(parent.join(&name)) {
                Ok(()) => break name,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(io(error)),
            }
        };
        let result = (|| {
            let mut files = graph.bundle(&prefix)?;
            for bytes in files.values_mut() {
                self.point_at_own_schema(bytes);
            }
            let bytes = files
                .remove(Path::new(ROOT))
                .expect("the bundle has a root");
            for (path, bytes) in files {
                write_atomic(&parent.join(path), &bytes)?;
            }
            write_atomic(&root, &bytes)
        })();
        if result.is_err() && graph.sources.len() > 1 {
            let _ = fs::remove_dir_all(parent.join(&prefix));
        }
        result.map(|()| parent.join(prefix))
    }

    pub(super) fn relocate_included(&self, target: &Self) -> Result<Option<PathBuf>, ConfigError> {
        if !target.has_no_files() {
            return Ok(None);
        }
        let (graph, parts) = self.included();
        parts?;
        target.write_bundle(&graph).map(Some)
    }
}

impl Graph {
    fn holds_configuration(&self) -> bool {
        self.merged.iter().any(|(section, value)| {
            value
                .as_table()
                .is_some_and(|fields| match section.as_str() {
                    "settings" | "tiling" | "benches" => fields
                        .keys()
                        .any(|key| crate::runtime::schemas::knows(section, key)),
                    "leaders" => fields.values().any(toml::Value::is_table),
                    SNIPPETS => !fields.is_empty(),
                    _ => false,
                })
        })
    }

    fn bundle(&self, prefix: &str) -> Result<Bundle, ConfigError> {
        let paths = self
            .sources
            .iter()
            .enumerate()
            .map(|(index, source)| {
                if index == 0 {
                    PathBuf::from(ROOT)
                } else {
                    let stem = source
                        .path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .unwrap_or("config");
                    let stem = stem
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() || c == '-' {
                                c
                            } else {
                                '-'
                            }
                        })
                        .collect::<String>();
                    PathBuf::from(prefix).join(format!("{index}-{stem}.toml"))
                }
            })
            .collect::<Vec<_>>();
        self.sources
            .iter()
            .zip(&paths)
            .enumerate()
            .map(|(index, (entry, path))| {
                let text =
                    std::str::from_utf8(&entry.bytes).map_err(|e| invalid(&entry.path, e))?;
                let mut doc = text
                    .parse::<DocumentMut>()
                    .map_err(|e| invalid(&entry.path, e))?;
                if !entry.children.is_empty() {
                    let names = entry
                        .children
                        .iter()
                        .map(|&child| {
                            let path = &paths[child];
                            if index == 0 {
                                archive_name(path)
                            } else {
                                archive_name(Path::new(
                                    path.file_name().expect("bundle file has a name"),
                                ))
                            }
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    rebase_includes(&mut doc, names, &entry.path)?;
                }
                Ok((path.clone(), document_text(doc, text).into_bytes()))
            })
            .collect()
    }
}

fn rebase_includes(
    doc: &mut DocumentMut,
    names: Vec<String>,
    path: &Path,
) -> Result<(), ConfigError> {
    let change_path = |old: &mut toml_edit::Value, name: String| {
        let mut new = toml_edit::Value::from(name);
        *new.decor_mut() = old.decor().clone();
        *old = new;
    };
    let bad_path = || invalid(path, "Expected an include path.");
    match doc.get_mut("include") {
        Some(Item::ArrayOfTables(entries)) => {
            for (entry, name) in entries.iter_mut().zip(names) {
                change_path(
                    entry
                        .get_mut("path")
                        .and_then(Item::as_value_mut)
                        .ok_or_else(bad_path)?,
                    name,
                );
            }
        }
        Some(Item::Value(toml_edit::Value::Array(entries))) => {
            for (entry, name) in entries.iter_mut().zip(names) {
                let value = match entry {
                    toml_edit::Value::InlineTable(fields) => {
                        fields.get_mut("path").ok_or_else(bad_path)?
                    }
                    value => value,
                };
                change_path(value, name);
            }
        }
        _ => return Err(invalid(path, "Expected an include list.")),
    }
    Ok(())
}

fn archive_name(path: &Path) -> Result<String, ConfigError> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let part = part
                    .to_str()
                    .filter(|part| !part.contains(['\\', ':']))
                    .ok_or_else(|| invalid(path, "Expected a portable path in the ZIP."))?;
                parts.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir if !parts.is_empty() => {
                parts.pop();
            }
            _ => return Err(invalid(path, "An include goes outside the ZIP.")),
        }
    }
    if parts.is_empty() {
        return Err(invalid(path, "Expected a file in the ZIP."));
    }
    Ok(parts.join("/"))
}

pub(super) fn read_zip<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<Vec<u8>>, ConfigError> {
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(invalid(Path::new(name), error)),
    };
    let mut bytes = Vec::new();
    entry
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() > LIMIT {
        return Err(invalid(Path::new(name), TOO_LARGE));
    }
    Ok(Some(bytes))
}

impl ConfigStore {
    pub(crate) fn included_editor_path(&self, name: &str) -> PathBuf {
        let root = self.folder.join(ROOT);
        let section = match name {
            "tiling" => "tiling",
            "leaders" => "leaders",
            BENCHES | LEGACY_BENCHES => "benches",
            _ => return root,
        };
        let (graph, result) = self.included();
        let source = if let Err(ConfigError::Invalid(message)) = result {
            graph
                .dependencies
                .iter()
                .find(|path| message.starts_with(&format!("{}:", shown(path))) && path.is_file())
                .cloned()
        } else {
            let key = [section.to_owned()];
            let mut sources = graph.sources.iter().filter(|source| source.owns(&key));
            sources
                .next()
                .filter(|_| sources.next().is_none())
                .map(|source| source.path.clone())
        };
        source.map_or(root, ordinary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (tempfile::TempDir, ConfigStore) {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("config");
        fs::create_dir_all(folder.join("parts")).unwrap();
        let store = ConfigStore::new(&folder).with_local(directory.path().join("local"));
        (directory, store)
    }

    fn write(store: &ConfigStore, path: &str, contents: &str) {
        fs::write(store.folder.join(path), contents).unwrap();
    }

    #[test]
    fn named_and_nested_includes_drive_reads_and_write_back_to_the_original_file() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/ui.toml\"]\n[settings]\ntextScale = 100\n",
        );
        write(
            &store,
            "parts/ui.toml",
            "include = [{ path = \"colours.toml\", into = \"settings\" }]\n",
        );
        write(
            &store,
            "parts/colours.toml",
            "theme = \"dark\" # Keep this\n",
        );
        write(&store, "tiling.toml", "broken = ");
        let before = store.load().unwrap();
        assert_eq!(
            before.document.namespaces["settings"],
            json!({"theme": "dark", "textScale": 100})
        );
        assert!(store.peek_namespace("tiling").unwrap().is_none());
        super::super::super::settings::save(&store, "theme", json!("light")).unwrap();
        assert_eq!(
            fs::read_to_string(store.folder.join("parts/colours.toml")).unwrap(),
            "theme = \"light\" # Keep this\n"
        );
        assert_eq!(
            fs::read_to_string(store.folder.join(ROOT)).unwrap(),
            "version = 2\ninclude = [\"parts/ui.toml\"]\n[settings]\ntextScale = 100\n"
        );
        super::super::super::settings::save(&store, "keyboard", json!("iso")).unwrap();
        assert!(
            fs::read_to_string(store.folder.join(ROOT))
                .unwrap()
                .contains("keyboard = \"iso\"")
        );
    }

    #[test]
    fn included_files_shared_by_mac_windows_and_linux_load_and_save_without_losing_any() {
        use crate::runtime::action::{AppId, Platform};
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\n  { path = \"parts/keys.toml\", into = \"tiling\" },\n  { path = \"parts/rules.toml\", into = \"tiling\" },\n]\n",
        );
        let keys = r#"overlay = "OpenWhispr" # every system
[shortcuts.direct]
"Alt+1" = "workspace-switch code"
"Alt+Shift+1" = "workspace-send-and-follow code"
"Alt+Tab" = "workspace-back" # macOS only
"Super+E" = "focus left" # reserved on Windows
"Alt+C" = "toggle-display-awake"
"Alt+Return" = { run = "open -a Terminal" }

[hooks]
focusChanged = "echo $NIMBLE_FOCUSED_BUNDLE_ID"

[[workspaces.named]]
id = "code"
name = "Code"
display = "main"
enter = [
  { app = "com.microsoft.VSCode", label = "Code" },
  { app = 'C:\Tools\code.exe', label = "Code" },
  { app = "code.desktop", label = "Code" },
  { url = "https://example.com" },
  { command = "echo entered" },
]
leave = [{ bench = "Focus" }]
"#;
        let rules = r#"[[float]]
bundleId = "com.apple.calculator"

[[float]]
exe = "calc.exe"

[[float]]
desktopId = "org.gnome.Calculator"

[[exclude]]
aumid = "Vendor.Tool!App"

[[exclude]]
wmClass = "Gimp"
"#;
        write(&store, "parts/keys.toml", keys);
        write(&store, "parts/rules.toml", rules);
        let namespace = store.peek_namespace("tiling").unwrap().unwrap();
        let config = crate::tiling::TilingConfig::from_namespace(Some(&namespace)).unwrap();
        assert_eq!(config.float.len(), 3);
        assert_eq!(config.exclude.len(), 2);
        assert_eq!(config.shortcuts.direct.len(), 6);
        let float = |platform, app: &AppId| {
            config
                .float
                .iter()
                .any(|rule| rule.matches_app(platform, app, None, None))
        };
        assert!(float(
            Platform::Macos,
            &AppId::BundleId {
                id: "com.apple.calculator".into()
            }
        ));
        assert!(float(
            Platform::Windows,
            &AppId::Exe {
                path: "C:\\Windows\\System32\\calc.exe".into()
            }
        ));
        assert!(float(
            Platform::Linux,
            &AppId::DesktopId {
                id: "org.gnome.Calculator.desktop".into()
            }
        ));
        let desks = store.peek_namespace("desks").unwrap().unwrap();
        let named = &desks["named"][0];
        assert_eq!(named["id"], "code");
        assert_eq!(named["enter"].as_array().unwrap().len(), 5);
        assert_eq!(named["enter"][1]["app"], "C:\\Tools\\code.exe");

        let revision = store.current_revision().unwrap();
        let mut edited = namespace.clone();
        edited["hooks"]["focusChanged"] = json!("echo $NIMBLE_FOCUSED_APP");
        store
            .save_namespace("tiling", edited.clone(), &revision)
            .unwrap();
        assert_eq!(store.peek_namespace("tiling").unwrap(), Some(edited));
        let saved = fs::read_to_string(store.folder.join("parts/keys.toml")).unwrap();
        assert_eq!(
            saved,
            keys.replace("$NIMBLE_FOCUSED_BUNDLE_ID", "$NIMBLE_FOCUSED_APP")
        );
        assert_eq!(
            fs::read_to_string(store.folder.join("parts/rules.toml")).unwrap(),
            rules
        );
    }

    #[test]
    fn repeated_reads_reuse_the_parsed_includes_and_see_an_outside_edit_at_once() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [{ path = \"parts/rules.toml\", into = \"tiling\" }]\n",
        );
        write(&store, "parts/rules.toml", "inner = 8\n");
        let builds = || GRAPH_BUILDS.get();
        let first = store.load().unwrap();
        let after_first = builds();
        for _ in 0..3 {
            assert_eq!(store.load().unwrap().document, first.document);
            assert_eq!(store.peek_namespace("tiling").unwrap().unwrap()["inner"], 8);
        }
        assert_eq!(builds(), after_first);
        assert_eq!(store.load().unwrap().revision, first.revision);

        write(&store, "parts/rules.toml", "inner = 9\n");
        let edited = store.load().unwrap();
        assert_eq!(edited.document.namespaces["tiling"]["inner"], 9);
        assert_ne!(edited.revision, first.revision);
        assert_eq!(builds(), after_first + 1);

        write(&store, "parts/rules.toml", "inner = 8\n");
        assert_eq!(store.load().unwrap().revision, first.revision);
        write(&store, "parts/rules.toml", "inner = [");
        let broken = store.load().unwrap();
        assert!(broken.recovered_from.unwrap().contains("rules.toml"));
        assert_eq!(broken.document, first.document);
    }

    #[test]
    fn reading_one_namespace_keeps_the_last_good_copy_current_and_falls_back_to_it() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [{ path = \"parts/rules.toml\", into = \"tiling\" }]\n",
        );
        write(&store, "parts/rules.toml", "inner = 8\n");
        let inner = || store.read_namespace("tiling").unwrap().unwrap()["inner"].clone();
        assert_eq!(inner(), 8);
        let backup = store.last_good(LAST_GOOD);
        let first = fs::read_to_string(&backup).unwrap();
        assert!(first.contains("inner = 8"), "{first}");

        write(&store, "parts/rules.toml", "inner = 9\n");
        assert_eq!(inner(), 9);
        let second = fs::read_to_string(&backup).unwrap();
        assert!(second.contains("inner = 9"), "{second}");
        assert_eq!(store.read_namespace("settings").unwrap(), None);

        write(&store, "parts/rules.toml", "inner = [");
        assert_eq!(inner(), 9);
        assert_eq!(fs::read_to_string(&backup).unwrap(), second);
    }

    #[test]
    fn a_repeated_read_checks_the_last_good_copy_only_after_the_configuration_changed() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [{ path = \"parts/rules.toml\", into = \"tiling\" }]\n",
        );
        write(&store, "parts/rules.toml", "inner = 8\n");
        let inner = || store.reread_namespace("tiling").unwrap().unwrap()["inner"].clone();
        assert_eq!(inner(), 8);
        let backup = store.last_good(LAST_GOOD);
        let first = fs::read_to_string(&backup).unwrap();
        assert!(first.contains("inner = 8"), "{first}");

        fs::write(&backup, "inner = 1\n").unwrap();
        assert_eq!(inner(), 8);
        assert_eq!(fs::read_to_string(&backup).unwrap(), "inner = 1\n");
        assert_eq!(store.read_namespace("tiling").unwrap().unwrap()["inner"], 8);
        assert_eq!(fs::read_to_string(&backup).unwrap(), first);

        write(&store, "parts/rules.toml", "inner = 9\n");
        assert_eq!(inner(), 9);
        let second = fs::read_to_string(&backup).unwrap();
        assert!(second.contains("inner = 9"), "{second}");

        write(&store, "parts/rules.toml", "inner = [");
        assert_eq!(inner(), 9);
        assert_eq!(fs::read_to_string(&backup).unwrap(), second);
        write(&store, "parts/rules.toml", "inner = 7\n");
        assert_eq!(inner(), 7);
        assert!(fs::read_to_string(&backup).unwrap().contains("inner = 7"));
    }

    #[test]
    fn includes_recover_from_a_missing_file_and_refuse_to_save_stale_values() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/rules.toml\"]\n",
        );
        write(&store, "parts/rules.toml", "[tiling]\ninner = 8\n");
        let before = store.load().unwrap();
        fs::remove_file(store.folder.join("parts/rules.toml")).unwrap();
        let recovered = store.load().unwrap();
        assert!(recovered.recovered_from.unwrap().contains("rules.toml"));
        assert_eq!(recovered.document, before.document);
        assert!(matches!(
            store.save_namespace("tiling", json!({"inner": 9}), &before.revision),
            Err(ConfigError::Conflict { .. })
        ));
        write(&store, "parts/rules.toml", "[tiling]\ninner = 10\n");
        assert!(matches!(
            store.save_namespace("tiling", json!({"inner": 9}), &before.revision),
            Err(ConfigError::Conflict { .. })
        ));
        assert_eq!(
            store.load().unwrap().document.namespaces["tiling"]["inner"],
            10
        );
    }

    #[test]
    fn included_files_are_named_and_opened_by_their_ordinary_paths() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/rules.toml\"]\n",
        );
        write(&store, "parts/rules.toml", "[tiling]\ninner = 8\n");
        let ordinary = |path: PathBuf| {
            assert!(path.ends_with("parts/rules.toml"), "{}", path.display());
            assert!(path.is_file(), "{}", path.display());
            assert!(!path.to_string_lossy().starts_with(r"\\?\"));
        };
        ordinary(store.included_editor_path("tiling"));
        write(&store, "parts/rules.toml", "[tiling]\ninner = [");
        ordinary(store.included_editor_path("tiling"));
        let error = store.load().unwrap_err().to_string();
        assert!(error.contains("rules.toml"), "{error}");
        assert!(!error.contains(r"\\?\"), "{error}");
    }

    fn message(store: &ConfigStore) -> String {
        store.load().unwrap_err().to_string()
    }

    fn names(message: &str, store: &ConfigStore, file: &str, place: &str) {
        let path = shown(&fs::canonicalize(store.folder.join(file)).unwrap());
        assert!(message.contains(&format!("{path}: {place}: ")), "{message}");
    }

    #[test]
    fn a_wrong_value_names_the_included_file_and_line_that_hold_it() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/keys.toml\", \"parts/rules.toml\"]\n",
        );
        write(
            &store,
            "parts/keys.toml",
            "[tiling.shortcuts.direct]\n\"Alt+1\" = \"focus left\" # not focus-left\n",
        );
        write(
            &store,
            "parts/rules.toml",
            "[tiling]\n# left\nlayout = \"left\"\n",
        );
        names(
            &message(&store),
            &store,
            "parts/rules.toml",
            "line 3, column 10",
        );
        write(
            &store,
            "parts/rules.toml",
            "[[tiling.workspaces.named]]\nid = \"focus-left\"\nname = \"A\"\n\n[[tiling.workspaces.named]]\nid = \"focus-left\"\nname = \"B\"\n",
        );
        names(
            &message(&store),
            &store,
            "parts/rules.toml",
            "line 6, column 6",
        );
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [{ path = \"parts/rules.toml\", into = \"settings.bar\" }]\n[settings]\ntextScale = 100\n",
        );
        write(
            &store,
            "parts/rules.toml",
            "displays = { x = { name = 3 } }\n",
        );
        names(
            &message(&store),
            &store,
            "parts/rules.toml",
            "line 1, column 27",
        );
    }

    #[test]
    fn a_wrong_value_in_settings_names_its_line_and_the_setting() {
        let (_dir, store) = fixture();
        for (text, place, says) in [
            (
                "[settings]\ntextScale = 100\ntheme = \"drk\"\n",
                "line 4, column 9",
                "`drk`",
            ),
            (
                "[tiling]\nouter = 4\ninner = 4.0\n",
                "line 4, column 9",
                "`inner` must be",
            ),
            (
                "[tiling]\ninner = 4\n[[tiling.displays]]\nid = \"a\"\n[[tiling.displays]]\nid = \"b\"\ninner = \"x\"\n",
                "line 8, column 9",
                "`inner` must be",
            ),
            (
                "[tiling]\nouter = \"x\"\n",
                "line 3, column 9",
                "`outer` must be",
            ),
            (
                "[leaders.main]\nname = \"Main\"\ntrigger = { mode = \"press\", key = \"f1\" }\n",
                "line 4, column 20",
                "`press`",
            ),
        ] {
            write(&store, ROOT, &format!("version = 2\n{text}"));
            let message = message(&store);
            names(&message, &store, ROOT, place);
            assert!(message.contains(says), "{message}");
        }
    }

    #[test]
    fn include_cycles_and_duplicate_values_identify_the_files() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/more.toml\"]\n[tiling]\ninner = 8\n",
        );
        write(
            &store,
            "parts/more.toml",
            "include = [\"../settings.toml\"]\n",
        );
        let error = store.load().unwrap_err().to_string();
        assert!(
            error.contains("Include cycle") && error.contains("more.toml") && error.contains(ROOT)
        );
        write(&store, "parts/more.toml", "[tiling]\ninner = 2\n");
        let error = store.load().unwrap_err().to_string();
        assert!(
            error.contains("tiling.inner") && error.contains("more.toml") && error.contains(ROOT)
        );
    }

    #[test]
    fn migration_keeps_workspace_ids_and_the_existing_files_and_comments() {
        let (_dir, store) = fixture();
        let tiling = "version = 1\n[[workspaces.named]]\nid = \"code\"\nname = \"Editor\"\n";
        let benches = include_str!("../../../tests/fixtures/workspace-names/v1/workspaces.toml")
            .replace("landingDesk = \"Code\"", "landingDesk = \"code\"")
            .replace("desk = \"Code\"", "desk = \"code\"");
        let leaders = "version = 1\n[leaders.apps]\nname = \"Apps\"\ntrigger = { key = \"F10\", mode = \"tap\" }\n[leaders.apps.keys]\nc = { type = \"action\", action = { targets = { macos = { type = \"app\", app = { kind = \"bundleId\", id = \"com.example.Editor\" } }, windows = { type = \"unavailable\" }, linux = { type = \"unavailable\" } } }, opensOn = \"code\" }\n";
        write(
            &store,
            ROOT,
            "# My personal settings\nversion = 1\n[workspaceDisplays]\ncode = \"screen\" # Keep\n",
        );
        write(&store, "tiling.toml", tiling);
        write(&store, "workspaces.toml", &benches);
        write(&store, "leaders.toml", leaders);
        let before = store.peek().unwrap();
        store.upgrade_configuration().unwrap();
        let after = store.load().unwrap().document;
        assert_eq!(after, before);
        assert_eq!(fs::read_to_string(store.file("tiling")).unwrap(), tiling);
        assert_eq!(
            fs::read_to_string(store.file("workspaces")).unwrap(),
            benches
        );
        assert_eq!(fs::read_to_string(store.file("leaders")).unwrap(), leaders);
        let root = fs::read_to_string(store.folder.join(ROOT)).unwrap();
        assert!(root.contains("version = 2") && root.contains("include ="));
        assert!(root.contains("# My personal settings") && root.contains("# Keep"));
        store.upgrade_configuration().unwrap();
        assert_eq!(fs::read_to_string(store.folder.join(ROOT)).unwrap(), root);
    }

    #[test]
    fn portable_export_bundles_external_and_nested_paths_and_refuses_path_escape() {
        let (dir, store) = fixture();
        let external = dir.path().join("my layout.toml");
        fs::write(&external, "[[include]]\npath = \"settings-fragment.toml\"\ninto = \"settings\"\n[tiling]\ninner = 9\n").unwrap();
        fs::write(
            dir.path().join("settings-fragment.toml"),
            "theme = \"dark\"\n",
        )
        .unwrap();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"../my layout.toml\"]\n",
        );
        let before = store.load().unwrap().document;
        let zip = dir.path().join("backup.zip");
        store.export(&zip).unwrap();
        fs::remove_file(external).unwrap();
        let (_other_dir, other) = fixture();
        other.upgrade_configuration().unwrap();
        other
            .import(&zip, &other.current_revision().unwrap())
            .unwrap();
        assert_eq!(other.load().unwrap().document, before);
        assert!(archive_name(Path::new("parts/../../personal.toml")).is_err());
    }

    #[test]
    fn an_imported_setup_points_at_the_schema_on_this_computer() {
        let (_from, source) = fixture();
        let schema = |store: &ConfigStore| format!("#:schema {}\n", store.include_schema());
        let body = "version = 2\ninclude = [\"parts/mine.toml\"]\n[settings]\ntheme = \"dark\"\n";
        write(&source, ROOT, &format!("{}{body}", schema(&source)));
        let own = "#:schema https://example.com/schemas/mine.json\n[tiling]\ninner = 4\n";
        write(&source, "parts/mine.toml", own);
        let archive = source.folder.join("setup.zip");
        source.export(&archive).unwrap();
        for folder in [false, true] {
            let (_to, target) = fixture();
            write(&target, ROOT, "version = 2\n");
            let revision = target.current_revision().unwrap();
            if folder {
                target.import_folder(&source.folder, &revision).unwrap();
            } else {
                target.import(&archive, &revision).unwrap();
            }
            let written = fs::read_to_string(target.folder.join(ROOT)).unwrap();
            assert!(written.starts_with(&schema(&target)), "{written}");
            assert_ne!(schema(&target), schema(&source));
            let (graph, _) = target.included();
            assert_eq!(graph.sources[1].bytes, own.as_bytes());
        }
    }

    fn crlf(text: &str) -> String {
        text.replace('\n', "\r\n")
    }

    fn assert_crlf(path: &Path) -> String {
        let text = fs::read_to_string(path).unwrap();
        let plain = text.replace("\r\n", "\n");
        assert!(text.contains('\n'), "{}", path.display());
        assert_eq!(text, crlf(&plain), "{}", path.display());
        plain
    }

    fn assert_seen(store: &ConfigStore, returned: &str) {
        assert_eq!(store.current_revision().unwrap(), returned);
        let root = store.folder.join(ROOT);
        let bytes = fs::read(&root).unwrap();
        assert_eq!(last_written(&root), Some(revision(Some(&bytes))));
    }

    #[test]
    fn saving_keeps_the_line_endings_of_each_file() {
        let (_dir, store) = fixture();
        let root = "#:schema ./mine.json\nversion = 2 # Mine\ninclude = [\n  \"parts/tiling.toml\", # Gaps\n  \"parts/benches.toml\",\n]\n\n[settings]\ntheme = \"dark\" # Look\n";
        let tiling = "# Gaps\n[tiling]\ninner = 4\nouter = 5\n";
        let benches =
            "[[benches.profiles]]\nid = \"daily\"\nname = \"Daily\" # Morning\nitems = []\n";
        write(&store, ROOT, &crlf(root));
        write(&store, "parts/tiling.toml", tiling);
        write(&store, "parts/benches.toml", &crlf(benches));

        let revision = store
            .save_namespace(
                "settings",
                json!({"theme": "light", "textScale": 120}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        assert_seen(&store, &revision);
        let revision = store
            .modify_namespace("workspace", |benches| {
                let profile = &mut benches.as_mut().unwrap()["profiles"][0];
                profile["name"] = json!("Morning");
                profile["landingWorkspace"] = json!("code");
            })
            .unwrap();
        assert_seen(&store, &revision);
        let revision = store
            .save_namespace("tiling", json!({"inner": 6, "outer": 5}), &revision)
            .unwrap();
        assert_seen(&store, &revision);

        assert_eq!(
            assert_crlf(&store.folder.join(ROOT)),
            root.replace("\"dark\"", "\"light\"") + "textScale = 120\n"
        );
        let saved = assert_crlf(&store.folder.join("parts/benches.toml"));
        assert!(saved.contains("name = \"Morning\" # Morning\n"), "{saved}");
        assert_eq!(
            fs::read_to_string(store.folder.join("parts/tiling.toml")).unwrap(),
            tiling.replace('4', "6")
        );
    }

    #[test]
    fn a_file_with_mixed_line_endings_follows_its_first_line() {
        for (first, rest) in [("\r\n", "\n"), ("\n", "\r\n")] {
            let (_dir, store) = fixture();
            write(
                &store,
                ROOT,
                &format!("version = 2{first}[settings]{rest}theme = \"dark\"{rest}"),
            );
            super::super::super::settings::save(&store, "theme", json!("light")).unwrap();
            assert_eq!(
                fs::read_to_string(store.folder.join(ROOT)).unwrap(),
                format!("version = 2{first}[settings]{first}theme = \"light\"{first}")
            );
        }
    }

    #[test]
    fn text_over_several_lines_keeps_its_value_whatever_the_line_endings() {
        let (_dir, store) = fixture();
        let root = "version = 2\n[settings]\nbasic = \"\"\"\none\ntwo\"\"\"\nliteral = \'\'\'\none\ntwo\'\'\' # Kept\n";
        for text in [
            root.to_owned(),
            crlf(root),
            crlf(root).replacen("\r\n", "\n", 1),
            crlf(root).replace("one\r\n", "one\n"),
        ] {
            write(&store, ROOT, &text);
            let mut expected = store.peek_namespace("settings").unwrap().unwrap();
            expected["added"] = json!(["a\nb\u{7f}\"", "a\r\nb"]);
            expected["changed"] = json!("a\nb");
            let revision = store
                .save_namespace(
                    "settings",
                    expected.clone(),
                    &store.current_revision().unwrap(),
                )
                .unwrap();
            assert_seen(&store, &revision);
            assert_eq!(store.peek_namespace("settings").unwrap(), Some(expected));
            let saved = fs::read_to_string(store.folder.join(ROOT)).unwrap();
            assert!(saved.contains("# Kept"), "{saved}");
            if text.starts_with("version = 2\r\n") {
                assert_crlf(&store.folder.join(ROOT));
            } else {
                assert!(saved.starts_with("version = 2\n[settings]\n"), "{saved}");
                assert!(saved.contains("changed = \"\"\"\na\nb\"\"\"\n"), "{saved}");
            }
        }
    }

    #[test]
    fn upgrading_importing_and_moving_keep_windows_line_endings() {
        let (_from, source) = fixture();
        let settings = "#:schema ./settings.schema.json\n# Mine\nversion = 1\ntheme = \"dark\" # Look\n\n# End\n";
        let tiling = "version = 1\n# Gaps\ninner = 4\n";
        write(&source, ROOT, &crlf(settings));
        write(&source, "tiling.toml", &crlf(tiling));
        write(&source, "leaders.toml", "version = 1\n# Keys\n");
        source.upgrade_configuration().unwrap();
        let root = assert_crlf(&source.folder.join(ROOT));
        for comment in ["# Mine\n", "# Look\n", "# End\n"] {
            assert!(root.contains(comment), "{root}");
        }
        assert!(
            root.starts_with(&format!("#:schema {}\n", source.include_schema())),
            "{root}"
        );
        assert_seen(&source, &source.current_revision().unwrap());

        let archive = source.folder.join("setup.zip");
        source.export(&archive).unwrap();
        for way in ["zip", "folder", "move"] {
            let (_to, target) = fixture();
            let target = if way == "move" {
                source.relocate(&target.folder).unwrap()
            } else {
                write(&target, ROOT, "version = 2\n");
                let revision = target.current_revision().unwrap();
                let revision = if way == "zip" {
                    target.import(&archive, &revision).unwrap()
                } else {
                    target.import_folder(&source.folder, &revision).unwrap()
                };
                assert_eq!(target.current_revision().unwrap(), revision);
                target
            };
            let root = assert_crlf(&target.folder.join(ROOT));
            assert!(root.contains("# Mine\n"), "{way}: {root}");
            let (graph, _) = target.included();
            let part = |comment: &str| {
                let source = graph.sources[1..]
                    .iter()
                    .find(|source| String::from_utf8_lossy(&source.bytes).contains(comment))
                    .unwrap();
                source.path.clone()
            };
            assert_eq!(assert_crlf(&part("# Gaps")), tiling, "{way}");
            assert_eq!(
                fs::read_to_string(part("# Keys")).unwrap(),
                "version = 1\n# Keys\n",
                "{way}"
            );
        }
    }

    #[test]
    fn seeding_earlier_workspaces_keeps_windows_line_endings() {
        for rows in [
            "[[desks.named]]\nname = \"1\" # One\n",
            "[desks]\nnamed = [\n  { name = \"1\" }, # One\n]\n",
        ] {
            let (dir, store) = fixture();
            write(
                &store,
                "tiling.toml",
                &crlf(&format!("version = 1\n{rows}")),
            );
            let revision = store
                .seed_earlier_workspaces(dir.path(), |namespaces| {
                    namespaces.insert(
                        "desks".into(),
                        json!({"named": [{"name": "1", "id": "a"}, {"name": "2", "id": "b"}]}),
                    );
                    Ok(())
                })
                .unwrap();
            assert_eq!(store.current_revision().unwrap(), revision);
            let saved = assert_crlf(&store.file("tiling"));
            assert!(saved.contains("id = \"b\""), "{saved}");
            assert_eq!(
                last_written(&store.file("tiling")),
                Some(store.file_revision("tiling").unwrap())
            );
        }
    }

    #[test]
    fn exporting_and_relocating_unchanged_files_read_before_keeps_every_file() {
        let (dir, store) = fixture();
        write(&store, ROOT, "version = 2\ninclude = [\"layout.toml\"]\n");
        fs::write(store.folder.join("layout.toml"), "[tiling]\ninner = 9\n").unwrap();
        let hour_ago = SystemTime::now() - Duration::from_secs(3600);
        for name in [ROOT, "layout.toml"] {
            fs::File::options()
                .write(true)
                .open(store.folder.join(name))
                .unwrap()
                .set_modified(hour_ago)
                .unwrap();
        }
        let cached = (0..100).any(|_| {
            store.load().unwrap();
            Graph::fast_cached(&store.folder.join(ROOT)).is_some()
        });
        assert!(cached);
        let before = store.load().unwrap().document;

        let zip = dir.path().join("backup.zip");
        store.export(&zip).unwrap();
        let (_other_dir, other) = fixture();
        other.upgrade_configuration().unwrap();
        other
            .import(&zip, &other.current_revision().unwrap())
            .unwrap();
        assert_eq!(other.load().unwrap().document, before);

        let moved = store.relocate(&dir.path().join("moved")).unwrap();
        assert_eq!(moved.load().unwrap().document, before);
    }

    #[cfg(unix)]
    #[test]
    fn upgrading_individually_linked_dotfiles_keeps_their_includes_portable() {
        let (dir, store) = fixture();
        let dotfiles = dir.path().join("dotfiles");
        fs::create_dir(&dotfiles).unwrap();
        fs::write(dotfiles.join(ROOT), "version = 1\ntheme = \"dark\"\n").unwrap();
        fs::write(dotfiles.join("rules.toml"), "version = 1\ninner = 12\n").unwrap();
        std::os::unix::fs::symlink(dotfiles.join(ROOT), store.file("settings")).unwrap();
        std::os::unix::fs::symlink(dotfiles.join("rules.toml"), store.file("tiling")).unwrap();
        let expected = store.peek().unwrap();
        store.upgrade_configuration().unwrap();
        let root = fs::read_to_string(dotfiles.join(ROOT)).unwrap();
        assert!(root.contains("path = \"rules.toml\""), "{root}");
        assert!(store.file("settings").is_symlink());
        assert!(store.file("tiling").is_symlink());
        let moved = dir.path().join("another-location");
        fs::rename(&dotfiles, &moved).unwrap();
        assert_eq!(ConfigStore::new(moved).peek().unwrap(), expected);
    }

    #[cfg(unix)]
    #[test]
    fn writes_keep_a_symlink_and_resolve_nested_includes_next_to_its_target() {
        let (dir, store) = fixture();
        let shared = dir.path().join("dotfiles");
        fs::create_dir(&shared).unwrap();
        fs::write(shared.join("index.toml"), "include = [\"real.toml\"]\n").unwrap();
        fs::write(shared.join("real.toml"), "[settings]\ntheme = \"dark\"\n").unwrap();
        std::os::unix::fs::symlink(
            shared.join("index.toml"),
            store.folder.join("parts/link.toml"),
        )
        .unwrap();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [\"parts/link.toml\"]\n",
        );
        let before = store.load().unwrap();
        assert_eq!(before.document.namespaces["settings"]["theme"], "dark");
        store
            .save_namespace("settings", json!({"theme": "light"}), &before.revision)
            .unwrap();
        assert!(store.folder.join("parts/link.toml").is_symlink());
        assert_eq!(
            fs::read_to_string(shared.join("real.toml")).unwrap(),
            "[settings]\ntheme = \"light\"\n"
        );
    }

    #[test]
    fn a_root_written_before_a_failure_is_put_back_unless_it_changed_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let root = dir.path().join(ROOT);
        fs::write(&root, "written").unwrap();
        store.restore_root(&root, b"written", Some(b"original"));
        assert_eq!(fs::read(&root).unwrap(), b"original");
        fs::write(&root, "theirs").unwrap();
        store.restore_root(&root, b"written", None);
        assert_eq!(fs::read(&root).unwrap(), b"theirs");
        fs::write(&root, "written").unwrap();
        store.restore_root(&root, b"written", None);
        assert!(!root.exists());
    }

    #[test]
    fn an_upgrade_that_would_change_settings_names_the_sections() {
        let expected = Parts::from([
            ("leader".to_owned(), serde_json::json!({"leaders": []})),
            ("tiling".to_owned(), serde_json::json!({"inner": 4})),
            ("settings".to_owned(), serde_json::json!({"theme": "dark"})),
        ]);
        let mut actual = expected.clone();
        actual.insert("tiling".into(), serde_json::json!({"inner": 8}));
        assert_eq!(
            changed_sections(&expected, &actual),
            "The upgrade would change the section [tiling], so Nimble left the files as they are."
        );
        actual.remove("leader");
        assert_eq!(
            changed_sections(&expected, &actual),
            "The upgrade would change the sections [leader], [tiling], so Nimble left the files as they are."
        );
    }

    #[test]
    fn a_new_value_beside_a_deeper_include_is_saved_in_the_root_file() {
        for (into, part, namespace, key) in [
            (
                "tiling.workspaces",
                "[[named]]\nid = \"mail\"\nname = \"Mail\"\n",
                "tiling",
                "inner",
            ),
            (
                "settings.bar",
                "[theme]\nid = \"ember\"\n",
                "settings",
                "textScale",
            ),
        ] {
            let (_dir, store) = fixture();
            let root = format!(
                "version = 2 # Keep\ninclude = [{{ path = \"parts/part.toml\", into = \"{into}\" }}]\n"
            );
            write(&store, ROOT, &root);
            write(&store, "parts/part.toml", part);
            store
                .modify_namespace(namespace, |value| {
                    value.get_or_insert_with(|| json!({}))[key] = json!(110);
                })
                .unwrap();
            assert_eq!(
                store.peek_namespace(namespace).unwrap().unwrap()[key],
                110,
                "{into}"
            );
            assert_eq!(
                fs::read_to_string(store.folder.join(ROOT)).unwrap(),
                format!("{root}\n[{namespace}]\n{key} = 110\n")
            );
            assert_eq!(
                fs::read_to_string(store.folder.join("parts/part.toml")).unwrap(),
                part
            );
        }
    }

    #[test]
    fn one_save_can_change_a_deeper_include_and_the_section_around_it() {
        let (_dir, store) = fixture();
        write(
            &store,
            ROOT,
            "version = 2\ninclude = [{ path = \"parts/spaces.toml\", into = \"tiling.workspaces\" }]\n",
        );
        write(
            &store,
            "parts/spaces.toml",
            "[[named]]\nid = \"mail\"\nname = \"Mail\" # Keep\n",
        );
        let revision = store.current_revision().unwrap();
        store
            .edit_workspaces(
                &revision,
                &["tiling", "desks"],
                store.local.as_deref().unwrap(),
                |parts| {
                    parts.insert("tiling".into(), json!({"inner": 6}));
                    parts.get_mut("desks").unwrap()["named"][0]["name"] = json!("Post");
                    Ok(())
                },
                || Ok(None),
            )
            .unwrap();
        assert_eq!(
            fs::read_to_string(store.folder.join("parts/spaces.toml")).unwrap(),
            "[[named]]\nid = \"mail\"\nname = \"Post\" # Keep\n"
        );
        assert_eq!(store.peek_namespace("tiling").unwrap().unwrap()["inner"], 6);
    }

    #[test]
    fn a_leader_with_its_own_included_file_can_be_removed() {
        let (_dir, store) = fixture();
        let leader = |name: &str, key: &str| {
            format!(
                "name = \"{name}\"\ntrigger = {{ key = \"{key}\", mode = \"tap\" }}\n[KEYS]\nc = {{ type = \"action\", action = {{ targets = {{ macos = {{ type = \"unavailable\" }}, windows = {{ type = \"unavailable\" }}, linux = {{ type = \"unavailable\" }} }} }} }}\n"
            )
        };
        write(
            &store,
            ROOT,
            &format!(
                "version = 2\ninclude = [{{ path = \"parts/main.toml\", into = \"leaders.main\" }}]\n[leaders.apps]\n{}",
                leader("Apps", "F10").replace("[KEYS]", "[leaders.apps.keys]")
            ),
        );
        write(
            &store,
            "parts/main.toml",
            &format!(
                "# My leader\n{}",
                leader("Main", "F9").replace("[KEYS]", "[keys]")
            ),
        );
        let before = store.load().unwrap();
        let mut leaders = before.document.namespaces["leader"].clone();
        let rows = leaders["leaders"].as_array_mut().unwrap();
        assert_eq!(rows.len(), 2);
        rows.retain(|row| row["id"] != "main");
        store
            .save_namespace("leader", leaders.clone(), &before.revision)
            .unwrap();

        let after = store.load().unwrap();
        assert_eq!(after.recovered_from, None);
        assert_eq!(after.document.namespaces["leader"], leaders);
        write(&store, ROOT, "version = [");
        assert_eq!(store.load().unwrap().document, after.document);
    }

    #[test]
    fn a_workspace_put_first_is_saved_when_its_section_is_split_around_the_list() {
        for (above, below) in [
            (
                "[tiling.shortcuts.direct]\n\"Alt+1\" = \"workspace-switch mail\"\n",
                "[tiling.shortcuts.service]\nf = \"float\"\n",
            ),
            (
                "[settings]\ntheme = \"dark\"\n",
                "[settings.menu]\nkeyboard = \"iso\"\n",
            ),
        ] {
            let (_dir, store) = fixture();
            let rows = "# Post\n[[tiling.workspaces.named]]\nid = \"mail\"\nname = \"Mail\"\n\n# Music\n[[tiling.workspaces.named]]\nid = \"play\"\nname = \"Play\"\n";
            write(
                &store,
                ROOT,
                &format!("version = 2\n\n{above}\n{rows}\n{below}"),
            );
            let mut desks = store.peek_namespace("desks").unwrap().unwrap();
            desks["named"].as_array_mut().unwrap().insert(
                0,
                json!({"id": "code", "name": "Code", "enter": [{"url": "https://example.com"}]}),
            );
            store
                .modify_namespace("desks", |value| *value = Some(desks.clone()))
                .unwrap();
            assert_eq!(store.peek_namespace("desks").unwrap(), Some(desks));
            let saved = fs::read_to_string(store.folder.join(ROOT)).unwrap();
            assert!(saved.ends_with(&format!("{rows}\n{below}")), "{saved}");
        }
    }

    #[test]
    fn a_change_no_file_can_hold_is_refused_instead_of_lost() {
        let (_dir, store) = fixture();
        let root =
            "version = 2\ninclude = [{ path = \"parts/outer.toml\", into = \"tiling.outer\" }]\n";
        write(&store, ROOT, root);
        write(&store, "parts/outer.toml", "# Nothing yet\n");
        let error = store
            .modify_namespace("tiling", |value| {
                value.as_mut().unwrap()["outer"] = json!(8);
            })
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Could not save the changes to their source files"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(store.folder.join(ROOT)).unwrap(), root);
    }
}
