# Gemini Workspace bar styles: review, round 3 (final)

Twelve designs, two per layout (one Minimal, one Riced each), so coverage is complete. **Eight designs reach 9.5 in every category:** Monolith, Periwinkle Horizon, Vellum, Keycap Deck, Pebbles, HyprGlass Aurora, Aperture and Dynamic Capsule. The other four (Carbon Hairline, Noctalia Tape, Margin and Caelestia Spine) have a minimum of 9. No design is below 9 in any category.

Scores are for the page as it is now, scored fresh. The review used a 1440 px render and a true 390 px render (device emulation, cross-checked against `shots/mobile-390.html`: the two renders match), 3× to 8× crops of every bar on both wallpapers, hover, press and keyboard-focus captures, panels on both wallpapers and at 390 px, the dark and light scenes, all three Nimble modes, measurements of every target, marker and label, and a read of `app.js` and `styles.css`. The contact sheets are in `shots/` with the prefix `rv3-sheet-`.

## Scores

| Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min | Round 2 min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `gemini-nimble-minimal` Monolith | Nimble | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 8.5 |
| `gemini-nimble-riced` Periwinkle Horizon | Nimble | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 8.5 |
| `gemini-strip-minimal` Carbon Hairline | Strip | Minimal | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 9 |
| `gemini-strip-riced` Noctalia Tape | Strip | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 9 |
| `gemini-card-minimal` Vellum | Card | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 9 |
| `gemini-card-riced` Keycap Deck | Card | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 8.5 |
| `gemini-islands-minimal` Pebbles | Islands | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 9 |
| `gemini-islands-riced` HyprGlass Aurora | Islands | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 9.5 |
| `gemini-pill-minimal` Aperture | Pill | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 9 |
| `gemini-pill-riced` Dynamic Capsule | Pill | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 9.5 |
| `gemini-rail-minimal` Margin | Rail | Minimal | 9 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 8.5 |
| `gemini-rail-riced` Caelestia Spine | Rail | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 9 |
| Page | | | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9 | 9 |

## Did the round 2 fixes land?

Nearly all of them. Checked in the render and in the source:

| Round 2 point | Status |
| --- | --- |
| Notch sleeve lopsided, 38 px dead after Workspace 5 (both Nimble) | **Fixed.** Halves are sized to their content: buttons at x 576 to 664 and 848 to 906, sleeve 568 to 914, 8 px at both ends. |
| Hover fills the slot, marker is a smaller pill (Monolith, Periwinkle Horizon, Noctalia Tape, Carbon Hairline) | **Fixed.** Hover is an inset tile in all four, and matches the marker pill in the three that have one. The occupied dash, dot or underbar now meets the hover tile's bottom edge in those four: a new nit. |
| Nimble close-up 1148 px for a 1512 px bar | **Fixed.** The stage is 1512 px and opens centred on the sleeve. |
| Periwinkle rim hidden behind the camera housing | **Fixed.** Sleeve is 38 px; the rim runs unbroken 2 px below the 36 px housing. |
| Periwinkle: "Desktop Empty workspa…", mixed icon colours, tracked name capsule, filled app chip | **Fixed.** "Desktop No windows" fits; icons are periwinkle with a green bolt only; tracking is 0; the chip has no fill. |
| 13 px icons on half pixels in seven designs | **Fixed.** Icons are 14 px (battery 16 px) and sit on whole-pixel rows. |
| Focus rings clipped by the screen edge | **Fixed.** Sleeve buttons and Carbon Hairline's cells use inset rings. |
| Loose Geist Mono dates (Carbon Hairline, Keycap Deck) | **Fixed.** |
| Carbon Hairline: underbar cuts between cells | **Fixed.** It slides, 120 ms linear. |
| Noctalia Tape: icon + ring + value, 22 px readings | **Fixed.** Icon-in-ring gauges; readings are 24 px with a 32 px full-height hit area. |
| Vellum and Pebbles: dot crowds the numeral, press drops the numeral, ring touches hover | **Fixed.** 28 px slots, dot clear of the numeral, press scales the backing only. |
| Pebbles: 34 px and 36 px islands | **Fixed.** All three are 34 px. |
| Keycap Deck: three wells and five dividers, dim current legend, amber panels | **Fixed.** One readout well with one divider, white legend on the lit cap, periwinkle panels with amber for today only. |
| Aperture: weak current marker, loud Claude ring, fractional width | **Fixed.** 24 × 22 px backing and 14 px bar glide together; ring track is 14%; the pill is 320 px. |
| Margin: "Obsidi…" clipped, slots at x = 3.5, anonymous look | **Fixed, with a remaining flaw:** nothing clips and slots sit at x = 4, but "Obsidian" now spans 37 of the rail's 44 px. |
| Caelestia Spine: front app has no name, trays on fractional y, tight "MON 14" | **Partly.** The tile is named and has a hover chip; trays sit on whole pixels. The name and the date now run edge to edge inside their tiles (0.9 to 2.6 px of margin). |
| Keyboard: Tab from an open trigger skips the panel | **Fixed.** Enter moves focus into the panel, Tab walks through it and back, Escape returns to the trigger; `aria-controls` is set. |
| Wallpaper toggles re-render the card and reset inner scroll | **Fixed.** Wallpaper and mode changes update in place. |
| HyprGlass Aurora: 0.33 px date tracking | **Not fixed** (nit). |
| Dynamic Capsule: fractional width | **Not fixed** (nit). `snapPillWidths()` covers `.pm-pill` only. |

