# Orchid: fidelity review, round 6

Reviewed on 17 December 2026 against the real build at `75878438`: the `orchid-final` frames (production frontend, recorded backend) and the top-level `orchid-linux` frames (the Tauri app on X11), compared with the approved prototype at `docs/design/workspace-bar-themes/orchid/index.html`, which I captured again for this round (200 frames in `.playwright-mcp/orchid-r6-proto/`, Geist served from the app's own bundle, nothing fetched beyond localhost). Scores were set before any earlier review was opened.

**Verdict.** Faithful and ready to ship. The build matches the prototype on every edge, display, panel and state I compared, and nothing in PANELS.md is missing. Four of round 5's six findings are resolved, one is closed as app-wide behaviour, and one remains open at nitpick weight. Only palettes stays under 9.5, for two small curation defects.

## Scores

| Category | Score | What holds it under 9.5 | What would lift it |
| --- | --- | --- | --- |
| Visual appeal | 9.5 | — | — |
| Polish | 9.5 | — | — |
| Cohesiveness | 9.5 | — | — |
| Cleanliness | 9.5 | — | — |
| Usability | 9.5 | — | — |
| Ease of use | 9.5 | — | — |
| Palettes | 9.0 | Findings 1 and 2 | Give Eucalyptus a non-green colour for "On battery"; give at least two palettes a second accent that is not violet |

Lowest score 9.0.

## What became of round 5's findings

| # | Round 5 finding | Status | Proof |
| --- | --- | --- | --- |
| 1 | Marigold light's warning reads as red | **Resolved.** Warn is now `#943e00`, a burnt orange, and bad `#74003f`. They sit dE76 55 apart (57 protanopia, 47 deuteranopia; was 40 / 40 / 36). The warn caption measures 5.9:1 on the hero | `palette-marigold-light-aiUsage.png` |
| 2 | Loose dots on the icon-only AI rings | **Resolved.** The bead now sits on the ring, in a gap cut for it, and the prototype's "Percentages off" state shows the AI group with a caption that explains it | `s-dark-glyphs.png`, `s-light-glyphs.png` |
| 3 | Critical is the quietest figure for protan eyes in dark | **Resolved.** Critical figures are drawn lighter than the token: `#ff8a88` in panels and `#fe9493` on the alert pill, 5.5:1 on the pill (was 4.9) and 5.0 under simulated protanopia. Warn is still a little louder there (6.0), but the triangle, pill and weight carry it | `q-dark-batteryLow.png`, `s-dark-alerts-top.png` |
| 4 | Accent still beside state in Sakura and the Original | **Still open, at nitpick weight.** Sakura's accent against bad is unchanged at dE76 43 in dark (33 protanopia) and 40 in light; the Original's rose against bad is 43 in dark and 38 in light (was 32). The tinted pill, triangle and weight tell them apart, which is the agreed rule | `palette-sakura-dark-aiUsage.png`, `q-light-memCritical.png` |
| 5 | Bench and the notice hang from different places | **Closed, not a theme defect.** Every theme hangs Bench progress from the bar's middle on an external display and opens the notice beside the Workspaces it describes, so both can show at once. The frames are unchanged | `s-dark-bench.png`, `s-dark-noticeDrop.png` |
| 6 | The prototype has drifted from the app | **Resolved.** The prototype's live bar and edge close-ups now carry Network, Bluetooth and Teams, and "Percentages off" has its AI group | prototype Live desktop and States against `edge-top-external-dark.png`, `s-dark-glyphs.png` |

## Differences from the prototype

Bars, rails, all ten panels, the panel states, Bench cards and notices matched in layout, colour, type and spacing wherever I set them side by side. What differs:

- **Wallpaper and windows.** The prototype draws Moonrise and Petal behind sample windows; the real frames use the harness backdrop (wallpapers are a separate PR). The backdrop stays violet under every palette, so Eucalyptus and Marigold sit on a colour they were not designed for (`palette-eucalyptus-dark-cpu.png`). Not scored.
- **MacBook, bar down a side.** The prototype starts the rail under a drawn menu bar; the real frames have no menu bar and start it 10 pt from the top (`edge-left-macbook-dark.png`). Harness; check on a Mac.
- **States the prototype does not show.** The real frames add several alerts at once, alerts and the error on a rail, Windows without AI, the chart readout, no apps, page file, pressure unavailable, output name unavailable, fully charged and on power. All look designed (`s-dark-alerts-top.png`, `s-dark-alerts-left.png`, `q-dark-cpuInspect.png`, `q-light-memPageFile.png`).
- **Prototype only.** At its 1360 px frame, the MacBook "in the bar" notice ends flush against the clock island. At a real 1512 pt MacBook there is room (`s-dark-noticeBar-mac.png`).
- **Real Linux app.** Few readings, real data, a short Memory history and the system's date order ("Thursday December 17"), as expected (`orchid-linux/top-light-sakura-clock.png`, `orchid-linux/right-dark-marigold-memory.png`).

Shipped differences from PANELS.md, all deliberate or app-wide: the short date `Mon 14` on narrow displays and rails; Overview thumbnails are silhouettes; Empty is text and a dashed thumbnail; Stale is text beside the plan chip; loading and empty Overview keep the full width; no notch tab (the strip beside the camera is left to the menu bar); Bench and notices are islands, not a black sleeve.

## PANELS.md checklist

Present means seen in a real-build frame this round. "Stills cannot show" covers interaction, motion, tooltips and accessible labels, which have their own tests.

| § | Item | Status | Proof |
| --- | --- | --- | --- |
| 0 | Capsules: Front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock, in their groups | Present | `edge-top-external-dark.png`, `edge-top-external-light.png` |
| 0 | Windows never draws AI | Present | `s-dark-windows.png`, `s-light-windows.png` |
| 0 | Zones; only Workspaces in the centre | Present | `edge-top-macbook-dark.png` |
| 0 | Grouping (app, Workspaces and AI · clock · readings) | Present | `edge-bottom-external-light.png` |
| 0 | Display awake cup, before Battery | Present | `s-dark-charging.png`, `s-light-charging.png` |
| 0 | Bar error: warn icon and text | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| 0 | Bar error text hidden on a rail | Present | `s-dark-error-left.png`, `s-light-error-left.png` |
| 0 | Narrow display: Memory and app icon only, smaller clock | Present (short date on purpose) | `s-dark-narrow.png`, `s-light-narrow.png` |
| 0 | Seven panels, no Front app panel; widths and gaps | Present | `p-dark-*.png`, `p-light-*.png` |
| 1 | Workspace states: current, showing elsewhere, occupied, empty | Present | `s-dark-elsewhere.png`, `s-light-elsewhere.png` |
| 1 | Slot labels | Present | `s-dark-overflow.png` |
| 1 | Overflow: nine slots and `+4` | Present | `s-dark-overflow.png`, `s-light-overflow.png` |
| 1 | Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-light-off-mac.png` |
| 1 | Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png`, `orchid-linux/notch-dark.png` |
| 1 | Accessible labels, tooltips, rim flash, sweep | Stills cannot show | — |
| 2 | Overview header; opens from the current Workspace | Present | `p-dark-overview.png`, `edge-top-macbook-dark-overview.png` |
| 2 | "Loading Workspaces…", "No Workspaces" | Present | `q-dark-overviewLoading.png`, `q-light-overviewEmpty.png` |
| 2 | Layout picker: Tiles, Accordion, Scrolling, Zones, status line, Use default layout | Present | `p-light-overview.png`; default state in `orchid-linux/bottom-dark-hydrangea-overview.png` |
| 2 | One section per display, current first | Present | `p-dark-overview.png` |
| 2 | Card: thumbnail, name, window count, Current, Showing, Empty, shortcut key | Present (silhouettes; Empty as text) | `p-dark-overview.png` |
| 2 | Shortcut ⌥⇧T | Present | `p-light-overview.png` |
| 2 | Keyboard in the grid; never opens on hover | Stills cannot show | — |
| 3 | CPU capsule: icon and percentage, or "—" | Present | `s-dark-full.png`, `q-dark-cpuFirst.png` |
| 3 | Title, subtitle, load chip: Normal, High, Very high; hidden with no reading | Present | `p-dark-cpu.png`, `q-dark-cpuHigh.png`, `q-dark-cpuCritical.png`, `q-dark-cpuFirst.png` |
| 3 | Hero, cores, performance and efficiency; "Per-core load" | Present | `p-dark-cpu.png`, `q-dark-cpuFirst.png` |
| 3 | History chart: grid at 100% and 50%, average line, peak label, axis | Present | `p-dark-cpu.png` |
| 3 | Inspect readout "22 s ago: 49%" | Present | `q-dark-cpuInspect.png`, `q-light-cpuInspect.png` |
| 3 | "No samples yet" | Present | `q-dark-cpuFirst.png` |
| 3 | Per-core bars, hot core marked, Performance and Efficiency; ungrouped off macOS | Present | `p-dark-cpu.png`, `q-dark-cpuNoApps.png` |
| 3 | Top 10 apps: rank, tile, name, bar, value | Present | `p-dark-cpu.png` |
| 3 | "Measuring app CPU use…", "No active apps" | Present | `q-dark-cpuFirst.png`, `q-dark-cpuNoApps.png` |
| 3 | Open {monitor} ↗ and "Couldn't open {monitor}." | Present | `p-dark-cpu.png`, `q-light-memError.png`, `q-light-memPageFile.png` |
| 3 | A reading expires to "—" | Present | `q-dark-cpuFirst.png`, `s-dark-full.png` |
| 4 | Memory capsule; icon only when narrow | Present | `edge-top-external-dark.png`, `s-dark-narrow.png` |
| 4 | Title, subtitle, pressure chip: Normal, warning, Critical, unavailable | Present | `p-light-memory.png`, `q-light-memWarn.png`, `q-light-memCritical.png`, `q-light-memMeasuring.png` |
| 4 | Hero GB, "of 36 GB", "Installed memory unavailable" | Present | `p-dark-memory.png`, `q-light-memNoApps.png` |
| 4 | "Swap" and "Page file" | Present | `p-dark-memory.png`, `q-light-memPageFile.png` |
| 4 | Stacked track and breakdown (Apps, Wired, Compressed, Cached files) | Present | `p-dark-memory.png`, `p-light-memory.png` |
| 4 | Single used bar off macOS | Present | `q-light-memPageFile.png`, `orchid-linux/right-dark-marigold-memory.png` |
| 4 | History in GB: top grid line, now dot, peak label, no average | Present | `p-light-memory.png` |
| 4 | Top 10 apps by memory | Present | `p-dark-memory.png` |
| 4 | "Measuring app memory…", "No apps using memory" | Present | `q-light-memMeasuring.png`, `q-light-memNoApps.png` |
| 5 | Battery capsule: on battery, charging (bolt), full, low; hidden without a battery | Present | `edge-top-external-dark.png`, `s-dark-charging.png`, `s-dark-full.png`, `s-dark-low.png`, `q-dark-batteryNone.png` |
| 5 | Title, subtitle "Battery" or "Power adapter" | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| 5 | Chips: Fully charged, On power, Charging, Low battery, On battery | Present | `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png`, `q-dark-batteryCharge.png`, `q-dark-batteryLow.png`, `p-dark-battery.png` |
| 5 | Big percentage (red when low), gauge, "No battery" | Present | `q-dark-batteryLow.png`, `q-dark-batteryNone.png` |
| 5 | Status lines with estimates; "Fully charged"; "On power · not charging" | Present | `q-dark-batteryCharge.png`, `p-dark-battery.png`, `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png` |
| 5 | "estimating time" lines; Windows and Linux lines without an estimate | Not captured (shared copy, same line) | — |
| 5 | Last 12 hours: 24 bars (charging, low, on battery), key, axis | Present | `p-dark-battery.png`, `p-light-battery.png` |
| 5 | Health: Maximum capacity, Cycle count, Condition, Temperature | Present | `p-dark-battery.png` |
| 5 | Display awake note with shortcut | Present | `q-dark-batteryCharge.png` |
| 6 | Volume capsule: speaker, muted X, "—" | Present | `s-dark-low.png`, `q-light-soundNone.png` |
| 6 | Subtitle: output name, "Output name unavailable", "No sound output" | Present | `p-dark-volume.png`, `q-light-soundNoName.png`, `q-light-soundNone.png` |
| 6 | Mute button, slider (dimmed when muted), value | Present | `q-light-soundOne.png` |
| 6 | Error alert | Present (one message; the other four share the alert) | `q-light-soundError.png` |
| 6 | Output picker with glyphs and a check; none for one output | Present | `p-light-volume.png`, `q-light-soundOne.png` |
| 7 | Clock capsule: date and time; stacked on a rail | Present | `edge-top-external-dark.png`, `edge-right-external-dark-clock.png` |
| 7 | Today block: time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| 7 | Month header: Today (disabled), Previous, Next | Present | `p-light-clock.png` |
| 7 | Grid: Wk column, Monday first, six weeks, outside days dimmed, today marked | Present | `p-dark-clock.png`, `orchid-linux/left-dark-clock.png` |
| 7 | "Clock unavailable" | Present | `q-light-clockNone.png` |
| 7 | Paging through real months | Stills cannot show | — |
| 8 | AI capsule by provider: marks, percentages, stale faded, "—" | Present | `edge-top-external-dark.png`, `s-dark-aitones.png` |
| 8 | AI capsule lowest balance: ring, amber under 30%, red under 10%, stale dashed, "AI —" | Present | `s-dark-lowestOk.png`, `s-dark-lowest.png`, `s-dark-lowestBad.png`, `s-dark-lowestStale.png`, `s-dark-lowestNone.png` |
| 8 | Panel subtitle "Checked 2 min ago", Refresh, "Checking…" | Present | `p-dark-aiUsage.png`, `q-dark-aiFirst.png`, `q-light-aiWarn.png` |
| 8 | Column headings | Present | `p-dark-aiUsage.png` |
| 8 | Account sections: mark, name, plan chip, Stale, "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-light-aiSignin.png` |
| 8 | Limit rows: meter in ok, warn and bad, pace marker, left, resets in; Unlimited; Antigravity groups | Present | `p-light-aiUsage.png`, `q-light-aiWarn.png` |
| 8 | "Behind pace · runs out at 11:20" | Present | `p-dark-aiUsage.png` |
| 8 | "No reading. {message}", sign-in message | Present | `q-light-aiSignin.png` |
| 8 | 429 note with "Next check at 10:54." | Present | `q-dark-aiError.png` |
| 8 | Refresh error alert | Present | `q-dark-aiRefreshError.png` |
| 8 | Not configured, first check | Present | `q-dark-aiEmpty.png`, `q-dark-aiFirst.png` |
| 8 | The rarer messages (HTTP 500, timed out, no limits and the rest); the Linux sentence | Not captured (shared copy in the same note) | — |
| 9 | Front app: icon and name; icon only when narrow and on rails; no panel | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-dark.png` |
| 10 | Display awake cup in the signal colour | Present | `s-dark-charging.png`, `s-light-charging.png` |
| 11 | Bench ears: plate, name, mode, settled / total | Present | `s-dark-bench.png` |
| 11 | Bench chin: running, cancelling, cancelled, success | Present | `s-dark-bench.png`, `s-dark-benchStop.png`, `s-dark-benchCancelled.png`, `s-dark-benchOk.png` |
| 11 | Problems: 2 problems, 1 unavailable, 1 window unplaced, Layout incomplete, with Details ↗ | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11 | Progress ring that becomes a check | Present | `s-light-benchOk-mac.png` |
| 11 | With a notch, and on a bottom edge | Present | `s-light-bench-mac.png`, `s-light-bottom-bench.png` |
| 11 | Hidden on rails and while a panel is open; timing | Stills cannot show | — |
| 12 | Layout notice: drop, in the bar, all | Present | `s-dark-noticeDrop.png`, `s-dark-noticeBar.png`, `s-dark-noticeAll.png` |
| 12 | With a notch, and on a bottom edge | Present | `s-dark-noticeBar-mac.png`, `s-light-bottom-noticeAll.png` |
| 13 | Panels open from their capsules, centred and kept on screen | Present | `edge-top-macbook-dark-aiUsage.png`, `edge-top-macbook-light-battery.png`, `edge-top-external-light-teams.png` |
| 13 | Bottom bar opens upward | Present | `edge-bottom-external-dark-cpu.png`, `edge-bottom-macbook-light-clock.png` |
| 13 | Side bars open sideways, top-aligned, kept inside the screen | Present | `edge-left-external-dark-overview.png`, `edge-right-macbook-light-aiUsage.png`, `edge-left-macbook-light-cpu.png` |
| 13 | Hover, pin, Esc, focus, keyboard | Stills cannot show | — |
| 14 | Notch: Workspaces either side of the camera, centre zone moved to the ends | Present | `edge-top-macbook-light.png`, `orchid-linux/notch-light.png` |
| 14 | No notch drawn on an external display | Present | `edge-top-external-dark.png` |
| 14 | Rails: icon over value, stacked clock, no Bench or notice | Present | `edge-left-external-dark.png`, `edge-right-external-light.png`, `s-dark-alerts-left.png` |
| 14 | Notch tab | Replaced on purpose: the rail holds the Workspaces | `edge-left-macbook-dark.png` |
| 15 | Nothing dropped or added beyond the bar's own widgets | Present (Network, Bluetooth and Teams joined the app after PANELS.md) | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-light-btOff.png` |

**Missing: none.** Not captured, and shared copy in every theme: the "estimating time" battery lines and the Windows and Linux lines without an estimate, four of the five Sound error strings, "Service recommended", and the rarer AI messages with the Linux sentence.

## Findings, by severity

Both are low. Neither blocks shipping.

1. **Eucalyptus cannot tell charging from on battery by colour.** In dark, "Charging" is mint (`#9df7b0`) and "On battery" is the pale teal accent (`#a3d2cd`): dE76 39, and 28 under deuteranopia, where the other palettes keep their accent far from green. Only the hairline cap on charging bars separates them. In light the roles look swapped: charging is steel blue (`#236682`) and on battery is green (`#207e5d`), so the neutral state wears the colour people read as "good" (`palette-eucalyptus-dark-battery.png`, `palette-eucalyptus-light-battery.png`). Fix: in Eucalyptus draw the on-battery bars in the second accent (lavender) in both modes. Holds palettes.
2. **Five palettes share one second accent.** Sakura, Hydrangea, Eucalyptus, Marigold and Anemone all use a violet for Memory and AI usage (light `#7655bd`, `#8746c0`, `#7f4995`, `#814085`, `#6d52a8`; dark all lilac). With the amber hero and green chips fixed too, the AI usage and Memory panels are almost the same picture in five of six palettes; only the Original's rose stands apart (`palette-sakura-light-aiUsage.png` beside `palette-marigold-light-aiUsage.png`, `palette-anemone-light-aiUsage.png`). The main accents are well chosen and distinct (`palette-*-dark-cpu.png`). Fix: give Marigold a fig that leans red-brown and Eucalyptus or Hydrangea a second accent from another family, keeping 3:1 on the panel. Holds palettes.

## Measured

- **Text, from real-frame pixels (Original).** Muted on an island 7.2 (dark) and 5.8 (light); muted on a panel 7.0 and 6.0; outside-month days 5.7 and 4.6; plan chip text 5.0 and 5.0; warn on its pill 6.5 and 5.0; bad on its pill 5.5 and 7.4; "12% behind pace" on the hero 6.7 and 4.9; "Unlimited" 9.1 and 5.1; clock glyph on its disc in light 3.5 (an icon, passes 3:1).
- **The other five palettes, from pixels.** Current Workspace numeral on its disc 4.6 (Marigold light) to 13.3; plan chip text 5.0 to 5.3; stale text in dark 7.2 to 7.6; warn caption on the light hero 4.8 to 5.9. Nothing under 4.5.
- **Tokens, all six palettes, both modes.** Ink at least 12.0:1, muted at least 6.0, the three accents at least 4.5 on the panel (so every icon and meter clears 3:1), ok, warn and bad at least 5.6, on-accent text at least 4.5.
- **dE76, normal / protanopia / deuteranopia.** Original dark: warn–bad 64 / 59 / 40, ok–bad 95 / 30 / 26. Marigold light: warn–bad 55 / 57 / 47, accent–warn 36 / 20 / 11 (the hatch carries it). Hydrangea dark ok–bad 87 / 35 / 18, the lowest pair anywhere; the triangle, tinted pill and hatch are all present there. Eucalyptus accent–ok 39 / 33 / 28 in dark, 41 / 35 / 32 in light (finding 1).
- **Non-colour cues, all seen.** Critical: triangle, tinted pill, heavier figure. Warning: tinted pill in the bar, diagonal hatch on meters and cores. Stale: striped meter, dashed ring, "Stale" in words. Low battery in the history: hatch; charging: a detached cap.

## Nitpicks

1. By provider, a warning or critical account gets a coloured figure (and a triangle when critical) but no tinted pill, unlike CPU, Memory, Battery and Lowest balance (`s-dark-aitones.png` beside `s-dark-lowestBad.png`).
2. An account with no reading loses its ring altogether, so the mark sits smaller than its neighbours (`s-dark-aitones.png`).
3. Sakura's pink and the Original's rose stay near bad (round 5's finding 4); cues carry it (`palette-sakura-dark-aiUsage.png`).
4. In the Original light, peach (Sound, Clock) and warn differ by dE76 of about 25 and far less for protan eyes; the pill carries it (`s-light-alerts-top.png`).
5. The chart readout sits at the middle of the axis, not under the cursor line (`q-light-cpuInspect.png`).
6. An empty Memory chart labels its top line "100%" in a chart of GB (`q-light-memNoApps.png`).
7. "Couldn't open Activity Monitor." stacks above the button and pushes it down (`q-light-memError.png`).
8. A running Bench's app tile casts a soft smear below it in light, and is dark on dark in dark (`s-light-bench-mac.png`, `s-dark-bench.png`).
9. In dark the clock's solid peach disc is a second filled shape beside the mauve Workspace; in light it is a pale chip (`edge-top-external-dark.png`, `edge-top-external-light.png`).
10. Three alerts in a row put red, amber and red pills side by side with 5 pt between them (`s-dark-alerts-top.png`).
11. Window management off puts a grey tiles-off icon straight after the grey Nimble mark (`s-dark-off.png`).
12. The empty Overview keeps the "Layout ⌥⇧T" hint with no picker to focus; the loading one drops it (`q-light-overviewEmpty.png`, `q-dark-overviewLoading.png`).
