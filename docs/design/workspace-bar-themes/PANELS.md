# Workspace bar and panels: what must survive

Everything the Workspace bar and its panels show today, taken from the code on 14 December 2026. **A theme may restyle and rearrange all of this, but it may not drop any of it.** Every field, state, control, message and platform difference below must appear in each theme's prototype (with sample data), unless a line says it is unused.

Paths are relative to `src/nimble/src/bar/` (frontend) and `src/nimble/src-tauri/src/bar/` (Rust). Read the code when a line is unclear.

## 0. Bar-wide

### Capsules and default groups (`widgets.ts:12-21`)

| id | Label | Default group | On by default |
| --- | --- | --- | --- |
| `frontApp` | Front app | left | yes |
| `workspaces` | Workspaces | centre | yes |
| `cpu` | CPU | right | yes |
| `memory` | Memory | right | yes |
| `ai` | AI usage | left | no (turns on with the first account) |
| `battery` | Battery | right | yes |
| `volume` | Volume | right | yes |
| `clock` | Clock | right | yes |

- Windows never draws `ai`.
- A display can move capsules between zones (start, centre, end). Only Workspaces may sit in the centre.
- **Display awake cup**: a capsule added before Battery (else before Volume, else before Clock, else at the end) while the display is kept awake.

### Grouping (`capsules.ts`)

Kinds: app (frontApp), ai, system (cpu, memory), device (cup, battery, volume), clock. A theme decides how they join: `grouped` (same kind shares a pill), `separate`, `tray` (all in one), `tabs`. Workspaces always stand alone.

### Bar error (`BarFace.tsx:240-242`)

Warn icon plus error text with the full text as a tooltip; on a rail the text is hidden. It shows only while the Workspace that was current when it failed is still current. Messages include "Window management is off.", "Turn on the AI usage widget on the Workspace bar page first.", "The Workspace bar could not take the keyboard.", "Open the AI usage panel to refresh it.", "The Workspace bar can only turn display awake off."

### Narrow displays (< 1500 pt)

Memory is icon only, the clock has no date, the front app is icon only, slots and device text are smaller. The clock also drops its date on a Pill and on rails.

### Panels and sizes

Panels: Overview, CPU, Memory, AI usage, Battery, Sound, Clock. **There is no Front app panel and no Network panel.** Max widths: Overview 720, CPU 380, Memory 380, AI 400, Battery 340, Sound 320, Clock 312. Heights fit their content (Overview 64 + rows × 208, one or two display rows). Panel gap 6, shadow margin 24, screen-edge margin 10.

## 1. Workspaces capsule (`BarFace.tsx:130-213`, `WorkspaceButtons.tsx`, `workspaces.ts`)

- Data per Workspace: name, display, focused, showing, window count, position.
- Slot label: the name if it is all digits, otherwise its position.
- States: **Current** (preset marker: pill, ring, bar or dot, in ink or accent) — clicking it opens the Overview; **Showing on another display** (bordered); **Occupied** (dot); **Empty** (muted).
- Accessible label "Workspace {name}"; tooltip "Workspace {name} · Current on this display. | Showing on another display. {n} windows".
- **Overflow**: at most 10 slots; with more it shows 9 (current first, then showing elsewhere) plus a **`+N`** button ("N more Workspaces") that opens the Overview.
- **Window management off**: the numbers are replaced by a tiles-off icon, tooltip "Window management is off. Turn it on from Workspaces in Nimble." The Overview is not available.
- **Notch split**: on a notched top bar the slots split either side of the camera, ceil(n/2) on the left.
- Inside the Workspaces group: notch Bench progress (section 9), a fast-run rim flash, and the preset's switch "sweep".

## 2. Workspaces overview panel (`panels/Overview.tsx`, `overview.rs`)

