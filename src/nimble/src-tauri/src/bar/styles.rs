use serde::Serialize;

use super::bar_presets::{Align, Bar, Edge, Finish, Length, RowSize};
use super::preset::Preset;
use crate::highlight::look::FocusStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Zone {
    Start,
    Centre,
    End,
}

/// Every zone, in bar order: left to right, or top to bottom on a side.
pub const ZONES: [Zone; 3] = [Zone::Start, Zone::Centre, Zone::End];

impl Zone {
    fn away_from(self, other: Self) -> usize {
        let place = |zone| ZONES.iter().position(|one| *one == zone).unwrap_or(0);
        place(self).abs_diff(place(other))
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        if name.eq_ignore_ascii_case("start") {
            Some(Self::Start)
        } else if name.eq_ignore_ascii_case("centre") || name.eq_ignore_ascii_case("center") {
            Some(Self::Centre)
        } else if name.eq_ignore_ascii_case("end") {
            Some(Self::End)
        } else {
            None
        }
    }
}

pub const CAPSULES: [&str; 12] = super::widgets::IDS;

pub const DEFAULT: &str = "monolith";

pub fn draws(capsule: &str) -> bool {
    super::widgets::find(capsule).is_some_and(super::widgets::Widget::draws)
}

/// The capsules among `ids` this platform draws, in their order, so a test's
/// expectations hold on every platform.
#[cfg(test)]
pub fn drawn<'a>(ids: &[&'a str]) -> Vec<&'a str> {
    ids.iter().copied().filter(|id| draws(id)).collect()
}

#[derive(Debug)]
pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub positions: &'static [Edge],
    pub default_position: Edge,
    pub default_capsules: &'static [&'static str],
    pub zones: &'static [Zone],
    pub homes: &'static [(&'static str, Zone)],
    pub around_notch: &'static [&'static str],
    pub aside_at_notch: &'static [&'static str],
    pub workspace_tab: bool,
    pub accent: (&'static str, &'static str),
    pub focus: FocusStyle,
    look: fn() -> Preset,
    template: fn(Edge) -> Bar,
}

impl Style {
    pub fn look(&self) -> Preset {
        (self.look)()
    }

    pub fn offers(&self, position: Edge) -> bool {
        self.positions.contains(&position)
    }

    pub fn position(&self, wanted: Option<Edge>) -> Edge {
        wanted
            .filter(|position| self.offers(*position))
            .unwrap_or(self.default_position)
    }

    pub fn nearest(&self, wanted: Zone, home: Zone) -> Zone {
        self.zones
            .iter()
            .copied()
            .min_by_key(|zone| (zone.away_from(wanted), zone.away_from(home)))
            .unwrap_or(wanted)
    }

    pub fn home(&self, capsule: &str) -> Zone {
        let home = home_in(self.homes, capsule);
        self.nearest(home, home)
    }

    /// The zones `capsule` may take. At the camera the capsules a theme draws
    /// round it stay in the middle.
    pub fn zones_for(&self, capsule: &str, at_camera: bool) -> Vec<Zone> {
        if at_camera && self.around_notch.contains(&capsule) {
            vec![self.place(capsule, None, true)]
        } else {
            self.zones.to_vec()
        }
    }

    /// Whether `capsule` leaves the theme's own middle to lead the end while
    /// the camera is there, until the display puts it in the middle itself.
    pub fn steps_aside(&self, capsule: &str, saved: Option<Zone>, at_camera: bool) -> bool {
        at_camera && saved.is_none() && self.aside_at_notch.contains(&capsule)
    }

    /// The zone `capsule` is drawn in. At the camera the middle is the room
    /// next to it, on either side.
    pub fn place(&self, capsule: &str, saved: Option<Zone>, at_camera: bool) -> Zone {
        let home = self.home(capsule);
        if at_camera && self.around_notch.contains(&capsule) {
            self.nearest(Zone::Centre, home)
        } else if self.steps_aside(capsule, saved, at_camera) {
            Zone::End
        } else {
            saved.map_or(home, |zone| self.nearest(zone, home))
        }
    }

    pub fn shows_by_default(&self, capsule: &str) -> bool {
        self.default_capsules.contains(&capsule)
    }

    #[cfg(test)]
    pub fn bar(&self, position: Edge, shown: &[String]) -> Bar {
        self.bar_placed(position, shown.iter().map(|id| (id.as_str(), None)), false)
    }

    pub fn template(&self, position: Edge) -> Bar {
        (self.template)(position)
    }

