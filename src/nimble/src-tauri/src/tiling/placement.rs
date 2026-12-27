use serde::Serialize;

use super::{Engine, Rect, Screen, TilingConfig, WindowId, fit_frame, tree::Mode};
use crate::dropzone::DropPreview;
use crate::runtime::action::Platform;
use crate::tiling::{tree::Orientation, zones::Modifiers};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneTarget {
    pub rect: Rect,
    pub number: usize,
    pub occupants: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZonePreview {
    pub layout: String,
    pub workspace: Option<String>,
    pub switches_layout: bool,
    pub zones: Vec<ZoneTarget>,
    pub selected: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Placement {
    pub(super) workspace: String,
    pub(super) display: String,
    pub(super) layout: String,
    pub(super) zone: String,
}

#[derive(Debug, Default)]
pub(super) enum Gesture {
    #[default]
    Ordinary,
    Place(Placement),
    Cancel,
}

pub(super) struct Targets {
    pub(super) area: Rect,
    pub(super) preview: ZonePreview,
    pub(super) placement: Option<Placement>,
}

impl Engine {
    pub(super) fn targets(
        &self,
        id: WindowId,
        screens: &[Screen],
        config: &TilingConfig,
        point: (i32, i32),
    ) -> Option<Targets> {
        let source = self.windows.get(&id)?.tree.as_deref();
        if source.is_some_and(|key| self.fullscreen.get(key) == Some(&id))
            || (source.is_none() && !self.zone_floats.contains_key(&id))
        {
            return None;
        }
        let screen = screens
            .iter()
            .find(|screen| screen.work_area.contains(point.0, point.1))?;
        let workspace = self.desks.tree_for(None, &screen.id);
        if self.fullscreen.contains_key(&workspace) {
            return None;
        }
        let layout = self.zone_layout_for(screens, config, &workspace);
        let spacing = layout.spacing.as_ref();
        let area = config.spaced_area(&screen.id, &screen.name, screen.work_area, spacing);
        let inner = config.spaced_inner(&screen.id, &screen.name, spacing);
        let orientation = Orientation::automatic(screen.work_area);
        let mut selected = None;
        let zones = layout
            .zones
            .iter()
            .enumerate()
            .map(|(index, zone)| {
                let rect = zone.frame(area, inner, orientation);
                if rect.contains(point.0, point.1) {
                    selected = Some(index);
                }
                let occupants = self
                    .zone_assignments
                    .get(&workspace)
                    .map_or(0, |assignments| {
                        assignments
                            .iter()
                            .filter(|&(window, assigned)| *window != id && assigned == &zone.id)
                            .count()
                    });
                ZoneTarget {
                    rect,
                    number: index + 1,
                    occupants,
                }
            })
            .collect();
        let placement = selected.map(|index| Placement {
            workspace: workspace.clone(),
            display: screen.id.clone(),
            layout: layout.id.clone(),
            zone: layout.zones[index].id.clone(),
        });
        let preview = ZonePreview {
            layout: layout.name,
            workspace: self.desks.is_desk(&workspace).then(|| workspace.clone()),
            switches_layout: self.current_mode(screens, config, &workspace) != Mode::Zones,
            zones,
            selected,
        };
        Some(Targets {
            area,
            preview,
            placement,
        })
    }

    pub(super) fn apply_zone_drop(
        &mut self,
        id: WindowId,
        source: Option<&str>,
        placement: Placement,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<String> {
        let to = placement.workspace;
        if self.desks.tree_for(None, &placement.display) != to
            || !screens.iter().any(|screen| screen.id == placement.display)
            || source.is_some_and(|key| self.fullscreen.get(key) == Some(&id))
            || self.fullscreen.contains_key(&to)
        {
            return None;
        }
        let layout = self.zone_layout_for(screens, config, &to);
        if layout.id != placement.layout
            || !layout.zones.iter().any(|zone| zone.id == placement.zone)
        {
            return None;
        }
        if source != Some(to.as_str()) {
            if let Some(source) = source {
                self.leave(screens, id, source);
            }
            self.join_window(screens, config, &to, id);
            let key: std::sync::Arc<str> = to.as_str().into();
            let member = self.windows[&id].member.clone();
            let member = self.enrol(id, &key, member.as_ref(), true);
            let tracked = self.windows.get_mut(&id)?;
            tracked.tree = Some(key);
            tracked.member = member;
        }
        let previous = self.current_mode(screens, config, &to);
        self.set_mode(&to, Mode::Zones);
        self.record_layout_change(screens, config, &to, previous);
        self.zone_assignments
            .entry(to.clone())
            .or_default()
            .insert(id, placement.zone);
        Some(to)
    }

    pub(super) fn unsnap(
        &mut self,
        id: WindowId,
        key: &str,
        frame: Rect,
        point: (i32, i32),
        screens: &[Screen],
    ) -> Option<super::Move> {
        let screen = screens
            .iter()
            .find(|screen| screen.work_area.contains(point.0, point.1))?;
        let original = self
            .floating_frames
            .get(&id)
            .or_else(|| self.originals.get(&id))
            .copied()
            .unwrap_or(frame);
        let frame = fit_frame(
            Rect {
                width: original.width,
                height: original.height,
                ..frame
            },
            screen,
            screens,
        );
        self.leave(screens, id, key);
        self.float_overrides.insert(id, true);
        self.zone_floats.insert(id, Some(key.to_owned()));
        self.floating_frames.insert(id, frame);
        let member = self.windows[&id].member.clone();
        let to: std::sync::Arc<str> = self.desks.tree_key(None, &screen.id).into();
        let member = self.enrol(id, &to, member.as_ref(), true);
        let tracked = self.windows.get_mut(&id)?;
        tracked.tree = None;
        tracked.member = member;
        tracked.unsettle();
        tracked.last = frame;
        self.placed.insert(id);
        Some(super::Move { id, frame })
    }
}

impl super::Tiler {
    pub(super) fn move_between_zones(
        &mut self,
        key: &str,
        id: WindowId,
        direction: super::actions::Direction,
        screens: &[Screen],
    ) -> Result<(), String> {
        let stale = self.desktop.stale();
        if self.engine.fullscreen.contains_key(key) || stale.contains(&id) {
            return Err("Focus a window in a visible zone first.".into());
        }
        let orientation = self.engine.orientation(screens, key);
        let assignments = self
            .engine
            .zone_assignments
            .get_mut(key)
            .ok_or("Focus a window in a zone first.")?;
        let source = assignments
            .get(&id)
            .ok_or("Focus a window in a zone first.")?;
        let destination = self.engine.active_zones[key]
            .neighbour(source, direction, orientation)
            .ok_or(super::actions::NO_ZONE_THERE)?;
        let occupants: Vec<_> = assignments
            .iter()
            .filter_map(|(&window, zone)| {
                (zone == destination
                    && !self.engine.parked.contains(&window)
                    && !stale.contains(&window))
                .then_some(window)
            })
            .collect();
        let frontmost = self.desktop.frontmost(&occupants);
        if let Some(other) = frontmost.or_else(|| occupants.first().copied()) {
            assignments.insert(other, source.clone());
        }
        assignments.insert(id, destination.into());
        self.engine.areas.remove(key);
        self.engine.zone_placement_changed = true;
        Ok(())
    }
}

impl super::Tiler {
    pub fn drag_preview(&self, screens: &[Screen], modifiers: Modifiers) -> Option<DropPreview> {
        if !self.active || !self.desktop.support().drag {
            return None;
        }
        let point = self.desktop.pointer()?;
        if self.zone_key_held(modifiers) {
            let id = self.engine.held_move?;
            // The window manager put the window back, as Escape does during a
            // drag on X11 and Windows, so letting go now places nothing.
            if !cfg!(target_os = "macos") && !self.engine.is_drag(id, self.desktop.drag_frame(id)?)
            {
                return None;
            }
            let targets = self
                .engine
                .targets(id, screens, self.engine.config.as_ref()?, point)?;
            return Some(DropPreview::Zones(
                targets.area,
                targets.preview,
                self.desktop.window_number(id),
            ));
        }
        self.drop_zone_now()
            .map(|(rect, zone, order)| DropPreview::Tile(rect, zone, order))
    }

    pub(crate) fn config(&self) -> Option<&super::TilingConfig> {
        self.engine.config.as_ref()
    }

    pub(crate) fn zone_key_held(&self, modifiers: Modifiers) -> bool {
        self.engine
            .config
            .as_ref()
            .is_some_and(|config| config.zone_key_held(Platform::current(), modifiers))
    }
}
