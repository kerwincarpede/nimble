# Orchid: fidelity review of the real build

Fable, 17 December 2026. The real build is judged against the approved prototype (`index.html` in this folder), `BRIEF.md`, `PANELS.md` and `docs/standards/design.md`.

**Verdict: faithful, and close to shipping.** Wherever the two can be compared, the real build matches the prototype to within a pixel or two: bar, rails, notch split, all ten panels, every panel state, the Bench card and the three layout notices. Nothing in `PANELS.md` is missing. What holds three scores at 9.0 is a short list of real defects, none of them large: a bar error clipped to "Window mana…" beside the notch, critical CPU and memory that look like normal, Overview thumbnails well under 3:1, and state colours that sit too close to a palette's own accents in Marigold and Eucalyptus.

## How it was checked

- Real build: about 150 of the 460 frames in `.playwright-mcp/orchid-final/` at full size or in contact sheets: all 16 bare edge frames, panels on six of the 16 edge, display and mode combinations (60 frames), all 20 `p-`, all 44 `q-`, the 30 capsule-state `s-` frames, 23 Bench and notice frames, and the bar, AI usage and Battery panel in all six palettes in both modes. All 15 top-level frames in `.playwright-mcp/orchid-linux/`.
- Prototype: 494 frames captured with Playwright into `.playwright-mcp/orchid-fidelity-proto/` (every edge, display, mode and panel at real size and 2x, the panel, state, Bench, palette and wallpaper sheets), compared side by side with the matching real frame.
- Contrast was measured from pixels in the real frames. Colour-blind separation is ΔE76 in Lab after a Machado protanopia or deuteranopia transform of the tokens in `src/nimble/src/bar/themes/palettes.json`.
- Not checked: hover, pinning, Esc, keyboard movement, focus rings and motion in the real build. Stills cannot show them, so Usability and Ease of use are scored on what the frames show.

## Scores

| Category | Score | What keeps it there |
| --- | --- | --- |
| Visual appeal | 9.5 | Nitpicks only. |
| Polish | 9.0 | Findings 1, 5, 6, 7 and 8. |
| Cohesiveness | 9.5 | Nitpicks only. |
| Cleanliness | 9.5 | Nitpicks only. |
| Usability | 9.0 | Findings 1, 2 and 3. |
| Ease of use | 9.5 | Nitpicks only; interaction not exercised in the real build. |
| Palettes | 9.0 | Findings 3 and 4. |

Lowest score 9.0. Fixing findings 1 to 4 lifts Usability and Palettes to 9.5; fixing 5 to 7 lifts Polish.

## Differences from the prototype

| # | Difference | Proof | Verdict |
| --- | --- | --- | --- |
| 1 | The real bar has Network, Bluetooth and Teams capsules in the readings island. The prototype's live bar has none, though its panel sheet has all three panels. | `edge-top-external-dark.png` against the prototype's live desktop | Fine. Regenerate the prototype bar so it stays the reference. |
| 2 | With 13 Workspaces the front app is cut to "Gh…" in the real bar. The prototype card has room and shows "Ghostty". | `s-dark-overflow.png`, `s-light-overflow.png` | Defect, finding 6. |
| 3 | On a notched top bar the error reads "Window mana…". The prototype only draws the error on an external display, in full. | `s-dark-error-mac.png`, `s-light-error-mac.png` | Defect, finding 1. |
| 4 | On a MacBook with the bar down a side, the prototype starts the rail under the menu bar strip. The real frames start it 10 px from the top of the display, level with the camera. | `edge-left-macbook-light.png`, `edge-right-macbook-dark.png` | Probably the harness, which has no menu bar. Check on a Mac. |
| 5 | Network panel: Download and Upload read "—" in the real frames, 4.2 MB/s and 310 KB/s in the prototype. | `p-dark-network.png` | Recorded data. The dash state looks designed. |
| 6 | Empty and loading Overview: the real panel is the full 720 px wide for one line of text; the prototype's fits its content. | `q-dark-overviewEmpty.png`, `q-dark-overviewLoading.png` | Finding 7. |
| 7 | Wallpapers: the prototype draws Moonrise and Petal. The real frames use the harness backdrop, so the shipped wallpapers were not judged. | all `edge-*` frames | Not a theme fault. |
| 8 | `orchid-linux/left-dark.png` marks today in mauve and shows no Workspace numbers in the first island. Every other real frame marks today in peach and shows the numbers. It is also the oldest capture (22:25). | `orchid-linux/left-dark.png` against `orchid-final/edge-left-external-dark-clock.png` | Looks like a stale capture. Retake it; finding 8. |
| 9 | Text in the real Linux app (WebKitGTK at 1x) is set slightly wider than in Chromium. | `orchid-linux/top-dark-anemone-cpu.png` | Nitpick. |

