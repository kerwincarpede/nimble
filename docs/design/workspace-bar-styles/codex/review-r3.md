# Codex Workspace bar styles: review, round 3 (final)

Rated fresh from headless Chrome captures at 1440 px and a true 390 px (viewport set to 390, `scrollWidth` 390) on both wallpapers, state close-ups at 2× (rest, hover, press, keyboard focus, mid-motion, empty Workspace, panels), the source, and scripted measurements. Captures and scripts are in `shots/review-r3/`.

**Result: 12 of 12 designs reach 9.5 in every category.** Round 2 had 3 of 12, and round 1 had none.

## Scores

| Id | Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `codex-nimble-minimal` | Eclipse | Nimble | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-nimble-riced` | Firefly | Nimble | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-strip-minimal` | Folio | Strip | Minimal | 9.5 | 9.5 | 9.5 | 10 | 10 | 10 | **9.5** |
| `codex-strip-riced` | Overdrive | Strip | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-card-minimal` | Porcelain | Card | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| `codex-card-riced` | Sakura | Card | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-islands-minimal` | Pebble | Islands | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-islands-riced` | Lagoon | Islands | Riced | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-pill-minimal` | Pinpoint | Pill | Minimal | 9.5 | 9.5 | 9.5 | 10 | 9.5 | 9.5 | **9.5** |
| `codex-pill-riced` | Solstice | Pill | Riced | 10 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-rail-minimal` | Margin | Rail | Minimal | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| `codex-rail-riced` | Transit | Rail | Riced | 10 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | **9.5** |
| Page | | | | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 |

No category is below target, so nothing below is required. Every remaining point is a nitpick, and most are in keyboard-focus states.

## Did the round 2 fixes land?

Every fix that held a design at 9 landed. Four nits on designs already at 9.5 were left as they were.

| Round 2 fix | Round 3 |
| --- | --- |
| Shared: off-palette ink while the marker moves | Fixed. `mix-blend-mode` is gone. The destination label's colour, sampled every frame of a 1 to 4 switch, only moves between the ink and the marker's own ink over 80 ms. |
| Shared: one hover and focus shape for every design | Fixed. Eclipse washes and rings follow the capsule (14 px ends, 6 px between two readings), Margin is square, and Firefly and Sakura draw the ring at key size. |
| Shared: name the palette pairing in the spec | Fixed. The Palette row names both palettes, and New fields lists `appearance`, `paletteDark` and `paletteLight` for the four designs that have two. |
| Eclipse: corona, quieter dots, two-stop capsules, capsule-shaped wash | Fixed, all four. |
| Firefly: firefly dots, a visible trail, key-size focus ring, one heading rule | Dots, ring and heading rule fixed. A trail was added but cannot be seen (see below). |
| Folio: label 4.5 px off centre; 2 px sliver at 390 px | Fixed. The mark stays in the current tab, so the contents have 15.5 px on each side, and the slice is 360 px wide. |
| Overdrive: blue numeral; coral Memory meter; app button 6 px from the divider | Fixed. Every meter is amber and the spec has a Readings row. |
| Porcelain: dark palette's top edge; empty ring reads as a degree sign | Not changed. Both were nits. |
| Sakura: floating sparkline; oversized focus ring; green ink; dots 3 px from the edge | Fixed, all four. The graph spans the panel with a constant 1.5 px stroke. |
| Pebble: readings island edge on dark; half-pixel island at 390 px | Not changed. Both were nits. |
| Lagoon: amber Memory dial; mint pill round the app name; maroon ink; half-pixel island at 390 px | Fixed, all four. |
| Pinpoint: underline crosses the focus ring | Not changed. It was a nit. |
| Solstice: unlabelled usage percentage | Fixed with "Claude 42%" in a 108 px button, which names the provider; the 5-hour limit is in the panel. |
| Margin: no idea of its own; rounded hover and focus in a square system | Fixed. Mono line numbers, marks on the left like breakpoints, a full-width fading highlight, and square hover, focus and panel. |
| Transit: Clock and Front app panels pushed right; violet ink; node between two stops | Fixed, all three. The Markers row says each node belongs to the stop above. |
| Page: 36 × 16 px wallpaper toggles on a phone | Fixed. They are 44 × 32 px. |

## Checked again and working

- No horizontal page scroll at a true 390 px; all 232 panel openings (every reading on an occupied and an empty Workspace, 116 at each width) land inside the viewport, clear of their trigger, with focus on Close; Escape closes them and returns focus.
- A 1 to 5 switch measures 0 px past the target and 0 px outside the surface in every design, and the marker lands exactly after a rapid 5, 2, 4, 1 sequence. No control moves when the Workspace changes.
- Under reduced motion no animation runs and the marker is on its target one frame after the click.
- Arrow keys move between Workspaces, the enlarged desktop opens and closes with Escape, and the nav highlights the current layout.

## Nitpicks by design

### Eclipse (`codex-nimble-minimal`), min 9.5

The corona, the 70% dots and the two-stop capsules give it the calm, expensive look it lacked, and the wash and focus ring follow the capsule's own curve.

- **Nit, visual appeal:** it is still the design closest to today's bar. Optional: let the corona show on the panel's heading icon too.

### Firefly (`codex-nimble-riced`), min 9.5

Glowing periwinkle dots under the icons make the sleeve say firefly, and the key, capsules, mint readings and panel share one palette.

- **Nit, polish:** the trail cannot be seen. `.Firefly .trail` shows 16 px of a transparent-to-#a9afffaa gradient, and its opacity peaks 50 ms into a 250 ms move and is under 25% by 115 ms. Make it `inset:5px 50% 5px -28px`, start the gradient at `#a9afff66`, and use keyframes `{opacity:[0,1,1,0],offset:[0,.15,.6,1]}`.
- **Nit, polish:** with keyboard focus on a Workspace that is not current, the occupied dot sits on the bottom edge of the focus ring. Hide the dot while focused: `.Firefly .slots button:focus-visible::after{display:none}`.
- **Nit, cohesiveness:** mint is the live-value colour, but the Front app panel sets "Ghostty" and "No windows" in it. Add `.Firefly .panel[data-kind=App] .result{color:var(--ink)}`.

