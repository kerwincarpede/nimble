use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::cases::active_workspace;
use crate::scrolling::{self, Lift, Stage};
use crate::session::{
    BENCH, Frame, HIGHLIGHT_WIDTH, Image, LAUNCHED_WINDOW, Nimble, OTHER_WINDOW, SNIPPET,
    TestWindows, add_snippet, offers_the_front_app_s_snippets, title, wait_until, wait_within,
};
use crate::watcher::ClipboardManager;

pub const BAR_ON: &str = "\n[bar]\nenabled = true\n\n[bar.theme]\nid = \"monolith\"\n";
/// The bar on as an Outer rail. Every kind of display starts with Nimble at
/// the top, so the rail needs its rule.
pub const RAIL_ON: &str = "\n[bar]\nenabled = true\n\n[bar.theme]\nid = \"monolith\"\n\n[bar.rules]\nexternal = \"outer-rail\"\nultrawide = \"outer-rail\"\n";
const TOLERANCE: u32 = 3;
const DISPLAY_WIDTH: i32 = 1280;
/// How long a screenshot may take. A compositor that never draws a display
/// would otherwise keep the screenshot tool, and the whole suite, waiting.
const CAPTURE_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug)]
pub struct Seen {
    pub title: String,
    pub frame: Frame,
    pub hidden: bool,
    pub focused: bool,
}

pub trait Shell {
    fn windows(&self) -> Result<Vec<Seen>, String>;
    fn focus(&self, title: &str) -> Result<(), String>;
    fn hide(&self, title: &str) -> Result<(), String>;
    fn move_to(&self, title: &str, frame: Frame) -> Result<(), String>;
    fn send_elsewhere(&self, title: &str) -> Result<(), String>;
    fn is_elsewhere(&self, title: &str) -> Result<bool, String>;

    fn stacking(&self) -> Result<Vec<String>, String>;

    fn click(&self, (x, y): (i32, i32)) -> Result<(), String> {
        let windows = self.windows()?;
        let under = |title: &String| {
            windows
                .iter()
                .filter(|seen| seen.title == *title)
                .any(|Seen { frame, .. }| {
                    (frame.x..frame.x + frame.width).contains(&x)
                        && (frame.y..frame.y + frame.height).contains(&y)
                })
        };
        let window = self
            .stacking()?
            .into_iter()
            .find(under)
            .ok_or_else(|| format!("No window is at {x}, {y}."))?;
        self.focus(&window)
    }

    fn float(&self, _title: &str) -> Result<(), String> {
        Err("This desktop does not tile windows.".into())
    }

    fn pointer(&self) -> Result<(i32, i32), String> {
        Err("This desktop does not report the pointer.".into())
    }

    fn click_where_the_pointer_is(&self) -> Result<(), String> {
        Err("This desktop reports the pointer instead.".into())
    }

    fn floats(&self, _title: &str) -> Result<bool, String> {
        Ok(true)
    }

    fn marks(&self, _title: &str) -> Result<usize, String> {
        Ok(0)
    }

    fn find(&self, title: &str) -> Result<Option<Seen>, String> {
        Ok(self.windows()?.into_iter().find(|seen| seen.title == title))
    }

    fn require(&self, title: &str) -> Result<Seen, String> {
        self.find(title)?
            .ok_or_else(|| format!("{title} is not open."))
    }

    fn focused(&self) -> Result<String, String> {
        Ok(self
            .windows()?
            .into_iter()
            .find(|seen| seen.focused)
            .map(|seen| seen.title)
            .unwrap_or_default())
    }
}

pub fn capture(read: &mut Command) -> Result<Image, String> {
    capture_within(read, CAPTURE_LIMIT)
}

pub fn capture_within(read: &mut Command, limit: Duration) -> Result<Image, String> {
    let tool = read.get_program().to_string_lossy().into_owned();
    let mut child = read
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not take a screenshot. {error}"))?;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = drain(child.stdout.take().map(|pipe| Box::new(pipe) as _));
    let stderr = drain(child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{tool} did not take a screenshot within {} seconds.",
                    limit.as_secs_f32()
                ));
            }
            Err(error) => return Err(format!("Could not take a screenshot. {error}")),
        }
    };
    let stdout = stdout.join().unwrap_or_default();
    if !status.success() {
        return Err(String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned());
    }
    ppm(&stdout)
}

pub fn ppm(bytes: &[u8]) -> Result<Image, String> {
    let mut at = 0;
    let mut fields = Vec::new();
    while fields.len() < 4 {
        let start = at;
        while bytes
            .get(at)
            .ok_or("The screenshot is empty.")?
            .is_ascii_graphic()
        {
            at += 1;
        }
        fields.push(String::from_utf8_lossy(&bytes[start..at]).into_owned());
        at += 1;
    }
    let number = |field: &String| field.parse::<u32>().map_err(|error| error.to_string());
    Ok(Image {
        width: number(&fields[1])?,
        height: number(&fields[2])?,
        scale: 1,
        rgb: bytes[at..].to_vec(),
    })
}

pub fn numbers(count: usize) -> Vec<String> {
    (1..=count).map(title).collect()
}

pub fn frames(shell: &dyn Shell, titles: &[String]) -> Result<Vec<Frame>, String> {
    titles
        .iter()
        .map(|title| shell.require(title).map(|seen| seen.frame))
        .collect()
}

