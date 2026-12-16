# Orchid: fidelity review of the real build, round 2

Fable, 17 December 2026, on commit `0a46fa84`. The real build is judged against the approved prototype (`index.html` in this folder), `BRIEF.md`, `PANELS.md` and `docs/standards/design.md`. Scores were formed before round 1's review was opened.

**Verdict: faithful, and shippable.** The real build draws the same bar, rails, notch split, panels, states, Bench card and layout notices as the prototype, and nothing in `PANELS.md` is missing. Six of round 1's eight findings are resolved, one is partly resolved and one is kept on purpose. What holds four scores at 9.0 is small: figure colours that sit in the same hues as the state colours, light-mode `bad` that turns to ink under protanopia where no icon backs it up, and a handful of finish details.

## How it was checked

- Real build, `.playwright-mcp/orchid-final/`: all 16 bare edge frames at 2x; all 160 edge and panel frames in contact sheets and eight at full size; all 20 `p-`, all 44 `q-`, all 34 capsule-state `s-` frames, 24 of the 48 Bench frames (every state on an external top bar, at the notch and on a bottom bar) and 9 of the 18 notice frames at full size; all 120 palette frames in sheets, with the bar, CPU and AI usage panels cropped at full size for every palette and mode.
- Real app, `.playwright-mcp/orchid-linux/`: all 14 top-level frames.
- Prototype: 24 frames captured with Playwright from `http://127.0.0.1:5288` (edges, panels, states, Bench, palettes and wallpapers sheets, and the live desktop on six edge, display and panel combinations, dark and light).
- Contrast was measured from pixels in the real frames. Colour-blind separation is ΔE76 in Lab after a Machado protanopia or deuteranopia transform of the palette tokens, the same method as round 1.
- Not checked: hover, pinning, Esc, keyboard movement, focus rings, the chart's inspect readout, calendar paging and motion. Stills cannot show them.

## Scores

| Category | Score | What keeps it there |
| --- | --- | --- |
| Visual appeal | 9.5 | Nitpicks only. |
| Polish | 9.0 | Findings 3, 4, 5 and 6. |
| Cohesiveness | 9.5 | Nitpicks only. |
| Cleanliness | 9.0 | Finding 1. |
| Usability | 9.0 | Findings 1 and 2. |
| Ease of use | 9.5 | Nitpicks only; interaction not exercised. |
| Palettes | 9.0 | Findings 1, 2 and 7. |

Lowest score 9.0. Fixing findings 1 and 2 lifts Cleanliness, Usability and Palettes to 9.5; fixing 3 to 6 lifts Polish.

## What became of round 1's findings

| # | Round 1 finding | Now | Proof |
| --- | --- | --- | --- |
| 1 | Bar error clipped to "Window mana…" beside the notch | **Resolved.** The full message shows and the readings drop to icons to make room. | `s-dark-error-mac.png`, `s-light-error-mac.png` |
| 2 | Critical CPU and memory look like normal | **Resolved.** The hero figure and the capsule take `warn` at High load and Pressure warning, and `bad` with a triangle at Very high load and Critical pressure. | `q-dark-cpuHigh.png`, `q-light-cpuCritical.png`, `q-dark-memWarn.png`, `q-light-memCritical.png` |
| 3 | Overview thumbnails and stale meters under 3:1 | **Resolved.** Tiles now carry an outline at 4.1:1 in light and 4.6:1 in dark (the fill is still 1.5:1 and 1.9:1, which the outline covers). Stale meters are full-strength stripes at 3.9:1 in light; the stale ring is 3.4:1. | `p-light-overview.png`, `p-dark-overview.png`, `p-light-aiUsage.png`, `edge-top-external-light.png` |
| 4 | State colours too close to accents in Eucalyptus and Marigold | **Partly resolved.** `bad` against `accent2` is now ΔE 42 and 50 in Eucalyptus and 43 and 29 in Marigold (was 16 to 25). Marigold's `warn` against its honey `accent` is still ΔE 34 in dark, and in light 38, falling to 12 under deuteranopia (was 7). See finding 7. | `palette-eucalyptus-dark-aiUsage.png`, `palette-marigold-dark-cpu.png`, `palette-marigold-light-cpu.png` |
| 5 | Waiting account's figure sits 1.5 px high | **Resolved.** "58%" shares the row's baseline and the clock badge is centred after it. | `q-dark-aiError.png`, `q-light-aiError.png` |
| 6 | Front app cut to "Gh…" with 13 Workspaces | **Resolved.** The icon shows alone. | `s-dark-overflow.png`, `s-light-overflow.png` |
| 7 | Empty Overview is a 720 px slab | **Kept on purpose.** The app shows loading only for an instant, so the full width avoids a jump. Accepted; not counted against any score. | `q-dark-overviewLoading.png`, `q-dark-overviewEmpty.png` |
| 8 | One Linux frame disagreed with the rest | **Resolved.** The retaken frames show the Workspace numbers and a peach Today marker. | `orchid-linux/left-dark.png`, `orchid-linux/left-dark-clock.png` |

