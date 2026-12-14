# Opus Workspace bar styles: review, round 1

All six layouts have a Minimal and a Riced design and all twelve meet the brief's structure: real-size close-ups, scaled desktops, working switches, a panel for every capsule and a spec with new preset fields. One design, Spine, reaches 9.5 in every category; the other eleven sit between 8 and 9 at their lowest. The gaps are specific rather than broad: unlabelled or number-less readings and Workspaces (Verdant, Tide, Aurora, Pebbles, Bead), figures riding 1 px high and one clock off its row (Porcelain), a lopsided Nimble sleeve, Halo's AI ring not matching its spec, and phone close-ups that clip long titles.

Designs at 9.5 or more in every category: **1 of 12** (Spine).

## Scores

| Design | Layout | Style | Visual | Polish | Cohesive | Clean | Usable | Ease | Min |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Graphite (`opus-nimble-minimal`) | Nimble | Minimal | 9 | 9 | 9.5 | 9.5 | 9 | 9.5 | **9** |
| Aurora (`opus-nimble-riced`) | Nimble | Riced | 9.5 | 9 | 9 | 9 | 9 | 9 | **9** |
| Ledger (`opus-strip-minimal`) | Strip | Minimal | 9 | 9 | 9.5 | 9.5 | 9 | 9.5 | **9** |
| Ember (`opus-strip-riced`) | Strip | Riced | 9 | 9 | 9 | 9.5 | 9 | 9.5 | **9** |
| Porcelain (`opus-card-minimal`) | Card | Minimal | 9 | 8.5 | 9.5 | 9.5 | 9.5 | 9.5 | **8.5** |
| Tide (`opus-card-riced`) | Card | Riced | 9.5 | 8.5 | 9 | 9 | 9 | 9 | **8.5** |
| Pebbles (`opus-islands-minimal`) | Islands | Minimal | 9.5 | 9 | 9.5 | 9.5 | 8.5 | 9 | **8.5** |
| Orchid (`opus-islands-riced`) | Islands | Riced | 9 | 8.5 | 8.5 | 9 | 9 | 8.5 | **8.5** |
| Bead (`opus-pill-minimal`) | Pill | Minimal | 9.5 | 9 | 9.5 | 9.5 | 8.5 | 9 | **8.5** |
| Halo (`opus-pill-riced`) | Pill | Riced | 9.5 | 8.5 | 9 | 9.5 | 9.5 | 9 | **8.5** |
| Spine (`opus-rail-minimal`) | Rail | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Verdant (`opus-rail-riced`) | Rail | Riced | 9.5 | 9 | 9 | 9.5 | 8 | 8.5 | **8** |
| Page | | | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |

No designs are missing: every layout has one Minimal and one Riced design.

## How it was reviewed

- Headless Chrome, driven over the DevTools protocol by `shots/review/cdp.mjs`: 1440 px wide at 1x and 2x, and a true 390 px viewport (device metrics, not a cropped 500 px window). `shots/review-desktop.png` and `shots/review-mobile.png` are the whole page.
- Every design in dark and light, at Workspaces 1, 3 and 5, with hover, pressed and keyboard-focus states, every panel open, and the phone view after a switch. Each close-up was captured only after its opening animation had finished.
- Measured from the page (`shots/review/r1/*.json`): overflow, target sizes, marker against slot, and where the ink of each figure sits in its bar. Contact sheets are in `shots/review/sheets/`.
- Read `app.js`, `data.js` and the four stylesheets for interaction, motion and Reduce motion.

## Fixes

### Graphite · Nimble · Minimal · min 9

Calm, expensive smoked glass with a clever numbers-left, name-right notch, let down by a lopsided sleeve and targets that stop short of the screen edge.

