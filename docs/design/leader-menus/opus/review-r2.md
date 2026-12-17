# Review, round 2: Claude Opus 5.5 (`opus`)

Judged by watching the page, not the notes. The full page was rendered at 1440 px and at a true 390 px (`shots/review-r2-390.html`). Every live desktop was driven over the DevTools protocol in both layouts: leader, a no-key note before help, `?`, Q, D → R, Q, ⌫, D → X (report), Esc, T (fire), Q then D (stale note), and 3, 34 and empty menus. That is 168 captures, with label, note and crumb overflow measured in the DOM. The key caps were built with the page's own `build()` at 2× (`shots/review-r2-caps.html`): every theme, dark and light, at rest, last used, hovered and pressed, in List and Strip. Motion was captured frame by frame at 0.25× (about 16–25 ms of animation per frame) and again at 1× for the submenu and the hand-off. Calm, Off and `prefers-reduced-motion` were probed through computed styles. Every Bench strip was captured in all six themes, and every appearance and settings sheet was checked (light, dark, palette variant, See-through 0 and 80, Roundness 0 and 28).

**Overall: 8.** A real step forward. The polish cap from round 1 is gone: no note is clipped in any theme or layout. The phone page no longer scrolls sideways. Strips are balanced and sized to their content, every theme has a signature, Calm is fades only, and the keys are now key caps. Two things hold the score at 8. First, the two overlaps round 1 asked to remove are still there, and the page's motion copy says they are gone. Second, the key caps are uneven: Ember's are excellent, but Monolith's and Overdrive's light-mode caps are wrong, and Halo, the Capsule and Orchid share one round cap.

## Scores

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 8.5 | 8 | 9 | 8.5 | 9 | 9 | 8 | **8** |
| Ember | 9 | 8 | 9.5 | 9 | 9 | 9 | 8 | **8** |
| Halo | 9 | 8 | 8.5 | 9 | 9 | 9 | 8 | **8** |
| Dynamic Capsule | 8.5 | 8 | 8.5 | 9 | 9 | 9 | 8 | **8** |
| Overdrive | 8.5 | 7.5 | 9.5 | 8.5 | 9 | 9 | 8.5 | **7.5** |
| Orchid | 9 | 8 | 9 | 9 | 9 | 9 | 8 | **8** |

| | Visual appeal | Polish | Cohesiveness | Motion | Cleanliness | Usability |
| --- | --- | --- | --- | --- | --- | --- |
| Bench run | 9 | 8 | 8.5 | 8 | | |
| Page | 9 | 8.5 | | | 9 | 9 |

Contact sheets in `shots/`:

- `review-r2-caps-list.jpg`, `review-r2-caps-strip.jpg`: real-size key caps for every theme, dark and light, at rest, last used, hovered and pressed.
- `review-r2-flaws.jpg`: the numbered flaws cited below.
- `review-r2-states.jpg`, `review-r2-states-other.jpg`: every live state in each theme's own layout, then in the other layout.
- `review-r2-motion.jpg`: Halo submenu in, Monolith Back out, the Overdrive press and close, the Halo rim arc, the Capsule open, and the Ember hand-off at 1×.
- `review-r2-bench.jpg`: the Bench strip in all six themes.
- `review-r2-settings.jpg`: appearance and settings for every theme.
- `review-r2-390.jpg`: the page at 390 px.

## Round 1 fixes: what landed

