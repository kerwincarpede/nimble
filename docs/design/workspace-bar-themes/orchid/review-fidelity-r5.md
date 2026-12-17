# Orchid: fidelity review, round 5

Reviewed on 17 December 2026 against the real build at `a7e2fdef`: the `orchid-final` frames (production frontend, recorded backend) and the top-level `orchid-linux` frames (the Tauri app on X11), compared with the approved prototype at `docs/design/workspace-bar-themes/orchid/index.html`, which I captured again for this round (89 frames, plus 64 with simulated protanopia and deuteranopia). Scores were set before any earlier review was opened.

**Verdict.** Faithful and shippable. The build matches the prototype frame for frame on every edge, display, panel and state, and nothing in PANELS.md is missing. Five of round 4's six findings are resolved and one is partly resolved. Two scores stay at 9.0, each for small defects: polish for loose dots on the icon-only AI rings and one anchoring mismatch, palettes for Marigold light's warning colour, which now reads as red.

## Scores

| Category | Score | What holds it under 9.5 | What would lift it |
| --- | --- | --- | --- |
| Visual appeal | 9.5 | — | — |
| Polish | 9.0 | Findings 2 and 5; nitpicks 1 to 4 | Remove the loose dots; hang Bench and the notice from the same place |
| Cohesiveness | 9.5 | — | — |
| Cleanliness | 9.5 | — | — |
| Usability | 9.5 | — | — |
| Ease of use | 9.5 | — | — |
| Palettes | 9.0 | Findings 1, 3 and 4 | A burnt-orange warn and a clearer crimson bad for Marigold light; a brighter bad in dark |

Lowest score 9.0.

## What became of round 4's findings

| # | Round 4 finding | Status | Proof |
| --- | --- | --- | --- |
| 1 | Two striped meters, one legend | **Resolved.** The legend now names "Stale: from an earlier check" with its own swatch, and shows only the swatches in use | `p-dark-aiUsage.png`, `p-light-aiUsage.png`, `q-dark-aiError.png`, `q-dark-aiWarn.png` |
| 2 | A bottom-edge panel casts its shadow upward | **Resolved.** The shadow is an even, light ambient one; no smudge above the top edge | `edge-bottom-external-light-cpu.png`, `edge-bottom-external-light-overview.png`, `edge-bottom-macbook-light-aiUsage.png` |
| 3 | Low-battery bars in the history have no shape | **Resolved.** Low bars carry a diagonal hatch, charging bars a detached cap, on-battery bars are plain | `p-light-battery.png`, `p-dark-battery.png`, `palette-sakura-dark-battery.png` |
| 4 | The 429 hero looks live | **Resolved.** The hero's meter is striped, its figure is neutral and its line reads "Resets 13:12 · Stale" | `q-dark-aiError.png`, `q-light-aiError.png` |
| 5 | Wired and Compressed are the same lightness | **Resolved.** Measured 2.1:1 in light (`#5c33ae` beside `#bf6431`) and 2.4:1 in dark (`#9969d4` beside `#fdba8c`) | `p-light-memory.png`, `p-dark-memory.png` |
| 6 | Accent beside state in three palettes | **Partly resolved.** Marigold dark's warn is now `#f9a410`: dE76 52 from its accent (was 42). Sakura's accent against bad is 43 in dark and 40 in light (was 32 and 25). The Original's rose against bad is 43 in dark (was 31). Marigold light paid for its move: warn is now `#8a2601`, which reads as red and sits 40 from bad (finding 1) | `palette-marigold-dark-aiUsage.png`, `palette-marigold-light-aiUsage.png`, `palette-sakura-dark-aiUsage.png` |

Round 4's nitpick about outline and filled triangles is fixed too: the bar error and the alerts both use the filled triangle (`s-dark-error.png`, `s-dark-alerts-top.png`).

## Differences from the prototype

Every panel, state, Bench card and notice I compared side by side matched in layout, colour and spacing. My prototype frames blocked Google Fonts, so Geist fell back there and type was judged from the real frames.

- The real bar has Network, Bluetooth and Teams capsules; the prototype's live desktop and edge close-ups have none. Its panel sheet has the three panels (`edge-top-external-dark.png` against the prototype's Live desktop).
- With percentages off, the real bar draws the AI marks as plain glyphs in rings with a loose dot beside each; the prototype's "Percentages off" state shows only the four readings, so this look was never approved (`s-dark-glyphs.png`, finding 2).
- MacBook with the bar down a side: the prototype starts the rail under a drawn menu bar; the real frames have no menu bar and start it 10 pt from the top (`edge-left-macbook-dark-overview.png`). Harness; check on a Mac.
- Wallpapers: the prototype draws Moonrise and Petal; the real frames use the harness backdrop (separate PR).
- The real Linux app has few readings, real data and the system's date order (`orchid-linux/top-light-sakura-clock.png`), as expected.

