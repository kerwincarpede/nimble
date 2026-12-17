# Orchid: fidelity review of the real build, round 3

Fable, 17 December 2026, on commit `c358cf64`. The real build is judged against the approved prototype (`index.html` in this folder), `BRIEF.md`, `PANELS.md` and `docs/standards/design.md`. Scores were formed before any earlier review was opened.

**Verdict: faithful, and shippable.** The real build and the prototype draw the same markup and CSS, and they match frame for frame. Nothing in `PANELS.md` is missing. Six of round 2's seven findings are resolved and one is still open. Three scores stay at 9.0 for one new defect on the bottom edge, a battery chart that tells its two series apart by hue alone, and two light-mode contrast figures a hair under their marks.

## How it was checked

- Real build, `.playwright-mcp/orchid-final/`: the bar cropped at 2x from all eight bare edge and display frames in dark, and the four top and bottom ones in light; all 20 `p-` and all 44 `q-` frames at full size (dark) or in sheets at full size (light); all 18 capsule-state, 30 Bench and 18 notice `s-` frames in labelled sheets with nine crops at 2x per mode, and both `alerts-left` frames; all six palettes in both modes with the bar, AI usage, CPU, Battery and Clock at full size; nine edge and panel frames whole.
- Real app, `.playwright-mcp/orchid-linux/`: six of the 14 top-level frames whole, and the bar at 4x from four.
- Prototype: 361 frames taken with Playwright from `http://127.0.0.1:8817`: every row of the edges, panels, states, Bench, palettes and wallpapers sheets in both modes, the panel sheet in all six palettes, and the live desktop on every edge, display, panel and mode. Google Fonts was blocked, so Geist fell back in those frames; the embedded figure fonts loaded. Type was therefore judged from the real frames.
- Contrast was measured from pixels in the real frames. Colour-blind separation is ΔE76 in Lab after a Machado protanopia or deuteranopia transform of the palette tokens, as in rounds 1 and 2.
- Not checked: hover, pinning, Esc, keyboard movement, focus rings, the chart's inspect readout, calendar paging and motion. Stills cannot show them.

## Scores

| Category | Score | What keeps it there | What would lift it |
| --- | --- | --- | --- |
| Visual appeal | 9.5 | Nitpicks only. | |
| Polish | 9.0 | Findings 1 and 6. | Keep the panel's shadow off the bar on a bottom edge; give the rail's critical figure its "%". |
| Cohesiveness | 9.5 | Nitpicks only. | |
| Cleanliness | 9.5 | Nitpicks only. | |
| Usability | 9.0 | Findings 2, 3 and 4. | A second cue on the battery chart's charging bars; 4.5:1 for the light amber alert. |
| Ease of use | 9.5 | Nitpicks only; interaction not exercised. | |
| Palettes | 9.0 | Findings 2, 3 and 5. | The same two fixes, and Marigold's `warn` moved away from its honey accent. |

Lowest score 9.0.

## What became of round 2's findings

| # | Round 2 finding | Now | Proof |
| --- | --- | --- | --- |
| 1 | Figure colours share their hues with the state colours | **Resolved**, another way. The resting hues stay, as the approved design has them. An alert now sits in a tinted pill, a critical one adds a triangle and a heavier figure, so a state is a change of shape, not only of hue. | `s-dark-alerts-top.png`, `s-light-alerts-top.png`, `q-dark-cpuHigh.png` |
| 2 | Light-mode `bad` turns to ink under protanopia, with no second cue in the bar | **Resolved.** "8%", "9%" and "94%" carry a triangle and a pill in the bar and on rails. | `s-light-aitones.png`, `s-light-low.png`, `s-light-lowestBad.png`, `s-light-alerts-left.png` |
| 3 | The pace marker breaks the meter's end at 100% | **Resolved.** The marker sits flush on the end of the track with no sliver beyond it. | `p-dark-aiUsage.png`, `p-light-aiUsage.png` (Codex, Session 5 h) |
| 4 | "Clock unavailable" is a bare line | **Resolved.** The clock disc sits beside the message. | `q-dark-clockNone.png`, `q-light-clockNone.png` |
| 5 | Network panel only captured with empty rate tiles | **Resolved.** 4.2 MB/s and 310 KB/s, as the prototype. | `p-dark-network.png`, `p-light-network.png` |
| 6 | Current and Showing badges cover the thumbnail | **Resolved.** The badge is in the card's text row. | `p-dark-overview.png`, `edge-top-macbook-light-overview.png` |
| 7 | Marigold's `warn` is its accent's neighbour | **Still open.** ΔE 39 in dark; 38 in light, 12 under deuteranopia. The stripes and the chip still carry it. See finding 5. | `palette-marigold-dark-cpu.png`, `palette-marigold-light-cpu.png` |

