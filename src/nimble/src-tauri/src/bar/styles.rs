use serde::Serialize;

#[cfg(test)]
use super::bar_presets::Align;
use super::bar_presets::{Bar, Edge, Fallback, Finish, Length};
use super::preset::Preset;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    Nimble,
    Surface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Zone {
    Start,
    Centre,
    End,
}

/// Every zone, in bar order: left to right, or top to bottom on a side.
pub const ZONES: [Zone; 3] = [Zone::Start, Zone::Centre, Zone::End];

/// The ends of a bar, where every capsule may sit.
const ENDS: [Zone; 2] = [Zone::Start, Zone::End];

/// The zones a bar that draws its own shape has: no middle at the top of a
/// notched display, where the camera sits.
pub fn surface_zones(at_camera: bool) -> &'static [Zone] {
    if at_camera { &ENDS } else { &ZONES }
}

impl Zone {
    /// A saved zone's name; anything else is no choice at all.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "start" => Some(Self::Start),
            "centre" | "center" => Some(Self::Centre),
            "end" => Some(Self::End),
            _ => None,
        }
    }
}

pub const CAPSULES: [&str; 8] = [
    "frontApp",
    "workspaces",
    "cpu",
    "memory",
    "ai",
    "battery",
    "volume",
    "clock",
];

pub const NIMBLE: &str = "nimble";

pub fn draws(capsule: &str) -> bool {
    CAPSULES.contains(&capsule) && (capsule != "ai" || cfg!(not(target_os = "windows")))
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
    pub renderer: Renderer,
    pub positions: &'static [Edge],
    pub default_position: Edge,
    pub default_capsules: &'static [&'static str],
    look: fn(&Preset) -> Preset,
    template: fn(Edge) -> Bar,
    zone: fn(&str) -> Zone,
}

impl Style {
    pub fn look(&self, active: &Preset) -> Preset {
        (self.look)(active)
    }

    pub fn offers(&self, position: Edge) -> bool {
        self.positions.contains(&position)
    }

    pub fn position(&self, wanted: Option<Edge>) -> Edge {
        wanted
            .filter(|position| self.offers(*position))
            .unwrap_or(self.default_position)
    }

    pub fn zone(&self, capsule: &str) -> Zone {
        (self.zone)(capsule)
    }

    /// The zones this preset draws on a display, in bar order. A preset that
    /// draws its own shape has no middle at the top of a notched display,
    /// where the camera sits; Nimble's middle is the notch, or the sleeve
    /// that stands in for it, at every position.
    pub fn zones(&self, at_camera: bool) -> &'static [Zone] {
        surface_zones(self.renderer == Renderer::Surface && at_camera)
    }

    /// The zones `capsule` may sit in: every zone this preset draws, except
    /// that Nimble's notch holds only the Workspaces.
    pub fn zones_for(&self, capsule: &str, at_camera: bool) -> &'static [Zone] {
        if self.renderer == Renderer::Nimble && capsule != "workspaces" {
            &ENDS
        } else {
            self.zones(at_camera)
        }
    }

    /// Where `capsule` sits: the display's `saved` zone when this preset can
    /// hold it there, else the preset's own place for it.
    pub fn place(&self, capsule: &str, saved: Option<Zone>, at_camera: bool) -> Zone {
        saved
            .filter(|zone| self.zones_for(capsule, at_camera).contains(zone))
            .unwrap_or_else(|| self.zone(capsule))
    }

    pub fn shows_by_default(&self, capsule: &str) -> bool {
        self.default_capsules.contains(&capsule)
    }

    pub fn bar(&self, position: Edge, shown: &[String]) -> Bar {
        let placed: Vec<(String, Zone)> =
            shown.iter().map(|id| (id.clone(), self.zone(id))).collect();
        self.bar_placed(position, &placed)
    }

    /// The bar at `position` with each capsule in the zone given with it.
    pub fn bar_placed(&self, position: Edge, shown: &[(String, Zone)]) -> Bar {
        let mut bar = (self.template)(position);
        for (id, zone) in shown {
            bar.zone_mut(*zone).push(id.clone());
        }
        bar
    }
}

