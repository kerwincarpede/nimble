# Overdrive theme: review, round 3

Rated from headless Chromium renders of `index.html` with the web fonts loaded. I looked at the live desktop at real size on all four edges of both displays in dark and light, all ten panels open on the top, bottom, left and right edges of the external display and on the top and right edges of the notched MacBook, all six palettes in dark and light, every tile of the states sheet in dark and light, all 32 panel states, Bench progress, the layout notices, real keyboard focus on the bar and inside panels, a true 390 px viewport with a tap on a capsule, and 2× to 3× close-ups.

Contrast was measured three ways: from the palette values; on the computed open-capsule band; and from pixels, on every rendered text node, icon and meter of the panel sheet, the states sheets and the live bar with each panel open, in all twelve palette sides (about 1,900 samples a side). Colour-blind separation used Machado matrices and OKLab distance (ΔE × 100; under about 6 two small marks read as one colour, 10 or more is comfortable).

I scored before reading `review-r2.md`, then checked its fixes.

**Result: one short round from ship.** Nothing is missing that caps a score and no edge or display breaks. Three categories are at 9.5. Four sit at 9 for a small set of visible or measured slips. Fixes 1 to 4 below are four CSS changes and would bring every category to 9.5.

## Scores

| Category | Score | Why it is not 9.5 |
| --- | --- | --- |
| Visual appeal | 9.5 | |
| Polish | 9 | The AI panel's lead block wraps its name and leaves a lone "h" on a second line. The clock wedge goes dull when its panel is open or the pointer is over it. The weak Wi-Fi glyph all but vanishes. On rails the volume glyph is 12 px beside 14 to 16 px neighbours. |
| Cohesiveness | 9.5 | |
| Cleanliness | 9.5 | |
| Usability | 9 | Text and cells on an open or hovered capsule fall under the theme's own contrast rule in most palettes (fix 1), the open clock falls to 3.45:1 in two light palettes (fix 2), and weak Wi-Fi measures 1.5 to 1.9:1 (fix 4). |
| Ease of use | 9.5 | |
| Palettes | 9 | Six distinct, well-judged palettes with designed light sides. The measured faults are the open-capsule failures above, which touch eleven of the twelve sides, a few muted tones a hair under 4.5:1 in Chrome, Gulf and Paddock light (fix 5), and a spec claim about warn and accent that the numbers do not support (fix 6). |
| **Minimum** | **9** | |

## Missing

Nothing from `PANELS.md` or the brief is missing in a way that caps a score. Every edge works on both displays, and panels anchor correctly: 6 px from the bar, upward from a bottom bar, sideways from a rail, top-aligned to the trigger and kept 10 px inside the screen.

One gap in what the page shows, not counted as a cap:

- **Lowest-balance capsule, warn and stale.** The states sheet shows the lowest-balance mode as ok (58%) and bad (8%). The brief asks for ok, warn, bad and stale in both modes. The same cells and value tones are proven in the by-provider tiles and the CSS covers both modes with one rule, so I did not cap for it. Add two tiles: under 30% and stale.

## Round 2 fixes, checked

| # | Round 2 fix | Status |
| --- | --- | --- |
| 1 | Clock focus ring crossing its date | **Done.** Top and bottom: the slanted ring clears the text on all sides. Rails: an upright ring starting under the slanted top, with about 4 px of air around "Mon 14". Checked in Original dark and Chrome light. |
| 2 | Memory header changing height | **Done.** One line with all four chips, "Critical pressure" and "Pressure unavailable" included. |
| 3 | Lit cells under 3:1 on an open capsule, Original and Volt light | **Done for the accent.** `#bd6000` and `#648200` measure 3.02 and 3.01 on the open band. The band still fails for other tones (fix 1 below). |
| 4 | Stale percentage in Chrome light | **Done.** Opacity is .8 and no stale value was measured under 4.5:1. |
| 5 | Warn against bad for deuteranopes | **Done.** A computed light fill (`--od-warn`, warn mixed 66% with `#f5a800`) gives `#a27300` to `#ac730c`. Against bad it is ΔE 19 to 23 under deuteranopia on every light side. Chip markers are split like the cells. Side effect: on Original light and Volt light the fill now sits close to the accent (fix 6 below). |
| 6 | Paddock light ok, Chrome dark ink | **Done.** Paddock light ok is `#1a5c96`; Chrome dark ink is `#b8c0cc`, ΔE 15 from its accent. |
| 7 | States for Network, Bluetooth and Teams | **Done.** Five bar tiles (default, weak Wi-Fi, in a call, wired with nothing connected, offline with Bluetooth off and Teams not running) and eight panel states. |
| 8 | "Premium interactions" wrapping | **Done.** One line at 400 px. |
| 9 | Battery status line moving | **Done.** Under the numeral in every state. |
| 10 | Three focus styles in panels | Unchanged, and fine. Each is clear and suits its shape. |
| 11 | Disabled "Today" | **Partly.** 3.4 to 3.7:1 on five light sides, still 2.73:1 in Chrome light (nitpick 12). |
| 12 | CPU chart axis | **Done.** "100%" only. |
| 15 | Side bars on a notched MacBook | **Done in the spec**, which now says a side bar covers the first 46 px of the menu bar. |
| 16, 17 | Rail AI capsule; page nav height | The rail capsule is unchanged; which account it shows is the app's choice. I did not re-measure the page's nav links. |

