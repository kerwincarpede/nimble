# Astra · Pairs: review, round 3 (final)

**Overall 9.** Every round 2 fix landed. I checked each one on the page, not in the notes. The new key caps answer the owner's request: each is a 24 px face over a 2 px lip in the theme's own material. Resting legends are ink and the accent appears only under your finger, so the caps add depth without adding marks. No clutter came back: a row is still a key, a short label and, for a submenu, one chevron.

Two shared faults keep it at 9:

- **The lip disappears on the first frame of a press.** It should stay while the face travels down into it.
- **The Bench fold-back is a 60 ms fade.** The fade removes the card's surface before the fold has moved.

Orchid drops to 8.5 for one legibility bug: its digit font makes the 0 and O caps identical.

Scored fresh on headless Chrome at 1440 px and at a true 390 px (`shots/review-r3-390.html`). I drove the live desktops over the DevTools protocol:

- **Key caps:** captured at 3× and 6× in every theme, dark and light, at rest, hovered and pressed, with macOS and Windows/Linux legends at the end of the 34-key menu. I stepped the press frame by frame at 0, 29 and 58 ms.
- **Placement:** measured panel bounds at root, Dev, Repos, Back and Back again for Bottom right, Top left, Right and Centre in all six themes.
- **Motion:** stepped the hand-off and the submenu and Back resize at 0.25×, and checked open timings in Lively, Calm, Off and emulated reduced motion.
- **Bench:** ran all nine outcomes in every theme, with Failure details opened by hover and No notch Success and Failure, then captured the unfold and the fold-back.

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9 | **9** |
| Ember | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9 | **9** |
| Halo | 9.5 | 9 | 9.5 | 9 | 9.5 | 9.5 | 9 | **9** |
| Dynamic Capsule | 9.5 | 9 | 9.5 | 9 | 9.5 | 9.5 | 9 | **9** |
| Overdrive | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 | 9 | **9** |
| Orchid | 9.5 | 8.5 | 9.5 | 9 | 9 | 9.5 | 9 | **8.5** |

| Bench run | Visual appeal | Polish | Cohesiveness | Motion |
| --- | --- | --- | --- | --- |
| All themes | 9.5 | 9 | 9.5 | 8.5 |

| Page | Visual appeal | Polish | Cleanliness | Usability |
| --- | --- | --- | --- | --- |
| Prototype | 9.5 | 9.5 | 9.5 | 9.5 |

Contact sheets in `shots/`:

| Sheet | What it shows |
| --- | --- |
| `review-r3-keycaps.jpg` | Every theme, dark and light: D at rest, B pressed, A hovered, then the last rows of 34 keys in macOS and Windows/Linux. |
| `review-r3-keycap-press.jpg` | Rest, then 0, 29 and 58 ms, at 6×. |
| `review-r3-orchid-digits.jpg` | Orchid's 0 and O caps side by side. |
| `review-r3-states-a.jpg`, `-b.jpg` | The state sheets at 1440 px. |
| `review-r3-variants.jpg` | Light, and each theme's palette variant in dark and light. |
| `review-r3-bench-a.jpg`, `-b.jpg` | Each theme's grid: Success mid and done, Fast, Cancelled, Unplaced, Unavailable, Layout issue, Failure, Failure details, Switch, Rearrange, then No notch Success and Failure. |
| `review-r3-motion.jpg` | Monolith hand-off from 0 to 700 ms; Capsule and Orchid Back and Submenu at Bottom right; Orchid and Halo unfold and fold. |
| `review-r3-fold.jpg` | Monolith fold-back at 0, 60, 120, 200 and 280 ms. |
| `review-r3-390.jpg` | The phone layout. |

## The key caps

**Verdict: yes, this is what the owner asked for.** Each cap has a top face with a faint shine and a 2 px lip in a darker or lighter tone of the theme's material. Pressing moves the face down 2 px and the lip goes, so the cap ends at its own base. The caps stay quiet: resting legends are ink in five themes, and the accent fill appears only on hover and press. They are clearly different per theme without adding marks:

- **Monolith:** square obsidian caps with a silver lip; the pressed key turns silver. In light they are grey caps with a darker lip.
- **Ember:** parallelogram caps that lean with the clock, with upright legends, sitting on the warm slab only when active.
- **Halo:** glass pills; the gradient pill appears only under your finger.
- **Capsule:** round crystal caps on `segmentHigh` with a `--line` lip.
- **Overdrive:** caps with opposite corners cut, and a two-tone accent wedge only when pressed.
- **Orchid:** pastel pills with a 28% accent lip.

**Platform legends are fixed.** On macOS, ↩ and ⇞ are 15 px system type in a 34 px column, and `esc` shares that width. On Windows/Linux, Enter and PgUp are 12 px mono in 46 px caps (54 px in Ember and Overdrive). All are crisp in every theme.

What is still wrong:

