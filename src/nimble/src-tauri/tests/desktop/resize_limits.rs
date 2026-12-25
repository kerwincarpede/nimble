use crate::{
    session::{Frame, Nimble, TestWindows, settled, title, wait_until},
    system::System,
};

const TOLERANCE: u32 = 2;
const GRABBED_AT: (i32, i32) = (60, 60);
const INSIDE: (i32, i32) = (40, 30);
const PAST: [(i32, i32); 3] = [(150, 100), (220, 150), (300, 200)];

pub fn float_rule() -> String {
    format!(
        "[[rules]]\ntitleRegex = \"^{}$\"\nmanage = \"float\"\n",
        title(2)
    )
}

fn far_corner(frame: Frame) -> (i32, i32) {
    (frame.x + frame.width, frame.y + frame.height)
}

fn at_rest(system: &System, what: &str) -> Result<Frame, String> {
    settled(what, || system.frame(&title(2)))
}

pub fn far_edges_stay(
    system: &System,
    nimble: &Nimble,
    windows: &TestWindows,
) -> Result<(), String> {
    windows.tell("open-limited")?;
    wait_until("the window with a smallest size opens", || {
        Ok(system.frame(&title(2))?.is_some())
    })?;
    nimble.keeps_tiling(1)?;
    system.focus(&title(2))?;
    let start = at_rest(system, "the floating window is at rest")?;
    let grabbed = (start.x + GRABBED_AT.0, start.y + GRABBED_AT.1);
    let to = |(dx, dy): (i32, i32)| (grabbed.0 + dx, grabbed.1 + dy);
    let path = [&[INSIDE][..], &PAST, &[INSIDE, (0, 0)]].concat();
    let mut smallest = None;

    system.resize_with_move_key(
        grabbed,
        &path.iter().copied().map(to).collect::<Vec<_>>(),
        |step| {
            let by = path[step];
            let now = at_rest(system, &format!("the window follows the pointer by {by:?}"))?;
            let ((right, bottom), (far, low)) = (far_corner(now), far_corner(start));
            if right.abs_diff(far) > TOLERANCE || bottom.abs_diff(low) > TOLERANCE {
                return Err(format!(
                    "Resizing by {by:?} moved the far edges: {start:?} became {now:?}."
                ));
            }
            if PAST.contains(&by) {
                let first = *smallest.get_or_insert(now);
                if !now.near(first, TOLERANCE) || now.width >= start.width - INSIDE.0 {
                    return Err(format!(
                        "The window did not stop at its smallest size: {first:?} became {now:?}."
                    ));
                }
                return Ok(());
            }
            let asked = Frame {
                x: start.x + by.0,
                y: start.y + by.1,
                width: start.width - by.0,
                height: start.height - by.1,
            };
            if now.near(asked, TOLERANCE) {
                Ok(())
            } else {
                Err(format!("Asked for {asked:?} and got {now:?}."))
            }
        },
    )?;

    let released = at_rest(system, "the window stays put once let go")?;
    if released.near(start, TOLERANCE) {
        Ok(())
    } else {
        Err(format!("Letting go moved {start:?} to {released:?}."))
    }
}
