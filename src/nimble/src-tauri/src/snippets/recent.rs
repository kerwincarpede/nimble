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

pub fn rename(file: &Path, from: &str, to: Option<&str>) {
    let _changing = changing();
    let mut used = read(file);
    let Some(at) = used.remove(from) else {
        return;
    };
    if let Some(to) = to {
        used.insert(to.to_owned(), at);
    }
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
        rename(&file, "Two", Some("Second"));
        assert_eq!(read(&file)["Second"], used["Two"]);
        rename(&file, "One", None);
        assert_eq!(read(&file).len(), 1);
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
