# Orchid: review, round 2

| Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Palettes | Minimum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9.5 | 9 | 9.5 | 9.5 | 9 | **8.5** | 9 | **8.5** |

**Verdict:** Every state the brief lists is now on the page, so nothing is capped, and 15 of the 19 round-1 fixes are done. Orchid is not yet at 9.5 everywhere: hover stops working after choosing a Workspace in the Overview, a mouse click does not leave focus in the panel, the stale ring's dashes close up into a solid ring, the slider's focus ring merges with its thumb, and two light palettes reuse the good colour as their third accent.

## How it was reviewed

- Playwright with Chromium 1148, at 1440 and 1600 px and at a real 390 px mobile viewport, device scale 2 to 8. Scripts and captures are in `/tmp/orchid-review-r2`. Nothing was written to the worktree except this file and `review-r2.json`.
- Looked at zoomed crops of the bar on all four edges of both displays in dark and light, the ten panels, the seventeen panel states, the fourteen capsule states at 4x, the five Bench cards, the four layout notices, and all six palettes in both modes.
- Measured: page overflow (none at either width), console errors (none), network (Google Fonts only), island and window geometry, the position of all seven panels on all eight edge and display combinations after the opening animation, the contrast of every rendered text node (1,265 per variant, all twelve variants), and colour separation under simulated protanopia, deuteranopia and tritanopia (Machado matrices, distance in OKLab × 100; under about 10 is hard to tell apart at icon size).
- Tested: hover timing, pinning, Esc, click outside, Workspace switching by click, arrows, Home, End and Enter, the marker glide frame by frame, Tab order, focus rings, focus when a panel opens (mouse and keyboard), slider, mute, outputs, calendar paging, layout picker, Refresh, Run a Bench, Change layout, and Reduce motion.

## What works

- **Edges.** All 56 panel placements are on screen, 6 px from the bar and at least 10 px from the display edge. A bottom bar opens upwards; side bars open sideways and clamp to the rail's end. A MacBook side rail now starts at y 42, level with the windows.
- **States.** The four lowest-balance rings, "AI —", "No battery", "No Workspaces", "No samples yet", Bench "Cancelled" and "Finishing current step…", and the Refresh error are all present.
- **No state depends on colour alone in the panels.** Behind pace has a diagonal hatch; under 10% the figure is bold with a warning triangle, in the AI hero, the limit row and the Battery hero; under 10% beats behind pace.
- **Motion.** The Workspace fill glides to its new slot in 280 ms with a small overshoot, windows that stay move with their 320 ms transition, new windows fade in. With Reduce motion nothing animates.
- **Interaction.** Hover opens after 140 ms, moves between readings in 60 ms, stays over the panel, closes 280 ms after leaving. Click pins, a second click closes, Esc closes and returns focus. The calendar pages through real months with correct ISO weeks (December 2025 and February 2027 checked). Every slot and reading is clickable over the island's full 34 px.
- **Contrast.** On tokens, every ink, accent and state colour reaches 4.4:1 or more on the panel and the island in all twelve variants. Chart axis labels, the stale AI value and "Unlimited" now pass.
- **Phone.** No horizontal page scroll at 390 px; the live desktop scrolls inside its own frame with no empty space, and the AI hero's percentage drops below the name.

## Round-1 fixes

| # | Fix | Status |
| --- | --- | --- |
| 1 | States sheet | Fixed |
| 2 | Current Workspace fill glides, windows move | Fixed. Nitpick: the digit rides with the fill (issue 12) |
| 3 | Warning distinct from the accents | Fixed by the hatch. Eucalyptus second colour against warning is now 15 dark, 13 light; Marigold lead against warning is 12 light, 11 dark (target 12) |
| 4 | Bad readable without colour | Fixed in the panels and the AI capsule. Error text has no shape (issue 5) |
| 5 | By-provider figure takes the tone | Fixed |
| 6 | MacBook side rail at y 42 | Fixed |
| 7 | Small light text | Partly. Axis labels, stale value, "Unlimited" and outside days fixed; Bench subtitle and count still 3.9:1 (issue 7) |
| 8 | Bad beats behind pace | Fixed |
| 9 | Focus when a panel opens | Partly. Works from the keyboard; lost with the mouse (issue 2) |
| 10 | Hover after choosing a Workspace in the Overview | **Not fixed** (issue 1) |
| 11 | Hit areas | Fixed |
| 12 | Round pill at the start of the first island | Fixed; it is now a plain mark |
| 13 | Battery icon and gauge follow the state | Fixed |
| 14 | Pace marker at 100% | Fixed; 3 px inside the end |
| 15 | Display awake note wrap | Fixed |
| 16 | Side islands in light | Fixed; 1 px at 12% |
| 17 | In-bar notice keeps the app and AI usage | Fixed |
| 18 | Good against warning for deutan eyes in dark | Partly. Original is 12 or more; the other five are 10 to 12. Nitpick |
| 19 | AI hero on a phone | Fixed |

