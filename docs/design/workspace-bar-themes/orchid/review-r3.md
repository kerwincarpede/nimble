# Orchid: review, round 3

| Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Palettes | Minimum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |

**Verdict:** Ship it. Ten of the eleven round-2 issues are fixed, and so are five of the six nitpicks that were Orchid's to fix. Hover, pinning, focus, the Overview keys and the chart readout all work, every panel lands on screen on every edge, and no two state colours collide in any palette. What is left is one small contrast miss on the Bench card in light and a handful of nitpicks; none of them holds a score under 9.5.

## How it was reviewed

- Playwright with Chromium 1148 at 1440 and 1600 px and at a real 390 px mobile viewport, device scale 1 to 3. Scripts and captures are in the session scratchpad, `/tmp/claude-1000/-home-kerwinc-dev-nimble-main/5f3ea770-e648-490d-bd5e-e01a90694ce9/scratchpad/orchid-review-r3` (not `/tmp/orchid-review-r3`). Nothing was written to the worktree except this file and `review-r3.json`.
- Looked at every section in dark and light, 3x crops of the fourteen capsule states, the bar's focus and hover states, the slider, nine panel states and all twelve Bench and notice rows in both modes, the six palettes in both modes, both wallpapers, and six live scenes mixing display, edge, palette and panel.
- Measured: page overflow (none at 1440 or 390), console errors (none), network (Google Fonts only), island, camera and window geometry on all eight edge and display combinations, the position of all seven panels on those eight in both modes (112 placements), the contrast of every rendered text node (1,531 per variant, twelve variants), and colour separation for normal, protan, deutan and tritan eyes (OKLab × 100; under about 10 is hard to tell apart at icon size).
- Tested: hover timing, click to pin, second click, Esc, click outside, focus after a click and after hover then click, Workspace arrows, Home, End and Enter, Tab order, Overview arrows and Enter, chart hover and keys, slider, mute, outputs, calendar paging, Refresh, Run a Bench, Change layout (drop, in the bar, all) and Reduce motion.

## What works

- **Edges.** All 112 placements are on screen, 5 to 7 px from the island and inside the display. Bottom bars open upwards, side bars open sideways and clamp to the rail's end. On a MacBook's top edge the Workspaces sit 6 px either side of the camera (574 to 660, camera 666 to 846, 852 to 912). MacBook side rails start at y 42, level with the windows.
- **Interaction.** Hover opens at 140 ms, moves between readings in 60 ms, stays over the panel and closes 280 ms after leaving. A click pins and focuses (slider for Sound, title for CPU, Memory and AI usage), whether or not hover opened the panel first. Hover works again after choosing a Workspace in the Overview by click or by Enter.
- **Keyboard.** Arrows, Home and End move between Workspaces; arrows move between layout buttons and around the card grid (1 → 2 → 5 → 7 and back); the chart reads "42 s ago: 61%" on hover and steps with arrows, Home and End.
- **Focus.** Bar rings are 2 px in the main colour and read clearly in both modes. The slider thumb gets a 2 px gap and an ink ring. The chart's ring clears its readout.
- **States.** Alerts are tinted banners with a triangle; the AI alert sits under the header. Signed-out and 429 accounts carry a "Needs sign-in" or "Waiting · 429" chip and a marked note. The stale ring is visibly dashed at 16 px. Low battery "9%" and AI "8%" are both bold.
- **Reduce motion.** No animation runs after a Workspace switch.
- **Phone.** No horizontal page scroll at 390 px in dark or light; panels stack at real size and the AI hero wraps cleanly.

## Round-2 fixes

| # | Issue | Status |
| --- | --- | --- |
| 1 | Hover dead after an Overview choice | Fixed. Hover opens CPU and Memory after a card click and after Enter |
| 2 | Mouse click loses focus | Fixed. Slider focused after a click; ArrowRight moves 45 to 46. Title focused after hover then click |
| 3 | Stale ring reads solid | Fixed. Dashes are clear at 16 px. They run round the whole ring, not the 64% arc (nitpick 3) |
| 4 | Slider focus ring merges with the thumb | Fixed. Gap, then an ink ring |
| 5 | Alerts and notes are plain text | Fixed. Banner, triangle, alert under the header, chips on the account |
| 6 | Third accent equals good | Fixed. Hydrangea light 3 → 12, Marigold light 3 → 13, Eucalyptus lead against good 4 → 11 light and 8 → 12 dark |
| 7 | Bench subtitle and count in light | **Not fixed.** Still 3.9:1 on Original, Eucalyptus and Marigold (nitpick 1) |
| 8 | Muted text on an open capsule in dark | Fixed. Nothing on an island is under 4.5:1 in dark |
| 9 | Overview arrows and chart readout | Fixed. Both work on the page |
| 10 | Marigold dark lead against warning | Fixed, just: 11 → 12 (12 deutan) |
| 11 | In-bar notice bump | Fixed. The notice sits inside the island with no rim or shadow of its own |