    /// The bar at `position` with each capsule in the zone the display gave
    /// it, or its own.
    pub fn bar_placed<'a>(
        &self,
        position: Edge,
        shown: impl IntoIterator<Item = (&'a str, Option<Zone>)>,
        at_camera: bool,
    ) -> Bar {
        let mut bar = self.template(position);
        for (id, saved) in shown {
            let zone = self.place(id, saved, at_camera);
            let capsules = if self.steps_aside(id, saved, at_camera) {
                &mut bar.centre
            } else {
                bar.drawn_zone_mut(zone, at_camera)
            };
            capsules.push(id.to_owned());
        }
        bar
    }
}

/// Monolith: an obsidian, smoked-glass bar, its current Workspace an
/// inverted ink pill (`gemini-monolith`).
fn monolith_look() -> Preset {
    Preset {
        theme: "glass".into(),
        sleeve: "black".into(),
        tint: 90,
        ptint: 92,
        blur: h(28),
        sat: 135,
        cur: "pill".into(),
        cap_r: h(9),
        slot: h(26),
        slot_h: h(22),
        slot_r: h(11),
        size: h(13),
        weight: h(500),
        panel_r: h(10),
        dividers: false,
        effects: "nimble".into(),
        skin: "monolith".into(),
        ..Preset::default()
    }
}

/// Ember: warm terminal segments slanted across a solid strip, the current
/// Workspace a hot amber block (`opus-ember`).
fn ember_look() -> Preset {
    Preset {
        theme: "black".into(),
        tint: 100,
        ptint: 100,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(3),
        slot: h(26),
        slot_h: h(20),
        slot_r: h(3),
        size: h(13),
        weight: h(500),
        panel_r: h(6),
        bounce: 0,
        dividers: false,
        effects: "quiet".into(),
        skin: "ember".into(),
        ..Preset::default()
    }
}

fn halo_look() -> Preset {
    Preset {
        theme: "glass".into(),
        tint: 78,
        ptint: 94,
        blur: h(22),
        sat: 140,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(14),
        slot: h(22),
        slot_h: h(20),
        slot_r: h(10),
        size: h(13),
        weight: h(600),
        panel_r: h(11),
        dividers: false,
        effects: "morph".into(),
        skin: "halo".into(),
        ..Preset::default()
    }
}

/// Dynamic Capsule: one centred crystal pill with a double rim, the
/// Workspaces in a recessed well, the current one a glowing disc
/// (`gemini-dynamic-capsule`).
fn capsule_look() -> Preset {
    Preset {
        theme: "glass".into(),
        tint: 92,
        ptint: 95,
        blur: h(36),
        sat: 170,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(17),
        slot: h(26),
        slot_h: h(22),
        slot_r: h(11),
        size: h(13),
        weight: h(500),
        panel_r: h(18),
        dividers: false,
        effects: "morph".into(),
        skin: "capsule".into(),
        ..Preset::default()
    }
}

/// Overdrive: a solid band read at a glance, the current Workspace a slanted
/// amber wedge and every load a row of segments (`codex-strip-riced`).
fn overdrive_look() -> Preset {
    Preset {
        theme: "black".into(),
        tint: 100,
        ptint: 100,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: 0,
        slot: h(36),
        slot_h: h(30),
        slot_r: h(2),
        size: h(12),
        weight: h(500),
        panel_r: 0,
        bounce: 0,
        dividers: false,
        effects: "snap".into(),
        skin: "overdrive".into(),
        ..Preset::default()
    }
}

fn orchid_look() -> Preset {
    Preset {
        theme: "glass".into(),
        tint: 90,
        ptint: 100,
        blur: h(16),
        sat: 130,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(13),
        slot: h(26),
        slot_h: h(26),
        slot_r: h(13),
        size: h(13),
        weight: h(500),
        panel_r: h(18),
        dividers: false,
        effects: "spread".into(),
        skin: "orchid".into(),
        ..Preset::default()
    }
}

fn folio_look() -> Preset {
    Preset {
        theme: "black".into(),
        tint: 100,
        ptint: 100,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: 0,
        slot: h(36),
        slot_h: h(28),
        slot_r: 0,
        size: h(13),
        weight: h(500),
        panel_r: 0,
        bounce: 0,
        dividers: false,
        effects: "quiet".into(),
        skin: "folio".into(),
        ..Preset::default()
    }
}

fn transit_look() -> Preset {
    Preset {
        theme: "black".into(),
        tint: 100,
        ptint: 100,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(13),
        slot: h(36),
        slot_h: h(30),
        slot_r: h(15),
        size: h(13),
        weight: h(550),
        panel_r: h(18),
        dividers: false,
        effects: "slide".into(),
        skin: "transit".into(),
        ..Preset::default()
    }
}

fn tide_look() -> Preset {
    Preset {
        theme: "glass".into(),
        tint: 90,
        ptint: 94,
        blur: h(24),
        sat: 160,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: h(18),
        slot: h(26),
        slot_h: h(26),
        slot_r: h(13),
        size: h(13),
        weight: h(500),
        panel_r: h(16),
        dividers: false,
        effects: "rise".into(),
        skin: "tide".into(),
        ..Preset::default()
    }
}

