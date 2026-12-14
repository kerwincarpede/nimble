# Gemini Workspace bar styles: review, round 2

Twelve designs, two per layout (one Minimal, one Riced each), so coverage is complete. **Two designs reach 9.5 in every category: HyprGlass Aurora and Dynamic Capsule.** Six more have a minimum of 9; four have a minimum of 8.5. Every design's minimum rose from round 1.

Scores are for the page as it is now, not relative to round 1. The review used a 1440 px render and a true 390 px render (device emulation, cross-checked against `shots/mobile-390.html`), 3× and 4× crops of every bar on both wallpapers, hover, press and keyboard-focus captures, every panel on both wallpapers, the dark and light scenes, all three Nimble modes, a mid-switch frame, measurements of every target and position, and a read of `app.js` and `styles.css`. Captures are in `shots/` with the prefix `rv2-`.

## Scores

| Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min | Round 1 min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `gemini-nimble-minimal` Monolith | Nimble | Minimal | 9 | 8.5 | 9.5 | 9.5 | 9.5 | 9.5 | **8.5** | 6.5 |
| `gemini-nimble-riced` Periwinkle Horizon | Nimble | Riced | 9 | 8.5 | 9 | 9 | 9.5 | 9.5 | **8.5** | 6.5 |
| `gemini-strip-minimal` Carbon Hairline | Strip | Minimal | 9 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 8 |
| `gemini-strip-riced` Noctalia Tape | Strip | Riced | 9 | 9 | 9.5 | 9 | 9 | 9.5 | **9** | 7 |
| `gemini-card-minimal` Vellum | Card | Minimal | 9 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 8.5 |
| `gemini-card-riced` Keycap Deck | Card | Riced | 9 | 9 | 9 | 8.5 | 9 | 9.5 | **8.5** | 7.5 |
| `gemini-islands-minimal` Pebbles | Islands | Minimal | 9 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** | 8.5 |
| `gemini-islands-riced` HyprGlass Aurora | Islands | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 8 |
| `gemini-pill-minimal` Aperture | Pill | Minimal | 9 | 9.5 | 9.5 | 9.5 | 9 | 9.5 | **9** | 7.5 |
| `gemini-pill-riced` Dynamic Capsule | Pill | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** | 8.5 |
| `gemini-rail-minimal` Margin | Rail | Minimal | 8.5 | 8.5 | 9.5 | 9 | 9 | 9.5 | **8.5** | 7 |
| `gemini-rail-riced` Caelestia Spine | Rail | Riced | 9.5 | 9 | 9.5 | 9.5 | 9 | 9.5 | **9** | 7 |
| Page | | | 9 | 9 | 9.5 | 9.5 | 9 | 9 | 9 | 8 |

## Did the round 1 fixes land?

Almost all of them. Checked in the render and in the source:

| Round 1 point | Status |
| --- | --- |
| One shared panel for all twelve | **Fixed.** Each theme has its own panel: flush square ink-only for Carbon Hairline and Margin, tray panels with ring headlines for Noctalia Tape and Caelestia Spine, pill-width drawers for both Pills, chip-tinted glass for Aurora. |
| Panel opens at `right: 8px` whatever was tapped | **Fixed.** Panels centre under their trigger (0 to 0.5 px off) and clamp 8 px inside the frame; rail panels align to the trigger's centre. |
| Default range slider, no closing animation, focus lost on open | **Fixed.** Styled slider, 150 ms close, no re-render; focus stays on the trigger and Escape returns it. |
| Workspace hover missing in nine designs | **Fixed** in all twelve. |
| Sub-pixel values and unloaded weights | **Fixed in the CSS** (no fractional px, weights 400 to 700 only). Layout still puts 13 px icons on half pixels in seven designs and Margin's slots at x = 3.5. |
| Windows swap with no motion | **Fixed.** Directional slide and crossfade per design, off under `prefers-reduced-motion`. |
| Nimble sleeve hides Workspaces behind the camera | **Fixed.** Notch spans x 668 to 844; the gap is 664 to 848; buttons end at 664 and start at 848. Sleeve and notch are both 36 px; the camera draws above the bar. |
| Nimble Side mode marker stuck on 1; static, dark-only, incomplete variants | **Fixed.** Marker moves in every mode; variants are live on both wallpapers with Battery, Volume and the clock; non-notch scenes are 1440 × 900. |
| Periwinkle Horizon: wrapped name pill, stale app chip, sliding name capsule | **Fixed.** |
| Noctalia Tape and Caelestia Spine: unlabelled rings, tiny values | **Fixed.** Icons label every ring; Spine's values sit under the rings at 10 px; rings animate and follow the volume slider. |
| Aperture: occupied and empty differ only in opacity; AI ring unlabelled | **Fixed.** 3 px dots, a Claude spark in the ring, a hover preview bar. |
| Aurora and Dynamic Capsule: colliding clock glyphs, 1 px numeral hop | **Fixed.** |
| Rail panels clipped at 390 px | **Fixed.** Panels are fully visible (x 73 to 333 and 85 to 345) and aligned to their trigger. |
| Margin: bare app icon | **Fixed, with a new flaw:** the added label clips "Obsidian" to "Obsidi…". |
| Monolith: balance the two halves of the sleeve | **Partly.** The gap is centred, but the 3/2 split leaves 38 px of empty sleeve after Workspace 5. |
| Noctalia Tape: 24 px targets | **Partly.** Workspace slots are 24 × 24 px; readings are 22 px high. |
| Phone: re-flowed Strip and Card fragments, ragged hero, tag in the pill glow, rounded frames cutting edge-to-edge bars | **Fixed.** |