Round-2 nitpicks: 13 (peak label) clear of the line; 14 (behind-pace line under 10%) now red; 15 ("No battery" icon) now muted; 16 ("Checking…") now passes; 17 (weights) both 700; 18 (good against warning, deutan, dark) now 12 to 13. Nitpick 12 (the digit rides with the fill) is the shared marker motion and is not scored.

## `PANELS.md` check

Nothing is missing, so no category is capped. The four gaps from round 2 are closed:

1. The chart readout shows on hover and with the keyboard, for CPU ("N s ago: N%") and Memory (GB).
2. Overview arrows work in the layout row and the card grid.
3. The stale lowest-balance ring is dashed and faded.
4. Now on the States and Bench sheets: "Clock unavailable", High load and Very high load, Pressure warning and Critical pressure, Codex "No resets", and Bench "1 unavailable", "1 window unplaced" and "Layout incomplete".

Also confirmed: bar error pill, `+4` overflow, window management off, charging with the cup, percentages off, narrow display, AI by provider and lowest balance in every tone, no accounts, first check, refresh failed, Sound with no output, an error and one output, no battery, Overview loading and empty, Bench running, cancelling, cancelled, done and problems, and all three notice styles with and without a camera.

## Remaining issues

No medium or low issue holds a score down. Everything left is a nitpick.

### Nitpicks

1. **Bench subtitle and count in light (`.bar-bench-sub-text`, the "2 / 5" span).** 3.9:1 on Original, Eucalyptus and Marigold, 4.1 to 4.4 on Sakura, Hydrangea and Anemone; the spec promises 4.5. It only shows on the running and cancelling cards. Use `inkMuted` (6.0:1). This is round-2 issue 7.
2. **Outside days in the calendar, light.** 3.4 to 3.5:1 (dark 4.5). Dimmed days are meant to recede, but 4:1 would still recede: mix `inkMuted` at about 80%.
3. **Stale ring.** The dashes cover the full circle, so the ring no longer shows 64%; only the figure does. Draw the dashes over the percentage arc and leave the rest as the track.
4. **Focus on a Workspace against "showing on another display".** Both are a ring round the digit (2 px main colour against 1.5 px), and the focus ring crosses the occupied dot under "3". Offset the focus ring 2 px so it clears the dot and cannot be read as the state.
5. **Marigold.** Dark lead against warning is 12, at the target with nothing to spare. Light lead #916d00 against warning #a53c0a is 12 for normal eyes and 5 for deutan eyes; the hatch covers meters and warning stays 19 or more from ink, so the figure still reads. `warn` #b23a00 in light would add room.
6. **"Waiting · 429" chip in light.** 4.4:1 on Hydrangea and Anemone at 11 px. Darken the chip text one step.
7. **Overview, ArrowDown from the layout row.** It does nothing; Tab reaches the cards. Letting it drop into the first card row would match "arrows move around the grid".
8. **Cancelling Bench card in dark.** The app tile loses its dark backing and shows as an outline, while the running card keeps the tile.

## Palettes

All six read as designed sets in both modes, and the wallpapers redraw from each. The third accent no longer collides with good anywhere, and good, warning and bad are 12 or more apart for normal eyes in every variant (warning against bad for deutan eyes is 10 to 14; the bold figure and triangle cover it). Score 9.5.

| Palette | Dark | Light |
| --- | --- | --- |
| Original | Good. Good against warning 18 (13 deutan). | Good. |
| Sakura | Good. Lead pink against good is 3 for deutan eyes, on different icons only. | Good. |
| Hydrangea | Good. Third accent against good 12. | Fixed: sea blue against good is now 12. |
| Eucalyptus | Lead against good now 12. | Lead against good now 11; green against blue-teal reads apart on screen. |
| Marigold | Lead against warning 12, at the target (nitpick 5). | Sage against good now 13. Lead against warning 12, 5 for deutan eyes (nitpick 5). |
| Anemone | Good. | Good. |

## Page and sample data, not the theme

- Reopening Sound resets the panel to 45% while the bar keeps the value last set (46%).
- Opening the Overview with a click leaves focus on the Workspace button; the panel is last in the bar's Tab order.
- Each Workspace is its own Tab stop on the page, and Tab after Volume leaves the live frame for the next figure.
- At 390 px the live desktop is drawn at half size; the close-ups below it are at real size.

## Wording (shipped text, not scored)

Unchanged: Battery's title and subtitle are both "Battery".

## Summary

| Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Palettes | Minimum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |

Remaining, all nitpicks: Bench subtitle and count at 3.9:1 in three light palettes; outside calendar days at 3.4:1 in light; stale dashes round the full ring; focus ring against the "showing elsewhere" ring; Marigold lead against warning; the "Waiting · 429" chip at 4.4:1 in two light palettes; ArrowDown from the Overview's layout row; the cancelling Bench card's app tile in dark.
