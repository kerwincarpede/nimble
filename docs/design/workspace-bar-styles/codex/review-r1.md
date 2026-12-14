# Codex Workspace bar styles: review, round 1

Rated from headless Chrome captures at 1440 px and 390 px on both wallpapers, close-ups at 2×, the source, and scripted interaction (switching, hover, keyboard, panels, reduced motion). Captures are in `shots/review/`.

**Result: 0 of 12 designs reach 9.5 in every category.** Every layout has one Minimal and one Riced design, nothing is off-brief, and the page itself works well at both widths. Minimum scores run from 7 to 8.5.

## Scores

| Id | Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `codex-nimble-minimal` | Eclipse | Nimble | Minimal | 8.5 | 8.5 | 9 | 9 | 9 | 9 | **8.5** |
| `codex-nimble-riced` | Firefly | Nimble | Riced | 8.5 | 8 | 8.5 | 8.5 | 8.5 | 8.5 | **8** |
| `codex-strip-minimal` | Folio | Strip | Minimal | 8.5 | 8 | 9 | 8.5 | 8.5 | 9 | **8** |
| `codex-strip-riced` | Overdrive | Strip | Riced | 9 | 8 | 8.5 | 8.5 | 9 | 9 | **8** |
| `codex-card-minimal` | Porcelain | Card | Minimal | 8.5 | 8.5 | 9 | 8.5 | 8.5 | 8.5 | **8.5** |
| `codex-card-riced` | Sakura | Card | Riced | 9 | 8 | 9 | 8.5 | 8.5 | 8.5 | **8** |
| `codex-islands-minimal` | Pebble | Islands | Minimal | 8.5 | 8.5 | 9 | 9.5 | 8 | 8.5 | **8** |
| `codex-islands-riced` | Lagoon | Islands | Riced | 9 | 8.5 | 9 | 8.5 | 8.5 | 8.5 | **8.5** |
| `codex-pill-minimal` | Pinpoint | Pill | Minimal | 8.5 | 8 | 9 | 9 | 8.5 | 8.5 | **8** |
| `codex-pill-riced` | Solstice | Pill | Riced | 9 | 7 | 8.5 | 8.5 | 8 | 7.5 | **7** |
| `codex-rail-minimal` | Margin | Rail | Minimal | 8.5 | 8.5 | 9 | 9 | 9 | 8.5 | **8.5** |
| `codex-rail-riced` | Transit | Rail | Riced | 9 | 8 | 9 | 8.5 | 8.5 | 8.5 | **8** |
| Page | | | | 9 | 8.5 | 9 | 9.5 | 9 | 9 | 8.5 |

## Fix these first (shared by many designs)

1. **Marker motion overshoots in 8 of 12 designs.** `moveMarker` in `gallery.js` animates the individual `scale` and `rotate` properties on `.marker`. They compose outside `transform: translate(...)`, so they scale or rotate the travel distance. Split the marker into a positioned wrapper and an inner shape, and animate only the inner shape. Measured on a switch from Workspace 1 to 5:

   | Design | What happens |
   | --- | --- |
   | Solstice | Sun arcs 123 px below its row, 114 px outside the pill, then jumps 227 px in one frame |
   | Pinpoint | Underline overshoots 89 px, under the clock |
   | Pebble | Dash overshoots 45 px, across the divider |
   | Margin | Side rule overshoots 44 px, below the last slot |
   | Firefly | Key overshoots 35 px, 10 px outside the black sleeve |
   | Lagoon | Lozenge overshoots 23 px |
   | Transit | Station marker overshoots 21 px |
   | Sakura | Key rises 18 px above its row, 14 px out of the card |
   | Eclipse, Folio, Overdrive, Porcelain | Clean |

2. **One generic details panel for all designs.** It takes each palette and radius but not each design's language. Give each panel its design's marker, meter style and type.
3. **Empty Workspace.** The front app shows "Music · No windows" with a music icon. Show a real empty state. Workspaces 2 to 4 also use the Workspace name as the app name; use app names.
4. **Whole-pixel alignment.** Readings are sized by their text (66.06, 74.06, 106.06, 107.06 px), so every icon after the first sits on a fractional x. Give readings whole-pixel widths.
5. **Light designs on dark desktops.** Folio, Porcelain, Pinpoint and Margin keep a light surface on the dark wallpaper, where they stop being quiet. Add a second palette and switch it with the wallpaper toggle.