### Folio (`codex-strip-minimal`), min 9.5

The label is centred in its tab and the current Workspace keeps its dot or ring: the clearest Workspace labelling in the set, in two convincing palettes.

- **Nit, polish:** keyboard focus on the current tab is a 2 px outline in the strip's own colour, so the tab only looks 2 px smaller. Draw it inside the tab with a gap: `.Folio .slots button[aria-pressed=true]:focus-visible{outline:2px solid var(--base);outline-offset:-5px}`.
- **Nit, polish:** the clock's text ends 21 px from the right edge while the first tab's mark starts 15.5 px from the left. Set `.Folio .bar button[data-panel=Clock]{width:138px}`.

### Overdrive (`codex-strip-riced`), min 9.5

The blue numeral is gone and every meter is amber, so the slant runs through the wedge, meters, divider, clock, hover and panel without a stray colour.

- **Nit, polish:** keyboard focus on the current wedge is a 2 px inset ring in the bar's own colour, so the wedge only looks 2 px narrower. Use `.Overdrive .slots button[aria-pressed=true]:focus-visible::before{box-shadow:inset 0 0 0 2px var(--accent),inset 0 0 0 4px var(--base)}`.
- **Nit, polish:** hovering the clock leaves an unwashed amber triangle at its right end, where the skewed wash meets the bar's square edge. Set `.Overdrive .bar button[data-panel=Clock]::before{inset:0 -8px 0 5px}` and let the button's clip-path trim it.

### Porcelain (`codex-card-minimal`), min 9.5

Still the calmest card here: an etched ring on frosted glass, in a smoke and a frost palette.

- **Nit, polish (open since round 2):** the dark palette keeps the light palette's edge, `inset 0 1px 0 #ffffff66`: a bright line across the top with no edge on the other three sides. On the dark palette use `inset 0 1px 0 #ffffff29,inset 0 0 0 1px #ffffff14`.
- **Nit, usability:** the ring replaces the dot, so the current Workspace does not show whether it has windows; the Markers row says so. Optional: keep the dot inside the ring at 55% ink.

### Sakura (`codex-card-riced`), min 9.5

The panel graph spans the panel with a constant stroke and the focus ring is the size of a key, which finishes the most r/unixporn design in the set.

- **Nit, polish:** with keyboard focus on a Workspace that is not current, the occupied dot sits on the bottom edge of the focus ring. Hide the dot while focused: `.Sakura .slots button:focus-visible::after{display:none}`.

### Pebble (`codex-islands-minimal`), min 9.5

Still the quietest complete design: a dash that stretches and stops, four stones, and a dotted panel meter that repeats them.

- **Nit, cleanliness (open since round 2):** on the dark half of the dark wallpaper the readings island has only a top highlight to separate it. Add `inset 0 0 0 1px #ffffff0f` to `.Pebble .zone`.
- **Nit, polish (open since round 2):** in the stacked 390 px close-up the 285 px left island starts at x=52.5, so every stone sits on a half pixel. Give it an even width, for example `.Pebble .bar button[data-panel=App]{width:91px}`.

### Lagoon (`codex-islands-riced`), min 9.5

All three dials are mint and the mint pill is kept for live values, so the colour rule holds from the bar to every panel.

- **Nit, polish:** the front app button is a fixed 228 px, so with "Ghostty · nimble — zsh" the left island has 69 px of empty glass after the title against 14 px before the first disc. Reserve less: `.Lagoon .bar button[data-panel=App]{width:204px}` with `span{max-width:116px}`.

### Pinpoint (`codex-pill-minimal`), min 9.5

Still exact: a bold numeral over a 20 px underline, quiet dots, the time and a usage ring labelled 5h.

- **Nit, polish (open since round 2):** with keyboard focus on the current Workspace the underline crosses the bottom arc of the focus ring. Draw the ring 28 px high (`::before{inset:3px 2px 7px}` with the box-shadow ring) so the underline sits clear below it.

### Solstice (`codex-pill-riced`), min 9.5

"Claude 42%" removes the last question about a pill that is a delight, from the sun on its track to the hollow sun on an empty Workspace.

- **Nit, polish:** the tick dial lands on x=793.23, so its 1.5 px ticks are slightly soft at 1×. Left-align the button's contents (`justify-content:flex-start;padding-left:8px`) so the dial starts on a whole pixel.

### Margin (`codex-rail-minimal`), min 9.5

It has an idea now: mono line numbers, breakpoint-style occupancy marks and a current-line highlight that fades across the full 44 px, with square hover, focus and panel to match.

- **Nit, cohesiveness:** the gutter numerals are Geist Mono but the readings below are Geist. Set `.Margin .bar button[data-panel] span{font:500 11px/1 var(--mono)}` so the whole rail reads as one gutter.

### Transit (`codex-rail-riced`), min 9.5

The Clock and Front app panels are aligned and each node clearly belongs to the stop above it, which completes the strongest concept in the set. Nothing to change.

## Page

- **Nit:** at 390 px the nav link "Pill" is 27 × 32 px. Give `nav a` a `min-width:36px`.
- Coverage is the minimum the brief asks for: one Minimal and one Riced per layout, 12 designs. A third option per layout stays optional.
