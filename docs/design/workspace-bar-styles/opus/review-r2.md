# Opus Workspace bar styles: review, round 2

Round 2 fixed almost everything round 1 raised: 59 of the 61 fixes for the eleven designs that were under target landed, and every design is now at 9 or better in every category. Six of the twelve reach 9.5 everywhere (Porcelain, Pebbles, Orchid, Bead, Halo and Spine); the other six are held at 9 by Polish alone, plus Usability for Ember. What remains is small and exact: Graphite's dividers are behind a selector that never matches, Verdant's date still crowds the rail's foot, Ledger's focus ring is cut on readings, Tide reserves too much room for its Workspace label, Ember has loose ends in the light theme and under the keyboard, and the phone view draws the Nimble sleeve with square ends.

Designs at 9.5 or more in every category: **6 of 12** (Porcelain, Pebbles, Orchid, Bead, Halo, Spine).

## Scores

Every design is scored as it is now, not against round 1.

| Design | Layout | Style | Visual | Polish | Cohesive | Clean | Usable | Ease | Min |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Graphite (`opus-nimble-minimal`) | Nimble | Minimal | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Aurora (`opus-nimble-riced`) | Nimble | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Ledger (`opus-strip-minimal`) | Strip | Minimal | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Ember (`opus-strip-riced`) | Strip | Riced | 9.5 | 9 | 9.5 | 9.5 | 9 | 9.5 | **9** |
| Porcelain (`opus-card-minimal`) | Card | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Tide (`opus-card-riced`) | Card | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Pebbles (`opus-islands-minimal`) | Islands | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Orchid (`opus-islands-riced`) | Islands | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Bead (`opus-pill-minimal`) | Pill | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Halo (`opus-pill-riced`) | Pill | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Spine (`opus-rail-minimal`) | Rail | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Verdant (`opus-rail-riced`) | Rail | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Page | | | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |

No designs are missing: every layout has one Minimal and one Riced design.

## How it was reviewed

- Headless Chrome, driven over the DevTools protocol by `shots/review/cdp-r2.mjs`: 1440 px wide, and a true 390 px viewport (device metrics, not a 500 px window cropped). `shots/review-r2-desktop.png` and `shots/review-r2-mobile.png` are the whole page.
- Every design in dark and light: each zone of the bar at 3x and at 1x, Workspaces 1 to 5, hover, pressed and keyboard-focus states, every panel, the desktop scene, and the phone view at Workspaces 1, 3, 4 and 5 with a panel open. Contact sheets are in `shots/review/r2/sheets/`.
- Measured from the page (`shots/review/r2/*.json`): overflow, drawn size and real hit area of every target, layout shift on switching, a second switch mid-flight, where the ink of each figure sits in its surface (from 4x pixels), contrast of the main tokens, running animations under Reduce motion, console errors and network origins.
- Read `app.js`, `data.js` and the four stylesheets, and checked each round-1 fix against the source and the render. The CSS proposed below for Graphite, the phone sleeve, Tide, Verdant, Ember's dots and Halo was tried by injecting it at run time, without touching the page's files (`shots/review/r2/sheets/proposed-fixes-*.png`).

## Round 1 fixes

