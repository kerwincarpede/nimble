# Codex Workspace bar styles: review, round 2

Rated fresh from headless Chrome captures at 1440 px and a true 390 px (viewport set to 390, `scrollWidth` 390) on both wallpapers, state close-ups at 2× (rest, hover, press, keyboard focus, mid-motion, empty Workspace, panels), the source, and scripted measurements. Captures and scripts are in `shots/review-r2/`.

**Result: 3 of 12 designs reach 9.5 in every category** (Porcelain, Pebble, Pinpoint). The other nine have a minimum of 9: each is excellent with one or two visible flaws. Round 1 minimums ran from 7 to 8.5.

## Scores

| Id | Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `codex-nimble-minimal` | Eclipse | Nimble | Minimal | 9 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-nimble-riced` | Firefly | Nimble | Riced | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-strip-minimal` | Folio | Strip | Minimal | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-strip-riced` | Overdrive | Strip | Riced | 9.5 | 9 | 9.5 | 9 | 9.5 | 9.5 | **9** |
| `codex-card-minimal` | Porcelain | Card | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-card-riced` | Sakura | Card | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-islands-minimal` | Pebble | Islands | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-islands-riced` | Lagoon | Islands | Riced | 9.5 | 9.5 | 9 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-pill-minimal` | Pinpoint | Pill | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-pill-riced` | Solstice | Pill | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9 | 9.5 | **9** |
| `codex-rail-minimal` | Margin | Rail | Minimal | 9 | 9.5 | 9 | 9.5 | 9.5 | 9.5 | **9** |
| `codex-rail-riced` | Transit | Rail | Riced | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | **9** |
| Page | | | | 9.5 | 9.5 | 9.5 | 9.5 | 9 | 9.5 | 9 |

## Did the round 1 fixes land?

Yes, all of them.

| Round 1 fix | Round 2 |
| --- | --- |
| Marker overshoots in 8 of 12 designs (up to 123 px) | Fixed. The marker is now a positioned wrapper with an inner `.shape`; only the shape is animated. On a 1 to 5 switch every design measures 0 px past the target and 0 px outside its surface, and lands exactly after a rapid 5, 2, 4, 1 sequence. Solstice's sun moves in a straight line and its rays turn 90° and stop. |
| One generic details panel | Fixed. Each panel takes its design's marker, meter and type (sleeve and disc, ink rule, segmented meter, sparkline, stones, sun on the track, route nodes). |
| Empty Workspace shows "Music · No windows" | Fixed. Dimmed "No windows" with no app icon (a dimmed dash on the rails), an empty panel, and real app names on Workspaces 2 to 4. |
| Readings on fractional pixels | Fixed. Readings have whole-pixel widths (68, 76, 92, 108 px) and their icons sit on whole x. |
| Light designs glare on dark desktops | Fixed. Folio, Porcelain, Pinpoint and Margin switch to a dark palette with the wallpaper toggle, and the spec table follows. |
| Per-design fixes | All landed. One was answered by documenting it: the current Workspace still loses its occupancy mark, and each Markers row now says so. |

## Fix these first (shared)

