use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use tauri::AppHandle;

use crate::manager;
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

#[derive(Default)]
pub(crate) struct LeaderAppWindows {
    hidden: HashMap<String, HiddenApp>,
}

pub(super) struct MinimiseRequest {
    pub observed: bool,
}

struct HiddenApp {
    front: LeaderWindow,
    windows: Vec<HiddenWindow>,
    refused: Vec<LeaderWindow>,
}

struct HiddenWindow {
    window: LeaderWindow,
    minimise_observed: bool,
}

impl HiddenApp {
    fn hide(
        front: LeaderWindow,
        mut windows: Vec<LeaderWindow>,
        mut is_minimised: impl FnMut(LeaderWindow) -> bool,
        mut request: impl FnMut(LeaderWindow) -> Result<MinimiseRequest, String>,
    ) -> (Self, Result<(), String>) {
        windows.retain(|window| *window != front && !is_minimised(*window));
        windows.push(front);
        let mut hidden = Self {
            front,
            windows: Vec::new(),
            refused: Vec::new(),
        };
        let mut failure = None;
        for window in windows {
            match request(window) {
                Ok(request) => hidden.windows.push(HiddenWindow {
                    window,
                    minimise_observed: request.observed,
                }),
                Err(error) => {
                    hidden.refused.push(window);
                    failure.get_or_insert(error);
                }
            }
        }
        (hidden, failure.map_or(Ok(()), Err))
    }

    // False once any other window of the app is open again: the user has brought
    // the app back, so the windows still minimised are theirs to manage.
    fn still_hidden(
        &mut self,
        open: &[LeaderWindow],
        mut is_minimised: impl FnMut(LeaderWindow) -> bool,
        mut is_minimising: impl FnMut(LeaderWindow) -> bool,
    ) -> bool {
        self.windows.retain(|hidden| open.contains(&hidden.window));
        !self.windows.is_empty()
            && open.iter().all(|window| {
                let queued = self
                    .windows
                    .iter()
                    .any(|hidden| hidden.window == *window && !hidden.minimise_observed);
                self.refused.contains(window)
                    || is_minimised(*window)
                    || (queued && is_minimising(*window))
            })
    }

    fn restore(
        &mut self,
        mut request: impl FnMut(LeaderWindow) -> Result<MinimiseRequest, String>,
    ) -> Result<(), String> {
        let mut failure = None;
        self.windows.retain(|hidden| {
            request(hidden.window).is_err_and(|error| {
                failure.get_or_insert(error);
                true
            })
        });
        failure.map_or(Ok(()), Err)
    }
}

fn last_used(windows: &[LeaderWindow]) -> Option<LeaderWindow> {
    RECENT
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .choose(windows)
}

fn next_window(
    windows: &[LeaderWindow],
    recent: impl Fn(&[LeaderWindow]) -> Option<LeaderWindow>,
    elsewhere: impl Fn(LeaderWindow) -> bool,
    minimised: impl Fn(LeaderWindow) -> bool,
) -> Option<LeaderWindow> {
    let last = recent(windows)?;
    if !elsewhere(last) {
        return Some(last);
    }
    let shown: Vec<_> = windows
        .iter()
        .copied()
        .filter(|window| !minimised(*window))
        .collect();
    recent(&shown).or(Some(last))
}

fn focus_or_retry(
    mut selected: LeaderWindow,
    mut find: impl FnMut() -> Result<Vec<LeaderWindow>, String>,
    mut focus: impl FnMut(LeaderWindow) -> Result<(), String>,
) -> Result<bool, String> {
    let mut retries = 2;
    loop {
        let Err(error) = focus(selected) else {
            return Ok(true);
        };
        let windows = find()?;
        if windows.contains(&selected) {
            return Err(error);
        }
        let Some(remaining) = last_used(&windows) else {
            return Ok(false);
        };
        if retries == 0 {
            return Err(error);
        }
        selected = remaining;
        retries -= 1;
    }
}

impl LeaderAppWindows {
    pub(crate) fn any(handle: &AppHandle, app: &AppId) -> bool {
        Desktop::open(handle)
            .and_then(|desktop| desktop.leader_windows(app))
            .is_ok_and(|windows| !windows.is_empty())
    }