Shipped differences from PANELS.md, all deliberate or app-wide: the short date `Mon 14` on narrow displays and rails; Overview thumbnails are silhouettes without tones or initials; Empty is text and a dashed thumbnail, not a badge; Stale is text beside the plan chip; loading and empty Overview keep the full width; no notch tab (the strip beside the camera is left to the menu bar, which the brief allows); the AI not-configured copy reads "Add accounts to check in AI usage settings."

## PANELS.md checklist

Present means seen in a real-build frame. "Stills cannot show" covers interaction, motion, tooltips and accessible labels, which have their own tests.

| § | Item | Status | Proof |
| --- | --- | --- | --- |
| 0 | Capsules: Front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock, in their groups | Present | `edge-top-external-dark.png` |
| 0 | Windows never draws AI | Present | `s-dark-windows.png`, `s-light-windows.png` |
| 0 | Only Workspaces in the centre; zones | Present | `edge-top-external-light.png`, `edge-top-macbook-light.png` |
| 0 | Grouping into islands (app, Workspaces and AI · clock · readings) | Present | `edge-top-external-light.png` |
| 0 | Display awake cup, before Battery | Present | `s-dark-charging.png` |
| 0 | Bar error: warn icon and text; values give way beside a camera | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| 0 | Bar error text hidden on a rail | Present | `s-dark-error-left.png`, `s-light-error-left.png` |
| 0 | Narrow display: Memory and app icon only, smaller clock | Present (short date kept on purpose) | `s-dark-narrow.png` |
| 0 | Seven panels, no Front app panel; widths and gaps | Present | `p-dark-*.png` |
| 1 | Workspace states: current, showing elsewhere (ring), occupied (dot), empty (muted) | Present | `s-dark-elsewhere.png`, `s-light-elsewhere.png` |
| 1 | Slot labels | Present | `s-dark-overflow.png` |
| 1 | Overflow: nine slots and `+4` | Present | `s-dark-overflow.png` |
| 1 | Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-dark-off-mac.png` |
| 1 | Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png` |
| 1 | Accessible labels, tooltips, rim flash, sweep | Stills cannot show | — |
| 2 | Overview header; opens from the current Workspace | Present | `p-dark-overview.png`, `edge-top-macbook-dark-overview.png` |
| 2 | "Loading Workspaces…", "No Workspaces" | Present | `q-dark-overviewLoading.png`, `q-dark-overviewEmpty.png` |
| 2 | Layout picker: Tiles, Accordion, Scrolling, Zones, status line, Use default layout | Present | `p-dark-overview.png`; default state in `orchid-linux/bottom-dark-hydrangea-overview.png` |
| 2 | One section per display, current first | Present | `p-light-overview.png` |
| 2 | Card: thumbnail, name, window count, Current and Showing badges, Empty, shortcut key | Present (silhouettes; Empty as text) | `p-dark-overview.png` |
| 2 | Shortcut ⌥⇧T | Present | `p-dark-overview.png` |
| 2 | Keyboard in the grid; never opens on hover | Stills cannot show | — |
| 3 | CPU capsule: icon and percentage, or "—" | Present | `s-dark-full.png`, `q-dark-cpuFirst.png` |
| 3 | Title, subtitle, load chip: Normal, High, Very high; hidden with no reading | Present | `p-dark-cpu.png`, `q-dark-cpuHigh.png`, `q-dark-cpuCritical.png`, `q-dark-cpuFirst.png` |
| 3 | Hero, cores, performance and efficiency; "Per-core load" | Present | `p-dark-cpu.png`, `q-dark-cpuFirst.png` |
| 3 | History chart: grid at 100% and 50%, average line, peak label, axis | Present | `p-light-cpu.png` |
| 3 | Inspect readout "22 s ago: 49%" | Present | `q-dark-cpuInspect.png`, `q-light-cpuInspect.png` |
| 3 | "No samples yet" | Present | `q-dark-cpuFirst.png` |
| 3 | Per-core bars, hot core marked, Performance and Efficiency groups; ungrouped off macOS | Present | `p-dark-cpu.png`, `q-dark-cpuNoApps.png` |
| 3 | Top 10 apps: rank, tile, name, bar, value | Present | `p-dark-cpu.png` |
| 3 | "Measuring app CPU use…", "No active apps" | Present | `q-dark-cpuFirst.png`, `q-dark-cpuNoApps.png` |
| 3 | Open {monitor} ↗ and "Couldn't open {monitor}." | Present | `p-dark-cpu.png`, `q-dark-memError.png`, `q-dark-memPageFile.png` |
| 3 | A reading expires to "—" | Present | `q-dark-cpuFirst.png` |
| 4 | Memory capsule; icon only when narrow | Present | `edge-top-external-dark.png`, `s-dark-narrow.png` |
| 4 | Title, subtitle, pressure chip: Normal, warning, Critical, unavailable | Present | `p-light-memory.png`, `q-dark-memWarn.png`, `q-dark-memCritical.png`, `q-dark-memMeasuring.png` |
| 4 | Hero GB, "of 36 GB", "Installed memory unavailable" | Present | `p-light-memory.png`, `q-dark-memNoApps.png` |
| 4 | "Swap" and "Page file" | Present | `p-light-memory.png`, `q-dark-memPageFile.png` |
| 4 | Stacked track and breakdown (Apps, Wired, Compressed, Cached files) | Present | `p-light-memory.png` |
| 4 | Single used bar off macOS | Present | `q-dark-memPageFile.png`, `orchid-linux/right-dark-marigold-memory.png` |
| 4 | History in GB: top grid line, now dot, peak label, no average | Present | `p-light-memory.png` |
| 4 | Top 10 apps by memory | Present | `p-light-memory.png` |
| 4 | "Measuring app memory…", "No apps using memory" | Present | `q-dark-memMeasuring.png`, `q-dark-memNoApps.png` |
| 5 | Battery capsule: on battery, charging (bolt), full, low; hidden without a battery | Present | `edge-top-external-dark.png`, `s-dark-charging.png`, `s-dark-full.png`, `s-dark-low.png`, `q-dark-batteryNone.png` |
| 5 | Title, subtitle "Battery" or "Power adapter" | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| 5 | Chips: Fully charged, On power, Charging, Low battery, On battery | Present | `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png`, `q-dark-batteryCharge.png`, `q-dark-batteryLow.png`, `p-dark-battery.png` |
| 5 | Big percentage (red when low), gauge, "No battery" | Present | `q-dark-batteryLow.png`, `q-dark-batteryNone.png` |
| 5 | Status lines with estimates; "Fully charged"; "On power · not charging" | Present | `q-dark-batteryCharge.png`, `p-dark-battery.png`, `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png` |
| 5 | "estimating time" lines; Windows and Linux lines without an estimate | Not captured (shared copy) | — |
| 5 | Last 12 hours: 24 bars (charging, low, on battery), key, axis | Present | `p-light-battery.png` |
| 5 | Health: Maximum capacity, Cycle count, Condition, Temperature | Present | `p-dark-battery.png` |
| 5 | Display awake note with shortcut | Present | `q-dark-batteryCharge.png` |
| 6 | Volume capsule: speaker, muted X, "—" | Present | `s-dark-low.png`, `q-dark-soundNone.png` |
| 6 | Subtitle: output name, "Output name unavailable", "No sound output" | Present | `p-light-volume.png`, `q-dark-soundNoName.png`, `q-dark-soundNone.png` |
| 6 | Mute button, slider (dimmed when muted), value | Present | `q-dark-soundOne.png` |
| 6 | Error alert | Present (one message; the other four share the alert) | `q-light-soundError.png` |
| 6 | Output picker with glyphs and a check; none for one output | Present | `p-light-volume.png`, `q-dark-soundOne.png` |
| 7 | Clock capsule: date and time; stacked on a rail | Present | `edge-top-external-dark.png`, `edge-left-external-light-clock.png` |
| 7 | Today block: time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| 7 | Month header: Today (disabled), Previous, Next | Present | `p-light-clock.png` |
| 7 | Grid: Wk column, Monday first, six weeks, outside days dimmed, today marked | Present | `p-dark-clock.png` |
| 7 | "Clock unavailable" | Present | `q-dark-clockNone.png` |
| 7 | Paging through real months | Stills cannot show | — |
| 8 | AI capsule by provider: marks, percentages, stale faded, "—" | Present | `edge-top-external-dark.png`, `s-dark-aitones.png` |
| 8 | AI capsule lowest balance: ring, amber under 30%, red under 10%, stale dashed, "AI —" | Present | `s-dark-lowestOk.png`, `s-dark-lowest.png`, `s-dark-lowestBad.png`, `s-dark-lowestStale.png`, `s-dark-lowestNone.png` |
| 8 | Panel subtitle "Checked 2 min ago", Refresh, "Checking…" | Present | `p-dark-aiUsage.png`, `q-dark-aiFirst.png` |
| 8 | Column headings | Present | `p-dark-aiUsage.png` |
| 8 | Account sections: mark, name, plan chip, Stale, "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-dark-aiSignin.png` |
| 8 | Limit rows: meter in ok, warn and bad, pace marker, left, resets in; Unlimited; Antigravity groups | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| 8 | "Behind pace · runs out at 11:20" | Present | `p-dark-aiUsage.png` |
| 8 | "No reading. {message}", sign-in message | Present | `q-dark-aiSignin.png` |
| 8 | 429 note with "Next check at 10:54." | Present | `q-dark-aiError.png` |
| 8 | Refresh error alert | Present | `q-dark-aiRefreshError.png` |
| 8 | Not configured, first check | Present | `q-dark-aiEmpty.png`, `q-dark-aiFirst.png` |
| 8 | The rarer messages (HTTP 500, timed out, no limits and the rest); the Linux sentence | Not captured (shared copy in the same note) | — |
| 9 | Front app: icon and name; icon only when narrow and on rails; no panel | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-dark.png` |
| 10 | Display awake cup in the signal colour | Present | `s-light-charging.png` |
| 11 | Bench ears: plate, name, mode, settled / total | Present | `s-dark-bench.png` |
| 11 | Bench chin: running, cancelling, cancelled, success | Present | `s-dark-bench.png`, `s-dark-benchStop.png`, `s-dark-benchCancelled.png`, `s-dark-benchOk.png` |
| 11 | Problems: 2 problems, 1 unavailable, 1 window unplaced, Layout incomplete, with Details ↗ | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11 | Progress ring that becomes a check | Present | `s-light-benchOk.png` |
| 11 | With a notch, and on a bottom edge | Present | `s-dark-bench-mac.png`, `s-dark-bottom-bench.png` |
| 11 | Hidden on rails and while a panel is open; timing | Stills cannot show | — |
| 12 | Layout notice: drop, in the bar, all | Present | `s-dark-noticeDrop.png`, `s-dark-noticeBar.png`, `s-dark-noticeAll.png` |
| 12 | With a notch, and on a bottom edge | Present | `s-dark-noticeBar-mac.png`, `s-dark-bottom-noticeAll.png` |
| 13 | Panels open from their capsules, centred and kept on screen | Present | `edge-top-external-dark-cpu.png`, `edge-top-macbook-light-clock.png`, `edge-right-external-light-aiUsage.png` |
| 13 | Bottom bar opens upward | Present | `edge-bottom-external-light-overview.png`, `edge-bottom-macbook-dark-cpu.png` |
| 13 | Side bars open sideways, top-aligned, kept 10 pt inside the screen | Present | `edge-left-macbook-dark-overview.png`, `edge-right-macbook-dark-battery.png` |
| 13 | Hover, pin, Esc, focus, keyboard | Stills cannot show | — |
| 14 | Notch: Workspaces either side of the camera, centre zone moved to the ends | Present | `edge-top-macbook-dark.png`, `orchid-linux/notch-dark.png` |
| 14 | No notch drawn on an external display | Present | `edge-top-external-dark.png` |
| 14 | Rails: icon over value, stacked clock, three islands, no Bench or notice | Present | `edge-left-external-dark.png`, `edge-right-external-light.png` |
| 14 | Notch tab | Replaced on purpose: the rail holds the Workspaces | `edge-left-macbook-dark.png` |
| 15 | Nothing dropped or added beyond the bar's own widgets | Present (Network, Bluetooth and Teams joined the app after PANELS.md) | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-dark-btOff.png` |

