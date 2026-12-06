# Benches: design handoff

[Open the prototype](benches.html) · [Start in dark mode](benches.html?theme=dark) · [Workspaces design](README.md)

**A Workspace is where you work. A Bench is how you get set up.** Someone about to run a Bench needs to know two things: what will open, and what will move. Someone editing it should be able to answer those questions without running anything.

## The interaction to keep

- **Choose a recipe without launching it.** Keep selection and execution separate, even for a Bench that contains only a single command. Selecting another recipe should never run a command, switch the landing Workspace or open a URL.
- **One item, two views.** The display drawing answers “where?”; the numbered list answers “in what order?”. Selecting an app window or its list row should reveal the same item details. Folders, websites and commands belong in the sequence, not in invented window slots.
- **Put settings at the level they affect.** Change a window’s position in its details. Change where you finish in the Bench settings. A landing Workspace is not an instruction to move every window there.
- **Name the effect before the run.** Launch opens the recipe and applies its layout. Switch opens missing apps without rearranging existing windows; non-app items rerun only when configured. Rearrange works on open windows without launching more. Skipped, handed off and placed are different results. Stopping a run must not imply rollback.

## Try the second UX pass

1. Open **Coding** and select Zed on the map. Its row and details select together. Change its Workspace or fallback position; nothing runs. Use `⌥ ↑` or `⌥ ↓` on a row to change the opening order without dragging.
2. **Launch** Coding, then **Switch** to it. Compare which windows move and which items run again. Try the [unplugged display](benches.html?scenario=unplugged) to see a fallback without losing the saved position.
3. Select **Writing** and replace the missing app, or inspect the failed command in **Review**, fix its folder and run it again. The result names the item rather than asking you to fix the whole Bench.
4. In [First run](benches.html?scenario=first), create a Bench from open windows or start blank. Remove an item, then use **Undo** to put it back. Choose **Narrow** to try the same edits in the bottom details pane.

This pass puts all three run modes in sight, explains disabled actions, and keeps recovery beside the item that needs it. **Open in editor** and the links into Leader Cuts explain where they would go; they don’t open other apps. Refreshing or changing scenario resets the sample.

## Refinement: crowded Benches and panel widths

Fable rated the previous design **6.5/10** in a code-based usability review: about **8/10** for a small recipe, but **5/10** for a large one. The problems were concrete: a long list buried the map, overlapping windows hid one another, and run updates could interrupt an edit. This is the pre-refinement score, not a score from user testing. A second review rated the refined design **7/10**, or about 7.5 once its two layout defects were fixed (both are fixed here). It said reaching 8 needed a window map that grows with the window and keeps windows saved in different spots on a crowded display from covering each other. The map, list and narrow-screen changes below respond to that. A third review also rated it **7/10**: about 8 for the main path at 1440 px and wider, held back by a broken first-run screen, windows that shrank to slivers on a crowded display, and scrolling that hid rows under the sticky row. Those are fixed below, but a fourth review has not rated the result.

Try [Large Bench](benches.html?scenario=large): **Project studio** has 28 apps and five other items.

- **Arrangement first when there is something to place.** It sits below the run controls. Select its heading to fold it, or **Opening order ↓** to jump to the recipe. With no saved positions, the recipe leads and the map starts folded. Non-app items are never drawn as windows.
- **Overlapping windows stay reachable.** Identical saved positions show a count. The window-count button under a crowded display lists all its windows in the chosen Workspace layer. Select one to bring it forward. **Show in order** and **Show on map** reveal the same item without running anything.
- **Keep the centre usable.** Drag either divider; use arrow keys for 16 px steps, `Shift` for 48 px, `Home`/`End` for the limits or double-click for the default. Library: 248 px by default (212–400). Details: 352 px (300–560). The centre keeps at least 520 px, so not every maximum is available at once. **Library** and **Details** hide or restore each panel without forgetting its width during the session. At 1060 px or less the library becomes a strip and item details can expand vertically instead.
- **Find and move items without losing their order.** At nine items the list gains a search by name, kind or target. Results keep their original position numbers; clear the search before reordering. Add several apps at once, or move an item straight to the first or last position in Details.
- **A long run doesn’t take over the screen.** Progress and the current item stay visible in the run summary; step details expand on demand. Panel scrolling and typing in item details continue during a run. The library toggle carries the progress count even when the library is hidden.
- **A map drawn to scale that grows with the window.** Each display keeps its real proportions. Stacked above the list, the map fills the recipe's width but stays within about a fifth of the window's height, so the opening order starts on screen from 1280 × 800 up. When the recipe is at least 1100 px wide, for example with a panel hidden, the map and the list sit side by side: the map takes up to half the height and stays put while the list scrolls.
- **Overlapping windows stack like real ones.** A larger window sits behind. A window whose title bar would land on another's drops by one bar, so in the usual arrangements every name is readable. A window never shrinks below a title bar and some body. When more positions overlap than a display can show, hovering or focusing a window brings it forward. Windows saved in the same spot show a count; selecting the stack lists them. The caption under a crowded display lists every window on it, and the heading links to the apps without a saved place.
- **The name and run controls stay in view.** When the recipe is wide enough they share one row that stays put as you scroll; otherwise the run controls stay in view by themselves, including on a phone. Moving a row, **Show on map** and **Opening order ↓** scroll their target clear of that row. Search sits in the **What opens** heading, also matches a window's display and position, and `Esc` clears it. Each app row says where its window goes, and the bundle ID moves to Details.
- **See a position change where you make it.** An app's details open with its window: the display drawn small, with the window filled in and other windows saved there outlined. It updates as you pick a position, including in the narrow details sheet that covers the map.
- **Rename in place.** Hovering the name shows a pencil; on touch screens it is always visible. One click edits, and a double-click does the same while keeping the whole name selected. The field keeps the heading’s size and position, with **Save** and **Keep the old name** beside it. `Enter` saves, `Esc` cancels, and moving focus elsewhere saves. A blank or duplicate name keeps the field open with the reason.

## Carrying this into the app

The standalone prototype is a sample recipe on one Mac, not a new configuration format. Keep these cases when wiring it to the existing app:

| Existing capability | Where it belongs in this design |
| --- | --- |
| Windows, macOS and Linux targets for one item | Show this computer’s target first. Keep the other targets inside the item editor. An unavailable target gets a reason and a way to set it up, not a green tick. |
| Several saved display setups | Label the map with the setup it shows. Prefer the matching connected displays. A different setup is a preview, not a reason to overwrite its saved positions. |
| Several windows of one app | A map selection identifies a *placement*, including its window title; a list selection identifies the *item*. Keep title-specific placements rather than making duplicate apps. |
| Workspace assignments and excluded apps | Show a saved Workspace and fallback frame together. For an excluded app, keep its saved slot but say it won’t be positioned. Don’t draw it as successfully placed. |
| Linux on Wayland | Replace the placement editor with the optional compositor command and its limits. Never report a window position that Nimble can’t verify. Leave the opening sequence usable. |
| Leader Cuts, recent runs and config files | Keep key paths and activity with the Bench; keep **Open in editor** at library level. Link to the existing editors instead of making a second keybinding or TOML editor. |
| Save failures or recovered configuration | The sample resets on reload. In the app, bind save status to the actual write result, keep unsaved edits visible, and distinguish recovery from a successful save. |

The source of truth for these behaviours is the [Bench inspector](../../../../src/nimble/src/workspace/Inspector.tsx), its [window and key sections](../../../../src/nimble/src/workspace/Sections.tsx) and the [run results](../../../../src/nimble/src/workspace/run.ts).
