# Overdrive theme: review, round 2

Rated from headless Chromium renders of `index.html` with the web fonts loaded. I looked at the live desktop at real size (scale 1) on all four edges of both displays, all ten panels open on the top, bottom, left and right edges, all six palettes in dark and light with the AI usage and Battery panels open, both wallpapers in every palette, the whole states sheet in dark and light, all 27 panel states, Bench progress and the layout notices, real keyboard focus (Tab through the live bar and into panels), pointer hover, reduced motion, a true 390 px viewport, and 2× to 3× close-ups. Contrast was measured two ways: from the palette values, and on every rendered text node of the bar and each panel in all twelve palette sides. Colour-blind separation used Machado matrices and CIEDE2000. I formed the scores before reading `review-r1.md`, then checked its fixes one by one.

**Result: very close, not quite ship.** Nothing is missing that caps a score, and nothing is broken. Three categories are at 9.5. Four sit at 9 because of a handful of small, visible slips, listed below. All of them are an hour or two of work.

## Scores

| Category | Score | Why it is not 9.5 |
| --- | --- | --- |
| Visual appeal | 9.5 | |
| Polish | 9 | The clock's focus ring runs through its own date text on every edge. The Memory header and one AI row wrap. In Original light and Volt light the lit cells of an open or hovered capsule fall under 3:1. |
| Cohesiveness | 9.5 | |
| Cleanliness | 9 | The Memory header is one line with two chips and two lines with the other two. "Premium interactions" wraps in an otherwise one-line table. The Battery status line changes place between states. |
| Usability | 9 | The newer widgets (Network, Bluetooth, Teams) show no capsule states in the bar and one alternative panel state each. Warn and bad values still merge for deuteranopes on the light sides wherever only text or a chip marker carries the tone. One stale reading is at 4.2:1. |
| Ease of use | 9.5 | |
| Palettes | 9 | Six real, well-judged palettes. Four measurable faults remain: accent under 3:1 on the raised band (Original light, Volt light), Paddock light's ok tone beside its accent, Chrome dark's accent beside its ink, and the light warn against bad under deuteranopia. |
| **Minimum** | **9** | |

## Missing

Nothing from `PANELS.md` or the brief is missing. Every state the round 1 review listed is now on the page.

Not counted as a cap, because these widgets are newer than `PANELS.md`, but they belong to the theme and should be shown:

1. **Capsule states for Network, Bluetooth and Teams in the bar.** The states sheet has no bar tile for offline or Wi-Fi off, Bluetooth off, Teams in a call, or Teams with no unread items. Only the default glyphs appear, inside the full bar.
2. **Panel states.** Network "offline", Bluetooth "off" and Teams "in a call" were added. Wi-Fi off (as distinct from no connection), Bluetooth on with no devices, and Teams not running are still absent.

## Round 1 fixes, checked

| # | Round 1 fix | Status |
| --- | --- | --- |
| 1 | Missing states | **Done.** Battery "No battery", AI refresh error, Overview "No Workspaces", CPU "High load", Memory "Pressure warning", "On power · not charging", "Charging · estimating time", "No active apps", "No apps using memory", "Couldn't open Activity Monitor.", "Clock unavailable", Bench "Finishing current step…" and "Cancelled" are all rendered. |
| 2 | Bar focus ring | **Done, with one new slip.** The ring is now a slanted inset ring in the text colour on every slot, on rails too, and nothing is clipped. On the clock it is inset so far that it crosses the date (fix 1 below). |
| 3 | Focus on "Open Activity Monitor ↗" and the pressed layout button | **Done.** Both invert to an ink fill. |
| 4 | Notched "in the bar" notice | **Done.** It covers only the Workspaces group; readings, front app and clock stay. |
| 5 | Memory subtitle cut off | **Done, half-way.** It is never truncated now, but with "Critical pressure" and "Pressure unavailable" it wraps to two lines (fix 2 below). |
| 6 | Stale meters | **Done.** Stale cells are hollow in the bar and the panel. |
| 7 | Accent against ink in Chrome and Paddock dark | **Mostly done.** Paddock dark is ΔE 18, Chrome light 13. Chrome dark is ΔE 8, up from 4, still weak (fix 6 below). The peak cell has its cap. |
| 8 | Warn against bad for deuteranopes | **Partly done.** Warn cells are split and bad cells solid, so meters no longer depend on colour. No `warnFill` token was added, so the colours themselves still measure ΔE 9 to 12 on five light sides (fix 5 below). Volt dark's warn moved to `#ff9440`. |
| 9 | Small text under 4.5:1 | **Done, bar one.** Every rendered text node passes in all twelve sides except the stale percentage in Chrome light at 4.22:1 (fix 4 below). Unlit cells are 1.4:1 or more on light. |
| 10 | Sound error | **Done.** Boxed note with a 3 px bad-tone rule. |
| 11 | Hero tone | **Done.** CPU at 94% and Memory at critical pressure are in the bad tone; the lowest-balance "8%" is too. |
| 12 | Smaller slips | **Done:** divider stub, pace key on one line, sample data agree, spec mentions the steam, hover-open at 140 ms, Esc returns focus. **Partly:** the Charging status now has its own row, but only in that one state (fix 3 below). **Not done:** the page's own nav links are 33 px tall on a phone. |