- [visualAppeal, polish] The sleeve is lopsided round the camera: the left ear is 121 px (6 + 110 + 5) and the right ear 72 px, so the black shape hangs 49 px further left than right of a centred notch. In designs.css set `.d-graphite { --ear-r-w: 121px }` so both ears match (sleeve 422 px, centred) and keep the name left-aligned 5 px from the notch.
- [visualAppeal, polish] No-notch tab: the fixed 66 px name slot (`--ear-r-w-tab`) leaves about 41 px of empty black after "Code" against 6 px before "1". Cut `--ear-r-w-tab` to 52px (fits "Writing") and centre the name in it: `.L-nimble[data-variant="tab"] .ws-name { width: 100%; justify-content: center }`.
- [polish] The front-app capsule snaps width on every switch (171 px for Ghostty, 235 px for Firefox, 114 px for No windows) while its label only fades. Animate the width of `.L-nimble .z-left .grp` over the tile's 220 ms cubic-bezier(.3,.7,.1,1), or give the capsule a fixed `--app-w: 236px`.
- [polish] The reading dividers promised in the spec cannot be seen: `.d-graphite .L-nimble .z-right .grp:first-child .rd + .rd::before` is 0.5 px wide at `opacity: .16`. Use `width: 1px; opacity: .22`, or drop the row from the spec.
- [usability] Slots are 22 x 22 px inside a 32 px sleeve that is flush with the top of the screen, so a pointer thrown to the top edge misses them by 5 px; readings are 22 px tall with 5 px dead above. Set `--slot-h: 32px` and draw the tile with `.d-graphite .ws-mark::before { inset: 5px 0 }`; give `.rd` and `.app` a hit pad `::after { content: ""; position: absolute; inset: -5px 0 -5px }`.

### Aurora · Nimble · Riced · min 9