1. **The press snaps before it travels.** `.pressed` sets `kbd:before{bottom:0}` immediately, while the WAAPI `translateY` on `kbd` starts at 0. On frame 0 the cap is 24 px tall with no lip, and only then does the face slide down (1.9 px by 29 ms). So the bottom edge jumps up 2 px and comes back, instead of staying fixed while the face sinks. It lasts one frame, but it is the press the owner asked for.
2. **Orchid's digits** are set in Space Grotesk, which has no slashed zero. In the 34-key menu, `0 Map` and `O Inbox` are the same cap.
3. **Orchid's resting legends** are lilac (`--lit`), so the one-accent rule the other five themes follow breaks here.

## Round 2 fixes: what landed

| Round 2 item | Result |
| --- | --- |
| macOS ↩ and ⇞ were 6 px blobs; `esc` cap wider | **Fixed.** 15 px system-ui in a 34 px column; `esc` is the same width; legible in every theme. |
| Monolith panel dissolves into the slate | **Fixed.** A 1 px ink outline at 8% is in the shadow. |
| Monolith Bench connector invisible | **Fixed.** The connector is painted in the silver header colour. |
| Overflow barely signals it scrolls | **Fixed.** The last 28 px fade and the fade drops at the end of the scroll, in all themes, including inside Capsule's and Orchid's wells. |
| Hand-off: menu closes far from the notch | **Fixed.** Launch and Switch rise up to 40 px and scale to 0.94 while fading, so the menu is gone by about 130 ms. The plate tab drops at 48 ms, the outlined tab widens from 180 ms and the card unfolds from 300 ms. |
| Ember: tiny ⌫, orange legends, plain feedback pill, faint light caps | **Fixed.** A 16 px SVG Back with a 32 × 28 px target and a segment hover; ink legends at 80%; a slanted segment slab for feedback; `segmentHigh` caps in light. |
| Halo: no rim on report, empty, prompt and feedback; three glows; teal resting caps | **Fixed.** The rim and gradient line are on every state. The pill glows only during the fire flash. Resting caps are ink on `--fill`. The connector carries the rim line. |
| Capsule: three nested outlines; Cancelled shows 40%; spring overshoot | **Fixed.** The 2 px ring is gone. Cancelled shows "2 of 5 settled" with no percentage. The spring peaks at 0.75% overshoot. |
| Overdrive: wedge on every cap; plain feedback; clipped 0 / 5; soft close | **Fixed.** Resting caps are `segmentHigh` with ink legends and the wedge appears only on hover and press. Feedback is a slanted block. The ratio block is whole in the strip. The close is 80 ms on `cut`. |
| Orchid: Bench islands clipped square mid-unfold; path island shadow | **Fixed.** The header island unfolds first and the step island follows 40 ms later with its own rounded clip. The path island has no shadow and tucks 4 px into the keys island. |
| Bench: dark connectors; seam invisible on dark themes | **Fixed.** The tab has a 1 px `--line` ring and a bottom edge, and the 78 → 146 px widening is visible on Monolith, Halo and Capsule. |
| Page: toast over the closing menu | **Fixed.** Measured: the menu reaches opacity 0 at 164 ms and is removed by 180 ms; the toast appears at 197 ms. |
| Page: unreadable hand-off strip at 390 px | **Fixed.** The three frames stack full width and read clearly. |
| Page: notch floating with no bar in the strip | **Fixed.** Each frame has a slice of the theme's bar. |
| Page: 24-row motion table | **Fixed.** It is grouped under Leader, Hand-off and Bench. |

**Not landed:** none. One fault that round 2 missed: the Bench fold-back that the notes describe does not happen on screen (see Bench run).

**No clutter came back.** No icons, type colours, counts, titles, hints or footers. The only additions since round 2 are each theme's cap material, which is depth, not information.

**Everything else the brief lists is present and works** in all six themes:

- **Help and states:** delayed help (bounds identical before and after `?`, all themes), help, the two-level path with Back, press, miss, inline failure, the report with Esc, and empty, 3, 10 and 34 keys.
- **Appearance:** dark, light and the palette variant, plus See-through and Roundness at both ends.
- **Placement:** nine places and Pointer, with the anchor identical within 0 px at every depth in every place I measured. Screen works.
- **Keys and settings:** macOS and Windows/Linux legends, and Toggle apps.
- **Motion modes:** Lively; Calm (90 ms opacity only); Off (no animations); reduced motion ("Lively → Calm", 0.25× disabled, 90 ms fades).
- **Bench:** all nine outcomes, with and without a notch.
- **Phone:** no horizontal scroll at 390 px (`scrollWidth` 390).

## Missing or wrong, all themes