## Fixes by design

### Eclipse (`codex-nimble-minimal`), min 8.5

Calm and correct, with clean motion, but it reads as a tidier version of today's bar and the sleeve is lopsided around the camera.

- **Visual appeal:** add one expensive detail: a 1 px inner top highlight on the capsules (`inset 0 1px 0 #ffffff14`) and a two-layer shadow (`0 1px 2px #0004, 0 8px 24px #0003`) instead of `0 5px 14px #0002`.
- **Polish:** the sleeve's right wing is off the slot grid. `.camera{margin-right:16px}` plus `.sleeve{padding-right:24px}` puts numeral 3 about 90 px from the lens and numeral 4 about 106 px. Make them equidistant (`.camera{margin-right:0}`, `.sleeve{padding-right:40px}`), or centre the pair (20 px each side).
- **Polish:** the focus ring is a rounded square round a 24 px circle. Give the slot's outline the disc's shape.
- **Polish:** redraw the battery glyph (broken outline plus bolt) as a closed body with a smaller bolt; it is busier than the other icons at 16 px.
- **Cohesiveness:** give the panel the sleeve language: `#050508` fill, 15 px bottom radii, the white disc as meter thumb.
- **Cleanliness:** on the light wallpaper, drop the capsule hairline from 19% to about 12% ink.
- **Usability:** empty state for the front app on Workspace 5.
- **Ease of use:** the current Workspace loses its occupied dot; keep it or say that current implies occupied.

### Firefly (`codex-nimble-riced`), min 8

Handsome indigo glass with a glowing key, but the capsules and sleeve do not share a bottom edge and the key shoots out of the sleeve.

- **Visual appeal:** restrained for a Riced design. Add a gradient border on the capsules and a faint periwinkle glow under the sleeve lip.
- **Polish:** capsules are 34 px at a 6 px margin (bottom at y=40); the sleeve ends at y=38. Set `--h:32px`, or make the sleeve `height:calc(var(--m) + var(--h))`.
- **Polish:** fix the 35 px overshoot (shared fix 1).
- **Polish:** 12 px glyphs inside 24 px dials are muddy. Use 14 px at 1.6 px stroke in a 26 px dial, or put the glyph beside the dial.
- **Polish:** same lopsided right wing as Eclipse.
- **Cohesiveness:** mint and periwinkle alternate with no meaning. Pick a rule (periwinkle for Workspaces, mint for live values) and apply it to dials, time and panel.
- **Cleanliness:** each reading is encoded three times (dial, glyph, number). Drop one; the left wing is 357 px wide.
- **Usability:** icons only. Add a 10 px numeral on hover and focus. Empty state for the front app.
- **Ease of use:** after the motion fix the key should land on the tapped slot without leaving the sleeve.

### Folio (`codex-strip-minimal`), min 8

A confident editorial strip with a clean ink tab, let down by dots that collide with the names and by a cream slab that glares over dark desktops.

- **Visual appeal and cleanliness:** ship a dark ink variant (base `#262522`, ink `#f5f3ee`, light tab with ink text) for dark wallpapers. Thin or remove the Clock glyph.
- **Polish:** the occupied dot and empty ring sit at `bottom:3px`, under 13 px text in a 28 px strip. The ring overlaps the "s" of Music and the dot touches the "g" of Writing. Move the marker before the name (`::before`, 4 px dot, 6 px gap, vertically centred).
- **Polish:** at 390 px the left zone is centred, leaving an 11 px cream sliver left of the ink tab. Keep `.Folio .crop .left{justify-content:flex-start}`.
- **Usability:** add a small numeral before each name ("1 Code") at 72% ink. Empty state for the front app.
- **Cohesiveness:** give the panel the paper language: a 2 px ink top rule and an ink meter fill.

### Overdrive (`codex-strip-riced`), min 8

The strongest character in the set, but the front app floats 137 px off centre and the hover, focus and panel ignore the slant.

- **Visual appeal:** carry the slant through one more element, such as a slanted divider before the readings.
- **Polish:** the front app sits at x=491 to 675 on a 1440 px display (centre 583, not 720). Remove Overdrive from the `:is(.Sakura,.Overdrive) .middle` rule so it centres; there is room.
- **Polish:** three angles on one strip: wedge 17deg, meters 14deg, clock clip about 16.7deg. Use 17deg everywhere.
- **Polish:** quantise the meter fill to whole segments; 23% lights 1.84 of 8 bars.
- **Cohesiveness:** skew the hover wash and focus outline to 17deg; they are upright rectangles over a skewed wedge.
- **Cohesiveness:** set the panel in Geist Mono 12 px and reuse the segmented meter for its track.
- **Cleanliness:** dim unlit meter segments and drop the readings' number weight to 500, so the wedge and the clock stay the two accents.
- **Usability:** empty state for the front app.
- **Ease of use:** make the clock block's hover match the readings' wash.