The best idea on the page (the light under the notch and the focused window take the Workspace's hue), but colour is asked to mean two things and glyph-only Workspaces give up their numbers.

- [polish] Same lopsided sleeve as Graphite: `.d-aurora { --ear-r-w: 72px }` against a 121 px left ear. Set it to 121px.
- [polish] Motion is slow for something that runs on every keypress and it jumps on fast switches: `placeMarks()` in app.js animates from `markEl.style.transform` (the previous target), not from where the pill is, and never cancels the running animation. Read `getComputedStyle(markEl).transform` as the first keyframe, cancel `markEl.getAnimations()`, and cut `motion.mark.dur` and `motion.desk.dur` from 420 to 300 ms.
- [polish] Reduce motion is not complete: `.d-aurora .win.focus { transition: box-shadow 300ms }` still runs because the rule at the end of bars.css covers `.desk` but not `.win`. Add `.win` to that selector list.
- [cohesiveness] Colour carries two meanings: Workspace hues (Code #8297FF, Chat #F382BB, Music #9FE270) are reused for readings (CPU #8297FF, volume #F382BB, battery #A3E635), so a pink speaker sits beside a pink Chat glyph. Set `--c-cpu`, `--c-mem` and `--c-vol` to `var(--ink2)` and keep lime only for the charging bolt (`--bolt`). Colour then means Workspace everywhere.
- [cleanliness] Five separate objects and nine hues compete along one 32 px row. Merge the readings back into one capsule (`zones.right: [['cpu','mem','bat','vol'],['clock']]`), and fade the star tile out of the top 48 px of `.w-aurora`: stars at the bar's height read as stray pixels beside the capsules (one sits 3 px right of the "40%" capsule).
- [usability] There are no Workspace numbers anywhere, so `Super+3` has nothing to map to. Show the number with the name in the right ear: `3 Web` (number in `--ink2`), which fits once the ear is 121 px.
- [easeOfUse] You must learn that the pen is Writing and the globe is Web. While a glyph is hovered or focused, preview its `n name` in the right ear (swap `.ws-name-t` on `.slot:hover` / `:focus-visible`, restore on leave) so the row explains itself.

### Ledger · Strip · Minimal · min 9

A well-set typographic strip with a full-height hit area and a tidy underline, but it is plainer than its 'well-set table' pitch and its light-mode labels are too faint.

- [visualAppeal] It reads as grey text on a black strip; the ledger idea is only half drawn. Rule the columns as the Workspaces already are: add a 1 x 12 px rule at `--edge-line` between readings (`.d-ledger .z-right .rd + .rd::before`), and make the 2 px current underline the one accent, `background: #8297ff`, 18 px wide (`inset: auto 4px 0`).
- [polish] Figures ride 1 px high: digit ink spans 8.5 to 17.5 px in the 28 px strip (8.5 above, 10.5 below). Add `position: relative; top: 1px` to `.d-ledger .fig, .d-ledger .rd-l, .d-ledger .rd-v, .d-ledger .ck-d, .d-ledger .ck-t, .d-ledger .app-face`.
- [polish] The focus ring is cut off by the screen edge: slots are 28 px tall at y = 0 and the ring sits 2 px outside. Use `.d-ledger .slot:focus-visible { outline-offset: -2px }`.
- [polish] The clock mixes numerals: "14" is Geist and "09:41" is Geist Mono. Set `.d-ledger .ck-d { font-family: var(--fm); font-size: 12px }` so the whole clock matches the readings.
- [usability] Light mode labels fail to read: `--ink3: #8a8f97` on `#f5f5f2` is 3.0:1 at 10 px, and the empty figure `--ws-emp: #b2b5bb` is 1.9:1. Use `--ink3: #6a6f78` (4.6:1) and `--ws-emp: #9a9ea6` (2.5:1). In dark mode lift the label `#6e737c` (4.0:1) to `#7f848d`.

### Ember · Strip · Riced · min 9

A warm, disciplined powerline with a good amber cursor block; the slant is so low in contrast that it reads as restrained rather than riced, and the front app sits outside the segment system.

- [visualAppeal] The segments barely show: `--seg: #2a211c` on `--surface: #15100d`. For a rice, let the slant carry: raise `--seg` to `#34271f`, give each reading segment a 2 px base line in its own colour (`box-shadow: inset 0 -2px 0` rust, amber, sage), and widen the amber block's glow from `0 0 14px -3px` to `0 0 18px -2px`.
- [polish] Figures ride 1 px high: digit ink spans 8.5 to 17.5 px in the 28 px strip. Add `position: relative; top: 1px` to the text spans (`.fig, .rd-v, .ck-d, .ck-t, .app-name, .app-title`); the icons are already centred.
- [polish] On a 390 px screen the left piece overflows its frame by 55 px after switching to Workspace 3: "Workspace bar — Nimble" is cut by the frame with no ellipsis. In bars.css let the app group shrink when split: `.split .zone .grp:has(.app) { flex: 1 1 0; min-width: 0 } .split .app { max-width: 100% }`.
- [cohesiveness] Workspaces, clock and readings sit on slanted segments but the front app floats bare between them. Give `.d-ember .app` the same `::before` segment (skewX(-14deg), `--seg`) or, to keep it quiet, an amber 1 px slanted rule before it.
- [usability] Slots are 26 x 20 px and readings 20 px tall in a 28 px strip flush with the screen edge: 4 px dead at the top. Make `.d-ember .slot`, `.rd` and `.app` 28 px tall hit areas and keep the 20 px drawn block with `.ws-mark::before { inset: 4px 0 }` and `.rd::before { inset: 4px 0 }`.

### Porcelain · Card · Minimal · min 8.5

Quiet, legible frosted glass with the clearest Workspace states of the minimal set, but the centred clock sits 1 px above everything else on the card and the look is close to stock macOS.

- [visualAppeal] It is correct but anonymous. Give it one material detail the pitch promises: a soft top-lit edge on the card (`inset 0 1px 0 rgb(255 255 255 / .14)` instead of `.06`, light: keep `.9`), and make the tile read as porcelain: `--mark: rgb(255 255 255 / .16)` with `box-shadow: inset 0 1px 0 rgb(255 255 255 / .22), 0 1px 3px rgb(0 0 0 / .3)`.
- [polish] The clock is 1 px higher than the rest of the row: its digits span 20.0 to 29.5 px while "23%" and the app title span 21.0 to 30.5 px. It comes from `.clock > .ck-d, .clock > .ck-t { line-height: var(--rd-h) }` with baseline alignment. Add `.d-porcelain .clock > span { position: relative; top: 1px }` (or centre the clock like the readings).
- [polish] On a 390 px screen the left piece overflows by 9 px after switching to Workspace 3 ("Nimble" is cut by the frame). Same fix as Ember: `.split .zone .grp:has(.app) { flex: 1 1 0; min-width: 0 } .split .app { max-width: 100% }`.

### Tide · Card · Riced · min 8.5

A handsome deep-sea card with a concentric glowing disc and a fine gradient rim; the 10 px glyphs inside the rings turn to blobs at 1x and the Workspaces have no numbers.

- [polish] The glyphs inside the 20 px rings are illegible at 1x: the CPU chip, memory stick and speaker at 10 px with a 2 px stroke fill in. Draw three 10-unit micro glyphs for `.ring-g` (CPU: a 5 px rounded square; memory: two 2 x 5 bars; volume: the wedge with one wave) at `stroke-width: 1.5`, or grow the ring to 22 px with a 12 px glyph.
- [polish] Reading figures ride 1 px high (ink centre 25.0 in a card centred on 26.0). Add `position: relative; top: 1px` to `.d-tide .rd-v`.
- [polish] On a 390 px screen the left piece overflows by 12 px after switching to Workspace 3. Same fix: `.split .zone .grp:has(.app) { flex: 1 1 0; min-width: 0 } .split .app { max-width: 100% }`.
- [cohesiveness] The lime battery ring (`--lime: #a3e635`) is the one colour not in the teal-blue-violet rim. Use `--ring-c: #818cf8` (between blue and violet) for the battery ring and keep lime only for the bolt.
- [cleanliness] Each reading says the same thing three ways (ring, glyph, figure), four times over. Thin the ring track from `rgb(255 255 255 / .1)` to `.07` and drop the ring stroke from 2 to 1.75 so the figures lead and the rings support.
- [usability] No Workspace numbers and no name anywhere on the card. Add a small label before the app chip: `3 Web` in `--ink2` (a `.ws-name` like the Nimble ear), so the glyph row maps to `Super+3`.
- [easeOfUse] Glyph meanings must be learned. Preview a Workspace's `n name` in that label while its glyph is hovered or focused.

### Pebbles · Islands · Minimal · min 8.5

Three calm glass stones with a lovely liquid marker; you would screenshot it, but six-pixel dots with no numbers are too small to hit and occupied versus empty is a subtle read.

- [polish] Figures ride 1 px high: digit ink spans 17.5 to 26.5 px in islands centred on 23. Add `position: relative; top: 1px` to `.d-pebbles .rd-v, .ck-d, .ck-t, .app-name, .app-title`.
- [polish] The left island snaps from 276 px to 340 px to 216 px on each switch while its label fades. Animate the island's width over the marker's 300 ms, or give the app a fixed `--app-w: 230px`.
- [usability] Targets are 16 x 22 px, the second smallest on the page. Set `--slot-w: 22px; --slot-h: 30px` (the island's full height) and keep the drawn dot at 6 px; move the bar with `.d-pebbles .ws-mark::before { top: 12px }`.
- [usability] Occupied (6 px dot at 62%) and empty (6 px ring at 36%, 1.25 px stroke) are hard to tell apart at 1x. Use an 80% filled dot for occupied and a 7 px ring with a 1.5 px stroke at 45% for empty.
- [easeOfUse] Nothing says which dot is Workspace 3. On hover or keyboard focus of the island, swap each dot for its figure (Geist 11 px / 600) for as long as the pointer is there; name the field `wsReveal: "hover"`.

### Orchid · Islands · Riced · min 8.5

Pleasant pastel islands, but a decorative logo disc identical to the current-Workspace pill sits right beside it, and two figure fonts share one bar.

- [visualAppeal, easeOfUse] The lead chip is a 26 px mauve disc, the same colour and size as the current Workspace pill, 4 px to its left, so there are always two 'selected' discs; it is also an inert `<span>` that looks tappable. Make it neutral and smaller: `.d-orchid .chip-logo { width: 22px; height: 22px; background: rgb(255 255 255 / .08); color: var(--ink) }` (light: `rgb(58 45 82 / .07)`), or make it a real button that opens the Bench launcher.
- [polish] The app name sits 1 px below its title ("Firefox" baseline at 31.5 px, title at 30.5 px) because Space Grotesk and Geist are centre-aligned. Use `.d-orchid .app-face { align-items: baseline }` with one shared `line-height`.
- [polish] On a 390 px screen the left island runs 30 px off the frame after switching to Workspace 3. In bars.css: `.split .L-islands .zone { max-width: 100% } .split .zone .grp:has(.app) { flex: 1 1 0; min-width: 0 }`.
- [polish] The pill restarts from its old target on fast switches (see Aurora's `placeMarks()` fix) and 380 ms with overshoot is long for every keypress: cut `motion.mark.dur` to 300.
- [cohesiveness] Figures come in two fonts: Workspaces and "09:41" in Space Grotesk 13/600, but "23%", "61%", "40%" and "14" in Geist 12.5/500. Set `.d-orchid .rd-v, .d-orchid .ck-d { font-family: var(--fd); font-size: 13px; font-weight: 500 }` so every figure is Space Grotesk and every word Geist.
- [cleanliness] Three lead colours (mauve logo, mauve pill, peach clock chip) plus rose dots, a mint app icon and three reading colours in 34 px. With the logo chip neutral, also drop the app icon to `var(--ink2)` so colour marks only Workspaces, the clock chip and the readings.
- [usability] Rose occupied dots are 3 px, 2 px from the bottom of a 34 px island, and vanish on the light wallpaper's pink glow. Use `--od: 4px; --od-b: 3px`.

### Bead · Pill · Minimal · min 8.5

The most 'disappears' design here and a beautiful object, but its dots are the smallest targets on the page and the AI ring does not say what it measures.

- [polish] Figures ride 1 px high: digit ink spans 14.5 to 23.5 px in a pill centred on 20. Add `position: relative; top: 1px` to `.d-bead .ck-t, .d-bead .rd-v`.
- [polish] The pill's ends are uneven: the current bar starts 7 px from the left end, "42%" stops 11 px from the right. Set `.d-bead .ws { padding: 0 3px 0 7px }` so both ends have 11 px.
- [usability] Targets are 14 x 20 px. Set `--slot-w: 18px; --slot-h: 28px` (the pill's full height) with the dots still 5 px; the pill grows 20 px to about 226 px. Move the bar with `.d-bead .ws-mark::before { top: 11px }`.
- [usability] The empty ring (5 px, 1.25 px stroke, 36%) is close to the occupied dot at 1x. Use a 6 px ring at 1.5 px and 45%.
- [easeOfUse] A bare ring and "42%" could be battery or CPU. Put the 8 px spark (`P.ai`, filled, `--ink2`) in the centre of a 16 px ring, as Halo's spec describes, so the capsule says Claude without a label.

### Halo · Pill · Riced · min 8.5

The statement piece works: an iridescent rim that turns toward the Workspace you pick. The AI capsule does not match its own spec and the rim keeps turning under Reduce motion.

- [polish] The AI reading is not what the spec says. `reading()` in app.js tests `d.id.includes('halo')`, but the id is `opus-pill-riced`, so Halo gets Bead's plain 14 px ring: no spark, no gradient. Test `d.cls === 'd-halo'` to get the 18 px ring with the spark, and stroke `.ring-v` with a `<linearGradient>` from #8297FF to #C084FC.
- [polish] Reduce motion is not complete: `.d-halo { transition: --turn 700ms }` sits on the article, outside the reduce rule in bars.css, so the rim still turns for 700 ms. Add `@media (prefers-reduced-motion: reduce) { .d-halo { transition: none } }`.
- [polish] 420 ms of spring plus a 700 ms rim turn on every switch is long, and the lozenge restarts from its old target on fast switches (see Aurora's `placeMarks()` fix). Use `motion.mark.dur: 320` and a 450 ms turn.
- [polish] Figures ride 1 px high: digit ink spans 18.5 to 27.5 px in a pill centred on 24. Add `position: relative; top: 1px` to `.d-halo .fig, .ck-d, .ck-t, .rd-v`.
- [cohesiveness] With the flat violet ring, the AI capsule is the one part that ignores the conic language. The gradient ring and amber spark above fix it; also tint the panel's progress bar with the same gradient instead of flat `#a78bfa`.
- [easeOfUse] Until the spark is drawn, nothing says the ring is Claude. Same fix as the first point.

### Spine · Rail · Minimal · min 9.5

Ship it: clear tiles, a real edge marker, readings that scan top to bottom and a stacked clock that gives a plain column its character.

- Nitpick: "Mon 14" at 10 px spans 34 of the rail's 44 px (about 4.5 px each side). Set `.L-rail .ck-d { letter-spacing: -.01em }` or stack it as "Mon" over "14".
- Nitpick: in light mode the empty figure `--ws-emp: #b1b5bb` on `#f3f3f1` is 1.9:1. `#9fa3aa` (2.3:1) stays quiet and is easier to find.

### Verdant · Rail · Riced · min 8

The most post-worthy design in the set, but its three rings show a number and nothing else, so you cannot tell CPU from memory from volume without learning the colours.

- [usability] The readings are unlabelled: each is a 26 px ring with "23", "61" or "40" inside and only lime, mint or amber to say which is which. Put the reading's glyph inside the ring (12 px, the ring's colour, `stroke-width: 1.6`) and the figure under it (Geist 10 px / 600, 3 px gap), as Spine does; each reading grows from 36 to about 49 px, which the rail has room for.
- [usability] Glyph-only Workspaces with no numbers or names. Add the Workspace number in Geist Mono 8.5 px / 600 at 55% ink in the top-right corner of each 32 px tile (2 px in from the top and right), dark on the lime tile.
- [easeOfUse] Both points above: once the rings carry glyphs and the tiles carry numbers, nothing has to be learned. Also give the rings a `title` ("CPU 23%") as the Workspaces already have.
- [polish] "MON 14" in Geist Mono 9.5 px with .04em tracking spans 35 of the rail's 44 px and sits in the rounded bottom (radius 16), about 4.5 px from each side. Drop the tracking to 0 and the size to 9 px, or stack "MON" over "14".
- [polish] The lime tile restarts from its old target on fast switches (see Aurora's `placeMarks()` fix); cut `motion.mark.dur` from 380 to 300.
- [cohesiveness] Three type families in a 44 px rail: Space Grotesk for the clock and app name, Geist for ring figures, Geist Mono for the date. Set the ring figures in Space Grotesk 10.5 / 700 and the date in Space Grotesk 9.5 / 600 caps, leaving two families.

### Page

- Phone close-ups clip the front-app title after switching: at a true 390 px, Workspace 3 pushes the left piece past the frame in Ember (55 px), Orchid (30 px), Tide (12 px) and Porcelain (9 px). In bars.css add `.split .zone .grp:has(.app) { flex: 1 1 0; min-width: 0 } .split .app { max-width: 100% } .split .L-islands .zone { max-width: 100% }` so the title ends in an ellipsis.
- The footer says every move is instant under Reduce motion, but two transitions still run: `.d-aurora .win.focus` (box-shadow, 300 ms) and `.d-halo` (`--turn`, 700 ms). Extend the reduce rule at the end of bars.css to `.win` and `.d-halo`.
- `placeMarks()` starts each marker animation from the previous target and stacks animations, so the marker jumps when you switch again mid-flight. Start from `getComputedStyle(markEl).transform` and cancel `markEl.getAnimations()` first. It matters most for the 380 to 420 ms designs.
- The hint "Tap a Workspace, the front app or a reading" is hidden at 560 px and below (`.cap-label .hint { display: none }`), where the owner reviews. Keep a short form on phones: "Tap anything".
- Everything else is in order: no horizontal page scroll at 390 px (scrollWidth 390), the sticky nav fits six links and the toggle at 390 px, each design has its own Dark / Light switch, all twelve designs open a panel for every capsule, focus rings are drawn, and arrow keys move between Workspaces.