fn active_look(active: &Preset) -> Preset {
    active.clone()
}

fn strip_look(_: &Preset) -> Preset {
    Preset {
        tint: 100,
        ptint: 100,
        cap_r: 400,
        slot: 2200,
        slot_h: 2000,
        slot_r: 300,
        size: 1200,
        weight: 50000,
        dividers: false,
        effects: "quiet".into(),
        ..Preset::default()
    }
}

fn rail_look(_: &Preset) -> Preset {
    Preset {
        tint: 96,
        ptint: 100,
        size: 1200,
        dividers: false,
        effects: "slide".into(),
        ..Preset::default()
    }
}

fn card_look(_: &Preset) -> Preset {
    Preset {
        ink: "light".into(),
        tint: 60,
        ptint: 70,
        shadow: 90,
        cur: "ring".into(),
        cap_r: 1200,
        slot_r: 800,
        size: 1300,
        weight: 50000,
        dividers: false,
        effects: "rise".into(),
        ..Preset::default()
    }
}

fn islands_look(_: &Preset) -> Preset {
    Preset {
        tint: 20,
        ptint: 40,
        cur: "pill".into(),
        cur_fill: "accent".into(),
        cap_r: 1700,
        slot: 2400,
        slot_h: 2400,
        slot_r: 1200,
        size: 1300,
        weight: 55000,
        dividers: false,
        effects: "spread".into(),
        ..Preset::default()
    }
}

fn pill_look(_: &Preset) -> Preset {
    Preset {
        ink: "light".into(),
        tint: 76,
        ptint: 70,
        shadow: 80,
        cur: "dot".into(),
        cap_r: 1600,
        slot: 2100,
        slot_h: 2800,
        slot_r: 1000,
        size: 1300,
        weight: 60000,
        dividers: false,
        effects: "morph".into(),
        ..Preset::default()
    }
}

/// Monolith: an obsidian, smoked-glass bar grown from Nimble, its current
/// Workspace an inverted ink pill (`gemini-monolith`).
fn monolith_look(_: &Preset) -> Preset {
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
fn ember_look(_: &Preset) -> Preset {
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
        size: h(12),
        weight: h(500),
        panel_r: h(6),
        bounce: 0,
        dividers: false,
        effects: "quiet".into(),
        skin: "ember".into(),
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
        margin: 1,
        radius: 0,
        finish: Finish::Segments,
        ..Bar::default()
    }
}

fn nimble_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        ..Bar::default()
    }
}

fn strip_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: 28,
        ..Bar::default()
    }
}

fn rail_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Full,
        thickness: 44,
        fallback: if position == Edge::Right {
            Fallback::Right
        } else {
            Fallback::Left
        },
        ..Bar::default()
    }
}

fn card_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Floating,
        thickness: 36,
        margin: 8,
        radius: 12,
        ..Bar::default()
    }
}

fn islands_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Islands,
        thickness: 34,
        margin: 8,
        radius: 17,
        ..Bar::default()
    }
}

fn pill_template(position: Edge) -> Bar {
    Bar {
        edge: position,
        length: Length::Fit,
        thickness: 32,
        margin: 6,
        radius: 16,
        ..Bar::default()
    }
}

fn nimble_zone(capsule: &str) -> Zone {
    match capsule {
        "frontApp" | "ai" => Zone::Start,
        "workspaces" => Zone::Centre,
        _ => Zone::End,
    }
}

fn strip_zone(capsule: &str) -> Zone {
    match capsule {
        "workspaces" | "frontApp" => Zone::Start,
        _ => Zone::End,
    }
}

fn card_zone(capsule: &str) -> Zone {
    match capsule {
        "workspaces" | "frontApp" => Zone::Start,
        _ => Zone::End,
    }
}

fn islands_zone(capsule: &str) -> Zone {
    match capsule {
        "workspaces" | "frontApp" => Zone::Start,
        "clock" => Zone::Centre,
        _ => Zone::End,
    }
}