## What still holds four designs back

1. **Labels too wide for a rail (Margin, Caelestia Spine).** A 44 to 48 px column cannot hold "Obsidian" or "Mon 14" horizontally with room to spare. In Spine the text touches the tile rims.
2. **10 px gauge icons (Noctalia Tape, Caelestia Spine).** The 16 px glyphs are scaled to 10 px, so strokes are 0.94 px and blur at 1×.
3. **Carbon Hairline has no signature.** Everything is correct and nothing is memorable.

## Fixes by design

### `gemini-nimble-minimal` Monolith (min 9.5)

Reaches the target: a black sleeve that clears the camera with 8 px at both ends, a white 26 × 24 px marker, and quiet monochrome glass wings that read on both wallpapers.

- **Nit (hover):** the 6 × 2 px occupied dash (`::after`, `bottom: 6px`, y 30 to 32) is cut by the hover tile's bottom edge (`::before`, `inset: 7px 1px`, ends at y 31). Set `bottom: 9px` so the dash sits inside the tile, or `bottom: 3px` so it clears it.
- **Nit (focus):** the keyboard ring is the whole 28 × 38 px slot while hover and the marker are 26 × 24 px. Draw the ring on the tile: `::before { box-shadow: inset 0 0 0 2px #8297ff }`.
- **Nit (scene):** windows start at y 50, 16 px under the 34 px capsules, but 12 px from the sides. Reserve 46 px.
- **Nit (balance):** the sleeve runs 188 px left and 158 px right of the camera centre because the halves hold 3 and 2 Workspaces. It reads as deliberate; no change needed unless a symmetric sleeve is wanted.

### `gemini-nimble-riced` Periwinkle Horizon (min 9.5)

Reaches the target: the periwinkle rim now runs unbroken under the camera housing, the wings speak one colour, and Workspace 5 reads "Desktop No windows" in full.

- **Nit (hover):** the 4 px occupied dot (`bottom: 5px`, y 29 to 33) straddles the hover tile's bottom edge (y 31). Set `bottom: 8px` (y 26 to 30) to keep it inside the tile.
- **Nit (focus):** the ring is the full 28 × 38 px slot; draw it on the 26 × 24 px tile like the marker.
- **Nit (motion):** `nm-sweep-run` animates `left`. Animate `transform: translateX()` so the sweep stays on the compositor.
- **Nit (scene):** windows start at y 50, 14 px under the 36 px capsule bottom, but 12 px from the sides. Reserve 48 px.

### `gemini-strip-minimal` Carbon Hairline (min 9)

Disciplined and faultlessly typeset, with a sliding underbar and a flush ink-only panel, but it still has no mark of its own beyond a well-set i3bar.

- **Visual appeal:** give the Workspaces one signature. Replace the 3 px round occupied dot with a 4 × 2 px tick on the underbar's own row (`bottom: 2px`, y 24 to 26), so occupied is a short tick and current is the 12 px bar that slides along the same line: a ruler along the strip's bottom edge.
- **Visual appeal:** that change also removes the one collision. Today the dot (y 22 to 25) sits on the hover tile's bottom edge (`::before { inset: 3px 2px }`, ends at y 25).
- **Nit (panel):** the flush panel is square (0 0 2px 2px), but its badge and the calendar's today cell keep 5 px radii. Set `.pop-badge` and `.pop-cal-day.is-today` to `border-radius: 2px` for this theme.

