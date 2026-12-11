# Workspaces page UX study — Gemini 4 Neon

## The idea

Replace the fixed three-column layout (narrow left rail + always-on desktop map + cramped right inspector + duplicate **Next actions** strip) with a **two-column workspace shell** that gives each destination the space its content actually needs. Spatial views (**Your desktop**, one **Display**, one **Workspace**) keep the interactive desktop map on top and repurpose the bottom space into a structured **contextual scope deck**. Non-spatial settings (**Layout and spacing**, **Workspace bar**, **Focus highlight**, **Keys**, **App rules**, **Events**) drop the map completely and expand into full-width, multi-column layouts. Dense visual editors (**Edit look**, **Display readings**, **Zone editor**) open in wide studio dialogs with a sticky live preview above grouped controls.

## Page structure & scope clarity

- **One left navigation, one home per setting:**
  - **Your desktop** (overview map + live connected/disconnected displays).
  - **Workspaces** (single **New** button, draggable/keyboard-reorderable list with status & switch keycaps).
  - **Settings** (six non-overlapping homes: **Layout & spacing**, **Workspace bar**, **Focus highlight**, **Keys**, **App rules**, **Events**). Clicking parts of the desktop map (display bezel, bar, numbers, readings, focused window) still jumps straight to their home.
- **Explicit scope & inheritance:** Every view header carries a scope pill (`Global defaults`, `All displays`, `One display`, `One Workspace`, `This Mac`). Displays and Workspaces show an interactive inheritance trail (`Global: Tiles → LG UltraFine: Zones → Follows display layout`) and per-card `Inherits` / `Override` badges so you always know what a change affects.
- **Responsive layout:** At `2000 × 1262` spatial views use a resizable vertical split; at `≤ 760 px` tall (`1200 × 640`, `700 × 640`) they flow smoothly without crushing the map; at `≤ 860 px` wide the left nav folds into a `58 px` icon + plate rail.

## What opens in a dialog — and why

| Editor | Form | Why |
| --- | --- | --- |
| **Edit bar look** (`#bar-look`) | Wide studio dialog | 46 visual properties across 6 tabs (`Layout`, `Notch & Workspaces`, `Glass`, `Shape`, `Type`, `Motion`) with a sticky live bar preview (`Test switch`, light/dark wallpaper) — would drown the bar page if inline. |
| **Display readings** (`#bar-readings/<id>`) | Focused studio dialog | Per-display bar layout and all 8 widgets (toggle + reorder) beneath a live preview of that display's bar, reachable from `#bar`, `#display/<id>`, or clicking a reading on the map. |
| **Zone editor** (`#zones`) | Wide studio dialog | Keeps the draft + **Apply** / **Cancel** workflow with Undo and generous canvas room. |
| **New / Rename / Remove Workspace**, **Add rule**, **Suggested keys**, **Add / Configure AI account**, **Confirmations** | Focused dialogs | Transactional creation, search, or destructive confirmations. AI account dialogs open directly from `#bar` (top-level), never nested inside **Edit look**. |
| **Focus highlight**, **Layout & spacing**, **Keys**, **App rules**, **Events** | Full-width pages | Each is a primary nav destination whose controls fit cleanly in 1–2 screens side by side with live previews where relevant, avoiding an extra click into a dialog. |

## What replaced the bottom panel

**Next actions** is removed. On spatial views (**Your desktop**, **Display**, **Workspace**), the area beneath the desktop map becomes the **Contextual Scope Deck** (separated by a drag-resize handle on tall windows):
- On **Your desktop**: real problem banners (only when something is actually broken) plus a live **Connected displays** deck (active Workspace, layout + inheritance, spacing, bar layout) and disconnected display cards.
- On **One display**: a 3-column deck for that display's layout/zones, spacing override, and bar/Workspaces.
- On **One Workspace**: a 3-column deck for display/colour/keys, layout override, and enter/leave actions.

On non-spatial pages (**Keys**, **Layout & spacing**, **Workspace bar**, **Focus highlight**, **App rules**, **Events**), there is no map and no bottom panel.

## What was removed

- **Next actions** bottom navigation strip (duplicated the left nav).
- **Worth a look** card (and the non-problem "Workspaces 3, 4, 5 and 6 have no names yet" notice). Real issues now sit on the affected item (nav badge, inline banner, red keycap, failed hook output).
- **On the map**, **Using layouts**, and **Changes save to your configuration / New Workspace** help cards, plus repetitive prose subtitles.
- **Workspace keys** popover above the map, `+` buttons under every display shelf, and duplicate bar on/off, theme, and number-marker controls.

## Weakest part of the design

On a **single display** at `2000 × 1262` (`#desktop`), the bottom deck holds only one display card when there are no problems, leaving open horizontal whitespace below it compared with **Three displays**. A tighter summary row or an optional live window list per Workspace could fill that space better without reintroducing help cards.

## Addresses