fn pill_zone(_: &str) -> Zone {
    Zone::Centre
}

fn rail_zone(capsule: &str) -> Zone {
    match capsule {
        "workspaces" => Zone::Start,
        "frontApp" => Zone::Centre,
        _ => Zone::End,
    }
}

static SHIPPED: [Style; 8] = [
    Style {
        id: NIMBLE,
        name: "Nimble",
        blurb: "Glass and a black notch",
        renderer: Renderer::Nimble,
        positions: &[Edge::Top, Edge::Left, Edge::Right, Edge::Outer],
        default_position: Edge::Top,
        default_capsules: &[
            "frontApp",
            "workspaces",
            "cpu",
            "memory",
            "battery",
            "volume",
            "clock",
        ],
        look: active_look,
        template: nimble_template,
        zone: nimble_zone,
    },
    Style {
        id: "strip",
        name: "Strip",
        blurb: "A solid panel",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom],
        default_position: Edge::Top,
        default_capsules: &["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
        look: strip_look,
        template: strip_template,
        zone: strip_zone,
    },
    Style {
        id: "rail",
        name: "Rail",
        blurb: "A column down one side",
        renderer: Renderer::Surface,
        positions: &[Edge::Left, Edge::Right, Edge::Outer],
        default_position: Edge::Outer,
        default_capsules: &["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
        look: rail_look,
        template: rail_template,
        zone: rail_zone,
    },
    Style {
        id: "card",
        name: "Card",
        blurb: "One floating glass card",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom],
        default_position: Edge::Top,
        default_capsules: &[
            "workspaces",
            "frontApp",
            "cpu",
            "memory",
            "battery",
            "volume",
            "clock",
        ],
        look: card_look,
        template: card_template,
        zone: card_zone,
    },
    Style {
        id: "islands",
        name: "Islands",
        blurb: "Three glass islands",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom],
        default_position: Edge::Top,
        default_capsules: &["workspaces", "frontApp", "clock", "cpu", "memory", "volume"],
        look: islands_look,
        template: islands_template,
        zone: islands_zone,
    },
    Style {
        id: "pill",
        name: "Pill",
        blurb: "One small pill",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom],
        default_position: Edge::Top,
        default_capsules: &["workspaces", "clock", "ai"],
        look: pill_look,
        template: pill_template,
        zone: pill_zone,
    },
    Style {
        id: "monolith",
        name: "Monolith",
        blurb: "Obsidian and smoked glass",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom, Edge::Left, Edge::Right],
        default_position: Edge::Top,
        default_capsules: &[
            "frontApp",
            "workspaces",
            "cpu",
            "memory",
            "battery",
            "volume",
            "clock",
        ],
        look: monolith_look,
        template: monolith_template,
        zone: nimble_zone,
    },
    Style {
        id: "ember",
        name: "Ember",
        blurb: "Warm slanted segments",
        renderer: Renderer::Surface,
        positions: &[Edge::Top, Edge::Bottom, Edge::Left, Edge::Right],
        default_position: Edge::Top,
        default_capsules: &[
            "frontApp",
            "workspaces",
            "cpu",
            "memory",
            "battery",
            "volume",
            "clock",
        ],
        look: ember_look,
        template: ember_template,
        zone: nimble_zone,
    },
];

pub fn shipped() -> &'static [Style] {
    &SHIPPED
}

pub fn get(id: &str) -> Option<&'static Style> {
    SHIPPED.iter().find(|style| style.id == id)
}

pub fn nimble() -> &'static Style {
    &SHIPPED[0]
}

const OLD_IDS: [(&str, &str, Edge); 12] = [
    ("notch", NIMBLE, Edge::Top),
    ("strip", "strip", Edge::Top),
    ("left-rail", "rail", Edge::Left),
    ("right-rail", "rail", Edge::Right),
    ("outer-rail", "rail", Edge::Outer),
    ("floating-rail", "rail", Edge::Outer),
    ("floating-bar", "card", Edge::Top),
    ("bottom-bar", "card", Edge::Bottom),
    ("islands", "islands", Edge::Top),
    ("centre-pill", "pill", Edge::Top),
    ("frame", "strip", Edge::Top),
    ("top-and-bottom", "strip", Edge::Top),
];

