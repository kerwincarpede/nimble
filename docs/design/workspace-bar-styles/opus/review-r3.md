# Opus Workspace bar styles: review, round 3 (final)

Every fix round 2 asked for landed, and eight of the twelve designs now reach 9.5 in every category (Ledger, Ember, Porcelain, Tide, Pebbles, Orchid, Bead and Halo). Graphite and Aurora drop to 8: the round-2 phone fix for the notch sleeve also stripped the black surface from the no-notch tab at phone width, so on a light wallpaper the tab cannot be read. Spine and Verdant are held at 9 by a front-app tile that moves on every Workspace switch, and Verdant's close-up is also too short for its empty state. All four are fixed by three short rules that were tried by injection without touching the page's files.

Designs at 9.5 or more in every category: **8 of 12** (Ledger, Ember, Porcelain, Tide, Pebbles, Orchid, Bead, Halo).

## Scores

Every design is scored as it is now, not against round 2.

| Design | Layout | Style | Visual | Polish | Cohesive | Clean | Usable | Ease | Min |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Graphite (`opus-nimble-minimal`) | Nimble | Minimal | 9.5 | 8 | 9.5 | 9 | 9 | 9.5 | **8** |
| Aurora (`opus-nimble-riced`) | Nimble | Riced | 9.5 | 8 | 9.5 | 9 | 9 | 9.5 | **8** |
| Ledger (`opus-strip-minimal`) | Strip | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Ember (`opus-strip-riced`) | Strip | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Porcelain (`opus-card-minimal`) | Card | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Tide (`opus-card-riced`) | Card | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Pebbles (`opus-islands-minimal`) | Islands | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Orchid (`opus-islands-riced`) | Islands | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Bead (`opus-pill-minimal`) | Pill | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| Halo (`opus-pill-riced`) | Pill | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Spine (`opus-rail-minimal`) | Rail | Minimal | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Verdant (`opus-rail-riced`) | Rail | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Page | | | 9.5 | 8.5 | 9.5 | 9.5 | 9.5 | 9.5 | **8.5** |

No designs are missing: every layout has one Minimal and one Riced design.

## How it was reviewed