const fn h(whole: i32) -> i32 {
    whole * 100
}

fn side(position: Edge) -> bool {
    matches!(position, Edge::Left | Edge::Right | Edge::Outer)
}

fn monolith_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Floating,
        thickness: if side(position) { 48 } else { 30 },
        margin: if side(position) { 8 } else { 4 },
        radius: if side(position) { 10 } else { 9 },
        ..Bar::default()
    }
}

fn ember_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: if side(position) { 44 } else { 28 },
        gap: if side(position) { 8 } else { 0 },
        margin: 1,
        radius: 0,
        finish: Finish::Segments,
        ..Bar::default()
    }
}

fn halo_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Fit,
        align: Align::Centre,
        thickness: if side(position) { 44 } else { 34 },
        margin: 8,
        radius: if side(position) { 14 } else { 17 },
        hugs_camera: true,
        least_at_camera: 30,
        ..Bar::default()
    }
}

fn capsule_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Fit,
        align: Align::Centre,
        thickness: if side(position) { 46 } else { 34 },
        margin: 8,
        radius: if side(position) { 23 } else { 17 },
        hugs_camera: true,
        below_camera: 6,
        ..Bar::default()
    }
}

fn overdrive_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: if side(position) { 46 } else { 30 },
        gap: if side(position) { 8 } else { 0 },
        margin: 1,
        radius: 0,
        ..Bar::default()
    }
}

fn orchid_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Islands,
        thickness: if side(position) { 46 } else { 34 },
        margin: 10,
        radius: if side(position) { 18 } else { 17 },
        beside_camera: Some(RowSize {
            thickness: 30,
            margin: 4,
            radius: 15,
        }),
        ..Bar::default()
    }
}

fn folio_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: if side(position) { 40 } else { 28 },
        gap: if side(position) { 8 } else { 0 },
        margin: 1,
        radius: 0,
        ..Bar::default()
    }
}

fn transit_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: if side(position) { 48 } else { 40 },
        gap: if side(position) { 8 } else { 0 },
        margin: 1,
        radius: 0,
        ..Bar::default()
    }
}

fn tide_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Floating,
        thickness: if side(position) { 48 } else { 36 },
        margin: 8,
        radius: if side(position) { 24 } else { 18 },
        beside_camera: Some(RowSize {
            thickness: 28,
            margin: 2,
            radius: 14,
        }),
        ..Bar::default()
    }
}

const HOMES: [(&str, Zone); 12] = [
    ("frontApp", Zone::Start),
    ("workspaces", Zone::Centre),
    ("cpu", Zone::End),
    ("memory", Zone::End),
    ("ai", Zone::Start),
    ("network", Zone::End),
    ("bluetooth", Zone::End),
    ("teams", Zone::End),
    ("github", Zone::End),
    ("battery", Zone::End),
    ("volume", Zone::End),
    ("clock", Zone::End),
];

const OVERDRIVE_HOMES: [(&str, Zone); 3] = [
    ("workspaces", Zone::Start),
    ("ai", Zone::Start),
    ("frontApp", Zone::Centre),
];

const ORCHID_HOMES: [(&str, Zone); 4] = [
    ("workspaces", Zone::Start),
    ("frontApp", Zone::Start),
    ("ai", Zone::Start),
    ("clock", Zone::Centre),
];

fn home_in(homes: &[(&str, Zone)], capsule: &str) -> Zone {
    homes
        .iter()
        .find(|(id, _)| *id == capsule)
        .map_or(Zone::End, |(_, zone)| *zone)
}

pub fn home_zone(capsule: &str) -> Zone {
    home_in(&HOMES, capsule)
}

pub fn opt_in_slot<'a>(capsule: &str, beside: impl Iterator<Item = &'a str>) -> Option<usize> {
    if DEFAULT_CAPSULES.contains(&capsule) {
        return None;
    }
    let later = CAPSULES
        .iter()
        .skip_while(|id| **id != capsule)
        .skip(1)
        .filter(|id| home_zone(id) == home_zone(capsule))
        .collect::<Vec<_>>();
    beside
        .enumerate()
        .find(|(_, id)| later.iter().any(|later| **later == *id))
        .map(|(at, _)| at)
}

const EVERY_EDGE: [Edge; 5] = [
    Edge::Top,
    Edge::Bottom,
    Edge::Left,
    Edge::Right,
    Edge::Outer,
];

const DEFAULT_CAPSULES: [&str; 7] = [
    "frontApp",
    "workspaces",
    "cpu",
    "memory",
    "battery",
    "volume",
    "clock",
];