- **Graphite**: Four of five landed: both ears are 121 px, the tab's name is centred in a 64 px slot, the front-app capsule eases to its new width, and slots, readings and the front app take clicks from y = 0. The dividers did not land.
- **Aurora**: All seven landed: 121 px ears, the pill starts from where it is and takes 300 ms, the focused window no longer animates under Reduce motion, readings are muted ink in one capsule with only the bolt in lime, the stars fade out of the top 48 px, the ear shows the number with the name, and hover or focus previews another Workspace's number and name.
- **Ledger**: All five landed: 1 x 12 px rules between readings and an 18 x 2 px accent underline, figures dropped 1 px (ink now 10 to 19 px in the 28 px strip), the slot's focus ring is drawn on its tile inside the strip, the whole clock is Geist Mono 12 px, and light labels are #6A6F78 (4.6:1) with empty #9A9EA6.
- **Ember**: All five landed: segments are #34271F with 2 px base lines and a wider amber glow, text dropped 1 px, the split left piece ends in an ellipsis instead of running off the phone, the front app and clock sit on slanted segments, and slots, readings and the front app are 28 px targets.
- **Porcelain**: All three landed: the card has a 14% top-lit edge and the tile is glazed (16% white, lit edge, 3 px drop), the clock's digits now span 13.25 to 23 px like the readings, and the phone piece ends long titles in an ellipsis.
- **Tide**: All seven landed: 12 px micro glyphs drawn for the rings, figures dropped 1 px, the phone piece no longer overflows, the battery ring is indigo with lime gone, rings are 1.75 px on a 7% track, the front-app chip leads with '3 Web', and hover or focus previews another Workspace there.
- **Pebbles**: All five landed: figures dropped 1 px, the left island eases to its new width, slots are 22 x 30 px, occupied is an 80% dot against a 7 px ring at 45%, and hover or focus on the island swaps every dot for its number (`wsReveal: "hover"`).
- **Orchid**: All seven landed: the mark chip is a 22 px neutral disc, app name and title share a baseline, the phone island ends long titles in an ellipsis, the pill takes 300 ms from where it is, every figure is Space Grotesk, the app icon is muted ink, and the rose dots are 4 px.
- **Bead**: All five landed: figures dropped 1 px, both ends keep 11 px, slots are 18 x 28 px, the empty ring is 6 px at 1.5 px, and the 8 px spark sits inside a 16 px ring.
- **Halo**: All six landed: the AI capsule is an 18 px gradient ring with the spark, the rim jumps under Reduce motion, the lozenge takes 320 ms and the turn 450 ms from wherever it is, figures dropped 1 px, and the panel's bar wears the ring's gradient.
- **Spine**: Round 1 raised only two nitpicks; neither was taken up and neither costs a point.
- **Verdant**: Five of six landed: each ring holds its glyph with the figure under it, tiles carry their number, rings have titles, the tile takes 300 ms from where it is, and everything is Space Grotesk. The date did not: it was 35 px wide and is now 36.4 px.

## Fixes

### Graphite · Nimble · Minimal · min 9

The sleeve is now centred on the camera and every target runs to the screen edge, but the reading dividers the spec promises are still not drawn and the phone close-up cuts the sleeve's ends off square.

- [polish] The reading dividers still do not exist. The rule is `.d-graphite .L-nimble .z-right .grp:first-child .rd + .rd::before`, but the zone's first child is the `.piece-label` span, so `.grp:first-child` never matches (computed `content` of `.rd-mem::before` is `none`). Change it to `.d-graphite .L-nimble .z-right .grp:first-of-type .rd + .rd::before` and the 1 x 10 px rules at 22% appear as the spec row 'Readings' says.
- [polish] At 390 px the 'Round the notch' piece is a black strip with square ends, 8 px short of the frame on each side: in split mode `.sleeve` becomes a flex box with its own #000 background, which covers the ears' rounded corners and drops the flares, and `.split .zone { max-width: 100% }` squeezes the notch from 180 to 132 px. In bars.css add `.split .L-nimble .sleeve { background: none; gap: 0; padding: 0 var(--flare, 6px) } .split .L-nimble .cam { background: var(--sleeve, #000); flex: 0 1 var(--notch-w); min-width: 96px }` so the ears keep their 10 px bottom corners and 6 px flares on the phone, as the tab variant already does (tried by injecting the rule: `shots/review/r2/sheets/proposed-fixes-p2.png`).
- Nitpick: the right ear holds a 30 px word in a 121 px ear, so about 80 px of the sleeve is empty black beside 'Code'. Centring the name in the ear (`.d-graphite .ear-r .ws-name { width: 100%; justify-content: center }`) would balance it against the five figures on the left.

### Aurora · Nimble · Riced · min 9

Colour now means Workspace and nothing else, the ear reads '3 Web' and previews the glyph you point at; what is left is the phone close-up's square-ended sleeve and a 2 px mismatch between the capsules and the windows.

