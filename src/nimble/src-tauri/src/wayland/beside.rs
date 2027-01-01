use std::collections::BTreeMap;

use super::model::Frame;
use crate::tiling::WindowId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Tile,
    Managed,
    LeftAlone,
}

#[derive(Clone, Debug)]
pub(super) struct Layer {
    pub id: WindowId,
    pub pid: i32,
    pub frame: Frame,
    pub workspace: String,
    pub role: Role,
    pub fullscreen: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Stacking {
    pub raise: Vec<WindowId>,
    pub can_be_covered: bool,
}

fn overlap(a: Frame, b: Frame) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

pub(super) fn stacking(bottom_to_top: &[Layer], raised: Option<WindowId>) -> Stacking {
    let height = |at: usize, layer: &Layer| (Some(layer.id) == raised, at);
    let clear = |layer: &&Layer| {
        !bottom_to_top
            .iter()
            .any(|other| other.fullscreen && other.workspace == layer.workspace)
    };
    let mut found = Stacking::default();
    let mut reordered = Vec::new();
    for (at, layer) in bottom_to_top.iter().enumerate() {
        if layer.role != Role::LeftAlone || !clear(&layer) {
            continue;
        }
        let covering = |(_, other): &(usize, &Layer)| {
            other.workspace == layer.workspace
                && (other.role == Role::Tile
                    || (other.role == Role::Managed && other.pid == layer.pid))
                && overlap(layer.frame, other.frame)
        };
        let mut below = bottom_to_top.iter().enumerate().filter(covering).peekable();
        found.can_be_covered |= below.peek().is_some();
        let covered = below.any(|(above, other)| height(above, other) > height(at, layer));
        if covered || reordered.contains(&layer.workspace) {
            reordered.push(layer.workspace.clone());
            found.raise.push(layer.id);
        }
    }
    found
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AppWindow {
    pub id: WindowId,
    pub pid: i32,
    pub dialog: bool,
}

pub(super) fn dialogs_leaving(
    in_view: &[AppWindow],
    leaving: &[WindowId],
) -> Vec<(WindowId, WindowId)> {
    in_view
        .iter()
        .filter(|window| window.dialog && !leaving.contains(&window.id))
        .filter_map(|dialog| {
            let owners = || {
                in_view
                    .iter()
                    .filter(|window| !window.dialog && window.pid == dialog.pid)
            };
            let all_leave = owners().all(|owner| leaving.contains(&owner.id));
            let owner = owners().next().filter(|_| all_leave)?;
            Some((dialog.id, owner.id))
        })
        .collect()
}

#[derive(Debug, Default)]
pub(super) struct ShownWorkspaces(BTreeMap<String, String>);

impl ShownWorkspaces {
    pub(super) fn displaced(&mut self, now: BTreeMap<String, String>) -> Vec<String> {
        if now.is_empty() {
            return Vec::new();
        }
        let unplugged = self.0.keys().any(|display| !now.contains_key(display));
        let before = std::mem::replace(&mut self.0, now);
        if !unplugged {
            return Vec::new();
        }
        before
            .into_values()
            .filter(|workspace| !self.0.values().any(|shown| shown == workspace))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(id: WindowId, pid: i32, role: Role, x: i32, width: i32) -> Layer {
        Layer {
            id,
            pid,
            frame: Frame {
                x,
                y: 0,
                width,
                height: 100,
            },
            workspace: "1".into(),
            role,
            fullscreen: false,
        }
    }

    #[test]
    fn a_covered_window_and_those_above_it_go_back_on_top_in_their_order() {
        let dialog = layer(2, 40, Role::LeftAlone, 50, 100);
        let pip = layer(3, 41, Role::LeftAlone, 120, 50);
        let tile = layer(1, 40, Role::Tile, 0, 100);
        let beside = layer(4, 42, Role::Tile, 200, 100);
        let found = stacking(
            &[dialog.clone(), tile.clone(), pip.clone(), beside.clone()],
            None,
        );
        assert_eq!(found.raise, [2, 3]);
        assert!(found.can_be_covered);

        let in_order = [tile.clone(), beside.clone(), dialog.clone(), pip.clone()];
        let found = stacking(&in_order, None);
        assert!(found.raise.is_empty() && found.can_be_covered);
        assert_eq!(stacking(&in_order, Some(1)).raise, [2, 3]);
        assert!(stacking(&in_order, Some(4)).raise.is_empty());

        let covering = Layer {
            fullscreen: true,
            ..beside
        };
        let found = stacking(&[dialog, tile, covering], None);
        assert_eq!(found, Stacking::default());
    }

    #[test]
    fn a_floating_window_stays_below_its_own_dialogs_only() {
        let dialog = layer(2, 40, Role::LeftAlone, 0, 100);
        let other = layer(3, 41, Role::LeftAlone, 0, 100);
        let floating = layer(1, 40, Role::Managed, 0, 100);
        assert_eq!(
            stacking(&[other.clone(), dialog, floating.clone()], None).raise,
            [2]
        );
        let elsewhere = Layer {
            workspace: "2".into(),
            role: Role::Tile,
            ..floating
        };
        assert_eq!(stacking(&[other, elsewhere], None), Stacking::default());
    }

    #[test]
    fn a_dialog_leaves_with_the_last_window_of_its_app() {
        let window = |id, pid, dialog| AppWindow { id, pid, dialog };
        let in_view = [
            window(1, 40, false),
            window(2, 40, false),
            window(3, 40, true),
            window(4, 41, false),
            window(5, 41, true),
            window(6, 42, true),
        ];
        assert_eq!(dialogs_leaving(&in_view, &[1, 4]), [(5, 4)]);
        assert_eq!(dialogs_leaving(&in_view, &[1, 2]), [(3, 1)]);
        assert!(dialogs_leaving(&in_view, &[4, 5]).is_empty());
    }

    #[test]
    fn only_an_unplugged_display_displaces_the_workspaces_that_were_showing() {
        let now = |shown: &[(&str, &str)]| {
            shown
                .iter()
                .map(|(display, workspace)| ((*display).to_owned(), (*workspace).to_owned()))
                .collect::<BTreeMap<_, _>>()
        };
        let none: [&str; 0] = [];
        let mut shown = ShownWorkspaces::default();
        assert_eq!(shown.displaced(now(&[("A", "1"), ("B", "2")])), none);
        assert_eq!(shown.displaced(now(&[("A", "3"), ("B", "2")])), none);
        assert_eq!(shown.displaced(now(&[("A", "2")])), ["3"]);
        assert_eq!(shown.displaced(now(&[("A", "1")])), none);
        assert_eq!(shown.displaced(now(&[])), none);
        assert_eq!(shown.displaced(now(&[("B", "2")])), ["1"]);
    }
}