### Porcelain (`codex-card-minimal`), min 8.5

Refined on a light desktop, but the hovered slot looks more selected than the current one and the card is a white slab on a dark desktop.

- **Visual appeal:** add a smoked-glass dark variant (base `#1b2529` at 70%, light ink and ring).
- **Polish:** the ring is 1.5 px, which blurs at 1×. Use 1 px or 2 px.
- **Polish:** occupied dots at `bottom:3px` straddle the key's bottom edge, between icon and number. Move them inside (`bottom:6px`) or after the numeral.
- **Polish:** keyboard focus draws a second ring round the ink ring. Thicken the ring to 2 px instead.
- **Cleanliness:** icon plus number doubles each slot to 64 px. Keep one identifier per slot.
- **Usability and ease of use:** the hover wash (13% fill) is heavier than the current marker (an outline). Lower hover to 6% and give the current slot a 5% fill inside the ring. Empty state for the front app.

### Sakura (`codex-card-riced`), min 8

Charming and the most r/unixporn of the set, but the title group drifts with display width and the key hops out of the card.

- **Visual appeal:** the petal branch is cramped (46 × 28 in a 38 px card). Shrink it to 38 × 22, or overlap the card's top edge on purpose.
- **Polish:** the petals-and-title group sits at x=460 to 684 on a 1440 px display (centre 572) and elsewhere at other widths. Anchor it: true centre, or directly after the Workspaces with a 12 px gap.
- **Polish:** fix the key's 18 px hop and 13 px overshoot (shared fix 1).
- **Polish:** Workspace icons are 17 px and land on half pixels. Use 16 or 18 px.
- **Cleanliness:** keep rose for the key and the time; set all reading glyphs and sparklines to one colour.
- **Usability:** add numerals on hover and focus. Give the four readings one width, or split the pairs with the rule. Empty state for the front app.
- **Ease of use:** after the fix the key should travel in a straight line inside the card.

### Pebble (`codex-islands-minimal`), min 8

The cleanest design here, but five near-identical 6 px marks carry all the Workspace information and the dash flies over its neighbours.

- **Visual appeal:** add one signature detail, such as a shared 1 px top highlight on the islands.
- **Polish:** fix the 45 px overshoot (shared fix 1).
- **Polish:** the front app button is a fixed 100 px, leaving about 14 px more padding after "Ghostty" than before the dash. Size to content.
- **Usability:** occupied (6 px dot) and empty (6 px ring at 72%) differ by a few pixels. Make empty a 4 px dot at 35% ink.
- **Usability:** no numbers or names anywhere. Show the current Workspace's number or name, or reveal numerals on hover and focus.
- **Usability:** widen slots from 28 px to 32 px. Empty state for the front app.
- **Ease of use:** with identical marks, the dash must stop on the tapped slot.

### Lagoon (`codex-islands-riced`), min 8.5

Bold and screenshot-worthy, though the clock outshouts the Workspaces and the small parts are not yet crisp.

- **Visual appeal:** the mint clock island sits on the mint moon and loses its edge; on the light wallpaper it is mint on mint. Add a 1 px `#0b3037` 25% outline and a deeper shadow, or move the moon.
- **Polish:** the marker is 32 × 28, neither circle nor pill. Make it a 28 px circle or a 36 × 28 pill.
- **Polish:** fix the 23 px overshoot. Use 14 px glyphs in 26 px dials.
- **Cleanliness:** the filled mint clock is the loudest element. Tone the island to sea glass and keep only the time pill mint.
- **Usability:** add numerals on hover and focus. Allow the window title up to about 140 px. Empty state for the front app.
- **Ease of use:** after the fix the lozenge should land and stop.

### Pinpoint (`codex-pill-minimal`), min 8

A tidy, quiet pill whose underline flies 89 px past its target and across the clock.