Round 2's nitpicks: the display-awake keycap is now readable (`q-dark-batteryCharge.png`), the Teams disc matches its capsule (`p-dark-teams.png`) and the "all" notice has Orchid's corners (`s-dark-noticeAll.png`). The Memory chart's floating peak dot and the uneven rail rhythm remain.

## Differences from the prototype

| # | Difference | Proof | Verdict |
| --- | --- | --- | --- |
| 1 | The real bar has Network, Bluetooth and Teams capsules in the readings island. The prototype's live bar, edge rows and rails still have none, though its panel sheet has the three panels. | `edge-top-external-dark.png`, `edge-left-external-dark.png` against the prototype's edge sheet | Fine in the build. The prototype is out of date here. |
| 2 | MacBook, bar down a side: the prototype draws the menu bar and starts the rail under it. The real frames have no menu bar and start the rail 9 pt from the top. | `edge-right-macbook-light-overview.png`, `edge-left-macbook-light.png` | The harness. Check on a Mac before release. |
| 3 | Wallpapers: Moonrise and Petal in the prototype, the harness backdrop in the real frames. | all `edge-*` and `palette-*` frames | Separate PR; not judged. A green or honey panel on a purple backdrop is the harness, not the palette. |
| 4 | The real Linux app sets text slightly wider, shows the short date at 1440 pt and has few readings. | `orchid-linux/top-dark.png` | Expected. |

Everything else matched one for one: island geometry and radii, the mauve current Workspace, three and two round the camera, the rail's icon over value and stacked clock, the "+3" AI overflow on rails, anchoring on all four edges, all ten panels, all 22 panel states, the eight Bench states and the three notices. The bottom-edge shadow in finding 1 is in both.

The frames look designed, not only matched. The islands hold their shape on every edge, the type has one voice, and the panels keep a clear order from header to hero to detail.

## PANELS.md checklist

Shots are in `.playwright-mcp/orchid-final/` unless a folder is given. "Not in stills" means behaviour or a variant that no frame shows; none is counted as missing.

### 0. Bar-wide

| Item | Status | Proof |
| --- | --- | --- |
| Capsules: front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock | Present | `edge-top-external-dark.png` |
| Default groups; only Workspaces in the centre round a notch | Present | `edge-top-macbook-dark.png` |
| Windows never draws AI | Not in stills | none |
| Display awake cup before Battery | Present | `s-dark-charging.png` |
| Grouping by kind (three islands; five round a notch) | Present | `edge-top-external-light.png`, `edge-top-macbook-dark.png` |
| Bar error: warn icon and text | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| Bar error text hidden on a rail | Not in stills | none |
| Narrow display: Memory and front app icon only, smaller slots | Present | `s-dark-narrow.png` |
| Narrow display: clock date | Changed on purpose: keeps "Mon 14" | `s-light-narrow.png` |
| Seven panels and their widths | Present | `p-dark-*.png` |
| Panel gap and screen-edge margin | Present | `edge-top-external-dark-cpu.png`, `edge-bottom-macbook-dark-clock.png` |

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
| Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-dark-off-mac.png` |
| Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png` |
| Bench progress at the notch | Present | `s-light-bench-mac.png` |
| Fast-run rim flash; switch sweep | Not in stills (motion) | none |

### 2. Workspaces overview