## Fixes, most important first

### Real defects

**1. The clock's focus ring crosses its date (polish).**

- Element: `.bar-slot.bar-device-clock:focus-visible::after`, top and bottom bars, and the rail rule at `overdrive.css:699`.
- What is wrong: the ring is `inset: 3px 5px 3px 12px` and skewed, so on a top bar its left side cuts through the "M" of "Mon". On a rail the ring is a 2 px upright box whose sides touch "Mon 14" on both ends; the text is as wide as the ring's inside.
- Change: top and bottom, `inset: 2px 2px 2px 4px`, so the ring follows the wedge's own edge and clears the text by at least 6 px. On rails, keep the ring upright but move it out to 2 px from the slab's left, right and bottom edges, and start it just below the slanted top (about `top: 16px`), so "Mon 14" has at least 4 px of air on each side. I did not render these values; check them with Tab on all four edges in dark and light.
- Why: it is the one place where keyboard focus damages the content it marks, and the clock is the theme's signature block.

**2. The Memory header changes height with the chip (cleanliness, polish).**

- Element: `.bar-panel-header` in the Memory panel, `.bar-panel-subtitle`.
- What is wrong: "Used out of installed" sits on one line beside "Normal pressure" and "Pressure warning", and wraps to "Used out / of installed" beside "Critical pressure" and "Pressure unavailable". The header band is 34 px in two states and taller in the other two, and the two-line subtitle is 10.5 px text squeezed between the wedge and the chip.
- Change: keep the subtitle on one line (`white-space: nowrap`) and let the chip drop to its own right-aligned row under the band when the three do not fit (`flex-wrap: wrap; row-gap: 0` on the header, `margin-inline-start: auto` on the chip). Or move the pressure chip into the hero row above "of 24 GB" in every state, which keeps all four states the same height.
- Why: required text, and the panel's first line should not reflow when pressure rises.

**3. Lit cells and the underline fall under 3:1 on an open or hovered capsule in two light palettes (palettes, polish).**