## What still holds designs back

1. **Notch sleeve balance (both Nimble designs).** Three Workspaces left of the camera and two right, in equal halves, leaves a dead slot after 5.
2. **Hover shape differs from the marker** in Monolith, Periwinkle Horizon and Noctalia Tape: hover fills the whole slot; the marker is a smaller pill.
3. **Occupied dots crowd the numeral** in Vellum and Pebbles, and the press state drops the numeral onto the dot.
4. **Half-pixel icons.** A 13 px icon centred in an even-height row sits at y = .5 in seven designs.
5. **Loose Geist Mono dates** ("Mon  14  Dec") in Carbon Hairline and Keycap Deck.

## Fixes by design

### `gemini-nimble-minimal` Monolith (min 8.5)

The sleeve now clears the camera housing and every variant works. What remains is balance and finish.

- **Polish:** the sleeve is lopsided. `.nm-ws-half-left` has 8 px before "1"; `.nm-ws-half-right` uses `justify-content: flex-start`, so Workspace 5 ends at x 906 and the sleeve at x 944. Those 38 px of empty black read as a missing sixth Workspace. Centre 4 and 5 in their half (`justify-content: center; gap: 10px`) or size both halves to their content (`grid-template-columns: auto 184px auto`) so each end keeps 8 px.
- **Polish:** hover fills the whole 28 × 36 px slot from the screen edge to the sleeve's bottom, while the marker is 26 × 24 px at `top: 6px`. Draw hover in the marker's shape: `::before { inset: 6px 1px; border-radius: 6px }`.
- **Polish:** in the 1148 px close-up the right wing starts at x 761.7, touching the sleeve's flare, while the left wing has 200 px of slack. Give the Nimble `.closeup-stage` `min-width: 1512px` so it scrolls inside itself and matches the scene.
- **Polish:** 13 px icons in 30 px capsules sit at y = 12.5. Use a 14 px icon box.
- **Polish:** the outer 2 px focus ring is cut off by the screen edge on the sleeve buttons. Use `box-shadow: inset 0 0 0 2px #8297ff` there.
- **Visual appeal:** the sleeve is a flat #040507 slab with no edge. Add `box-shadow: inset 0 -1px 0 rgba(255,255,255,0.07)` so it reads as machined, and fix the split above.

### `gemini-nimble-riced` Periwinkle Horizon (min 8.5)

All round 1 bugs are gone and the glow is handsome.

- **Polish:** `.nm-sleeve` is 36 px, the same as the notch, so the camera housing covers 176 px of the periwinkle rim and the signature line stops dead at both sides. Make the sleeve 38 px so the rim runs unbroken 2 px below the housing, and reserve 38 px.
- **Polish:** same lopsided sleeve as Monolith (8 px before "1", 38 px after "5"). Same fix.
- **Polish:** on Workspace 5 the 204 px front-app capsule shows "Desktop Empty workspa…". Use "No windows" or hide `.nbar-front-win` on an empty Workspace.
- **Polish:** hover fills the 28 × 36 px slot; the marker is 26 × 24 px. Use `::before { inset: 6px 1px; border-radius: 7px }`. Icons sit at y = 13.5; use 14 px boxes. Widen the close-up stage to 1512 px.
- **Cohesiveness:** the sleeve speaks periwinkle only, but the wings add cyan, green and amber icons, and the name capsule is Geist Mono 11 px caps with 0.33 px tracking beside Geist 13 px capsules. Tint all reading icons periwinkle at 80%, keep green for the charging bolt, and set `letter-spacing: 0` on `.nm-ws-name-cap`.
- **Cleanliness:** six accent-coloured marks sit in the wings at rest. After the icon change, set `.nm-app-chip { background: none }` so only the name capsule and the marker carry colour.
- **Visual appeal:** an unbroken rim and a balanced sleeve are what separate this from a front-page SketchyBar post.