Everything else matched: island geometry and radii, the mauve current Workspace, the split of three and two round the camera, the rail's icon over value and stacked clock, the "+3" AI overflow on rails, panel anchoring on all four edges (bottom opens upward, sides open sideways and stay on screen), type, meters, charts, chips and alerts.

## PANELS.md checklist

All shots are in `.playwright-mcp/orchid-final/` unless a folder is given. "Not in stills" means the item is behaviour that a still cannot prove.

### 0. Bar-wide

| Item | Status | Proof |
| --- | --- | --- |
| Capsules: front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock | Present | `edge-top-external-dark.png` |
| Default groups and zones; only Workspaces in the centre | Present (islands: app, Workspaces and AI; clock; readings) | `edge-top-external-light.png` |
| Windows never draws AI | Not in stills | none |
| Display awake cup before Battery | Present | `s-dark-charging.png` |
| Grouping by kind; Workspaces stand alone round the notch | Present | `edge-top-macbook-dark.png` |
| Bar error with warn icon and text | Present | `s-dark-error.png` |
| Bar error text hidden on a rail | Not in stills | none |
| Narrow display: Memory icon only, front app icon only, smaller slots | Present | `s-dark-narrow.png` |
| Narrow display: clock without a date | Changed: keeps "Mon 14" (accepted in round 3) | `s-dark-narrow.png` |
| Panels and max widths (Overview 720, CPU 380, Memory 380, AI 400, Battery 340, Sound 320, Clock 312) | Present | `p-dark-*.png` |
| Panel gap and screen-edge margin | Present | `edge-bottom-external-dark-cpu.png` |

### 1. Workspaces capsule

