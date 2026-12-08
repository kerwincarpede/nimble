use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use tauri::AppHandle;

use crate::runtime::action::AppId;

use super::Desktop;

const RECENT_LIMIT: usize = 256;
static RECENT: Mutex<RecentWindows> = Mutex::new(RecentWindows(VecDeque::new()));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LeaderWindow {
    pub id: u64,
    pub pid: u32,
}

#[derive(Default)]
struct RecentWindows(VecDeque<u64>);

impl RecentWindows {
    fn remember(&mut self, id: u64) {
        self.0.retain(|previous| *previous != id);
        self.0.push_front(id);
        self.0.truncate(RECENT_LIMIT);
    }

    fn choose(&self, windows: &[LeaderWindow]) -> Option<LeaderWindow> {
        self.0
            .iter()
            .find_map(|id| windows.iter().find(|window| window.id == *id))
            .or_else(|| windows.first())
            .copied()
    }
}

pub(crate) fn remember_leader_window(id: u64) {
    if id != 0 {
        RECENT
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remember(id);
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn remember_windows_foreground(window: windows::Win32::Foundation::HWND) {
    remember_leader_window(super::windows::leader_window_id(window));
}

pub(crate) fn leader_front_window() -> Option<u64> {
    #[cfg(target_os = "linux")]
    let front = super::x11::front_leader_window();
    #[cfg(target_os = "windows")]
    let front = super::windows::front_leader_window();
    (front != 0).then_some(front)
}

#[derive(Default)]
pub(crate) struct LeaderAppWindows {
    hidden: HashMap<String, HiddenApp>,
}

struct HiddenApp {
    front: LeaderWindow,
    windows: Vec<LeaderWindow>,
}

impl LeaderAppWindows {
    pub(crate) fn run(
        &mut self,
        handle: &AppHandle,
        app: &AppId,
        previous_front: Option<u64>,
        hide: bool,
    ) -> Result<bool, String> {
        #[cfg(target_os = "linux")]
        if super::wayland() || !Desktop::has_local_display() {
            return Ok(false);
        }
        let desktop = Desktop::open(handle)?;
        let front = previous_front.or_else(|| desktop.leader_front());
        let windows = desktop.leader_windows(app)?;
        let key = super::super::apps::identity_key(app);
        let hidden = self.hidden.remove(&key);
        let own_front = windows
            .iter()
            .copied()
            .find(|window| Some(window.id) == front);
        let selected = own_front.or_else(|| {
            RECENT
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .choose(&windows)
        });
        let Some(selected) = selected else {
            return Ok(false);
        };
        if let Some(mut hidden) = hidden {
            hidden
                .windows
                .retain(|window| windows.contains(window) && desktop.leader_minimised(*window));
            if !hidden.windows.is_empty() {
                let to_focus = if windows.contains(&hidden.front) {
                    hidden.front
                } else {
                    selected
                };
                let mut failed = None;
                hidden.windows.retain(|window| {
                    desktop
                        .set_leader_minimised(*window, false)
                        .is_err_and(|error| {
                            failed.get_or_insert(error);
                            true
                        })
                });
                if !hidden.windows.is_empty() {
                    self.hidden.insert(key, hidden);
                }
                desktop.focus_leader_window(to_focus)?;
                return failed.map_or(Ok(true), Err);
            }
        }
        if hide
            && let Some(front) = own_front
            && !desktop.leader_minimised(front)
        {
            let mut to_minimise = windows;
            to_minimise.retain(|window| *window != front && !desktop.leader_minimised(*window));
            to_minimise.push(front);
            let mut hidden = HiddenApp {
                front,
                windows: Vec::new(),
            };
            let mut failed = None;
            for window in to_minimise {
                match desktop.set_leader_minimised(window, true) {
                    Ok(()) => hidden.windows.push(window),
                    Err(error) => {
                        failed.get_or_insert(error);
                    }
                }
            }
            if !hidden.windows.is_empty() {
                self.hidden.insert(key, hidden);
            }
            return failed.map_or(Ok(true), Err);
        }
        desktop.focus_leader_window(selected)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focuses_the_last_used_window_even_when_it_is_below_another_window() {
        let mut recent = RecentWindows::default();
        let window = |id| LeaderWindow { id, pid: 1 };
        let found = [window(1), window(2), window(3)];
        recent.remember(2);
        recent.remember(3);
        recent.remember(9);
        assert_eq!(recent.choose(&found), Some(window(3)));
        assert_eq!(recent.choose(&found[..2]), Some(window(2)));
        assert_eq!(recent.choose(&found[..1]), Some(window(1)));
        assert_eq!(recent.choose(&[]), None);
    }
}