### `gemini-strip-riced` Noctalia Tape (min 9)

The icon-in-ring gauges, trays and concave fillets make a convincing Noctalia strip with full-height targets; the remaining flaws are in the smallest details.

- **Polish:** the gauge icons are the 16 px glyphs scaled to 10 px, so their strokes are 0.94 px. At 1× (non-Retina Linux and Windows displays) the CPU and Memory glyphs blur into blobs inside the 18 px ring; see `shots/rv3-sheet-gauges-1x-2x-8x.jpg`. Draw 10 px glyphs on a 10 × 10 grid with 1.25 px strokes and fewer parts (CPU: 5 px square with four pins; Memory: 8 × 4 px bar with three legs; Volume: cone and one wave).
- **Polish:** two hover shapes share one bar. Workspace hover is an inset 22 × 18 px pill; reading hover is a full 24 px block flush to the tray's edge. Draw reading hover as `::before { inset: 3px 2px; border-radius: 5px }`.
- **Polish:** the 6 × 2 px occupied underbar (`bottom: 6px`, y 24 to 26) crosses the bottom edge of the hover and focus pill (y 25). Set `bottom: 8px` (y 22 to 24) so it sits inside the pill.
- **Nit:** `.sr-ws-label` lands on y 10.5. Give it `line-height: 12px` so it sits on a whole pixel.

### `gemini-card-minimal` Vellum (min 9.5)

Reaches the target: a calm frosted card whose hairline ring, clear occupied dots and backing-only press are finished on both wallpapers.

- **Nit:** the front-app text changes the left group's width on a switch (307 to 325 px). Harmless here because the card's edge does not move.

### `gemini-card-riced` Keycap Deck (min 9.5)

Reaches the target: with one readout well, a white legend on the lit cap and periwinkle panels, the raised keycaps are now the only objects that stand up, and they sink 2 px when pressed.

- **Nit (light wallpaper):** the current cap is a pale lavender beside white caps, so the LED bar and the navy legend carry most of the state. Raise the light `--t-key-cur-bg` to about `rgba(72, 95, 223, 0.28)`.
- **Nit (scene):** the 38 px card ends at y 46 and windows start at y 56, a 10 px gap against 12 px at the sides. Reserve 58 px.

### `gemini-islands-minimal` Pebbles (min 9.5)

Reaches the target: three 34 px frosted pills with concentric 28 px slots, an unmistakable inverted disc and round hover, press and focus states that never touch the dots.

- **Nit (motion):** the left island's right edge jumps (322 to 340 px) when the front app changes, while the disc glides for 210 ms. Give the island `transition: width 210ms cubic-bezier(.22, 1, .36, 1)` on a measured width, or a fixed front-app width as Periwinkle Horizon has.

### `gemini-islands-riced` HyprGlass Aurora (min 9.5)

Still at the target: gradient rims, a recessed Workspace well, tinted reading chips and chip-tinted panels hold together on both wallpapers.

- **Nit (carried from round 2):** `.ir-clock-date` still has `letter-spacing: 0.03em` (0.33 px). Use 0.
- **Nit (scene):** the 36 px islands end at y 44 and windows start at y 54, a 10 px gap against 12 px at the sides. Reserve 56 px.
- **Nit (motion):** the left island's width jumps with the front app (314 to 332 px). Animate it with the 260 ms spring, or fix the front-app width.

### `gemini-pill-minimal` Aperture (min 9.5)

Reaches the target: the gliding backing and 14 px bar make the current Workspace plain, the Claude ring no longer leads, and the pill sits at a true 320 px on a phone.

- **Nit:** the clock button has about 4 px of side padding, so its hover backing and focus ring crowd "Mon" and "09:41". Use `padding: 0 8px`.
- **Nit (focus):** the Workspace ring is the full 24 × 30 px slot and touches the pill's top and bottom edges. Draw it on the 24 × 22 px backing.

### `gemini-pill-riced` Dynamic Capsule (min 9.5)

Still at the target and the most jewel-like of the twelve: recessed track, spring disc, spark-in-ring Claude chip and double-rimmed drawers at the capsule's own width.