pub fn all_shown(shell: &dyn Shell, titles: &[String]) -> Result<bool, String> {
    for title in titles {
        if shell.require(title)?.hidden {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn all_hidden(shell: &dyn Shell, titles: &[String]) -> Result<bool, String> {
    for title in titles {
        if !shell.require(title)?.hidden {
            return Ok(false);
        }
    }
    Ok(true)
}

fn overlap(a: Frame, b: Frame) -> bool {
    let slack = TOLERANCE as i32;
    a.x + a.width > b.x + slack
        && b.x + b.width > a.x + slack
        && a.y + a.height > b.y + slack
        && b.y + b.height > a.y + slack
}

pub fn apart(frames: &[Frame]) -> bool {
    frames
        .iter()
        .enumerate()
        .all(|(index, a)| frames[index + 1..].iter().all(|b| !overlap(*a, *b)))
}

pub fn explain(shell: &dyn Shell, error: &str) -> String {
    format!("{error} Windows now: {:?}.", shell.windows())
}

pub fn settled(
    shell: &dyn Shell,
    titles: &[String],
    what: &str,
    ready: impl Fn(&[Frame]) -> bool,
) -> Result<Vec<Frame>, String> {
    let mut last: Option<(Vec<Frame>, Instant)> = None;
    wait_until(what, || {
        let now = frames(shell, titles)?;
        if !ready(&now) || !all_shown(shell, titles)? {
            last = None;
            return Ok(false);
        }
        if let Some((before, since)) = &last
            && *before == now
        {
            return Ok(since.elapsed() >= Duration::from_millis(500));
        }
        last = Some((now, Instant::now()));
        Ok(false)
    })
    .map_err(|error| explain(shell, &error))?;
    last.map(|(frames, _)| frames)
        .ok_or_else(|| format!("No settled frames for {what}."))
}

pub fn tiled(shell: &dyn Shell, nimble: &Nimble, count: usize) -> Result<Vec<Frame>, String> {
    wait_until("Nimble manages the windows", || {
        let status = nimble.cli(&["status"])?;
        if status["tiledWindows"] == count {
            Ok(true)
        } else {
            Err(format!("{status}"))
        }
    })
    .map_err(|error| explain(shell, &error))?;
    settled(
        shell,
        &numbers(count),
        "the windows share the display",
        apart,
    )
}

fn side_by_side(shell: &dyn Shell, nimble: &Nimble) -> Result<([String; 2], Vec<Frame>), String> {
    let mut names = numbers(2);
    let frames = tiled(shell, nimble, 2)?;
    if frames[0].x > frames[1].x {
        names.reverse();
    }
    let frames = self::frames(shell, &names)?;
    let [left, right] = <[String; 2]>::try_from(names).map_err(|_| "Two windows are needed.")?;
    Ok(([left, right], frames))
}

pub fn desktop_keys(
    shell: &dyn Shell,
    tile_left: fn(&str) -> Result<(), String>,
    maximise: fn(&str, bool) -> Result<(), String>,
) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    let (names, before) = side_by_side(shell, &nimble)?;
    shell.focus(&names[1])?;
    wait_until("the right window has focus", || {
        Ok(shell.require(&names[1])?.focused)
    })?;
    tile_left(&names[1])?;
    std::thread::sleep(Duration::from_millis(500));
    settled(shell, &names, "the window goes back to its tile", |now| {
        now == before.as_slice()
    })?;
    maximise(&names[1], true)?;
    std::thread::sleep(Duration::from_millis(500));
    settled(shell, &names, "only the right window is maximised", |now| {
        now[0] == before[0] && now[1].width > before[0].width + before[1].width / 2
    })?;
    maximise(&names[1], false)?;
    settled(shell, &names, "the window is back on its tile", |now| {
        now == before.as_slice()
    })
    .map(drop)
}

type Drag = fn((i32, i32), (i32, i32)) -> Result<(), String>;

pub fn border_drag(shell: &dyn Shell, beyond: i32, drag: Drag) -> Result<(), String> {
    const BY: i32 = 120;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    let (names, before) = side_by_side(shell, &nimble)?;
    std::thread::sleep(Duration::from_millis(1500));
    shell.focus(&names[0])?;
    let left = before[0];
    let edge = (left.x + left.width + beyond, left.y + left.height / 2);
    drag(edge, (edge.0 - BY, edge.1))?;
    settled(shell, &names, "the neighbour takes the space", |now| {
        let taken = left.width - now[0].width;
        (BY / 2..=BY + 10).contains(&taken)
            && (now[1].width - before[1].width - taken).abs() <= 4
            && apart(now)
    })
    .map(drop)
}

pub fn pointer_follows_focus(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_tiling("pointer = { followsFocus = \"window\" }\n", false)?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    let tiles = tiled(shell, &nimble, 2)?;
    let names = numbers(2);
    let has_focus = |name: &str| {
        wait_until(&format!("{name} has the focus"), || {
            let focused = shell.focused()?;
            if focused == name {
                Ok(true)
            } else {
                Err(format!("{focused:?} has the focus."))
            }
        })
    };
    shell.focus(&names[0])?;
    has_focus(&names[0])?;
    let towards = if tiles[0].x < tiles[1].x {
        "right"
    } else {
        "left"
    };
    nimble.cli(&["focus", towards])?;
    has_focus(&names[1])?;
    if shell.pointer().is_err() {
        shell.focus(&names[0])?;
        has_focus(&names[0])?;
        shell.click_where_the_pointer_is()?;
        return has_focus(&names[1]);
    }
    let frame = tiles[1];
    wait_until("the pointer follows the focus to window 2", || {
        let (x, y) = shell.pointer()?;
        if (frame.x..frame.x + frame.width).contains(&x)
            && (frame.y..frame.y + frame.height).contains(&y)
        {
            Ok(true)
        } else {
            Err(format!("The pointer is at {x}, {y}, outside {frame:?}."))
        }
    })
}

pub fn layouts(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let names = numbers(3);
    let tiles = tiled(shell, &nimble, 3)?;
    nimble.cli(&["cycle-layout"])?;
    settled(shell, &names, "Accordion stacks the windows", |now| {
        overlap(now[0], now[1]) && overlap(now[1], now[2])
    })?;
    nimble.cli(&["cycle-layout"])?;
    settled(shell, &names, "Scrolling centres one window", |now| {
        let inside = now
            .iter()
            .all(|frame| frame.x >= 0 && frame.x + frame.width <= DISPLAY_WIDTH);
        let centred = now.iter().any(|frame| {
            let right = DISPLAY_WIDTH - frame.x - frame.width;
            frame.x > 100 && frame.x.abs_diff(right) <= TOLERANCE
        });
        inside && centred
    })?;
    nimble.cli(&["cycle-layout"])?;
    settled(shell, &names, "Zones put one window in each third", |now| {
        apart(now)
            && now
                .iter()
                .all(|frame| frame.width.abs_diff(now[0].width) <= TOLERANCE)
    })?;
    nimble.cli(&["cycle-layout"])?;
    settled(shell, &names, "Tiles come back", |now| {
        now.iter()
            .zip(&tiles)
            .all(|(now, before)| now.near(*before, TOLERANCE))
    })
    .map(drop)
}

pub fn fixed_size(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_shell_windows(shell, 2)?;
    let open = |command: &str, number: usize| {
        windows.tell(command)?;
        wait_until(&format!("{} is open", title(number)), || {
            Ok(shell.find(&title(number))?.is_some())
        })
    };
    let keeps = |count: usize| {
        nimble
            .keeps_tiling(count)
            .map_err(|error| explain(shell, &error))
    };
    keeps(2)?;
    open("open-fixed", 3)?;
    keeps(2)?;
    let opened = shell.require(&title(3))?.frame;
    open("open-fixed-borderless", 4)?;
    keeps(3)?;
    open("open", 5)?;
    keeps(4)?;
    let now = shell.require(&title(3))?.frame;
    if now == opened {
        Ok(())
    } else {
        Err(format!(
            "The fixed-size window opened at {opened:?} and moved to {now:?}."
        ))
    }
}

pub fn displays_are(count: usize, now: impl Fn() -> Result<usize, String>) -> Result<(), String> {
    wait_until(&format!("{count} displays are on"), || Ok(now()? == count))
}

struct Desk<'a> {
    shell: &'a dyn Shell,
    capture: fn() -> Result<Image, String>,
}

impl Stage for Desk<'_> {
    fn frame(&self, title: &str) -> Result<Option<Frame>, String> {
        Ok(self.shell.find(title)?.map(|seen| seen.frame))
    }

    fn stacking(&self) -> Result<Vec<String>, String> {
        self.shell.stacking()
    }

    fn focused(&self) -> Result<String, String> {
        self.shell.focused()
    }

    fn focus(&self, title: &str) -> Result<(), String> {
        self.shell.focus(title)
    }

    fn hold(&self, point: (i32, i32)) -> Result<Option<Lift<'_>>, String> {
        self.shell.click(point)?;
        Ok(None)
    }

    fn highlighted(&self, around: Frame) -> Result<bool, String> {
        Ok(highlighted(&(self.capture)()?, around))
    }
}