- Headless Chrome driven over the DevTools protocol by `shots/review/cdp-r3.mjs`: 1440 px wide, and a true 390 px viewport set with device metrics (not a 500 px window cropped, and not the page's own `as-phone` fallback).
- Every design in dark and light: the whole close-up, each zone at 3x, Workspaces 3, 4 and 5, hover on an occupied and the empty Workspace, on a reading, the clock and the front app, keyboard focus on the current and another Workspace, a reading, the clock and the front app, every panel, the desktop scene on Workspaces 1, 4 and 5, and the phone view with Workspaces 3 to 5 and three panels. Contact sheets are in `shots/review/r3/sheets/`; the raw captures were deleted.
- Measured from the page (`shots/review/r3/measure.json`): page and frame overflow, what moves when the Workspace changes, truncated titles, hit areas, the marker mid-flight, panels inside their frames, running animations under Reduce motion, scene geometry, console errors and network origins. Contrast was computed from the tokens.
- Read `app.js`, `data.js` and the four stylesheets, and checked each round-2 fix against the source and the render. The three rules proposed below were tried by injecting them at run time, without touching the page's files (`shots/review/r3/tryfixes.json` and the `proposed-fix-*` sheets).

## Round 2 fixes

- **Graphite**: Both fixes and the nitpick landed: the dividers are drawn (`.grp:first-of-type`; the computed `::before` is 1 × 10 px at 22%), the notch sleeve keeps its rounded ears, flares and a 143 px notch on the phone, and 'Code' is centred in its ear (44.6 and 45.6 px either side). The sleeve rule is also what broke the tab on the phone.
- **Aurora**: All three fixes and the nitpick landed: the phone sleeve, the stars fading out of the top 200 px of the split close-up, capsules and windows sharing the 10 px edge with 12 px under the bar, and a hover that lifts the capsule 1 px up.
- **Ledger**: The fix and the nitpick landed: readings, the clock and the front app draw their ring inside the strip (`outline-offset: -1px`), and a reading's hover backing now clears the rule beside it.
- **Ember**: All four landed: the phone piece shows 'nimble — zsh' whole, the amber block has a 2 px gap and then its ring, light empty is #8A7059 (3.05:1) with memory in amber ink (3.4:1), and the occupied dot is 3 px, 4 px from the bottom.
- **Tide**: All three fixes and the nitpick landed: the label slot is 57 px and left-aligned, the phone piece reads '1 Code | Ghostty', card and windows share their 8 px edges, and panels take teal, blue, indigo or violet from their ring.
- **Verdant**: All three fixes and both nitpicks landed: 'MON' over '14' is 21 px wide with 11.4 px either side, the windows start 8 px beside the rail and level with its ends, 'No windows' is muted ink, light empty is 40%, and panels take lime, mint or amber from their ring.
- **Porcelain, Pebbles, Orchid, Bead, Halo, Spine**: No fixes were due. Of their nitpicks only Orchid's type row was taken up (the spec now says the date is Space Grotesk); the rest are listed again below.

## Fixes

### Graphite · Nimble · Minimal · min 8

Finished at 1440 px, with the dividers drawn and the name centred in its ear, but at phone width the no-notch tab has lost its black surface, so on a light wallpaper its numbers and name cannot be read.

- [polish, cleanliness, usability] At 390 px the 'External display · no notch' close-up draws no tab. `.split .L-nimble .sleeve { background: none; … }` (bars.css, added in round 2 for the notch) also matches the tab variant, whose `.cam` is hidden and whose ears have `background: none`, so nothing paints the tab. What is left is the row of figures on bare wallpaper between two stray 6 px black flares. On the light wallpaper Workspaces 2 to 4 (#D4D6DB) and 'Code' (#ECEEF1) sit on near-white at under 1.3:1 and cannot be read; only the white tile and the dim 5 show. It happens whenever the close-up splits (frame under 1160 px), so on every phone and tablet. Add after that rule: `.split .L-nimble[data-variant="tab"] .sleeve { background: var(--sleeve, #000); padding: 0 var(--ear-out, 6px); }`. Tried by injecting the rule: the tab returns, 195 px wide and centred (98 and 97 px either side), and the page stays 390 px wide (`shots/review/r3/sheets/proposed-fix-phone-tab.png`). The round-2 review proposed the rule that caused this and missed the tab; the page still has to be right.
- Nitpick: the spec row 'Palette' says empty {#50545C}, but the sleeve draws `--ws-emp: #5a5e66`; the row 'Panels' says 82% tint and `--panel-bg` is 84%. Make the spec say what is drawn.

### Aurora · Nimble · Riced · min 8

The notch close-up is the best thing on the page at both widths, but its no-notch tab has the same phone-width break as Graphite: no black tab, and on the light wallpaper the empty glyph, the number and half the name disappear.

- [polish, cleanliness, usability] Same cause and same fix as Graphite: at 390 px `.split .L-nimble .sleeve { background: none }` removes the tab's surface. In dark the five glyphs and '1 Code' float on the aurora between two 8 px black flares, and the under-light hangs under nothing. In light the music glyph (30% white) vanishes, the '1' is 1.7:1 and 'Code' is periwinkle on lilac at about 2.1:1. Add `.split .L-nimble[data-variant="tab"] .sleeve { background: var(--sleeve, #000); padding: 0 var(--ear-out, 6px); }` to bars.css. Tried by injection: the tab returns, 215 px wide, centred (88 and 87 px either side), in both themes.
- Nitpick: the readings capsule has no dividers and 16 px between readings, while Graphite rules the same four readings; nothing to change unless the two Nimble designs should scan the same way.

### Ledger · Strip · Minimal · min 9.5

Ship it: a ruled, well-set strip with one periwinkle underline, and every keyboard ring now drawn inside the strip.

- Nitpick: the spec row 'Palette' says 'rules white 7%', but `--rule` is 10% (the hairline under the strip is the 7% one). Say 10%, or use one value for both.
- Nitpick: on the phone the light strip pieces (#F5F5F2) sit on a wallpaper of almost the same colour (#F1F0EC), so the strip's edge is carried by the 9% hairline alone. A wallpaper two steps darker in split close-ups would show the strip as a surface.

### Ember · Strip · Riced · min 9.5

Ship it: the slant carries the whole bar, the light theme now clears 3:1 on every figure and icon, and the amber block shows its keyboard ring.

- Nitpick: light theme panels draw their header icon and the spark line in `--panel-accent: var(--amber)` (#E48F3A) on a #F8F0E4 chip, about 2.2:1. Use `.d-ember[data-mode="light"] { --panel-accent: var(--amber-ink); --panel-on-accent: #fff }` (#A8590F, 4.5:1 on the panel).
- Nitpick: at 390 px the wallpaper's sun (`circle at 68% 64%`) lands behind the Right piece, so the readings sit on a half-covered orange disc. Redeclare that layer lower for `.closeup.split.w-dunes` (for example `circle at 84% 92%`).
- Nitpick: at 390 px Workspace 2 reads 'Obsidian Bar styl…' (the title gets 82 of 94 px). Dropping the app icon in the split piece (`.d-ember .split .app-ic { display: none }`) gives the title its 21 px back.
- Nitpick: the spec says panels have radius 4 and the edge line is 22%; the CSS draws `--panel-r: 6px` and 24%.

### Porcelain · Card · Minimal · min 9.5

Ship it: lit glass, a glazed tile, one baseline across the row, and nothing that competes with the windows at either width.

No fixes.

### Tide · Card · Riced · min 9.5

Ship it: the rings read at 1x, the chip names the Workspace, the card and windows share their edges, and each reading's panel wears its ring's colour.

- Nitpick: the 57 px label slot leaves the 1 px rule off centre for four of the five Workspaces: 21 px after '1 Code', 25.5 px after '3 Web', 24 px after '4 Chat' and 16.7 px after '5 Music', against 8 px between the rule and the app chip (only '2 Writing', at 9 px, is even). Let the label take its own width (`.d-tide .ws-lead { width: auto }`, the chip already eases to a new width in `sizeApps`) and hold the wider slot only while previewing (`.d-tide .ws-lead.is-preview { min-width: 57px }`).
- Nitpick: light theme, the empty glyph `--ws-emp: #9fb2c2` is 2.0:1 on the card. `#8da2b4` (2.5:1) is still quiet.

### Pebbles · Islands · Minimal · min 9.5

Ship it: three calm stones, a liquid marker, and dots that become numbers the moment you point at or tab into the island.

- Nitpick (open since round 2): while the numbers are revealed, occupied and empty differ only in brightness (80% against 45%). Keep the 3 px dot under occupied figures during the reveal (`.d-pebbles .z-left:is(:hover, :focus-within) .slot { --od-o: 1 }`).

### Orchid · Islands · Riced · min 9.5

Ship it: plump pastel islands with one mauve selected shape and one family for every figure; two round-2 nitpicks are still open.

- Nitpick (open since round 2, most visible on the phone): the wallpaper's moon (`circle at 82% 30%`, 34 px radius) sits half under the right island at 1440 px and right behind the end of the left island at 390 px, where '#design' and 'No windows' end on a bright disc. Draw it lower in close-ups (`.closeup.w-orchid`: `circle at 82% 78%`) so no island crosses it.
- Nitpick (open since round 2): the islands are 10 px from the screen's sides and the windows 12 px. `tile: { gap: 12, outer: 10 }` in data.js lines them up, as Aurora, Tide and Verdant now do.
- Nitpick: every panel is mauve although the readings are mauve, rose and peach. Tide and Verdant now colour a reading's panel from its reading; the same `panelRing`-style hand-off would finish the set.

### Bead · Pill · Minimal · min 9.5

Ship it: the least bar on the page, with full-height targets, even ends and a spark that says the ring is Claude.

- Nitpick (open since round 2): hovering a dot only brightens it. A 9% backing on the 18 × 18 px tile (remove `.d-bead .slot:not([data-s="cur"]):hover::before { background: none }`) would show the target.
- Nitpick: the keyboard ring round the AI reading runs along the pill's own right edge, and the ring round the clock covers both 1 px separators. `.d-bead .rd:focus-visible { outline-offset: 0 }` keeps both rings inside their groups.

### Halo · Pill · Riced · min 9.5

Ship it: the statement piece, with a rim that turns toward the Workspace you pick and then rests.

- Nitpick (open since round 2): the white figure on the lozenge (#8297FF to #C084FC) is 2.7:1. `--mark: linear-gradient(135deg, #6f84f5, #a868f0)` lifts it to about 3.5:1 without changing the look.
- Nitpick: the keyboard ring round the AI reading (#C4B5FF, offset 2 px) lands on the conic rim at the pill's right end and reads as a doubled edge. `.d-halo .rd:focus-visible { outline-offset: 0 }` separates them.
- Nitpick: the spec says the lozenge radius is 10 and empty is {#55556A}; the CSS draws `--slot-r: 11px` and `--ws-emp: #5c5c74`.

### Spine · Rail · Minimal · min 9

Still the calmest rail, but the front-app tile moves up or down on every Workspace switch, which earlier rounds did not measure, and two nitpicks from round 1 are still open.

- [polish] The front-app tile changes place on every switch. The middle zone centres the icon and the vertical name as one block, so the block's height follows the name: the tile's top is at 203.1 px for Ghostty, 200.5 for Obsidian, 205.3 for Firefox, 208.6 for Slack and 191.7 for 'No windows', a 17 px jump from Workspace 4 to 5, instant under Reduce motion. The brief asks for no layout shift when switching Workspaces. Give the name a fixed box that starts at the icon: `.L-rail .app-name { height: 66px; text-align: end; }` in bars.css. Tried by injection: the tile stays at 190.5 px in all five Workspaces, 24.5 px under the Workspaces and 28.5 px above the CPU reading (`shots/review/r3/sheets/proposed-fix-opus-rail-minimal.png`).
- Nitpick (open since round 1): 'Mon 14' at 10 px spans 35.2 of the rail's 44 px (4.4 px each side). Stack it as Verdant now does (`.d-spine .L-rail .ck-d { width: min-content; white-space: normal; text-align: center; line-height: 1.15 }`).
- Nitpick (open since round 1): in light mode the empty figure `--ws-emp: #b1b5bb` on #F3F3F1 is 1.85:1, the lowest on the page. `#9fa3aa` (2.3:1) is still quiet and easier to find.

### Verdant · Rail · Riced · min 9

The stacked date, the level window edges and the ring-coloured panels all landed; what is left is a middle zone too short for its content in the close-up, and a front-app tile that moves on every switch.

- [polish] In the 560 px close-up the middle zone is 112 px tall and the front-app block needs 100 to 122 px. On Workspace 5 the dashed empty tile sits 1.3 px under Workspace 5's lime tile, so it reads as a sixth Workspace, and 'No windows' ends 5.3 px above the CPU ring. Make this rail's close-up 620 px tall: `.d-verdant .closeup.is-rail { height: 620px }` in scene.css, and pass the same height to `cropDesksHTML` in `closeupHTML()` so the cropped window follows.
- [polish] The front-app tile changes place on every switch, as in Spine: its top is at 194 px for Ghostty, 191.9 for Obsidian, 196.7 for Firefox, 200.8 for Slack and 183.3 for 'No windows' (17.5 px from Workspace 4 to 5). Use the shared rule `.L-rail .app-name { height: 66px; text-align: end; }`. Tried by injection with the 620 px frame: the tile stays at 212 px in all five Workspaces, 30 px under the Workspaces and 34 px above the CPU ring (`shots/review/r3/sheets/proposed-fix-opus-rail-riced.png`).
- Nitpick: the spec row 'Palette' gives empty as {#4D6356}, while the glyph is drawn as cream at 32% (light: ink at 40%), which the 'Workspaces' row says correctly.

### Page

- All three round-2 page fixes and both page nitpicks landed: no spec line starts with a comma at 390 px (0 found), every right-aligned and centred zone starts on a whole pixel, the phone nav links are 37 px tall, the notch sleeve keeps its rounded ears and flares on the phone, and Tide and Ember show their resting titles whole.
- [polish] Phone, Nimble layout: the no-notch tab has no surface at any width where the close-up splits (see Graphite). It is one rule in bars.css: `.split .L-nimble[data-variant="tab"] .sleeve { background: var(--sleeve, #000); padding: 0 var(--ear-out, 6px); }`. The owner reviews on a phone and this is the layout's second required shape, so fix it first.
- [polish] Both rails: the front-app tile moves on every Workspace switch (see Spine). One shared rule in bars.css: `.L-rail .app-name { height: 66px; text-align: end; }`.
- Nitpick: six spec rows no longer match what is drawn: Graphite empty {#50545C} (drawn #5A5E66) and panel tint 82% (84%), Ledger rules 7% (10%), Ember panel radius 4 (6) and edge line 22% (24%), Halo lozenge radius 10 (11) and empty {#55556A} (#5C5C74), Verdant empty {#4D6356} (cream at 32%), Orchid panels 300 ms (280 ms). The spec is what would become the preset, so each row should say the drawn value.
- Nitpick: index.html lays the page out at 390 px when headless Chrome reports a 500 px window (`html.as-phone`). It does no harm, but it is code for the reviewer in the deliverable; this review used a true 390 px viewport and did not rely on it.
- In order: no horizontal page scroll at 390 px (scrollWidth 390 for all twelve designs on Workspaces 1 to 5 and with every panel open), nothing drawn outside any close-up frame, every panel opens inside its frame at both widths and Escape closes it, a second switch mid-flight carries on from where the marker is, nothing is running after a switch or a panel under Reduce motion (0 animations in all twelve), both wallpaper switches work, no console errors, and the only network requests are the Google Fonts stylesheet and font files.