- Opens from the current Workspace number or `+N`, and from the "Choose Workspace layout" shortcut (⌥⇧T / Alt+Shift+T), which focuses the layout buttons. Never opens on hover.
- Header **"Workspaces overview"**. States "Loading Workspaces…" and "No Workspaces".
- **Layout picker** (current Workspace only): group "Layout for {name}", toggle buttons **Tiles / Accordion / Scrolling / Zones**, a status line with the current layout (for Zones, the zone layout's name, or "Zones"), and **"Use default layout"** only when the Workspace overrides the default.
- **One section per display** (current display first) with its name as a heading and a row of Workspace cards.
- **Card**: a thumbnail drawing each window as a tile at its real position and size, coloured by app (6 tones), with the app name as a tooltip and its initials in the largest visible area; the Workspace name; "{n} windows"; badge **Current** or **Showing**; badge **Empty**; the switch shortcut as a key (`⌥1`). Click switches and closes.
- Keyboard: arrows move around the grid (layout row and each display row), Enter activates.

## 3. CPU (`system/SystemWidget.tsx`, `system/SystemPanel.tsx`)

**Capsule**: chip icon and a rolling-digit percentage, or "—". Aria "CPU: N%" / "CPU unavailable".

**Panel**
- Title "CPU", subtitle **"Last minute, every 2 s"**. Load chip **Normal load** (< 70%), **High load** (≥ 70%), **Very high load** (≥ 90%); hidden with no reading.
- Hero "N%" or "—"; "N cores" (or "Per-core load"); on macOS also "{P} performance · {E} efficiency".
- **History chart**: 30 samples over 60 s, area and line, grid at 100% and 50%, a dashed average line, a "peak N%" label, axis "1 min ago … now · average N%". Inspectable by hover and as a focusable slider (arrows, Home, End) with a readout "N s ago: N%"; "No samples yet" when empty.
- **Per-core bars**, one per core, "Core N: N%"; cores above 60% highlighted; on macOS grouped **Performance** and **Efficiency**.
- **Top apps by CPU**: up to 10 rows with rank, app tile with initials, name, a bar relative to the top app, "N.N%". Empty states "Measuring app CPU use…" and "No active apps".
- Footer button **"Open {monitor} ↗"** ("Activity Monitor" on macOS, "Task Manager" on Windows, "System Monitor", "Task Manager", "Mission Center" or "Resources" on Linux, hidden if none); failure "Couldn't open {monitor}."
- A reading expires after 4 s and shows "—".

## 4. Memory

**Capsule**: memory icon and "N%" used, or "—"; icon only on narrow displays.

**Panel**
- Title "Memory", subtitle **"Used out of installed"**. Pressure chip **Normal pressure / Pressure warning / Critical pressure**, or **Pressure unavailable** on macOS; hidden on Windows and Linux.
- Hero "N.N GB" used and "of N GB" (or "Installed memory unavailable"); a swap line **"Swap"** (Windows: **"Page file"**) "N.N of N GB" — always on macOS, elsewhere only with swap.
- **Stacked track**: macOS Apps / Wired / Compressed / Cached files; elsewhere one used bar. **Breakdown list** on macOS with each in GB.
- **History chart** in GB: one top grid line at the installed size, a "now" dot, a peak label, no average line.
- **Top apps by memory**: up to 10 rows, "N.N GB". Empty states "Measuring app memory…" and "No apps using memory".
- Same monitor footer as CPU.

## 5. Battery (`device/DeviceWidget.tsx`, `device/DevicePanel.tsx`)

**Capsule**: battery glyph filled to the level and "N%". States: **Charging** (bolt, green), **Full or plugged in** (green), **Low** (≤ 20% discharging, red), **On battery**. Hidden without a battery.

**Panel**
- Title "Battery"; subtitle "Battery" or "Power adapter". Chip **Fully charged / Plugged in** (macOS: **On power**) **/ Charging / Low battery / On battery**.
- Card with a big "N%" (red when low), a status line and a gauge; "No battery" without one.
- Status line (macOS): "Charging · about 1 h 20 min until full", "Charging · estimating time", "On battery · about 5 h 20 min left", "On battery · estimating time", "Fully charged", "On power · not charging". Windows and Linux without an estimate: "Charging", "On battery", "Plugged in · not charging".
- **Last 12 hours**: 24 bars of 30 min, each charging (green), low (red), on battery, or no data; key Charging / On battery; axis "12 h ago · 6 h · Now".
- **Health** (each only when known): Maximum capacity "N%" with a mini bar, Cycle count, Condition "Normal" / "Service recommended" (macOS only), Temperature "N °C" (macOS, Linux UPower).
- **Display awake note**: cup icon, "Keeping the display awake for {duration}", and on macOS "{shortcut} stops".

## 6. Volume and Sound

**Capsule**: speaker icon (with waves, or an X when muted) and "N%" or "—"; muted shows only by the icon today.

**Panel "Sound"**
- Subtitle: the output name, "Output name unavailable" or "No sound output".
- Row: a mute button (tooltip "Mute"/"Unmute"), a 0–100 slider (dimmed when muted; focused when the panel opens), "N%".
- Errors as an alert: "There is no default sound output.", "The default sound output has changed.", "This output has no volume control.", "Could not change volume for this output.", "The sound service refused the request." (Linux).
- **Output** picker with two or more outputs: one button per output with a glyph from its name (headphones, display, laptop speakers, generic), the name and a check on the current one.
- Some outputs set their volume on the device itself.

## 7. Clock and calendar

**Capsule**: "Mon 14 Dec" and the system time; date hidden on narrow displays, rails and Pill. On a rail the time stacks hours over minutes, AM/PM on the minutes line.

**Panel**
- Visually hidden title "Clock".
- **Today**: big time, "Monday 14 December", "Week 51".
- **Month header**: "December 2026", **Today** (disabled on the current month), **Previous month**, **Next month**.
- **Grid**: a "Wk" ISO-week column plus two-letter weekdays, always 6 weeks, **weeks start on Monday**, days outside the month dimmed, today marked. The calendar must page through real months (not stop at a fixed date).
- "Clock unavailable" when there is no clock. No events, alarms or time zones.

## 8. AI usage (macOS and Linux only)

**Capsule** — two modes the user chooses:
- **By provider** (default): one item per account, a provider mark (Claude, Codex, Copilot, Antigravity; others a letter monogram) and "N%" left, or "—". Stale items fade.
- **Lowest balance**: a 16 px ring of the lowest percentage left and "N%", or "AI —". Amber below 30%, red below 10%. Stale: faded with a dashed arc.
- An item shows the shortest limit (such as the 5-hour session) unless another limit has already reached 0.
- Aria "AI usage: 42% left (Claude 5-hour), 20 min old".

**Panel "AI usage"**
- Subtitle "Checked just now" / "Checked 12 min ago" / "Checked at an unknown time". **Refresh** button ("Checking…" while running), present when any account exists.
- Column headings: Limit · meter · Left · Resets in.
- **Per account section**: provider mark, account name ("Codex · alex@… · Plus"), plan chip ("Individual Pro"), **Stale** badge (checked time as tooltip), Codex only "2 resets available" / "No resets".
- **Limit rows**: name ("Session 5 h", "Weekly", "Weekly · Sonnet", "Weekly · OAuth apps", "Premium interactions", "Completions · Unlimited"), a meter toned ok / warn / bad, a **pace marker** (where even use until the reset would be), "N% left", reset "now", "42 min", "2 h 10 min", "3 d 4 h". Aria "…: N% left, N% behind pace". Antigravity has group headings between rows.
- "No reading. {message}". A note with the message, plus "Next check at 10:52." while waiting. Refresh errors as an alert.
- **Not configured**: "Add accounts to check on the Workspace bar page." (link), plus on Linux " Nimble uses your sign-ins on this computer."
- Messages: "Install Claude Code to check limits.", "Sign in with Claude Code to check limits.", **"Claude is limiting usage checks, so Nimble is waiting."** (429; back-off 10, 20, then 30 min), "Claude returned HTTP 500.", "The Claude check timed out.", "Could not check Claude limits.", "Claude returned no limits for this account.", "Could not read the Claude usage response.", "Codex sign-in was cancelled.", "Reconnect Work on the Workspace bar page to check limits."
- Stale: older than 15 min or the last check failed. Opening the panel starts a check when one is due.
- **Computed but never shown today**: a warning such as "Behind pace · runs out at 16:40" (`format.ts` `warningText`). Showing it well is a welcome improvement.

**Settings side (Configure…, not in the bar)**: Show By provider / Lowest balance, Check every (1, 2, 5, 10, 15, 30 min), accounts with "Needs sign-in" / "Paused", Reconnect, Configure (name, Check usage switch, "Sign-in expired", connection details, Remove with Undo), Add account (Codex: "Sign in with browser" / "Use an existing profile"). The owner's in-progress accounts prototype is at `/Volumes/data/dev/nimble/feature-ai-usage-provider-dialog/docs/design/ai-usage-accounts/index.html` (read only).

## 9. Front app

App icon (generic fallback) and name; icon only on narrow displays and rails (name as tooltip). **Not interactive, no panel.** Hidden when nothing is in front; while Nimble is in front it keeps the previous app.

## 10. Display awake cup

Cup icon in the signal colour (amber). Aria "Let the display sleep"; tooltip "Display is kept awake. Click to let it sleep." Click stops it. Errors such as "This desktop has no service for keeping the display awake."

## 11. Bench progress (in the notch sleeve, or floating)

- Data: Bench name, colour (1–6), glyph (ring, square, tri, diamond, bars, cross), mode (Launch, → Switch, Rearrange), state (running, cancelling, finished, cancelled), settled / total, failed, unplaced, unavailable, layout issue, current item and kind (app, command, URL, folder), landing Workspace.
- **Ears**: Bench plate (colour and glyph), name, mode; right ear "settled / total".
- **Chin**: icon tile (current app or kind glyph; at the end check, warn or X), title and subtitle: running "Opening app…", "Running command…", "Opening URL…", "Opening folder…", "Placing window…"; "Finishing current step…"; "Cancelled" "3 of 5 settled"; problems "2 problems", "1 unavailable", "1 window unplaced", "Layout incomplete"; success "Switched to Writing", "Writing arranged", "Writing is ready" with "5 settled · Workspace 2".
- Right side: a progress ring with "N%" that becomes a check on a clean finish, or **"Details ↗"** after a problem.
- Timing: runs under 300 ms only flash the rim; the result stays 1.55 s (4.2 s with errors); hover keeps it open. Hidden while a panel is open and on rails.

## 12. Layout-change notice

- Shown when a Workspace changes layout. Styles: **drop** (a mini three-window glyph morphs from the old layout to the new one beside its name; Zones adds the zone layout name), **in the bar** (the same in a row replacing the numbers), **all** (all four layouts with a sliding marker on the new one). Stays 0.5–5 s (default 1.2 s).
- Shapes chosen from the notch: hang, stem, slab, row. Not on rails; held back while a panel is open.

## 13. Opening and closing panels

- CPU, Memory, AI, Battery, Sound and Clock open from their capsules; the Overview from the current Workspace or `+N`.
- **Hover** opens readings after 140 ms (60 ms between readings) and closes 280 ms after the pointer leaves (not while over the panel); a click pins it. Clicking the same capsule again closes it. **Esc** closes and returns focus; clicking outside closes.
- Focus: CPU, Memory and AI focus their title; Sound focuses its slider.
- **Anchoring**: centred on the capsule or trigger and kept on screen; a **bottom bar opens upward**; **side bars open sideways**, top-aligned to the trigger; notch layouts centre on the bar.
- Keyboard in the bar: ⌥B / Alt+B enters, arrows move between Workspaces, Tab reaches readings, Enter or Space activates, Home and End jump.

## 14. Edges and the notch

- **Notch**: bar height is at least the notch height; Workspaces sit in a sleeve split around the camera; a preset's centre zone moves to the ends on a notched top edge. A bar never draws a notch on a display without one.
- **Notch tab** (Nimble down a side): a tab at the top holds Workspaces, Bench and notices; the capsules run down the side.
- **Rails**: every capsule becomes about 36 px square with its icon over its value (10–11 px text); the clock stacks; the front app is icon only; the error text is hidden; no Bench and no layout notices.

## 15. Not in the bar today

No network, Wi-Fi, Bluetooth, brightness, media or notifications; no Front app panel; no Quit app action. External actions are only Open {monitor} ↗, the Workspace bar page link (AI), Details ↗ (Bench) and stopping display awake.