## Differences from the prototype

| # | Difference | Proof | Verdict |
| --- | --- | --- | --- |
| 1 | The real bar has Network, Bluetooth and Teams capsules in the readings island. The prototype's live bar and edge sheets have none, though its panel sheet has all three panels. | `edge-top-external-dark.png` against the prototype's live desktop | Fine. The prototype bar is no longer the reference for that island: regenerate it. |
| 2 | Network panel: Download and Upload read "—" in every real frame, 4.2 MB/s and 310 KB/s in the prototype. | `p-dark-network.png`, `p-light-network.png` | Recorded data, but the filled state was never shown in the real build. Finding 5. |
| 3 | On a MacBook with the bar down a side, the prototype draws the system menu bar and starts the rail under it. The real frames have no menu bar and start the rail 9 pt from the top, level with the camera. | `edge-left-macbook-dark.png`, `edge-right-macbook-light.png` | Probably the harness. Check on a Mac before release. |
| 4 | Empty and loading Overview keep the full width in the real build; the prototype's shrinks to its content. | `q-dark-overviewLoading.png` | Deliberate. Update the prototype. |
| 5 | Wallpapers: the prototype draws Moonrise and Petal; the real frames use the harness backdrop. | all `edge-*` frames | Separate PR; not judged. |
| 6 | The real Linux app (WebKitGTK, 1x) sets text slightly wider and shows the short date at 1440 pt. | `orchid-linux/top-dark.png` | Expected: the display is under 1500 pt. |

Everything else matched one for one: island geometry and radii, the mauve current Workspace, three and two round the camera, the rail's icon over value and stacked clock, the "+3" AI overflow on rails, panel anchoring on all four edges, every panel state on the prototype's States sheet, the eight Bench states and the three notices.

## PANELS.md checklist

All shots are in `.playwright-mcp/orchid-final/` unless a folder is given. "Not in stills" means behaviour or a variant that no frame shows; none of these is counted as missing.

### 0. Bar-wide

| Item | Status | Proof |
| --- | --- | --- |
| Capsules: front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock | Present | `edge-top-external-dark.png` |
| Default groups; only Workspaces in the centre round a notch | Present | `edge-top-macbook-light.png` |
| Windows never draws AI | Not in stills | none |
| Display awake cup before Battery | Present | `s-dark-charging.png` |
| Grouping by kind (three islands; five round a notch) | Present | `edge-top-external-light.png`, `edge-top-macbook-dark.png` |
| Bar error: warn icon and text | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| Bar error text hidden on a rail | Not in stills | none |
| Narrow display: Memory and front app icon only, smaller slots | Present | `s-dark-narrow.png` |
| Narrow display: clock date | Changed on purpose: keeps "Mon 14" | `s-light-narrow.png` |
| Seven panels and their widths | Present | `p-dark-*.png` |
| Panel gap and screen-edge margin | Present | `edge-bottom-external-dark-cpu.png` |

### 1. Workspaces capsule

| Item | Status | Proof |
| --- | --- | --- |
| Slot label by name or position | Present | `edge-top-external-dark.png` |
| Current | Present | `s-dark-elsewhere.png` |
| Showing on another display (ring) | Present | `s-dark-elsewhere.png`, `s-light-overflow.png` |
| Occupied (dot) | Present | `s-light-elsewhere.png` |
| Empty (muted) | Present | `s-dark-elsewhere.png` |
| Accessible label and tooltip | Not in stills | none |
| Overflow: nine slots and `+N` | Present | `s-dark-overflow.png` |
| Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-light-off-mac.png` |
| Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png` |
| Bench progress at the notch | Present | `s-light-bench-mac.png` |
| Fast-run rim flash; switch sweep | Not in stills (motion) | none |