pub fn scrolling(
    shell: &dyn Shell,
    capture: fn() -> Result<Image, String>,
    second_display: impl Fn(bool) -> Result<(), String>,
) -> Result<(), String> {
    second_display(false)?;
    let strip = Nimble::start_managed_scrolling().and_then(|nimble| {
        let _windows = nimble.open_shell_windows(shell, 4)?;
        let desk = Desk { shell, capture };
        scrolling::four_windows(&desk, nimble, TOLERANCE, |title| {
            Ok(shell.require(title)?.hidden)
        })
        .map_err(|error| explain(shell, &error))
    });
    strip.and(second_display(true))
}

pub fn switching(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let hidden_by_user = title(3);
    tiled(shell, &nimble, 3)?;
    shell.hide(&hidden_by_user)?;
    nimble.open_other_shell_app(shell)?;
    shell.focus(OTHER_WINDOW)?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("the other app leaves Workspace 1", || {
        Ok(shell.require(OTHER_WINDOW)?.hidden)
    })
    .map_err(|error| explain(shell, &error))?;
    let names = numbers(2);
    let before = settled(shell, &names, "two windows stay tiled", apart)?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1 is hidden and Workspace 2 shows", || {
        Ok(all_hidden(shell, &names)? && !shell.require(OTHER_WINDOW)?.hidden)
    })
    .map_err(|error| explain(shell, &error))?;
    nimble.cli(&["workspace-switch", "1"])?;
    settled(shell, &names, "switching back restores both tiles", |now| {
        now.iter()
            .zip(&before)
            .all(|(now, before)| now.near(*before, TOLERANCE))
    })?;
    if !shell.require(&hidden_by_user)?.hidden {
        return Err("Switching Workspaces showed a window you had hidden.".into());
    }
    Ok(())
}

pub fn full_screen_switch(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_shell_windows(shell, 3)?;
    tiled(shell, &nimble, 3)?;
    let covering = title(3);
    let whole = |frame: Frame| frame.x == 0 && frame.y == 0 && frame.width == DISPLAY_WIDTH;
    windows.tell("fullscreen 3 on")?;
    let tiles = settled(
        shell,
        &numbers(2),
        "window 3 covers the display and the others share it",
        |now| {
            now[0].height.abs_diff(now[1].height) <= TOLERANCE
                && now[0].width > DISPLAY_WIDTH / 3
                && shell.require(&covering).is_ok_and(|seen| whole(seen.frame))
        },
    )?;
    shell.focus(&covering)?;
    for _ in 0..2 {
        nimble.cli(&["workspace-switch", "2"])?;
        wait_until("Workspace 2 hides the full screen window too", || {
            all_hidden(shell, &numbers(3))
        })
        .map_err(|error| explain(shell, &error))?;
        nimble.cli(&["workspace-switch", "1"])?;
        wait_until("window 3 is back in full screen with the keyboard", || {
            let seen = shell.require(&covering)?;
            Ok(!seen.hidden && seen.focused && whole(seen.frame))
        })
        .map_err(|error| explain(shell, &error))?;
        settled(shell, &numbers(2), "the others keep their tiles", |now| {
            now.iter()
                .zip(&tiles)
                .all(|(now, before)| now.near(*before, TOLERANCE))
        })?;
        if !whole(shell.require(&covering)?.frame) {
            return Err(explain(shell, "Window 3 left full screen."));
        }
    }
    windows.tell("fullscreen 3 off")?;
    tiled(shell, &nimble, 3).map(drop)
}

pub fn dialogs_follow_their_app(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_shell_windows(shell, 2)?;
    tiled(shell, &nimble, 2)?;
    let dialog = title(3);
    windows.tell("open-dialog 1")?;
    wait_until("the dialog opens", || Ok(shell.find(&dialog)?.is_some()))?;
    let names = numbers(3);
    let before = settled(shell, &names, "the dialog settles", |now| now.len() == 3)?;
    for _ in 0..3 {
        nimble.cli(&["workspace-switch", "2"])?;
        wait_until("the dialog hides with its app", || {
            all_hidden(shell, &names)
        })
        .map_err(|error| explain(shell, &error))?;
        nimble.cli(&["workspace-switch", "1"])?;
        settled(shell, &names, "the dialog is back in its place", |now| {
            now.iter()
                .zip(&before)
                .all(|(now, before)| now.near(*before, TOLERANCE))
        })?;
    }
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the dialog hides again", || all_hidden(shell, &names))?;
    nimble.stop()?;
    wait_until("quitting shows the dialog too", || all_shown(shell, &names))
        .map_err(|error| explain(shell, &error))
}

fn stays_above_tiles(shell: &dyn Shell, above: &str, tiles: usize) -> Result<(), String> {
    for _ in 0..2 {
        for number in 1..=tiles {
            let tile = shell.require(&title(number))?.frame;
            let over = shell.require(above)?.frame;
            let covered = |point: i32, start: i32, length: i32| {
                (start - 8..start + length + 8).contains(&point)
            };
            let (x, y) = [
                (tile.x + 20, tile.y + tile.height - 20),
                (tile.x + tile.width - 20, tile.y + tile.height - 20),
                (tile.x + 20, tile.y + tile.height / 2),
                (tile.x + tile.width - 20, tile.y + tile.height / 2),
            ]
            .into_iter()
            .find(|(x, y)| !covered(*x, over.x, over.width) || !covered(*y, over.y, over.height))
            .ok_or_else(|| explain(shell, &format!("{above} covers all of a tile.")))?;
            shell.click((x, y))?;
            if !overlap(tile, over) {
                continue;
            }
            wait_until(&format!("{above} stays above {}", title(number)), || {
                let order = shell.stacking()?;
                let at = |title: &str| order.iter().position(|seen| seen == title);
                Ok(at(above).is_some() && at(above) < at(&self::title(number)))
            })
            .map_err(|error| explain(shell, &error))?;
        }
    }
    Ok(())
}

pub fn dialogs_stay_above_tiles(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_shell_windows(shell, 2)?;
    tiled(shell, &nimble, 2)?;
    let dialog = title(3);
    windows.tell("open-dialog 1")?;
    wait_until("the dialog opens", || Ok(shell.find(&dialog)?.is_some()))?;
    settled(shell, &numbers(3), "the dialog settles", |now| {
        now.len() == 3
    })?;
    stays_above_tiles(shell, &dialog, 2)
}