| Item | Status | Proof |
| --- | --- | --- |
| Header "Workspaces overview" | Present | `p-dark-overview.png` |
| "Loading Workspaces…" | Present | `q-dark-overviewLoading.png` |
| "No Workspaces" | Present | `q-dark-overviewEmpty.png` |
| Opens from the current number, `+N` and ⌥⇧T; never on hover | Shortcut hint present; behaviour not in stills | `p-dark-overview.png` |
| "Layout for {name}"; Tiles, Accordion, Scrolling, Zones | Present | `p-dark-overview.png` |
| Status line with the layout or zone layout name | Present ("Main and stack") | `p-dark-overview.png` |
| "Use default layout" only on an override | Present; absent without one | `p-dark-overview.png`, `orchid-linux/bottom-dark-hydrangea-overview.png` |
| One section per display, current first | Present | `p-dark-overview.png` |
| Card thumbnail | Present as layout silhouettes (app-wide; no app tones or initials) | `edge-top-macbook-light-overview.png` |
| Workspace name, "{n} windows" | Present | `p-dark-overview.png` |
| Badges Current and Showing | Present | `p-dark-overview.png` |
| Empty | Present as text and a dashed thumbnail, not a badge | `p-dark-overview.png` |
| Switch shortcut key | Present | `p-dark-overview.png` |
| Arrow keys and Enter | Not in stills | none |

### 3. CPU

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: icon and percentage, or "—" | Present | `edge-top-external-dark.png`, `s-dark-full.png` |
| Title, "Last minute, every 2 s" | Present | `p-dark-cpu.png` |
| Chips Normal, High and Very high load; hidden with no reading | Present | `p-dark-cpu.png`, `q-dark-cpuHigh.png`, `q-dark-cpuCritical.png`, `q-dark-cpuFirst.png` |
| Hero "N%" or "—"; cores; "Per-core load"; performance and efficiency | Present | `p-light-cpu.png`, `q-dark-cpuFirst.png` |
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
| Mute button, slider (dimmed when muted), "N%" | Present | `p-dark-volume.png`, `q-dark-soundOne.png` |
| Error alert | Present (one message) | `q-dark-soundError.png` |
| Output picker with glyphs and a check; none with one output | Present | `p-dark-volume.png`, `q-dark-soundOne.png` |

### 7. Clock and calendar

| Item | Status | Proof |
| --- | --- | --- |
| Capsule: date and time | Present | `edge-top-external-dark.png` |
| Rail: hours over minutes | Present | `edge-left-external-dark.png` |
| Today: big time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| Month header, Today (disabled), Previous, Next | Present | `p-dark-clock.png` |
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
| Needs sign-in | Present | `q-dark-aiSignin.png` |

### 9 to 15

| Item | Status | Proof |
| --- | --- | --- |
| 9. Front app: icon and name; icon only when narrow and on rails | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-dark.png` |
| 9. Not interactive, no panel; hidden when nothing is in front | Not in stills | none |
| 10. Display awake cup in amber | Present | `s-light-charging.png` |
| 10. Aria, tooltip, click to stop, errors | Not in stills | none |
| 11. Bench: plate, name, mode, "settled / total" | Present (mode "→ Switch" only) | `s-dark-bench.png` |
| 11. Running "Opening app…" with ring and "N%" | Present | `s-dark-bench.png` |
| 11. "Running command…", "Opening URL…", "Opening folder…", "Placing window…" | Not in stills | none |
| 11. "Finishing current step…" | Present | `s-dark-benchStop.png` |
| 11. "Cancelled", "3 of 5 settled" | Present | `s-dark-benchCancelled.png` |
| 11. "2 problems", "1 unavailable", "1 window unplaced", "Layout incomplete" with "Details ↗" | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11. Success with check, "5 of 5 settled · Workspace 2" | Present | `s-dark-benchOk.png` |
| 11. At the notch, without a notch, on a bottom bar | Present | `s-light-bench-mac.png`, `s-dark-bench.png`, `s-light-bottom-bench.png` |
| 11. Timing, hover, hidden while a panel is open and on rails | Not in stills | none |
| 12. Layout notice: drop | Present | `s-dark-noticeDrop.png`, `s-light-noticeDrop-mac.png`, `s-light-bottom-noticeDrop.png` |
| 12. Layout notice: in the bar | Present | `s-dark-noticeBar.png`, `s-light-noticeBar-mac.png`, `s-light-bottom-noticeBar.png` |
| 12. Layout notice: all | Present | `s-dark-noticeAll.png`, `s-light-noticeAll-mac.png`, `s-light-bottom-noticeAll.png` |
| 12. Zones adds the zone layout name | Present ("Zones Main and stack") | `s-dark-noticeDrop.png` |
| 13. Panels open from their capsules; Overview from the current Workspace | Present | `edge-top-external-dark-cpu.png`, `edge-top-macbook-light-overview.png` |
| 13. Bottom bar opens upward | Present | `edge-bottom-macbook-dark-clock.png` |
| 13. Side bars open sideways, top-aligned and kept on screen | Present | `edge-right-macbook-light-overview.png`, `edge-left-external-dark-aiUsage.png` |
| 13. Hover timing, pinning, Esc, focus, keyboard | Not in stills | none |
| 14. Notch: bar clears the camera; never a notch on an external display | Present | `edge-top-macbook-dark.png`, `edge-top-external-dark.png` |
| 14. MacBook, bar down a side | Present: the strip beside the camera is left to the menu bar and the rail holds the Workspaces | `edge-left-macbook-light.png` |
| 14. Rails: icon over value, stacked clock, no Bench or notices | Present | `edge-right-external-light.png` |
| 15. Network, Bluetooth, Teams (added after `PANELS.md`) | Present and themed | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-dark-btOff.png` |
| The real app on X11: every edge, a drawn notch, panels | Present | `orchid-linux/top-dark-anemone-cpu.png`, `orchid-linux/notch-light.png`, `orchid-linux/left-light-eucalyptus-cpu.png`, `orchid-linux/right-dark-marigold-memory.png`, `orchid-linux/bottom-dark-hydrangea-overview.png` |

