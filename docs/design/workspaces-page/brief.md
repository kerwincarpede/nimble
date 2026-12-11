# Brief: a clearer Workspaces page

Two designers work on this brief separately: Gemini 4 Neon and Claude Opus 5.5. Each makes one working prototype. The owner will compare them and pick, or combine parts. Take a position and make it good; don't hedge with several weak options.

## What the owner said

> This layout is decent from a UX perspective, but it's not great. The essential controls and settings are only in the right side panel, and because there are a lot of settings there, it can be confusing for users: where they are, what they're configuring and where to find settings.
>
> I want to improve this UX to be clear, concise, and remove unnecessary duplication, as well as help content like **Worth a look** and the **Changes save to your configuration / New Workspace** card. The bottom panel also has duplicate navigation, and I think we need to use that space for something else rather than repeating the menu items that are in the left nav.
>
> We don't need to show the desktop (monitor) view for all of the pages. Events, Keys and so on probably don't need it.
>
> The UX could also improve by putting some of the editors in dialogs, where we can use much more window space and lay out the controls in a much clearer way.

## What is wrong today

Measured from the app and its code. Screenshots of every pane are in `.playwright-mcp/current/` at the worktree root (not committed). Panes are drawn at full height there, so a tall image is a long scroll.

1. **Everything is edited in one narrow column.** The map takes about half the window on every selection, and every control goes in the pane on the right, about 500 px wide. At 1600 px wide, **Layout and spacing** is over 3,000 px tall (`04`), **Keys** is about 1,900 px (`03`) and a Workspace about 1,400 px (`02`), all beside a map that is mostly empty space.
2. **The map does not help with Keys, App rules or Events**, but it stays.
3. **The same destinations repeat.** Keys, Layout and spacing, Focus highlight, App rules and Events are in the left list and again in **Next actions**. Keys is also **Workspace keys** above the map. New Workspace has four buttons: **New**, **+** under the display, a **Next actions** card and the card in the right pane. Workspaces are listed on the left, under the display and in **Now**.
4. **The Workspace bar has no entry in the left list.** You reach it only by clicking the drawing or a **Next actions** card.
5. **One idea has several homes.** Layout is set in four scopes (the default, a display, a Workspace, a Workspace on one display), in three panes that look alike and are all titled **Default Layout**. The bar's theme is in the pane and again in **Edit look**. The bar's on switch is in three places.
6. **Scope is hard to see.** A pane rarely says clearly whether a change affects everything, one display or one Workspace.
7. **Help text stands in for clarity.** **On the map**, **Using layouts**, **Changes save to your configuration**, a guidance line under every title, and a paragraph under many controls.
8. **Dialogs are small and stacked as one column.** **Edit look** (`09`) puts about 45 bar fields in one list that hides the bar it changes.

## What the design must do

