//! Drags, resizes and animates tiled windows with a synthetic pointer. The
//! cases only need `point`, `button` and `key` from a system.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    scrolling::{self, Strip},
    session::{Frame, Nimble, settled, title, wait_until},
    system::System,
};

const TOLERANCE: u32 = 3;
const TITLE_BAR: i32 = 12;
const GAP: i32 = 8;
pub const LONGER_THAN_A_CHECK: Duration = Duration::from_millis(1700);

pub fn lasts(what: &str, mut check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    let end = Instant::now() + LONGER_THAN_A_CHECK;
    while Instant::now() < end {
        if !check()? {
            return Err(format!("This did not last: {what}."));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn glide_by(
    from: (i32, i32),
    to: (i32, i32),
    move_to: impl Fn((i32, i32)) -> Result<(), String>,
) -> Result<(), String> {
    const STEPS: i32 = 14;
    for step in 1..=STEPS {
        move_to((
            from.0 + (to.0 - from.0) * step / STEPS,
            from.1 + (to.1 - from.1) * step / STEPS,
        ))?;
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

struct Desk {
    system: System,
    nimble: Nimble,
    _windows: crate::session::TestWindows,
    /// The tiles, left to right, and the window on each.
    left: Frame,
    right: Frame,
    on_left: String,
    on_right: String,
    outlined: bool,
}

impl Desk {
    fn open(tiling: &str, reduced_motion: bool) -> Result<Self, String> {
        Self::open_dragging(tiling, reduced_motion, false)
    }

    #[cfg(target_os = "windows")]
    fn open_outlined(tiling: &str) -> Result<Self, String> {
        Self::open_dragging(tiling, false, true)
    }

    fn open_dragging(tiling: &str, reduced_motion: bool, outlined: bool) -> Result<Self, String> {
        let system = System::open()?;
        wait_until("windows from earlier cases close", || {
            Ok(system.window_count() == 0)
        })?;
        #[cfg(target_os = "windows")]
        system.set_animations(!reduced_motion)?;
        #[cfg(target_os = "windows")]
        system.show_contents_while_dragging(!outlined)?;
        let nimble = Nimble::start_tiling(tiling, reduced_motion)?;
        let windows = nimble.open_windows(&system, 2)?;
        let tiles = settled("two windows share the display in Tiles", || {
            crate::cases::tiled(&system)
        })?;
        let [first, second] = tiles;
        let (left, right, on_left, on_right) = if first.x < second.x {
            (first, second, title(1), title(2))
        } else {
            (second, first, title(2), title(1))
        };
        Ok(Self {
            system,
            nimble,
            _windows: windows,
            left,
            right,
            on_left,
            on_right,
            outlined,
        })
    }

    fn area(&self) -> Frame {
        Frame {
            width: self.right.x + self.right.width - self.left.x,
            ..self.left
        }
    }

    fn frame(&self, name: &str) -> Result<Frame, String> {
        self.system
            .frame(name)?
            .ok_or_else(|| format!("{name} is gone."))
    }

    fn expect(&self, what: &str, frames: [(&str, Frame); 2]) -> Result<(), String> {
        let mut steady: Option<Instant> = None;
        wait_until(what, || {
            let now = [self.frame(frames[0].0)?, self.frame(frames[1].0)?];
            if !now
                .iter()
                .zip(&frames)
                .all(|(now, (_, wanted))| now.near(*wanted, TOLERANCE))
            {
                steady = None;
                return Err(format!("Frames are {now:?}, not {frames:?}."));
            }
            Ok(steady.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(400))
        })
    }

    fn expect_front(&self, what: &str, wanted: &str) -> Result<(), String> {
        wait_until(what, || {
            let front = self.system.focused()?;
            if front == wanted {
                Ok(true)
            } else {
                Err(format!("{front:?} is in front, not {wanted:?}."))
            }
        })
    }

    /// Presses the title bar of a window and moves it there, without letting
    /// go.
    fn pick_up(&self, name: &str, to: (i32, i32)) -> Result<(), String> {
        let frame = self.frame(name)?;
        self.pick_up_at(name, (frame.x + frame.width / 2, frame.y + TITLE_BAR), to)
    }

    fn pick_up_at(&self, name: &str, from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
        let frame = self.frame(name)?;
        self.system.point_at(from)?;
        self.system.button(true)?;
        self.glide(from, to)?;
        #[cfg(target_os = "windows")]
        if self.outlined {
            return wait_until(&format!("Windows moves the outline of {name}"), || {
                if self.frame(name)? != frame {
                    return Err(format!("{name} moved before it was let go."));
                }
                self.system.held(name)
            });
        }
        self.expect_carried(name, frame, from, to)
    }

    fn expect_carried(
        &self,
        name: &str,
        frame: Frame,
        from: (i32, i32),
        to: (i32, i32),
    ) -> Result<(), String> {
        wait_until(&format!("{name} follows the pointer"), || {
            let now = self.frame(name)?;
            Ok((now.x - frame.x).abs_diff(to.0 - from.0) <= 20
                && (now.y - frame.y).abs_diff(to.1 - from.1) <= 20)
        })
    }

    fn follow_the_zone_key(
        &mut self,
        name: &str,
        from: (i32, i32),
        to: (i32, i32),
    ) -> Result<(), String> {
        let frame = self.frame(name)?;
        self.system.point_at(from)?;
        self.system.button(true)?;
        glide_by(from, to, |at| self.system.drag_to(at))?;
        self.expect_carried(name, frame, from, to)?;
        self.system.key("Control", true)?;
        let shown = self.expect_preview("the zones show without a move", |preview| {
            preview.is_some_and(|preview| preview["zones"]["selected"].is_number())
        });
        self.system.key("Control", false)?;
        shown?;
        self.expect_preview("the zones go without a move", |preview| preview.is_none())
    }

    fn glide(&self, from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
        glide_by(from, to, |at| self.system.point_at(at))
    }

    fn preview(&mut self) -> Result<Option<Value>, String> {
        let states = self.nimble.request(&json!({ "probe": "dropzoneState" }))?;
        Ok(states
            .as_array()
            .and_then(|all| {
                all.iter()
                    .find(|state| !state["rect"].is_null() || !state["zones"].is_null())
            })
            .cloned())
    }

    fn expect_preview(
        &mut self,
        what: &str,
        matches: impl Fn(Option<&Value>) -> bool,
    ) -> Result<(), String> {
        wait_until(what, || {
            let preview = self.preview()?;
            if matches(preview.as_ref()) {
                Ok(true)
            } else {
                Err(format!("The preview is {preview:?}."))
            }
        })
    }

    /// Saves a picture once the preview's edges are painted in the accent
    /// colour at these points.
    fn photograph(
        &self,
        name: &str,
        edges: &[(i32, i32)],
    ) -> Result<crate::session::Image, String> {
        let mut painted = None;
        wait_until(
            &format!("the preview paints its edges at {edges:?}"),
            || {
                let image = self.system.capture()?;
                let pixels: Vec<_> = edges.iter().map(|&(x, y)| image.pixel(x, y)).collect();
                painted = Some(image);
                let accent = |pixel: &Option<[u8; 3]>| {
                    pixel.is_some_and(|[red, green, blue]| blue > 200 && red < 150 && green < 170)
                };
                if pixels.iter().all(accent) {
                    Ok(true)
                } else {
                    Err(format!("They are {pixels:?}."))
                }
            },
        )?;
        let image = painted.ok_or("No picture.")?;
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .ok_or("No repository root.")?
            .join(".playwright-mcp")
            .join("desktop-tests");
        let output = std::fs::File::create(folder.join(format!("{name}.png")))
            .map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(output, image.width, image.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&image.rgb))
            .map_err(|error| error.to_string())?;
        Ok(image)
    }
}

/// A case that fails mid-drag must not leave the button down for the next.
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = self.system.button(false);
        for key in ["Control", "Shift"] {
            let _ = self.system.key(key, false);
        }
    }
}

fn centre(frame: Frame) -> (i32, i32) {
    (frame.x + frame.width / 2, frame.y + frame.height / 2)
}

fn rect(value: &Value) -> Option<Frame> {
    let side = |name: &str| i32::try_from(value[name].as_i64()?).ok();
    Some(Frame {
        x: side("x")?,
        y: side("y")?,
        width: side("width")?,
        height: side("height")?,
    })
}

fn columns(area: Frame, count: i32) -> Vec<Frame> {
    let width = (area.width - GAP * (count - 1)) / count;
    (0..count)
        .map(|index| Frame {
            x: area.x + index * (width + GAP),
            width,
            ..area
        })
        .collect()
}

pub fn swap_and_insert() -> Result<(), String> {
    swap_then_insert(Desk::open("", false)?)
}

pub fn swap_and_insert_animated() -> Result<(), String> {
    swap_then_insert(Desk::open(ANIMATED, false)?)
}

fn swap_then_insert(mut desk: Desk) -> Result<(), String> {
    let (left, right) = (desk.left, desk.right);
    let (dragged, other) = (desk.on_left.clone(), desk.on_right.clone());
    desk.system.focus(&dragged)?;
    let before = desk.system.capture()?;
    desk.pick_up(&dragged, centre(right))?;
    desk.expect_preview("the other tile is marked for a swap", |preview| {
        preview.is_some_and(|preview| {
            preview["swap"] == true
                && rect(&preview["rect"]).is_some_and(|rect| rect.near(right, TOLERANCE))
        })
    })?;
    // The dragged window covers the tile from its middle down.
    let quarter = right.y + right.height / 4;
    let during = desk.photograph(
        "drag-swap-preview",
        &[
            (right.x + 1, quarter),
            // Windows 11 drops its Snap bar over the middle of this edge.
            (right.x + right.width * 7 / 8, right.y + 1),
        ],
    )?;
    // Without blending only the preview's edge is drawn, so the tile shows
    // through. With it the tile is tinted, and the dragged window is not.
    #[cfg(target_os = "linux")]
    let (from, to) = {
        let inside = (right.x + 60, quarter);
        (inside, inside)
    };
    #[cfg(target_os = "windows")]
    let (from, to) = {
        let now = desk.frame(&dragged)?;
        ((left.x + 60, left.y + 120), (now.x + 60, now.y + 120))
    };
    if before.pixel(from.0, from.1) != during.pixel(to.0, to.1) {
        return Err(format!("The preview covers a window at {to:?}."));
    }
    #[cfg(target_os = "linux")]
    if desk.nimble.page_processes()? != 2 {
        return Err("The previews do not share the leader menu's web process.".into());
    }
    let focused = desk.system.focused()?;
    if focused != dragged {
        return Err(format!("{focused:?} took focus during the drag."));
    }
    desk.system.button(false)?;
    desk.expect(
        "the windows swap tiles",
        [(&dragged, right), (&other, left)],
    )?;
    desk.expect_preview("the preview goes after the drop", |preview| {
        preview.is_none()
    })?;

    desk.pick_up(
        &dragged,
        (left.x + left.width / 2, left.y + left.height - 20),
    )?;
    desk.expect_preview("the lower half is marked for an insert", |preview| {
        preview.is_some_and(|preview| {
            preview["swap"] == false
                && rect(&preview["rect"]).is_some_and(|rect| rect.y > left.y + left.height / 3)
        })
    })?;
    desk.photograph(
        "drag-insert-preview",
        &[(left.x + 1, left.y + left.height * 3 / 4)],
    )?;
    desk.system.button(false)?;
    let area = desk.area();
    let height = (area.height - GAP) / 2;
    desk.expect(
        "the dragged window takes a row below the other",
        [
            (&other, Frame { height, ..area }),
            (
                &dragged,
                Frame {
                    y: area.y + height + GAP,
                    height,
                    ..area
                },
            ),
        ],
    )
}

#[cfg(target_os = "windows")]
pub fn swap_and_insert_outlined() -> Result<(), String> {
    swap_then_insert(Desk::open_outlined("")?)
}

#[cfg(target_os = "windows")]
pub fn zone_drop_outlined() -> Result<(), String> {
    zone_drop_with(Desk::open_outlined("")?, "Control")
}

#[cfg(target_os = "windows")]
pub fn cancelled_outlined() -> Result<(), String> {
    cancel(Desk::open_outlined(SHIFT)?, "Shift")
}

#[cfg(target_os = "windows")]
pub fn resized_outlined() -> Result<(), String> {
    resize_left(Desk::open_outlined("")?)
}

#[cfg(target_os = "windows")]
pub fn snapped_outlined() -> Result<(), String> {
    snap(&Desk::open_outlined("")?)
}

pub fn zone_drop() -> Result<(), String> {
    zone_drop_with(Desk::open("", false)?, "Control")
}

pub fn zone_drop_with_shift() -> Result<(), String> {
    zone_drop_with(Desk::open(SHIFT, false)?, "Shift")
}

fn zone_drop_with(mut desk: Desk, key: &str) -> Result<(), String> {
    let thirds = columns(desk.area(), 3);
    let (dragged, other) = (desk.on_left.clone(), desk.on_right.clone());
    desk.pick_up(&dragged, centre(thirds[2]))?;
    desk.system.key(key, true)?;
    desk.expect_preview("the zones show, with the last one chosen", |preview| {
        preview.is_some_and(|preview| {
            preview["zones"]["selected"] == 2
                && preview["zones"]["zones"]
                    .as_array()
                    .is_some_and(|zones| zones.len() == 3)
        })
    })?;
    desk.photograph(
        "drag-zone-preview",
        &[
            (thirds[2].x + 2, thirds[2].y + thirds[2].height / 4),
            (thirds[2].x + thirds[2].width * 3 / 4, thirds[2].y + 2),
            // Where the desktop blends windows, only the chosen zone is
            // outlined this strongly.
            #[cfg(target_os = "linux")]
            (thirds[0].x + thirds[0].width / 4, thirds[0].y + 2),
            #[cfg(target_os = "linux")]
            (thirds[0].x + 2, thirds[0].y + thirds[0].height / 4),
        ],
    )?;
    desk.system.button(false)?;
    desk.system.key(key, false)?;
    desk.expect(
        "the window takes the last zone and the other the first",
        [(&dragged, thirds[2]), (&other, thirds[0])],
    )
}

/// Letting go of the zone key first, and Escape, both put the window back.
pub fn cancelled() -> Result<(), String> {
    // Ctrl+Escape opens the Start menu on Windows.
    let (settings, key) = if cfg!(target_os = "windows") {
        (SHIFT, "Shift")
    } else {
        ("", "Control")
    };
    cancel(Desk::open(settings, false)?, key)
}

fn cancel(mut desk: Desk, key: &str) -> Result<(), String> {
    let (left, right) = (desk.left, desk.right);
    let (dragged, other) = (desk.on_left.clone(), desk.on_right.clone());
    let zones_show = |preview: Option<&Value>| {
        preview.is_some_and(|preview| preview["zones"]["selected"].is_number())
    };
    desk.pick_up(&dragged, centre(right))?;
    desk.system.key(key, true)?;
    desk.expect_preview("the zones show", zones_show)?;
    desk.system.key(key, false)?;
    desk.expect_preview("the zones go with the key", |preview| preview.is_none())?;
    desk.system.button(false)?;
    desk.expect(
        "letting go of the key first puts the window back",
        [(&dragged, left), (&other, right)],
    )?;

    desk.pick_up(&dragged, centre(right))?;
    desk.system.key(key, true)?;
    desk.expect_preview("the zones show again", zones_show)?;
    desk.system.tap("Escape")?;
    desk.expect_preview("the zones go with Escape", |preview| preview.is_none())?;
    desk.system.key(key, false)?;
    desk.system.button(false)?;
    desk.expect(
        "Escape puts the window back",
        [(&dragged, left), (&other, right)],
    )
}

pub fn zone_key_while_still() -> Result<(), String> {
    let mut desk = Desk::open("pointer = { desktopMoveDragModifier = \"alt\" }\n", false)?;
    #[cfg(target_os = "linux")]
    desk.system.wait_for_the_alt_move_key()?;
    let (left, right) = (desk.left, desk.right);
    let (dragged, other) = (desk.on_left.clone(), desk.on_right.clone());
    desk.system.key("Alt", true)?;
    let followed = desk.follow_the_zone_key(&dragged, centre(left), centre(right));
    desk.system.button(false)?;
    desk.system.key("Alt", false)?;
    followed?;
    desk.expect(
        "letting go of the zone key while still puts the window back",
        [(&dragged, left), (&other, right)],
    )
}

pub fn resized() -> Result<(), String> {
    resize_left(Desk::open("", false)?)
}

pub fn resized_animated() -> Result<(), String> {
    resize_left(Desk::open(ANIMATED, false)?)
}

/// A window manager may skip the pointer's last steps while the app repaints,
/// so the neighbour is checked against the size the window ended up with.
fn resize_left(mut desk: Desk) -> Result<(), String> {
    const BY: i32 = 120;
    let (left, right) = (desk.left, desk.right);
    // Windows puts the border you resize by just outside the visible edge,
    // where the window in front takes the press.
    desk.system.focus(&desk.on_left)?;
    let border = if cfg!(target_os = "windows") { 3 } else { -1 };
    let edge = (left.x + left.width + border, left.y + left.height / 2);
    desk.system.point_at(edge)?;
    desk.system.button(true)?;
    desk.glide(edge, (edge.0 - BY, edge.1))?;
    let on_left = desk.on_left.clone();
    #[cfg(target_os = "windows")]
    if desk.outlined {
        wait_until("Windows resizes the outline", || {
            if desk.frame(&on_left)? != left {
                return Err(format!("{on_left} changed size before it was let go."));
            }
            desk.system.held(&on_left)
        })?;
    }
    if !desk.outlined {
        wait_until("the window follows the edge", || {
            let now = desk.frame(&on_left)?;
            let taken = left.width - now.width;
            if (BY / 2..=BY + TOLERANCE as i32).contains(&taken) {
                Ok(true)
            } else {
                Err(format!("It is at {now:?}."))
            }
        })?;
    }
    if let Some(preview) = desk.preview()? {
        return Err(format!("A resize showed a drop preview: {preview}"));
    }
    desk.system.button(false)?;
    settled("the neighbour takes the space", || {
        let now = [desk.frame(&on_left)?, desk.frame(&desk.on_right)?];
        let taken = left.width - now[0].width;
        let wanted = [
            Frame {
                width: left.width - taken,
                ..left
            },
            Frame {
                x: right.x - taken,
                width: right.width + taken,
                ..right
            },
        ];
        if taken >= BY / 2 && (0..2).all(|index| now[index].near(wanted[index], TOLERANCE)) {
            Ok(Some(now))
        } else {
            Err(format!("Frames are {now:?}, not {wanted:?}."))
        }
    })
    .map(drop)
}

const SHIFT: &str = "desktopZoneDragModifier = \"shift\"\n";
const ANIMATED: &str = "cycleLayouts = [\"tiles\", \"accordion\", \"zones\"]\nanimation = { retile = true, duration = 400, easing = \"linear\" }\n";

/// The frames a window passes through between two layouts.
fn steps(desk: &Desk) -> Result<usize, String> {
    let name = desk.on_right.clone();
    let mut seen = vec![desk.frame(&name)?];
    desk.nimble.cli(&["cycle-layout"])?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(1200) {
        let now = desk.frame(&name)?;
        if !seen.contains(&now) {
            seen.push(now);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(seen.len() - 1)
}

pub fn animated() -> Result<(), String> {
    let desk = Desk::open(ANIMATED, false)?;
    let moved = steps(&desk)?;
    if moved < 6 {
        return Err(format!(
            "The window took {moved} steps, so it never glided."
        ));
    }
    desk.nimble.cli(&["cycle-layout"])?;
    desk.nimble.cli(&["cycle-layout"])?;
    desk.expect(
        "the windows land exactly on their tiles",
        [(&desk.on_left, desk.left), (&desk.on_right, desk.right)],
    )
}

pub fn reduced_motion() -> Result<(), String> {
    let desk = Desk::open(ANIMATED, true)?;
    let moved = steps(&desk)?;
    if moved > 2 {
        return Err(format!(
            "The window took {moved} steps although animations are off in the desktop's settings."
        ));
    }
    Ok(())
}

const SLOWEST: &str = "cycleLayouts = [\"tiles\", \"accordion\", \"zones\"]\nanimation = { retile = true, duration = 500, easing = \"linear\" }\n";

/// Starts the glide from Zones back to Tiles and returns while the windows
/// are still on their way. A machine too slow to be caught in the middle
/// checks the same end.
fn glide_back_to_tiles(desk: &Desk) -> Result<(), String> {
    let zones = columns(desk.area(), 3);
    desk.nimble.cli(&["cycle-layout"])?;
    desk.nimble.cli(&["cycle-layout"])?;
    desk.expect(
        "the windows take the first two zones",
        [(&desk.on_left, zones[0]), (&desk.on_right, zones[1])],
    )?;
    desk.nimble.cli(&["cycle-layout"])?;
    wait_until("the windows leave their zones", || {
        Ok(!desk.frame(&desk.on_right)?.near(zones[1], TOLERANCE))
    })
}

fn expect_hidden(desk: &Desk, windows: &[(&str, bool)]) -> Result<(), String> {
    wait_until(&format!("the windows are hidden as {windows:?}"), || {
        for (name, hidden) in windows {
            if desk.system.minimised(name)? != *hidden {
                return Ok(false);
            }
        }
        Ok(true)
    })
}

pub fn workspace_change_mid_glide() -> Result<(), String> {
    let desk = Desk::open(SLOWEST, false)?;
    let (left, right) = (desk.on_left.as_str(), desk.on_right.as_str());
    glide_back_to_tiles(&desk)?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_hidden(&desk, &[(left, true), (right, true)])?;
    desk.nimble.cli(&["workspace-switch", "1"])?;
    expect_hidden(&desk, &[(left, false), (right, false)])?;
    desk.expect(
        "both windows come back on their tiles",
        [(left, desk.left), (right, desk.right)],
    )?;

    desk.system.focus(right)?;
    glide_back_to_tiles(&desk)?;
    desk.nimble.cli(&["workspace-send", "2"])?;
    expect_hidden(&desk, &[(left, false), (right, true)])?;
    wait_until("the window that stays takes the whole display", || {
        Ok(desk.frame(left)?.near(desk.area(), TOLERANCE))
    })?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_hidden(&desk, &[(left, true), (right, false)])?;
    wait_until("the sent window takes the whole of its Workspace", || {
        Ok(desk.frame(right)?.near(desk.area(), TOLERANCE))
    })
}

#[cfg(target_os = "linux")]
pub fn keys_after_a_desktop_click() -> Result<(), String> {
    let desk = Desk::open("", false)?;
    let (left, right) = (desk.on_left.clone(), desk.on_right.clone());
    let click_desktop = |point: (i32, i32)| {
        desk.system.click(point)?;
        desk.expect_front("clicking the desktop leaves no window active", "")
    };
    let beside_the_tiles = (desk.left.x - GAP / 2, desk.left.y + desk.left.height / 2);

    desk.system.focus(&left)?;
    let focused = desk.system.id(&left)?;
    wait_until("Nimble sees the left tile take focus", || {
        let status = desk.nimble.cli(&["status"])?;
        let seen = &status["workspaces"][0]["lastFocusedWindow"];
        if *seen == focused {
            Ok(true)
        } else {
            Err(format!("Nimble last saw {seen} focused, not {focused}."))
        }
    })?;
    click_desktop(beside_the_tiles)?;
    desk.nimble.cli(&["focus", "right"])?;
    desk.expect_front("Focus moves on from the last focused tile", &right)?;
    click_desktop(beside_the_tiles)?;
    desk.nimble.cli(&["focus", "left"])?;
    desk.expect_front("Focus moves back from the last focused tile", &left)?;

    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_hidden(&desk, &[(&left, true), (&right, true)])?;
    click_desktop(centre(desk.area()))?;
    match desk.nimble.cli(&["focus", "right"]) {
        Err(error) if error.contains("No eligible focused window.") => {}
        answer => {
            return Err(format!(
                "A focus key on an empty Workspace gave {answer:?}."
            ));
        }
    }
    expect_hidden(&desk, &[(&left, true), (&right, true)])
}

#[cfg(target_os = "windows")]
pub fn keys_without_a_managed_window() -> Result<(), String> {
    const MAIN_WINDOW: &str = "Nimble";
    let mut desk = Desk::open("", false)?;
    let (left, right) = (desk.on_left.clone(), desk.on_right.clone());
    let expect_desktop = |desk: &Desk, what: &str| {
        wait_until(what, || {
            if desk.system.desktop_in_front() {
                Ok(true)
            } else {
                Err(format!("{:?} is in front.", desk.system.focused()?))
            }
        })
    };

    desk.system.focus(&left)?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_hidden(&desk, &[(&left, true), (&right, true)])?;
    expect_desktop(&desk, "an empty Workspace leaves the desktop in front")?;
    desk.nimble.cli(&["workspace-switch", "1"])?;
    expect_hidden(&desk, &[(&left, false), (&right, false)])?;
    desk.expect_front("switching back focuses the last window", &left)?;

    desk.nimble
        .request(&json!({ "probe": "mainWindow", "shown": true }))?;
    desk.system.focus(MAIN_WINDOW)?;
    desk.nimble.cli(&["focus", "right"])?;
    desk.expect_front("Focus moves on from the last focused tile", &right)?;

    desk.system.focus(MAIN_WINDOW)?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_desktop(
        &desk,
        "an empty Workspace takes the keyboard from Nimble's window",
    )
}

// Only X11 runs this case; see cases.rs.
#[cfg(target_os = "linux")]
pub fn workspace_change_mid_drag() -> Result<(), String> {
    let mut desk = Desk::open("", false)?;
    let (left, right) = (desk.left, desk.right);
    let (dragged, other) = (desk.on_left.clone(), desk.on_right.clone());
    desk.pick_up(&dragged, centre(right))?;
    desk.expect_preview("the other tile is marked for a swap", |preview| {
        preview.is_some_and(|preview| preview["swap"] == true)
    })?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    desk.expect_preview("the preview goes with its Workspace", |preview| {
        preview.is_none()
    })?;
    expect_hidden(&desk, &[(other.as_str(), true)])?;
    desk.system.button(false)?;
    expect_hidden(&desk, &[(dragged.as_str(), true), (other.as_str(), true)])?;
    desk.nimble.cli(&["workspace-switch", "1"])?;
    expect_hidden(&desk, &[(dragged.as_str(), false), (other.as_str(), false)])?;
    let mut steady: Option<Instant> = None;
    wait_until("both windows come back on the two tiles", || {
        let now = [desk.frame(&dragged)?, desk.frame(&other)?];
        let kept = now[0].near(left, TOLERANCE) && now[1].near(right, TOLERANCE);
        let swapped = now[0].near(right, TOLERANCE) && now[1].near(left, TOLERANCE);
        if !(kept || swapped) {
            steady = None;
            return Err(format!("Frames are {now:?}, not {left:?} and {right:?}."));
        }
        Ok(steady.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(400))
    })?;
    desk.expect_preview("no preview is left behind", |preview| preview.is_none())
}

fn strip<'a>(system: &'a System, area: Frame, order: &[usize]) -> Strip<'a> {
    Strip {
        system,
        area,
        order: order.to_vec(),
        amount: 12,
        tolerance: TOLERANCE,
    }
}

/// Drags a side window of a Scrolling strip onto the centred one, to swap
/// them and then to stack them. What lands in the centre must be in front.
pub fn scrolling_strip() -> Result<(), String> {
    let system = System::open()?;
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    #[cfg(target_os = "windows")]
    system.show_contents_while_dragging(true)?;
    let mut nimble = Nimble::start_managed_scrolling()?;
    let windows = nimble.open_windows(&system, 4)?;
    scrolling::manages_four(&nimble)?;
    let area = nimble.work_area()?;
    scrolling::focus_centred(&system, area, TOLERANCE)?;
    let order = scrolling::strip_order(&system, &nimble)?;
    strip(&system, area, &order).expect(3, "the last window is centred")?;
    scrolling::scroll(&system, &nimble, "left")?;
    strip(&system, area, &order).expect(2, "the third window is centred")?;
    scrolling::scroll(&system, &nimble, "left")?;
    let frames = strip(&system, area, &order).expect(1, "the second window is centred")?;
    let (centred, side) = (title(order[1]), title(order[2]));
    let mut desk = Desk {
        system,
        nimble,
        _windows: windows,
        left: frames[1],
        right: frames[2],
        on_left: centred.clone(),
        on_right: side.clone(),
        outlined: false,
    };
    let main = desk.left;

    let grip = (desk.right.x + 70, desk.right.y + TITLE_BAR);
    desk.pick_up_at(&side, grip, centre(main))?;
    desk.expect_preview("the centred window is marked for a swap", |preview| {
        preview.is_some_and(|preview| {
            preview["swap"] == true
                && rect(&preview["rect"]).is_some_and(|rect| rect.near(main, TOLERANCE))
        })
    })?;
    if !desk.frame(&centred)?.near(main, TOLERANCE) {
        return Err("The strip moved before the button was up.".into());
    }
    desk.system.button(false)?;
    let swapped = [order[0], order[2], order[1], order[3]];
    strip(&desk.system, area, &swapped)
        .expect(1, "the dropped window takes the centre, in front")?;

    let side = centred;
    desk.pick_up_at(&side, grip, (main.x + main.width / 2, main.y + 40))?;
    desk.expect_preview("the top half is marked for an insert", |preview| {
        preview.is_some_and(|preview| {
            preview["swap"] == false
                && rect(&preview["rect"])
                    .is_some_and(|rect| rect.y == main.y && rect.height <= main.height / 2)
        })
    })?;
    desk.system.button(false)?;
    let below = title(order[2]);
    let height = (main.height - GAP) / 2;
    desk.expect(
        "the two windows share the centre",
        [
            (&side, Frame { height, ..main }),
            (
                &below,
                Frame {
                    y: main.y + height + GAP,
                    height,
                    ..main
                },
            ),
        ],
    )?;
    wait_until("both are in front of the other windows", || {
        let tiles: Vec<String> = (1..=4).map(title).collect();
        let mut stacking = desk.system.stacking()?;
        stacking.retain(|name| tiles.contains(name));
        let front = stacking.get(..2).unwrap_or_default();
        if stacking.len() == 4 && front.contains(&side) && front.contains(&below) {
            Ok(true)
        } else {
            Err(format!("From the front, they are {stacking:?}."))
        }
    })
}

pub fn minimised() -> Result<(), String> {
    let desk = Desk::open("", false)?;
    let (left, right) = (desk.left, desk.right);
    let (minimised, other) = (desk.on_left.clone(), desk.on_right.clone());
    let number = if minimised == title(1) { 1 } else { 2 };
    desk._windows.tell(&format!("minimise {number}"))?;
    wait_until("the other window takes the whole display", || {
        let frame = desk.frame(&other)?;
        if frame.near(desk.area(), TOLERANCE) {
            Ok(true)
        } else {
            Err(format!("It is at {frame:?}."))
        }
    })?;
    desk._windows.tell(&format!("restore {number}"))?;
    desk.expect(
        "the window comes back to its own side",
        [(&minimised, left), (&other, right)],
    )
}

#[cfg(target_os = "windows")]
pub fn resized_by_its_app() -> Result<(), String> {
    let desk = Desk::open("", false)?;
    let (left, right) = (desk.left, desk.right);
    for (name, width) in [(&desk.on_left, left.width + 120), (&desk.on_right, 400)] {
        desk.system.resize(name, width)?;
        desk.expect(
            "both windows go back to equal tiles",
            [(&desk.on_left, left), (&desk.on_right, right)],
        )?;
    }
    Ok(())
}

pub fn maximised() -> Result<(), String> {
    let desk = Desk::open("", false)?;
    let (left, right) = (desk.left, desk.right);
    let (maximised, other) = (desk.on_right.clone(), desk.on_left.clone());
    maximise_and_restore(&desk)?;

    desk.system.maximise(&maximised, true)?;
    desk.nimble.cli(&["workspace-switch", "2"])?;
    expect_hidden(&desk, &[(&maximised, true), (&other, true)])?;
    desk.nimble.cli(&["workspace-switch", "1"])?;
    expect_hidden(&desk, &[(&maximised, false), (&other, false)])?;
    lasts("the window stays maximised after the switch", || {
        desk.system.maximised(&maximised)
    })?;
    desk.system.maximise(&maximised, false)?;
    desk.expect(
        "both windows are on their tiles after a Workspace switch",
        [(&other, left), (&maximised, right)],
    )
}

pub fn maximised_after_a_glide() -> Result<(), String> {
    let desk = Desk::open(ANIMATED, false)?;
    glide_back_to_tiles(&desk)?;
    desk.expect(
        "both windows glide back to their tiles",
        [(&desk.on_left, desk.left), (&desk.on_right, desk.right)],
    )?;
    maximise_and_restore(&desk)
}

fn maximise_and_restore(desk: &Desk) -> Result<(), String> {
    let (left, right) = (desk.left, desk.right);
    let (maximised, other) = (desk.on_right.as_str(), desk.on_left.as_str());
    desk.system.maximise(maximised, true)?;
    desk.expect(
        "the other window keeps its tile while one is maximised",
        [(other, left), (other, left)],
    )?;
    if !desk.system.maximised(maximised)? {
        return Err("Nimble took the window out of its maximised state.".into());
    }
    desk.system.maximise(maximised, false)?;
    desk.expect(
        "the window goes back to its tile and the other keeps its own",
        [(other, left), (maximised, right)],
    )
}

/// Windows Snap halves a window let go at the side of the screen and
/// maximises one let go at the top.
#[cfg(target_os = "windows")]
pub fn snapped() -> Result<(), String> {
    snap(&Desk::open("", false)?)
}

#[cfg(target_os = "windows")]
fn snap(desk: &Desk) -> Result<(), String> {
    let (left, right) = (desk.left, desk.right);
    let (dragged, other) = (desk.on_right.clone(), desk.on_left.clone());
    for (edge, point) in [("left", (0, centre(left).1)), ("top", (centre(right).0, 0))] {
        desk.pick_up(&dragged, centre(right))?;
        desk.glide(centre(right), point)?;
        desk.system.button(false)?;
        desk.expect(
            &format!("the window goes back to its tile from the {edge} edge"),
            [(&other, left), (&dragged, right)],
        )?;
        let grip = (centre(right).0, right.y + TITLE_BAR);
        wait_until("nothing from Windows covers the tile", || {
            desk.system.reachable(&dragged, grip)
        })?;
        desk.expect_front("the dropped window keeps focus", &dragged)?;
        if desk.system.snapped(&dragged)? {
            return Err(format!("Windows kept the window snapped at the {edge}."));
        }
    }
    Ok(())
}
