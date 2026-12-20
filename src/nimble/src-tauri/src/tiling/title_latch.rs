//! Holds each window's title still once it has been open for a moment, so
//! title rules act only on a window that just appeared.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use super::Observed;
use super::tree::WindowId;

/// How long a new window's title changes still count for its rules.
pub const SETTLE: Duration = Duration::from_secs(2);

/// How long a window that no list mentions is remembered when the desktop
/// cannot say which windows still exist.
const FORGET: Duration = Duration::from_secs(60);

struct Held {
    first: Instant,
    last: Instant,
    title: String,
    /// Seen as a dialog in its first [`SETTLE`]. Sway and Hyprland stop
    /// calling a floating window a dialog while Nimble hides it, so this keeps
    /// its rule matching.
    dialog: bool,
}

/// The titles windows had in their first [`SETTLE`]. Held in memory only.
#[derive(Default)]
pub struct TitleLatch {
    visible: Vec<(WindowId, Held)>,
    absent: HashMap<WindowId, Held>,
}

impl TitleLatch {
    /// Lets each window's title change during its first [`SETTLE`], then
    /// gives it back the title it had then. A window is forgotten only once
    /// it is neither listed nor in `existing`, the windows the desktop still
    /// knows, such as minimised ones that leave the list on Windows.
    pub fn apply(
        &mut self,
        windows: &mut [Observed],
        existing: Option<&BTreeSet<WindowId>>,
        now: Instant,
    ) {
        if !self
            .visible
            .iter()
            .map(|(id, _)| *id)
            .eq(windows.iter().map(|w| w.id))
        {
            self.absent.extend(self.visible.drain(..));
            self.visible.extend(windows.iter().map(|window| {
                let held = self.absent.remove(&window.id).unwrap_or_else(|| Held {
                    first: now,
                    last: now,
                    title: window.traits.title.clone(),
                    dialog: window.traits.dialog,
                });
                (window.id, held)
            }));
        }
        for (window, (_, held)) in windows.iter_mut().zip(&mut self.visible) {
            held.last = now;
            if now.saturating_duration_since(held.first) < SETTLE {
                if held.title != window.traits.title {
                    held.title.clone_from(&window.traits.title);
                }
                held.dialog |= window.traits.dialog;
            } else if held.title != window.traits.title {
                window.traits.title.clone_from(&held.title);
            }
            window.traits.dialog = held.dialog;
        }
        match existing {
            Some(existing) => self
                .absent
                .retain(|id, held| held.last == now || existing.contains(id)),
            None => self
                .absent
                .retain(|_, held| now.saturating_duration_since(held.last) < FORGET),
        }
    }
}

/// Reads a window's title when it appears and again on each scan in its
/// first [`SETTLE`], then keeps it, so a retile or focus move of an older
/// window reads no title. Held in memory only.
#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
pub struct TitleWatch {
    titles: HashMap<WindowId, (Instant, String)>,
}

#[cfg(any(target_os = "macos", test))]
impl TitleWatch {
    /// The title of window `id`, calling `read` only while it is new.
    pub fn title(&mut self, id: WindowId, now: Instant, read: impl FnOnce() -> String) -> String {
        match self.titles.get_mut(&id) {
            Some((seen, title)) => watched(*seen, title, now, read),
            None => {
                let title = read();
                self.titles.insert(id, (now, title.clone()));
                title
            }
        }
    }

    /// Forgets the windows `keep` turns down.
    pub fn retain(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.titles.retain(|id, _| keep(*id));
    }
}

/// Reads the title again while the window is in its first [`SETTLE`].
#[cfg(any(target_os = "macos", test))]
fn watched(
    seen: Instant,
    title: &mut String,
    now: Instant,
    read: impl FnOnce() -> String,
) -> String {
    if now.saturating_duration_since(seen) < SETTLE {
        *title = read();
    }
    title.clone()
}

