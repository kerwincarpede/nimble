//! Holds each window's title still once it has been open for a moment, so
//! title rules act only on a window that just appeared.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::Observed;
use super::tree::WindowId;

/// How long a new window's title changes still count for its rules.
pub const SETTLE: Duration = Duration::from_secs(2);

/// How long a window that no list mentions is remembered.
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
    /// gives it back the title it had then.
    pub fn apply(&mut self, windows: &mut [Observed], now: Instant) {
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
        self.held
            .retain(|_, held| now.saturating_duration_since(held.last) < FORGET);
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
        latch.apply(&mut windows, start);
        let mut windows = vec![window(1, "Picture-in-Picture")];
        latch.apply(&mut windows, start + Duration::from_millis(1500));
        assert!(
            config.floats_app(windows[0].app()),
            "changes in the first 2 seconds count"
        );

        let mut later = vec![window(1, "News - Browser")];
        latch.apply(&mut later, start + Duration::from_secs(10));
        assert_eq!(later[0].traits.title, "Picture-in-Picture");
        assert!(config.floats_app(later[0].app()), "the placement stays");

        let mut other = vec![window(2, "Notes")];
        latch.apply(&mut other, start + Duration::from_secs(10));
        let mut other = vec![window(2, "Picture-in-Picture")];
        latch.apply(&mut other, start + Duration::from_secs(13));
        assert!(
            !config.floats_app(other[0].app()),
            "a late title doesn't float it"
        );
    }

    #[test]
    fn a_window_missing_from_a_list_keeps_its_title_and_is_forgotten_later() {
        let start = Instant::now();
        let mut latch = TitleLatch::default();
        latch.apply(&mut [window(1, "First")], start);
        latch.apply(&mut [window(2, "Other")], start + Duration::from_secs(5));
        let mut back = [window(1, "Second")];
        latch.apply(&mut back, start + Duration::from_secs(6));
        assert_eq!(back[0].traits.title, "First");
        latch.apply(&mut [], start + Duration::from_secs(120));
        let mut reused = [window(1, "Second")];
        latch.apply(&mut reused, start + Duration::from_secs(121));
        assert_eq!(reused[0].traits.title, "Second");
    }
}