**Missing: none.** Round 4's twelve unproven items are now all in frames. Still not captured, and shared copy in every theme: the "estimating time" battery lines, four of the five Sound error strings, and the rarer AI messages with the Linux sentence.

## Findings, by severity

All are low. None blocks shipping.

1. **Marigold light's warning reads as red.** Warn moved to `#8a2601` to clear the honey accent, and now sits dE76 40 from bad (`#5e0427`), 36 under deuteranopia, where the other palettes keep 48 to 56. "58% left", the behind-pace line and the display-awake cup all look like errors, and bad is so dark (13.4:1) that it reads as maroon ink (`palette-marigold-light-aiUsage.png`; prototype `?palette=Marigold&mode=light`, States). Hatch, pill and triangle still tell the states apart. Fix: a burnt orange near `#9a4a00` for warn and the crimson the other palettes use (`#8f0235`) for bad; accept the nearer accent, since hatch and pill carry warn. Holds palettes.
2. **Loose dots on the icon-only AI rings.** With percentages off, each AI ring has a 2 px dot floating outside it, at a different angle on each (`s-dark-glyphs.png`, `s-light-glyphs.png`). It reads as a rendering speck, nothing explains it, and the prototype's "Percentages off" state has no AI group, so it was never designed. Fix: drop the dot in this mode, or draw it as the tick on the ring that the percentage mode uses; add the AI group to the prototype's state. Holds polish.
3. **Critical is the quietest figure for protan eyes in dark.** Simulated protanopia turns bad (`#ff6f6b`) into a dull olive at 4.75:1 on the panel, against 7.8 for warn and 13.5 for ink, and the pill's tint goes neutral (prototype States, Original and Marigold dark). The triangle and weight remain, so it is told apart, but urgency inverts. Fix: lift dark bad towards `#ff8a84` and raise the pill tint a step. Holds palettes.
4. **Accent still beside state in two places.** Sakura's pink accent against bad is 43 in dark (33 under protanopia) and 40 in light; the Original's rose (Memory, AI) against bad is 43 in dark and 32 in light (`palette-sakura-dark-aiUsage.png`, `q-dark-memCritical.png`, `q-light-memCritical.png`). Pill, triangle and weight carry it. Fix: push Sakura's and the Original's bad a little towards orange-red. Holds palettes.
5. **Bench and the notice hang from different places.** On an external display the Bench card sits under the clock, in the middle, and the drop and all notices sit under the Workspaces island on the left (`s-dark-bench.png`, `s-dark-noticeDrop.png`, `s-dark-noticeAll.png`). Round a camera both centre. Fix: hang both from the Workspaces island, or both from the centre. Holds polish.
6. **The prototype has drifted from the app.** Its live bar lacks Network, Bluetooth and Teams, and its "Percentages off" state lacks AI. Regenerate it so the approved target shows what ships.

