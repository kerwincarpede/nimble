use std::collections::BTreeSet;
use std::sync::Mutex;

use x11rb::{
    CURRENT_TIME,
    cookie::Cookie,
    protocol::{
        randr::{self, ConnectionExt as _},
        xproto::{Atom, AtomEnum, ConnectionExt as _, GetPropertyReply, MapState},
    },
    rust_connection::RustConnection,
};

use crate::tiling::Rect;

x11rb::atom_manager! {
    pub(crate) Atoms: AtomCookies {
        _NET_CLIENT_LIST,
        _NET_CURRENT_DESKTOP,
        _NET_WORKAREA,
        _NET_WM_PID,
        _NET_WM_STRUT,
        _NET_WM_STRUT_PARTIAL,
    }
}

const LEFT: usize = 0;
const RIGHT: usize = 1;
const TOP: usize = 2;
const BOTTOM: usize = 3;

pub(crate) type Strut = [u32; 12];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Output {
    pub id: String,
    pub output: randr::Output,
    pub bounds: Rect,
    pub primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Panel {
    strut: Strut,
    own: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Displays {
    pub outputs: Vec<Output>,
    pub width: i32,
    pub height: i32,
    panels: Vec<Panel>,
    unlisted: [i32; 4],
}

impl Displays {
    pub(crate) fn work_area(&self, display: Rect) -> Rect {
        self.clear(display, |_| true)
    }

    pub(crate) fn beside_other_panels(&self, display: Rect) -> Rect {
        self.clear(display, |panel| !panel.own)
    }

    fn clear(&self, display: Rect, counts: impl Fn(&Panel) -> bool) -> Rect {
        let unlisted = across(self.unlisted);
        let struts = self
            .panels
            .iter()
            .filter(|panel| counts(panel))
            .map(|panel| &panel.strut)
            .chain(std::iter::once(&unlisted));
        clear_of(display, (self.width, self.height), struts)
    }
}

fn across(edges: [i32; 4]) -> Strut {
    let mut strut = [0; 12];
    for (edge, thickness) in edges.into_iter().enumerate() {
        strut[edge] = thickness.max(0) as u32;
        strut[5 + 2 * edge] = i32::MAX as u32;
    }
    strut
}

fn clear_of<'a>(
    display: Rect,
    (width, height): (i32, i32),
    struts: impl Iterator<Item = &'a Strut>,
) -> Rect {
    let (end_x, end_y) = (display.x + display.width, display.y + display.height);
    let (mut left, mut top, mut right, mut bottom) = (display.x, display.y, end_x, end_y);
    let px = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
    for strut in struts {
        let meets = |edge: usize, low: i32, high: i32| {
            px(strut[4 + 2 * edge]) < high && px(strut[5 + 2 * edge]) >= low
        };
        let within = |at: i32, low: i32, high: i32| at > low && at < high;
        let at = px(strut[LEFT]);
        if within(at, display.x, end_x) && meets(LEFT, display.y, end_y) {
            left = left.max(at);
        }
        let at = width - px(strut[RIGHT]);
        if within(at, display.x, end_x) && meets(RIGHT, display.y, end_y) {
            right = right.min(at);
        }
        let at = px(strut[TOP]);
        if within(at, display.y, end_y) && meets(TOP, display.x, end_x) {
            top = top.max(at);
        }
        let at = height - px(strut[BOTTOM]);
        if within(at, display.y, end_y) && meets(BOTTOM, display.x, end_x) {
            bottom = bottom.min(at);
        }
    }
    Rect {
        x: left,
        y: top,
        width: (right - left).max(0),
        height: (bottom - top).max(0),
    }
}

#[derive(Debug, Default)]
struct Unlisted {
    edges: [i32; 4],
    own: BTreeSet<(usize, i32)>,
}

static UNLISTED: Mutex<Unlisted> = Mutex::new(Unlisted {
    edges: [0; 4],
    own: BTreeSet::new(),
});

pub(crate) fn remember_own_strut(strut: &Strut) {
    UNLISTED
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .remember_own(strut);
}

impl Unlisted {
    fn remember_own(&mut self, strut: &Strut) {
        for (edge, thickness) in strut[..4].iter().enumerate() {
            if *thickness > 0 {
                self.own
                    .insert((edge, i32::try_from(*thickness).unwrap_or(i32::MAX)));
            }
        }
    }

    fn update(&mut self, work_area: Option<Rect>, size: (i32, i32), panels: &[Panel]) -> [i32; 4] {
        let Some(area) = work_area else {
            return self.edges;
        };
        let taken = [
            area.x,
            size.0 - area.x - area.width,
            area.y,
            size.1 - area.y - area.height,
        ];
        for (edge, taken) in taken.into_iter().enumerate() {
            let thickest_listed = panels
                .iter()
                .filter(|panel| !panel.own)
                .map(|panel| i32::try_from(panel.strut[edge]).unwrap_or(i32::MAX))
                .max()
                .unwrap_or(0);
            if taken <= thickest_listed {
                self.edges[edge] = 0;
            } else if !self.own.contains(&(edge, taken)) {
                self.edges[edge] = taken;
            }
        }
        self.edges
    }
}

type Pending<'c> = Option<Cookie<'c, RustConnection, GetPropertyReply>>;

fn numbers(cookie: Pending<'_>) -> Vec<u32> {
    cookie
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default()
}

fn strut_of(partial: &[u32], whole: &[u32]) -> Option<Strut> {
    let strut = <Strut>::try_from(partial).ok().or_else(|| {
        <[u32; 4]>::try_from(whole)
            .ok()
            .map(|edges| across(edges.map(|edge| i32::try_from(edge).unwrap_or(i32::MAX))))
    })?;
    strut[..4].iter().any(|edge| *edge > 0).then_some(strut)
}

fn current_area(areas: &[u32], desktop: usize) -> Option<Rect> {
    let (areas, _) = areas.as_chunks::<4>();
    let [x, y, width, height] = areas
        .get(desktop)
        .or_else(|| areas.first())?
        .map(|value| i32::try_from(value).unwrap_or(0));
    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("Could not read the X11 displays. {error}")
}

pub(crate) fn read(conn: &RustConnection, root: u32, atoms: &Atoms) -> Result<Displays, String> {
    let property = |window: u32, name: Atom, kind: AtomEnum| {
        conn.get_property(false, window, name, kind, 0, 65_536).ok()
    };
    let size = conn.get_geometry(root).map_err(failed)?;
    let resources = conn
        .randr_get_screen_resources_current(root)
        .map_err(failed)?;
    let primary = conn.randr_get_output_primary(root).map_err(failed)?;
    let areas = property(root, atoms._NET_WORKAREA, AtomEnum::CARDINAL);
    let desktop = property(root, atoms._NET_CURRENT_DESKTOP, AtomEnum::CARDINAL);
    let clients = property(root, atoms._NET_CLIENT_LIST, AtomEnum::WINDOW);
    let children = conn.query_tree(root).map_err(failed)?;

    let size = size.reply().map_err(failed)?;
    let size = (i32::from(size.width), i32::from(size.height));
    let resources = resources.reply().map_err(failed)?;
    let primary = primary.reply().map_err(failed)?.output;
    let desktop = numbers(desktop).first().copied().unwrap_or(0) as usize;
    let work_area = current_area(&numbers(areas), desktop);
    let clients: BTreeSet<u32> = numbers(clients).into_iter().collect();
    let children = children.reply().map_err(failed)?.children;

    let infos: Vec<_> = resources
        .outputs
        .iter()
        .map(|&output| {
            (
                output,
                conn.randr_get_output_info(output, CURRENT_TIME).ok(),
            )
        })
        .collect();
    let others = children
        .into_iter()
        .filter(|child| !clients.contains(child));
    let struts: Vec<_> = clients
        .iter()
        .map(|&window| (window, true))
        .chain(others.map(|window| (window, false)))
        .map(|(window, managed)| {
            (
                window,
                managed,
                property(window, atoms._NET_WM_STRUT_PARTIAL, AtomEnum::CARDINAL),
                property(window, atoms._NET_WM_STRUT, AtomEnum::CARDINAL),
            )
        })
        .collect();

    let crtcs: Vec<_> = infos
        .into_iter()
        .filter_map(|(output, info)| Some((output, info?.reply().ok()?)))
        .filter(|(_, info)| info.crtc != 0)
        .map(|(output, info)| {
            let name = String::from_utf8_lossy(&info.name).into_owned();
            let crtc = conn.randr_get_crtc_info(info.crtc, CURRENT_TIME).ok();
            (output, name, crtc)
        })
        .collect();
    let owners: Vec<_> = struts
        .into_iter()
        .filter_map(|(window, managed, partial, whole)| {
            let strut = strut_of(&numbers(partial), &numbers(whole));
            strut.map(|strut| (window, managed, strut))
        })
        .map(|(window, managed, strut)| {
            (
                strut,
                managed,
                property(window, atoms._NET_WM_PID, AtomEnum::CARDINAL),
                conn.get_window_attributes(window).ok(),
            )
        })
        .collect();

    let mut outputs: Vec<Output> = crtcs
        .into_iter()
        .filter_map(|(output, id, crtc)| {
            let crtc = crtc?.reply().ok()?;
            (crtc.width > 0 && crtc.height > 0).then(|| Output {
                id,
                output,
                bounds: Rect {
                    x: i32::from(crtc.x),
                    y: i32::from(crtc.y),
                    width: i32::from(crtc.width),
                    height: i32::from(crtc.height),
                },
                primary: output == primary,
            })
        })
        .collect();
    #[cfg(feature = "desktop-tests")]
    let size = match test_displays() {
        // Test displays can reach past the test X screen, as two 1280 px
        // displays side by side on a 1280 px screen do; the desktop, which
        // struts measure from, covers them all.
        Some(displays) => {
            outputs = displays;
            covering(size, &outputs)
        }
        None => size,
    };
    if !outputs.iter().any(|output| output.primary)
        && let Some(first) = outputs.first_mut()
    {
        first.primary = true;
    }
    let outputs = distinct(outputs);
    let panels: Vec<Panel> = owners
        .into_iter()
        .filter_map(|(strut, managed, pid, attributes)| {
            let own = numbers(pid).first() == Some(&std::process::id());
            let shown = managed
                || attributes?
                    .reply()
                    .is_ok_and(|window| window.map_state == MapState::VIEWABLE);
            shown.then_some(Panel { strut, own })
        })
        .collect();
    let unlisted = UNLISTED
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .update(work_area, size, &panels);
    Ok(Displays {
        outputs,
        width: size.0,
        height: size.1,
        panels,
        unlisted,
    })
}

fn distinct(outputs: Vec<Output>) -> Vec<Output> {
    let mut kept: Vec<Output> = Vec::new();
    for output in outputs {
        match kept.iter_mut().find(|other| other.bounds == output.bounds) {
            Some(same) if output.primary => *same = output,
            Some(_) => {}
            None => kept.push(output),
        }
    }
    kept
}

/// `size` grown to cover every output.
#[cfg_attr(not(feature = "desktop-tests"), allow(dead_code))]
fn covering(size: (i32, i32), outputs: &[Output]) -> (i32, i32) {
    outputs.iter().fold(size, |(width, height), output| {
        (
            width.max(output.bounds.right()),
            height.max(output.bounds.bottom()),
        )
    })
}

#[cfg(feature = "desktop-tests")]
fn test_displays() -> Option<Vec<Output>> {
    let wanted = std::env::var("NIMBLE_TEST_X11_DISPLAYS").ok()?;
    wanted
        .split_whitespace()
        .map(|display| {
            let (id, place) = display.split_once('=')?;
            let mut numbers = place.split(['x', '+']).map(|part| part.parse::<i32>().ok());
            let mut next = || numbers.next().flatten();
            let (width, height, x, y) = (next()?, next()?, next()?, next()?);
            Some(Output {
                id: id.to_owned(),
                output: 0,
                bounds: Rect {
                    x,
                    y,
                    width,
                    height,
                },
                primary: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTERNAL: Rect = Rect {
        x: 0,
        y: 0,
        width: 2560,
        height: 1440,
    };
    const LAPTOP: Rect = Rect {
        x: 2560,
        y: 360,
        width: 1920,
        height: 1080,
    };
    const DESKTOP: (i32, i32) = (4480, 1440);

    #[test]
    fn mirrored_displays_count_as_one() {
        let output = |id: &str, bounds: Rect, primary: bool| Output {
            id: id.into(),
            output: 0,
            bounds,
            primary,
        };
        let shown = distinct(vec![
            output("DP-2", EXTERNAL, false),
            output("HDMI-1", LAPTOP, false),
            output("eDP-1", LAPTOP, true),
            output("DP-3", EXTERNAL, false),
        ]);
        let ids: Vec<_> = shown.iter().map(|output| output.id.as_str()).collect();
        assert_eq!(ids, ["DP-2", "eDP-1"]);
    }

    #[test]
    fn the_desktop_covers_displays_past_the_screen() {
        let output = |id: &str, x: i32| Output {
            id: id.into(),
            output: 0,
            bounds: Rect {
                x,
                y: 0,
                width: 1280,
                height: 800,
            },
            primary: false,
        };
        assert_eq!(
            covering((1280, 800), &[output("WEST", 0), output("EAST", 1280)]),
            (2560, 800)
        );
        assert_eq!(covering(DESKTOP, &[output("WEST", 0)]), DESKTOP);
    }

    fn top(thickness: u32, start: u32, end: u32) -> Strut {
        let mut strut = [0; 12];
        strut[TOP] = thickness;
        strut[8] = start;
        strut[9] = end;
        strut
    }

    fn panel(strut: Strut, own: bool) -> Panel {
        Panel { strut, own }
    }

    fn displays(panels: Vec<Panel>) -> Displays {
        Displays {
            outputs: Vec::new(),
            width: DESKTOP.0,
            height: DESKTOP.1,
            panels,
            unlisted: [0; 4],
        }
    }

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Option<Rect> {
        Some(Rect {
            x: left,
            y: top,
            width: DESKTOP.0 - left - right,
            height: DESKTOP.1 - top - bottom,
        })
    }

    #[test]
    fn a_panel_on_a_lower_display_takes_no_space_from_the_one_beside_it() {
        let both = displays(vec![
            panel(top(44, 0, 2559), true),
            panel(top(404, 2560, 4479), true),
        ]);
        assert_eq!(both.work_area(EXTERNAL).y, 44);
        assert_eq!(both.work_area(LAPTOP).y, 404);
        assert_eq!(both.beside_other_panels(LAPTOP), LAPTOP);
    }

    #[test]
    fn a_panel_at_the_side_of_a_narrower_display_stays_on_it() {
        let mut rail = [0; 12];
        rail[RIGHT] = 4480 - 2512;
        rail[7] = 1439;
        let rails = displays(vec![panel(rail, true)]);
        assert_eq!(rails.work_area(EXTERNAL).width, 2512);
        assert_eq!(rails.work_area(LAPTOP), LAPTOP);
    }

    #[test]
    fn a_panel_on_a_display_below_leaves_the_one_above_alone() {
        let below = Rect {
            y: 1440,
            ..EXTERNAL
        };
        let stacked = [top(1484, 0, 2559)];
        let size = (2560, 2880);
        assert_eq!(clear_of(EXTERNAL, size, stacked.iter()), EXTERNAL);
        assert_eq!(clear_of(below, size, stacked.iter()).y, 1484);
    }

    #[test]
    fn older_panels_without_a_span_take_the_whole_edge() {
        let strut = strut_of(&[], &[0, 0, 28, 0]).expect("a strut");
        let shown = displays(vec![panel(strut, false)]);
        assert_eq!(shown.work_area(EXTERNAL).y, 28);
        assert_eq!(shown.work_area(LAPTOP), LAPTOP);
        assert_eq!(strut_of(&[0; 12], &[]), None);
    }

    #[test]
    fn a_panel_drawn_without_a_window_of_its_own_is_found_from_the_work_area() {
        let mut unlisted = Unlisted::default();
        assert_eq!(
            unlisted.update(area(0, 0, 0, 40), DESKTOP, &[]),
            [0, 0, 0, 40]
        );
        assert_eq!(unlisted.update(area(0, 0, 0, 0), DESKTOP, &[]), [0; 4]);
        let listed = [panel(top(28, 0, 4479), false)];
        assert_eq!(unlisted.update(area(0, 28, 0, 0), DESKTOP, &listed), [0; 4]);
    }

    #[test]
    fn the_bars_own_space_is_never_taken_for_another_panel() {
        let mut unlisted = Unlisted::default();
        let strut = top(44, 0, 4479);
        unlisted.remember_own(&strut);
        let bar = [panel(strut, true)];
        assert_eq!(unlisted.update(area(0, 0, 0, 0), DESKTOP, &bar), [0; 4]);
        assert_eq!(unlisted.update(area(0, 44, 0, 0), DESKTOP, &bar), [0; 4]);
    }

    #[test]
    fn the_work_area_can_count_the_bar_before_the_window_manager_lists_its_window() {
        let mut unlisted = Unlisted::default();
        unlisted.remember_own(&top(44, 0, 4479));
        assert_eq!(unlisted.update(area(0, 44, 0, 0), DESKTOP, &[]), [0; 4]);
    }

    #[test]
    fn a_panel_found_before_the_bar_still_counts_once_the_bar_sits_below_it() {
        let mut unlisted = Unlisted::default();
        unlisted.update(area(0, 32, 0, 0), DESKTOP, &[]);
        let strut = top(76, 0, 4479);
        unlisted.remember_own(&strut);
        let bar = [panel(strut, true)];
        assert_eq!(
            unlisted.update(area(0, 32, 0, 0), DESKTOP, &bar),
            [0, 0, 32, 0]
        );
        assert_eq!(
            unlisted.update(area(0, 76, 0, 0), DESKTOP, &bar),
            [0, 0, 32, 0]
        );
    }

    #[test]
    fn the_work_area_of_the_current_virtual_desktop_is_read() {
        let areas = [0, 28, 100, 72, 0, 0, 100, 100];
        assert_eq!(current_area(&areas, 0).map(|area| area.y), Some(28));
        assert_eq!(current_area(&areas, 1).map(|area| area.y), Some(0));
        assert_eq!(current_area(&areas, 9).map(|area| area.y), Some(28));
        assert_eq!(current_area(&[], 0), None);
    }
}
