# Orchid: fidelity review, round 4

Reviewed on 17 December 2026 against the real build at `4452c1e4`: the `orchid-final` frames (production frontend, recorded backend) and the top-level `orchid-linux` frames (the Tauri app on X11), compared with the approved prototype at `docs/design/workspace-bar-themes/orchid/index.html`. Scores were set before any earlier review was opened.

**Verdict.** Faithful and shippable. The build and the prototype match frame for frame, nothing in PANELS.md is missing, and five of round 3's six findings are resolved. What is left is small: three scores sit at 9.0 for a handful of low-severity defects, none of which blocks a release.

## Scores

| Category | Score | What holds it under 9.5 | What would lift it |
| --- | --- | --- | --- |
| Visual appeal | 9.5 | — | — |
| Polish | 9.0 | Findings 2 and 4; the outline and filled triangles (nitpick 1) | Soften or drop the upward shadow; make the 429 hero follow its row; one triangle style |
| Cohesiveness | 9.5 | — | — |
| Cleanliness | 9.5 | — | — |
| Usability | 9.0 | Findings 1, 3, 4 and 5 | Name the stale stripe in the legend; give low-battery bars a shape; mark a waiting hero as stale |
| Ease of use | 9.5 | — | — |
| Palettes | 9.0 | Findings 3 and 6 | Give low bars a shape cue; move Marigold dark's warn and Sakura's bad further from their accents |

Lowest score 9.0.

## What became of round 3's findings

| # | Round 3 finding | Status | Proof |
| --- | --- | --- | --- |
| 1 | On a bottom edge the panel's shadow falls on the bar | **Resolved.** The island under an open panel is `#faf4fb` against `#f7edf6` clear in light, and the open clock keeps its disc in dark. The shadow now falls upward instead, which leaves finding 2 | `edge-bottom-external-light-cpu.png`, `edge-bottom-external-dark-clock.png` |
| 2 | Battery history tells charging from on battery by hue alone | **Resolved.** Charging bars carry a detached cap, repeated in the key | `p-light-battery.png`, `palette-sakura-dark-battery.png`, `palette-marigold-dark-battery.png` |
| 3 | Light amber alert is 4.38:1 on its pill | **Resolved.** Measured 5.03:1 (`#80551e` on `#ece0dc`) | `s-light-alerts-top.png`, `s-light-lowest.png` |
| 4 | Light pastel fills under 3:1 against their track | **Resolved.** AI meter 3.17, core and app bars 3.43, battery gauge 3.97, sound slider 3.04 (only just) | `p-light-aiUsage.png`, `p-light-cpu.png`, `p-light-battery.png`, `p-light-volume.png` |
| 5 | Marigold's warn is its honey accent's neighbour | **Partly resolved.** Dark warn moved from `#de9d16` to `#d49824`: dE76 42 (was 39). Light is unchanged at 38, 12 under deuteranopia. Hatch and tinted pill carry the state, so it is low. Carried as finding 6 | `palette-marigold-dark-aiUsage.png`, `palette-marigold-light-aiUsage.png` |
| 6 | A critical figure on a rail loses its `%` | **Resolved.** `94%` and `9%` keep the sign; the triangle is a badge on the icon | `s-dark-alerts-left.png`, `s-light-alerts-left.png` |

## Differences from the prototype

The prototype draws the app's generated markup and CSS, and every panel, state, Bench card and notice I compared side by side matched in layout, colour and spacing. My prototype frames blocked Google Fonts, so Geist fell back there and type was judged from the real frames.

- The real bar has Network, Bluetooth and Teams capsules; the prototype's live desktop bar has none (`edge-top-external-dark.png` against the prototype's Live desktop). Its panel sheet does have the three panels.
- MacBook with the bar down a side: the prototype starts the rail under a drawn menu bar; the real frames have no menu bar and start it about 10 pt from the top (`edge-left-macbook-dark.png`). Harness; check on a Mac.
- Wallpapers: the prototype draws Moonrise and Petal; the real frames use the harness backdrop (separate PR).
- The upward shadow on a bottom edge (finding 2) is in the prototype too, so it is a design defect, not a drift.
- The real Linux app has few readings and real data (`orchid-linux/top-dark.png`), as expected.

