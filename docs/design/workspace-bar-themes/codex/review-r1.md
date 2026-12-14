# Codex themes: review, round 1

Codex delivered all of `PANELS.md` in every theme. Nothing is missing, every edge renders on both displays, and each theme has two strong procedural wallpapers. No theme reaches 9.5 in every category: Folio and Transit sit at 8.5 on finishing detail, and Porcelain and Solstice are capped at 7 by states that draw over other bar content.

## Scores

| Theme | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Folio (`codex-folio`) | Minimal | 9 | 8.5 | 9.5 | 9.5 | 9 | 9 | **8.5** |
| Porcelain (`codex-porcelain`) | Minimal | 9 | 7 (cap) | 9 | 9.5 | 8.5 | 9 | **7** |
| Solstice (`codex-solstice`) | Riced | 9.5 | 7 (cap) | 9 | 9 | 7 (cap) | 8 | **7** |
| Transit (`codex-transit`) | Riced | 9 | 8.5 | 9.5 | 9 | 8.5 | 8.5 | **8.5** |

| Section | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AI usage, rethought | 9 | 9 | 9 | 9.5 | 8.5 | 8.5 | **8.5** |
| Page | 9 | 8.5 | 9 | 9 | 8 | 8 | **8** |

Themes at 9.5 or more in every category: **0 of 4**.

## What was checked

- **Render**: headless Chrome at 1440 px, and at a true 390 px through `shots/phone.html`. No horizontal page scroll at 390 px, and no console errors.
- **Edges and displays**: all four themes on Top, Bottom, Left and Right, on the notched MacBook and the external display, with both wallpapers (32 edge and display combinations, 64 scenes). No capsule sits under the camera or outside its bar, the zones never overlap, and the windows leave room for the bar on each edge. No notch is drawn on the external display.
- **Anchoring**: all seven panels opened on each of the 32 combinations (224 openings). None leaves the screen, covers its bar or sits under the camera. Bottom bars open upward, side bars open sideways and top-align to the trigger until the screen edge clamps them, and the notched top centres panels on the bar.
- **`PANELS.md`**: every label, message, state and platform difference was searched for in each theme's section with the panel platform set to macOS, Windows and Linux. All are present, including the nine status lines, five sound errors, ten AI messages, all Bench titles and the three notice styles. Windows hides AI and memory pressure and shows "Page file" and `Alt+1`; Linux shows System Monitor and temperature without Condition.
- **Interaction**: the calendar pages through real months in both directions with correct ISO weeks; Esc closes and returns focus; a second click on a capsule closes it; Sound focuses its slider; mute, output and the device-only output work; switching Workspaces and layouts updates the bar, the windows and the Overview; `+4` opens the Overview with 13 cards; hover timings are 140, 60 and 280 ms; reduced motion is respected in CSS and script.
- **Notch choice**: on Bottom, Left and Right the strip beside the camera is left to the system menu bar, and the spec says why. That is one of the two options the brief allows.

Contact sheets are in `shots/`: `review-r1-edges-<theme>.jpg`, `review-r1-notch.jpg`, `review-r1-rail-error.jpg`, `review-r1-solstice-overlaps.jpg`, `review-r1-phone.jpg` and `review-r1-phone-panels.jpg`.

## AI usage, rethought (min 8.5)

A clean, careful panel. The pace tick is placed correctly for every limit (the weekly ticks match the time elapsed), the "Even pace" legend sits in the column heading, and stale readings get hatched meters. The rethink is modest, though: the capsule gained a reset time and the panel gained the forecast, and little else changed.

Fixes:

1. **Visual appeal**: add a row of four small panels to `#codex-ai` for stale, 429, needs sign-in and not configured. Today they only exist inside each theme's collapsed fold.
2. **Polish**: the note says "12% behind pace · runs out at 16:40", but the session resets at 11:51, so 16:40 is after the reset and contradicts the warning. Use "Runs out at 11:20, 31 min before the 11:51 reset". (The brief accepts either value, so this did not cap a score.)
3. **Polish**: in `aiCap()` the reset time is attached to the first account (`!i`), not the one with the lowest balance. Compute the tightest account.
4. **Cohesiveness**: carry the pace language into the capsule. When the shown limit is behind pace, tone its percentage with `var(--warn)` and put the run-out time in the tooltip and label.
5. **Usability**: neither capsule mode names the limit it shows. In Lowest balance, show "5 h · 2h 10m"; in By provider, add the limit to each item's title.
6. **Usability**: add a one-line summary under the title ("Closest: Claude session · 58% left · resets 11:51"), order accounts by urgency, and give "Resets in" the absolute time as a title.
7. **Ease of use**: the needs-sign-in and reconnect states are plain text. Make "Workspace bar page" a link, as the not-configured state does, or add a Reconnect button.
8. **Ease of use**: in Porcelain, Solstice and Transit an AI meter has two marks, the fill's end knob and the pace tick. Hide `.limit .track i:after` so the tick is the only mark.

## Folio (Strip, Minimal): min 8.5

The most complete theme on the page. The ink tab, serif readings, mono labels and ridge wallpapers read as one object on every edge, and Workspace names on the strip make it the easiest bar to read.

Missing or wrong: none.

Fixes:

1. **Visual appeal**: on rails, `justify-content:space-between` leaves 120 to 250 px voids between the Workspace column, the app and AI stack, and the readings. Pack `.start` under `.slots` with a 12 px gap and a hairline; keep `.end` at the far end.
2. **Polish**: the "in the bar" notice is 28 px tall in the 32 px notched bar and keeps a card shadow. Use `height:max(32px,var(--h))` and drop the shadow and radius.
3. **Polish**: the Memory stack and breakdown use `--ok`, `--warn` and `--bad` for Wired, Compressed and Cached files, so Cached files is alarm red. Use four ink tints (85%, 60%, 40%, 22%).
4. **Polish**: Lowest balance text on rails is 9 px; `PANELS.md` asks for 10 to 11 px.
5. **Polish**: `.rail .barError{top:32%}` clears the front app here only by chance. Put the error in flow in `.start`.
6. **Usability**: capsules are 26 px tall in a 28 px strip. Set `.cap{min-height:100%}` and raise the reset time to 12 px.
7. **Usability**: the 68 px notched slots have no overflow rule; a name longer than "Writing" will spill. Add an ellipsis and keep the tooltip.
8. **Ease of use**: every tap on "Open Activity Monitor ↗" shows "Couldn't open Activity Monitor." Keep that alert in the states sheet only.

## Porcelain (Card, Minimal): min 7

A calm frosted card. The ring motif runs from the Workspace marker through the meter knobs to today's date, and the silk wallpapers suit it.

Missing or wrong (1):

- **Bar error on Left and Right rails, both displays**: the warning icon is drawn on top of the front app icon (`shots/review-r1-rail-error.jpg`). Polish is capped at 7.

Fixes:

1. **Polish (cap)**: put the rail error in flow as the first child of `.start`, or hide `.front` while it shows.
2. **Polish and cohesiveness**: on the notched top the card floats at `top:8px`, so the camera cuts 24 px into a 36 px card and leaves a 12 px lip. Use `top:0; height:44px; border-radius:0 0 11px 11px`, or two cards that end 8 px from the camera.
3. **Polish**: the same status colours in the Memory breakdown; use four tints of `var(--detail)`.
4. **Polish**: 9 px Lowest balance text on rails; raise to 10 px.
5. **Visual appeal**: the 1.5 px ring over an 8% fill almost disappears on Celadon. Raise the fill to 14% and the current number to weight 650.
6. **Usability**: Current (solid ring) and Showing elsewhere (dashed ring) are the same shape. Keep the ring for Current and mark Showing with an underline or a corner tick.
7. **Usability**: the occupied dot is 4 px at 65% opacity to the right of the number, so "2 •" reads as punctuation. Move it under the number at full opacity.
8. **Ease of use**: the monitor button always shows the failure alert.

## Solstice (Pill, Riced): min 7

The one you would screenshot: a sun travelling between stars, glowing meter ends and two striking lake wallpapers. But the compact pill was never fitted with its own error, notice and Bench states, and its Workspaces carry no numbers.

Missing or wrong (4), all in `shots/review-r1-solstice-overlaps.jpg` or `review-r1-rail-error.jpg`:

- **Bar error on the pill** (External Top and Bottom, MacBook Bottom): the error is 308 to 331 px wide in a 674 to 768 px pill and covers Workspaces 1 to 4, including the current sun.
- **"In the bar" layout notice**: 205 px wide (190 px beside the camera) against a 160 px star track, centred on the display. It covers CPU and Memory, or the AI capsule on the MacBook top.
- **Bench progress in the notch sleeve** (MacBook Top): a 530 px panel hangs from the screen edge over a pill that floats at y 10 to 48 and covers the AI, CPU and Memory capsules.
- **Bar error on Left and Right rails**: the icon overlaps the front app icon.

Polish and usability are capped at 7.

Fixes:

1. **Polish and usability (cap)**: make the error a child of `.start`, sized to that zone with an ellipsis and the full text in the tooltip. Never place it over `.slots`.
2. **Polish (cap)**: render the "in the bar" notice inside `.slots` at the track's own width.
3. **Polish and cohesiveness (cap)**: a Pill has no notch sleeve. Use the stem form under the pill on the notched top too.
4. **Polish (cap)**: put the rail error in flow.
5. **Polish**: on the notched top the pill stretches to 1078 px and its top edge runs behind the camera. Split it into two pills that end 8 px either side of the camera.
6. **Polish**: 9 px Lowest balance text on rails.
7. **Usability and ease of use**: Workspaces 2, 3 and 4 are identical stars; the number shows only on hover or focus, never on touch. Keep the sun for Current, and draw the position numeral for the others with the star as a small mark above it.
8. **Cleanliness**: four solid accents in 670 px (amber sun, lilac stars, green battery, violet clock). Make the clock a 22% tint so the sun is the only solid shape.
9. **Cohesiveness**: draw the states-sheet fixtures and the Bench and notice surfaces with the theme's own treatments, not the shared skeleton.

## Transit (Rail, Riced): min 8.5

A confident metro map. The route line runs from the rail into the panel titles, the AI account list and both wallpapers, and the Left and Right rails are the best rails on the page.

Missing or wrong: none.

Fixes:

1. **Visual appeal**: First train puts near-black towers on a chartreuse sky, harsher than the mint bar. Lower the tower opacity and mix the sky 40% toward white.
2. **Polish**: on the notched top the route line runs about 30 px past the Music station to nowhere, while the left end stops at Code. End it at the last station or cap both ends.
3. **Polish**: on horizontal bars the occupied dot sits on the bottom edge of the strip. Use `bottom:3px`.
4. **Polish**: the 12 px CPU and Memory glyphs fill in inside a 22 px dial. Use a 26 px dial with a 14 px glyph at stroke 1.5, or drop the glyph.
5. **Polish**: 9 px Lowest balance text on rails; the "Narrow · Windows" fixture has no dials.
6. **Cleanliness**: two solid lime shapes on the horizontal bar. Make the clock an outline so the current station is the only solid.
7. **Usability**: Workspace icons hide the numbers, and the spec does not say what a Workspace without an icon shows. Always draw a 9 px position badge at the station's lower right.
8. **Ease of use**: the same badge lets ⌥1 to ⌥5 be learned from the bar. The monitor button always shows the failure alert.

## Page (min 8)

1. **Usability**: at 390 px the live desktop scales to 0.243. A capsule is 16 × 6 px and a panel opened there is 92 px wide (`shots/review-r1-phone-panels.jpg`). Panels opened from the "Actual size" close-ups are real size and work well, but the helper text does not say so. Under 720 px, open panels from the scene as the fixed real-size popup too.
2. **Usability**: the close-ups show only the narrow external bar. Add a notched MacBook top at real size.
3. **Polish**: the AI settings fixture uses a native checkbox, default disclosure markers and the gallery's dark control inside a themed panel.
4. **Polish**: the capsule fixtures drop theme treatments (Transit dials, clock pills).
5. **Cohesiveness and cleanliness**: all four state folds and the spec are collapsed by default. Open the first and add "Expand all".
6. **Ease of use**: the jump links are 19 px tall; "Try a state" hides the Bench, notice and error demos in a disclosure.
7. **Visual appeal**: open each theme section with a full-width band of its wallpaper.