## Measured

- Text, from real-frame pixels: muted on island 7.2 (dark) and 5.8 (light); muted on panel 7.0 and 6.0; outside-month days 5.7 and 4.6; warn on its pill 6.5 and 5.0; bad on its pill 4.9 and 7.5; "Unlimited" 5.1 (light); clock glyph on its disc 10.7 and 3.5.
- Tokens from `palettes.json`, all six palettes in both modes: ink at least 12.0:1, muted at least 6.0, ok, warn and bad at least 5.6 (dark bad 5.9 to 6.1), accents at least 4.6, on-accent text at least 4.8.
- Light meter fills against the panel: Original AI 3.9, CPU 4.3, battery 5.0; the five named palettes 4.5 to 5.6.
- dE76, normal / protanopia / deuteranopia. Original dark: ok–warn 77/55/61, warn–bad 64/59/40, ok–bad 95/30/26. Original light: 70/53/62, 49/44/29, 77/26/36. Marigold light: 84/49/60, 40/40/36, 66/31/32. Lowest ok–bad anywhere is 18 (Hydrangea dark, deuteranopia), which leans on the triangle, the tinted pill and the hatch, all present.
- Marigold dark's accent against ok is 3 under protanopia, so the battery history there relies on the charging cap; the cap is there (`palette-marigold-dark-battery.png`).