pub fn main_window_stays_above_tiles(shell: &dyn Shell) -> Result<(), String> {
    const MAIN: &str = "Nimble";
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    tiled(shell, &nimble, 2)?;
    nimble.cli(&["toggle-nimble"])?;
    wait_until("Nimble opens as a window above the tiles", || {
        Ok(shell.find(MAIN)?.is_some_and(|seen| !seen.hidden)
            && shell.floats(MAIN)?
            && shell.stacking()?.first().is_some_and(|top| top == MAIN))
    })
    .map_err(|error| explain(shell, &error))?;
    shell.move_to(
        MAIN,
        Frame {
            x: 300,
            y: 100,
            width: 680,
            height: 420,
        },
    )?;
    settled(shell, &[MAIN.to_owned()], "Nimble settles", |now| {
        now.len() == 1
    })?;
    stays_above_tiles(shell, MAIN, 2)?;
    nimble.cli(&["disable"])?;
    wait_until("turning management off tiles Nimble again", || {
        Ok(!shell.floats(MAIN)? && shell.marks(MAIN)? == 0)
    })
    .map_err(|error| explain(shell, &error))
}

pub fn unplugged_display(
    shell: &dyn Shell,
    second_display: fn(bool) -> Result<(), String>,
) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    tiled(shell, &nimble, 2)?;
    let names = numbers(2);
    let mut frame = shell.require(&title(2))?.frame;
    frame.x = DISPLAY_WIDTH + 120;
    shell.move_to(&title(2), frame)?;
    settled(shell, &names, "each window fills its own display", |now| {
        now[0].x < DISPLAY_WIDTH && now[1].x >= DISPLAY_WIDTH && now[1].width > 900
    })?;
    second_display(false)?;
    let moved = wait_until("both windows are on the display that is left", || {
        Ok(names
            .iter()
            .map(|name| {
                let seen = shell.require(name)?;
                Ok(!seen.hidden && seen.frame.x < DISPLAY_WIDTH && !shell.is_elsewhere(name)?)
            })
            .collect::<Result<Vec<bool>, String>>()?
            .into_iter()
            .all(|here| here))
    })
    .map_err(|error| explain(shell, &error));
    second_display(true)?;
    moved
}

pub fn elsewhere(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    tiled(shell, &nimble, 3)?;
    let away = title(3);
    shell.send_elsewhere(&away)?;
    let names = numbers(2);
    settled(shell, &names, "the other two fill the space", |now| {
        apart(now) && now[0].height.abs_diff(now[1].height) <= TOLERANCE
    })?;
    let left = shell.require(&away)?.frame;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("this workspace's windows are hidden", || {
        all_hidden(shell, &names)
    })?;
    if !shell.is_elsewhere(&away)? || shell.require(&away)?.frame != left {
        return Err(explain(
            shell,
            "Switching Workspaces touched a window on another workspace.",
        ));
    }
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("the windows show again", || all_shown(shell, &names))
}

pub fn quit_elsewhere(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let names = numbers(3);
    tiled(shell, &nimble, 3)?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the windows are hidden", || all_hidden(shell, &names))
        .map_err(|error| explain(shell, &error))?;
    nimble.stop()?;
    wait_until("quitting shows every window, tiled by the desktop", || {
        Ok(all_shown(shell, &names)?
            && (1..=3).all(|number| {
                !shell.floats(&title(number)).unwrap_or(true)
                    && shell.marks(&title(number)) == Ok(0)
            }))
    })
    .map_err(|error| explain(shell, &error))?;
    settled(shell, &names, "the windows share the display", apart).map(drop)
}

pub fn send_and_back(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let names = numbers(3);
    let tiles = tiled(shell, &nimble, 3)?;
    for _ in 0..3 {
        shell.focus(&title(3))?;
        nimble.cli(&["workspace-send", "2"])?;
        nimble.cli(&["workspace-switch", "2"])?;
        nimble.cli(&["workspace-send", "1"])?;
        nimble.cli(&["workspace-switch", "1"])?;
    }
    settled(shell, &names, "the window comes back to its tile", |now| {
        now.iter()
            .zip(&tiles)
            .all(|(now, before)| now.near(*before, TOLERANCE))
    })
    .map(drop)
}

pub fn recovery(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    nimble.open_other_shell_app(shell)?;
    let mut names = numbers(2);
    names.push(OTHER_WINDOW.into());
    wait_until("three windows are tiled", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 3)
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("every window is hidden", || all_hidden(shell, &names))
        .map_err(|error| explain(shell, &error))?;
    let home = nimble.force_quit()?;
    let relaunched = Nimble::start_in(home)?;
    relaunched.cli(&["enable"])?;
    wait_until("relaunching Nimble brings every window back", || {
        all_shown(shell, &names)
    })
    .map_err(|error| explain(shell, &error))?;
    relaunched.cli(&["workspace-switch", "2"])?;
    wait_until("windows hide again", || all_hidden(shell, &names))?;
    let recovered = relaunched.cli(&["bring-all-back"])?;
    if recovered["ownership"] != "disabled" {
        return Err(format!(
            "bring-all-back did not stop managing windows: {recovered}"
        ));
    }
    wait_until("Bring all windows back shows every window", || {
        all_shown(shell, &names)
    })
    .map_err(|error| explain(shell, &error))
}

fn captured(nimble: &mut Nimble) -> Result<Vec<Value>, String> {
    let mut open = nimble.request(&json!({ "kind": "openWindows" }))?;
    if open["available"] != true {
        return Err(format!("Nimble could not read the open windows: {open}"));
    }
    let Value::Array(windows) = open["windows"].take() else {
        return Err("Nimble sent no list of windows.".into());
    };
    Ok(windows)
}

pub fn bench(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let bench = nimble.save_bench()?;
    let windows = nimble.open_shell_windows(shell, 2)?;
    let open = captured(&mut nimble)?;
    let names = numbers(2);
    for name in &names {
        if !open.iter().any(|window| window["title"] == json!(name)) {
            return Err(format!("{name} was not captured: {open:?}"));
        }
    }
    let placed = |what: &str| {
        settled(shell, &names, what, |now| {
            now.iter()
                .zip(&bench.frames)
                .all(|(now, wanted)| now.near(*wanted, TOLERANCE))
        })
    };
    let run = nimble.run_bench("restore")?;
    placed("the Bench places both windows")
        .map_err(|error| format!("{error} Nimble reported {run}"))?;
    shell.focus(&names[1])?;
    nimble.run_bench("switch")?;
    wait_until("the Bench focuses the first window", || {
        Ok(shell.focused()? == names[0])
    })?;
    windows.quit()?;
    wait_until("the app and its windows close", || {
        Ok(shell.find(&names[0])?.is_none() && shell.find(&names[1])?.is_none())
    })?;
    nimble.begin_bench("activate")?;
    wait_until("the Bench launches the app", || {
        Ok(shell.find(LAUNCHED_WINDOW)?.is_some())
    })
    .map_err(|error| {
        let run = nimble.request(&json!({ "kind": "activation" }));
        explain(shell, &format!("{error} Nimble reported {run:?}."))
    })?;
    let _late = nimble.open_shell_windows(shell, 2)?;
    placed("the Bench places windows that open late")
        .map(drop)
        .map_err(|error| {
            let run = nimble.request(&json!({ "kind": "activation" }));
            format!("{error} Nimble reported {run:?}")
        })
}