| Round 1 fix | Status | Seen |
| --- | --- | --- |
| Strip no-key note clipped; Overdrive wedge collapsing | **Landed** | No `.lm-say`, crumb or label overflows in any of 168 states. The Overdrive wedge stays the full head height, with the note to its right. One nit: in the Strip the path jumps up 9 pt when the note appears. |
| 390 px page overflow; Strip unreadable on a phone | **Landed** | `scrollWidth` is 390. Match theme falls back to List on the live desktop. Strip state cards narrow to one key per row, which is legible but tiny. |
| Strip rows balanced (no orphan `Dev ›`) | **Landed, except Overdrive** | Monolith, Ember, Halo, Capsule and Orchid show 5 + 5, and 34 keys are 6 × 5 + 4. Overdrive shows 4 + 4 + 2, and 34 keys are 8 × 4 + 2 (nine rows). |
| Strip waiting sized to content, growing sideways | **Landed** | 351 pt waiting, then 889 pt with help; the path stays fixed. New flaw: with Place Top the waiting strip sits left of the bar's centre. |
| Monolith signature (obsidian band, square caps) | **Landed** | Strong in dark, heavy in light (below). |
| Halo light-mode rim; visible rim arc; filled caps | **Landed** | The 1.5 pt two-accent rim holds in light. The arc visibly travels from the bottom left to the top left. |
| Capsule pill, specular rim, glow on open | **Landed** | One row is a true pill, and the last-used key keeps the accent ring. |
| Orchid scrim, rimless key islands, full-ink path | **Landed** | 34 islands over windows stay legible. |
| Submenu levels overprinting | **Not landed** | The overlap shrank but remains. The exit fades over 0–0.5× with ease-in while the entry starts at 0.35×, so both levels are half-drawn at about 78–94 ms in Halo (flaw 1). The outgoing level is also not clipped: while the surface shrinks, its last rows draw outside the menu, at 1× too (flaw 2). Back out does the same. |
| Bench card growing under the closing menu | **Not landed** | At 1× the card's `Ghostty / Opening app… / 0%` prints over the still-visible Ember Strip at about 130–170 ms (flaw 3). |
| Bench name truncation | **Partly** | The live card shows `WRITING Launch` whole. The strip frames still show `WRI…` (Ember, Overdrive) and `Writi…` (Orchid) (flaw 5). |
| Stale `Nothing on Q` while firing | **Landed** | Q then D: the submenu opens with no note. |
| Overdrive ⌫ at the far right | **Landed** | ⌫ now follows the wedge. |
| Overdrive 34-key chip fill | **Not done** | Unfocused chips are still filled, though quieter. |
| Orchid Bench `.bn-mode` clipped | **Landed** | `→ Switch` shows whole. |
| Calm still slides the crumb and the note | **Landed** | Calm: open `lm-fade` 120 ms; crumb, note and levels fade; no shake. Off: no animation. Reduced motion plays Lively as Calm. |
| Bench stage empty; Screen does nothing; control band; state sheet only in own layout | **Landed** | |
| Bar clock `:42` in strip frames | **Landed** | |

## Key caps: the verdict

The owner asked for keys "slightly more like key caps". Every theme now draws a top face over a lip, and a press that travels the lip, and none of them brings back clutter. Done well, this is the right amount of key cap. The execution varies by theme:

- **Ember: yes.** A -14° forged segment with a warm foot lip, an amber glow on press, and a sandy cap with a warm lip in light. It is quiet, unmistakably Ember, and the best cap on either page so far.
- **Overdrive: yes in dark, no in light.** In dark, the slanted chip with its 3 pt lip inside the slant and the wedge fill on press is excellent. In light, the chip face is the panel's cream, so each key reads as a letter with a brown underline.
- **Monolith: yes in dark, no in light.** In dark, square obsidian caps with a top highlight read as keys. In light, four solid black caps and a black head band make it the loudest menu on the page. The pressed cap inverts to white on a grey row, so the key you press becomes the quietest one (flaw 6).
- **Halo, Dynamic Capsule and Orchid: acceptable, too alike.** All three are round caps with a shadow lip. On a circle the lip reads as a drop shadow, so they look more like discs or buttons than keys. In dark, Halo's and the Capsule's caps are near twins: a grey disc with a light ring. Orchid's lilac fill and Space Grotesk figures set it apart.
- **All themes:** a wide cap (`F1`, `F2`, `Num 1`) pushes its label 4–24 pt out of the label column, so a 34-key menu has a ragged label edge (flaw 8).
- **Pressed state:** the travel shows in every theme. Calm keeps only the colour change, which is right.

## Per theme

### Monolith: min 8
The square obsidian caps and the black band read as Monolith in dark. In light, the same materials make it heavy.

- Light caps: keep obsidian for the pressed cap only. At rest, use `--cap-face: color-mix(in oklab, var(--p-ink) 7%, #fff)` with a 22% ink lip and ink letters. The pressed cap then turns obsidian, the way the light bar shows the current Workspace.
- Light head band: use an 8% ink tint or a 1 px hairline instead of a solid `#000` slab.
- Strip at 34 keys: the obsidian column runs all seven rows as an empty black block. Stop it at the 44 pt head row.
- Submenu and Back: clip the outgoing level to the surface, for example `clip-path: inset(0 calc(100% - var(--lm-visw)) calc(100% - var(--lm-vis)) 0 round var(--lm-r))` on `.lm-in`, or an `overflow: hidden` box sized to `--lm-vis`.
- Wide caps: set `--cap-w` per level from the widest key text.

### Ember: min 8
The best caps on the page and an exact match for the bar. The hand-off overlap happens in Ember's own layout.

- Hand-off: start the card's content at 260 ms or later, after the 100 ms close ends, and clip the card below the menu while both exist (flaw 3).
- Waiting strip with Place Top: centre it under the bar and grow help symmetrically; keep the left edge fixed only for left places (flaw 7).
- Strip no key: reserve the note line from the start so the path doesn't jump 9 pt.
- Head gap: about 60 pt of nothing sits between LEADER and T. Size the head to the path.
- Bench strip: `WRI…`. Use the live card's width, or set the name's letter-spacing to 0 under the notch.

### Halo: min 8
The rim and its arc work now, in light too.