- Element: `palettes.js`, `Original.light.accent` and `Volt.light.accent`; the hover and open band (`::after`, ink at 12% over the surface).
- What is wrong: measured, Original light `#d06d00` is 3.25:1 on the bar, 2.90 on `segment` (the AI hero block and panel header band) and 2.56 on the open-capsule band. Volt light `#6c8c00` is 3.46, 3.15 and 2.72. The spec promises 3:1 for meters.
- Change: Original light `accent`, `chart` and `meter` to `#bd6000` (3.94, 3.53, 3.11 on the band) with `onAccent: #140900` (about 4.6:1; today's `#1f1003` would drop to 4.27). Volt light to `#648200` (3.94, 3.59, 3.10) with `onAccent: #0a0e00`. If the brighter orange matters more, keep the accents and instead drop the band tint on light sides from 12% ink to 3% and rely on the 2 px underline; that gives 3.0:1 on the band but leaves the hero block at 2.9.
- Why: the open capsule is exactly when the reader looks at its meter.

**4. Stale percentage in Chrome light is 4.22:1 (palettes, usability).**

- Element: `.bar-ai-value` on a stale account, `opacity: .72`.
- Change: `opacity: .8` on light sides (5.17:1 in Chrome light). The hollow cells already say "stale", so the text can afford it.

**5. Warn and bad still merge for deuteranopes on light sides wherever the cells are not there to help (usability, palettes).**

- Element: `warn` on the light side of Original, Gulf, Paddock, Afterglow and Chrome; used as a fill by chip markers ("High load" against "Very high load"), the AI hero rule, the "Waiting · 429" and "Needs sign-in" outlines and the split cells.
- What is wrong: ΔE under deuteranopia is 9 (Gulf, Afterglow), 10 (Volt, Chrome), 12 (Paddock) and 15 (Original). The split-cell pattern rescues meters. The chip markers are the same solid parallelogram in both tones, and the "24%" and "8%" values differ only by colour. I tested a lighter, more saturated red: it makes this worse (ΔE 2 to 5), so the dark maroon bad is right and should stay.
- Change: add the `warnFill` token round 1 asked for, `#a06a00` on those five light sides, for cells, chip markers, rules and outlines only (3.9 to 4.2:1 as a fill; ΔE against bad rises to 19 to 24 under deuteranopia). Keep `warn` as it is for text. Leave Volt light on its current warn for fills: `#a06a00` there sits 3 ΔE from the lime accent under deuteranopia. Also give the warn chip marker the same split as the warn cell (a 1 px gap through the middle), so chips follow the theme's own rule that no state rests on colour alone.

**6. Two palettes where neighbours sit too close (palettes).**

- **Paddock light, ok against accent.** `ok: #176876` (teal) against `accent: #1d5a3f` (green) is ΔE 19 in normal sight and 7 under tritanopia. "Charging" against "On battery" in the Battery history and legend, and the "Normal load" marker beside accent cells, read as two greens. Change `ok` to `#1a5c96` (5.9:1 on the surface, 4.7 on the raised band, ΔE 33 against the accent, 44 against warn).
- **Chrome dark, accent against ink.** `#eef2f8` against `#c9cfd9` is ΔE 8. The hero numeral, the lit cells and body text are nearly one colour, and the ink peak cell leans on its cap alone. Change `ink` and `pace` to `#b8c0cc` (9.7:1 on the surface, 6.9 on the raised band, ΔE 12). `inkMuted` (`#9aa3af`) then sits closer to ink; lower it a step only if it still clears 4.5:1 on `segmentHigh`, which I did not measure.

**7. Show the newer widgets' states (usability).**

- Add bar tiles to the states sheet: Network offline and Wi-Fi off, Bluetooth off, Teams in a call, Teams with nothing unread. Add panel states: Wi-Fi off, Bluetooth with no devices, Teams not running.
- Why: the theme owns these glyphs and their tones (the Teams badge, the Bluetooth side dots), and nothing on the page proves them outside the default state.

### Nitpicks

8. **"Premium interactions" wraps** in the AI panel at 440 px, making one row taller than its neighbours. Give the limit column 12 px more (`grid-template-columns` first track) by taking it from the meter, or set `white-space: nowrap` with an ellipsis and the full name as a tooltip.
9. **Battery status line moves.** In "Charging · about 1 h 20 min until full" it sits on its own row under the numeral; in every other state it sits to the right of the numeral, bottom-aligned. Put it under the numeral, left-aligned, in all states.
10. **Three focus styles inside panels.** Buttons invert to an ink fill, the slider thumb takes an accent ring, and output rows and Overview cards take an upright 2 px ink or accent ring. Each is clear. For one voice, give output rows the button treatment (ink fill, surface text) or give all three the 2 px ink ring.
11. **Disabled "Today"** is 2.3 to 2.8:1 on light sides (exempt as disabled, but close to invisible on Chrome light) and still takes focus through `aria-disabled`. Raise its opacity from .45 to .6 on light.
12. **CPU chart axis** reads "100% · 50%" as one label at the top left. Put "100%" at the top grid line and "50%" at the middle one, or drop "50%".
13. **Original dark: warn is calmer than the accent.** Pale yellow `#ffec9d` against amber `#ffb242` is ΔE 19, and the warning is the quieter of the two. The split cells carry it and I found no better value (a deeper yellow or an orange both land closer to the accent or to bad). Leave the colour; it is recorded here so nobody "fixes" it into something worse.
14. **Light bad tones are deep maroon** (about 9:1). That is correct for the reason in fix 5. Under protanopia the bad text sits 8 to 13 ΔE from ink in Volt, Paddock and Original light; the solid cell beside it carries the state.
15. **Notched MacBook, side bars.** The rail runs to the very top of the screen and the mock menu bar is padded 64 px to make room. On a real Mac the menu bar spans the full width. Start the rail at 32 px on the notched display, or say in the spec that the rail overlays the menu bar's first 46 px.
16. **Rail AI capsule** shows one provider and "+3" at 11 px in muted ink. It works and the whole capsule opens the panel. Consider the lowest-balance account rather than the first.
17. **Page, not theme.** Section links and the palette picker are 32 to 33 px tall at 390 px; 44 px is the usual floor. On a phone the live desktop renders at 56%, so the bar is 17 px tall; the real-size edge strips cover it.

## What would bring each category to 9.5

- **Polish:** fixes 1, 2 and 3.
- **Cleanliness:** fix 2, with nitpicks 8 and 9.
- **Usability:** fixes 4, 5 and 7.
- **Palettes:** fixes 3, 4, 5 and 6.
- Visual appeal, cohesiveness and ease of use are at 9.5 now. Fix 1 and nitpick 10 protect them.

## What must be kept

- **It is still the original design.** `#1d1919`, `#fff1da`, `#ffb242`, a solid 30 px full-length band, the 17 degree wedge, eight-cell meters and the accent clock block at the end. It reads as Codex Strip · Riced at a glance on every edge.
- **The rails.** The wedge becomes a leaning slab, meters keep their slant, the clock stacks into an accent block at the foot, left and right mirror without flipping the lean. Panels open sideways, top-aligned to their capsule, with the accent edge on the far side.
- **The notch gates.** The band runs through at 32 px with a slanted hairline either side of the camera and the front app tucked beside it. On other edges the strip stays with the menu bar.
- **The slanted focus ring** on Workspaces and readings, in the text colour, inset so no edge clips it. Only the clock's inset needs changing.
- **Panels.** Title in an accent wedge, raised subtitle band, 3 px accent edge away from the bar, heavy slanted hero numeral, cells for every meter, history and core bar. Network, Bluetooth and Teams are indistinguishable in quality from the older seven.
- **The AI panel.** "Closest to its limit" with the pace warning and run-out time, the pace tick with its one-line key, plan, resets, stale, 429 and sign-in chips, and the lowest-balance capsule with its limit name and reset time.
- **Cues beyond colour.** Split warn cells, solid bad cells, hollow stale cells, the two-cell redline, solid charging columns against celled battery columns, the capped peak cell, and underline, outline and weight for Workspace states.
- **The open capsule.** The raised slanted band with a 2 px accent underline, and the panel 6 px away.
- **Bench progress and the layout notices.** Both hang from the bar with the same square surface and accent edge, on notched and external displays, and the notched in-bar notice now leaves the readings alone.
- **The wallpapers.** Overpass and Salt flats draw from the palette, lean with the bar and look made for it in all twelve sides.
- **The palettes as a set.** Original, Gulf, Paddock, Volt, Afterglow and Chrome each move surface, ink and accent together; the light sides are designed, not inverted. Text contrast is 8.9:1 or better for ink and 5.5:1 or better for muted ink everywhere. Keep the measured ratios printed under each palette, and keep the deep maroon bad on light.
- **Motion.** The 165 ms wedge glide, 80 ms text change and the unroll with no fade or scale. Reduced motion turns everything off, the steam included.
- **Phone.** No horizontal page scroll at 390 px; wide bars and panels scroll in their own frames and the stage scrolls to an opened panel.

## Captures

Contact sheets and close-ups are in `.playwright-mcp/review-r2/` (ignored by Git): `live-*` (eight edge and display renders at real size), `zoom-*` and `sheet-rails.png` (3× bar close-ups), `sheet-panels-*` and `panel-*` (every panel on each edge), `sheet-pal-*` and `sheet-wall-*` (six palettes, dark and light), `sec-*` and `sheet-pstates-*` (states), `sheet-focus-*` and `sheet-pfocus.png` (keyboard focus), `sheet-390.png` (phone).