| Item | Status | Proof |
| --- | --- | --- |
| Slot label by name or position | Present | `edge-top-external-dark.png` |
| Current | Present | `s-dark-elsewhere.png` |
| Showing on another display (ring) | Present | `s-dark-elsewhere.png` |
| Occupied (dot) | Present | `s-dark-elsewhere.png` |
| Empty (muted) | Present | `s-dark-elsewhere.png` |
| Accessible label and tooltip | Not in stills | none |
| Overflow: nine slots and `+N` | Present | `s-dark-overflow.png` |
| Window management off icon | Present | `s-dark-off.png`, `s-dark-off-mac.png` |
| Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png` |
| Bench progress in the Workspaces group | Present | `s-dark-bench-mac.png` |
| Fast-run rim flash and switch sweep | Not in stills | none |

### 2. Workspaces overview

| Item | Status | Proof |
| --- | --- | --- |
| Opens from the current Workspace or `+N`; never on hover | Not in stills | none |
| "Choose Workspace layout" shortcut shown | Present | `p-dark-overview.png` |
| Header "Workspaces overview" | Present | `p-dark-overview.png` |
| "Loading Workspaces…" | Present | `q-dark-overviewLoading.png` |
| "No Workspaces" | Present | `q-dark-overviewEmpty.png` |
| Layout picker "Layout for {name}": Tiles, Accordion, Scrolling, Zones | Present | `p-light-overview.png` |
| Status line with the zone layout name | Present ("Main and stack") | `p-dark-overview.png` |
| "Use default layout" | Present | `p-dark-overview.png` |
| One section per display, current first | Present | `p-dark-overview.png` |
| Card: thumbnail | Present as a layout silhouette | `p-dark-overview.png` |
| Card: tiles coloured by app with initials and app tooltip | Superseded in the app before this branch (`Overview.tsx` draws silhouettes on `main`); not an Orchid loss | `p-dark-overview.png` |
| Card: name, "{n} windows", Current, Showing, Empty, shortcut key | Present | `p-dark-overview.png` |
| Arrow keys and Enter | Not in stills | none |

### 3. CPU

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: chip icon and percentage | Present | `edge-top-external-dark.png` |
| Capsule "—" | Present | `s-dark-full.png`, `q-light-cpuFirst.png` |
| Title, subtitle "Last minute, every 2 s" | Present | `p-dark-cpu.png` |
| Normal load, High load, Very high load | Present | `p-dark-cpu.png`, `q-light-cpuHigh.png`, `q-dark-cpuCritical.png` |
| Chip hidden with no reading | Present | `q-light-cpuFirst.png` |
| Hero, "N cores", "{P} performance · {E} efficiency" | Present | `p-dark-cpu.png` |
| "Per-core load" | Present | `q-light-cpuFirst.png` |
| Chart: area, line, 100% and 50% grid, dashed average, peak label, axis | Present | `p-dark-cpu.png` |
| Chart inspect readout and slider keys | Not in stills | none |
| "No samples yet" | Present | `q-light-cpuFirst.png` |
| Per-core bars, hot core highlighted, Performance and Efficiency | Present | `p-dark-cpu.png` |
| Per-core bars without groups (Linux) | Present | `orchid-linux/top-dark-anemone-cpu.png` |
| Top apps by CPU: rank, tile, name, bar, value, ten rows | Present | `p-dark-cpu.png` |
| "Measuring app CPU use…" | Present | `q-light-cpuFirst.png` |
| "No active apps" | Not in stills | none |
| "Open Activity Monitor ↗" | Present | `p-dark-cpu.png` |
| "Couldn't open {monitor}." | Present | `q-light-memError.png` |
| Reading expires to "—" | Present as a state | `s-dark-full.png` |

### 4. Memory

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: icon and percentage, "—" | Present | `edge-top-external-dark.png`, `s-dark-full.png` |
| Capsule icon only on a narrow display | Present | `s-dark-narrow.png` |
| Title, subtitle "Used out of installed" | Present | `p-light-memory.png` |
| Normal pressure, Pressure warning, Critical pressure | Present | `p-light-memory.png`, `q-dark-memWarn.png`, `q-light-memCritical.png` |
| "Pressure unavailable" | Not in stills | none |
| Chip hidden on Windows and Linux | Present | `orchid-linux/right-dark-marigold-memory.png` |
| Hero GB, "of N GB", Swap line | Present | `p-light-memory.png` |
| "Installed memory unavailable", "Page file" | Not in stills | none |
| Stacked track and breakdown (Apps, Wired, Compressed, Cached files) | Present | `p-light-memory.png` |
| Single used bar elsewhere | Present | `orchid-linux/right-dark-marigold-memory.png` |
| History in GB: top line at installed size, now dot, peak label | Present | `p-light-memory.png` |
| Top apps by memory, ten rows | Present | `p-light-memory.png` |
| "Measuring app memory…", "No apps using memory" | Not in stills | none |
| Monitor footer | Present | `p-light-memory.png` |

### 5. Battery

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: glyph filled to level and percentage | Present | `edge-top-external-dark.png` |
| Charging (bolt, green) | Present | `s-dark-charging.png` |
| Full or plugged in | Present | `s-dark-full.png` |
| Low (red) | Present | `s-dark-low.png` |
| Hidden without a battery | Present | `q-light-batteryNone.png` |
| Title, subtitle "Battery" and "Power adapter" | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| Chips: On battery, Charging, Low battery | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png`, `q-dark-batteryLow.png` |
| Chips: Fully charged, Plugged in / On power | Not in stills | none |
| Big percentage, red when low, status line, gauge | Present | `q-dark-batteryLow.png` |
| "No battery" | Present | `q-light-batteryNone.png` |
| Status lines with estimates | Present for two of them | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| Last 12 hours: 24 bars, charging, low, on battery, key, axis | Present | `p-dark-battery.png` |
| Health: Maximum capacity with bar, Cycle count, Condition, Temperature | Present | `p-dark-battery.png` |
| Display awake note with shortcut | Present | `q-dark-batteryCharge.png` |