/// Like [`TitleWatch`], for windows Nimble has not given an ID, such as a
/// dialog no rule brought in, found by a key that can only be compared.
/// Held in memory only.
#[cfg(any(target_os = "macos", test))]
pub struct HeldTitles<K> {
    titles: Vec<(K, Instant, String)>,
}

#[cfg(any(target_os = "macos", test))]
impl<K> Default for HeldTitles<K> {
    fn default() -> Self {
        Self { titles: Vec::new() }
    }
}

#[cfg(any(target_os = "macos", test))]
impl<K: PartialEq> HeldTitles<K> {
    /// The title of the window `key` finds, calling `read` only while it is
    /// new.
    pub fn title(&mut self, key: K, now: Instant, read: impl FnOnce() -> String) -> String {
        match self.titles.iter_mut().find(|(held, ..)| *held == key) {
            Some((_, seen, title)) => watched(*seen, title, now, read),
            None => {
                let title = read();
                self.titles.push((key, now, title.clone()));
                title
            }
        }
    }

    /// Forgets the windows `keep` turns down.
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.titles.retain(|(key, ..)| keep(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::TilingConfig;

    fn window(id: WindowId, title: &str) -> Observed {
        let mut window = Observed {
            id,
            bundle_id: Some("com.example.browser".into()),
            app_ids: Vec::new(),
            app_name: "Browser".into(),
            traits: Default::default(),
            frame: Default::default(),
        };
        window.traits.title = title.into();
        window
    }

    #[test]
    fn the_watch_reads_no_title_on_a_retile_or_focus_move_of_an_older_window() {
        let start = Instant::now();
        let mut watch = TitleWatch::default();
        let reads = std::cell::Cell::new(0);
        let read = |title: &'static str| {
            reads.set(reads.get() + 1);
            title.to_string()
        };
        assert_eq!(watch.title(1, start, || read("New tab")), "New tab");
        assert_eq!(
            watch.title(1, start + Duration::from_millis(1500), || read("Settings")),
            "Settings"
        );
        assert_eq!(reads.get(), 2);
        for seconds in [2, 3, 60] {
            assert_eq!(
                watch.title(1, start + Duration::from_secs(seconds), || read("Later")),
                "Settings"
            );
        }
        assert_eq!(reads.get(), 2, "no read after the first 2 seconds");

        watch.retain(|id| id != 1);
        assert_eq!(
            watch.title(1, start + Duration::from_secs(61), || read("Reused")),
            "Reused"
        );
    }

    #[test]
    fn held_titles_read_a_window_without_an_id_only_while_it_is_new() {
        let start = Instant::now();
        let mut held = HeldTitles::default();
        let reads = std::cell::Cell::new(0);
        let read = |title: &'static str| {
            reads.set(reads.get() + 1);
            title.to_string()
        };
        assert_eq!(held.title((7, "a"), start, || read("Copying")), "Copying");
        assert_eq!(held.title((7, "b"), start, || read("Rename")), "Rename");
        assert_eq!(
            held.title((7, "a"), start + Duration::from_secs(1), || read(
                "Copying 3 files"
            )),
            "Copying 3 files"
        );
        for seconds in [2, 5, 600] {
            assert_eq!(
                held.title((7, "a"), start + Duration::from_secs(seconds), || read(
                    "Finishing"
                )),
                "Copying 3 files"
            );
        }
        assert_eq!(reads.get(), 3, "no read after the first 2 seconds");

        held.retain(|(_, element)| *element != "a");
        assert_eq!(
            held.title((7, "a"), start + Duration::from_secs(601), || read("New")),
            "New"
        );
        assert_eq!(
            held.title((7, "b"), start + Duration::from_secs(601), || read("Later")),
            "Rename"
        );
    }

    #[test]
    fn titles_follow_the_window_when_the_desktop_changes_order() {
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        latch.apply(&mut [window(1, "Inbox"), window(2, "Draft")], None, start);
        let mut reordered = [window(2, "Changed"), window(1, "Changed")];
        latch.apply(&mut reordered, None, start + SETTLE);
        assert_eq!(reordered[0].traits.title, "Draft");
        assert_eq!(reordered[1].traits.title, "Inbox");
    }