1. **Off-palette ink while the marker moves.** `.moving button{color:white;mix-blend-mode:difference}` is correct over a white marker (Eclipse, Folio) but not over a coloured one: the numeral or icon under the marker turns blue on Overdrive (#004dbd), maroon on Lagoon (#7a0025), violet on Transit (#300089) and dark green on Sakura (#004831). `.moving` is cleared only when the transition ends, 50 to 150 ms after the marker has visibly landed, so the wrong colour sits on the landed marker and then snaps. Set the target slot's colour to `--active` directly, with an 80 ms colour transition.
2. **One hover and focus shape for every design.** `--curve:8px` draws the wash and the focus outline as an 8 px-radius rectangle everywhere. It does not fit Eclipse's 16 px capsules or Margin's square rail, and the outline is larger than the key on Firefly and Sakura.
3. **Name the dark and light pairing in the spec.** Four designs now have two palettes, but New fields lists only `palette = Hex[4]`.

## Fixes by design

### Eclipse (`codex-nimble-minimal`), min 9

Every round 1 fix landed and the sleeve, disc and panel now speak one language, but it is still the design closest to today's bar and the hover wash does not fit its capsules.

- **Visual appeal:** give the disc the eclipse its name promises. On `.Eclipse .shape` add a corona, `box-shadow:0 0 0 1px #ffffff40,0 0 10px #ffffff55`, and drop the occupied dots to 70% ink so the disc is the only pure white in the sleeve. Give the capsules a 2-stop fill (`linear-gradient(#1a1d23,#121419)` at the same 88% tint).
- **Polish:** the hover wash, pressed wash and focus outline on App, CPU, Memory, Battery, Volume and Clock are 8 px-radius rectangles inside a 16 px-radius capsule, so a crescent of unwashed capsule shows at each end. Set `.Eclipse .cap button{border-radius:14px}`; in the two-reading capsules round only the outer ends (`14px 6px 6px 14px` and `6px 14px 14px 6px`).

### Firefly (`codex-nimble-riced`), min 9

Clean, aligned and consistently coloured now, with the key staying inside the sleeve, but as a Riced design it has the thinnest idea of the six.

- **Visual appeal:** nothing in the bar says firefly except one key. Make the occupied marks fireflies: `.Firefly .slots button[aria-pressed=false]::after{background:var(--accent);box-shadow:0 0 6px #8297ffaa}` (the empty ring stays a plain 1 px outline), and leave a short glow behind the key as it travels, fading over the same 250 ms.
- **Nit, polish:** the focus outline on a Workspace is 32 × 40 px round a 28 × 26 px key (2 px gaps at the sides, 7 px above and below) and its top edge sits on y=0. Draw it at key size with `::before{inset:7px 2px;box-shadow:0 0 0 2px var(--ink)}`.
- **Nit, cohesiveness:** the CPU, Memory, Battery and Volume panels have no heading icon; Clock and Front app do. Use one rule.

### Folio (`codex-strip-minimal`), min 9

The best Workspace labelling in the set and a convincing pair of paper and ink palettes; the label in the current tab sits off centre.

- **Polish:** the label in the current tab is 4.5 px right of centre. `.Folio .slots button[aria-pressed=true]::after{visibility:hidden}` hides the dot but keeps its 4 px and the 5 px gap, so "1 Code" has 24.5 px on its left and 15.5 px on its right. Keep the mark visible inside the tab (it takes the tab's ink through `currentColor`; ring for an empty current Workspace). The label is then centred, nothing shifts, and the current Workspace shows whether it has windows.
- **Nit, polish:** at 390 px five 72 px tabs make 360 px in a 362 px slice, leaving a 2 px sliver right of the tab on Workspace 5. Make the slice 360 px wide.

### Overdrive (`codex-strip-riced`), min 9

The slant now runs through the wedge, meters, divider, clock, hover and panel, and it has the strongest character here; a blue numeral flashes on every switch and one meter is coral for no stated reason.

- **Polish:** the numeral under the wedge turns saturated blue (#004dbd) on every switch; the wedge lands at about 140 ms and the blue stays until 193 ms. Take Overdrive out of the `mix-blend-mode:difference` rule and set `.Overdrive .slots button{transition:color 80ms var(--ease)}`.
- **Cleanliness:** the Memory meter is coral (`[data-panel=Memory] .meter{--accent:var(--detail)}`) while CPU and Volume are amber: a third accent that means nothing. Make all three amber, or make coral a state (80% and above) and name it in the spec, for example `meterWarn = 80`.
- **Nit, polish:** in the 1232 px close-up the front app button ends 6 px before the slanted divider. Narrow it to 190 px there.

### Porcelain (`codex-card-minimal`), min 9.5

Calm and expensive on both wallpapers: the 1 px ring with a 5% fill now clearly outranks the 6% hover, and the panel carries the same etched line. Only nitpicks remain.

- **Nit, polish:** the dark variant keeps the light variant's edge, `inset 0 1px 0 #ffffff66`: a bright line across a dark card with no edge on the other three sides. On the dark palette use `inset 0 1px 0 #ffffff29,inset 0 0 0 1px #ffffff14`.
- **Nit, usability:** the empty ring after the numeral reads as a degree sign ("5°"). Lower it to the baseline (`bottom:12px`) or draw it at 55% ink.

### Sakura (`codex-card-riced`), min 9

Still the most r/unixporn design, now with a key that travels straight and a title group that stays put; the panel graph and the focus ring are not finished.

- **Polish:** in the CPU and Memory panels the sparkline floats in the middle: `width:100%;height:56px` keeps the 42:16 aspect ratio, so the line is 147 px wide and centred under left-aligned text. Add `preserveAspectRatio="none"` and `vector-effect="non-scaling-stroke"` in `graph()`, or left-align it.
- **Polish:** the focus outline on a key is 38 × 38 px, flush with the card's top and bottom edges, round a 34 × 28 px key. Draw it at key size with `::before{inset:5px 2px;box-shadow:0 0 0 2px var(--ink)}`.
- **Nit, polish:** the icon under the travelling key is dark green (#004831) and snaps to plum about 85 ms after the key lands (shared fix 1).
- **Nit, polish:** occupied dots at `bottom:3px` sit 3 px from the card edge and 4 px from the icon. Use `bottom:4px`.

### Pebble (`codex-islands-minimal`), min 9.5

The quietest design in the set and now a complete one: the dash stretches and stops on its slot, empty is unmistakable, numerals appear on hover and focus, and the dotted panel meter repeats the stones. Only nitpicks remain.

- **Nit, cleanliness:** on the dark half of the dark wallpaper the readings island has only a top highlight to separate it. Add `inset 0 0 0 1px #ffffff0f` to `.Pebble .zone`.
- **Nit, polish:** in the stacked 390 px close-up the 285 px left island lands on x=52.5. Give it an even width (286 px).

### Lagoon (`codex-islands-riced`), min 9

Bold and crisp, with the clock island finally quieter than the Workspaces; one amber dial and a mint pill round plain text break the colour rule.

- **Cohesiveness:** the Memory dial is amber in the bar and in its panel while CPU and Volume are mint, and nothing says why. Make all three mint, or make amber a state (80% and above) and name it in the spec.
- **Cohesiveness:** the mint pill marks live values, but the Front app panel also puts "Ghostty" and "No windows" in it. Add `.Lagoon .panel[data-kind=App] .result strong{background:none;color:var(--ink);padding:0;font-size:28px}`.
- **Nit, polish:** the icon under the travelling disc is maroon (#7a0025) and snaps to teal about 80 ms after the disc lands (shared fix 1).
- **Nit, polish:** in the stacked 390 px close-up the 355 px left island lands on x=17.5. Use 356 px.

### Pinpoint (`codex-pill-minimal`), min 9.5

A small pill that says everything it needs to: bold numeral over a 20 px underline, quiet dots, the time, and a usage ring labelled 5h, in a dark and a light palette. Only a nitpick remains.

- **Nit, polish:** with keyboard focus on the current Workspace the underline crosses the bottom arc of the focus ring. Draw the ring 28 px high (`::before{inset:3px 2px 7px}`) so the underline sits clear below it.

### Solstice (`codex-pill-riced`), min 9

The broken motion is gone: the sun glides in a straight line, its rays turn 90° and stop, and the night panel with a sun on its track is a delight; the usage reading is now an unlabelled percentage.

- **Usability:** after the burst was removed, the right of the pill is 20 ticks and "42%" with nothing to say it is Claude's 5-hour limit until you hover or tap. Give it Pinpoint's "5h" label: emit `<small>5h</small>` for `i===9` in `reading()`, style it `.Solstice [data-panel=Claude] small{width:14px;opacity:.72;color:var(--detail)}`, and widen the button from 70 px to 88 px.

### Margin (`codex-rail-minimal`), min 9

Sober and exact, with the rule and its highlight now one moving piece and a matching square panel; it is the plainest design here and its hover and focus are rounded in a square system.

- **Visual appeal:** it has no idea of its own yet. The pitch is "for people who need every line of code", so make the rail an editor gutter: Workspace numerals in Geist Mono 12 px, right-aligned like line numbers, with the current line's highlight running the full 44 px and fading out (`linear-gradient(90deg,color-mix(in srgb,var(--ink) 12%,transparent),transparent)`).
- **Cohesiveness:** the marker, panel and meter track are square, but the hover wash, pressed wash and focus outline have 8 px corners; on the current Workspace a rounded wash sits on the square highlight. Set `.Margin .bar{--curve:0px}`.

### Transit (`codex-rail-riced`), min 9

The route map now reads as one line from the first stop to the front app, with a true 36 px station and a clock block inside the rail; two of its panels are misaligned.

- **Polish:** `.Transit .panel .result{flex-direction:row-reverse;justify-content:space-between}` is meant to put the dial on the right, but the Clock and Front app panels have no dial, so "09:41", "Ghostty" and "No windows" are pushed to the right edge above a left-aligned caption. Scope it to `.result:has(.glyph)`.
- **Nit, polish:** the icon under the travelling station is violet (#300089) for up to 150 ms after it lands (shared fix 1).
- **Nit, usability:** an occupancy node at `bottom:-2px` sits midway between two stops. Move it to `bottom:2px`, or say in the Markers row that a node below a stop means that stop has windows.

## Page

- **Usability:** at 820 px and below the wallpaper toggle buttons are 36 × 16 px, because the hidden label lets the button collapse to its icon. Set `.toggle button{height:32px}`.
- **Spec:** the tables now cover position, edge and lift, icons, marker size, feedback and typed new fields. Add the palette pairing (shared fix 3), for example `paletteDark = Hex[4]` and `appearance = "auto"`.
- Coverage is still the minimum: one Minimal and one Riced per layout. That meets the brief; a third option is optional.
- Checked again and working: sticky nav with current-layout highlight, `?light`, no horizontal page scroll at a true 390 px, stacked close-ups, panels inside the viewport at 390 px, arrow keys between Workspaces, Escape closing a panel and returning focus, no animation under reduced motion, the enlarged desktop view, and no layout shift on a switch.
