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
}

/// The titles windows had in their first [`SETTLE`]. Held in memory only.
#[derive(Default)]
pub struct TitleLatch {
    held: HashMap<WindowId, Held>,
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
        for window in windows.iter_mut() {
            let held = self.held.entry(window.id).or_insert_with(|| Held {
                first: now,
                last: now,
                title: window.traits.title.clone(),
            });
            held.last = now;
            if now.saturating_duration_since(held.first) < SETTLE {
                if held.title != window.traits.title {
                    held.title.clone_from(&window.traits.title);
                }
            } else if held.title != window.traits.title {
                window.traits.title.clone_from(&held.title);
            }
        }
        match existing {
            Some(existing) => self
                .held
                .retain(|id, held| held.last == now || existing.contains(id)),
            None => self
                .held
                .retain(|_, held| now.saturating_duration_since(held.last) < FORGET),
        }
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