## Fixes, most important first

### Real defects

**1. The open and hovered capsule band is too strong for the status tones (usability, palettes).**

- Element: `.bar-cap .bar-slot:not(.bar-workspace)::after`, and the same tint on a hovered Workspace slot (`.bar-workspace:hover::before`).
- Property: `background: color-mix(in oklab, var(--bar-ink) 12%, transparent)`.
- Value: `6%`.
- Why: at 12% the band is where the reader looks, and it breaks the spec's "on the open capsule too". Computed on the band:
  - Bad text ("8%", low battery "12%") on the dark sides: Gulf 4.18, Afterglow 4.31, Volt 4.32, Paddock 4.34, Original 4.35.
  - Warn text ("24%") on the light sides: Paddock 4.04, Afterglow 4.25, Gulf 4.30, Volt 4.33, Chrome 4.36.
  - Muted text: Gulf light 4.26, Paddock light 4.45. The rail's "+3" in Gulf light measured 4.34 from pixels.
  - Warn cells on all six light sides: 2.65 to 2.93, under 3:1.
- At 6% the worst text across all twelve sides is 4.60:1 and the worst fill is 3.01:1. The 2 px accent underline already says "open", so the band can be quieter. Check hover still reads on Chrome dark, where the surface is flattest.

**2. The clock wedge dulls and loses contrast when open or hovered (polish, usability).**

- Element: `.bar-cap .bar-slot.bar-device-clock::after` (hover and `[aria-expanded=true]`).
- Property: `background: color-mix(in oklab, var(--bar-on-accent) 16%, transparent)`.
- Value: `background: none`, and mark the open state the way every other capsule does, with the line in the wedge's text colour: `box-shadow: inset 0 -2px 0 var(--bar-on-accent)` on a top or bottom bar and on the rail slab. For hover alone, the same line at half opacity.
- Why: measured from pixels with the Clock panel open, the date and time are 3.45:1 in Original light (`#140900` on `#a15100`), 3.48 in Volt light and 4.13 in Afterglow light. In dark the wedge turns from bright amber to a duller one and looks disabled at the moment it is most active. The accent block at the end of the bar is the theme's signature and should stay at full strength.

**3. The AI panel's lead block wraps to a lone "h" (polish).**

- Element: `.bar-ai-hero-name` in `.bar-ai-hero` (grid columns measured at 246 px and 86 px).
- What is wrong: "Claude · Personal · Session 5 h" does not fit 246 px, so "h" drops to a line of its own, in every palette and on every edge. It is the first thing read in the theme's best panel.
- Value: give the name the full width, `grid-column: 1 / -1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis`, and move `.bar-ai-hero-value` ("58% left") up beside the "Closest to its limit" caption (`grid-row: 1; grid-column: 2; align-self: start`). The name then has 332 px. I did not render this; check it with the longest sample, "Antigravity · Personal · Gemini 3 Pro".
- Why: a one-letter orphan in a block set in 12 px mono reads as a layout fault, and the block changes height with the account name.

**4. Weak Wi-Fi is close to invisible (usability, polish).**