const ORCHID_CAPSULES: [&str; 7] = [
    "workspaces",
    "frontApp",
    "clock",
    "cpu",
    "memory",
    "battery",
    "volume",
];

static SHIPPED: [Style; 9] = [
    Style {
        id: DEFAULT,
        name: "Monolith",
        blurb: "Obsidian and smoked glass",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: true,
        accent: ("#ecedef", "#0e1014"),
        focus: FocusStyle::themed(90),
        look: monolith_look,
        template: monolith_template,
    },
    Style {
        id: "ember",
        name: "Ember",
        blurb: "Warm slanted segments",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#f4a259", "#e48f3a"),
        focus: FocusStyle::themed(55),
        look: ember_look,
        template: ember_template,
    },
    Style {
        id: "halo",
        name: "Halo",
        blurb: "A centred island of icons",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#33ccff", "#087aad"),
        focus: FocusStyle::themed(60),
        look: halo_look,
        template: halo_template,
    },
    Style {
        id: "capsule",
        name: "Dynamic Capsule",
        blurb: "One crystal pill in the middle",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#8297ff", "#485fdf"),
        focus: FocusStyle::themed(80),
        look: capsule_look,
        template: capsule_template,
    },
    Style {
        id: "overdrive",
        name: "Overdrive",
        blurb: "Slanted wedge and meters",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &OVERDRIVE_HOMES,
        around_notch: &[],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#ffb242", "#bd6000"),
        focus: FocusStyle::themed(70),
        look: overdrive_look,
        template: overdrive_template,
    },
    Style {
        id: "orchid",
        name: "Orchid",
        blurb: "Plump pastel islands",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &ORCHID_CAPSULES,
        zones: &ZONES,
        homes: &ORCHID_HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &["clock"],
        workspace_tab: false,
        accent: ("#c9a7f9", "#7c4fe0"),
        focus: FocusStyle::themed(60),
        look: orchid_look,
        template: orchid_template,
    },
    Style {
        id: "folio",
        name: "Folio",
        blurb: "An ink tab on warm paper",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#f5f3ee", "#262522"),
        focus: FocusStyle::themed(85),
        look: folio_look,
        template: folio_template,
    },
    Style {
        id: "transit",
        name: "Transit",
        blurb: "A metro line of stations",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#cfff76", "#336809"),
        focus: FocusStyle::themed(70),
        look: transit_look,
        template: transit_template,
    },
    Style {
        id: "tide",
        name: "Tide",
        blurb: "Deep water with a bright rim",
        positions: &EVERY_EDGE,
        default_position: Edge::Top,
        default_capsules: &DEFAULT_CAPSULES,
        zones: &ZONES,
        homes: &HOMES,
        around_notch: &["workspaces"],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#2dd4bf", "#0b766a"),
        focus: FocusStyle::themed(65),
        look: tide_look,
        template: tide_template,
    },
];

pub fn shipped() -> &'static [Style] {
    &SHIPPED
}

pub fn get(id: &str) -> Option<&'static Style> {
    match id {
        "monolith" => Some(&SHIPPED[0]),
        "ember" => Some(&SHIPPED[1]),
        "halo" => Some(&SHIPPED[2]),
        "capsule" => Some(&SHIPPED[3]),
        "overdrive" => Some(&SHIPPED[4]),
        "orchid" => Some(&SHIPPED[5]),
        "folio" => Some(&SHIPPED[6]),
        "transit" => Some(&SHIPPED[7]),
        "tide" => Some(&SHIPPED[8]),
        _ => None,
    }
}

pub fn default_style() -> &'static Style {
    &SHIPPED[0]
}

const RETIRED: [&str; 16] = [
    "nimble",
    "notch",
    "card",
    "islands",
    "pill",
    "centre-pill",
    "floating-bar",
    "rail",
    "left-rail",
    "right-rail",
    "outer-rail",
    "floating-rail",
    "strip",
    "frame",
    "top-and-bottom",
    "bottom-bar",
];

pub fn alias(old: &str) -> Option<(&'static Style, Edge)> {
    match old {
        "nimble" | "notch" | "card" | "islands" | "pill" | "centre-pill" | "floating-bar" => {
            Some((&SHIPPED[0], Edge::Top))
        }
        "rail" | "outer-rail" | "floating-rail" => Some((&SHIPPED[0], Edge::Outer)),
        "left-rail" => Some((&SHIPPED[0], Edge::Left)),
        "right-rail" => Some((&SHIPPED[0], Edge::Right)),
        "strip" | "frame" | "top-and-bottom" => Some((&SHIPPED[1], Edge::Top)),
        "bottom-bar" => Some((&SHIPPED[1], Edge::Bottom)),
        _ => None,
    }
}