- [polish] Same phone flaw as Graphite: at 390 px the sleeve is a black strip with square ends and a 132 px notch. Use the `.split .L-nimble .sleeve` / `.cam` rule given for Graphite; the 12 px corners and 8 px flares then show on the phone.
- [polish] On the phone the capsules stack below the 48 px the stars fade out of, so two stars sit beside capsules (one about 20 px right of the front-app capsule, one right of the clock). In scene.css make the fade follow the close-up: `.closeup.split.w-aurora::before { -webkit-mask: linear-gradient(180deg, transparent 0 200px, #000 260px); mask: linear-gradient(180deg, transparent 0 200px, #000 260px) }`.
- [polish] The capsules sit 10 px from the screen's sides (`--edge: 10px`) but the windows 12 px (`tile.outer: 12`), and the windows start 16 px under the capsules against 12 px between each other. In data.js set `tile: { gap: 12, outer: 10 }` and `reserve: { t: 32 }` so the capsule edges and window edges share one line and the gap under the bar is 12 px.
- Nitpick: the spec says the capsule 'lifts 1 px' on hover, but `.d-aurora .L-nimble .grp:hover` uses `translateY(1px)`, which moves it down. Use `translateY(-1px)` or say 'settles 1 px'.

### Ledger · Strip · Minimal · min 9

Now a properly ruled, well-set strip with one periwinkle underline and figures that sit on centre; the keyboard ring on readings, the clock and the front app is still cut by the top of the screen.

- [polish] The focus-ring fix reached the Workspace slots only. Readings, the clock and the front app are 22 px tall at y = 3 and still use the shared `outline: 2px; outline-offset: 2px`, so their ring runs from y = -1 to 29: its top edge is cut by the screen edge and its bottom edge sits on the hairline. Add `.d-ledger .rd:focus-visible, .d-ledger .app:focus-visible { outline-offset: -1px }` (ring from y = 2 to 26, clear of the 1 px rule beside it).
- Nitpick: the hover backing of a reading ends 2 px from the rule to its right (`left: -3px` on the next reading), so the two nearly touch. Give the readings `--ggap: 9px` and the rule `left: -5px`.

### Ember · Strip · Riced · min 9

The slant now carries the bar: lit segments, base lines in rust, amber and sage, and the front app on a segment of its own. It reads as a rice at last, with a few loose ends in the light theme, on the phone and under the keyboard.

- [polish] At 390 px the left piece is 4 px too wide in its resting state, so the sample title already reads 'nimble — z…' on Workspace 1 (the title gets 82 of the 86 px it needs). In designs.css add `.d-ember .split .L-strip { --pad: 6px }` (8 px more room) so the default content fits and only long titles are cut.
- [polish, usability] Keyboard focus on the current Workspace cannot be seen: the ring is 2 px of #F4A259 round a #F4A259 block. Add `.d-ember .slot[data-s="cur"]:focus-visible::before { box-shadow: 0 0 0 2px var(--surface), 0 0 0 4px var(--focus) }` so a 2 px gap separates the ring from the block.
- [usability] Light theme: the empty figure `--ws-emp: #b09a85` on the #E3CFB5 segment is 1.8:1 and the memory icon `--amber: #e48f3a` is 1.7:1, so Workspace 5 and one reading fade into the strip. Use `--ws-emp: #957c66` (2.6:1) and colour the light memory icon and its base line with `--amber-ink: #a8590f` (3.4:1).
- [polish] The occupied dot is 2.5 px wide, 4.5 px from the bottom (`--od: 2.5px; --od-b: 4.5px`), so on a 1x display it is drawn across half pixels and reads as a smudge under the figure. Use `--od: 3px; --od-b: 4px`.

### Porcelain · Card · Minimal · min 9.5

Ship it: the lit top edge and the glazed tile give the glass a material, the clock shares its row's baseline, and nothing competes with the windows.

No fixes.

### Tide · Card · Riced · min 9

