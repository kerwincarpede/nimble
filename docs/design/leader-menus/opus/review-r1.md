# Review, round 1: Claude Opus 5.5 (`opus`)

Judged by watching the page: rendered at 1440 px and at a true 390 px, every live desktop driven over the DevTools protocol (leader, `?`, D → R, ⌫ ⌫, Q, D → X, W, Esc; both layouts; light, dark and the Lagoon/variant palette; See-through 0 and 80; Roundness 0 and 28; five Place spots and Pointer; External display), motion captured frame by frame at 0.25× (about 30 ms of animation time per frame), Calm, Off and `prefers-reduced-motion` probed through computed styles, and every Bench state in all six themes.

**Overall: 8.** A thoughtful, minimal answer to the owner: two layouts, a key and a label, one accent, and motion that is fast and directional. Overdrive and Ember are the clear standouts. Polish is capped by one flaw that recurs in every theme: the Strip clips the no-key note, and it breaks Overdrive's wedge. The Strip itself needs work too: wraps leave a ragged last row, the waiting state is a mostly empty slab, the menu overlaps the Bench card during the hand-off, and on a phone it is zoomed to 50% and can't be read. Monolith, Halo and the Capsule each need a stronger signature so their menus can't be swapped.

## Scores

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 8.5 | 7 | 8.5 | 9 | 8.5 | 8.5 | 8.5 | **7** |
| Ember | 9 | 7 | 9 | 8.5 | 8 | 8 | 8.5 | **7** |
| Halo | 8.5 | 7 | 8.5 | 9 | 8.5 | 8.5 | 8.5 | **7** |
| Dynamic Capsule | 8 | 7 | 7.5 | 8.5 | 8 | 8 | 8.5 | **7** |
| Overdrive | 9 | 7 | 9 | 8.5 | 8.5 | 8.5 | 9 | **7** |
| Orchid | 8.5 | 7 | 9 | 7.5 | 7.5 | 8 | 8.5 | **7** |

| | Visual appeal | Polish | Cohesiveness | Motion | Cleanliness | Usability |
| --- | --- | --- | --- | --- | --- | --- |
| Bench run | 8.5 | 7.5 | 8 | 8.5 | | |
| Page | 9 | 7.5 | | | 8.5 | 7.5 |

**Why polish is 7 everywhere.** Every theme keeps the Strip, and in the Strip a key with nothing on it shows `Nothing o…`: the note is clipped in the 70 px path column, so the one useful word (the key) is lost. In Overdrive the LEADER wedge also collapses to a thin band with the note jammed underneath against the panel edge. RATING.md caps polish at 7 for clipping. It is one fix.

Contact sheets in `shots/`:

- `review-r1-themes.jpg`: each theme's help in its own layout (dark, then light), then the other layout.
- `review-r1-sub-report.jpg`: submenu and report.
- `review-r1-flaws.jpg`: the numbered flaws below.
- `review-r1-motion-*.jpg`: frames for the Halo submenu, the Overdrive press and close, the Ember hand-off and the Capsule reveal.
- `review-r1-bench.jpg`: every Bench state in each theme.
- `review-r1-390.jpg`: the page at 390 px.

`review-r1-390.html` is the 390 px wrapper.

## Completeness

Every state the brief lists is on the page in all six themes, and both kept layouts work on every live desktop:

- Waiting, help (macOS and Windows/Linux key text), submenu with crumbs and ⌫, firing, the hand-off, no key (before and after help), report with Esc, and the empty menu.
- Empty, 3, 10 and 34 keys in both layouts.
- Light and dark, a palette variant, See-through 0 and 80, Roundness 0 and 28.
- Place: nine spots and Pointer.
- Lively, Calm, Off and reduced motion, plus Replay and 0.25× slow motion.
- Every Bench state: app, command, URL, folder, switch, rearrange, cancelling, cancelled, ready, unplaced, unavailable, layout incomplete, failure with Details, the fast flash, hover to hold, and the notch and notchless displays.

The README explains dropping action kinds and the Ring, and which old layouts List and Strip replace. No usability cap applies.

Small gaps:

- The state sheet draws submenu, firing, no key and report only in each theme's own layout. The other layout shows these states only on the live desktop.
- The Screen select does nothing.

## Per theme

### Monolith: min 7
A calm, legible smoked-glass list with black keycaps that reads as Monolith. It is held back by the shared Strip flaws, and it looks generic next to Halo and the Capsule.