### `gemini-strip-minimal` Carbon Hairline (min 9)

Disciplined, legible, and in one voice with its flush panel.

- **Polish:** "Mon 14 Dec" in Geist Mono has 7 px word gaps beside the tight "09:41". Set `word-spacing: -3px` on the date, or use Geist 12 px with `tabular-nums`.
- **Polish:** the spec says "2 px inset hover backing", but hover paints the whole 28 × 27 px cell with square corners. Use `::before { inset: 3px 2px; border-radius: 2px }`.
- **Polish:** the focus ring's top side is cut off by the screen edge. Use `box-shadow: inset 0 0 0 2px #8297ff`.
- **Visual appeal:** still close to a stock i3bar. Let the 12 × 2 px underbar slide between cells (120 ms linear, as Aperture's `x-bar` indicator does) instead of cutting.

### `gemini-strip-riced` Noctalia Tape (min 9)

Convincing trays and fillets, and a ring panel that matches.

- **Cleanliness:** each reading is icon + 14 px ring + value: three marks for one number. Reuse Caelestia Spine's icon-in-ring at strip size (18 px ring, 2 px stroke, 9 px icon) so each reading is ring + value.
- **Usability:** readings are 22 px high in a 24 px tray in a 32 px strip, and nothing reaches the screen edge. Make them 24 px and extend the hit area with `::before { content: ""; position: absolute; inset: -4px 0 }`, for the Workspace slots too.
- **Polish:** hover paints the full 24 × 24 px slot; the pill is 22 × 18 px. Use `::before { inset: 3px 1px; border-radius: 5px }`. The front-app icon sits at y = 9.5; use a 14 px box.
- **Visual appeal:** after the ring change, give the active name (Geist Mono 11 px 600) the same weight as the 700 numerals beside it.

### `gemini-card-minimal` Vellum (min 9)

A calm, well-balanced frosted card.

- **Polish:** the 4 px dot at `bottom: 2px` sits about 1.5 px under a 13 px numeral in a 26 px slot, so "2" reads as "2.". Add `padding-bottom: 5px` to the buttons (current one too, for zero hop), or use 28 px slots with the dot at `bottom: 3px`.
- **Polish:** `:active { transform: scale(0.96) }` moves the whole button, so the numeral drops onto its dot and the tile slides into the neighbouring ring. Scale a `::before` backing only.
- **Polish:** the 26 px ring and 26 px hover tile touch. Draw both at 24 px (`inset: 1px`). Icons sit at y = 19.5; use 14 px boxes.
- **Visual appeal:** give the ring one quiet highlight (`inset 0 1px 0 rgba(255,255,255,0.18)` on dark, `0.9` on light) so it feels like glass on glass.

### `gemini-card-riced` Keycap Deck (min 8.5)

The keycaps, LED hover and 2 px key sink are a real Nimble idea.

- **Cleanliness:** chassis, then three bordered wells, then keys, readings and five dividers. Merge the clock into the readings well (drop `.ck-clock-well`'s border and background, keep one divider before it) and replace the three `.ck-well-div` rules with 10 px gaps.
- **Usability:** the current legend is #8297ff on a lightly lit cap while occupied legends are full white, so the brightest numerals are the wrong ones. Set the current legend to #ffffff (dark) and #1c2a8a (light) and carry the state with the cap fill (`--t-key-cur-bg` near `rgba(130,151,255,0.42)`) and the LED.
- **Usability:** readings are 22 px high in a 26 px well; make them 26 px.
- **Cohesiveness:** the bar keeps amber for the time and periwinkle for the active key, but every panel uses amber for its badge, sparkline and slider. Use periwinkle in panels and keep amber for the calendar's "today".
- **Polish:** the Geist Mono date has 7 px word gaps; set `word-spacing: -3px`. The front-app icon sits at y = 20.5.
- **Visual appeal:** once the right side is one well, the keycaps are the only raised objects, and that contrast is the design.

### `gemini-islands-minimal` Pebbles (min 9)

Clean pills with an unmistakable inverted disc.

- **Polish:** the dot at `bottom: 1px` of a 24 px round slot straddles the hover disc's edge, and the focus ring runs through it. Use 28 px slots in the 34 px island (3 px padding) with the dot at `bottom: 4px`.
- **Polish:** scale a `::before` backing on press, not the numeral. Icons sit at y = 19.5; use 14 px boxes.
- **Visual appeal:** side islands are 34 px and the clock 36 px, a 1 px step that reads as a rounding error. Make all three 34 px, or commit to the centrepiece (38 px island, 14 px 700 time).

### `gemini-islands-riced` HyprGlass Aurora (min 9.5)

Reaches the target: gradient rims, a recessed Workspace well, chip-tinted anchored panels and a clear three-state marker on both wallpapers.

- **Nit:** the front-app icon sits at y = 19.5; use a 14 px box.
- **Nit:** `.ir-clock-date` has 0.33 px letter-spacing; use 0.

### `gemini-pill-minimal` Aperture (min 9)

A lovely quiet pill with dots, a hover preview bar and a pill-width panel.

- **Usability:** current is weight 700 plus a 10 × 2 px bar, the least obvious current marker of the twelve. Widen the bar to 14 px (`const w = 14` in the `x-bar` branch) and add a 6% ink backing behind the current numeral (24 × 22 px, 6 px radius) that glides with it.
- **Visual appeal:** the Claude ring is the strongest mark in the pill today. Drop its track to 14% ink so the Workspaces lead.
- **Nit:** the pill's width is fractional, so its contents sit at x = .75; round the width up.

### `gemini-pill-riced` Dynamic Capsule (min 9.5)

Reaches the target: recessed track, spring disc, spark-in-ring Claude chip and double-rimmed panels at the capsule's width.

- **Nit:** the capsule's width is fractional, so its contents sit at x = .86; round the width up.

### `gemini-rail-minimal` Margin (min 8.5)

The phone panel, trigger alignment and readable values all landed.

- **Polish:** `.rm-app-name` is Geist Mono 9 px in `max-width: 38px` (seven characters), so Workspace 2 shows "Obsidi…". Use Geist 9 px 500 with `max-width: 40px`; the brief asks for no clipped text.
- **Polish:** the rail is 44 px including `border-right: 1px`, so the 36 px slots land at x = 3.5 and the 38 px readings at x = 2.5. Draw the edge with `box-shadow: inset -1px 0 0 var(--t-edge)` instead (slots at 4, readings at 3).
- **Cleanliness:** "Ghostty" and "MON 14" each span 38 of the 43 px, 2.5 px from both edges. With the Geist label and "MON 14" at Geist Mono 9 px, both keep at least 5 px.
- **Usability:** after the font change, raise `.rm-app-name` to `var(--t-ink)` at 80% so the front app reads at a glance.
- **Visual appeal:** tidy but anonymous. Make the clock the anchor (16 px 700 hours, minutes at 62% ink) and give the cursor a 1 px inner highlight (`inset 0 1px 0 rgba(255,255,255,0.08)`).

### `gemini-rail-riced` Caelestia Spine (min 9)

The most striking design in the set.

- **Usability:** the front app is a drawn glyph with its name only in a tooltip and the panel. Add a 9 px Geist name under the icon (tile 36 × 44 px), or a tray-styled name chip beside the tile on hover and focus.
- **Polish:** the app tile and gauges land on fractional y (178.81, 238.63, 284.63 in the close-up) because flex distributes the trays. Use fixed integer gaps so the 2 px ring strokes are crisp at 1×.
- **Polish:** "MON 14" at Geist Mono 9 px has 3 px side margins in the 36 px tray; use Geist 9 px 600.

## Page

- Coverage is complete: 6 layouts × Minimal and Riced.
- No horizontal page scroll at a true 390 px; the sticky nav, both wallpaper toggles and the Nimble mode switch work.
- **Keyboard:** the panel is appended after the bar, so Tab from an open trigger goes to the next bar button, not into the panel. Insert the panel after its trigger in DOM order, or move focus into it when opened from the keyboard, and add `aria-controls`.
- **Nimble close-ups** are 1148 px wide for a 1512 px bar. Give the stage `min-width: 1512px`.
- The ResizeObserver re-centres both Nimble close-ups on any document resize, and each wallpaper toggle re-renders the card and resets the inner scroll. Keep the reader's scroll position.
- 13 px icons sit on half pixels in seven designs; a 14 px icon box fixes all of them.
- Outer focus rings are clipped by the screen edge on the Nimble sleeve buttons and Carbon Hairline's cells; use inset rings there.

## Summary

A strong revision: every round 1 break is fixed and the minimum score rose in all twelve designs. HyprGlass Aurora and Dynamic Capsule reach 9.5 in every category. Six more sit at 9 with one or two visible flaws each. Monolith, Periwinkle Horizon, Keycap Deck and Margin are at 8.5, held back by the lopsided notch sleeve, the broken rim, nested boxes and a clipped app label.