pub fn retired() -> impl Iterator<Item = &'static str> {
    RETIRED.iter().copied()
}

pub fn is_reserved(id: &str) -> bool {
    get(id).is_some() || alias(id).is_some()
}

pub fn parse_position(name: &str) -> Option<Edge> {
    match name {
        "top" => Some(Edge::Top),
        "bottom" => Some(Edge::Bottom),
        "left" => Some(Edge::Left),
        "right" => Some(Edge::Right),
        "outer" => Some(Edge::Outer),
        _ => {
            let name = name.trim();
            [
                Edge::Top,
                Edge::Bottom,
                Edge::Left,
                Edge::Right,
                Edge::Outer,
            ]
            .into_iter()
            .find(|edge| name.eq_ignore_ascii_case(position_name(*edge)))
        }
    }
}

pub fn position_name(position: Edge) -> &'static str {
    match position {
        Edge::Top => "top",
        Edge::Bottom => "bottom",
        Edge::Left => "left",
        Edge::Right => "right",
        Edge::Outer => "outer",
    }
}

pub fn split_rule(rule: &str) -> (&str, Option<Edge>) {
    if let Some((id, position)) = rule.rsplit_once(':')
        && let Some(edge) = parse_position(position)
    {
        return (id, Some(edge));
    }
    (rule, None)
}