fn showing(
    shell: &dyn Shell,
    nimble: &Nimble,
    workspace: &str,
    shown: &[&str],
    hidden: &[&str],
) -> Result<(), String> {
    wait_until(
        &format!("Workspace {workspace} shows {shown:?} and hides {hidden:?}"),
        || {
            let active = active_workspace(nimble)?;
            let mut away = Vec::new();
            for window in shown.iter().chain(hidden) {
                if shell.require(window)?.hidden {
                    away.push(*window);
                }
            }
            Ok(active == workspace && away == hidden)
        },
    )
    .map_err(|error| explain(shell, &error))
}

pub fn bench_workspaces(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let [first, second, third] = [1, 2, 3].map(title);
    tiled(shell, &nimble, 3)?;
    nimble.save_workspace_bench(
        "second",
        &[(&first, "first"), (&second, "second"), (&third, "second")],
    )?;
    let run = nimble.run_bench("activate")?;
    showing(shell, &nimble, "Second", &[&second, &third], &[&first])
        .map_err(|error| format!("{error} Nimble reported {run}"))?;
    settled(
        shell,
        &[second.clone(), third.clone()],
        "Workspace Second uses the saved Accordion",
        |now| overlap(now[0], now[1]),
    )?;
    let open = captured(&mut nimble)?;
    for (window, workspace) in [(&first, "First"), (&second, "Second"), (&third, "Second")] {
        let found = open
            .iter()
            .find(|open| open["title"] == json!(window))
            .ok_or_else(|| format!("{window} was not captured: {open:?}"))?;
        if found["assignment"]["desk"] != workspace {
            return Err(format!("{window} belongs to {workspace}, not {found}"));
        }
    }
    shell.focus(&second)?;
    wait_until("the second window has focus", || {
        Ok(shell.focused()? == second)
    })?;
    nimble.cli(&["workspace-send-and-follow", "first"])?;
    showing(shell, &nimble, "First", &[&first, &second], &[&third])?;
    let run = nimble.run_bench("restore")?;
    showing(shell, &nimble, "First", &[&first], &[&second, &third])
        .map_err(|error| format!("{error} Nimble reported {run}"))
}

pub fn bench_late_workspace(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let late = title(1);
    nimble.save_workspace_bench("first", &[(LAUNCHED_WINDOW, "first"), (&late, "second")])?;
    nimble.activate_bench(BENCH)?;
    wait_until("the Bench waits for the second window", || {
        let run = nimble.request(&json!({ "kind": "activation" }))?;
        Ok(run["state"] == "running"
            && run["items"][0]["placements"]
                .as_array()
                .is_some_and(|placements| placements.len() == 2))
    })?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    showing(shell, &nimble, "First", &[], &[&late])?;
    nimble.cli(&["workspace-switch", "second"])?;
    showing(shell, &nimble, "Second", &[&late], &[])
}

pub fn leader_workspaces(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    let app = title(1);
    let focus = |name: &str| {
        shell.focus(name)?;
        wait_until("the window has focus", || Ok(shell.focused()? == name))
    };
    showing(shell, &nimble, "First", &[&app, OTHER_WINDOW], &[])?;
    focus(&app)?;
    nimble.cli(&["workspace-send", "second"])?;
    showing(shell, &nimble, "First", &[OTHER_WINDOW], &[&app])?;
    focus(OTHER_WINDOW)?;
    nimble.leader(json!({ "kind": "run", "leaderId": "main", "keys": ["o"] }))?;
    showing(shell, &nimble, "Second", &[&app], &[OTHER_WINDOW])?;
    wait_until("the Leader Cut focuses the app", || {
        Ok(shell.focused()? == app)
    })
    .map_err(|error| explain(shell, &error))?;
    if shell.find(LAUNCHED_WINDOW)?.is_some() {
        return Err("Nimble launched a second copy of the app.".into());
    }
    windows.quit()?;
    wait_until("the app closes", || Ok(shell.find(&app)?.is_none()))?;
    nimble.cli(&["workspace-switch", "first"])?;
    showing(shell, &nimble, "First", &[OTHER_WINDOW], &[])?;
    focus(OTHER_WINDOW)?;
    nimble.leader(json!({ "kind": "run", "leaderId": "toggle", "keys": ["c"] }))?;
    wait_until("the app opens", || {
        Ok(shell.find(LAUNCHED_WINDOW)?.is_some())
    })?;
    showing(
        shell,
        &nimble,
        "Second",
        &[LAUNCHED_WINDOW],
        &[OTHER_WINDOW],
    )
}

pub fn leader(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    shell.focus(OTHER_WINDOW)?;
    wait_until("the other app has focus", || {
        Ok(shell.focused()? == OTHER_WINDOW)
    })?;
    let app = title(1);
    let spot = Frame {
        x: 120,
        y: 90,
        width: 480,
        height: 360,
    };
    settle_at(shell, &app, spot)?;
    shell.focus(OTHER_WINDOW)?;
    let cut = json!({ "kind": "run", "leaderId": "main", "keys": ["o"] });
    nimble.leader(cut.clone())?;
    wait_until("the Leader Cut focuses the app", || {
        Ok(shell.focused()? == app)
    })
    .map_err(|error| explain(shell, &error))?;
    nimble.leader(cut.clone())?;
    wait_until("the next Leader Cut hides it", || {
        Ok(shell.require(&app)?.hidden)
    })
    .map_err(|error| explain(shell, &error))?;
    nimble.leader(cut)?;
    wait_until("and the next shows it again where it was", || {
        let now = shell.require(&app)?;
        Ok(!now.hidden && now.focused && now.frame.near(spot, TOLERANCE))
    })
    .map_err(|error| explain(shell, &error))?;
    if shell.find(LAUNCHED_WINDOW)?.is_some() {
        return Err("Nimble launched a second copy of the app.".into());
    }
    Ok(())
}

const BEFORE: &str = "copied-before";
const NIMBLE_GETS_ITS_KEYBOARD: Duration = Duration::from_millis(400);
const CLIPBOARD_IS_GIVEN_BACK: Duration = Duration::from_millis(700);

fn snippet_window(
    shell: &dyn Shell,
    vars: &[(&str, &str)],
) -> Result<(Nimble, TestWindows), String> {
    let nimble = Nimble::start_with_vars(vars)?;
    let windows = nimble.open_shell_windows(shell, 1)?;
    add_snippet(nimble.home())?;
    let app = title(1);
    shell.focus(&app)?;
    wait_until("the test window has focus", || Ok(shell.focused()? == app))?;
    Ok((nimble, windows))
}

