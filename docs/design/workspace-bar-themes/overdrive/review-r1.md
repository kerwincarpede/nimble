# Overdrive theme: review, round 1

Rated from headless Chromium captures at 1440 px and a true 390 px (`scrollWidth` 390). I looked at all four edges on both displays with panels open, dark and light, all six palettes, every state, both wallpapers, and 2× and 3× close-ups of the bar, panels and keyboard focus. Contrast was measured on the rendered text of every palette. Colour-blind separation was computed with Machado matrices and CIEDE2000. Motion and focus were read in `overdrive.css` and `page.js`.

**Result: not ready to ship.** The look is right and close to 9.5. Missing states cap usability and ease of use, and keyboard focus in the bar is broken.

## Scores

| Category | Score | Why it is not 9.5 |
| --- | --- | --- |
| Visual appeal | 9 | Blue focus ring in an amber theme. Chrome and Paddock dark lose the accent against the text colour. |
| Polish | 8 | Bar focus ring is off-palette, clipped, and absent on the clock. Memory subtitle is cut off. The notched in-bar notice blanks the bar. Several smaller slips. |
| Cohesiveness | 9 | Focus ring is the app's default blue. The Sound error and the hero tone rule do not follow the theme's own rules. |
| Cleanliness | 9 | Truncated subtitle, a wrapped status line, a wrapped pace key, a stray divider stub. |
| Usability | 7 | Capped: states from the brief and `PANELS.md` are missing. Uncapped it would be 8.5. |
| Ease of use | 7 | Capped for the same reason. Uncapped it would be 8.5. |
| Palettes | 8.5 | Six real palettes, not hue rotations. Four measurable faults keep it from 9.5. |
| **Minimum** | **7** | |

## Missing

These cap usability and ease of use at 7.

1. **Battery panel with no battery.** The brief's states sheet asks for it. "No battery" appears nowhere on the page.
2. **AI usage refresh error.** The brief asks for an error state. No alert such as "Could not check Claude limits." or "Claude returned HTTP 500." is shown. The 429 and sign-in notes are there, the error alert is not.
3. **Overview with "No Workspaces".** Only "Loading Workspaces…" is shown.
4. **Warn-level chips.** "High load" (70 to 90%) and "Pressure warning" are not shown, so the warn tone on a chip is never seen. Only normal and critical are.
5. **Battery chip and status variants.** "Plugged in" or "On power", "Charging · estimating time" and "On power · not charging" are not shown.
6. **Small empty and failure messages.** "No active apps", "No apps using memory", "Couldn't open Activity Monitor." and "Clock unavailable".
7. **Bench cancelling and cancelled.** "Finishing current step…" and "Cancelled · 3 of 5 settled" are not shown. Running, problems and success are.

Not counted towards the cap, because `PANELS.md` predates them: Network, Bluetooth and Teams each show one state only. Add Wi-Fi off or disconnected, Bluetooth off and no devices, and Teams not running.

Present and correct: all four edges on both displays, the notch decision (stated in the spec), every panel including Network, Bluetooth and Teams, AI in both capsule modes with ok, warn, bad, stale, no reading and no accounts, the 429 and sign-in notes, Checking…, not configured, Sound with no output, one output, muted and an error, CPU measuring, Overview loading, Bench running, problems and success, all three layout notices on both displays, the bar error, overflow, management off, the cup, narrow display, two wallpapers, six palettes, and the spec with new fields.

## Fixes, most important first

### 1. Add the missing states (usability, ease of use)

Add to the panel states sheet: Battery "No battery"; AI usage with a refresh error alert; Overview "No Workspaces"; CPU "High load"; Memory "Pressure warning"; Battery "Plugged in" with "On power · not charging" and "Charging · estimating time"; CPU "No active apps" with "Couldn't open Activity Monitor."; Clock "Clock unavailable". Add Bench "Finishing current step…" and "Cancelled". This lifts the cap. It also proves the warn tone on chips, which nothing on the page shows today.

### 2. Bar keyboard focus is the app's blue, clipped, and missing on the clock (polish, cohesiveness, usability)

- **What is wrong.** Every focusable bar control except the designed sample gets `outline: 2px solid rgb(75, 98, 227)` with a 2 px offset. It is the only blue on the page. On a top bar the top side is cut off by the screen edge, so it draws as a three-sided box. It is a rectangle in a theme where every shape leans 17 degrees. On the clock the `clip-path` removes it, so the clock shows no focus at all. The states sheet shows a good cream double ring on the current wedge, but the live bar does not use it.
- **Change.** Under `[data-skin=overdrive]`, set `outline: none` on `.bar-slot:focus-visible` and draw the ring on the slanted `::before`, as the original did: `box-shadow: inset 0 0 0 2px var(--bar-ink)` for Workspaces and readings. For the current wedge and the clock use `box-shadow: inset 0 0 0 2px var(--on-accent), inset 0 0 0 4px var(--bar-accent)`. Keep it inset so no edge clips it, on rails too. The rule at `overdrive.css:13` loses to the app's rule because `:where()` has no specificity.