## `PANELS.md` check

Every capsule, panel, field, control and message that the brief's states list names is present, so no category is capped. These `PANELS.md` items are in the markup but not shown working, and are scored as ordinary issues:

1. **Chart inspect readout** ("N s ago: N%"). The chart is a focusable slider with the right label, but hover and arrow keys do nothing on the page and the readout stays empty, so its look in this theme cannot be judged.
2. **Overview keyboard.** Arrow keys do not move between layout buttons or cards.
3. **Stale lowest-balance ring.** The arc is dashed in CSS but reads as a solid ring (issue 3).
4. Not shown, and not in the brief's list: "Clock unavailable", the High and Very high load chips, the Pressure warning and Critical pressure chips, Codex "No resets", and the Bench problems "1 unavailable", "1 window unplaced" and "Layout incomplete".

Where the page differs from `PANELS.md` because the shipped app has moved on (not scored): the clock keeps a short date ("Mon 14") on narrow displays and rails, Overview thumbnails are plain silhouettes without app initials or six tones, and Network, Bluetooth and Teams panels exist.

## Remaining issues

### Medium

1. **[ease of use] Hover stops working after choosing a Workspace in the Overview (`app.js`, live click handler).** After clicking a card, `pinned` is `true` and hovering CPU for 300 ms opens nothing. The card handler sets `pinned = false`, but the click then bubbles to the pane's handler, where `event.target.closest('.bar-panel')` still matches the removed card and sets `pinned = true` again. Fix: in the pane handler test `scene.open?.panel.contains(event.target)` instead, or call `event.stopPropagation()` in the card handler.
2. **[ease of use] A mouse click does not leave focus in the panel (`app.js`, `pointerover` and click handlers).** Clicking Volume at once focuses the slider, then 140 ms later the pending hover timer remounts the panel and focus falls to `body`; arrow keys then do nothing. Hovering first and then clicking leaves focus on the capsule. From the keyboard it is right (slider for Sound, title for CPU, Memory and AI usage). Fix: `clearTimeout(hoverTimer)` in the click handler, and when a click pins a panel that hover opened, move focus to the slider or title.
3. **[polish, usability] Stale lowest-balance ring (`.bar-ai-reading[data-state="stale"] .bar-ai-arc`).** `stroke-dasharray: 3 2` with `stroke-linecap: round` on a 2 px stroke: the round caps fill the 2 px gaps, so at 16 px the ring is solid and only the fade says stale. The dash also replaces the 64% arc with a full circle. Fix: `stroke-linecap: butt` and `stroke-dasharray: 2.2 2.5`, drawn over the percentage arc's length only.
4. **[usability, polish] Slider focus ring (`.bar-panel input[type="range"]:focus-visible::-webkit-slider-thumb`).** The 2 px outline is the same accent as the thumb's own ring, so a focused thumb only looks 2 px larger. Fix: `outline-color: var(--p-ink)`, or `box-shadow: 0 0 0 2px var(--p-panel), 0 0 0 4px var(--p-accent)`.
5. **[usability] Alerts and account notes are plain text.** "Nimble could not check AI usage." sits at the very bottom of a 716 px panel, below the legend and far from Refresh, in bad red with no icon; in light, bad is 1 to 7 from ink for protan eyes, so it reads as body text. "Run claude and sign in again." and the 429 note are muted text with no mark at all, so a signed-out account looks calmer than a healthy one. Fix: give `[role="alert"]` in AI usage and Sound the 10 px warning triangle and the tinted banner the theme already uses for `.bar-ai-alert`, place the AI alert under the header (`order: -1`), and put a muted warning glyph before account notes.
6. **[palettes] The third accent equals good in two light palettes.** Hydrangea light `accent3` #0a7488 against `ok` #167076 is 3; Marigold light #1b7568 against #1d6f70 is 3 (dark 8). The Battery and Volume icons sit side by side in one colour, and a charging battery's green means nothing. Eucalyptus has the same with its lead: `accent` against `ok` is 4 in light, 8 in dark. Fix: move the third accent off teal (Hydrangea light towards #2f6fb0, Marigold light towards a moss #55701a), and shift Eucalyptus `ok` towards blue-green (#0f6f8a) or accept it and note it in the spec.