Shipped differences from PANELS.md, all deliberate or app-wide: the short date `Mon 14` on narrow displays and rails; Overview thumbnails are silhouettes without tones or initials; Empty is text and a dashed thumbnail, not a badge; Stale is text beside the plan chip, not a badge; loading and empty Overview keep the full width; no notch tab (the rail holds the Workspaces and the strip beside the camera is left to the menu bar); AI not-configured copy reads "Add accounts to check in AI usage settings."

## PANELS.md checklist

Present means seen in a real-build frame. "Stills cannot show" items are interaction, motion, tooltips or accessible labels, which have their own tests.

| § | Item | Status | Proof |
| --- | --- | --- | --- |
| 0 | Capsules: Front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock, in their groups | Present | `edge-top-external-dark.png` |
| 0 | Grouping into islands (app, Workspaces and AI · clock · readings) | Present | `edge-top-external-light.png` |
| 0 | Display awake cup, before Battery | Present | `s-dark-charging.png` |
| 0 | Bar error: warn icon and text; values give way on a notch | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| 0 | Bar error text hidden on a rail | Not captured | — |
| 0 | Narrow display: Memory and app icon only, smaller clock | Present (short date kept on purpose) | `s-dark-narrow.png` |
| 0 | Seven panels, no Front app panel | Present | `p-dark-*.png` |
| 0 | Windows never draws AI | Not captured | — |
| 1 | Workspace states: current, showing elsewhere (ring), occupied (dot), empty (muted) | Present | `s-dark-elsewhere.png`, `s-light-elsewhere.png` |
| 1 | Overflow: nine slots and `+4` | Present | `s-dark-overflow.png` |
| 1 | Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-dark-off-mac.png` |
| 1 | Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png` |
| 1 | Labels, tooltips, rim flash, sweep | Stills cannot show | — |
| 2 | Overview header, layout picker (Tiles, Accordion, Scrolling, Zones), status line, Use default layout | Present | `p-dark-overview.png` |
| 2 | One section per display, current first | Present | `p-light-overview.png` |
| 2 | Card: thumbnail, name, window count, Current and Showing badges, Empty, shortcut key | Present (silhouettes; Empty as text) | `p-dark-overview.png` |
| 2 | "Loading Workspaces…", "No Workspaces" | Present | `q-light-overviewLoading.png`, `q-dark-overviewEmpty.png` |
| 2 | Shortcut hint ⌥⇧T | Present | `p-dark-overview.png` |
| 2 | Keyboard in the grid | Stills cannot show | — |
| 3 | CPU capsule: icon and percentage, or "—" | Present | `s-dark-full.png` |
| 3 | Title, subtitle, load chip: Normal, High, Very high | Present | `p-dark-cpu.png`, `q-light-cpuHigh.png`, `q-dark-cpuCritical.png` |
| 3 | Hero, cores, performance and efficiency | Present | `p-dark-cpu.png` |
| 3 | History chart: grid at 100% and 50%, average line, peak label, axis | Present | `p-light-cpu.png` |
| 3 | "No samples yet", "Per-core load", "Measuring app CPU use…" | Present | `q-dark-cpuFirst.png` |
| 3 | Per-core bars, hot core marked, Performance and Efficiency groups | Present | `p-dark-cpu.png` |
| 3 | Top 10 apps: rank, tile, name, bar, value | Present | `p-dark-cpu.png` |
| 3 | Open Activity Monitor ↗ and its failure message | Present | `p-dark-cpu.png`, `q-dark-memError.png` |
| 3 | Inspect readout, "No active apps", other monitor names | Not captured | — |
| 4 | Memory capsule; icon only when narrow | Present | `edge-top-external-dark.png`, `s-dark-narrow.png` |
| 4 | Title, subtitle, pressure chip: Normal, warning, Critical | Present | `p-light-memory.png`, `q-light-memWarn.png`, `q-dark-memCritical.png` |
| 4 | Hero GB, "of 36 GB", Swap line | Present | `p-light-memory.png` |
| 4 | Stacked track and breakdown (Apps, Wired, Compressed, Cached files) | Present | `p-light-memory.png` |
| 4 | Single used bar off macOS | Present | `orchid-linux/right-dark-marigold-memory.png` |
| 4 | History in GB: top grid line, now dot, peak label | Present | `p-light-memory.png` |
| 4 | Top 10 apps by memory | Present | `p-light-memory.png` |
| 4 | "Pressure unavailable", "Installed memory unavailable", "Page file", "Measuring app memory…", "No apps using memory" | Not captured | — |
| 5 | Battery capsule: on battery, charging (bolt), full, low | Present | `edge-top-external-dark.png`, `s-dark-charging.png`, `s-dark-full.png`, `s-dark-low.png` |
| 5 | Title, subtitle "Battery" or "Power adapter", chips On battery, Charging, Low battery | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png`, `q-light-batteryLow.png` |
| 5 | Chips Fully charged and On power | Not captured | — |
| 5 | Big percentage (red when low), status line with estimate, gauge | Present | `q-dark-batteryLow.png` |
| 5 | "No battery" | Present | `q-dark-batteryNone.png` |
| 5 | Last 12 hours: 24 bars, key, axis | Present | `p-light-battery.png` |
| 5 | Health: Maximum capacity, Cycle count, Condition, Temperature | Present | `p-dark-battery.png` |
| 5 | Display awake note with shortcut | Present | `q-dark-batteryCharge.png` |
| 6 | Volume capsule: speaker, muted X, "—" | Present | `s-dark-low.png`, `q-dark-soundNone.png` |
| 6 | Sound: output name, "No sound output" | Present | `p-light-volume.png`, `q-dark-soundNone.png` |
| 6 | Mute button, slider (dimmed when muted), value | Present | `q-dark-soundOne.png` |
| 6 | Error alert | Present | `q-light-soundError.png` |
| 6 | Output picker with glyphs and a check; none for one output | Present | `p-light-volume.png`, `q-dark-soundOne.png` |
| 6 | "Output name unavailable" | Not captured | — |
| 7 | Clock capsule: date and time; stacked on a rail | Present | `edge-top-external-dark.png`, `edge-left-external-dark.png` |
| 7 | Today block: time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| 7 | Month header: Today (disabled), Previous, Next | Present | `p-light-clock.png` |
| 7 | Grid: Wk column, Monday first, six weeks, outside days dimmed, today marked | Present | `p-dark-clock.png` |
| 7 | "Clock unavailable" | Present | `q-dark-clockNone.png` |
| 7 | Paging through real months | Stills cannot show | — |
| 8 | AI capsule by provider: marks, percentages, stale faded, "—" | Present | `edge-top-external-dark.png`, `s-dark-aitones.png` |
| 8 | AI capsule lowest balance: ring, amber under 30%, red under 10%, stale dashed, "AI —" | Present | `s-dark-lowestOk.png`, `s-dark-lowest.png`, `s-dark-lowestBad.png`, `s-dark-lowestStale.png`, `s-dark-lowestNone.png` |
| 8 | Panel subtitle "Checked 2 min ago", Refresh, "Checking…" | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| 8 | Column headings | Present | `p-dark-aiUsage.png` |
| 8 | Account sections: mark, name, plan chip, Stale, "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-light-aiSignin.png` |
| 8 | Limit rows: meter in ok, warn and bad, pace marker, left, resets in; Unlimited; Antigravity groups | Present | `p-dark-aiUsage.png`, `q-dark-aiWarn.png` |
| 8 | "Behind pace · runs out at 11:20" | Present | `p-dark-aiUsage.png` |
| 8 | "No reading. {message}", sign-in message | Present | `q-light-aiSignin.png` |
| 8 | 429 note with "Next check at 10:54." | Present | `q-dark-aiError.png` |
| 8 | Refresh error alert | Present | `q-dark-aiRefreshError.png` |
| 8 | Not configured, first check | Present | `q-dark-aiEmpty.png`, `q-dark-aiFirst.png` |
| 8 | Other error messages; the Linux sentence | Not captured | — |
| 9 | Front app: icon and name; icon only when narrow and on rails | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-dark.png` |
| 10 | Display awake cup in amber | Present | `s-light-charging.png` |
| 11 | Bench ears: plate, name, mode, settled / total | Present | `s-dark-bench.png` |
| 11 | Bench chin: running, cancelling, cancelled, success | Present | `s-dark-bench.png`, `s-dark-benchStop.png`, `s-dark-benchCancelled.png`, `s-dark-benchOk.png` |
| 11 | Problems: 2 problems, 1 unavailable, 1 window unplaced, Layout incomplete, with Details ↗ | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11 | Progress ring that becomes a check | Present | `s-light-benchOk.png` |
| 11 | With a notch, and on a bottom edge | Present | `s-dark-bench-mac.png`, `s-dark-bottom-bench.png` |
| 11 | Hidden on rails and while a panel is open; timing | Stills cannot show | — |
| 12 | Layout notice: drop, in the bar, all | Present | `s-dark-noticeDrop.png`, `s-dark-noticeBar.png`, `s-dark-noticeAll.png` |
| 12 | With a notch, and on a bottom edge | Present | `s-dark-noticeBar-mac.png`, `s-dark-bottom-noticeAll.png` |
| 13 | Panels open from their capsules, centred and kept on screen | Present | `edge-top-external-dark-cpu.png`, `edge-top-macbook-light-clock.png` |
| 13 | Bottom bar opens upward | Present | `edge-bottom-external-light-overview.png` |
| 13 | Side bars open sideways, top-aligned | Present | `edge-left-macbook-light-overview.png`, `edge-right-macbook-dark-clock.png` |
| 13 | Hover, pin, Esc, focus, keyboard | Stills cannot show | — |
| 14 | Notch: Workspaces either side of the camera, centre zone moved to the ends | Present | `edge-top-macbook-dark.png` |
| 14 | No notch drawn on an external display | Present | `edge-top-external-dark.png` |
| 14 | Rails: icon over value, stacked clock, three islands | Present | `edge-left-external-dark.png`, `edge-right-external-light.png` |
| 14 | Notch tab | Replaced on purpose: the rail holds the Workspaces | `edge-left-macbook-dark.png` |
| 15 | Nothing added beyond the bar's own widgets | Present (Network, Bluetooth and Teams joined the app after PANELS.md) | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-dark-btOff.png` |

