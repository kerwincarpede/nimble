# Orchid: fidelity review, round 7

Reviewed on 17 December 2026 against the real build at `47f0ba18`: the `orchid-final` frames (production frontend, recorded backend) and the top-level `orchid-linux` frames (the Tauri app on X11), compared with the approved prototype at `docs/design/workspace-bar-themes/orchid/index.html`. I captured the prototype again for this round (200 frames in `.playwright-mcp/orchid-r7-proto/`, fonts served from the app's own bundle, nothing fetched beyond localhost). Scores were set before any earlier review was opened.

**Verdict.** Faithful, and it looks designed in every frame I opened. Nothing in PANELS.md is missing. Both of round 6's findings are resolved. What is left is small: one critical figure that misses 4.5:1 in dark, and Marigold's gold accent sitting close to the warning colour. They hold polish and palettes at 9.0.

## Scores

| Category | Score | What holds it under 9.5 | What would lift it |
| --- | --- | --- | --- |
| Visual appeal | 9.5 | — | — |
| Polish | 9.0 | Finding 1; nitpicks 1 and 2 | Draw the Lowest balance critical figure in the same lightened red as CPU and Battery |
| Cohesiveness | 9.5 | — | — |
| Cleanliness | 9.5 | — | — |
| Usability | 9.5 | — | — |
| Ease of use | 9.5 | — | — |
| Palettes | 9.0 | Findings 1 and 2 | Fix finding 1; move Marigold's open-capsule tint and hot core away from its gold |

Lowest score 9.0.

## What became of round 6's findings

| # | Round 6 finding | Status | Proof |
| --- | --- | --- | --- |
| 1 | Eucalyptus cannot tell charging from on battery by colour | **Resolved.** On battery is now the lilac second accent in dark and purple in light; charging stays mint (dark) and steel blue (light), still with its detached cap. Left over, at nitpick weight: "good" is green in dark and blue in light | `palette-eucalyptus-dark-battery.png`, `palette-eucalyptus-light-battery.png` |
| 2 | Five palettes share one violet second accent | **Resolved.** Second accents are now blue in Sakura (`#a6d0f7` / `#2a69b8`), magenta in Hydrangea (`#f7a9da` / `#b0379a`), blue in Marigold (`#9cd0d8` / `#4459ad`), and violet only in Eucalyptus and Anemone. The AI usage and Memory panels no longer look alike across palettes | `palette-sakura-light-aiUsage.png`, `palette-hydrangea-light-memory.png`, `palette-marigold-dark-memory.png` |

Round 6's nitpicks, from this round's frames: 1 (By provider alerts get no tinted pill), 2 (an account with no reading loses its ring), 5 (readout sits mid-axis), 6 ("100%" on an empty GB chart), 7 (the monitor error pushes the button down), 8 (Bench app tile dark on dark), 10 (three alert pills in a row), 11 (two grey icons when management is off) and 12 (empty Overview keeps the layout hint) are unchanged and stay nitpicks. 3, 4 and 9 are the approved character and are dropped.

## Differences from the prototype

Bars on four edges and both displays, the rails, all ten panels, the panel states, the Bench cards and the notices match the prototype in layout, colour, type and spacing wherever I set them side by side (`edge-top-external-dark.png` against the prototype's live desktop; `p-dark-*.png` against its panel sheet; `p-dark-overview.png` against its Overview). What differs:

- **Backdrop.** The real frames use the harness backdrop, not Moonrise or Petal, and have no sample windows. It stays violet under every palette. Not scored.
- **MacBook, bar on another edge.** The prototype draws the system menu bar beside the camera; the harness has none, so rails start 10 pt from the top (`edge-right-macbook-dark.png`). Check on a Mac.
- **Real frames show more.** Several alerts at once, alerts and the error on a rail, Windows without AI, the chart readout, no apps, page file, pressure unavailable, output name unavailable, fully charged, on power (`s-dark-alerts-top.png`, `s-dark-alerts-left.png`, `s-dark-error-left.png`, `q-light-cpuInspect.png`, `q-dark-memPageFile.png`). All look designed.
- **Prototype only.** At its 1360 px frame the MacBook "in the bar" notice runs into the clock island and clips its disc. The real build at 1512 pt has clear room (`s-dark-noticeBar-mac.png`). The page should be fixed, not the app.
- **Real Linux app.** Few readings, real data, a generic front-app icon and slightly looser letter spacing from WebKitGTK (`orchid-linux/left-light-eucalyptus-cpu.png`, `orchid-linux/notch-dark-overview.png`). The island shapes, sleeve split and panel anchoring match.

Deliberate or app-wide differences from PANELS.md, not counted: the short date `Mon 14`; silhouette thumbnails; Empty as text with a dashed thumbnail; Stale as text beside the plan chip; full-width loading and empty Overview; no notch tab (the strip beside the camera is left to the menu bar); Bench and notices as islands.

## PANELS.md checklist

Present means I saw it in a real-build frame this round. "Stills cannot show" covers interaction, motion, tooltips and accessible labels, which have their own tests.

| § | Item | Status | Proof |
| --- | --- | --- | --- |
| 0 | Capsules: Front app, Workspaces, CPU, Memory, AI usage, Battery, Volume, Clock, in their groups | Present | `edge-top-external-dark.png`, `edge-top-external-light.png` |
| 0 | Windows never draws AI | Present | `s-dark-windows.png`, `s-light-windows.png` |
| 0 | Zones; only Workspaces in the centre | Present | `edge-top-macbook-dark.png` |
| 0 | Grouping; Workspaces stand alone round the camera | Present | `edge-top-macbook-light.png` |
| 0 | Display awake cup, before Battery | Present | `s-dark-charging.png`, `s-light-charging.png` |
| 0 | Bar error: warn icon and text | Present | `s-dark-error.png`, `s-light-error-mac.png` |
| 0 | Bar error text hidden on a rail | Present | `s-dark-error-left.png`, `s-light-error-left.png` |
| 0 | Narrow display: Memory and app icon only, smaller clock | Present (short date on purpose) | `s-dark-narrow.png`, `s-light-narrow.png` |
| 0 | Panels and sizes; no Front app panel | Present | `p-dark-*.png`, `p-light-*.png` |
| 1 | Workspace data and slot labels | Present | `s-dark-overflow.png` |
| 1 | Current, showing elsewhere, occupied, empty | Present | `s-dark-elsewhere.png`, `s-light-elsewhere.png` |
| 1 | Overflow: nine slots and `+4` | Present | `s-dark-overflow.png`, `s-light-overflow.png` |
| 1 | Window management off: tiles-off icon | Present | `s-dark-off.png`, `s-light-off-mac.png` |
| 1 | Notch split, ceil(n/2) on the left | Present | `edge-top-macbook-dark.png`, `orchid-linux/notch-dark.png` |
| 1 | Accessible labels, tooltips, rim flash, sweep | Stills cannot show | — |
| 2 | Header "Workspaces overview"; opens from the current Workspace | Present | `p-dark-overview.png`, `edge-top-macbook-light-overview.png` |
| 2 | "Loading Workspaces…", "No Workspaces" | Present | `q-light-overviewLoading.png`, `q-light-overviewEmpty.png` |
| 2 | Layout picker: "Layout for 2", Tiles, Accordion, Scrolling, Zones, status line, Use default layout | Present | `p-light-overview.png`; default state in `orchid-linux/notch-dark-overview.png` |
| 2 | One section per display, current first | Present | `p-dark-overview.png` |
| 2 | Card: thumbnail, name, window count, Current, Showing, Empty, shortcut key | Present (silhouettes; Empty as text) | `p-dark-overview.png`, `p-light-overview.png` |
| 2 | Shortcut ⌥⇧T; keyboard in the grid; never opens on hover | Key present; the rest stills cannot show | `p-light-overview.png` |
| 3 | CPU capsule: icon and percentage, or "—" | Present | `edge-top-external-dark.png`, `s-dark-full.png` |
| 3 | Title, subtitle, load chip: Normal, High, Very high; hidden with no reading | Present | `p-dark-cpu.png`, `q-dark-cpuHigh.png`, `q-dark-cpuCritical.png`, `q-dark-cpuFirst.png` |
| 3 | Hero; cores; performance and efficiency; "Per-core load" | Present | `p-dark-cpu.png`, `q-dark-cpuFirst.png` |
| 3 | History chart: grid at 100% and 50%, dashed average, peak label, axis | Present | `p-dark-cpu.png`, `p-light-cpu.png` |
| 3 | Inspect readout "22 s ago: 49%" | Present | `q-light-cpuInspect.png` |
| 3 | "No samples yet" | Present | `q-dark-cpuFirst.png` |
| 3 | Per-core bars, hot core marked, Performance and Efficiency; ungrouped off macOS | Present | `p-dark-cpu.png`, `q-light-cpuNoApps.png` |
| 3 | Top 10 apps: rank, tile, name, bar, value | Present | `p-dark-cpu.png` |
| 3 | "Measuring app CPU use…", "No active apps" | Present | `q-dark-cpuFirst.png`, `q-light-cpuNoApps.png` |
| 3 | Open {monitor} ↗; "Couldn't open {monitor}." | Present | `p-dark-cpu.png`, `q-light-memError.png`, `q-dark-memPageFile.png` |
| 3 | A reading expires to "—" | Present | `q-dark-cpuFirst.png`, `s-dark-full.png` |
| 4 | Memory capsule; icon only when narrow; "—" | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `q-dark-memNoApps.png` |
| 4 | Title, subtitle, pressure chip: Normal, warning, Critical, unavailable; hidden off macOS | Present | `p-light-memory.png`, `q-light-memWarn.png`, `q-light-memCritical.png`, `q-dark-memMeasuring.png`, `q-dark-memPageFile.png` |
| 4 | Hero GB, "of 36 GB", "Installed memory unavailable" | Present | `p-dark-memory.png`, `q-dark-memNoApps.png` |
| 4 | "Swap" and "Page file" | Present | `p-dark-memory.png`, `q-dark-memPageFile.png` |
| 4 | Stacked track and breakdown (Apps, Wired, Compressed, Cached files) | Present | `p-dark-memory.png`, `p-light-memory.png` |
| 4 | Single used bar off macOS | Present | `q-dark-memPageFile.png`, `orchid-linux/right-dark-marigold-memory.png` |
| 4 | History in GB: top grid line, now dot, peak label, no average | Present | `p-light-memory.png` |
| 4 | Top 10 apps by memory | Present | `p-dark-memory.png` |
| 4 | "Measuring app memory…", "No apps using memory" | Present | `q-dark-memMeasuring.png`, `q-dark-memNoApps.png` |
| 4 | Monitor footer | Present | `p-dark-memory.png` |
| 5 | Battery capsule: on battery, charging (bolt), full, low; hidden without a battery | Present | `edge-top-external-dark.png`, `s-dark-charging.png`, `s-dark-full.png`, `s-dark-low.png`, `q-dark-batteryNone.png` |
| 5 | Title; subtitle "Battery" or "Power adapter" | Present | `p-dark-battery.png`, `q-dark-batteryCharge.png` |
| 5 | Chips: Fully charged, On power, Charging, Low battery, On battery | Present | `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png`, `q-dark-batteryCharge.png`, `q-dark-batteryLow.png`, `p-dark-battery.png` |
| 5 | Big percentage (red when low), status line, gauge; "No battery" | Present | `q-light-batteryLow.png`, `q-dark-batteryNone.png` |
| 5 | Status lines with estimates; "Fully charged"; "On power · not charging" | Present | `q-dark-batteryCharge.png`, `p-dark-battery.png`, `q-dark-batteryCharged.png`, `q-dark-batteryOnPower.png` |
| 5 | "estimating time" lines; Windows and Linux lines without an estimate | Not captured (shared copy in the same line) | — |
| 5 | Last 12 hours: 24 bars (charging, low, on battery), key, axis | Present | `p-dark-battery.png`, `p-light-battery.png` |
| 5 | Health: Maximum capacity with mini bar, Cycle count, Condition, Temperature | Present | `p-dark-battery.png` |
| 5 | Display awake note with shortcut | Present | `q-dark-batteryCharge.png`, `q-light-batteryCharge.png` |
| 6 | Volume capsule: speaker, muted X, "—" | Present | `s-dark-low.png`, `q-dark-soundNone.png` |
| 6 | Subtitle: output name, "Output name unavailable", "No sound output" | Present | `p-dark-volume.png`, `q-dark-soundNoName.png`, `q-dark-soundNone.png` |
| 6 | Mute button, slider (dimmed when muted), value | Present | `p-light-volume.png`, `q-dark-soundOne.png` |
| 6 | Error alert | Present (one message; the others share the alert) | `q-dark-soundError.png` |
| 6 | Output picker with glyphs and a check; none for one output | Present | `p-light-volume.png`, `q-dark-soundOne.png` |
| 7 | Clock capsule: date and time; stacked on a rail | Present | `edge-top-external-dark.png`, `edge-left-external-dark.png` |
| 7 | Today block: time, "Monday 14 December", "Week 51" | Present | `p-dark-clock.png` |
| 7 | Month header: Today (disabled), Previous, Next | Present | `p-light-clock.png` |
| 7 | Grid: Wk column, Monday first, six weeks, outside days dimmed, today marked | Present | `p-dark-clock.png`, `p-light-clock.png` |
| 7 | "Clock unavailable" | Present | `q-light-clockNone.png` |
| 7 | Paging through real months | Stills cannot show | — |
| 8 | AI capsule by provider: marks, percentages, stale faded, "—" | Present | `edge-top-external-dark.png`, `s-dark-aitones.png` |
| 8 | AI capsule lowest balance: ring, amber under 30%, red under 10%, stale dashed, "AI —" | Present | `s-dark-lowestOk.png`, `s-dark-lowest.png`, `s-dark-lowestBad.png`, `s-dark-lowestStale.png`, `s-dark-lowestNone.png` |
| 8 | Shortest limit shown | Present | `p-dark-aiUsage.png` beside its capsule |
| 8 | Panel subtitle "Checked 2 min ago"; Refresh; "Checking…" | Present | `p-dark-aiUsage.png`, `q-dark-aiFirst.png`, `q-dark-aiWarn.png` |
| 8 | Column headings | Present ("Even pace" over the meter) | `p-dark-aiUsage.png` |
| 8 | Account sections: mark, name, plan chip, Stale, "2 resets available", "No resets" | Present | `p-dark-aiUsage.png`, `q-dark-aiSignin.png` |
| 8 | Limit rows: meter in ok, warn and bad, pace marker, left, resets in; Unlimited; Antigravity groups | Present | `p-light-aiUsage.png`, `q-dark-aiWarn.png` |
| 8 | "Behind pace · runs out at 11:20" | Present | `p-dark-aiUsage.png` |
| 8 | "No reading. {message}"; sign-in message | Present | `q-dark-aiSignin.png` |
| 8 | 429 note with "Next check at 10:54." | Present | `q-dark-aiError.png` |
| 8 | Refresh error alert | Present | `q-dark-aiRefreshError.png` |
| 8 | Not configured; first check | Present | `q-dark-aiEmpty.png`, `q-dark-aiFirst.png` |
| 8 | The rarer messages (HTTP 500, timed out, no limits and the rest); the Linux sentence | Not captured (shared copy in the same note) | — |
| 8 | Settings side | Not in the bar | — |
| 9 | Front app: icon and name; icon only when narrow and on rails; no panel | Present | `edge-top-external-dark.png`, `s-dark-narrow.png`, `edge-left-external-dark.png` |
| 10 | Display awake cup in the signal colour | Present | `s-dark-charging.png`, `s-light-charging.png` |
| 11 | Bench ears: plate, name, mode, settled / total | Present | `s-dark-bench.png` |
| 11 | Bench chin: running, cancelling, cancelled, success | Present | `s-dark-bench.png`, `s-dark-benchStop.png`, `s-dark-benchCancelled.png`, `s-dark-benchOk.png` |
| 11 | Problems: 2 problems, 1 unavailable, 1 window unplaced, Layout incomplete, with Details ↗ | Present | `s-dark-benchBad.png`, `s-dark-benchUnavailable.png`, `s-dark-benchUnplaced.png`, `s-dark-benchLayout.png` |
| 11 | Progress ring that becomes a check | Present | `s-light-benchOk-mac.png` |
| 11 | With a notch; on a bottom edge | Present | `s-light-bench-mac.png`, `s-light-bottom-bench.png` |
| 11 | Hidden on rails and while a panel is open; timing | Stills cannot show | — |
| 12 | Layout notice: drop, in the bar, all | Present | `s-dark-noticeDrop.png`, `s-dark-noticeBar.png`, `s-dark-noticeAll.png` |
| 12 | With a notch; on a bottom edge | Present | `s-dark-noticeBar-mac.png`, `s-dark-noticeAll-mac.png`, `s-dark-bottom-noticeDrop.png` |
| 13 | Panels open from their capsules, centred and kept on screen | Present | `edge-top-macbook-light-*.png` |
| 13 | Bottom bar opens upward | Present | `edge-bottom-external-light-*.png` |
| 13 | Side bars open sideways, top-aligned, kept inside the screen | Present | `edge-left-external-dark-*.png`, `edge-right-macbook-dark-*.png` |
| 13 | Hover, pin, Esc, focus, keyboard | Stills cannot show | — |
| 14 | Notch: Workspaces either side of the camera, centre zone moved to the ends | Present | `edge-top-macbook-light.png`, `orchid-linux/notch-light.png` |
| 14 | No notch drawn on an external display | Present | `edge-top-external-dark.png` |
| 14 | Notch tab | Replaced on purpose: the rail holds the Workspaces | `edge-left-macbook-dark.png` |
| 14 | Rails: icon over value, stacked clock, icon-only app, no error text | Present | `edge-left-external-dark.png`, `edge-right-external-light.png`, `s-dark-alerts-left.png` |
| 15 | Nothing dropped or added beyond the bar's own widgets | Present (Network, Bluetooth and Teams joined the app after PANELS.md) | `p-dark-network.png`, `p-dark-bluetooth.png`, `p-dark-teams.png`, `q-light-btOff.png` |

**Missing: none.** Not captured, and shared copy in every theme: the "estimating time" battery lines, the Windows and Linux battery lines without an estimate, four of the five Sound error strings, "Service recommended", and the rarer AI messages with the Linux sentence.

## Findings, by severity

Both are low. Neither blocks shipping.

1. **Lowest balance's critical figure misses 4.5:1 in dark.** In the Lowest balance capsule the critical "8%" is the raw bad token `#ff6f6b` on its rouge pill `#542d3d`: 4.25:1. CPU and Battery in the same state, on the same pill, use the lightened `#fe9493` at 5.5:1, so two reds sit on one bar (`s-dark-lowestBad.png`, `s-dark-alerts-top.png`). Round 6's fix for critical figures did not reach this capsule. The triangle and pill are there, so it is still read, but it is body-size text under the bar. Fix: give `.bar-ai-reading[data-tone="bad"] .bar-ai-value` the same `--alert-ink`. Light is fine (7.2:1). Holds polish and palettes.
2. **Marigold's gold sits beside the warning colour.** In Marigold dark the open CPU capsule is tinted gold and its figure stays ink, which is close to the amber warn pill; and the pale-gold cores stand next to the amber hot core, told apart only by the hatch (`palette-marigold-dark-cpu.png`). In Marigold light the olive accent and the burnt-orange warn are 13 apart in OKLab and 8.5 under deuteranopia, the closest accent-to-state pair in any palette (Eucalyptus light accent to ok is 11.0, 8.6 under deuteranopia, for the same reason). The hatch, pill and weight carry it, which is the agreed rule, so this is low. Fix: in Marigold use the blue second accent for the open-capsule tint, or push warn towards red-orange in dark as light already does. Holds palettes.

## Measured

- **Text, from real-frame pixels (Original).** Muted on an island 7.2 (dark) and 5.8 (light); muted on a panel 7.0 and 6.0; muted on the hero card 4.8 and 4.8; plan chip text 5.0 and 5.0; outside-month days 5.7 and 4.6; warn figure on its bar pill 6.5 and 5.0; bad figure on its bar pill 5.5 and 7.4 (CPU, Battery) but **4.25** in dark for Lowest balance; "12% behind pace" on the hero 6.7 and 4.9; hero warn 7.8 and 5.3; hero bad 6.5 and 9.2; "Waiting · 429" and "Needs sign-in" chips 7.0 and 5.4; "2 resets available" 7.5 and 4.6; "Unlimited" 9.1 and 5.1; Bench titles 8.8 / 11.2 / 6.1 (warn, ok, bad) in dark and 5.7 / 5.9 / 9.5 in light; Bench "→ Switch" 9.0 and 4.49. Disabled "Today" is 5.3 and 3.7 (disabled, exempt).
- **Icons and meters (Original).** Bar icons 8.3 to 11.6 in dark; in light CPU 4.9, Memory 4.4, Bluetooth 4.3, Battery 5.7, Volume 4.5, clock glyph on its disc 3.5. AI meter fill against its track 6.3 and 3.1; app bar 8.2 and 4.3; CPU line 8.2 and 5.0. All clear 3:1.
- **Tokens, all six palettes, both modes.** Ink at least 12.0:1 on the panel, muted at least 6.0, ok at least 5.6, warn at least 5.6, bad at least 5.9, every accent at least 4.5 (Original light rose 4.49), on-accent text at least 4.6.
- **ok, warn, bad apart (OKLab distance × 100; normal / protanopia / deuteranopia).** Lowest pairs: ok–warn 15.6 / 11.1 / 12.1; warn–bad 16.1 / 17.2 / 10.0 (Hydrangea light); ok–bad 24.2 / 14.8 / 10.3. Every pair stays above 10 under both simulations, several times a just-noticeable difference, in every palette and mode.
- **Non-colour cues, all seen.** Critical: triangle, tinted pill, heavier figure (`s-light-alerts-top.png`, `s-dark-alerts-left.png`). Warning: tinted pill in the bar, diagonal hatch on meters and cores (`p-light-aiUsage.png`, `p-dark-cpu.png`). Stale: striped meter, dashed ring, "Stale" in words. Low battery in the history: hatch; charging: a detached cap. A warning hero in a panel has colour and its chip's words only, no shape (`q-light-memWarn.png`).

Palettes, curation: six clearly different moods, each with its own selected-Workspace colour, chart line and second accent, in both modes (`palette-*-dark-cpu.png`, `palette-*-light-aiUsage.png`). Anemone's ink-black selection in light is the boldest; Marigold light's olive is the least pastel.

## Nitpicks

1. Bench "→ Switch" in the Original light is `#cb3b88` on `#fdfaff`, 4.49:1, a hair under 4.5 (`s-light-bench-mac.png`).
2. On a MacBook the "in the bar" notice puts its glyph hard against the camera with an empty stretch of island to its left, and the name alone on the other side (`s-dark-noticeBar-mac.png`).
3. By provider, a warning or critical account gets a coloured figure and a triangle but no tinted pill, unlike every other alert (`s-dark-aitones.png` beside `s-dark-lowestBad.png`).
4. An account with no reading loses its ring, so its mark sits smaller than its neighbours (`s-dark-aitones.png`).
5. Eucalyptus draws "good" in green in dark and blue in light (`palette-eucalyptus-dark-battery.png`, `palette-eucalyptus-light-battery.png`).
6. The Overview's first display fills thirds and leaves a hole in its second row, while the second display stretches two cards to halves (`p-dark-overview.png`).
7. Memory while measuring keeps four legend rows of dashes under an empty track (`q-dark-memMeasuring.png`); an empty Memory chart labels its top line "100%" (`q-dark-memNoApps.png`).
8. The "100%" axis label hangs under its grid line while "50%" sits on its line (`p-dark-cpu.png`).
9. The chart readout sits mid-axis, not under the cursor line (`q-light-cpuInspect.png`).
10. "Couldn't open Activity Monitor." stacks above the button and pushes it down (`q-light-memError.png`).
11. The front app's tile and a running Bench's app tile are dark on dark in dark (`edge-top-external-dark.png`, `s-dark-bench.png`).
12. Three alerts in a row put red, amber and red pills 5 pt apart (`s-dark-alerts-top.png`).
13. The empty Overview keeps the "Layout ⌥⇧T" hint with no picker to focus (`q-light-overviewEmpty.png`).
14. With one account signed out, the sample bar still shows that account's 58% (`q-dark-aiSignin.png`). Probably the fixed sample data; worth one look in the app.