    #[test]
    fn a_title_change_after_the_first_two_seconds_does_not_change_the_rule() {
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({"rules": [
            {"bundleId": "com.example.browser", "title": "Picture", "manage": "float"},
        ]})))
        .unwrap();
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        let mut windows = vec![window(1, "New tab")];
        latch.apply(&mut windows, None, start);
        let mut windows = vec![window(1, "Picture-in-Picture")];
        latch.apply(&mut windows, None, start + Duration::from_millis(1500));
        assert!(
            config.floats_app(windows[0].app()),
            "changes in the first 2 seconds count"
        );

        let mut later = vec![window(1, "News - Browser")];
        latch.apply(&mut later, None, start + Duration::from_secs(10));
        assert_eq!(later[0].traits.title, "Picture-in-Picture");
        assert!(config.floats_app(later[0].app()), "the placement stays");

        let mut other = vec![window(2, "Notes")];
        latch.apply(&mut other, None, start + Duration::from_secs(10));
        let mut other = vec![window(2, "Picture-in-Picture")];
        latch.apply(&mut other, None, start + Duration::from_secs(13));
        assert!(
            !config.floats_app(other[0].app()),
            "a late title doesn't float it"
        );
    }

    #[test]
    fn a_window_seen_as_a_dialog_stays_one_while_nimble_hides_it() {
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        let mut dialog = window(1, "Save as");
        dialog.traits.dialog = true;
        latch.apply(&mut [dialog], None, start);
        // Sway stops calling a floating window a dialog once it is hidden.
        let mut hidden = [window(1, "Save as")];
        latch.apply(&mut hidden, None, start + Duration::from_secs(30));
        assert!(hidden[0].traits.dialog);
        let mut normal = [window(2, "Notes")];
        latch.apply(&mut normal, None, start + Duration::from_secs(30));
        assert!(!normal[0].traits.dialog);
    }

    #[test]
    fn a_window_missing_from_a_list_without_known_windows_is_forgotten_later() {
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        latch.apply(&mut [window(1, "First")], None, start);
        latch.apply(
            &mut [window(2, "Other")],
            None,
            start + Duration::from_secs(5),
        );
        let mut back = [window(1, "Second")];
        latch.apply(&mut back, None, start + Duration::from_secs(6));
        assert_eq!(back[0].traits.title, "First");
        latch.apply(&mut [], None, start + Duration::from_secs(120));
        let mut reused = [window(1, "Second")];
        latch.apply(&mut reused, None, start + Duration::from_secs(121));
        assert_eq!(reused[0].traits.title, "Second");
    }

    #[test]
    fn a_window_still_known_keeps_its_first_title_however_long_it_leaves_the_list() {
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({"rules": [
            {"bundleId": "com.example.browser", "title": "Picture", "manage": "float"},
        ]})))
        .unwrap();
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        let known: BTreeSet<WindowId> = [1, 2].into();
        latch.apply(&mut [window(1, "News")], Some(&known), start);
        // Minimised on Windows: missing from every list for five minutes.
        for seconds in [30, 90, 300] {
            latch.apply(
                &mut [window(2, "Other")],
                Some(&known),
                start + Duration::from_secs(seconds),
            );
        }
        let mut back = [window(1, "Picture-in-Picture")];
        latch.apply(&mut back, Some(&known), start + Duration::from_secs(301));
        assert_eq!(back[0].traits.title, "News");
        assert!(
            !config.floats_app(back[0].app()),
            "it keeps its first decision"
        );

        let gone: BTreeSet<WindowId> = [2].into();
        latch.apply(
            &mut [window(2, "Other")],
            Some(&gone),
            start + Duration::from_secs(302),
        );
        let mut reused = [window(1, "Picture-in-Picture")];
        latch.apply(&mut reused, Some(&known), start + Duration::from_secs(303));
        assert_eq!(
            reused[0].traits.title, "Picture-in-Picture",
            "a window that no longer exists is forgotten"
        );
    }
}