### Low

7. **[polish] Bench subtitle and count in light (`.bar-bench-sub-text`, the "2 / 5" span).** 3.9:1 on Original, Eucalyptus and Marigold, 4.1 to 4.4 on the others. Use `inkMuted` (6.0:1).
8. **[polish] Muted text on an open capsule in dark (`.bar-device-date`, `.bar-device-unit` on the open fill).** 3.8:1 Anemone, 3.9 Marigold, 4.2 to 4.35 the rest. Use `ink` for the date and unit while `aria-expanded="true"`, or lower the open fill from 24% to 20%.
9. **[ease of use] Overview arrow keys and the chart readout** (see the `PANELS.md` check). Wire both on the page so the theme's readout and card focus ring can be seen.
10. **[palettes] Marigold dark lead against warning is 11** (`accent` #ffd48a, `warn` #ffa53a; 10 for deutan eyes). The hatch covers meters, but the "24%" figure beside a gold CPU icon relies on it. `warn` #ff9a2e reaches about 13.
11. **[polish] In-bar notice on an external display.** The notice pill is the island's full 34 px height with its own rim and shadow, so it covers the island's edge and reads as a bump. Inset it to 28 px high, corner 14, with no shadow.

### Nitpicks

12. The Workspace digit travels with the fill during the glide, so "5" passes over slots 2 to 4 and its own slot is empty until it lands. A separate marker under the digits would be cleaner.
13. CPU chart: "peak 61%" touches the falling line to its right. Lift the label 4 px or place it left of the dot when the next sample is lower.
14. AI hero under 10%: the figure is red but the "52% behind pace" line below stays amber. Let it take bad too.
15. "No battery": the header icon is still good green. Use the muted ink.
16. "Checking…" on the disabled Refresh is 2.4:1 in light (3.6 dark). It is a status people read; keep the label at `inkMuted` and dim only the icon.
17. Low battery "9%" in the bar is weight 500; the AI "8%" is 700. Make both 700.
18. Good against warning for deutan eyes is 10 to 12 in five dark palettes (round-1 fix 18).

## Palettes

All six are still distinct, designed sets, and the wallpapers redraw from each. The hatch and the bold figure with a triangle remove the round-1 dependence on colour for behind pace and for bad. The score is 9, not 9.5, because of issues 6 and 10.

| Palette | Dark | Light |
| --- | --- | --- |
| Original | Good. Good against warning is 12 or more for every eye. | Good. |
| Sakura | Good against warning 12 (deutan). | Good. |
| Hydrangea | CPU and Memory icons are 6 apart, 1 for protan eyes; it suits the palette. | **Sea blue equals good (3).** |
| Eucalyptus | Lead against good is 8. Second colour against warning now 15. | **Lead equals good (4).** Second colour against warning 13. |
| Marigold | **Lead against warning 11.** Sage against good 8. | **Sage equals good (3).** Lead against warning 12. |
| Anemone | Good. | Good. |

## Page and sample data, not the theme

- A click outside the live frame (on the page) does not close a pinned panel; a click on the desktop does.
- Muting changes the button's label to "Unmute" and dims the slider, but the button's glyph and the bar's speaker keep their waves.
- Paging the calendar leaves each day's `aria-label` on December 2026.
- At 390 px the live desktop is drawn at half size (6.5 px text). The close-ups below it are at real size.
- The cup's steam animates at rest; this is the app's shipped behaviour.

## Wording (shipped text, not scored)

Unchanged from round 1: Battery's title and subtitle are both "Battery"; the 429, no-accounts and signed-out messages differ from `PANELS.md`.
