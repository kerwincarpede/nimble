//! Moving, bringing and swapping whole Workspaces between displays by key or
//! command. A move saves the Workspace's Preferred display, as dragging it on
//! the Displays map does, then shows it on its new display.

use super::{Manager, State, editor::Edit};
use crate::tiling::actions::{DeskVerb, DisplayMove};
use crate::tiling::{Screen, display_of, display_toward, rules::named_display};

/// Saves an edit through the Workspaces page's path and tells its window.
pub(super) fn editor(app: tauri::AppHandle) -> super::WorkspaceEditor {
    Box::new(move |manager, edit| {
        use tauri::Manager as _;
        let runtime = app.state::<crate::runtime::RuntimeState>();
        let (folder, revision) = {
            let store = runtime.store();
            let revision = store.current_revision().map_err(|e| e.to_string())?;
            (store.folder().display().to_string(), revision)
        };
        let revision = super::editor::commit(Some(manager), &runtime, &folder, &revision, edit)?;
        crate::runtime::announce_change(&app, &revision);
        Ok(())
    })
}

/// How Preferred display names `screen`: `built-in` for the only built-in
/// display, its name when no other display shares it, or else its ID.
pub(super) fn preference(screen: &Screen, screens: &[Screen]) -> String {
    if screen.built_in && screens.iter().filter(|s| s.built_in).count() == 1 {
        return "built-in".into();
    }
    if named_display(&screen.name, screens, |s| &s.name).is_some_and(|s| s.id == screen.id) {
        return screen.name.trim().to_owned();
    }
    screen.id.clone()
}

/// The Workspaces to give a new display, and the ones to show afterwards, in
/// order: the last one shown keeps focus.
struct Plan {
    /// Each Workspace with its new Preferred display.
    moves: Vec<(String, String)>,
    show: Vec<String>,
}

impl Manager {
    /// The display keys act on: the focused window's, else the focused
    /// Workspace's, else the first.
    fn focused_display(&self, state: &State, screens: &[Screen]) -> Option<Screen> {
        let mut tiler = self.tiler.lock().unwrap();
        if let Some(stepped) = tiler.key_display() {
            return screens.iter().find(|screen| screen.id == stepped).cloned();
        }
        let focused = tiler.focused();
        let id = focused
            .and_then(|id| tiler.desktop().live_frame(id).ok())
            .and_then(|frame| display_of(screens, frame))
            .or_else(|| state.desks.display_of(state.desks.focus().0, screens))
            .or_else(|| screens.first())
            .map(|screen| screen.id.clone())?;
        screens.iter().find(|screen| screen.id == id).cloned()
    }

    /// The Preferred display a Workspace has saved, empty for the main display.
    fn preferred_display(&self, name: &str) -> String {
        let state = self.state.lock().unwrap();
        state
            .desks
            .config
            .named
            .iter()
            .find(|desk| desk.name == name)
            .map(|desk| desk.display.clone())
            .unwrap_or_default()
    }

    fn plan_display_move(&self, verb: DeskVerb, request: DisplayMove) -> Result<Plan, String> {
        let state = self.state.lock().unwrap();
        if !state.tiling() {
            return Err("Turn on and resume window management first.".into());
        }
        let screens = state.screens().to_vec();
        let here = self
            .focused_display(&state, &screens)
            .ok_or("No displays available.")?;
        let desks = &state.desks;
        let owned = |name: Option<&str>| name.map(str::to_owned);
        Ok(match (verb, request) {
            (_, DisplayMove::Here(reference)) => {
                let name = desks
                    .config
                    .resolve_name(&reference)
                    .ok_or("Unknown Workspace.")?
                    .to_owned();
                Plan {
                    moves: vec![(name.clone(), preference(&here, &screens))],
                    show: vec![name],
                }
            }
            (DeskVerb::SwapDisplays, DisplayMove::Toward(toward)) => {
                let there = display_toward(&screens, &here.id, toward)?;
                let mine = owned(desks.active_on(&here.id, &screens));
                let theirs = owned(desks.active_on(&there.id, &screens));
                if mine.is_none() && theirs.is_none() {
                    return Err("Neither display shows a Workspace.".into());
                }
                let mut moves = Vec::new();
                moves.extend(mine.clone().map(|m| (m, preference(there, &screens))));
                moves.extend(theirs.clone().map(|t| (t, preference(&here, &screens))));
                Plan {
                    moves,
                    show: theirs.into_iter().chain(mine).collect(),
                }
            }
            (_, DisplayMove::Toward(toward)) => {
                let name = desks.focus().0.to_owned();
                let from = desks
                    .display_of(&name, &screens)
                    .ok_or("No Workspace has focus.")?;
                let there = display_toward(&screens, &from.id, toward)?;
                Plan {
                    moves: vec![(name.clone(), preference(there, &screens))],
                    show: vec![name],
                }
            }
        })
    }

    /// Runs `workspace-move-to-display` or `workspace-swap-displays`.
    pub(super) fn move_workspace_display(
        &self,
        verb: DeskVerb,
        argument: Option<&str>,
    ) -> Result<(), String> {
        let request = argument
            .and_then(|argument| DisplayMove::parse(verb, argument))
            .ok_or("Choose a direction, or here and a Workspace.")?;
        let plan = self.plan_display_move(verb, request)?;
        let edit = self
            .edit_workspace
            .as_ref()
            .ok_or("Workspaces can't be saved yet.")?;
        // A swap saves two edits; when the second fails, the first is put
        // back, so the two Workspaces never end up on one display.
        let mut done: Vec<(String, String)> = Vec::new();
        for (name, display) in plan.moves {
            let before = self.preferred_display(&name);
            let result = edit(
                self,
                &Edit::Display {
                    name: name.clone(),
                    display,
                },
            );
            if let Err(error) = result {
                for (name, display) in done.into_iter().rev() {
                    if let Err(undo) = edit(self, &Edit::Display { name, display }) {
                        eprintln!("Nimble could not put a Workspace's display back: {undo}");
                    }
                }
                return Err(error);
            }
            done.push((name, before));
        }
        for name in plan.show {
            self.desk_command(DeskVerb::Switch, Some(&name), false)?;
        }
        Ok(())
    }
}