### 2. Workspaces overview

| Item | Status | Proof |
| --- | --- | --- |
| Header "Workspaces overview" | Present | `p-dark-overview.png` |
| "Loading Workspaces…" | Present | `q-dark-overviewLoading.png` |
| "No Workspaces" | Present | `q-light-overviewEmpty.png` |
| Opens from the current number, `+N` and ⌥⇧T; never on hover | Shortcut hint present; behaviour not in stills | `p-dark-overview.png` |
| "Layout for {name}"; Tiles, Accordion, Scrolling, Zones | Present | `p-light-overview.png` |
| Status line with the layout or zone layout name | Present ("Main and stack") | `p-dark-overview.png` |
| "Use default layout" only on an override | Present; absent without an override | `p-dark-overview.png`, `orchid-linux/notch-dark-overview.png` |
| One section per display, current first | Present | `p-dark-overview.png` |
| Card thumbnail | Present as layout silhouettes (app-wide change; no app tones or initials) | `p-light-overview.png` |
| Workspace name, "{n} windows" | Present | `p-dark-overview.png` |
| Badges Current and Showing | Present | `p-dark-overview.png` |
| Empty | Present as text and a dashed thumbnail, not a badge | `p-dark-overview.png` |
| Switch shortcut key | Present | `p-light-overview.png` |
| Arrow keys and Enter | Not in stills | none |

### 3. CPU

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: icon and percentage, or "—" | Present | `edge-top-external-dark.png`, `s-dark-full.png` |
| Title, "Last minute, every 2 s" | Present | `p-dark-cpu.png` |
| Chips Normal, High and Very high load; hidden with no reading | Present | `p-dark-cpu.png`, `q-dark-cpuHigh.png`, `q-dark-cpuCritical.png`, `q-dark-cpuFirst.png` |
| Hero "N%" or "—"; cores; performance and efficiency | Present | `p-light-cpu.png`, `q-light-cpuFirst.png` |
| Chart: area, line, 100% and 50% grid, dashed average, peak label, axis | Present | `p-dark-cpu.png` |
| Inspect readout and slider | Not in stills | none |
| "No samples yet" | Present | `q-dark-cpuFirst.png` |
| Per-core bars, hot core highlighted, Performance and Efficiency | Present | `p-dark-cpu.png` |
| Top 10 apps with rank, tile, name, bar, value | Present | `p-light-cpu.png` |
| "Measuring app CPU use…" | Present | `q-dark-cpuFirst.png` |
| "No active apps" | Not in stills | none |
| "Open Activity Monitor ↗"; hidden if none | Present; hidden in the container | `p-dark-cpu.png`, `orchid-linux/top-dark-anemone-cpu.png` |
| "Couldn't open {monitor}." | Present (on Memory) | `q-dark-memError.png` |
| Reading expires to "—" | Present | `s-dark-full.png` |

### 4. Memory

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: icon and "N%"; icon only when narrow | Present | `edge-top-external-light.png`, `s-dark-narrow.png` |
| Title, "Used out of installed" | Present | `p-dark-memory.png` |
| Chips Normal pressure, Pressure warning, Critical pressure | Present | `p-dark-memory.png`, `q-dark-memWarn.png`, `q-dark-memCritical.png` |
| "Pressure unavailable"; chip hidden off macOS | Hidden on Linux; "unavailable" not in stills | `orchid-linux/right-dark-marigold-memory.png` |
| Hero GB, "of N GB", Swap line | Present | `p-light-memory.png` |
| "Installed memory unavailable"; "Page file" | Not in stills | none |
| Stacked track and breakdown (macOS); one bar elsewhere | Present | `p-dark-memory.png`, `orchid-linux/right-dark-marigold-memory.png` |
| Chart in GB: top grid line, now dot, peak label, no average | Present | `p-light-memory.png` |
| Top 10 apps in GB | Present | `p-dark-memory.png` |
| "Measuring app memory…", "No apps using memory" | Not in stills | none |
| Monitor footer | Present | `p-dark-memory.png` |