**Missing: nothing.**

## Findings, by severity

1. **On a bottom edge the panel's shadow falls on the bar.** A panel that opens upward still casts its shadow downward, onto the island it came from. In light the island under the CPU panel goes from `#fbf5fd` to `#cfbfea`, a grey-lilac smear across half of it (`edge-bottom-external-light-cpu.png`, `edge-bottom-external-light-battery.png`). In dark the open clock's peach disc drops from `#fcb98b` to `#d09875` and its text dims, so the selected capsule looks switched off (`edge-bottom-external-dark-clock.png`, `edge-bottom-macbook-dark-clock.png`). The Bench card does the same to the clock (`s-light-bottom-bench.png`). The top edge is clean (`edge-top-external-dark-clock.png`). The prototype has it too. Fix: on a bottom edge cast the shadow upward, or clip it at the panel's lower edge.
2. **The battery's "Last 12 hours" tells charging from on battery by hue alone.** The two series share a shape, and in several palettes the hues merge for colour-blind eyes: Sakura dark ΔE 71, but 30 under protanopia and 12 under deuteranopia; Sakura light 82, 8 and 20; Marigold dark 42, 5 and 13; Anemone dark 47, 26 and 18; Anemone light 34, 23 and 20. Eucalyptus is only 39 to 41 with normal vision: mint beside pale teal (`palette-eucalyptus-dark-battery.png`, `palette-sakura-dark-battery.png`, `palette-marigold-dark-battery.png`). Every other state in the theme now has a second cue; this chart is the one left. Fix: mark charging bars by shape too, such as a hatch, a cap line or a bolt row under them.
3. **The light amber alert is 4.38:1 on its pill.** "68%" in `#8a5a00` on the tinted pill `#e8dbd3` (`s-light-alerts-top.png`, `s-light-alerts-left.png`); its icon is 4.44:1, which passes for an icon. Red on its pill is 6.69:1. Fix: a lighter tint or a darker amber inside the pill; 4.5:1 needs little.
4. **Light pastel fills sit under 3:1 against their own track.** AI meter 2.46:1, per-core and app bars 2.61:1, the sound slider 2.38:1, the battery gauge 2.96:1 (`p-light-aiUsage.png`, `p-light-cpu.png`, `p-light-volume.png`, `p-light-battery.png`). Against the panel they pass, at 3.07 to 3.69:1, and the figure beside each meter carries the value, so this is low. Fix: fill at about 88% of the colour instead of 78%.
5. **Marigold's `warn` is still its honey accent's neighbour** (round 2, finding 7). ΔE 39 in dark; 38 in light and 12 under deuteranopia (`palette-marigold-dark-cpu.png`, `palette-marigold-light-cpu.png`). The hatch, the pill and the chip carry it. Fix: move Marigold dark's `warn` towards orange-red, as light does.
6. **A critical figure on a rail loses its "%".** "▲ 94" sits above "68%" and "▲ 9%" in the same island (`s-dark-alerts-left.png`, `s-light-alerts-left.png`). Fix: keep the sign and tighten the triangle's gap, or drop the sign from every rail figure.