### 3. Focus is invisible on three panel controls (polish, usability)

- **What is wrong.** "Open Activity Monitor ↗" in CPU and Memory, and the pressed layout button in the Overview (Accordion), have an outline that their own `clip-path` cuts away. Tab lands on them with no visible change.
- **Change.** Give them the same focus style as `.bar-btn`: fill with `var(--p-ink)` and text in `var(--p-surface)`. For the pressed layout button use `box-shadow: inset 0 0 0 2px var(--on-accent)`. Every other panel control already shows focus well.

### 4. The notched "in the bar" layout notice blanks the whole bar (polish)

- **What is wrong.** With `data-style=bar` and `data-camera=true`, `.bar-notice-skin` is 1520 × 32 px. It covers the front app, every reading, the clock and the camera. For 1.2 s the bar shows a glyph, a gap of 200 px and the word "Zones". On the external display the same notice covers only the 184 px Workspaces group, which is right.
- **Change.** On the notched bar, size the skin to the Workspaces group (184 px) as on the external display, and keep glyph and name together inside it. If the two-gate layout is wanted, cover only the two cells beside the camera and leave the readings visible.

### 5. Memory subtitle is cut off (cleanliness, polish)

- **What is wrong.** "Used out of installed" shows as "Used out of install…" at 380 px, "Used out of insta…" with "Critical pressure" and "Used out of in…" with "Pressure unavailable". It is required text and it is truncated in every Memory panel.
- **Change.** Let the header wrap instead of ellipsising: `.bar-panel-header { flex-wrap: wrap }` and drop `white-space: nowrap` on `.bar-panel-subtitle`, so the chip moves to a second band row when the three do not fit. Or move the pressure chip into the hero row, right-aligned above "of 24 GB".

### 6. Stale and live meters look the same in three palettes, and stale is the loudest meter in light (palettes, usability)