**Missing: none.** Not captured, so unproven rather than missing: the bar error on a rail, Windows without AI, the CPU inspect readout, "No active apps", "No apps using memory", "Measuring app memory…", "Pressure unavailable", "Installed memory unavailable", "Page file", "Output name unavailable", the Fully charged and On power chips, and the rarer AI error messages.

## Findings, by severity

All are low. None blocks shipping.

1. **Two striped meters, one legend.** In the AI usage panel an amber hatch means behind pace and rose stripes mean stale, but the legend explains only "Behind pace". The two differ mainly by hue (`p-dark-aiUsage.png`, `p-light-aiUsage.png`, `q-dark-aiError.png`). Fix: add a "Stale" swatch to the legend, or show stale by fading alone. Holds usability.
2. **A bottom-edge panel casts its shadow upward.** Round 3's fix moved the shadow off the bar and onto the top of the panel, where it reads as a violet smudge above the top edge in light (`edge-bottom-external-light-overview.png`, `edge-bottom-external-light-cpu.png`; faint in `edge-bottom-external-dark-overview.png`). The prototype has it too. Fix: an even, lighter ambient shadow for panels that open upward. Holds polish.
3. **Low-battery bars in the history have no shape.** Charging now has a cap, but low is still only a colour, and in Sakura dark it is coral beside pink on-battery bars (dE76 32, 22 under protanopia: `palette-sakura-dark-battery.png`; also `palette-marigold-dark-battery.png`). Fix: a shorter or notched bar, or a dot under each low bar. Holds usability and palettes.
4. **The 429 hero looks live.** While Claude waits after a 429, its row is striped and marked "Waiting · 429", but the "Closest to its limit" card above shows the same stale 58% with a solid meter and "Resets 13:12" (`q-dark-aiError.png`, `q-light-aiError.png`). Fix: stripe the hero's meter and add "Waiting" to it, or lead with the closest live limit. Holds polish and usability.
5. **Wired and Compressed are the same lightness.** Adjacent segments of the Memory track measure 1.07:1 in light and 1.21:1 in dark, so they rely on hue and a 2 px gap (`p-light-memory.png`, `p-dark-memory.png`). The breakdown beside it gives the figures. Fix: order the segments so neighbours differ in lightness, or widen the gap. Holds usability.
6. **Accent beside state in three palettes.** Marigold dark's warn against its honey accent is dE76 42, and Marigold light is 38, 12 under deuteranopia (`palette-marigold-dark-aiUsage.png`, `palette-marigold-light-aiUsage.png`); Sakura's accent against bad is 32 in dark and 25 in light; the Original's rose against bad is 31 in dark (`q-dark-memCritical.png`). Tinted pills, triangles and hatches carry every state, so nothing is unreadable. Fix: move Marigold's warn towards orange-red and Sakura's bad towards crimson. Holds palettes.

