//! The Scrolling case every system runs: four real windows in one strip.

use std::time::{Duration, Instant};

use crate::{
    session::{Frame, Nimble, settled, title, wait_until},
    system::System,
};

/// Longer than the manager's regular check of every second.
const HELD: Duration = Duration::from_millis(1400);
/// Nimble's answer when focus is already at the end of the strip.
const STRIP_END: &str = "No tiled window in that direction.";
/// The most the gap beside the centred window adds, on a scaled display.
const MOST_GAP: i32 = 30;

pub struct Strip<'a> {
    pub system: &'a System,
    /// The part of the display windows can use.
    pub area: Frame,
    /// The test windows, from the start of the strip to its end.
    pub order: Vec<usize>,
    /// The percentage of the display each side window shows.
    pub amount: i32,
    pub tolerance: u32,
}

fn right(frame: Frame) -> i32 {
    frame.x + frame.width
}

impl Strip<'_> {
    fn frames(&self) -> Result<Vec<Frame>, String> {
        self.order
            .iter()
            .map(|&number| {
                self.system
                    .frame(&title(number))?
                    .ok_or_else(|| format!("{} is gone.", title(number)))
            })
            .collect()
    }

    /// Checks the strip sits around the window at `centre`: that one in the
    /// middle of the display and in front, the one before it tucked under it
    /// from the display's left edge, the one after it running off the right
    /// edge, and the rest behind it.
    pub fn around(&self, centre: usize) -> Result<Vec<Frame>, String> {
        let frames = self.frames()?;
        let (area, main) = (self.area, frames[centre]);
        let slack = self.tolerance as i32;
        let fail = |index: usize, problem: &str| {
            Err(format!(
                "{} {problem}. Display: {area:?}. Strip {:?}: {frames:?}.",
                title(self.order[index]),
                self.order
            ))
        };
        let beside = main.x - area.x;
        if beside.abs_diff(right(area) - right(main)) > self.tolerance {
            return fail(centre, "is off the middle of the display");
        }
        let gap = beside - area.width * self.amount / 100;
        if !(-slack..=MOST_GAP).contains(&gap) {
            return fail(centre, "leaves the wrong amount of room at its sides");
        }
        let names: Vec<String> = self.order.iter().map(|&number| title(number)).collect();
        let stacking: Vec<String> = self
            .system
            .stacking()?
            .into_iter()
            .filter(|name| names.contains(name))
            .collect();
        for (index, frame) in frames.iter().copied().enumerate() {
            if !stacking.contains(&names[index]) {
                return fail(index, "is hidden");
            }
            if frame.y.abs_diff(main.y) > self.tolerance
                || frame.height.abs_diff(main.height) > self.tolerance
            {
                return fail(index, "is out of line with the centred window");
            }
            let placed = if index == centre {
                true
            } else if index + 1 == centre {
                (frame.x - area.x).abs() <= MOST_GAP
                    && right(frame) >= main.x - slack
                    && right(frame) <= right(main) + slack
            } else if index == centre + 1 {
                (0..=MOST_GAP).contains(&(frame.x - right(main) + slack))
                    && right(frame) > right(area)
                    && frame.width.abs_diff(main.width) <= self.tolerance
            } else {
                frame.x >= main.x - slack && right(frame) <= right(main) + slack
            };
            if !placed {
                return fail(index, "is in the wrong place");
            }
        }
        if stacking.first() != Some(&names[centre]) {
            return fail(centre, &format!("is not in front of {stacking:?}"));
        }
        Ok(frames)
    }

    pub fn expect(&self, centre: usize, what: &str) -> Result<Vec<Frame>, String> {
        settled(what, || {
            let frames = self.around(centre)?;
            let focused = self.system.focused()?;
            if focused == title(self.order[centre]) {
                Ok(Some(frames))
            } else {
                Err(format!("{focused:?} has focus."))
            }
        })
    }

    fn near(&self, now: &[Frame], before: &[Frame]) -> bool {
        now.iter()
            .zip(before)
            .all(|(now, before)| now.near(*before, self.tolerance))
    }

    fn expect_same(&self, centre: usize, before: &[Frame], what: &str) -> Result<(), String> {
        let now = self.expect(centre, what)?;
        if self.near(&now, before) {
            Ok(())
        } else {
            Err(format!(
                "{what}, but the windows moved: {before:?} became {now:?}."
            ))
        }
    }

    /// Presses a side window where it shows and holds the button down. The
    /// strip must stay put until the button is up.
    fn click_side(&self, index: usize, point: (i32, i32)) -> Result<(), String> {
        let name = title(self.order[index]);
        let before = self.frames()?;
        self.system.press(point)?;
        let held = wait_until(&format!("pressing {name} gives it focus"), || {
            Ok(self.system.focused()? == name)
        })
        .and_then(|()| {
            let started = Instant::now();
            while started.elapsed() < HELD {
                let now = self.frames()?;
                if !self.near(&now, &before) {
                    return Err(format!(
                        "The strip moved while the button was down on {name}: {before:?} became {now:?}."
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(())
        });
        self.system.lift(point)?;
        held
    }
}

fn focused_window(system: &System) -> Result<usize, String> {
    let name = system.focused()?;
    (1..=4)
        .find(|&number| title(number) == name)
        .ok_or_else(|| format!("{name:?} has focus, not a test window."))
}

fn current(system: &System) -> Result<usize, String> {
    let mut found = 0;
    wait_until("a test window has focus", || {
        found = focused_window(system)?;
        Ok(true)
    })?;
    Ok(found)
}

/// Moves focus one window along the strip and gives the window it reaches,
/// or nothing when Nimble says the strip ends there.
fn step(system: &System, nimble: &Nimble, direction: &str) -> Result<Option<usize>, String> {
    let before = current(system)?;
    let answer = nimble.cli(&["focus", direction]);
    if matches!(&answer, Err(error) if error.contains(STRIP_END)) {
        return Ok(None);
    }
    let mut reached = before;
    wait_until(&format!("focus moves {direction}"), || {
        reached = focused_window(system)?;
        match &answer {
            _ if reached != before => Ok(true),
            Ok(_) => Ok(false),
            Err(error) => Err(error.clone()),
        }
    })?;
    Ok(Some(reached))
}

pub fn scroll(system: &System, nimble: &Nimble, direction: &str) -> Result<usize, String> {
    step(system, nimble, direction)?.ok_or_else(|| format!("The strip ends to the {direction}."))
}

/// Waits until the window in front is the one Nimble centred, and no other
/// test window has focus, then gives that window focus.
pub fn focus_centred(system: &System, area: Frame, tolerance: u32) -> Result<(), String> {
    let names: Vec<String> = (1..=4).map(title).collect();
    let front = settled("the window in front is centred", || {
        let stacking = system.stacking()?;
        let shown: Vec<&String> = stacking
            .iter()
            .filter(|name| names.contains(name))
            .collect();
        let [front, _, _, _] = shown[..] else {
            return Err(format!("Only {shown:?} are on screen."));
        };
        let frame = system
            .frame(front)?
            .ok_or_else(|| format!("{front} is gone."))?;
        if (frame.x - area.x).abs_diff(right(area) - right(frame)) > tolerance {
            return Err(format!("{front} is in front at {frame:?}."));
        }
        let focused = system.focused()?;
        if focused != *front && names.contains(&focused) {
            return Err(format!("{front} is in front, but {focused} has focus."));
        }
        Ok(Some((front.clone(), frame)))
    })?
    .0;
    if system.focused()? == front {
        Ok(())
    } else {
        system.focus(&front)
    }
}

/// Windows join the strip in the order the system lists them, so the order
/// is read by moving focus from one end to the other.
pub fn strip_order(system: &System, nimble: &Nimble) -> Result<Vec<usize>, String> {
    for _ in 0..4 {
        if step(system, nimble, "left")?.is_none() {
            break;
        }
    }
    let mut order = vec![current(system)?];
    while let Some(next) = step(system, nimble, "right")? {
        order.push(next);
        if order.len() > 4 {
            break;
        }
    }
    let mut listed = order.clone();
    listed.sort_unstable();
    if listed == [1, 2, 3, 4] {
        Ok(order)
    } else {
        Err(format!("Focusing right went through windows {order:?}."))
    }
}

pub fn manages_four(nimble: &Nimble) -> Result<(), String> {
    wait_until("Nimble manages the four windows", || {
        let status = nimble.cli(&["status"])?;
        Ok(status["workspaceMode"] == "isolated" && status["tiledWindows"] == 4)
    })
}

/// Scrolls through the four open test windows by command and by click,
/// changes how much the side windows show, switches Workspace and back, and
/// restarts Nimble. `hidden` says whether a switch hid a window.
pub fn four_windows(
    system: &System,
    mut nimble: Nimble,
    tolerance: u32,
    hidden: impl Fn(&str) -> Result<bool, String>,
) -> Result<(), String> {
    manages_four(&nimble)?;
    let area = nimble.work_area()?;
    focus_centred(system, area, tolerance)?;
    let mut strip = Strip {
        system,
        area,
        order: strip_order(system, &nimble)?,
        amount: 12,
        tolerance,
    };
    strip.expect(3, "the last window is centred")?;
    scroll(system, &nimble, "left")?;
    strip.expect(2, "focusing left scrolls back")?;
    scroll(system, &nimble, "left")?;
    let frames = strip.expect(1, "focusing left scrolls back again")?;
    #[cfg(target_os = "macos")]
    system.capture_to(&crate::session::report_folder().join("scrolling-four-windows.png"))?;

    let middle = area.y + area.height / 2;
    strip.click_side(2, ((frames[2].x + right(area)) / 2, middle))?;
    let frames = strip.expect(2, "a click centres the next window")?;
    strip.click_side(1, ((frames[1].x + frames[2].x) / 2, middle))?;
    strip.expect(1, "a click centres the window before")?;

    nimble.save_scrolling_amount(18)?;
    strip.amount = 18;
    let frames = strip.expect(1, "a larger amount shows more of the side windows")?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1's windows are hidden", || {
        for &number in &strip.order {
            if !hidden(&title(number))? {
                return Ok(false);
            }
        }
        Ok(true)
    })?;
    nimble.cli(&["workspace-switch", "1"])?;
    strip.expect_same(1, &frames, "switching back shows the strip")?;
    #[cfg(not(target_os = "macos"))]
    wait_until("switching back highlights the centred window", || {
        crate::cases::highlighted(system, frames[1])
    })?;

    let home = nimble.home().to_owned();
    nimble.stop()?;
    let nimble = Nimble::start_in(home)?;
    wait_until("Nimble answers again", || {
        Ok(nimble.cli(&["status"])?["host"] == "running")
    })?;
    nimble.cli(&["enable"])?;
    manages_four(&nimble)?;
    strip.expect_same(1, &frames, "a restart keeps the strip")?;
    scroll(system, &nimble, "right")?;
    strip.expect(2, "the windows keep their order after a restart")?;
    Ok(())
}
