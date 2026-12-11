# Workspaces page: combined design, with Scrolling

> This copy, on `feature/scrolling-layout`, adds the [Scrolling layout](../../scrolling-layout/README.md) to the design built in #312. Its first commit is that design unchanged, so the diff after it is what Scrolling adds to the page.

Open [index.html](index.html). The strip above the app switches theme and scenario. It starts from the [Claude Opus 5.5 study](../claude-opus-5.5/README.md) and takes the compact map with settings under it, the one-screen Workspace and the inheritance trail from the [Gemini 4 Neon study](../gemini-4-neon/README.md). See the [brief](../brief.md) for the problem.

## The idea

The list on the left is the only navigation, and it is sorted by what a change affects: **Displays**, then **Workspaces**, then **Everywhere**. Each setting has one home. The map appears only on **Displays** and on a Workspace, where place matters, with the settings for the selected thing directly under it. Every other page uses the full width.

## Structure

| Page | Affects | What is there |
| --- | --- | --- |
| **Displays** | Only the selected display | Map, then **Layout**, **Gaps** and **Workspace bar** (bar layout and readings) for that display. The focused display is selected to begin with, so with one display its settings are already showing. |
| A Workspace | Only that Workspace | The same map with its display lit, then **Display, colour and keys**, **Layout**, and what runs when you switch to it and leave it. |
| **Layout and spacing** | The default for everything | Default layout, zones, spacing, animation, and a list of the displays and Workspaces with their own. |
| **Workspace bar** | Every display | Preview, on switch, look, layout changes, AI usage, and a list that opens each display's readings. |
| **Focus highlight**, **Keys**, **App rules**, **Events** | Everywhere | Full-width pages with no map. |

**Rules the design follows**

- Selecting on the map never leaves the subject: a display opens that display, a Workspace chip opens that Workspace. It never switches Workspaces or moves windows.
- The map is the same size in the same place on **Displays** and on a Workspace, so moving between them changes only what is lit.
- A default is the first choice in every picker: **Use the default · Tiles**, **Follow LG UltraFine · Zones**. The trail (**Default Tiles › LG UltraFine Zones › Dev Follows**) appears only when one level overrides another.
- Grey gap numbers are the default. Typing one gives the display its own.
- A problem shows as an amber dot and a line on its list entry, and beside the setting with its fix.

## Dialogs

**Edit look** (about 45 fields, with the bar at real size above them), **Edit zones** (the existing editor, drawn as a still), **New Workspace**, **Rename**, **Remove**, **Add rule**, **Suggested keys**, **Restore positions**, **Forget display** and the AI account dialogs. Readings no longer need one: they are a short list on the display.

## Addresses

`#displays`, `#display-builtin`, `#display-lg`, `#display-hisense`, `#display-dell` (Problems), `#workspace-main`, `#workspace-dev`, `#workspace-w3` to `#workspace-w6`, `#layout`, `#bar`, `#focus`, `#keys`, `#rules`, `#events`, `#bar-look`, `#scrolling`, `#zones`, `#new-workspace`, `#rename-dev`, `#remove-dev`, `#add-rule`, `#suggested-keys`, `#restore`.
Add `?scenario=three`, `problems`, `paused` or `first`, and `&theme=light`.

## Removed

The right-hand pane, **Next actions** and its resize handle, **Now**, **Worth a look**, **On the map**, **Changes save to your configuration**, **Workspace keys** above the map, three of the four New Workspace buttons, the repeated bar switch and theme, the guidance line under each title, and the "Using layouts" and "Floating windows" help cards.

## Open points

- A display's layout and the default layout are on different pages. Each links to the other's place, but that is one more step than having both on one page.
- The map is no longer resizable.
- In a window under 760 points tall, the list shows one line for each entry and keeps the second line only for warnings.
- Not drawn, and needed in the build: the rule release states, Wayland, Windows and Linux notes, reconnecting an AI account, and **Edit on** a display.

## Coverage

| Today | Where it is now | Where it goes |
| --- | --- | --- |
| Pause, resume, turn on or off, restore, bring windows back, open configuration, setup guide | Management strip | Same strip. The guide opens on **Displays**. |
| New Workspace | **New**, map **+**, Next actions, right pane | **+** beside **Workspaces**, and the first-run card |
| Reorder Workspaces | Left list, **More** | Same |
| Move a Workspace to a display | Drag on the map, Workspace pane | Drag on the map, or **Preferred display** |
| Switch to, rename, move, remove | Workspace pane | Head of the Workspace's page |
| Preferred display, colour, number keys, links, Benches, ID | Workspace pane | Workspace: **Display, colour and keys** |
| Workspace layout, zones, layout on one display | Workspace pane and zone editor | Workspace: **Layout** |
| Actions on switch and leave | Workspace pane | Workspace: right column |
| Default layout, zones, saved layouts, **Use for…**, hold while dragging | Layout and spacing pane | **Layout and spacing** |
| Gaps, accordion offset, spacing preview, animation | Layout and spacing pane | **Layout and spacing** |
| A display's layout and zones | Display pane and layout pane | **Displays**: **Layout** |
| A display's gaps | Spacing and the layout pane | **Displays**: **Gaps** |
| A display's bar layout, readings and their order | Bar, display and reading panes, dialog | **Displays**: **Workspace bar** |
| Bar on or off | Bar pane, display pane, Edit look | **Workspace bar**, one switch |
| Look, theme, current marker, numbers' place, all look fields, duplicate, rename, delete | Bar and numbers panes, Edit look | Choose on **Workspace bar**, change in **Edit look** |
| Layout change notice, AI usage | Bar pane, Edit look | **Workspace bar** |
| Focus highlight: all settings and presets | Focus highlight pane | **Focus highlight** |
| Workspace keys, stepping, window keys, suggested, match digits, clear | Keys pane | **Keys** |
| Rules and overlay app | App rules pane | **App rules** |
| Event commands, variables, run now, clear, last result | Events pane | **Events** |
| Disconnected displays, what is kept, forget | Map menu and pane | **Displays**: select the dashed display |