- `#desktop` — Your desktop overview (`?scenario=one|three|problems|paused|first-run&theme=dark|light`)
- `#display/retina`, `#display/lg`, `#display/hisense` — One display selected on the map
- `#disconnected` — Disconnected displays
- `#workspace/main`, `#workspace/dev`, `#workspace/4` — One Workspace selected on the map
- `#layout` — Layout and spacing page
- `#bar` — Workspace bar page
- `#bar-look` (`#bar-look/notch`, `#bar-look/glass`) — Edit bar look studio dialog
- `#bar-readings/retina` — Display readings studio dialog
- `#focus` — Focus highlight studio page
- `#keys` — Keys page · `#keys-suggest` — Suggested keys dialog
- `#rules` — App rules page · `#add-rule` — Add rule dialog
- `#events` — Events page
- `#zones` — Zone editor dialog · `#new-workspace` — New Workspace dialog

## Coverage table

| Control today | Where it is today | Where it goes |
| --- | --- | --- |
| Toolbar (`Workspaces`, `Benches`, `Leader Cuts`, Leaders, Settings, Version) | Top toolbar | Kept unchanged in top toolbar |
| Management strip (`Pause`/`Resume`/`Turn on`/`Recover`, `More`: Turn off, Restore positions…, Bring all windows back, Open configuration) | Above Workspace shell | Kept in top strip; conflict notice links to `#keys` |
| Workspaces list (drag reorder, `⌥↑`/`⌥↓`, status, switch keycap) | Left rail | Left rail under **Workspaces** |
| New Workspace (`New`, shelf `+`, Next actions, right card) | 4 places | One **New** button in left rail (+ First run empty state) → `#new-workspace` |
| Desktop map (displays, bar, numbers, readings, windows, draggable Workspace chips) | Always visible middle column | Spatial views only (`#desktop`, `#display/*`, `#workspace/*`); direct-manipulation clicks jump to homes |
| Disconnected displays & Forget… | Map `...` menu + Worth a look | `#desktop` disconnected strip + `#disconnected` view + confirmation dialog |
| Display layout, zones, Edit on display, display gaps, display bar layout & readings | Display pane + separate Window-click Layout pane | Merged into one `#display/<id>` 3-column deck |
| Workspace rename, switch to, reorder, remove, preferred display, colour, layout, zones, quick digit keys, enter/leave actions, Bench links | Narrow right Workspace inspector | `#workspace/<name>` 3-column deck + Rename/Remove dialogs |
| Default layout, default zones, saved custom zone layouts, zone drag modifier | Right pane (`Layout and spacing`) | `#layout` top-left card + `#zones` draft dialog |
| Retiling animation (toggle, duration, easing) & floating windows count | Right pane (`Layout and spacing`) | `#layout` top-right cards |
| Spacing preview (display, layout, Accordion front window), Accordion offset, Between windows, Around the edge, Each display gaps | Right pane (`Spacing`, 3,000 px scroll) | `#layout` side-by-side Spacing studio card + full-width **Each display** rows |
| Show Workspace bar switch, macOS menu bar auto-hide notice | 3 places (`Bar` pane, `Edit look`, Display pane) | One master switch + notice at top of `#bar` (in left nav) |
| Bar look preset (select, duplicate, rename, delete) & all 46 look fields (Theme, Capsules, Notch & Workspaces, Glass, Shape, Type, Motion) | Split across Bar pane, Numbers pane & 1-column `Edit look` dialog | Preset summary on `#bar` + wide `#bar-look` studio dialog with sticky live preview & 6 tabs |
| Layout change notice (toggle, Style, Stays for) | Bar right pane | `#bar` left column |
| Per-display bar layout & all 8 readings (toggle + reorder) | Bar pane / Display pane / Reading pane | `#bar` right column + `#bar-readings/<id>` dialog with live bar preview |
| AI usage (display mode, check interval, accounts, add/configure/remove) | Buried at bottom of `Edit look` dialog (nested dialogs) | `#bar` right column + top-level Add/Configure account dialogs |
| Focus highlight (toggle, preview + Move focus, 6 presets + saved + Save as preset, Shape, Colour, Effects, When it shows) | Narrow right Focus pane | `#focus` full-width 2-column studio page (sticky preview + presets left, 4 groups right) |
| Workspace keys, Step through Workspaces (`At the ends`), Suggested keys, Match digits, Clear Workspace keys, Directional grid, all 15 Window/Bar/Display keys | Narrow right Keys pane (1,900 px) + Map popover | `#keys` full-width 2-column page + `#keys-suggest` dialog |
| Overlay app, filter/search rules, inline rule editor & bundle IDs, Add rule dialog | Narrow right App rules pane | `#rules` full-width page + `#add-rule` 2-step dialog |
| Event hooks (Workspace changed, Focus changed, variable chips, Run now, Clear, error output) & Workspace actions list | Narrow right Events pane | `#events` full-width 2-column page + Workspace actions grid |