- **One home for each setting, and one navigation.** Each destination appears once. Include the Workspace bar. Clicking a part of the map may still take you to that part's home, because that is direct manipulation and not a second menu.
- **Show where you are and what you are changing.** At any moment someone can answer: which page is this, does this change everything, one display or one Workspace, and what does this display or Workspace inherit?
- **Give each page the layout its content needs.** Show the desktop map only where place matters. Keys, App rules and Events use the full width.
- **Use dialogs for dense, visual or focused editing**, with room for a live preview beside grouped controls. Decide which editors deserve one (for example the bar's look, readings, the focus highlight, layout and spacing, a Workspace) and which are better as a page, and say why. Simple switches and pickers stay in the page. Never open a dialog from a dialog, except a small confirmation.
- **Remove the help cards and Next actions.** Where a problem is real (an Event failed, keys conflict, a Workspace is waiting for a disconnected display), show it on the thing that has the problem, with its fix. "Workspaces 3, 4, 5 and 6 have no names yet" is not a problem. Keep explanations only where a label cannot carry the meaning.
- **Earn the bottom space or remove it.** If something goes under the map, it must be useful, must relate to what is shown, and must not be navigation.
- **Keep every capability.** Nothing is lost; it may move, merge or become progressive. Changes still save as you go, and the zone editor keeps its draft with **Apply**.
- **Stay Nimble.** Follow `docs/standards/design.md` and `docs/standards/writing.md` (plain words, British spelling). Same toolbar, tokens, type and shape. This is a restructure, not a rebrand.

Keep: the toolbar (**Workspaces**, **Benches**, **Leader Cuts**), the management state with **Pause**, resume and recovery, drag to reorder Workspaces, dragging a Workspace to another display, and the existing zone editor dialog (a still of it is enough).

## What to read

- `docs/standards/design.md`, `docs/standards/writing.md`.
- `src/nimble/src/live-workspaces/`: `WorkspacesPage.tsx`, `WorkspaceInspector.tsx`, `WorkspaceActions.tsx`, `KeysSetup.tsx`, `LayoutSetup.tsx`, `SpacingSetup.tsx`, `AppRules.tsx`, `AddRuleDialog.tsx`, `EventsSetup.tsx`, `ManagementStrip.tsx`, `WorkspaceDialog.tsx`, and `map/` (`Panes.tsx`, `BarFocusPanes.tsx`, `DesktopMap.tsx`, `MapActions.tsx`, `DesktopSummary.tsx`, `DisplayGaps.tsx`, `NotConnected.tsx`, `WorkspaceKeys.tsx`).
- `src/nimble/src/focus/FocusSettings.tsx`, `src/nimble/src/bar/BarSettingsSection.tsx`, `BarPresetEditor.tsx`, `preset.ts`, `widgets.ts`.

`docs/design/customise/final/` is the design that led to today's page. Read it for the reasoning only if you need it; the owner has now lived with it and wants to move on from parts of it.

## What to deliver

In your own folder, `docs/design/workspaces-page/<your folder>/`:

1. **`index.html`**, with `study.css` and `study.js` beside it: one working page, not a set of stills. Plain HTML, CSS and JavaScript, no build and no network. Link `../shared/nimble.css`, which holds the app's real styles and fonts, and reuse its classes (`.btn`, `.ws-row`, `.kc`, `.dlg`, `.set-row`, `.map-*` and so on). It must work from `file://`, so use classic scripts, not modules or `fetch`.
2. **`README.md`**, at most about 150 lines: the idea in a paragraph, the page structure, what opens in a dialog and why, what replaced the bottom panel, what was removed, the weakest part of your design, and a **coverage table** with one row for each control that exists today, where it is now and where it goes.

The prototype must:

- Have every destination in the navigation fully drawn with real controls from the code, including the long ones: all window keys on **Keys**, all the bar look fields, all the focus highlight settings, the per-display gaps. No "coming soon" and no dead buttons on main paths.
- Respond: navigation, selection, switches, pickers, sliders, dialogs opening and closing (`Esc`, focus moves in and returns), keys being recorded (a fake capture is fine), reordering, and previews that change with their controls.
- Have a thin strip above the app frame, clearly outside it, to switch **theme** (dark first, then light) and **scenario**: **One display** (the owner's setup), **Three displays** (one portrait, two with their own layout), **Problems** (an Event failed, two keys conflict, a Workspace waiting for an unplugged display), **Paused**, and **First run** (no Workspaces).
- Open a page or dialog from the address, such as `#keys` or `#bar-look`, so reviewers can link to it. List the addresses in the README.
- Work at 2000 × 1262 (the owner's window), 1200 × 640 (the default window) and 700 × 640 (narrow). Minimum is 480 × 360. No sideways scrolling and nothing cut off.
- Work from the keyboard with visible focus, and respect reduced motion.

### Sample data

**One display:** Built-in Retina Display, 2056 × 1291, main, notched. Six Workspaces: Main (focused, four windows, accordion), Dev, 3, 4, 5, 6. Keys `⌥1` to `⌥6` switch. Version 0.61.2, Edge. Leaders: Right ⌘ and Hyper. No app rules, no events, 32 keys set. In **Three displays**, add LG UltraFine (zones) and HISENSE (portrait, tiles with its own gaps), and spread the Workspaces across them. Add a few app rules, one event and actions on Dev so those pages are seen with content.

## Check your own work

Look at it in a browser before you finish, at all three sizes, in both themes, on every page and dialog, and fix what looks wrong. Chrome is at `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`. `playwright-core` is installed at the path given in your task. Save screenshots in `.playwright-mcp/<your folder>/` at the worktree root. Check that the console has no errors.

## How it will be judged

1. Can someone new find a setting on the first try, and say what it will affect?
2. Is it calmer and shorter than today, with nothing repeated and nothing lost?
3. Does each page and dialog use its space well at the owner's window size, and still work at 1200 × 640?
4. Does it look and feel like Nimble, finished rather than sketched?
5. Could it be built from the current React components in sensible steps?