## Nitpicks

1. Three alerts in a row leave the tinted pills almost touching (`s-dark-alerts-top.png`).
2. Window management off puts a grey tiles-off icon straight after the grey Nimble mark; the two read as a pair (`s-dark-off.png`).
3. In dark, a running Bench's app tile is dark on dark and nearly vanishes (`s-dark-bench.png`, `s-dark-benchStop.png`).
4. The empty Overview keeps the "Layout ⌥⇧T" hint with no picker to focus; the loading one drops it (`q-dark-overviewEmpty.png`, `q-dark-overviewLoading.png`).
5. An empty Memory chart labels its top line "100%" in a chart of GB (`q-dark-memNoApps.png`).
6. "Couldn't open Activity Monitor." stacks above the button and pushes it down (`q-dark-memError.png`).
7. Rails: readings without a value take a full cell, so the rhythm is uneven (`edge-left-external-dark.png`).
8. In dark the clock's solid peach disc is a second filled shape beside the mauve Workspace; in light it is a pale chip (`edge-top-external-dark.png`, `edge-top-external-light.png`).
9. Eucalyptus light draws charging in blue and on battery in green (`palette-eucalyptus-light-battery.png`).
10. The Page file frame's footer reads "Open Resource Monitor", a name PANELS.md does not list (`q-dark-memPageFile.png`). Sample data, most likely.
11. Real Linux data: a short Memory history leaves its peak label at the foot of an empty plot (`orchid-linux/right-dark-marigold-memory.png`). App formatting.