    pub(crate) fn run(
        &mut self,
        handle: &AppHandle,
        app: &AppId,
        hide: bool,
    ) -> Result<bool, String> {
        #[cfg(target_os = "linux")]
        if super::wayland() || !Desktop::has_local_display() {
            return Ok(manager::show_leader_app(app, &[])? == manager::DeskOutcome::Done);
        }
        let desktop = Desktop::open(handle)?;
        let front = desktop.leader_front();
        let windows = desktop.leader_windows(app)?;
        let key = super::super::apps::identity_key(app);
        let away = manager::hidden_windows();
        let parked = |window: LeaderWindow| away.minimised.contains(&window.id);
        let elsewhere =
            |window: LeaderWindow| away.elsewhere.contains(&desktop.leader_owner(window));
        let hidden = self
            .hidden
            .remove(&key)
            .filter(|hidden| !hidden.windows.iter().any(|hidden| parked(hidden.window)));
        let own_front = windows
            .iter()
            .copied()
            .find(|window| Some(window.id) == front);
        let selected = own_front.or_else(|| {
            next_window(&windows, last_used, elsewhere, |window| {
                desktop.leader_minimised(window)
            })
        });
        let Some(selected) = selected else {
            return Ok(false);
        };
        let show_workspace = |window: LeaderWindow| {
            if desktop.leader_minimised(window) {
                manager::show_leader_app(app, &[desktop.leader_owner(window)]).map(drop)
            } else {
                Ok(())
            }
        };
        let focus = |window| {
            focus_or_retry(
                window,
                || desktop.leader_windows(app),
                |window| desktop.focus_leader_window(window),
            )
        };
        let unparked: Vec<_> = windows
            .iter()
            .copied()
            .filter(|window| !parked(*window))
            .collect();
        if let Some(mut hidden) = hidden
            && hidden.still_hidden(
                &unparked,
                |window| desktop.leader_minimised(window),
                |window| desktop.leader_minimising(window),
            )
        {
            let to_focus = if windows.contains(&hidden.front) {
                hidden.front
            } else {
                selected
            };
            if let Err(error) = show_workspace(to_focus) {
                self.hidden.insert(key, hidden);
                return Err(error);
            }
            let restored = hidden.restore(|window| desktop.set_leader_minimised(window, false));
            if !hidden.windows.is_empty() {
                self.hidden.insert(key, hidden);
            }
            let focused = focus(to_focus)?;
            return if focused {
                restored.map(|()| true)
            } else {
                Ok(false)
            };
        }
        if hide
            && let Some(front) = own_front
            && !desktop.leader_minimised(front)
        {
            let (hidden, result) = HiddenApp::hide(
                front,
                windows,
                |window| desktop.leader_minimised(window),
                |window| desktop.set_leader_minimised(window, true),
            );
            if !hidden.windows.is_empty() {
                self.hidden.insert(key, hidden);
            }
            return result.map(|()| true);
        }
        show_workspace(selected)?;
        focus(selected)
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

    #[test]
    fn restores_windows_with_queued_minimisation_after_a_partial_hide() {
        let window = |id| LeaderWindow { id, pid: 1 };
        let (minimised, delayed, denied, already_minimised) =
            (window(1), window(2), window(3), window(4));
        let open = vec![minimised, delayed, denied, already_minimised];
        let (mut hidden, result) = HiddenApp::hide(
            delayed,
            open.clone(),
            |window| window == already_minimised,
            |window| {
                assert_ne!(window, already_minimised);
                if window == denied {
                    Err("The app refused minimisation.".into())
                } else {
                    Ok(MinimiseRequest {
                        observed: window == minimised,
                    })
                }
            },
        );
        assert!(result.is_err());
        let iconic = |window| window == minimised || window == already_minimised;
        assert!(hidden.still_hidden(&open, iconic, |window| window == delayed));
        let mut restored = Vec::new();
        hidden
            .restore(|window| {
                restored.push(window);
                Ok(MinimiseRequest {
                    observed: window == minimised,
                })
            })
            .unwrap();
        assert_eq!(restored, [minimised, delayed]);
        assert!(hidden.windows.is_empty());
    }

    #[test]
    fn forgets_hidden_windows_once_the_user_brings_the_app_back() {
        let window = |id| LeaderWindow { id, pid: 1 };
        let (first, second, new) = (window(1), window(2), window(3));
        let hide = |observed| {
            HiddenApp::hide(
                second,
                vec![first, second],
                |_| false,
                |_| Ok(MinimiseRequest { observed }),
            )
            .0
        };
        let both = [first, second];
        for observed in [true, false] {
            assert!(hide(observed).still_hidden(&both, |_| true, |_| false));
            assert!(!hide(observed).still_hidden(&both, |window| window == first, |_| false));
            let open = [first, second, new];
            assert!(!hide(observed).still_hidden(&open, |window| window != new, |_| false));
            assert!(!hide(observed).still_hidden(&[], |_| true, |_| true));
        }
        assert!(!hide(true).still_hidden(&both, |window| window == first, |_| true));
    }

    #[test]
    fn a_shown_window_comes_before_one_in_a_hidden_workspace() {
        let window = |id| LeaderWindow { id, pid: 1 };
        let windows = [window(1), window(2), window(3)];
        let next = |elsewhere: &[u64], minimised: &[u64], order: &[u64]| {
            next_window(
                &windows,
                |open| {
                    order
                        .iter()
                        .find_map(|id| open.iter().find(|window| window.id == *id))
                        .copied()
                },
                |window| elsewhere.contains(&window.id),
                |window| elsewhere.contains(&window.id) || minimised.contains(&window.id),
            )
        };
        assert_eq!(next(&[2], &[], &[2, 3, 1]), Some(window(3)));
        assert_eq!(next(&[2], &[1, 3], &[2, 3, 1]), Some(window(2)));
        assert_eq!(next(&[2], &[3], &[3, 2, 1]), Some(window(3)));
        assert_eq!(next(&[3], &[3], &[3, 2, 1]), Some(window(2)));
        assert_eq!(next(&[1, 2, 3], &[], &[2, 3, 1]), Some(window(2)));
        assert_eq!(next(&[], &[], &[1, 2, 3]), Some(window(1)));
    }

    #[test]
    fn retries_a_vanished_window_or_opens_the_app_if_no_window_remains() {
        let selected = LeaderWindow { id: 1, pid: 1 };
        let remaining = LeaderWindow { id: 2, pid: 1 };
        let mut attempted = Vec::new();
        let found = focus_or_retry(
            selected,
            || Ok(vec![remaining]),
            |window| {
                attempted.push(window);
                if window == selected {
                    Err("The window closed.".into())
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(found, Ok(true));
        assert_eq!(attempted, [selected, remaining]);
        assert_eq!(
            focus_or_retry(
                selected,
                || Ok(Vec::new()),
                |_| Err("The window closed.".into())
            ),
            Ok(false)
        );
        assert_eq!(
            focus_or_retry(
                selected,
                || Ok(vec![selected]),
                |_| Err("The window refused focus.".into())
            ),
            Err("The window refused focus.".into())
        );
    }
}