- **What is wrong.** Stale cells use muted ink. Against the accent that is ΔE 9 in Gulf (dark and light), 13 in Afterglow dark and 12 in Paddock light, and 3 to 4 under protanopia in the last two. In Original light the stale cells (#65503d) are darker and heavier than the live orange ones, so the stale account draws the eye most.
- **Change.** Stop relying on colour. Draw stale lit cells hollow: a 1 px outline in muted ink with no fill, in the bar and in the panel. The fade on the percentage stays.

### 7. Accent equals text colour in Chrome and Paddock dark (palettes, visual appeal)

- **What is wrong.** Accent against ink is ΔE 4 in Chrome dark, 6 in Chrome light and 9 in Paddock dark. The hero numeral, the lit cells and the body text read as one colour. The ink "peak" cell in the history chart cannot be told from its neighbours. The theme's one accent stops being an accent.
- **Change.** Chrome dark: keep the silver accent and drop ink to a cooler grey, `ink: #c9d0da` (11:1 on the surface), `inkMuted: #98a1ad`. Chrome light: `ink: #3a414d`, accent stays `#272c35`. Paddock dark: move ink off cream to `#e3ece4`, so the cream accent reads warm against cool text. Also mark the peak cell by shape in every palette, with a 2 px ink cap above the column, so it never depends on this difference.

### 8. Warn and bad merge for deuteranopes on five light sides (palettes, usability)

- **What is wrong.** The light warn (a brown near #82540e) against the light bad (a maroon near #840407) measures ΔE 9 in Gulf and Afterglow, 10 in Volt and Chrome, 12 in Paddock under deuteranopia. AI meters under 30% and under 10% then look the same. Accent against warn is also weak under deuteranopia in Original dark (11), Volt dark (10) and Volt light (11).
- **Change.** Split the token. Keep `warn` for text at 4.5:1. Add `warnFill` for meter cells and tick marks at 3:1, clearly lighter than bad: Original light `#b87a14`, Gulf light `#b9801a`, Paddock light `#b27d1c`, Volt light `#b8791a`, Afterglow light `#a8860f`, Chrome light `#b47c18`. In Volt dark move warn from `#f0a53a` to `#ff8a3c` so it leaves the lime's lightness. In Original dark the pale yellow warn reads calmer than the amber accent; add a second cue by giving warn cells a 1 px gap in the middle (a split cell), which also covers the deuteranopia case.

### 9. Small text under 4.5:1 on the light sides (palettes, usability)

Measured on the page:

- **"Use default layout"** is accent text at 11.5 px: 3.25:1 in Original light, 3.46:1 in Volt light. Set it in ink with a 1 px accent underline. The spec promises 4.5:1 for text.
- **Days outside the month** (`td[data-outside]`, muted ink at 55%): 2.3 to 2.5:1 on every light side, 3.5:1 on dark. Use `opacity: .8` on light (about 4:1) and `.7` on dark.
- **Stale percentage in the bar** (ink at 60%): 3.9 to 4.4:1 on light. Use 70%.
- **"2 resets available"** (ok on its tint): 4.1 to 4.35:1 in Original, Paddock, Volt and Chrome light. Darken those `ok` values by about 6% lightness, or lighten the chip tint.
- **"Waiting · 429"** (warn on its tint): 4.2 to 4.4:1 in Gulf, Paddock, Volt, Afterglow and Chrome light. Same change.
- **Bench "Launch", "3 / 5" and the subtitle** (ink at 62%): 3.95 to 4.4:1 on light. Use 72%.
- **Unlit cells on light** are 1.15 to 1.28:1 against the surface (Volt light is lowest). The spec says an empty meter still reads as a meter. Darken the light `track` values to at least 1.4:1, as on dark (1.5:1).

### 10. Sound error is bare red text (cohesiveness, polish)

- **What is wrong.** "Could not change volume for this output." is unboxed red text under the slider, with no icon. The AI panel puts its messages in a raised note with a 3 px toned rule. Colour alone carries the error.
- **Change.** Style `.bar-device-error` like the AI note: `background: var(--p-fill)`, `border-inline-start: 3px solid var(--p-bad)`, `padding: 8px 10px`, ink text, and the warn triangle from the bar error before it.

### 11. Hero tone rule is applied unevenly (cohesiveness)

- **What is wrong.** The spec says the hero numeral takes the tone when low or critical. Battery does (red at 12%, teal when charging). Memory at critical pressure (22.1 GB) and CPU at 94% stay amber, while their chips are red.
- **Change.** Colour the Memory hero with the bad tone at critical pressure and the CPU hero at 90% and above. Or change the spec to say only Battery does. In the lowest-balance capsule under 10%, set the "8%" text in the bad tone too; today only one 3 px cell is red.

### 12. Smaller slips (polish, cleanliness)

- **Stray divider stub.** In the "in the bar" notice on the external display, the slanted divider after the Workspaces group shows as a 6 px stub at the top of the bar, at x ≈ 186. Hide the divider while the notice covers the group, or keep it whole.
- **Charging status wraps badly.** "Charging · about 1 h 20 min until full" breaks before "full" at 340 px, and the last word sits alone, right-aligned. Put the status line on its own row under the numeral, left-aligned.
- **Pace key wraps.** "Pace: what would be left now with even use until the reset" runs to two lines with the tick floating between them. Shorten to "Pace: left now at even use" or align the tick to the first line.
- **Sample data.** Memory at critical pressure says 22.1 GB in the hero and "now: 21.1 GB" on the chart. Make them agree.
- **Spec against the CSS.** The spec says nothing moves at rest and there is no shadow. The awake cup's steam loops every 2.8 s (`bar-cup-steam`), and the running Bench tile has `box-shadow: 0 6px 14px -4px #000c`. Remove both under the skin, or say so in the spec.
- **Target sizes.** "Use default layout" is 126 × 16 px. Give it `min-height: 24px`. On a phone the page's own toggles are 33 to 38 px tall; 44 px is the usual floor.
- **Page.** Panels open on tap only. Add hover-open (140 ms) and return focus to the trigger on Esc, as `PANELS.md` section 13 describes, so the snap can be judged the way it will be used.

## What works and must be kept

- **It is Overdrive.** A solid 30 px band, the 17 degree wedge, eight-cell meters, one accent and the amber clock block at the end. It reads as the original design at once, on every edge.
- **The lean carries to the rails.** The wedge becomes a slab with the same lean, the meters stay slanted, and the clock stacks into an accent block at the foot. Left and right mirror properly and panels open sideways with the accent edge away from the bar.
- **The notch gates.** The band runs through at 32 px with a slanted hairline either side of the camera, and the front app moves beside it. On other edges the strip is left to the menu bar, and the spec says why.
- **Panels belong to the bar.** The title wedge, the raised subtitle band, the 3 px accent edge on the far side, the heavy slanted hero numeral, and cells for every meter, history and core bar. Network, Bluetooth and Teams match the older panels.
- **Redundant cues that already work.** Battery history uses solid columns for charging and cells for battery. The CPU redline is the last two cells. The pace tick is one slanted ink stroke with a dark halo. Occupied, showing elsewhere and empty Workspaces differ by underline, outline and weight, not colour.
- **Panel button focus.** Refresh, Mute, Disconnect and the calendar buttons invert to an ink fill. The slider thumb and the output rows get a clear ring. Use this as the model for fixes 2 and 3.
- **The AI panel.** "Closest to its limit" with the pace warning, the behind-pace note with the run-out time, the 429 note with the next check, and the plan, resets and stale chips are all clear and on-theme.
- **The wallpapers.** Overpass and Salt flats are drawn from the palette, lean with the bar, and look made for it in all six palettes. Keep both and keep the scheme tied to the wallpaper.
- **The palettes as a set.** Original, Gulf, Paddock, Volt, Afterglow and Chrome each change surface, ink and accent together and have a name with a reason. Dark-side text contrast is strong everywhere (ink 14:1 or more, muted 8.5:1 or more). Keep the measured ratios printed under each one.
- **Motion.** The 165 ms wedge glide, the 80 ms text change and the clip-path unroll with no fade or scale. Reduced motion turns all of it off.
- **Phone.** No horizontal page scroll at 390 px. Wide bars and panels scroll inside their own frames, and the stage scrolls to an opened panel.