## Nitpicks

- AI usage rows: the "Resets in" values sit about 1 px lower than the "Left" figures beside them (`p-dark-aiUsage.png`).
- The legend explains the amber hatch as "Behind pace" but not the rose stripes of a stale meter two rows above it (`p-dark-aiUsage.png`).
- The Memory chart's peak dot floats beside its label, above the line; CPU's sits on the line (`p-dark-memory.png`).
- On an external display the Bench card hangs under the clock in the centre while the drop notice hangs under the Workspaces on the left (`s-dark-bench.png`, `s-dark-noticeDrop.png`).
- Overview cards are a third of the width for the first display and half for the second (`p-dark-overview.png`).
- Rails: icon-only readings take a full cell, so the island's rhythm is uneven (`edge-left-external-dark.png`).
- The hatched hot core reads muddy brown in light (`p-light-cpu.png`).
- Eucalyptus light draws charging in blue and on battery in green, the reverse of what the words suggest (`palette-eucalyptus-light-battery.png`).
- A stale figure on an open capsule is 4.46:1 in dark (`p-dark-aiUsage.png`, the bar's "90%").
- Real app on X11, 30 pt bar: the CPU figure sits 1 px high beside its icon (`orchid-linux/notch-light.png`).
- Real Linux data: rows of "0.0 GB", and a one-sample chart with its peak label against the now dot (`orchid-linux/right-dark-marigold-memory.png`). App formatting.
- Battery panel: title "Battery" over subtitle "Battery". Shared copy, out of scope.
- The prototype's edge rows and rails still lack the Network, Bluetooth and Teams capsules.

## Measured

| What | Dark | Light |
| --- | --- | --- |
| Ink on panel | 13.6:1 | 12.1:1 |
| Muted text on panel (labels, axes, ranks, resets, stale figures) | 7.0:1 | 6.0:1 |
| Muted text on the bar (date, empty Workspace) | 7.2:1 | 5.8:1 |
| Stale figure on an open capsule | 4.46:1 | 4.59:1 |
| Panel subtitle on the header tint | 6.0:1 | 5.4:1 |
| Plan chip text | 4.95:1 | 5.05:1 |
| `ok` chip text ("2 resets available") | 7.5:1 | 4.64:1 |
| Warning sentence on its card | 6.65:1 | 4.90:1 |
| Amber alert on its bar pill | 6.47:1 | 4.38:1 |
| Red alert on its bar pill | 4.88:1 | 6.69:1 |
| Outside-month days | 5.7:1 | 4.6:1 |
| Disabled Today | 5.4:1 | 3.65:1 |
| Clock glyph on its disc | 10.7:1 | 3.47:1 |
| AI meter fill on track; on panel | 6.26:1; 9.0:1 | 2.46:1; 3.07:1 |
| Per-core and app bar fill on track | 5.69:1 | 2.61:1 |
| Battery gauge fill on track | 7.75:1 | 2.96:1 |
| Battery history on panel: charging; on battery; low | 11.2; 8.2; 6.2:1 | 3.69; 3.25; 5.29:1 |
| Sound slider fill on track | 6.55:1 | 2.38:1 |
| CPU chart line on panel | 8.2:1 | 5.0:1 |

Across the six palettes every token used for text reaches 4.5:1 on its panel (lowest 4.6:1: `accent2` and `accent3` in Original light, `accent3` in Hydrangea light, `accent` in Marigold light). With normal vision `ok`, `warn` and `bad` are at least ΔE 51 apart in every palette and mode. Under protanopia and deuteranopia `warn` stays at least 37 from `ok` and 25 from `bad`; `ok` against `bad` falls to 16 to 21 under deuteranopia in dark and 22 to 28 under protanopia in light, where lightness, the pill and the triangle keep them apart. The six palettes read as curated: each has one clear lead colour, a second and a third that sit beside it, and state colours that stay the same family from palette to palette.