fn copy_first(shell: &dyn Shell, windows: &mut TestWindows) -> Result<(), String> {
    wait_until("the test window copies its own text first", || {
        windows.tell(&format!("copy {BEFORE}"))?;
        holds(windows, BEFORE)
    })
    .map_err(|error| explain(shell, &error))
}

pub fn snippet_paste_beside_a_clipboard_manager(shell: &dyn Shell) -> Result<(), String> {
    let manager = ClipboardManager::start(Duration::from_millis(40))?;
    snippet_paste(shell)?;
    if manager.times_kept("abcd") == 0 {
        return Err("The clipboard manager never read the snippet.".into());
    }
    Ok(())
}

pub fn snippet_read_only_by_clipboard_managers(shell: &dyn Shell) -> Result<(), String> {
    const NO_ANSWER_EXPECTED: Duration = Duration::from_secs(2);
    let faster = ClipboardManager::start(Duration::from_millis(10))?;
    let manager = ClipboardManager::start(Duration::from_millis(70))?;
    let (mut nimble, mut windows) = snippet_window(shell, &[])?;
    for time in 1..=2 {
        copy_first(shell, &mut windows)?;
        nimble.leader(json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 }))?;
        wait_until("both clipboard managers read the snippet", || {
            Ok(manager.times_kept("abcd") >= time && faster.times_kept("abcd") >= time)
        })?;
        std::thread::sleep(NO_ANSWER_EXPECTED);
        wait_until("the snippet is still copied", || {
            nimble.leader(json!({ "kind": "dismiss" }))?;
            holds(&mut windows, "abcd")
        })
        .map_err(|error| explain(shell, &error))?;
        let field = windows.field(1)?;
        if field["text"] != "" {
            return Err(format!("The text field reports {field}."));
        }
    }
    Ok(())
}

pub fn snippet_over_selected_text(
    shell: &dyn Shell,
    select: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    let (mut nimble, mut windows) = snippet_window(shell, &[])?;
    windows.tell("focus-field 1")?;
    copy_first(shell, &mut windows)?;
    std::thread::sleep(NIMBLE_GETS_ITS_KEYBOARD);
    let paste = json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 });
    for _ in 0..2 {
        nimble.leader(paste.clone())?;
        contains(shell, &mut windows, "abcd")?;
        std::thread::sleep(CLIPBOARD_IS_GIVEN_BACK);
        wait_until("the clipboard holds what it did before", || {
            holds(&mut windows, BEFORE)
        })
        .map_err(|error| explain(shell, &error))?;
        windows.tell("focus-field 1")?;
        select()?;
        std::thread::sleep(CLIPBOARD_IS_GIVEN_BACK);
    }
    Ok(())
}

pub fn snippet_paste(shell: &dyn Shell) -> Result<(), String> {
    snippet_paste_with(shell, &[])
}

pub fn snippet_paste_with(shell: &dyn Shell, vars: &[(&str, &str)]) -> Result<(), String> {
    let (mut nimble, mut windows) = snippet_window(shell, vars)?;
    windows.tell("focus-field 1")?;
    copy_first(shell, &mut windows)?;
    wait_until("the snippets for the app in front are offered", || {
        offers_the_front_app_s_snippets(&mut nimble)
    })
    .map_err(|error| explain(shell, &error))?;
    let paste = json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 });
    let cut = json!({ "kind": "run", "leaderId": "text", "keys": ["e"] });
    let filled = json!({ "kind": "run", "leaderId": "text", "keys": ["c"] });
    std::thread::sleep(NIMBLE_GETS_ITS_KEYBOARD);
    for (request, expected) in [
        (&paste, "abcd"),
        (&paste, "ababcdcd"),
        (&cut, "abababcdcdcd"),
        (&filled, "ababab<copied-before>cdcdcd"),
    ] {
        nimble.leader(request.clone())?;
        contains(shell, &mut windows, expected)?;
        std::thread::sleep(CLIPBOARD_IS_GIVEN_BACK);
        wait_until("the clipboard holds what it did before", || {
            holds(&mut windows, BEFORE)
        })
        .map_err(|error| explain(shell, &error))?;
    }
    Ok(())
}

pub fn snippet_from_the_menu(
    shell: &dyn Shell,
    press: impl Fn(&str) -> Result<(), String>,
) -> Result<(), String> {
    let (mut nimble, mut windows) = snippet_window(shell, &[])?;
    windows.tell("focus-field 1")?;
    copy_first(shell, &mut windows)?;
    wait_until("the snippets for the app in front are offered", || {
        offers_the_front_app_s_snippets(&mut nimble)
    })?;
    std::thread::sleep(NIMBLE_GETS_ITS_KEYBOARD);
    for expected in ["abcd", "ababcdcd", "abababcdcdcd"] {
        nimble.leader(json!({ "kind": "open", "leaderId": "text" }))?;
        wait_until("the menu opens", || {
            let view = nimble.request(&json!({ "probe": "leaderMenuView" }))?;
            if view["label"] == "Text menu leader menu" {
                Ok(true)
            } else {
                Err(format!("The menu shows {view}."))
            }
        })?;
        press("e")?;
        contains(shell, &mut windows, expected)?;
        std::thread::sleep(CLIPBOARD_IS_GIVEN_BACK);
        wait_until("the clipboard holds what it did before", || {
            holds(&mut windows, BEFORE)
        })
        .map_err(|error| explain(shell, &error))?;
    }
    Ok(())
}

fn contains(shell: &dyn Shell, windows: &mut TestWindows, expected: &str) -> Result<(), String> {
    wait_until(&format!("the text field contains {expected}"), || {
        let field = windows.field(1)?;
        if field["text"] == expected {
            Ok(true)
        } else {
            Err(format!("The text field reports {field}."))
        }
    })
    .map_err(|error| explain(shell, &error))
}

fn holds(windows: &mut TestWindows, text: &str) -> Result<bool, String> {
    let now = windows.clipboard()?;
    if now == text {
        Ok(true)
    } else {
        Err(format!("The clipboard holds {now}."))
    }
}