pub fn alias(old: &str) -> Option<(&'static Style, Edge)> {
    OLD_IDS
        .iter()
        .find(|(id, _, _)| *id == old)
        .and_then(|(_, style, position)| get(style).map(|style| (style, *position)))
}

pub fn is_reserved(id: &str) -> bool {
    get(id).is_some() || OLD_IDS.iter().any(|(old, _, _)| *old == id)
}

pub fn parse_position(name: &str) -> Option<Edge> {
    match name.trim().to_ascii_lowercase().as_str() {
        "top" => Some(Edge::Top),
        "bottom" => Some(Edge::Bottom),
        "left" => Some(Edge::Left),
        "right" => Some(Edge::Right),
        "outer" => Some(Edge::Outer),
        _ => None,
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
    match rule.rsplit_once(':') {
        Some((id, position)) if parse_position(position).is_some() => {
            (id, parse_position(position))
        }
        _ => (rule, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<String> {
        CAPSULES.iter().map(|id| (*id).to_string()).collect()
    }

    #[test]
    fn shipped_presets_have_unique_ids_and_offer_their_default_position() {
        let ids: Vec<_> = shipped().iter().map(|style| style.id).collect();
        assert_eq!(
            ids,
            [
                "nimble", "strip", "rail", "card", "islands", "pill", "monolith", "ember"
            ]
        );
        for style in shipped() {
            assert!(style.offers(style.default_position), "{}", style.id);
            assert!(!style.blurb.is_empty());
            for capsule in style.default_capsules {
                assert!(CAPSULES.contains(capsule), "{} {capsule}", style.id);
            }
        }
        assert_eq!(nimble().renderer, Renderer::Nimble);
        assert_eq!(get("strip").unwrap().positions, [Edge::Top, Edge::Bottom]);
        assert_eq!(
            get("rail").unwrap().positions,
            [Edge::Left, Edge::Right, Edge::Outer]
        );
        assert!(
            !nimble().offers(Edge::Bottom),
            "Nimble at the bottom is not offered"
        );
        for id in ["card", "islands"] {
            let style = get(id).unwrap();
            assert_eq!(style.renderer, Renderer::Surface, "{id}");
            assert_eq!(style.positions, [Edge::Top, Edge::Bottom], "{id}");
            assert_eq!(style.default_position, Edge::Top, "{id}");
        }
    }

    #[test]
    fn card_and_islands_draw_their_own_glass_look_and_shape() {
        let active = Preset {
            theme: "black".into(),
            cur: "dot".into(),
            ..Preset::default()
        };
        let card = get("card").unwrap();
        let look = card.look(&active);
        assert_eq!(look.theme, "glass", "never the saved global look");
        assert_eq!(
            (look.cur.as_str(), look.tint, look.weight),
            ("ring", 60, 50000),
            "dark glass that reads over any wallpaper"
        );
        assert_eq!(look.size, 1300);
        let bar = card.bar(Edge::Bottom, &all());
        assert_eq!(
            (bar.edge, bar.length, bar.thickness, bar.margin, bar.radius),
            (Edge::Bottom, Length::Floating, 36, 8, 12)
        );
        assert!(bar.centre.is_empty());
        assert_eq!(bar.start, ["frontApp", "workspaces"]);
        let islands = get("islands").unwrap();
        let look = islands.look(&active);
        assert_eq!(look.theme, "glass");
        assert_eq!((look.cur.as_str(), look.weight), ("pill", 55000));
        assert_eq!(look.tint, 20, "light glass");
        assert_eq!(
            (look.cur_fill.as_str(), look.slot, look.slot_h, look.slot_r),
            ("accent", 2400, 2400, 1200),
            "a round accent marker, 24 by 24"
        );
        let bar = islands.bar(Edge::Top, &all());
        assert_eq!(
            (bar.length, bar.thickness, bar.radius),
            (Length::Islands, 34, 17)
        );
        assert_eq!(bar.start, ["frontApp", "workspaces"]);
        assert_eq!(bar.centre, ["clock"]);
        assert_eq!(bar.end, ["cpu", "memory", "ai", "battery", "volume"]);
        assert!(!islands.shows_by_default("ai"), "AI usage stays opt-in");
        assert!(!islands.shows_by_default("battery"));
    }

    #[test]
    fn pill_is_one_small_dark_glass_pill_fitted_to_its_content() {
        let pill = get("pill").unwrap();
        assert_eq!(
            (pill.name, pill.blurb, pill.renderer),
            ("Pill", "One small pill", Renderer::Surface)
        );
        assert_eq!(pill.positions, [Edge::Top, Edge::Bottom]);
        assert_eq!(pill.default_position, Edge::Top);
        assert_eq!(pill.default_capsules, ["workspaces", "clock", "ai"]);
        let look = pill.look(&Preset::default());
        assert_eq!(
            (look.theme.as_str(), look.ink.as_str(), look.cur.as_str()),
            ("glass", "light", "dot"),
            "dark glass, light text, a dot under the current number"
        );
        assert!(look.tint >= 70, "dark glass that reads over any wallpaper");
        assert_eq!((look.size, look.weight), (1300, 60000), "Geist 13/600");
        assert_eq!(look.effects, "morph");
        assert!(!look.dividers);
        let bar = pill.bar(Edge::Bottom, &all());
        assert_eq!(
            (bar.edge, bar.length, bar.align, bar.thickness, bar.radius),
            (Edge::Bottom, Length::Fit, Align::Centre, 32, 16),
            "centred, 32 pt, full pill corners"
        );
        assert!(
            bar.start.is_empty() && bar.end.is_empty(),
            "everything is in the pill"
        );
        assert_eq!(bar.centre.len(), CAPSULES.len());
    }

    #[test]
    fn only_nimble_draws_dividers_and_only_islands_and_ember_fill_their_marker_with_the_accent() {
        let active = Preset::default();
        for style in shipped() {
            let look = style.look(&active);
            assert_eq!(look.dividers, style.id == NIMBLE, "{}", style.id);
            let fill = if ["islands", "ember"].contains(&style.id) {
                "accent"
            } else {
                "ink"
            };
            assert_eq!(look.cur_fill, fill, "{}", style.id);
        }
        let strip = get("strip").unwrap().look(&active);
        assert_eq!(
            (strip.slot, strip.slot_h),
            (2200, 2000),
            "Strip's box keeps the design's size at any thickness"
        );
    }

    #[test]
    fn each_preset_moves_its_own_way_and_nimble_keeps_the_saved_motion() {
        let active = Preset::default();
        let profiles: Vec<_> = shipped()
            .iter()
            .map(|style| (style.id, style.look(&active).effects))
            .collect();
        for (id, effects) in &profiles {
            assert!(
                super::super::preset::EFFECTS.contains(&effects.as_str()),
                "{id}"
            );
        }
        let mut distinct: Vec<_> = profiles
            .iter()
            .filter(|(id, _)| !["monolith", "ember"].contains(id))
            .map(|(_, effects)| effects.clone())
            .collect();
        distinct.sort();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            6,
            "no two of the six presets share a motion"
        );
        assert_eq!(nimble().look(&active).effects, "nimble");
        assert_eq!(get("strip").unwrap().look(&active).effects, "quiet");
        assert_eq!(get("rail").unwrap().look(&active).effects, "slide");
        assert_eq!(get("card").unwrap().look(&active).effects, "rise");
        assert_eq!(get("islands").unwrap().look(&active).effects, "spread");
    }

    #[test]
    fn monolith_and_ember_sit_on_every_edge_with_their_own_theme_and_sizes() {
        let active = Preset {
            theme: "black".into(),
            ..Preset::default()
        };
        for (id, top, sides) in [
            ("monolith", (30, 4, 9), (48, 8, 10)),
            ("ember", (28, 1, 0), (44, 1, 0)),
        ] {
            let style = get(id).unwrap();
            assert_eq!(style.renderer, Renderer::Surface, "{id}");
            assert_eq!(
                style.positions,
                [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right],
                "{id}"
            );
            assert_eq!(style.look(&active).skin, id, "{id} draws its own theme");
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
        let monolith = get("monolith").unwrap();
        assert_eq!(monolith.bar(Edge::Top, &all()).centre, ["workspaces"]);
        let strip = ember.bar(Edge::Top, &all());
        assert_eq!(strip.start, ["frontApp", "ai"], "front app and AI lead");
        assert_eq!(
            strip.centre,
            ["workspaces"],
            "the Workspaces sit in the middle"
        );
        assert_eq!(monolith.look(&active).effects, "nimble");
        assert_eq!(
            ember.look(&active).bounce,
            0,
            "the amber block snaps without overshoot"
        );
        for style in shipped()
            .iter()
            .filter(|style| !["monolith", "ember"].contains(&style.id))
        {
            assert_eq!(
                style.look(&active).skin,
                "",
                "{} keeps today's look",
                style.id
            );
        }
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
    fn nimble_groups_capsules_as_main_did() {
        let bar = nimble().bar(Edge::Top, &all());
        assert_eq!(bar.start, ["frontApp", "ai"]);
        assert_eq!(bar.centre, ["workspaces"]);
        assert_eq!(bar.end, ["cpu", "memory", "battery", "volume", "clock"]);
        assert!(!nimble().shows_by_default("ai"), "AI usage is opt-in");
        let active = Preset {
            theme: "black".into(),
            ..Preset::default()
        };
        assert_eq!(
            nimble().look(&active),
            active,
            "Nimble keeps the saved look"
        );
        assert_eq!(get("strip").unwrap().look(&active).tint, 100);
        assert_eq!(get("rail").unwrap().look(&active).tint, 96);
    }

    #[test]
    fn every_old_preset_id_is_an_alias_of_a_shipped_preset_or_none() {
        for (old, _, _) in OLD_IDS {
            assert!(is_reserved(old));
            if let Some((style, position)) = alias(old) {
                assert!(style.offers(position), "{old}");
            }
        }
        assert_eq!(
            alias("notch").map(|(s, p)| (s.id, p)),
            Some(("nimble", Edge::Top))
        );
        assert_eq!(
            alias("outer-rail").map(|(s, p)| (s.id, p)),
            Some(("rail", Edge::Outer))
        );
        assert_eq!(alias("frame").map(|(s, _)| s.id), Some("strip"));
        assert_eq!(
            alias("floating-bar").map(|(s, p)| (s.id, p)),
            Some(("card", Edge::Top))
        );
        assert_eq!(
            alias("bottom-bar").map(|(s, p)| (s.id, p)),
            Some(("card", Edge::Bottom))
        );
        assert_eq!(
            alias("islands").map(|(s, p)| (s.id, p)),
            Some(("islands", Edge::Top))
        );
        assert_eq!(
            alias("centre-pill").map(|(s, p)| (s.id, p)),
            Some(("pill", Edge::Top))
        );
        assert!(is_reserved("islands") && is_reserved("card"));
        assert!(alias("studio").is_none());
        assert!(!is_reserved("studio"));
    }

    #[test]
    fn positions_and_rules_parse_leniently() {
        assert_eq!(parse_position("Right"), Some(Edge::Right));
        assert_eq!(parse_position("sideways"), None);
        assert_eq!(position_name(Edge::Outer), "outer");
        assert_eq!(split_rule("rail:left"), ("rail", Some(Edge::Left)));
        assert_eq!(split_rule("rail"), ("rail", None));
        assert_eq!(split_rule("my:file"), ("my:file", None));
    }
}