- Element: `.bar-network[data-connection=wifi]` in its weak state, `.bar-network-waves .bar-network-arc` (the unlit arcs).
- What is wrong: only the 1.7 px dot is lit. The arcs measure 1.87:1 on Original dark and 1.48 to 1.54:1 on the light sides, so at 16 px the glyph reads as a faint smudge or an empty slot, and it is quieter than "offline", which is the worse state.
- Value: light the dot and the innermost arc in `--bar-ink-muted` at full strength, and draw the two outer arcs at `opacity: .45`. The lit part then carries 3:1 with enough area to be recognised as Wi-Fi with one bar.
- Why: icons must hold 3:1, and a weak connection is exactly when someone looks at this glyph.

**5. Three muted tones a hair under 4.5:1 (palettes).**

- `Chrome.light.inkMuted`: `#545c68` → `#4b535f`. Bench progress text measures 4.03 to 4.45 ("Launch", "3 / 5", "Opening app…") because the Bench adds its own opacity, and "AI —" with no accounts measures 3.55.
- `Gulf.light.inkMuted`: `#4a6174` → `#43596b`, and `Paddock.light.inkMuted`: `#525f4d` → `#4b5846`. Days outside the month in the calendar measure 4.30 and 4.48. With fix 1 these two changes also give the muted tone more room on the band.
- Why: small text, each a few hundredths to half a point short. None is hard to read; all three are one-value changes.

**6. Warn against accent: correct the spec, and make the split do more (palettes).**

- What is wrong: the spec says ok, warn and bad "stay apart from each other and from the accent" in normal sight and under simulated protanopia, deuteranopia and tritanopia. For the light warn fill against the accent that is not so: Original light `#a27300` against `#bd6000` is ΔE 6 in normal sight, 3 under protanopia and 1 under deuteranopia. Volt light `#aa710b` against `#648200` is 12, 2 and 4. In Original dark, warn text `#ffec9d` is ΔE 7 from the ink `#fff1da`.
- I tried olive and gold fills for Original light, oranges for Volt light, and six deeper yellows for Original dark. None clears 10 against the accent without dropping under 3:1 or moving closer to bad or to the ink. An amber accent leaves no free yellow. So the colours stay.
- Change: in the spec's Colour section, say that warn is told from the accent by its split cell and split marker, not by hue, in Original and Volt. Then widen the split so it survives at bar size: in `.bar-ai-reading .bar-segments[data-level=warn]` the 2 px gap in an 8 px cell is clear at 3× and thin at 1×; make the AI meter 10 px high like the CPU and Memory meters and keep the 2 px gap centred. That also removes the two meter sizes in one bar (nitpick 8).
- Why: the cue beyond colour is the right answer here and already built. The spec should claim what is true, and the cue should be easy to see at real size.

**7. Show the lowest-balance capsule in warn and stale (usability).**

- Add `s-ai-lowest-warn` (under 30%) and `s-ai-lowest-stale` to the states sheet. See Missing.

### Nitpicks

8. **Two meter sizes in the bar.** AI meters are 25 × 8 px with 1 px gaps; CPU and Memory are 43 × 10 px with 2 px gaps. With four providers the narrower meter is sensible. Match the height (10 px) and keep the width.
9. **Rail volume glyph** is 12 × 12 px; Wi-Fi, Bluetooth and Teams are 16 px and CPU and Memory 14 px. Set `.bar-device-volume .bar-device-icon` to 14 px on rails.
10. **Footer buttons differ.** "Open Activity Monitor ↗" hugs its text at the left. "Open network settings", "Open Bluetooth settings" and "Open Teams" are full width and centred (`.bar-network-settings { width: 100%; justify-content: center }`). Make the three newer ones hug the left like the first.
11. **Lowest-balance capsule.** The behind-pace arrow touches the value ("↘58%") while a space sits before it. Give `.bar-ai-behind` `margin-inline-end: 3px`.
12. **Disabled "Today" and "Checking…" in Chrome light** are 2.73 and 2.79:1. Exempt as disabled, but "Checking…" is a status people read. Raise the disabled opacity on Chrome light until it reaches 3.5:1, as the other light sides do.
13. **"All" layout notice.** The 10 px label "Accordion" runs to both edges of its wedge and nearly touches "Scrolling". Add 4 px to each option's inline padding.
14. **Network offline panel.** "No connection" sits about 10 px above its button; other panels leave 20 px under the lead line. Use the same gap.
15. **Lit cells against the unlit track** are 2.8:1 in Original light and Volt light (3.9:1 against the surface). Lit and unlit differ clearly in practice. If the tracks are ever retuned, lighten these two a step (`#e6d5b8`, `#d2d7c0`).
16. **Light status tones are deep** (ok 5 to 8:1, bad about 9:1), so "Charging" in Gulf and Afterglow light reads nearly black-green and low battery reads wine, not red. I tested brighter reds: they move bad closer to the warn fill and to ok under deuteranopia (ΔE 8 to 10), so the maroon is the right trade. Recorded so nobody brightens it.
17. **Page, not theme.** At 390 px the 380 and 400 px panels sit in a 358 px frame, so the right 22 to 42 px (the values column) is cut until the frame is scrolled, with no hint that it scrolls. Drop the page gutter to 5 px under 400 px, or fade the right edge of `.panel-scroll`.