pub fn leader_hides_the_app_in_front_from_the_menu(
    shell: &dyn Shell,
    press: impl Fn(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    let app = title(1);
    for time in ["first", "second"] {
        shell.focus(&app)?;
        wait_until("the app has focus", || Ok(shell.focused()? == app))?;
        nimble.leader(json!({ "kind": "open", "leaderId": "main" }))?;
        wait_until(
            "the menu takes the keyboard",
            || Ok(shell.focused()? != app),
        )?;
        std::thread::sleep(NIMBLE_GETS_ITS_KEYBOARD);
        press("o")?;
        wait_until(&format!("the {time} cut puts the app away"), || {
            Ok(shell.require(&app)?.hidden)
        })
        .map_err(|error| explain(shell, &error))?;
    }
    Ok(())
}

pub fn bar_panel_gives_the_keyboard_back(
    shell: &dyn Shell,
    capture: fn() -> Result<Image, String>,
    press: impl Fn(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut nimble = Nimble::start_with_settings(BAR_ON)?;
    let mut windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    windows.tell("focus-field 1")?;
    let app = title(1);
    let spot = Frame {
        x: 80,
        y: 320,
        width: 420,
        height: 300,
    };
    settle_at(shell, &app, spot)?;
    shell.focus(&app)?;
    wait_until("the app has focus", || Ok(shell.focused()? == app))?;
    let highlight_stays = |when: &str| {
        wait_until(&format!("the app is highlighted {when}"), || {
            Ok(highlighted(&capture()?, shell.require(&app)?.frame))
        })
    };
    for expected in ["a", "aa"] {
        highlight_stays("before the panel opens")?;
        wait_within(Duration::from_secs(20), "the clock panel opens", || {
            nimble
                .request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))
                .map(|_| true)
        })?;
        wait_until("the panel takes the keyboard", || {
            Ok(shell.focused()? != app)
        })?;
        std::thread::sleep(NIMBLE_GETS_ITS_KEYBOARD);
        highlight_stays("while the panel is open")?;
        wait_until("the panel closes on Escape", || {
            press("Escape")?;
            std::thread::sleep(Duration::from_millis(200));
            let state = nimble.request(&json!({ "probe": "barState" }))?;
            Ok(state["open"].as_array().is_some_and(Vec::is_empty))
        })?;
        wait_until("the app has the keyboard again", || {
            Ok(shell.focused()? == app)
        })
        .map_err(|error| explain(shell, &error))?;
        press("a")?;
        contains(shell, &mut windows, expected)?;
    }
    Ok(())
}

pub fn snippet_copy(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, mut windows) = snippet_window(shell, &[])?;
    windows.tell("focus-field 1")?;
    nimble.leader(json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 }))?;
    wait_until("the snippet is copied without its marker", || {
        shell.focus(&title(1))?;
        holds(&mut windows, "abcd")
    })
    .map_err(|error| explain(shell, &error))
}

pub fn snippet_needs_an_update(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = snippet_window(shell, &[])?;
    let paste = json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 });
    match nimble.leader(paste) {
        Err(error) if error.contains("Update Nimble's GNOME extension") => Ok(()),
        answer => Err(format!("Nimble answered {answer:?}.")),
    }
}

fn settle_at(shell: &dyn Shell, title: &str, frame: Frame) -> Result<(), String> {
    wait_until(&format!("{title} takes its new frame"), || {
        if shell.require(title)?.frame.near(frame, TOLERANCE) {
            return Ok(true);
        }
        shell.move_to(title, frame)?;
        Ok(false)
    })
    .map_err(|error| explain(shell, &error))
}

pub fn zone_editor(shell: &dyn Shell) -> Result<(), String> {
    const EDITOR: &str = "Zone editor";
    let mut nimble = Nimble::start()?;
    let found = nimble.request(&json!({ "kind": "displays" }))?;
    let display = found["displays"]
        .as_array()
        .and_then(|displays| displays.last())
        .ok_or_else(|| format!("No display was found: {found}"))?;
    let side = |name: &str| display["workArea"][name].as_i64().unwrap_or(0) as i32;
    let area = Frame {
        x: side("x"),
        y: side("y"),
        width: side("width"),
        height: side("height"),
    };
    nimble.request(&json!({ "probe": "zoneEditor", "input": {
        "display": display["id"], "title": "Second display", "edited": false, "saved": [],
        "layout": { "id": "halves", "name": "Halves", "zones": [
            { "id": "left", "x": 0, "y": 0, "width": 5000, "height": 10000 },
            { "id": "right", "x": 5000, "y": 0, "width": 5000, "height": 10000 },
        ] },
        "gaps": { "top": 8, "bottom": 8, "left": 8, "right": 8, "horizontal": 8, "vertical": 8 },
    } }))?;
    wait_until("the zone editor covers the second display", || {
        Ok(shell
            .find(EDITOR)?
            .is_some_and(|editor| editor.frame.near(area, TOLERANCE)))
    })
    .map_err(|error| format!("{} It should cover {area:?}.", explain(shell, &error)))?;
    nimble.request(&json!({ "probe": "zoneEditor" }))?;
    wait_until("the zone editor closes", || {
        Ok(shell.find(EDITOR)?.is_none())
    })
}

pub fn highlighted(image: &Image, around: Frame) -> bool {
    let out = HIGHLIGHT_WIDTH / 2;
    let (middle, centre) = (around.x + around.width / 2, around.y + around.height / 2);
    [
        (middle, around.y - out),
        (middle, around.y + around.height + out - 1),
        (around.x - out, centre),
        (around.x + around.width + out - 1, centre),
    ]
    .into_iter()
    .all(|(x, y)| {
        image
            .pixel(x, y)
            .is_some_and(|[red, green, blue]| red > 200 && green < 80 && blue < 80)
    })
}

pub fn highlight(shell: &dyn Shell, capture: fn() -> Result<Image, String>) -> Result<(), String> {
    let nimble = Nimble::start()?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    let app = title(1);
    let spot = Frame {
        x: 80,
        y: 120,
        width: 420,
        height: 300,
    };
    settle_at(shell, &app, spot)?;
    settle_at(shell, OTHER_WINDOW, Frame { x: 700, ..spot })?;
    let only = |focused: &str, other: &str| {
        wait_within(
            Duration::from_secs(20),
            &format!("only {focused} is highlighted"),
            || {
                let image = capture()?;
                Ok(highlighted(&image, shell.require(focused)?.frame)
                    && !highlighted(&image, shell.require(other)?.frame))
            },
        )
        .map_err(|error| explain(shell, &error))
    };
    shell.focus(&app)?;
    only(&app, OTHER_WINDOW)?;
    shell.focus(OTHER_WINDOW)?;
    only(OTHER_WINDOW, &app)?;
    shell.focus(&app)?;
    only(&app, OTHER_WINDOW)?;
    shell.move_to(
        &app,
        Frame {
            x: 60,
            y: 200,
            width: 520,
            height: 380,
        },
    )?;
    only(&app, OTHER_WINDOW)?;
    let settings = nimble.settings_path();
    let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    std::fs::write(&settings, format!("{current}motion = \"glide\"\n"))
        .map_err(|error| error.to_string())?;
    shell.focus(OTHER_WINDOW)?;
    only(OTHER_WINDOW, &app)?;
    shell.focus(&app)?;
    only(&app, OTHER_WINDOW)?;
    shell.focus(OTHER_WINDOW)?;
    only(OTHER_WINDOW, &app)?;
    shell.focus(&app)?;
    only(&app, OTHER_WINDOW)?;
    shell.hide(&app)?;
    wait_until("a hidden window loses its highlight", || {
        Ok(!highlighted(
            &capture()?,
            Frame {
                x: 60,
                y: 200,
                width: 520,
                height: 380,
            },
        ))
    })
}