- Strip no key: the note is clipped to `Nothing o…`. Give the note its own line under the path, or let the path column grow to fit it (min 13 ch).
- Strip waiting: the surface keeps the 680 px width of the largest level, so one line sits in an empty slab. Size the waiting surface to its content and unroll help to the right with a `clip-path` inset over `--m-reveal`; the left edge and the path stay fixed.
- Strip wrap: 10 keys wrap 5 + 4 + 1, leaving `Dev ›` alone. Balance the rows (per row = `ceil(n / ceil(n / maxPerRow))`) or use an equal-column grid.
- Identity: use square 4 px caps at 22 px, the Bench card's 30 px obsidian head band (`linear-gradient(#000, #06070a)`) behind the path, and a square 4 px row hover.
- Submenu in: both levels overprint at the same x for about 80 ms (`GhRepos`). Run `lm-level-out` over 0.5 × `--m-level`, start `lm-level-in` at 0.35 × `--m-level`, and clip the old level to the body.

### Ember: min 7
The -14° forged keycaps, the amber tab and the mono type sit exactly like the bar's slanted segments. Its own layout, the Strip, is where the page's worst layout bugs live.

- Strip no key (Ember's own layout) is clipped. Put the note on the path row after the tab, or on its own row; never ellipsize the key name.
- Strip wrap leaves an orphan `Dev ›` and a ragged right edge. Two even rows of five.
- At 390 px the Strip is zoomed to about 50% and the labels drop to about 6 px. Below 560 px, fall back to List or cap the Strip at 3 keys per row.
- Hand-off: with Place at Top, the Bench card grows under the still-fading Strip from 120 ms, and the card's text shows through (flaw 5). Start the card at 140 ms and close the Strip upward 4 pt in 100 ms.
- Notch Bench: the name shows as `WRIT…`. For the ear, drop the letter-spacing to .02em and the size to 11 px, or move `Launch` to the chin.

### Halo: min 7
The conic rim and outlined round keys make a clean, legible island. In light mode, and at a glance, the rim is all that separates it from Monolith and the Capsule.

- Light: the rim almost vanishes (only a green tail at the lower right). Use 1.5 px and mix the two accents at 70%.
- The 320 ms rim swing, the longest move on the page, is barely visible at 1×. Make it a visible 24° bright arc that settles at the top left, or drop it and open in 220 ms.
- Submenu in overprints the two levels for about 80 ms. Use a shorter exit and a delayed entry, as for Monolith.
- Strip no key is clipped.
- The thin outlined key circles are the faintest keys on the page and read after the label. Give them a filled 8% ink disc and a semibold letter.

### Dynamic Capsule: min 7
The Bench well with its glowing disc is lovely. The menu itself is a rounded navy rectangle that could pass for Halo or Monolith: the crystal, the specular rim and the glow of the bar barely show.

- Make the Strip a real pill: fully rounded for one row (radius = height / 2). For more rows, use the bar's 18 px radius with a visible white specular line (16%), the second-colour hairline (24%) and a 24 px accent halo.
- Nothing glows until you fire. Give the hovered or last-used key the bar's glowing Workspace disc, so the accent shows on open.
- Strip waiting is an empty 680 px capsule. Size it to its content, and on help grow it sideways from the left on the bar's spring.
- Strip no key is clipped.
- The spring (`cubic-bezier(.34,1.4,.64,1)`) on a three-row slab wobbles it vertically. Keep the spring for one-row pills, and use `(.3,1.2,.5,1)` on the height for taller ones.

### Overdrive: min 7
The strongest identity on the page: the LEADER wedge, slanted chips, the filled fire wedge and the slanted wipe close look and move like the pit-board bar.

- Strip no key breaks: the wedge collapses to 20 px and the note sits flush against the panel edge (flaw 2). Keep the wedge full height and put the note to its right.
- A stale `Nothing on Q` stays on the head while you fire a valid key afterwards (see `review-r1-motion-od-press.jpg`). Clear `st.feedback` in `press()` before `fire()` and `go()`.
- Notch Bench: the name shows as `WRI…` and the bar's amber `:42` shows beside every MacBook card. Widen the frame or hide the bar's right group, and give the name at least 7 ch.
- ⌫ sits at the far right of the head here and at the left in every other theme. Put it at the left, after the wedge.
- In the 34-key List, drop the chip fill on unfocused keys (a 1 px outline at 20%), so only the wedge carries colour.

### Orchid: min 7
The row of pastel islands is unmistakably Orchid. But 11 to 35 bordered islands floating over real windows get busy and hard to read.

- Legibility: title bars, traffic lights and text lines show between and through the islands. Put a 40% panel-colour scrim with a 12 px blur behind the island group, or switch to the one-island List past 12 keys.
- Cleanliness: drop the rim on key islands (keep it on the path island), and use 6 px gaps and rows of equal width.
- Strip no key: `Nothing…` is clipped inside the Leader island (flaw 3). Let that island grow, or show the note as its own island.
- The Leader island is so faint it reads as disabled. Use full ink at 600 weight for the current crumb.
- Bench switch: `→ Switch` is clipped to `·` (flaw 7). Give `.bn-mode` a min-width of 6 ch.

## Bench run
The Bench run is restyled well per theme: Ember's hatched fuse, Overdrive's eight slanted cells and wedge Details, the Capsule's glowing well and Halo's rim trace. All timings are the shipped ones, and the fast run flashes the notch rim.

- Every MacBook card truncates the name (`Writi…`, `WRIT…`, `WRI…`) and hides `Launch`. Let the left ear take the spare width (`minmax(0, 2fr) cam minmax(0, 1fr)`), and drop the mode label before the name.
- Under a notch, the Monolith, Halo, Orchid and Capsule cards are nearly identical black cards with a ring. Carry one visible theme mark into each one.
- The state-strip frames clip the bar so the clock shows as `42` beside the card. Widen the frames to 480 px or hide the bar's right group.
- The hand-off plate lands partly over the name (`◆RITIN…`) because its target is measured while the card is still growing. Measure the final rect instead.
- With Place at Top, the card grows under the closing menu. Start the grow at 140 ms and close the menu toward the bar in 100 ms.

## Page
Handsome, well organised and honest: the spec tables are generated from the same data the prototype runs on.

- **No horizontal scroll at 390 px fails.** The document's scrollWidth is 1152 px, and `scrollTo(600, 0)` moves it. The spec `.tbl-wrap` grows to 1128 px instead of scrolling inside 358 px, so the Dark and Light columns are clipped off. Give the grid children `min-width: 0` and `.tbl-wrap` `max-width: 100%`.
- At 390 px the Strip menus are zoomed to about 50% and can't be read (flaw 9).
- The Bench stage is a 640 px empty desktop until a button is pressed. Loop a clean run, or make it 220 px tall.
- Live controls: a 50 px empty band sits between Replay and Style, because the Place grid sets the row height.
- Calm still slides the crumb (6 px) and the no-key note (4 px). Make both fades under `.m-calm`.

## Motion, as watched
- Open, reveal and close stay within the stated budget: keys arrive staggered and the last settles by about 340 ms. Overdrive's slanted wipe in and out is the best motion on the page.
- Help reveal unrolls from the head without moving the path; it is checked at 1× and at 0.25×.
- Back glows the key you came from.
- No key nudges quietly; the report glides in with no shake.
- Calm is fades only (except the crumb and the note, above). Off has no motion. Reduced motion plays Lively as Calm, and the Bench switches to the reduced dwell.
- Weak spots: the submenu overprint, the hand-off overlap, the barely visible Halo rim swing, and the Capsule spring on a tall slab.

## Ideas worth keeping
- Two layouts, and **Match theme** as the Style default, with each theme choosing List or Strip.
- The surface sized to the largest level, so a submenu never moves the menu. This needs the Strip waiting fix.
- No-key as a quiet nudge with the note beside the path, and the report gliding in with no shake.
- Back lighting the key you came from.
- The Bench plate flying from the key into the notch card: the right way for the two to meet.
- Overdrive's wedge that slides and fills, and its slanted wipe close.
- Ember's -14° keycaps and hatched fuse; the Capsule's disc well; Orchid's island strip.
- Spec tables generated from the same data as the prototype.

## The five most important fixes
1. **Strip feedback** (all themes): stop clipping `Nothing on Q`, and keep Overdrive's wedge full height. This lifts the polish cap everywhere.
2. **Phone width**: remove the 1152 px page overflow (spec `.tbl-wrap`, `min-width: 0`), and show the Strip readably or fall back to List below 560 px.
3. **Strip shape**: balance the rows (no orphan `Dev ›`), and size the waiting state to its content, growing sideways on help instead of sitting in an empty 680 px slab.
4. **Theme signatures for Monolith, Halo and the Capsule**: a real crystal pill with a visible specular rim and glow for the Capsule, a visible rim in light mode for Halo, and square obsidian detailing for Monolith, so no two menus can be swapped. Carry the same marks into the notch Bench cards.
5. **Transitions that overlap**: the submenu levels overprint for about 80 ms, and the Bench card grows under the closing menu in the hand-off. Stagger the exit and entry, and start the card when the close begins. Fix the Bench name truncation (`Writi…`) in the same pass.