## Measured

- Text on panels and islands: ink 11.6 to 13.9:1; muted 5.4 to 7.2:1; outside-month days 4.59 (light) and 5.71 (dark); disabled Today 3.65 (light, exempt). Alerts on tinted pills: bad 4.88 (dark) and 7.40 (light), warn 6.47 and 5.03.
- Palette tokens, all six in both modes: text at least 6.0:1, accents and states at least 4.6:1 on their panel, on-accent text at least 4.8:1.
- Meters in light: fill against panel 3.78 to 4.71; against track 3.04 to 3.97. Clock glyph on its disc 3.47 (light).
- ok, warn and bad, Original dark, dE76 normal / protanopia / deuteranopia: ok–warn 77/56/61, warn–bad 76/74/55, ok–bad 94/34/16. The last pair leans on the triangle and tinted pill, which are there.

## Nitpicks

- The bar error uses an outline triangle; alerts use a filled one (`s-dark-error.png`, `s-dark-alerts-top.png`).
- Window management off puts a grey tiles-off icon straight after the grey Nimble mark; the two read as a pair (`s-dark-off.png`).
- "Couldn't open Activity Monitor." stacks above the button, right-aligned, and pushes it down (`q-dark-memError.png`).
- The empty Overview keeps the "Layout ⌥⇧T" hint with no layout picker to focus (`q-dark-overviewEmpty.png`).
- Three alerts in a row leave the tinted pills almost touching (`s-dark-alerts-top.png`).
- Rails: readings without a value take a full cell, so the rhythm is uneven (`edge-left-external-dark.png`).
- In dark the clock's solid peach disc is a second filled shape beside the mauve Workspace (`edge-top-external-dark.png`).
- The Bench card hangs under the clock while the drop notice hangs under the Workspaces (`s-dark-bench.png`, `s-dark-noticeDrop.png`).
- Eucalyptus light draws charging in blue and on battery in green (`palette-eucalyptus-light-battery.png`).
- The sound slider's fill is 3.04:1 against its track in light, a bare pass (`p-light-volume.png`).
- Real Linux data: a one-sample Memory chart leaves its peak label at the foot of an empty plot (`orchid-linux/right-dark-marigold-memory.png`). App formatting.
- The prototype's live bar still lacks the Network, Bluetooth and Teams capsules.