pub fn front_app(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_with_settings(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    shell.focus(&title(1))?;
    wait_within(
        Duration::from_secs(20),
        "the bar names the app in front",
        || {
            let state = nimble.request(&json!({ "probe": "barState" }))?;
            if state["frontApp"] == "Test windows" {
                Ok(true)
            } else {
                Err(format!("{state}"))
            }
        },
    )
}

pub fn system_panels_list_top_apps(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_with_settings(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    // A window that takes the keyboard after the panel opens closes it.
    let app = title(1);
    shell.focus(&app)?;
    wait_until("the window has focus", || Ok(shell.focused()? == app))?;
    // Both lists come in the one reading a CPU or Memory panel asks for.
    wait_within(Duration::from_secs(20), "a bar opens its CPU panel", || {
        nimble
            .request(&json!({ "probe": "barOpenPanel", "panel": "cpu" }))
            .map(|_| true)
    })?;
    wait_within(
        Duration::from_secs(20),
        "the panel lists the top apps by CPU and by memory",
        || {
            let reading = nimble.request(&json!({ "probe": "systemReading" }))?;
            let detail = &reading["detail"];
            if detail["busiestApps"].is_array() && detail["largestApps"].is_array() {
                Ok(true)
            } else {
                Err(format!("{reading}"))
            }
        },
    )?;
    nimble.request(&json!({ "probe": "barClosePanel" }))?;
    Ok(())
}

/// On a layer-shell desktop the bar shows but can't take the keyboard, so
/// both keyboard commands say that instead of saying there is no bar.
pub fn bar_keyboard_commands_say_why(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_managed_with(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    wait_within(Duration::from_secs(20), "the bar shows", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["bars"]
            .as_array()
            .is_some_and(|bars| !bars.is_empty()))
    })?;
    for command in ["bar-focus", "choose-layout"] {
        let answer = match nimble.cli(&[command]) {
            Ok(reply) => reply["error"].as_str().unwrap_or_default().to_owned(),
            Err(error) => error,
        };
        if !answer.contains("can’t take the keyboard") {
            return Err(format!("nimble {command} answered: {answer}"));
        }
    }
    Ok(())
}

pub fn showcase(shell: &dyn Shell, capture: fn() -> Result<Image, String>) -> Result<(), String> {
    let nimble = Nimble::start_managed_with(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    tiled(shell, &nimble, 3)?;
    shell.focus(&title(1))?;
    wait_within(
        Duration::from_secs(20),
        "three tiles, the bar and the highlight show together",
        || {
            let image = capture()?;
            let tile = shell.require(&title(1))?.frame;
            Ok(highlighted(&image, tile) && bar_pixels(&image, tile) > 20)
        },
    )
    .map_err(|error| explain(shell, &error))?;
    std::thread::sleep(Duration::from_secs(2));
    Ok(())
}

fn bar_pixels(image: &Image, below: Frame) -> usize {
    let middle = (below.y - HIGHLIGHT_WIDTH) / 2;
    let desktop = image.pixel(2, 2);
    (0..below.width * 3)
        .filter(|x| image.pixel(*x, middle) != desktop)
        .count()
}

pub fn two_displays(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    tiled(shell, &nimble, 2)?;
    let away = Frame {
        x: 1400,
        y: 100,
        width: 500,
        height: 400,
    };
    shell.move_to(&title(2), away)?;
    let names = numbers(2);
    settled(shell, &names, "each window fills its own display", |now| {
        now[0].x < 1280 && now[0].width > 1200 && now[1].x >= 1280 && now[1].width > 1200
    })?;
    shell.focus(&names[1])?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("only the sent window is hidden", || {
        Ok(!shell.require(&names[0])?.hidden && shell.require(&names[1])?.hidden)
    })
    .map_err(|error| explain(shell, &error))
}

pub fn bar_reserves_space(
    shell: &dyn Shell,
    space_at_the_top: fn() -> Result<i64, String>,
) -> Result<(), String> {
    let nimble = Nimble::start_managed_with(BAR_ON)?;
    wait_until("the bar reserves space at the top", || {
        Ok((20..=80).contains(&space_at_the_top()?))
    })?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    let bar = i32::try_from(space_at_the_top()?).unwrap_or_default();
    settled(shell, &numbers(1), "the tile sits under the bar", |now| {
        now[0].y >= bar && now[0].width > 1200
    })?;
    nimble.stop()?;
    wait_until("the reserved space is given back", || {
        Ok(space_at_the_top()? == 0)
    })
}

pub fn tiles_again(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    tiled(shell, &nimble, 3)?;
    for number in 1..=3 {
        if !shell.floats(&title(number))? {
            return Err(format!("{} does not float while managed.", title(number)));
        }
    }
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the windows are hidden", || all_hidden(shell, &numbers(3)))?;
    nimble.cli(&["disable"])?;
    wait_until("turning management off tiles every window again", || {
        Ok((1..=3).all(|number| {
            !shell.floats(&title(number)).unwrap_or(true) && shell.marks(&title(number)) == Ok(0)
        }) && all_shown(shell, &numbers(3))?)
    })
    .map_err(|error| explain(shell, &error))?;
    nimble.cli(&["enable"])?;
    nimble.cli(&["workspace-switch", "1"])?;
    tiled(shell, &nimble, 3)?;
    nimble.cli(&["disable"])?;
    nimble.open_other_shell_app(shell)?;
    shell.float(OTHER_WINDOW)?;
    nimble.cli(&["enable"])?;
    wait_until("the floating app joins the layout", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 4)
    })
    .map_err(|error| explain(shell, &error))?;
    nimble.stop()?;
    wait_until("quitting gives each window back as it was", || {
        Ok(shell.floats(OTHER_WINDOW)?
            && (1..=3).all(|number| !shell.floats(&title(number)).unwrap_or(true))
            && shell.marks(OTHER_WINDOW)? == 0)
    })
    .map_err(|error| explain(shell, &error))
}

pub fn leader_menu(
    shell: &dyn Shell,
    capture: fn() -> Result<Image, String>,
    escape: fn() -> Result<(), String>,
) -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    let app = title(1);
    shell.move_to(
        &app,
        Frame {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        },
    )?;
    shell.focus(&app)?;
    let centre = || -> Result<Option<[u8; 3]>, String> { Ok(capture()?.pixel(640, 400)) };
    let mut closed = None;
    wait_until("the app is drawn and has finished fading in", || {
        let before = std::mem::replace(&mut closed, centre()?);
        std::thread::sleep(Duration::from_millis(200));
        Ok(before == closed
            && closed.is_some_and(|[red, green, blue]| {
                u16::from(red) + u16::from(green) + u16::from(blue) > 60
            }))
    })?;
    nimble.leader(json!({ "kind": "open", "leaderId": "main" }))?;
    wait_within(
        Duration::from_secs(20),
        "the menu shows in the middle of the display",
        || Ok(centre()? != closed),
    )?;
    wait_until("the menu closes on Escape", || {
        escape()?;
        std::thread::sleep(Duration::from_millis(200));
        let now = centre()?;
        if now == closed {
            Ok(true)
        } else {
            Err(format!("The middle is {now:?}, not {closed:?}."))
        }
    })?;
    wait_until("the app has focus again", || Ok(shell.focused()? == app))
}