### 6. Volume and Sound

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: speaker and percentage | Present | `edge-top-external-dark.png` |
| Capsule muted (crossed speaker) | Present | `s-dark-low.png`, `q-light-soundOne.png` |
| Capsule "—" | Present | `q-light-soundNone.png` |
| Subtitle: output name | Present | `p-dark-volume.png` |
| "No sound output" | Present | `q-light-soundNone.png` |
| "Output name unavailable" | Not in stills | none |
| Mute button, slider, value | Present | `p-dark-volume.png` |
| Slider dimmed when muted | Present | `q-light-soundOne.png` |
| Slider focused on open | Present | `q-light-soundError.png` |
| Error alert | Present | `q-light-soundError.png` |
| Output picker with glyphs and a check | Present | `p-dark-volume.png` |
| No picker with one output | Present | `q-light-soundOne.png` |

### 7. Clock and calendar

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: "Mon, 14 Dec" and the time | Present | `edge-top-external-dark.png` |
| Rail: hours over minutes | Present | `edge-left-external-dark.png` |
| Date hidden on narrow displays and rails | Changed: short date kept (accepted in round 3) | `s-dark-narrow.png`, `edge-left-external-dark.png` |
| Today block: big time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| Month header, Today (disabled), Previous, Next | Present | `p-dark-clock.png` |
| Grid: Wk column, two-letter weekdays, six weeks, Monday first, outside days dimmed, today marked | Present | `p-light-clock.png` |
| Pages through real months | Not in stills; real dates shown | `orchid-linux/top-light-sakura-clock.png` |
| "Clock unavailable" | Present | `q-dark-clockNone.png` |

### 8. AI usage

| Item | Status | Proof |
| --- | --- | --- |
| By provider: mark, percentage, "—" | Present | `s-dark-aitones.png` |
| By provider: stale fades | Present | `edge-top-external-dark.png` |
| Lowest balance: ring and percentage | Present | `s-dark-lowestOk.png` |
| Lowest balance: amber under 30% | Present | `s-dark-lowest.png` |
| Lowest balance: red under 10% | Present | `s-dark-lowestBad.png` |
| Lowest balance: stale, dashed arc | Present | `s-dark-lowestStale.png` |
| Lowest balance: "AI —" | Present | `s-dark-lowestNone.png` |
| Subtitle "Checked 2 min ago", Refresh | Present | `p-dark-aiUsage.png` |
| "Checking…" | Present | `q-dark-aiWarn.png`, `q-dark-aiFirst.png` |
| Column headings | Present ("Limit · Even pace · Left · Resets in") | `p-dark-aiUsage.png` |
| Account section: mark, name, plan chip | Present | `p-dark-aiUsage.png` |
| Stale badge | Present ("Stale · 22 min ago") | `p-dark-aiUsage.png` |
| "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-light-aiSignin.png` |
| Limit rows with every sample name | Present | `p-dark-aiUsage.png` |
| Meter ok, warn, bad | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| Pace marker and its key | Present | `p-dark-aiUsage.png` |
| "Completions · Unlimited" | Present | `p-dark-aiUsage.png` |
| Antigravity group headings | Present | `p-dark-aiUsage.png` |
| "No reading. {message}" | Present | `q-light-aiSignin.png`, `q-dark-aiFirst.png` |
| 429 note and "Next check at" | Present | `q-dark-aiError.png` |
| Refresh error alert | Present | `q-light-aiRefreshError.png` |
| Not configured, with link | Present (copy now "AI usage settings") | `q-dark-aiEmpty.png` |
| Needs sign-in | Present | `q-light-aiSignin.png` |
| "Behind pace · runs out at" warning | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| Linux sign-in sentence, other messages | Not in stills | none |

### 9 to 15