- **Nit (carried from round 2):** `.pr-pill` is still 316.27 px wide, so its contents sit at x = .86. `snapPillWidths()` selects only `.pm-pill`; add `.pr-pill`.
- **Nit (spec):** the table says "about 330 px wide"; the capsule is 316 px.

### `gemini-rail-minimal` Margin (min 9)

A tidy flush column with whole-pixel slots, a clear edge cursor and a strong stacked clock, held back by horizontal labels that a 44 px rail cannot hold with room to spare.

- **Polish:** the 9 px app label fills the rail. "Obsidian" is 37 px wide with 3.4 px to the screen edge and 2.5 px to the hairline; "Desktop" has about 4 px; any longer name hits the 40 px cap and clips. Turn the label on its side: `writing-mode: vertical-rl; transform: rotate(180deg)`, Geist 11 px 500 at 82% ink, `max-height: 120px` with an ellipsis, centred under the icon.
- **Polish:** "MON 14" is 32.4 px in the 38 px clock button, so the text is 2.8 px from the 2 px focus ring. Set it in Geist 9 px 500 as "Mon 14" (about 30 px), or make the clock button 40 px wide.
- **Visual appeal:** the turned label is also the signature the rail lacks. Place icon and label in the middle of the column (`margin-block: auto` between the Workspaces and the readings), which fills the empty stretch and puts the front app where the brief's Rail has it.

### `gemini-rail-riced` Caelestia Spine (min 9)

The most striking design in the set, with three unmistakable Workspace states and integer-locked trays, but two labels now run edge to edge inside their tiles.

- **Polish:** `.rr-app-name` touches the app tile's rim. In the 36 px tile "Obsidian" is 34.2 px (0.9 px each side), "Desktop" 33 px (1.5 px) and "Ghostty" 30.8 px (2.6 px), squeezed further by `letter-spacing: -0.04em`; see `shots/rv3-sheet-labels-rails.jpg`. Make the tile icon-only (36 × 36 px) and set the name under it on the bare spine: Geist 9 px 500, `letter-spacing: 0`, `max-width: 44px` (Obsidian then keeps about 5 px each side).
- **Polish:** `.rr-day` "Mon 14" is 32.1 px in the 36 px clock tile, 1.9 px from each rim (round 2 measured 3 px). Widen `.rr-tray`, `.rr-app-tile` and `.rr-clock` to 40 px (4 px spine margins) and set the date at weight 500: it then keeps about 4.5 px each side.
- **Polish:** the 10 px gauge icons have 0.94 px strokes and blur at 1× inside the 24 px rings. Use 12 px icons (1.1 px strokes) in the 24 px ring, or the 10 px grid-drawn glyphs suggested for Noctalia Tape.

## Page

- Coverage is complete: 6 layouts, each with one Minimal and one Riced design.
- No horizontal page scroll at a true 390 px (scrollWidth 390). The sticky nav, both wallpaper toggles and the Nimble mode switch work. Pills render at 1:1 on a phone; wide bars scroll inside their own box; every panel stays on screen at 390 px.
- Workspace switching updates every copy of a design (close-ups, variants, scene), slides the scene's windows in the direction of the switch, and is instant under `prefers-reduced-motion`.
- **Calendar:** the clock panel's calendar ends at 27 December in all twelve designs. Add the last row (28, 29, 30, 31, then 1 to 3 January dimmed).
- **Front-app width:** the front-app text changes the width of its capsule, tray or island on a switch with no transition (Monolith capsule 174 to 192 px, Pebbles island 322 to 340 px) while the marker glides. Animate the width with each design's own duration, or give the front app a fixed width as Periwinkle Horizon has (204 px).
- **Touch:** no hover rule is wrapped in `@media (hover: hover)`, so on a phone the hover backing stays on the last tapped Workspace or reading until the next tap.
- **Rails:** both rails place the front app directly under the Workspaces (y 166 to 217 of 900), not in the middle of the column as the brief's Rail describes.

## Summary

Round 3 fixed every round 2 flaw that held a score down: the notch sleeves are balanced and the rim is unbroken, hover matches each marker, dots and numerals no longer collide, the keycap deck has one readout well, and panels take the keyboard. Eight of twelve designs now reach 9.5 in every category. Carbon Hairline, Noctalia Tape, Margin and Caelestia Spine sit at a minimum of 9: Carbon still lacks a signature, Noctalia and Spine have 10 px gauge icons that blur at 1×, and both rails carry horizontal labels that are too wide for their column (Spine's touch the tile rims).