The rings finally read at 1x and the chip names the Workspace, but the 74 px slot reserved for that name leaves a hole after the glyphs, a lopsided hover and focus shape, and almost no room for the title on a phone.

- [polish] `.d-tide .ws-lead { width: 74px; justify-content: flex-end }` reserves 18 px more than the widest label needs ('2 Writing' measures 56 px). With '1 Code' that leaves 47 px of empty card between the music glyph and the label, and the front app's hover and focus shape has 39 px of dead space on its left against 7 px on its right. Use `.d-tide .ws-lead { width: 57px; justify-content: flex-start }`: the label then sits 17 px after the glyphs it names, the hover shape is even at both ends, and the slack (1 to 17 px) falls before the 1 px divider.
- [polish] At 390 px the left piece needs 414 px, so the sample title is cut to 20 px and reads 'ni…' on Workspace 1 ('W…' on 3). The 57 px slot gives it 17 px back, which is still a stub; a two-letter title is worse than none, so drop it in the split piece: `.d-tide .split .app-title { display: none }`. The piece then reads '1 Code | Ghostty' whole.
- [polish] The card is 8 px from the screen's sides but the windows are 12 px (`tile.outer: 12`), so the card overhangs the windows by 4 px on each side. Set `tile: { gap: 12, outer: 8 }` in data.js so card and windows share their left and right edges.
- Nitpick: every panel uses teal (`--panel-accent: #2dd4bf`) although the rings are teal, blue, indigo and violet. Give the panel its reading's colour: set `--panel-accent` from the opening button's `--ring-c` in `openPanel()`.

### Pebbles · Islands · Minimal · min 9.5

Ship it: three calm stones, a liquid marker, and dots that turn into numbers the moment you point at the island, with full-height targets.

- Nitpick: while the numbers are revealed, occupied and empty differ only in brightness (80% against 45%). Keeping the 3 px dot under occupied figures (`--od-o: 1` while `.z-left:is(:hover, :focus-within)`) would carry the state through the reveal.

### Orchid · Islands · Riced · min 9.5

Ship it: with the mark chip neutral the mauve pill is the one selected shape, the figures share a face, and the pastel set holds together on both wallpapers.

- Nitpick: the islands are 10 px from the screen's sides and the windows 12 px. `tile: { gap: 12, outer: 10 }` lines them up.
- Nitpick: the spec says 'Geist 12.5 px for words', but 'Mon' and 'Dec' are set in Space Grotesk with the date. Either say the date is Space Grotesk or set only its digits in it.
- Nitpick: in the close-up the wallpaper's moon (`circle at 82% 30%`) lands half under the right island, and under the left one on the phone. Drawing it lower in close-ups keeps it clear of the bar.

### Bead · Pill · Minimal · min 9.5

Ship it: the least bar on the page, now with full-height targets, even ends and a spark that says the ring is Claude.

- Nitpick: Pebbles turns its dots into numbers on hover or focus; Bead's 18 px slots have room for the same (`reveal: true`, Geist 10.5 px / 600), which would give keyboard users the number without growing the pill.
- Nitpick: hovering a dot only brightens it. A 9% backing on the 18 x 18 px tile (remove `.d-bead .slot:not([data-s="cur"]):hover::before { background: none }`) would show the target.

### Halo · Pill · Riced · min 9.5

Ship it: the statement piece now matches its spec, with a gradient ring, an amber spark and a rim that turns and then rests.