### 5. Battery

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: glyph filled to level and "N%" | Present | `edge-top-external-dark.png` |
| Charging (bolt), Full, Low (red), On battery | Present | `s-dark-charging.png`, `s-dark-full.png`, `s-dark-low.png` |
| Hidden without a battery | Present | `q-dark-batteryNone.png` |
| Title; subtitle "Battery" or "Power adapter" | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| Chips On battery, Charging, Low battery | Present | `p-light-battery.png`, `q-light-batteryCharge.png`, `q-light-batteryLow.png` |
| Chips Fully charged, On power or Plugged in | Not in stills | none |
| Big "N%" (red when low), status line, gauge | Present | `q-dark-batteryLow.png` |
| "No battery" | Present | `q-light-batteryNone.png` |
| Status lines with estimates | Present (charging and on battery); the other four not in stills | `q-dark-batteryCharge.png`, `p-dark-battery.png` |
| Last 12 hours: 24 bars, charging, low, on battery; key; axis | Present | `p-dark-battery.png` |
| Health: Maximum capacity with bar, Cycle count, Condition, Temperature | Present | `p-light-battery.png` |
| Display awake note with cup, duration and shortcut | Present | `q-dark-batteryCharge.png` |

### 6. Volume and Sound

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: speaker, waves or X, "N%" or "—" | Present | `s-dark-low.png`, `q-dark-soundNone.png` |
| Subtitle: output name or "No sound output" | Present | `p-dark-volume.png`, `q-dark-soundNone.png` |
| "Output name unavailable" | Not in stills | none |
| Mute button, slider (dimmed when muted), "N%" | Present | `p-light-volume.png`, `q-light-soundOne.png` |
| Error alert | Present (one message) | `q-dark-soundError.png` |
| Output picker with glyphs and a check; none with one output | Present | `p-dark-volume.png`, `q-dark-soundOne.png` |

### 7. Clock and calendar

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: date and time | Present | `edge-top-external-dark.png` |
| Rail: hours over minutes | Present | `edge-left-external-dark.png` |
| Today: big time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| Month header, Today (disabled), Previous, Next | Present | `p-light-clock.png` |
| Grid: Wk column, Monday first, six weeks, outside days dimmed, today marked | Present | `p-dark-clock.png` |
| Pages through real months | Not in stills | none |
| "Clock unavailable" | Present | `q-dark-clockNone.png` |

### 8. AI usage

| Item | Status | Proof |
| --- | --- | --- |
| By provider: mark and "N%" or "—"; stale fades | Present | `edge-top-external-dark.png`, `s-dark-aitones.png` |
| Lowest balance: ring and "N%"; "AI —"; amber, red, stale dashed | Present | `s-dark-lowestOk.png`, `s-dark-lowest.png`, `s-dark-lowestBad.png`, `s-dark-lowestStale.png`, `s-dark-lowestNone.png` |
| Letter monogram for other providers | Not in stills | none |
| Subtitle "Checked 2 min ago"; Refresh; "Checking…" | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| Column headings | Present ("Limit · Even pace · Left · Resets in") | `p-light-aiUsage.png` |
| Account section: mark, name, plan chip | Present | `p-dark-aiUsage.png` |
| Stale | Present ("Stale · 22 min ago" and striped meters) | `p-dark-aiUsage.png` |
| "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-dark-aiSignin.png` |
| Limit rows, toned meter, pace marker, "N%", reset | Present | `p-light-aiUsage.png` |
| "Completions · Unlimited" | Present | `p-dark-aiUsage.png` |
| Antigravity group headings | Present | `p-dark-aiUsage.png` |
| "No reading. {message}" | Present | `q-dark-aiSignin.png`, `q-dark-aiFirst.png` |
| 429 note and "Next check at…" | Present | `q-dark-aiError.png` |
| Refresh error alert | Present | `q-dark-aiRefreshError.png` |
| Not configured, with the settings link | Present | `q-dark-aiEmpty.png` |
| Linux line "Nimble uses your sign-ins on this computer." | Not in stills | none |
| "Behind pace · runs out at…" warning | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| Under 10% (red) | Present | `q-light-aiWarn.png` |

### 9 to 15