- Submenu overprint (flaw 1): run the exit over 0–0.3× with ease-out, start the entry at 0.3×, and clip the ghost.
- Caps: give Halo a rim-gradient 1 px ring and a flat 10% face, and keep the dome highlight for the Capsule.
- Round caps read as discs: use a squircle face (40% radius), or a crescent lip (`0 var(--lip) 0 -0.5px`).
- Wide caps: equal widths per level.

### Dynamic Capsule: min 8
A real crystal pill, with the last-used key glowing on open.

- Caps: add a specular top half and a 45% accent lip, so the cap reads as the bar's glass disc.
- Submenu and Back: same clip and timing fix as Halo.
- Two-row Strip: use a 22 pt radius so it stays in the capsule family.
- Wide caps: equal widths.

### Overdrive: min 7.5
The strongest identity, and the best press and close on the page. Its List is excellent; its Strip is the page's weakest layout.

- Strip rows (flaw 4): balance them as the other themes do (5 + 5; 6 × 5 + 4 for 34 keys), tightening the label padding to 8 pt if needed.
- Strip head: remove the ~110 pt dead gap after the wedge. Show the note in the wedge's second line or as a slanted chip only when it exists.
- Light caps: `--face: color-mix(in oklab, var(--p-ink) 10%, var(--p-seg))`.
- 34-key List: past 12 keys, give unfocused chips a 1 px ink outline at 20% instead of a fill.
- Clip the outgoing level. The new level's slanted wipe is good.

### Orchid: min 8
Calm now. Rimless islands over a soft scrim stay legible over windows.

- Bench strip: `Writi…`. Use `minmax(9ch, 2fr)` for the left ear.
- Path island: size it to its text. In the waiting state, put the hint inside the same island instead of in a second pill.
- Wide caps: equal widths per column (flaw 8).
- Submenu: the clip and timing fix.

## Bench run
The six cards are restyled with care and keep every shipped timing. Ember's hatched fuse, Overdrive's slanted cells, the Capsule's disc well and Halo's rim trace are all distinct.

- Hand-off overlap at 1× (above).
- Strip-frame name truncation in Ember, Overdrive and Orchid.
- Under the notch, Monolith, Orchid and Halo still differ mostly by the ratio chip. Add Monolith's obsidian head band and Orchid's lilac foot line to the notch card.
- The flying plate crosses the `Launch` word. Fade the mode word in after the plate lands at 440 ms.

## Page
Handsome and honest, with the spec tables generated from the prototype's data.

- The motion copy says "never overprinted" and "the two never overlap". Neither is true yet. Make them true, or reword them.
- At 390 px the Strip cards narrow to one key per row with ~9 px labels. Show them at full size in a horizontally scrolling well instead.
- The top nav at 1440 px ends with a clipped `(` after Orchid.

## Motion, as watched
- **Open:** every theme arrives from the bar or its edge. Halo's arc is now visible. The Capsule's one-row pill springs, and its taller slab settles without wobble. Overdrive's slanted wipe in and out is still the best motion on the page.
- **Help reveal:** unrolls with no jump; the path stays put.
- **Press:** the cap travels its lip, flashes in the theme's fire, then closes, all within the stated 340 ms budget.
- **Feedback:** the no-key nudge is quiet; the report glides in without a shake.
- **Calm, Off and reduced motion:** correct.
- **Weak spots:** the submenu and Back overprint and spill, and the hand-off overlap. Both are visible at 1×.

## Ideas worth keeping
- Ember's forged key caps: the reference for "slightly more like key caps".
- Overdrive's sliding, filling wedge and its slanted wipe close.
- The obsidian band for Monolith (in dark), the rim arc for Halo, and the glowing last-used ring for the Capsule.
- The Orchid scrim behind rimless islands.
- Two layouts, with Match theme as the default.
- A surface sized to what shows: a waiting chip that widens into help.
- Stale notes clearing on a valid key; Back glowing the key you came from.
- The Bench plate flying from the key into the notch card. Once it stops overlapping, it is the moment the brief asked for.

## The five most important fixes
1. **Stop the overlaps** (all themes). Clip the outgoing submenu level to the surface. End its fade before the new level starts (exit 0–0.3×, entry from 0.3×). Hold the Bench card's content until the menu's close has ended. Check each at 1×.
2. **Light-mode caps for Monolith and Overdrive.** Monolith: light caps at rest and an obsidian pressed cap, with no black slab. Overdrive: a visible chip face.
3. **Overdrive's Strip.** Balance its rows (5 + 5) and remove the ~110 pt gap after the wedge.
4. **Separate the round caps.** Give Halo a rim-gradient ring with a flat face, the Capsule a glass dome with a specular top, and Orchid its lilac fill. Make the lip read as an edge, not a shadow.
5. **Small polish.** Equal cap widths per level (`F1`, `Num 1`); a centred waiting strip under the bar for centred places; full Bench names in the strip frames; and motion copy that matches what the page does.