## What would bring each category to 9.5

- **Polish:** fixes 2, 3 and 4, with nitpick 9.
- **Usability:** fixes 1, 2 and 4. Fix 7 completes the sheet.
- **Palettes:** fixes 1, 2 and 5, and the spec correction in fix 6.
- Visual appeal, cohesiveness, cleanliness and ease of use are at 9.5 now. Nitpicks 8 and 10 protect cleanliness and cohesiveness.

## What must be kept

- **It is the original design on every edge.** `#1d1919`, `#fff1da` and `#ffb242`, a solid 30 px full-length band, the 17 degree wedge, eight-cell meters and the accent clock block at the end. At a glance it is Codex Strip · Riced, and it still says "watching a long build".
- **The rails.** The wedge becomes a leaning slab, meters keep their slant, the clock stacks into an accent block at the foot, and left and right mirror without flipping the lean. Panels open sideways with the accent edge on the far side.
- **The notch gates.** The band runs through at 32 px with a slanted hairline either side of the camera and the front app beside it. Off the top edge, the strip stays with the menu bar.
- **Panels.** Title in an accent wedge, raised subtitle band, a 3 px accent edge on the side away from the bar, heavy slanted hero numeral, cells for every meter, history column and core bar, the capped ink peak cell and dashed average. Network, Bluetooth and Teams match the older seven.
- **The AI panel.** "Closest to its limit" with the pace warning and run-out time, the pace tick and its one-line key, plan, resets, stale, 429 and sign-in chips, and the alert notes with a 3 px rule.
- **Cues beyond colour.** Split warn cells and markers, solid bad cells, hollow stale cells, the two-cell redline, solid charging columns against celled battery columns, and underline, outline and weight for Workspace states.
- **Focus.** The slanted ring in the text colour on every slot, the ring inside the clock wedge in its own text colour, ink-fill inversion on panel buttons. All fixed since round 2; do not touch.
- **The open capsule's 2 px accent underline** and the 6 px panel gap. Only the band's strength changes.
- **Bench progress and the layout notices,** hanging from the bar with the same square surface and accent edge, on both displays.
- **The palettes as a set.** Original, Gulf, Paddock, Volt, Afterglow and Chrome each move surface, ink and accent together, and each light side is designed, not inverted. Ink is 8.9:1 or better and muted ink 5.5:1 or better on the surface everywhere. Keep the computed light warn fill, the deep maroon bad on light, and the measured ratios printed under each palette.
- **The wallpapers.** Overpass and Salt flats draw from the palette and lean with the bar.
- **Motion.** The 165 ms wedge glide, the 80 ms text change and the unroll with no fade or scale; reduced motion turns everything off, the steam included.
- **Phone.** No horizontal page scroll at 390 px, and the stage scrolls to an opened panel.

## Captures

In `.playwright-mcp/review-r3/` (ignored by Git): `stage-*` (eight edge and display renders at real size, dark and light), `zoom-*` (3× bar close-ups per edge), `p2-*` (every panel at 2× on the top, bottom, left and right edges, and on the notched top and right), `pal-*` (six palettes, dark and light, AI panel open), `sec-*` and `sheet-states-*`, `sheet-bench-*`, `sheet-notice-*` (states), `sheet-focus-*` (keyboard focus), `sheet-ai-light.png` and `sheet-small.png` (warn against accent, weak Wi-Fi), `fig-*` (single figures at 2×), `m390-*` (phone).