| Item | Status | Proof |
| --- | --- | --- |
| 9. Front app: icon and name; icon only when narrow and on rails | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-light.png` |
| 9. Hidden when nothing is in front | Not in stills | none |
| 10. Display awake cup in amber | Present | `s-light-charging.png` |
| 11. Bench: plate, name, mode, "settled / total" | Present (mode "→ Switch" only) | `s-dark-bench.png` |
| 11. Running "Opening app…" with ring and "N%" | Present | `s-dark-bench.png` |
| 11. "Running command…", "Opening URL…", "Opening folder…", "Placing window…" | Not in stills | none |
| 11. "Finishing current step…" | Present | `s-dark-benchStop.png` |
| 11. "Cancelled", "3 of 5 settled" | Present | `s-dark-benchCancelled.png` |
| 11. "2 problems", "1 unavailable", "1 window unplaced", "Layout incomplete" with "Details ↗" | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11. Success with check, "5 of 5 settled · Workspace 2" | Present | `s-dark-benchOk.png` |
| 11. At the notch, without a notch, on a bottom bar | Present | `s-light-bench-mac.png`, `s-dark-bench.png`, `s-light-bottom-bench.png` |
| 12. Layout notice: drop | Present | `s-dark-noticeDrop.png`, `s-light-noticeDrop-mac.png`, `s-dark-bottom-noticeDrop.png` |
| 12. Layout notice: in the bar | Present | `s-dark-noticeBar.png`, `s-light-noticeBar-mac.png` |
| 12. Layout notice: all | Present | `s-dark-noticeAll.png`, `s-light-noticeAll-mac.png` |
| 13. Panels open from their capsules; Overview from the current Workspace | Present | `edge-top-external-dark-*.png` |
| 13. Bottom bar opens upward | Present | `edge-bottom-external-dark-overview.png` |
| 13. Side bars open sideways, top-aligned and kept on screen | Present | `edge-left-macbook-light-aiUsage.png`, `edge-left-external-light-battery.png` |
| 13. Hover timing, pinning, Esc, focus, keyboard | Not in stills | none |
| 14. Notch: bar clears the camera; never a notch on an external display | Present | `edge-top-macbook-dark.png`, `edge-top-external-dark.png` |
| 14. MacBook, bar down a side | Present: the strip beside the camera is left to the menu bar and the rail holds the Workspaces | `edge-left-macbook-dark.png` |
| 14. Rails: icon over value, stacked clock, no Bench or notices | Present | `edge-right-external-light.png` |
| 15. Network, Bluetooth, Teams (added after `PANELS.md`) | Present and themed | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-dark-btOff.png` |
| The real app on X11: every edge, a drawn notch, panels | Present | `orchid-linux/top-dark.png`, `orchid-linux/notch-light.png`, `orchid-linux/left-light-eucalyptus-cpu.png` |

**Missing: nothing.**

## Findings, by severity

