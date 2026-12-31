use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE: &str = "snippets-used.json";

pub type Used = BTreeMap<String, u64>;

static CHANGING: Mutex<()> = Mutex::new(());

fn changing() -> MutexGuard<'static, ()> {
    CHANGING.lock().unwrap_or_else(|poison| poison.into_inner())
}

pub fn read(file: &Path) -> Used {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(file: &Path, used: &Used) {
    if let Ok(bytes) = serde_json::to_vec(used) {
        let _ = crate::runtime::config::write_atomic(file, &bytes);
    }
}

pub fn note(file: &Path, name: &str) {
    let _changing = changing();
    let mut used = read(file);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let latest = used.values().max().copied().unwrap_or(0);
    used.insert(name.to_owned(), now.max(latest + 1));
    save(file, &used);
}

pub fn newest_first(used: &Used, saved: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names: Vec<_> = used.iter().filter(|(name, _)| saved(name)).collect();
    names.sort_by_key(|(_, at)| std::cmp::Reverse(**at));
    names.into_iter().map(|(name, _)| name.clone()).collect()
}

pub fn forget(file: &Path, name: &str) -> Option<u64> {
    let _changing = changing();
    let mut used = read(file);
    let at = used.remove(name)?;
    save(file, &used);
    Some(at)
}

pub fn remember(file: &Path, name: &str, at: u64) {
    let _changing = changing();
    let mut used = read(file);
    used.entry(name.to_owned()).or_insert(at);
    save(file, &used);
}

pub fn rename(file: &Path, from: &str, to: &str) {
    let _changing = changing();
    let mut used = read(file);
    let Some(at) = used.remove(from) else {
        return;
    };
    used.insert(to.to_owned(), at);
    save(file, &used);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_use_is_kept_across_restarts_and_follows_a_new_name() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        assert!(read(&file).is_empty());
        note(&file, "One");
        note(&file, "Two");
        let used = read(&file);
        assert!(used["Two"] > used["One"]);
        rename(&file, "Two", "Second");
        assert_eq!(read(&file)["Second"], used["Two"]);
        assert_eq!(newest_first(&read(&file), |_| true), ["Second", "One"]);
        assert_eq!(newest_first(&read(&file), |name| name == "One"), ["One"]);
        let at = forget(&file, "One");
        assert_eq!(at, Some(used["One"]));
        assert_eq!(forget(&file, "One"), None);
        assert_eq!(read(&file).len(), 1);
        remember(&file, "One", used["One"]);
        assert_eq!(newest_first(&read(&file), |_| true), ["Second", "One"]);
        std::fs::write(&file, "broken").unwrap();
        assert!(read(&file).is_empty());
    }

    #[test]
    fn uses_noted_at_the_same_time_are_all_kept() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        std::thread::scope(|scope| {
            for name in 0..8 {
                let file = &file;
                scope.spawn(move || note(file, &name.to_string()));
            }
        });
        assert_eq!(read(&file).len(), 8);
    }
}
