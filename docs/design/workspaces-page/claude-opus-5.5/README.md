# Workspaces page: Claude Opus 5.5 study

Open [index.html](index.html). The strip above the app switches theme and scenario. Claude Opus 5.5 built the prototype, but its run ended (no API credit) before it wrote this file. The coordinating agent, also Opus 5.5, wrote it from the finished prototype and fixed two clipped elements.

## The idea

Everything you can set has its own page, and the list on the left is the only navigation. There is no settings pane on the right. The list is sorted by what a change affects: **Desktop** shows the displays as they are, **Workspaces** holds one page for each Workspace, and **Everywhere** holds the settings every Workspace shares. The desktop map is a page you visit, not a backdrop. Other pages use the full width and show a preview only when it answers a question.

## Structure

| Page | Affects | Layout |
| --- | --- | --- |
| **Desktop** | Shows state | The map at full size. Under each display: its layout, gaps and bar as chips that say **Own**, **Default** or **Shared**, then its Workspaces. Drag a Workspace to another display to move it. |
| A Workspace | Only that Workspace | Left: a picture of it on its display, and its colour. Right: display, layout, keys and links. Below: what runs when you switch to it and leave it. |
| **Layout and spacing** | Two columns: **Everywhere** and **Each display** | Default layout, spacing with a live diagram, zones and animation on the left. One card per display on the right, with its own layout and gaps. |
| **Workspace bar** | Every display, then one card per display | The bar at real size across the top, then the switch, looks, layout changes, displays and AI usage. |
| **Focus highlight** | Every window | Large preview that stays in view, with presets, shape, colour, effects and when it shows beside it. |
| **Keys** | Everywhere | Two columns: Workspaces and stepping, then windows. No map. |
| **App rules** | Every Workspace | A list with a filter, and the overlay app beside it. No map. |
| **Events** | Everywhere | Two commands side by side, then links to Workspaces with their own actions. No map. |

**Scope.** A tag beside each title says what the page changes (**Everywhere**, **Every display**, **Only Dev**). Layout also says what it inherits and who ignores it: "Not used by LG UltraFine (Zones), HISENSE (Tiles) and Main (Accordion): they set their own."

**Problems** show as an amber dot and a short line on the list entry ("2 keys conflict", "1 failed", "Waiting for Dell U2723QE"), and next to the setting with its fix.

## Dialogs

| Dialog | Why |
| --- | --- |
| **Edit look** | About 45 visual settings. The bar stays at the top at real size while you change grouped fields in two columns, with a section list on the left. |
| **Readings on** a display | A short ordered list for one display, with that display's bar above it. |
| **Edit zones** | The existing editor, drawn as a still. Keeps its draft and **Apply**. |
| **New Workspace**, **Rename**, **Remove**, **Add rule**, **Suggested keys**, **Restore positions**, **Forget display**, AI account | Short tasks with an end. |

The focus highlight, spacing and a Workspace stay as pages: each has room for its preview beside its settings, so a dialog would only add a step.

## What replaced the bottom panel

Nothing. The map takes the space. Each display's facts sit directly under its drawing.

## Removed

The right-hand pane, **Next actions**, **Now**, **Worth a look**, **On the map**, **Changes save to your configuration**, **Workspace keys** above the map, the guidance line under each title, the three extra New Workspace buttons, the second Theme and bar switch, the "Using layouts" and "Floating windows" help cards, and the "no names yet" nudge. **Saved** in the corner replaces "Changes save as you go."

## Addresses

Pages: `#desktop`, `#workspace-main`, `#workspace-dev` (and the other Workspaces), `#layout`, `#bar`, `#focus`, `#keys`, `#rules`, `#events`.
Dialogs: `#bar-look`, `#readings`, `#zones`, `#new-workspace`, `#rename-dev`, `#remove-dev`, `#add-rule`, `#suggested-keys`, `#restore`.
Add `?scenario=three`, `problems`, `paused` or `first`, and `&theme=light`.

## Weakest parts

- With one display, **Desktop** is a very large drawing of mostly empty windows, and there is little to do there.
- **Layout and spacing** is still the longest page. It is far shorter than today's, but animation sits below the fold.
- A display has no page. Its settings are cards on **Layout and spacing** and **Workspace bar**, so "everything about this monitor" is in two places.
- At the 480 × 360 minimum, **Edit look** leaves almost no room for its fields below the preview.

## Not drawn

**Match digit keys to the order** (shown today only after a reorder), **Open configuration**, **Show setup guide**, the overlay app picker's list, app rule release states, Wayland and Windows notes, and reconnecting an AI account. A build must keep them: the first belongs on **Keys**, the next two in **More** beside **Pause**.

## Coverage

| Today | Where it is now | Where it goes |
| --- | --- | --- |
| Pause, resume, turn on or off, restore positions, bring windows back | Management strip | Same strip, on one line |
| New Workspace | **New**, map **+**, Next actions, right pane | **+** beside **Workspaces** |
| Reorder Workspaces | Left list, **More** | Same |
| Move a Workspace to a display | Drag on the map, Workspace pane | Drag on **Desktop**, or the Workspace's page |
| Switch to, rename, move, remove | Workspace pane | Head of the Workspace's page |
| Preferred display, shows on | Workspace pane | Workspace's page, **Display** |
| Workspace layout, zones, layout on one display | Workspace pane and zone editor | Workspace's page, **Layout** |
| Colour | Workspace pane | Workspace's page |
| Actions on switch and leave | Workspace pane | Workspace's page, full width |
| Number keys, links, Benches, ID | Workspace pane | Workspace's page, **Keys and links** |
| Default layout | Layout and spacing pane | **Layout and spacing**, **Everywhere** |
| A display's layout and zones | Display pane and layout pane | **Layout and spacing**, **Each display** |
| Gaps between and around, accordion offset, preview | Layout and spacing pane | **Layout and spacing**, **Spacing** |
| A display's gaps | Spacing and the layout pane | **Layout and spacing**, **Each display** |
| Saved zone layouts, **Use for…**, delete, hold while dragging | Layout and spacing pane | **Layout and spacing**, **Zones** |
| Animate retiling, duration, easing | Layout and spacing pane | **Layout and spacing**, **Animation** |
| Bar on or off | Bar pane, display pane, Edit look | **Workspace bar**, one switch |
| Look, theme, current marker, numbers' place | Bar pane, numbers pane, Edit look | Pick a look on **Workspace bar**; change it in **Edit look** |
| All look fields; duplicate, rename, delete | Edit look | **Edit look** |
| Layout change notice | Bar pane | **Workspace bar**, **Layout changes** |
| Bar layout and readings for a display | Bar, display and reading panes, dialog | **Workspace bar**, **Each display**, then **Readings…** |
| AI usage display, interval, accounts | Inside Edit look | **Workspace bar**, **AI usage** |
| Focus highlight: all settings and presets | Focus highlight pane | **Focus highlight** |
| Switch, send, previous, next, back, at the ends | Keys pane | **Keys**, left column |
| Window keys | Keys pane | **Keys**, right column |
| Suggested keys, clear keys | Keys pane | **Keys**, page head and **Windows** |
| Rules: add, filter, change, remove | App rules pane | **App rules** |
| Overlay app | App rules pane | **App rules**, beside the list |
| Event commands, variables, run now, clear, last result | Events pane | **Events** |
| Disconnected display, what is kept, forget | Map menu and pane | A dashed display on **Desktop** |