#[cfg(test)]
pub(super) fn spine() -> Style {
    Style {
        id: "spine",
        name: "Spine",
        blurb: "One column down the middle",
        positions: &[Edge::Left, Edge::Right],
        default_position: Edge::Left,
        default_capsules: &["workspaces", "clock"],
        zones: &[Zone::Centre],
        homes: &HOMES,
        around_notch: &[],
        aside_at_notch: &[],
        workspace_tab: false,
        accent: ("#ffffff", "#000000"),
        focus: FocusStyle::themed(70),
        look: monolith_look,
        template: monolith_template,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<String> {
        CAPSULES.iter().map(|id| (*id).to_string()).collect()
    }

    #[test]
    fn every_theme_rounds_the_focus_mark_like_the_window() {
        for style in shipped() {
            assert_eq!(
                style.focus.roundness,
                crate::highlight::Roundness::default(),
                "{}",
                style.id
            );
        }
    }

    #[test]
    fn every_theme_ships_and_monolith_is_the_default() {
        let ids: Vec<_> = shipped().iter().map(|style| style.id).collect();
        assert_eq!(
            ids,
            [
                "monolith",
                "ember",
                "halo",
                "capsule",
                "overdrive",
                "orchid",
                "folio",
                "transit",
                "tide",
            ]
        );
        assert_eq!(default_style().id, "monolith");
        for style in shipped() {
            assert!(style.offers(style.default_position), "{}", style.id);
            assert_eq!(style.default_position, Edge::Top, "{}", style.id);
            assert!(!style.blurb.is_empty());
            for capsule in style.default_capsules {
                assert!(CAPSULES.contains(capsule), "{} {capsule}", style.id);
            }
            for capsule in ["ai", "network", "bluetooth", "teams", "github"] {
                assert!(!style.shows_by_default(capsule), "{capsule} is opt-in");
            }
        }
        for id in ["nimble", "strip", "rail", "card", "islands", "pill"] {
            assert!(get(id).is_none(), "{id} is retired");
        }
    }

    #[test]
    fn a_theme_sits_on_every_edge_and_the_outer_side_away_from_other_displays() {
        let monolith = get("monolith").unwrap();
        assert_eq!(monolith.positions, EVERY_EDGE);
        assert!(monolith.offers(Edge::Outer));
        assert_eq!(monolith.position(Some(Edge::Outer)), Edge::Outer);
        let bar = monolith.bar(Edge::Outer, &all());
        assert_eq!(
            (bar.thickness, bar.margin, bar.radius),
            (48, 8, 10),
            "the outer side is a side"
        );
    }

    #[test]
    fn every_retired_id_maps_to_the_closest_theme_and_stays_reserved() {
        let mapped = |old: &str| alias(old).map(|(style, position)| (style.id, position));
        for (old, theme, position) in [
            ("nimble", "monolith", Edge::Top),
            ("notch", "monolith", Edge::Top),
            ("card", "monolith", Edge::Top),
            ("islands", "monolith", Edge::Top),
            ("pill", "monolith", Edge::Top),
            ("centre-pill", "monolith", Edge::Top),
            ("floating-bar", "monolith", Edge::Top),
            ("rail", "monolith", Edge::Outer),
            ("left-rail", "monolith", Edge::Left),
            ("right-rail", "monolith", Edge::Right),
            ("outer-rail", "monolith", Edge::Outer),
            ("floating-rail", "monolith", Edge::Outer),
            ("strip", "ember", Edge::Top),
            ("frame", "ember", Edge::Top),
            ("top-and-bottom", "ember", Edge::Top),
            ("bottom-bar", "ember", Edge::Bottom),
        ] {
            assert_eq!(mapped(old), Some((theme, position)), "{old}");
            assert!(is_reserved(old), "{old}");
            let (style, position) = alias(old).unwrap();
            assert!(style.offers(position), "{old}");
        }
        assert_eq!(retired().count(), 16);
        assert!(shipped().iter().all(|style| is_reserved(style.id)));
        assert!(alias("halo").is_none());
        assert!(alias("monolith").is_none());
        assert!(alias("studio").is_none());
        assert!(!is_reserved("studio"));
    }

    #[test]
    fn every_theme_sits_on_every_edge_with_its_own_theme_and_sizes() {
        for (id, top, sides) in [
            ("monolith", (30, 4, 9), (48, 8, 10)),
            ("ember", (28, 1, 0), (44, 1, 0)),
            ("halo", (34, 8, 17), (44, 8, 14)),
            ("capsule", (34, 8, 17), (46, 8, 23)),
            ("overdrive", (30, 1, 0), (46, 1, 0)),
            ("orchid", (34, 10, 17), (46, 10, 18)),
            ("folio", (28, 1, 0), (40, 1, 0)),
            ("transit", (40, 1, 0), (48, 1, 0)),
            ("tide", (36, 8, 18), (48, 8, 24)),
        ] {
            let style = get(id).unwrap();
            assert_eq!(style.look().skin, id, "{id} draws its own theme");
            assert!(!style.look().dividers, "{id}");
            for position in [Edge::Top, Edge::Bottom] {
                let bar = style.bar(position, &all());
                assert_eq!(
                    (bar.thickness, bar.margin, bar.radius),
                    top,
                    "{id} {position:?}"
                );
            }
            for position in [Edge::Left, Edge::Right] {
                let bar = style.bar(position, &all());
                assert_eq!(
                    (bar.thickness, bar.margin, bar.radius),
                    sides,
                    "{id} {position:?}"
                );
            }
        }
        let ember = get("ember").unwrap();
        assert_eq!(ember.bar(Edge::Top, &all()).length, Length::Full);
        assert_eq!(ember.bar(Edge::Left, &all()).finish, Finish::Segments);
        assert_eq!(ember.look().cur_fill, "accent");
        assert_eq!(
            ember.look().bounce,
            0,
            "the amber block snaps without overshoot"
        );
        let monolith = get("monolith").unwrap();
        assert_eq!(monolith.look().cur_fill, "ink");
        assert_eq!(monolith.look().effects, "nimble");
        let bar = monolith.bar(Edge::Top, &all());
        assert_eq!(bar.start, ["frontApp", "ai"], "front app and AI lead");
        assert_eq!(
            bar.centre,
            ["workspaces"],
            "the Workspaces sit in the middle"
        );
        assert_eq!(
            bar.end,
            [
                "cpu",
                "memory",
                "network",
                "bluetooth",
                "teams",
                "github",
                "battery",
                "volume",
                "clock"
            ]
        );
    }

    #[test]
    fn halo_is_a_centred_island_of_icons_with_the_workspaces_in_the_middle() {
        let halo = get("halo").unwrap();
        assert_eq!(halo.positions, EVERY_EDGE);
        for position in EVERY_EDGE {
            let bar = halo.bar(position, &all());
            assert_eq!(
                (bar.length, bar.align),
                (Length::Fit, Align::Centre),
                "{position:?}"
            );
        }
        let look = halo.look();
        assert_eq!((look.theme.as_str(), look.skin.as_str()), ("glass", "halo"));
        assert_eq!(
            (look.cur.as_str(), look.cur_fill.as_str()),
            ("pill", "accent")
        );
        assert_eq!((look.tint, look.blur, look.sat), (78, h(22), 140));
        assert_eq!((look.slot, look.slot_h, look.slot_r), (h(22), h(20), h(10)));
        assert_eq!(
            (look.size, look.weight, look.panel_r),
            (h(13), h(600), h(11))
        );
        assert!(super::super::preset::EFFECTS.contains(&look.effects.as_str()));
        let bar = halo.bar(Edge::Top, &all());
        assert_eq!(bar.start, ["frontApp", "ai"], "front app and AI lead");
        assert_eq!(
            bar.centre,
            ["workspaces"],
            "the Workspaces sit in the middle"
        );
        assert_eq!(
            bar.end,
            [
                "cpu",
                "memory",
                "network",
                "bluetooth",
                "teams",
                "github",
                "battery",
                "volume",
                "clock"
            ]
        );
        assert!(!halo.shows_by_default("ai"), "AI usage is opt-in");
    }

    #[test]
    fn dynamic_capsule_is_one_centred_crystal_pill_that_wraps_the_camera() {
        let capsule = get("capsule").unwrap();
        assert_eq!(capsule.name, "Dynamic Capsule");
        assert_eq!(capsule.positions, EVERY_EDGE);
        assert!(
            !capsule.workspace_tab,
            "other edges leave the notch to the menu bar"
        );
        for position in EVERY_EDGE {
            let bar = capsule.template(position);
            assert_eq!(
                (bar.length, bar.align),
                (Length::Fit, Align::Centre),
                "{position:?}"
            );
            assert!(bar.hugs_camera, "{position:?}");
            assert_eq!(
                bar.below_camera, 6,
                "{position:?}: the ears wrap the camera"
            );
            assert_eq!(bar.radius * 2, bar.thickness, "{position:?} is fully round");
        }
        let look = capsule.look();
        assert_eq!(
            (look.theme.as_str(), look.skin.as_str()),
            ("glass", "capsule")
        );
        assert_eq!(
            (look.cur.as_str(), look.cur_fill.as_str()),
            ("pill", "accent")
        );
        assert_eq!((look.tint, look.blur, look.sat), (92, h(36), 170));
        assert_eq!((look.slot, look.slot_h, look.slot_r), (h(26), h(22), h(11)));
        assert_eq!((look.size, look.panel_r), (h(13), h(18)));
        assert_eq!(look.effects, "morph");
        let bar = capsule.bar(Edge::Top, &all());
        assert_eq!(bar.start, ["frontApp", "ai"]);
        assert_eq!(bar.centre, ["workspaces"]);
        assert!(!capsule.shows_by_default("ai"), "AI usage is opt-in");
    }

    #[test]
    fn overdrive_is_a_solid_band_with_the_workspaces_first_and_the_app_in_the_middle() {
        let overdrive = get("overdrive").unwrap();
        for position in EVERY_EDGE {
            let bar = overdrive.bar(position, &all());
            assert_eq!(
                (bar.length, bar.finish),
                (Length::Full, Finish::Plain),
                "{position:?}"
            );
            assert_eq!(bar.start, ["workspaces", "ai"], "{position:?}");
            assert_eq!(bar.centre, ["frontApp"], "{position:?}");
            assert_eq!(bar.end.last().map(String::as_str), Some("clock"));
        }
        let look = overdrive.look();
        assert_eq!(look.cur_fill, "accent");
        assert_eq!(look.bounce, 0, "the wedge snaps without overshoot");
        assert!(super::super::preset::EFFECTS.contains(&look.effects.as_str()));
    }

    #[test]
    fn orchid_is_three_islands_with_the_workspaces_first_and_the_clock_in_the_middle() {
        let orchid = get("orchid").unwrap();
        assert_eq!(orchid.positions, EVERY_EDGE);
        let shown: Vec<String> = orchid
            .default_capsules
            .iter()
            .map(|id| (*id).to_string())
            .collect();
        for position in EVERY_EDGE {
            let bar = orchid.bar(position, &shown);
            assert_eq!(bar.length, Length::Islands, "{position:?}");
            assert_eq!(bar.start, ["workspaces", "frontApp"], "{position:?}");
            assert_eq!(bar.centre, ["clock"], "{position:?}");
            assert_eq!(
                bar.end,
                ["cpu", "memory", "battery", "volume"],
                "{position:?}"
            );
        }
        let mut default = DEFAULT_CAPSULES;
        let mut own = ORCHID_CAPSULES;
        default.sort_unstable();
        own.sort_unstable();
        assert_eq!(own, default, "the same capsules, in Orchid's order");
        assert_eq!(orchid.home("ai"), Zone::Start);
        for capsule in ["network", "bluetooth", "teams", "github"] {
            assert_eq!(orchid.home(capsule), Zone::End, "{capsule}");
        }
        let look = orchid.look();
        assert_eq!(
            (look.cur.as_str(), look.cur_fill.as_str()),
            ("pill", "accent")
        );
        assert_eq!((look.slot, look.slot_h, look.slot_r), (h(26), h(26), h(13)));
        assert_eq!(look.effects, "spread");
    }

    #[test]
    fn a_new_opt_in_widget_starts_before_the_battery() {
        let slot = |capsule, beside: &[&'static str]| opt_in_slot(capsule, beside.iter().copied());
        let end = ["cpu", "memory", "battery", "volume", "clock"];
        assert_eq!(slot("network", &end), Some(2));
        assert_eq!(slot("network", &["clock", "cpu", "battery"]), Some(0));
        assert_eq!(slot("network", &["cpu", "memory"]), None);
        assert_eq!(slot("bluetooth", &end), Some(2));
        assert_eq!(slot("network", &["cpu", "bluetooth", "battery"]), Some(1));
        assert_eq!(slot("teams", &["network", "bluetooth", "battery"]), Some(2));
        assert_eq!(slot("bluetooth", &["cpu", "teams", "battery"]), Some(1));
        assert_eq!(slot("ai", &end), None, "AI usage starts on the left");
        assert_eq!(slot("cpu", &end), None, "only opt-in widgets");
    }

    #[test]
    fn every_known_capsule_lands_once_in_a_zone_at_every_position() {
        for style in shipped() {
            for position in style.positions {
                let bar = style.bar(*position, &all());
                assert_eq!(bar.edge, *position, "{}", style.id);
                let mut placed: Vec<_> = bar
                    .start
                    .iter()
                    .chain(&bar.centre)
                    .chain(&bar.end)
                    .cloned()
                    .collect();
                placed.sort();
                let mut every = all();
                every.sort();
                assert_eq!(placed, every, "{} at {position:?}", style.id);
            }
        }
    }

    #[test]
    fn a_saved_zone_holds_at_the_camera_too_and_the_workspaces_stay_round_it() {
        let monolith = default_style();
        assert_eq!(
            monolith.place("clock", Some(Zone::Centre), false),
            Zone::Centre
        );
        assert_eq!(
            monolith.place("clock", Some(Zone::Centre), true),
            Zone::Centre,
            "next to the camera"
        );
        assert_eq!(monolith.zones_for("clock", true), ZONES);
        for saved in [None, Some(Zone::Start), Some(Zone::End)] {
            assert_eq!(monolith.place("workspaces", saved, true), Zone::Centre);
        }
        assert_eq!(monolith.zones_for("workspaces", true), [Zone::Centre]);
        assert_eq!(monolith.zones_for("workspaces", false), ZONES);

        let overdrive = get("overdrive").unwrap();
        assert_eq!(overdrive.zones_for("workspaces", true), ZONES);
        assert_eq!(
            overdrive.place("workspaces", Some(Zone::Centre), true),
            Zone::Centre
        );

        let orchid = get("orchid").unwrap();
        assert_eq!(orchid.place("clock", None, false), Zone::Centre);
        assert_eq!(
            orchid.place("clock", None, true),
            Zone::End,
            "its own middle leads the end there"
        );
        assert_eq!(
            orchid.place("clock", Some(Zone::Centre), true),
            Zone::Centre,
            "until the display puts it in the middle"
        );
    }

    #[test]
    fn a_theme_with_fewer_zones_takes_each_capsule_in_the_nearest_one_it_has() {
        let spine = spine();
        for capsule in CAPSULES {
            assert_eq!(spine.place(capsule, None, false), Zone::Centre, "{capsule}");
            assert_eq!(
                spine.place(capsule, Some(Zone::Start), false),
                Zone::Centre,
                "{capsule}"
            );
            assert_eq!(spine.place(capsule, None, true), Zone::Centre, "{capsule}");
        }
        assert_eq!(spine.zones_for("clock", true), [Zone::Centre]);
        let bar = spine.bar(Edge::Left, &all());
        assert!(bar.start.is_empty() && bar.end.is_empty());
        assert_eq!(bar.centre, CAPSULES, "in the order given");

        let ends = Style {
            zones: &[Zone::Start, Zone::End],
            ..spine
        };
        assert_eq!(ends.home("workspaces"), Zone::Start);
        assert_eq!(
            ends.place("clock", Some(Zone::Centre), false),
            Zone::End,
            "between two as near, the one by its home"
        );
        assert_eq!(
            ends.place("frontApp", Some(Zone::Centre), false),
            Zone::Start
        );
    }

    #[test]
    fn positions_and_rules_parse_leniently() {
        assert_eq!(parse_position(" Top "), Some(Edge::Top));
        assert_eq!(parse_position("BOTTOM"), Some(Edge::Bottom));
        assert_eq!(parse_position("left"), Some(Edge::Left));
        assert_eq!(parse_position("Right"), Some(Edge::Right));
        assert_eq!(parse_position("Outer"), Some(Edge::Outer));
        assert_eq!(parse_position("sideways"), None);
        assert_eq!(Zone::parse(" START "), Some(Zone::Start));
        assert_eq!(Zone::parse("Center"), Some(Zone::Centre));
        assert_eq!(Zone::parse("centre"), Some(Zone::Centre));
        assert_eq!(Zone::parse("END"), Some(Zone::End));
        assert_eq!(Zone::parse("middle"), None);
        assert_eq!(position_name(Edge::Outer), "outer");
        assert_eq!(split_rule("rail:left"), ("rail", Some(Edge::Left)));
        assert_eq!(split_rule("rail"), ("rail", None));
        assert_eq!(split_rule("my:file"), ("my:file", None));
    }
}