1. **Figure colours share their hues with the state colours.** In the readings island each figure takes one of three accents by position: CPU mauve, Memory rose, Network mauve, Bluetooth rose, Teams peach, Battery green, Volume peach (`edge-top-external-light.png`). Rose is the `bad` hue and peach the `warn` hue, so a normal Memory icon and a critical CPU icon are neighbours in near the same colour (`q-light-cpuCritical.png`, `palette-sakura-light-cpu.png`), and the numbers agree: `bad` against the rose accent is ΔE 28 to 31 in Original and 25 to 32 in Sakura, and `warn` against `accent3` is ΔE 23 to 30 in Original, Sakura and Eucalyptus light, falling to 3 to 13 under protanopia. `design.md` asks for colour as a role. Fix: keep the hue for the figure's disc in its panel, and draw resting bar icons in one accent or in ink, so a colour change in the bar always means a state change.
2. **In light mode `bad` turns to ink under protanopia, and the bar has no second cue.** Under protanopia `bad` against ink is ΔE 5 in Eucalyptus light, 11 in Anemone, 13 in Sakura and 22 in Original (41 to 69 with normal vision); Anemone's `bad` against its charcoal accent is 8. Panels are covered by the triangle (`q-light-cpuCritical.png`, `q-light-aiWarn.png`, `q-light-batteryLow.png`), but the bar's "94%", "8%" and "9%" change colour and weight only (`s-light-aitones.png`, `s-light-low.png`). Fix: give a `bad` capsule the same small triangle the panels use, or lighten the light-mode `bad` towards red so it keeps its distance from ink.
3. **The pace marker breaks the meter's end at 100%.** At "Codex · Session 5 h · 100%" the marker sits on the rounded cap and leaves a sliver of fill beyond it (`p-dark-aiUsage.png`, `p-light-aiUsage.png`). Fix: clamp the marker inside the track by its own width.
4. **"Clock unavailable" is a bare line in a headerless slab.** Every other empty state keeps its header and disc (`q-dark-batteryNone.png`, `q-dark-btOff.png`); the clock's does not (`q-dark-clockNone.png`, `q-light-clockNone.png`). Fix: keep the clock disc beside the message.
5. **The Network panel was only captured with empty rate tiles.** Download and Upload are two large tiles holding a dash (`p-dark-network.png`, `p-light-network.png`), and no real frame shows them filled as the prototype does. Fix: record a frame with rates; if the dash is common on Linux, shrink the tiles to a row when there is no reading.
6. **The Current and Showing badges cover the thumbnail they label.** On a three-window Workspace the badge hides the top third of the last tile (`p-dark-overview.png`, `p-light-overview.png`). Fix: place the badge in the card's text row beside the shortcut key.
7. **Marigold's `warn` is still its accent's neighbour.** ΔE 34 in dark, and 38 in light falling to 12 under deuteranopia; the hot core is hard to pick from honey bars (`palette-marigold-dark-cpu.png`), and High load would turn the figure the colour of the current Workspace. Stripes and the chip carry it, so this is last. Fix: move Marigold dark's `warn` towards orange-red, as light already does.

## Nitpicks

- The keycap in the display-awake note is too small to read (`q-dark-batteryCharge.png`).
- The Teams panel's disc is a speech bubble; its capsule is a "T" badge (`p-dark-teams.png`).
- The Memory chart's peak dot floats beside its label, 14 pt above the line; CPU's sits on the line (`p-dark-memory.png`).
- The "all" layout notice has tighter corners than every other Orchid shape (`s-dark-noticeAll.png`).
- Battery panel: title "Battery" over subtitle "Battery" (`p-dark-battery.png`). App copy.
- Real Linux data: three rows of "0.0 GB" (`orchid-linux/right-dark-marigold-memory.png`). App formatting, not the theme.
- Rails: icon-only readings take a full cell, so the island's rhythm is uneven (`edge-left-external-dark.png`).
- Disabled "Today" is 2.4:1 in light (`p-light-clock.png`). Exempt, but 3:1 would read better.
- The sample High and Very high load frames show 78% and 94% over a chart that peaks at 61%. Harness data.

## Measured

| What | Dark | Light |
| --- | --- | --- |
| Ink on panel | 13.6:1 | 12.1:1 |
| Muted text on panel (labels, axes, ranks, resets, stale figures) | 7.0:1 | 6.0:1 |
| Muted text on the bar (date, empty and stale figures) | 7.2:1 | 5.8:1 |
| Panel subtitle on the header tint | 6.0:1 | 5.4:1 |
| Overview key and card text | 6.1:1 | 5.5:1 |
| Warning figure; `bad` caption on its card | 8.8:1; 5.1:1 | 5.7:1; 7.8:1 |
| Outside-month days | 5.7:1 | 4.6:1 |
| Normal AI meter on panel | 9.0:1 | 4.6:1 |
| Stale AI meter stripe; stale ring on the bar | 7.2:1; 5.7:1 | 3.9:1; 3.4:1 |
| Overview tile outline on thumbnail (fill) | 4.6:1 (1.9:1) | 4.1:1 (1.5:1) |
| Disabled Today | 3.6:1 | 2.4:1 |

Across the six palettes every token used for text reaches 4.5:1 on its panel (lowest 4.57:1, `accent2` in Original light and `accent3` in Hydrangea light). With normal vision `ok`, `warn` and `bad` are at least ΔE 51 apart in every palette and mode. Under protanopia and deuteranopia `warn` stays at least 37 from `ok` and 25 from `bad`; `ok` against `bad` falls to 16 to 21 under deuteranopia in dark and 22 to 28 under protanopia in light, where lightness and the triangle keep them apart.
