# Scrolling layout

A fourth layout beside Tiles, Accordion and Zones. The focused window sits in the centre of the display. Its neighbours wait on each side, and moving focus scrolls them into the centre.

Open [index.html](index.html) in a browser to try how it behaves. Its settings cards are only for trying values: [the Workspaces page](#on-the-workspaces-page) shows where they go. Every value is a fixture; nothing reads the machine. It covers four display shapes, a second display beside the first, and today's layouts with the same windows for comparison.

## How it behaves

- Windows sit in one ordered strip. **Focus left** and **Focus right** move along it, and the focused window is always centred. A portrait display scrolls up and down, the way Accordion already follows the longer side.
- Both side windows show their left side, where most apps keep their title, sidebar and the start of each line. The left one tucks behind the main window; the right one runs off the right edge.
- The side windows keep the main window's size, so scrolling moves windows without resizing them. Apps don't redraw their content on every step.
- The main area can hold one window or several in zones. The whole group scrolls together.
- Clicking a side window centres it once the mouse button is up.
- **Grow** makes the main area 50 points longer along the strip, the step Nimble uses today, taking it evenly from both sides. **Shrink** does the opposite. Each side stays between 0 and 40%. The change belongs to that Workspace, survives a restart like resized tiles, and leaves the saved amount alone. **Even out sizes** goes back to the saved amount. (The prototype moves in steps of 2% and changes the display's amount, to keep it simple.)

## Settings

| Setting | Values | Default | Scope |
| --- | --- | --- | --- |
| Show on each side | 0 to 40% of the display, or left and right separately | 12% | Everywhere, or per display |
| Side windows | Show their left side, Run off the edge, Fit the space | Show their left side | Everywhere |
| With a display on the right | Narrow it, Tuck it behind | Narrow it | Everywhere |
| Zones in the main area | One window, Top and bottom, Halves, Main and two | One window | Everywhere |
| Gaps | Side by side, stacked, around the edge | Nimble's shared gaps | Everywhere, or per display, as today |
| First and last window | Leave space, Wrap around | Leave space | Everywhere |
| Only one window | Keep centred, Fill the display | Keep centred | Everywhere |
| Animate scrolling | On or off, 0 to 500 ms | On, 220 ms | Everywhere |
| Include in `⌥ T` | A checkbox each for Tiles, Accordion, Scrolling and Zones; one always stays on | All on | Everywhere |

A percentage suits a laptop and an ultrawide better than points would. `[[tiling.workspaces.named]] layout = "scrolling"` gives one Workspace the layout, as for the others.

A display's own amount is `scrolling = { peek = 18 }`, or `{ peek = { left = 12, right = 25 } }`, in its `[[tiling.displays]]` entry. On a portrait display `left` is above and `right` is below.

`cycleLayouts` says which layouts are included, not their order, which is always Tiles, Accordion, Scrolling, Zones. An empty list or an unknown name is a configuration problem, like any other bad value in `[tiling]`.

## On the Workspaces page

#312 rebuilds the Workspaces page so that each setting has one home, sorted by what it affects. [This copy of its design](../workspaces-page/combined/index.html) has Scrolling added. Open it at `#layout`, `#scrolling`, `#display-lg` and `#workspace-main`, each followed by `?scenario=three`.

| Page | What Scrolling adds |
| --- | --- |
| **Layout and spacing** | Scrolling in the **Default layout** picker, with **Include when you cycle layouts** under it. A **Scrolling** card that sums up the settings in one line and opens **Edit scrolling**. **Animate scrolling** and its duration in **Animation**, sharing **Easing**, which shows while either animation is on. Scrolling in the **Spacing** preview. |
| **Edit scrolling** | A large dialog like **Edit look**: a live preview above the fields, saving as you go. The preview shows one display, another on the right, or only one window, and **Next window** scrolls it. At 480 × 360 the whole dialog scrolls. |
| **Displays** | Scrolling in **Layout**, and **Side windows** under it when that display uses Scrolling or has its own amount. Grey numbers are the default; clearing one goes back to it. A portrait display says **Above** and **Below**. |
| A Workspace | Scrolling in **Layout** and in its trail. Nothing else, because no Scrolling setting is saved for one Workspace. |
| The map | The focused window in the centre, with its neighbours where Nimble puts them. Clicking a window still selects its display. |
| **Workspace bar** | The layout change style **All three** becomes **All layouts** and shows all four. |
| **Keys** | **Cycle Workspace layout** and **Choose Workspace layout** stop naming three layouts. |

Displays with their own amount are listed under **Displays and Workspaces with their own**, and **Edit scrolling** links to each.

Scrolling has no gaps of its own, and nothing is set in two places.

## The hard part: windows past the edge

niri draws every window itself, so it can clip a strip at the edge of a display. Nimble moves other apps' windows, so whatever leaves one display can show up on the next.

Other tools hit this limit:

- [PaperWM.spoon](https://github.com/mogenson/PaperWM.spoon#limitations) says macOS won't move a window fully off-screen, and tells users to arrange their displays vertically.
- [Paneru](https://github.com/karinushka/paneru) says macOS relocates a window to another display when it goes too far off-screen, and keeps a 5 px sliver in view.
- [komorebi](https://komorebi.lgug2z.com/guides/known-issues/) limits its Scrolling layout on Windows to a single monitor.

Nimble can avoid asking users to rearrange displays with three rules:

1. **Only the right side ever leaves the display, and only when no display is there.** `clear_of_others` in `tiling/isolation.rs` already answers that for a frame. The left window tucks, so a display on the left never matters. (**Run off the edge** sends the left window past the edge too. With a display on the left it tucks instead.)
2. **Windows further along wait exactly behind the main window.** They have the same frame, so nothing shows and nothing has to be fully off-screen. A translucent main window would show them, as it does in Accordion today.
3. **Nothing goes above the top of the display.** macOS keeps title bars below the menu bar, so on a portrait display the window above always tucks. You see the top of both side windows.

### A display on the right

The right window can't run off the edge, and tucking it would show its right side. So it narrows to the space instead, and you see all of it. This resizes a window twice as it passes through, once on the way in and once on the way out.

Apps have a smallest width, often around 400 pt. On a wide display 15 to 20% is enough room. On a laptop 12% is about 200 pt, which isn't. Then the window goes as narrow as the app allows, stays against the right edge, and the rest of it sits behind the main window. Users can show more on the right to fit all of it.

A portrait display scrolls up and down, so there the display that matters is the one below. **Narrow it** then shortens the window below to its space, or to the app's smallest height, and **Tuck it behind** tucks it. The prototypes don't draw this.

There may be a better answer on macOS. With **Displays have separate Spaces** on, macOS draws a window on one display only. If a narrowed window has more than half its width on this display, its left side could stay in view and macOS would cut off the rest. This is untested and needs two displays, so the first version leaves it out. Windows and X11 draw a window across displays, so they keep the rule above.

## Where it goes in the code

Line numbers are from `dd8002bc`, before #312, which changes the Workspaces page and not the engine.

| Part | Change |
| --- | --- |
| `tiling/tree.rs:72` | Add `Mode::Scrolling`. Each child of the root is one group: a window, or a `Container` for zones. **Join**, **Balance** and dragging keep working inside a group. |
| New `tiling/scrolling.rs` | The frame maths as a pure function of area, gaps, strip, focus, settings and neighbouring displays, with property tests. |
| `tiling/mod.rs:1069`, `:2887`, `:2971` | Lay out again when focus moves. Today that is gated on `has_accordion()`. |
| `tiling/mod.rs:1188` | `fit_minimum` pulls every frame back inside the display. Skip that for side windows. |
| `tiling/mod.rs:757` | `screen_for` takes a window's display from its centre, and a side window's centre is off the display. Use the display of its strip while it sits where Nimble put it. |
| `manager/desks.rs:243`, `:709`, `:814`, `manager/mod.rs:1638`, `tiling/isolation.rs:513` | The same centre-point assumption: new-window membership, Workspace raise order, display changes, opening an app and recovery. |
| `tiling/mod.rs:1231` | Leave windows waiting behind the main one out of drag targets. |
| `tiling/actions.rs:252`, `tiling/mod.rs:1842` | `cycle-layout` gains Scrolling and skips the layouts left out of the cycle. `toggle-layout` leaves it alone, as it does Zones. |
| `tiling/rules.rs` | A `[tiling.scrolling]` table and a per-display `scrolling` override, plus the JSON schema. |
| `workspace/profiles.rs:72` | Benches can ask for `"scrolling"`. |
| Frontend | The pages in [On the Workspaces page](#on-the-workspaces-page), as #312 leaves them, and the bar's layout picker, Overview and layout notice. |
| Docs | `layouts.mdx`, `config-files.mdx`, `workspace-shortcuts.mdx`, the landing demo and the README. |

`Support.animation` is false on Windows and X11, so scrolling jumps there at first. Nimble doesn't manage windows on Wayland, so the layout isn't available there.

Scrolling runs on every focus change. Windows whose frame hasn't changed aren't moved, so one step should move about four windows however long the strip is. It needs its own benchmark in `benches/performance.rs`.

## Order of work

1. **Check real desktops early.** One window partly off the right edge on macOS, Windows and X11. Beside another display, the tests use simulated displays until two are connected. Keeping the left side of a window in view there on macOS is a later improvement.
2. **Engine and config.** Frame maths, the display-ownership fixes, focus, move, join, resize and restart, with desktop tests on all three systems.
3. **Settings, bar and docs.** On the page #312 builds, so this issue starts after it merges.
4. **Later.** Trackpad and wheel scrolling, which needs a new input hook on each system, animation on Windows and X11, and the zone editor's saved layouts in the main area.

Steps 1 to 3 ship together, because every merge to `main` reaches users.

## Decisions

1. **Zones** split the main area, as in this prototype.
2. **`⌥ T`** goes through Tiles, Accordion, Scrolling and Zones. Each layout can be left out of the cycle. From a layout that is left out, it goes to the next one that isn't.
3. **Scrolling animates by default**, at 220 ms, with its own switch.
4. **Settings follow #312**: one home for each, and a dialog where a page has no room.