| Item | Status | Proof |
| --- | --- | --- |
| Front app: icon and name | Present | `edge-top-external-dark.png` |
| Front app: icon only on narrow displays and rails | Present | `s-dark-narrow.png`, `edge-left-external-dark.png` |
| Display awake cup in amber | Present | `s-dark-charging.png`, `s-light-charging.png` |
| Bench ears: plate, name, mode, settled / total | Present | `s-dark-bench.png` |
| Bench chin: icon tile, title, subtitle | Present | `s-dark-bench.png` |
| Bench running, "Opening app…" | Present | `s-dark-bench.png` |
| "Finishing current step…" | Present | `s-dark-benchStop.png` |
| "Cancelled", "3 of 5 settled" | Present | `s-dark-benchCancelled.png` |
| "2 problems" | Present | `s-dark-benchBad.png` |
| "1 unavailable" | Present | `s-dark-benchUnavailable.png` |
| "1 window unplaced" | Present | `s-dark-benchUnplaced.png` |
| "Layout incomplete" | Present | `s-dark-benchLayout.png` |
| "Switched to Writing", "5 of 5 settled · Workspace 2" | Present | `s-dark-benchOk.png` |
| Progress ring, check on success, "Details ↗" | Present | `s-dark-bench.png`, `s-dark-benchOk.png`, `s-dark-benchBad.png` |
| Bench with a notch and on the bottom edge | Present | `s-light-bench-mac.png`, `s-dark-bottom-bench.png` |
| Bench hidden on rails and while a panel is open; timings | Not in stills | none |
| Layout notice: drop | Present | `s-dark-noticeDrop.png`, `s-light-noticeDrop-mac.png` |
| Layout notice: in the bar | Present | `s-dark-noticeBar.png`, `s-light-noticeBar-mac.png` |
| Layout notice: all | Present | `s-dark-noticeAll.png`, `s-dark-bottom-noticeAll.png` |
| Notice not on rails | Not in stills | none |
| Hover, pin, Esc, click outside, focus | Not in stills | none |
| Anchoring: centred on the capsule and kept on screen | Present | `edge-top-external-dark-cpu.png` |
| Bottom bar opens upward | Present | `edge-bottom-external-dark-aiUsage.png` |
| Side bars open sideways | Present | `edge-left-macbook-dark-cpu.png`, `edge-right-external-light-volume.png` |
| Keyboard in the bar | Not in stills | none |
| Notch: bar at least the notch height, sleeve split | Present | `edge-top-macbook-light.png`, `orchid-linux/notch-dark.png` |
| No notch drawn on an external display | Present | `edge-top-external-dark.png` |
| Notch tab for side and bottom bars | Not used: the strip is left to the menu bar, as the prototype says | `edge-bottom-macbook-dark.png` |
| Rails: icon over value, stacked clock, icon-only app | Present | `edge-left-external-light.png`, `edge-right-external-dark.png` |
| Section 15, nothing extra required | Network, Bluetooth and Teams now ship and are themed | `p-dark-network.png`, `p-light-bluetooth.png`, `p-dark-teams.png`, `q-dark-btOff.png` |

**Missing: none.** Two items are shipped differences already accepted in round 3 (the short date, the silhouettes).

## Findings, by severity