- **Visual appeal:** offer a dark variant (base `#222824` at 90%) for dark wallpapers.
- **Polish:** fix the 89 px overshoot (shared fix 1); stretch an inner element from its trailing edge.
- **Polish:** the 12 px Claude burst inside the 24 px ring is a dark blot. Put a 14 px burst beside the ring, or thin it to 1.4 px.
- **Cleanliness:** align the tops of the two 1 px rules with the numeral cap height.
- **Usability:** current (16 × 2 px underline) and occupied (3 px dot) sit in the same place. Use a 20 × 2 px underline with the numeral at 700, and dots at 55% ink.
- **Usability:** nothing says the 42% is Claude's 5-hour limit until you tap. Add a drawn tooltip or a small "5h" suffix.
- **Ease of use:** the underline should reach the tapped numeral and stop within 175 ms.

### Solstice (`codex-pill-riced`), min 7

A lovely idea with broken motion: the sun swings 123 px out of the pill and then teleports to its slot.

- **Visual appeal:** draw the rays as eight 1.5 px SVG strokes; the conic gradient renders as uneven ticks.
- **Polish:** fix the motion (shared fix 1). Rotate the rays in place, move the sun in a straight line, and end the rotation on a multiple of 45deg.
- **Polish:** the sun is 17 px in a 32 px slot, half a pixel off centre. Make it 18 px.
- **Polish:** the usage control (dashed ring round a 12 px burst) reads as a fuzzy orange ball. Use ticks or the burst, not both.
- **Cohesiveness:** the lilac clock pill is a flat chip in a sky scene. Give it a soft glow (`0 0 10px #dbc4ff55`) and give the panel the night palette.
- **Cleanliness:** keep the sun as the one warm element; draw the usage dial in lilac.
- **Usability:** three identical stars give position only. Show the numeral in place of the star on hover and focus. Make occupied stars 14 px and full lilac.
- **Ease of use:** the sun should reach the tapped slot in 265 ms with at most a 2 px settle.

### Margin (`codex-rail-minimal`), min 8.5

A sober, readable rail; the side rule and its highlight move at different speeds and the rule runs past the last slot.

- **Visual appeal:** offer a dark variant (base `#202127`, ink `#f2f2f2`).
- **Polish:** fix the 44 px overshoot (shared fix 1).
- **Polish:** the grey highlight jumps instantly while the 3 px rule slides for 185 ms. Make them one moving element.
- **Polish:** the spec says 13 px, but readings are 12 px and the clock 19 px.
- **Cohesiveness:** give the panel square corners and a 3 px ink rule down its left edge.
- **Cleanliness:** the divider above the clock is the rail's only rule. Add one under the Workspaces or remove it.
- **Usability:** dimmed empty mark for the front app on Workspace 5.
- **Ease of use:** one shape should move to the tapped slot and stop.

### Transit (`codex-rail-riced`), min 8

A distinctive route-map rail; a CSS specificity slip makes the clock block touch both edges and the station marker is not a true circle.

- **Visual appeal:** continue the route line faintly (25%) to the front app so the rail reads as one line.
- **Polish:** the clock block is 48 px wide. `.Transit [data-panel=Clock]{width:36px}` loses to `.Rail button[data-panel]{width:100%}`. Use `.Transit .bar button[data-panel=Clock]{width:36px;align-self:center}`.
- **Polish:** the station marker is 34 × 36. Set it to 36 × 36.
- **Polish:** occupied dots at `bottom:6px;right:4px` float like stray pixels. Put them on the route as 4 px nodes: filled for occupied, hollow for empty.
- **Polish:** fix the 21 px overshoot (shared fix 1).
- **Cleanliness:** four lime elements down a 48 px column. Keep lime for the marker and the clock.
- **Usability:** add numerals on hover and focus, or stop numbers on the route. Dimmed empty mark for the front app.
- **Ease of use:** the marker should stop on the tapped stop.

## Page

- Works: sticky nav with current-layout highlight, wallpaper toggle (also `?light`), no horizontal page scroll at 390 px, stacked close-ups on a phone, arrow keys between Workspaces, panels that close on Escape, outside tap, Tab and scroll and return focus, reduced motion, the enlarged desktop view.
- Spec tables are thin for a preset. Add marker size, hover and press values, icon size and stroke, hairline and shadow values, and supported positions; only Top and Left are shown. "New fields" lists names without types or values.
- The current Workspace never shows whether it is occupied. Say so in each Markers row or keep the dot.
- Coverage is the minimum: one Minimal and one Riced per layout, no third option.