- **The press lip snap** (see The key caps). Fix: replace the WAAPI press with a CSS transition on both `kbd` `transform` and `kbd:before` `bottom` at 58 ms on the theme curve, so the bottom edge never moves.
- **The Bench fold-back is a fade.** `finish()` animates `.inside` opacity 1 → 0 over 110 ms; it is 0.13 at 40 ms. `.inside` carries the card's background, so by the time the 260 ms clip-path starts at 48 ms there is nothing left to see. Only the 10 px connector shrinks into the notch (`review-r3-fold.jpg`). Fade `.inside > *` instead, so the plate itself folds into the 78 × 10 px seam.

## Monolith: min 9

*Obsidian caps with a silver lip on frosted slate: quiet, legible and clearly key caps.*

- **Polish:** the press lip snap (above).
- **Motion:** the fold-back fade (above).

## Ember: min 9

*Slanted caps, upright legends, one warm slab under the active row; the clearest Ember yet.*

- **Polish:** the lip snap; on the slanted cap the strip vanishing reads as the cap shrinking.
- **Motion:** the fold-back fade.

## Halo: min 9

*The rim lights every state now, and the gradient pill is the one bright thing.*

- **Cleanliness:** with a miss showing, the menu's rim glow and the feedback pill's own 24 px glow are two glowing objects 7 px apart. Keep the gradient line on `.prompt` and `.feedback` and drop their `box-shadow`.
- **Polish:** the lip snap.
- **Motion:** the fold-back fade.

## Dynamic Capsule: min 9

*Round crystal caps in wells, with a spring that peaks at 0.75% overshoot.*

- **Cleanliness:** a hovered key sits in four nested rounded shapes (panel, well, the row's `--fill` pill and the cap). Drop the row fill in Capsule: `.capsule .panel .tile:is(:hover,:focus-visible,.pressed){background:none}`.
- **Polish:** the lip snap.
- **Motion:** the fold-back fade.

## Overdrive: min 9

*Cut-corner caps in `segmentHigh` with ink legends; the wedge appears only under your finger.*

- **Polish:** the lip snap, which is especially visible on the bevelled cap above the accent edge.
- **Motion:** fold as hard as it opens: content off in 60 ms, then clip the plate to the tab over 160 ms on `cut`.

## Orchid: min 8.5

*Lovely paired islands and a two-island unfold, let down by its digit legends.*

- **Polish and usability:** `.orchid kbd.digit{font-family:"Space Grotesk"}` gives an open 0, so `0 Map` and `O Inbox` are the same cap. Remove the rule and keep digits in Geist Mono with its slashed zero; the bar's Space Grotesk digits can stay in the bar.
- **Cleanliness:** resting legends are `var(--lit)`, so 34 caps carry the accent. Use `.orchid .panel kbd{color:var(--ink)}` and keep the lilac face and lip.
- **Motion:** the fold-back is most visible here, because both islands are inside `.inside` and vanish in about 40 ms. Fade `.ears > *, .progress > *`, then clip the islands in the reverse of the unfold's 40 ms stagger.
- **Polish:** the lip snap.

## Bench run

- **Motion:** the fold-back (above). This is the one Bench state the brief names that you cannot see working.
- **Polish:** Halo's fast-run flash is `inset 0 -4px var(--ok)`, and Halo's `--ok` is its ink, so the flash is a pale hairline. Use the accent for Halo's flash.

Everything else is strong. Each theme has a different Bench structure: Monolith's inverted header, Ember's skewed step, Halo's ring gauge, Capsule's well, Overdrive's ratio block with hatched cells, and Orchid's two islands. Cancelled keeps only the count, and Details opens the step list on hover.

## Page

No fixes. The hand-off strip, the 390 layout, the grouped spec and the delayed toast all work.

## What to fix before this is built

1. Make the press a single CSS transition on the face and the lip, so the cap's bottom edge never moves.
2. Fade the Bench card's content, not its surface, so the fold-back folds (and reverse Orchid's island stagger).
3. Keep Orchid's key digits in Geist Mono (the slashed zero) and its resting legends in ink.
4. Small cleanups: drop the glow on Halo's prompt and feedback pills, drop Capsule's row fill on hover, and use the accent for Halo's fast-run flash.

## Worth keeping

- **One layout, two balanced columns above five keys,** with key and label only. It replaces Glass list, Key grid, Dock and Ring with a stated reason.
- **Key caps as depth, not decoration:** a 24 px face over a 2 px lip in each theme's material, ink legends at rest, and the accent only under your finger.
- **The anchored resize:** Submenu and Back are one surface changing bounds in 140 ms while the chosen corner holds to the pixel.
- **Delayed help that reserves its bounds,** so the reveal never moves anything.
- **The hand-off chain:** the menu rises 40 px as it fades, the Bench's own plate drops into the notch at 48 ms, the outlined seam widens, and the card unfolds from it.
- **Per-theme Bench structure** and the platform legend sizing (15 px system symbols in 34 px caps, 12 px mono words in 46 or 54 px caps).
- **Honest motion modes:** keys live on the first frame, Calm is 90 ms fades only, Off is instant, and reduced motion maps Lively to Calm.