1. **The bar error is clipped to "Window mana…" on a notched top bar.** `s-dark-error-mac.png`, `s-light-error-mac.png`. The one message that tells you something is wrong cannot be read without hovering. Fix: when the error does not fit, give it the room (drop the readings' values to icons, as the narrow layout does) or show the warning icon alone; never a cut word.
2. **Critical CPU and memory look like normal.** `q-dark-cpuCritical.png`, `q-light-cpuCritical.png`, `q-light-memCritical.png`, `q-dark-memWarn.png`. At 94% the hero figure, the chart and the bar capsule are unchanged; only an 8 px dot in the chip changes colour. Low battery gets a red figure, a triangle and a red capsule (`q-dark-batteryLow.png`). Fix: tone the hero figure and the capsule's figure with `warn` and `bad` at the same thresholds as the chips.
3. **Overview thumbnails and stale meters are under 3:1.** Measured: window tiles 1.5:1 in light and 1.9:1 in dark on the thumbnail, the dashed empty layout 1.6:1 and 2.1:1 (`p-light-overview.png`, `p-dark-overview.png`); a stale meter 1.9:1 on the panel in light, 3.6:1 in dark (`p-light-aiUsage.png`); the stale ring 2.2:1 in light (`edge-top-external-light.png`). Fix: darken the tile fill to 3:1 against the thumbnail, and fade stale by pattern or a lighter track rather than below 3:1 in light.
4. **State colours sit too close to two palettes' own accents.** Normal AI meters are filled with `accent2`, and in Eucalyptus and Marigold that rose is almost the `bad` red: ΔE 22 and 25 in dark, 16 in light, and 13 to 17 under protanopia and deuteranopia (`palette-eucalyptus-dark-aiUsage.png`, `palette-marigold-dark-aiUsage.png`). In Marigold `warn` and the honey `accent` are ΔE 37 apart in light and 34 in dark, and 7 under deuteranopia in light, so a warning ring reads as a normal one (`palette-marigold-light-aiUsage.png`). The triangle, the stripes and the coloured figure still carry the state, which is why this is not higher. Fix: fill normal meters with `accent` in those two palettes or move `accent2` towards plum, and move Marigold's `warn` towards orange-red in dark and keep its light rust but darken `accent`.
5. **The waiting account's figure sits about 1.5 px high in the bar.** `q-dark-aiError.png`, `q-light-aiError.png`: "58%" with the clock badge is above the baseline of "100%", "94%" and "90%", and the badge sits below it. Fix: centre the badge on the figure's x-height and keep the row's baseline.
6. **"Gh…" is not a name.** `s-dark-overflow.png`, `s-light-overflow.png`. Fix: under about five characters of room, show the icon alone, as on narrow displays.
7. **An empty Overview is a 720 px slab for two words.** `q-dark-overviewEmpty.png`, `q-dark-overviewLoading.png`. The prototype's fits its content. Fix: let the empty and loading panel shrink to its content, with a minimum of about 320 px.
8. **One Linux frame disagrees with the rest.** `orchid-linux/left-dark.png` (mauve today, no Workspace numbers). Retake it on the final build; if it repeats, the rail's first island and the Today marker have a WebKitGTK problem.

## Nitpicks

- Battery panel: title "Battery" over subtitle "Battery" (`p-dark-battery.png`). App copy, not the theme.
- Rails: icon-only readings (Network, Bluetooth, Teams) take a full cell, so the readings island has an uneven rhythm (`edge-left-external-dark.png`).
- The keycap in the display-awake note is hard to read at its size (`q-dark-batteryCharge.png`).
- The sample "High load" and "Very high load" frames show 78% and 94% over a chart that peaks at 61% (`q-light-cpuHigh.png`). Harness data.
- `ok` and `bad` are only ΔE 16 to 21 apart under deuteranopia in the dark palettes; their lightness and the triangle keep them apart.
- The slider's empty track is 1.3:1 in light (`p-light-volume.png`); its outline saves it.
- Disabled "Today" is 2.4:1 in light. Disabled controls are exempt; 3:1 would still read better.
- WebKitGTK sets text a little wider than Chromium (`orchid-linux/top-dark-anemone-cpu.png`).

## Measured

| What | Dark | Light |
| --- | --- | --- |
| Ink on panel | 13.6:1 | 12.1:1 |
| Muted text on panel (labels, axes, ranks, resets) | 7.0:1 | 6.0:1 |
| Muted text on the bar (units, date, empty and stale figures) | 7.2:1 | 5.8:1 |
| Panel subtitle on the header tint | 6.0:1 | 5.4:1 |
| Warning figure on panel; warning caption on its card | 8.8:1; 6.7:1 | 5.7:1; 4.9:1 |
| Outside-month days | 5.7:1 | 4.6:1 |
| Bench subtitle; mode label | 7.0:1; 9.0:1 | 6.0:1; 4.6:1 |
| Normal AI meter on panel | 9.0:1 | 3.1:1 |
| Stale AI meter on panel | 3.6:1 | 1.9:1 |
| Overview window tile on thumbnail | 1.9:1 | 1.5:1 |

All text reaches 4.5:1 in every palette (lowest accent on panel 4.6:1, Marigold light). Across the six palettes `ok`, `warn` and `bad` are at least ΔE 49 apart with normal vision, and `warn` against `ok` or `bad` at least 25 under protanopia and deuteranopia.
