use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::runtime::action::Platform;

use super::actions::Direction;
use super::tree::{InnerGaps, Orientation, Rect, WindowId};

pub const ZONE_SCALE: i32 = 10_000;
const MIN_ZONE: i32 = 800;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DragModifier {
    Off,
    Shift,
    Control,
    #[default]
    Command,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DesktopDragModifier {
    Off,
    Shift,
    #[default]
    Control,
    Alt,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub command: bool,
}

impl Modifiers {
    const SHIFT: Self = Self {
        shift: true,
        control: false,
        alt: false,
        command: false,
    };
    const CONTROL: Self = Self {
        shift: false,
        control: true,
        alt: false,
        command: false,
    };
    const ALT: Self = Self {
        shift: false,
        control: false,
        alt: true,
        command: false,
    };
    const COMMAND: Self = Self {
        shift: false,
        control: false,
        alt: false,
        command: true,
    };
}

impl DragModifier {
    pub(crate) fn keys(self) -> Option<Modifiers> {
        match self {
            Self::Off => None,
            Self::Shift => Some(Modifiers::SHIFT),
            Self::Control => Some(Modifiers::CONTROL),
            Self::Command => Some(Modifiers::COMMAND),
        }
    }

    fn held(self, modifiers: Modifiers) -> bool {
        match self {
            Self::Off => false,
            Self::Shift => modifiers == Modifiers::SHIFT,
            Self::Control => modifiers == Modifiers::CONTROL,
            Self::Command => modifiers == Modifiers::COMMAND,
        }
    }
}

impl DesktopDragModifier {
    pub(crate) fn keys(self) -> Option<Modifiers> {
        match self {
            Self::Off => None,
            Self::Shift => Some(Modifiers::SHIFT),
            Self::Control => Some(Modifiers::CONTROL),
            Self::Alt => Some(Modifiers::ALT),
        }
    }

    fn held(self, modifiers: Modifiers) -> bool {
        match self {
            Self::Off => false,
            Self::Shift => modifiers == Modifiers::SHIFT,
            Self::Control => modifiers == Modifiers::CONTROL,
            Self::Alt => modifiers == Modifiers::ALT,
        }
    }
}

impl super::TilingConfig {
    pub(super) fn zone_key_held(&self, platform: Platform, modifiers: Modifiers) -> bool {
        match platform {
            Platform::Macos => self.zone_drag_modifier.held(modifiers),
            Platform::Windows | Platform::Linux => self.desktop_zone_drag_modifier.held(modifiers),
        }
    }

    pub(crate) fn zone_key(&self, platform: Platform) -> Option<Modifiers> {
        match platform {
            Platform::Macos => self.zone_drag_modifier.keys(),
            Platform::Windows | Platform::Linux => self.desktop_zone_drag_modifier.keys(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ZoneSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<super::tree::Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone_layout: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ZoneSpacing {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<super::rules::InnerGapInput>,
    #[serde(skip_serializing_if = "super::rules::EdgeOverrides::is_empty")]
    pub outer: super::rules::EdgeOverrides,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZoneLayout {
    pub id: String,
    pub name: String,
    pub zones: Vec<Zone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<ZoneSpacing>,
}

pub fn preset(id: &str) -> Option<ZoneLayout> {
    let (name, columns): (&str, &[i32]) = match id {
        "whole" => ("Whole display", &[0, ZONE_SCALE]),
        "halves" => ("Halves", &[0, 5000, ZONE_SCALE]),
        "thirds" => ("Thirds", &[0, 3333, 6667, ZONE_SCALE]),
        "main-and-sides" => ("Main and sides", &[0, 2500, 7500, ZONE_SCALE]),
        _ => return None,
    };
    let mut zones: Vec<_> = columns
        .windows(2)
        .enumerate()
        .map(|(index, ends)| Zone {
            id: format!("{id}-{}", index + 1),
            x: ends[0],
            y: 0,
            width: ends[1] - ends[0],
            height: ZONE_SCALE,
        })
        .collect();
    if id == "main-and-sides" {
        zones.swap(0, 1);
    }
    Some(ZoneLayout {
        id: id.into(),
        name: name.into(),
        zones,
        spacing: None,
    })
}

fn valid_identity(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}

impl ZoneLayout {
    pub fn validate_all(layouts: &[Self]) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for layout in layouts {
            if !ids.insert(&layout.id) || preset(&layout.id).is_some() {
                return Err("Each zone layout needs its own ID.".into());
            }
            layout.validate()?;
        }
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if !valid_identity(&self.id) || !valid_identity(&self.name) {
            return Err("Each zone layout needs an ID and a name.".into());
        }
        let mut ids = BTreeSet::new();
        for zone in &self.zones {
            if !valid_identity(&zone.id) || !ids.insert(&zone.id) {
                return Err(format!("Each zone in {} needs its own ID.", self.name));
            }
            let size = |start: i32, length: i32| {
                start >= 0 && length >= MIN_ZONE && start <= ZONE_SCALE.saturating_sub(length)
            };
            if !size(zone.x, zone.width) || !size(zone.y, zone.height) {
                return Err(format!(
                    "A zone in {} is out of bounds or too small.",
                    self.name
                ));
            }
        }
        let mut area = 0;
        for (index, zone) in self.zones.iter().enumerate() {
            for other in &self.zones[..index] {
                if zone.x < other.x + other.width
                    && other.x < zone.x + zone.width
                    && zone.y < other.y + other.height
                    && other.y < zone.y + zone.height
                {
                    return Err(format!("Zones in {} overlap.", self.name));
                }
            }
            area += zone.width * zone.height;
        }
        if area != ZONE_SCALE * ZONE_SCALE {
            return Err(format!(
                "Zones in {} must cover the whole display.",
                self.name
            ));
        }
        Ok(())
    }
}

fn axis_frame(start: i32, length: i32, span: i32, gap: i32) -> (i32, i32) {
    let end = start + length;
    let project = |at: i32| {
        ((i64::from(at) * i64::from(span) + i64::from(ZONE_SCALE / 2)) / i64::from(ZONE_SCALE))
            as i32
    };
    let max_gap = (i64::from(span) * i64::from(MIN_ZONE) / i64::from(ZONE_SCALE)) as i32 - 1;
    let gap = gap.min(max_gap.max(0));
    let left = project(start) + if start > 0 { (gap + 1) / 2 } else { 0 };
    let right = project(end) - if end < ZONE_SCALE { gap / 2 } else { 0 };
    (left, (right - left).max(0))
}

impl Zone {
    pub(super) fn frame(&self, area: Rect, gap: InnerGaps, orientation: Orientation) -> Rect {
        let (x, width, y, height) = if orientation == Orientation::Vertical {
            (self.y, self.height, self.x, self.width)
        } else {
            (self.x, self.width, self.y, self.height)
        };
        let (x, width) = axis_frame(x, width, area.width, gap.horizontal);
        let (y, height) = axis_frame(y, height, area.height, gap.vertical);
        Rect {
            x: area.x + x,
            y: area.y + y,
            width,
            height,
        }
    }
}

pub(super) type Assignments = BTreeMap<WindowId, String>;

#[derive(Debug, PartialEq)]
pub(super) struct LeftZone {
    pub(super) tree: String,
    pub(super) zone: String,
    pub(super) shared: bool,
}

impl ZoneLayout {
    pub(super) fn neighbour(
        &self,
        source: &str,
        direction: Direction,
        orientation: Orientation,
    ) -> Option<&str> {
        let frame = |zone: &Zone| {
            zone.frame(
                Rect {
                    x: 0,
                    y: 0,
                    width: ZONE_SCALE,
                    height: ZONE_SCALE,
                },
                InnerGaps::all(0),
                orientation,
            )
        };
        let source = frame(self.zones.iter().find(|zone| zone.id == source)?);
        self.zones
            .iter()
            .enumerate()
            .filter_map(|(index, zone)| {
                let target = frame(zone);
                let (touches, overlap) = match direction {
                    Direction::Left | Direction::Right => {
                        let touches = if direction == Direction::Left {
                            target.x + target.width == source.x
                        } else {
                            source.x + source.width == target.x
                        };
                        (
                            touches,
                            (source.y + source.height).min(target.y + target.height)
                                - source.y.max(target.y),
                        )
                    }
                    Direction::Up | Direction::Down => {
                        let touches = if direction == Direction::Up {
                            target.y + target.height == source.y
                        } else {
                            source.y + source.height == target.y
                        };
                        (
                            touches,
                            (source.x + source.width).min(target.x + target.width)
                                - source.x.max(target.x),
                        )
                    }
                };
                (touches && overlap > 0).then_some((
                    std::cmp::Reverse(overlap),
                    index,
                    zone.id.as_str(),
                ))
            })
            .min()
            .map(|(_, _, id)| id)
    }

    pub(super) fn bring_back(
        &self,
        assignments: &mut Assignments,
        windows: &[WindowId],
        key: &str,
        left: &mut BTreeMap<WindowId, LeftZone>,
    ) {
        for id in windows {
            let Some(place) = left.remove(id) else {
                continue;
            };
            let free = place.shared || !assignments.values().any(|taken| *taken == place.zone);
            if place.tree == key && free && self.zones.iter().any(|zone| zone.id == place.zone) {
                assignments.entry(*id).or_insert(place.zone);
            }
        }
    }

    pub(super) fn frames(
        &self,
        assignments: &mut Assignments,
        windows: &[WindowId],
        known_focus: [Option<WindowId>; 2],
        area: Rect,
        inner: InnerGaps,
        orientation: Orientation,
    ) -> Vec<(WindowId, Rect)> {
        let frames: BTreeMap<_, _> = self
            .zones
            .iter()
            .map(|zone| (zone.id.as_str(), zone.frame(area, inner, orientation)))
            .collect();
        assignments.retain(|id, zone| windows.contains(id) && frames.contains_key(zone.as_str()));
        let Some(first) = self.zones.first() else {
            return Vec::new();
        };
        let mut taken: BTreeSet<_> = assignments.values().cloned().collect();
        for &id in windows {
            if assignments.contains_key(&id) {
                continue;
            }
            let zone = self
                .zones
                .iter()
                .find(|zone| !taken.contains(&zone.id))
                .map(|zone| &zone.id)
                .or_else(|| {
                    known_focus
                        .iter()
                        .flatten()
                        .find_map(|id| assignments.get(id))
                })
                .unwrap_or(&first.id)
                .clone();
            taken.insert(zone.clone());
            assignments.insert(id, zone);
        }
        windows
            .iter()
            .filter_map(|id| Some((*id, *frames.get(assignments.get(id)?.as_str())?)))
            .collect()
    }
}

pub(super) fn fit_minimum(frame: Rect, area: Rect, (min_width, min_height): (i32, i32)) -> Rect {
    let fit = |start: i32, size: i32, minimum: i32, low: i32, span: i32| {
        if minimum <= size {
            return (start, size);
        }
        let centre = start + size / 2;
        (
            (centre - minimum / 2).clamp(low, low + (span - minimum).max(0)),
            minimum,
        )
    };
    let (x, width) = fit(frame.x, frame.width, min_width, area.x, area.width);
    let (y, height) = fit(frame.y, frame.height, min_height, area.y, area.height);
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_reads_its_own_zone_drag_key() {
        let config: crate::tiling::TilingConfig =
            serde_json::from_value(serde_json::json!({"zoneDragModifier": "shift"})).unwrap();
        assert!(config.zone_key_held(Platform::Macos, Modifiers::SHIFT));
        assert!(!config.zone_key_held(Platform::Macos, Modifiers::CONTROL));
        for platform in [Platform::Windows, Platform::Linux] {
            assert!(config.zone_key_held(platform, Modifiers::CONTROL));
            assert!(!config.zone_key_held(platform, Modifiers::SHIFT));
            assert!(!config.zone_key_held(
                platform,
                Modifiers {
                    shift: true,
                    ..Modifiers::CONTROL
                }
            ));
        }
        let default = crate::tiling::TilingConfig::default();
        assert!(default.zone_key_held(Platform::Macos, Modifiers::COMMAND));
        assert!(!default.zone_key_held(Platform::Macos, Modifiers::default()));
    }

    #[test]
    fn a_directional_move_prefers_the_longer_shared_edge_and_follows_display_rotation() {
        let zone = |id: &str, x, y, width, height| Zone {
            id: id.into(),
            x,
            y,
            width,
            height,
        };
        let layout = ZoneLayout {
            id: "split".into(),
            name: "Split".into(),
            zones: vec![
                zone("left", 0, 0, 5000, 10000),
                zone("small", 5000, 0, 5000, 2500),
                zone("large", 5000, 2500, 5000, 7500),
            ],
            spacing: None,
        };
        assert_eq!(
            layout.neighbour("left", Direction::Right, Orientation::Horizontal),
            Some("large")
        );
        assert_eq!(
            layout.neighbour("left", Direction::Down, Orientation::Horizontal),
            None
        );
        assert_eq!(
            layout.neighbour("large", Direction::Up, Orientation::Horizontal),
            Some("small")
        );
        assert_eq!(
            layout.neighbour("left", Direction::Down, Orientation::Vertical),
            Some("large")
        );
        assert_eq!(
            layout.neighbour("left", Direction::Right, Orientation::Vertical),
            None
        );
    }

    #[test]
    fn presets_cover_the_display_in_fill_order() {
        for id in ["whole", "halves", "thirds", "main-and-sides"] {
            let layout = preset(id).unwrap();
            assert!(layout.validate().is_ok());
            assert_eq!(layout, preset(id).unwrap());
        }
        assert_eq!(preset("main-and-sides").unwrap().zones[0].width, 5000);
        assert_eq!(preset("whole").unwrap().zones.len(), 1);
    }

    #[test]
    fn layouts_reject_gaps_overlap_and_repeated_ids() {
        let mut layout = preset("halves").unwrap();
        layout.id = "desk".into();
        assert!(ZoneLayout::validate_all(&[layout.clone()]).is_ok());
        layout.zones[0].width -= 1;
        assert!(layout.validate().is_err());
        layout.zones[0].width += 2;
        assert!(layout.validate().is_err());
        layout.zones[0].width -= 1;
        layout.zones[0].id = layout.zones[1].id.clone();
        assert!(layout.validate().is_err());
    }
}