- Nitpick: the white figure on the lozenge (#8297FF to #C084FC) is about 2.7:1. A deeper lozenge, `--mark: linear-gradient(135deg, #6f84f5, #a868f0)`, lifts it to about 3.5:1 without changing the look.

### Spine · Rail · Minimal · min 9.5

Still the benchmark: clear tiles, a real edge marker, readings that scan top to bottom and a stacked clock.

- Nitpick (open since round 1): 'Mon 14' at 10 px spans 35.2 of the rail's 44 px (4.4 px each side). `letter-spacing: -.01em` or stacking 'Mon' over '14' gives it room.
- Nitpick (open since round 1): in light mode the empty figure `--ws-emp: #b1b5bb` on #F3F3F1 is 1.9:1. `#9fa3aa` (2.3:1) is still quiet and easier to find.

### Verdant · Rail · Riced · min 9

Glyphs in the rings, figures under them and numbers on the tiles: nothing has to be learned now. The date still crowds the rail's rounded foot and the rail sits 2 px off the windows beside it.

- [polish] 'MON 14' (Space Grotesk 9.5 px / 600, .02em) is 36.4 px wide in the 44 px rail: 3.8 px from each side, 13.5 px above a 16 px corner. Stack it with CSS alone: `.d-verdant .L-rail .ck-d { width: min-content; white-space: normal; text-align: center; line-height: 1.15; letter-spacing: 0 }` breaks it into 'MON' over '14', 21 px wide with 11 px each side; the clock grows from 70 to 82 px, which the rail has room for.
- [polish] The floating rail is 8 px from the top and bottom of the screen (`--m: 8px`) and the windows 10 px (`tile.outer: 10`), so the rail's ends sit 2 px outside the window edges next to them. Set `tile: { gap: 10, outer: 8 }` in data.js (windows then start at x = 60, 8 px from the rail, level with its top and bottom).
- [polish] On an empty Workspace the label 'No windows' is mint: `.d-verdant .L-rail .app-name { color: var(--mint) }` outranks `.app-name.is-empty`. Add `.d-verdant .L-rail .app-name.is-empty { color: var(--ink3) }`.
- Nitpick: light theme, the empty glyph at 30% of #16301F is 1.8:1 on the rail. `--ws-emp: rgb(22 48 31 / .4)` (2.3:1) is easier to find.
- Nitpick: every panel is lime although the rings are lime, mint and amber. Take `--panel-accent` from the opening reading's `--ring-c`.

### Page

- All four round-1 page fixes landed: long titles end in an ellipsis on the phone, nothing is still running under Reduce motion after a switch and a panel (0 animations in all twelve designs), a second switch mid-flight carries on from where the marker is (no jump, no stacked animations), and the phone keeps the hint 'Tap anything'.
- [polish] Phone, Nimble layout: the 'Round the notch' piece is drawn with square ends and a 132 px notch (see Graphite). It is the layout's defining shape and the owner reviews on a phone, so fix it in bars.css with the `.split .L-nimble .sleeve` / `.cam` rule.
- [polish] Phone: two designs truncate their sample title in the resting state, Tide to 'ni…' and Ember to 'nimble — z…' (see their fixes). After the fix only switched Workspaces with long titles should end in an ellipsis.
- [polish] Spec tables at 390 px: a swatch is `white-space: nowrap` but the comma after it is not, so lines start with a comma (', empty #4D6276' in Tide, ', empty #625877' in Orchid). In `swatch()` in app.js take the punctuation into the chip: replace `/\{(#[0-9A-Fa-f]{6})\}/g` with `/\{(#[0-9A-Fa-f]{6})\}([,;.)]?)/g` and append `$2` inside `.sw`.
- Nitpick: right-aligned and centred zones start on fractional pixels (Graphite's readings at x = 848.7, Tide's at 963.25, the pills at 509.08), so 1.5 px icon strokes soften on a 1x display. In `fit()` nudge each `.z-right` and `.z-centre` by `Math.round(left) - left` with `style.translate`.
- Nitpick: on the phone the nav links are 28 to 52 px wide and 31 px tall ('Pill' is 28 x 31), and the six of them fill the row exactly. `padding: 9px 5px` on `.nav-links a` makes them 37 px tall without widening the row.
- In order: no horizontal page scroll at 390 px (scrollWidth 390 in every state measured), nothing outside any close-up frame at Workspaces 1, 3, 4 and 5, the sticky nav fits without scrolling, both wallpaper switches work, every capsule opens its panel, panels stay inside the frame on the phone, windows keep clear of every bar's reserved space, no console errors, and the only network requests are the Google Fonts stylesheet and files.
