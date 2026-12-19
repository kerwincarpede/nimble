# Review, round 3 (final): Claude Opus 5.5 (`opus`)

Judged by watching the page, not the designer's notes or films. The page was driven over the DevTools protocol in headless Chrome at 1440 pt and at a true 390 pt (`shots/review-r3-390.html`). Submenu in and Back were filmed with the 60 fps screencast in all six themes, in both layouts, at 1× and at the page's 0.25×: 48 films. On every animation frame, a probe also recorded the opacity of the old and new level, each row's box against the surface, the closing menu's opacity and the Bench card's text opacity. The hand-off was filmed the same way in every theme at both speeds, plus Ember in List and in Calm. The key caps were built with the page's own `build()` at 1.5× and 2× (`shots/review-r3-caps.html`): every theme, dark and light, at rest and pressed, in List and Strip, plus a palette variant. Calm, Off and reduced motion were checked with an emulated `prefers-reduced-motion` and computed animations. The no-key note was measured live in every theme, layout and appearance (24 cases). Every state sheet and Bench block was rendered and read.

**Overall: 8.5.** This is a real step up. Every overlap round 2 filmed is gone. No frame in any theme, layout or speed draws two levels at once. The outgoing level never leaves the menu. Menu text and Bench card text are never on screen together. The light-mode caps are right, and the six caps are now six materials. One regression holds Orchid at 7 for polish: its Strip's no-key note is cut to "Nothi…" in Orchid's own layout. Everything else left is small:

- Back's incoming level is not clipped.
- Calm still flies the hand-off plate.
- The plate crosses the card's text as it lands.
- 34-key menus get over-wide caps and nine-row Strips.

## Scores

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 9 | 8.5 | 9.5 | 9 | 9 | 9 | 8.5 | **8.5** |
| Ember | 9.5 | 8.5 | 9.5 | 9.5 | 9 | 9 | 8.5 | **8.5** |
| Halo | 9 | 8.5 | 9 | 9 | 9 | 9 | 9 | **8.5** |
| Dynamic Capsule | 9 | 8.5 | 9 | 9 | 9 | 9 | 8.5 | **8.5** |
| Overdrive | 9.5 | 8.5 | 9.5 | 9 | 9 | 9 | 8.5 | **8.5** |
| Orchid | 9 | **7** | 9 | 9 | 8.5 | 9 | 8.5 | **7** |

| | Visual appeal | Polish | Cohesiveness | Motion | Cleanliness | Usability |
| --- | --- | --- | --- | --- | --- | --- |
| Bench run | 9 | 9 | 9 | 8.5 | | |
| Page | 9 | 8.5 | | | 9 | 9 |

Nothing is missing: every state, size, setting and Bench outcome in `BRIEF.md` is drawn in both layouts in every theme. No clutter came back. There are still no kind icons, kind colours, footers, trigger text or ghost keys. The only colours are each theme's one accent, on the pressed key, and the warn colour on a note.

Contact sheets in `shots/`:

- `review-r3-motion-levels.jpg`: Halo's submenu at 1× and 0.25×, and Back in Monolith, the Capsule and Overdrive at 1×, with the remaining flaws outlined.
- `review-r3-handoff.jpg`: the Ember hand-off at 1× and 0.25×, Halo's at 1×, and Ember in Calm.
- `review-r3-caps-list.jpg`, `review-r3-caps-strip.jpg`, `review-r3-caps-variants.jpg`: every theme's caps, dark and light, at rest and pressed, in both layouts, and a palette variant.
- `review-r3-flaws.jpg`: the numbered flaws below.
- `review-r3-390.jpg`: the page at 390 pt.

## Round 2 fixes: what landed

| Round 2 fix | Status | Seen |
| --- | --- | --- |
| Submenu levels overprinting (flaw 1) | **Landed** | The old level fades over 0–30% and the new one starts at 30%. The probe found no frame with both levels drawn, in any theme or layout, at 1× or 0.25×. Overdrive's new level is hidden by its wipe, not by opacity, and the films confirm it. |
| Outgoing level spilling outside the surface (flaw 2) | **Landed** | The ghost is clipped to the new outline in every film. **New, smaller:** on Back the *incoming* level is not clipped. The 10-key root's last row draws over the bottom edge of the still-growing surface: Monolith at 72–105 ms, the Capsule at 86–102 ms, Overdrive at 121 ms and Halo for one frame at 1×, and longer at 0.25× (flaw 2). |
| Bench card text over the closing menu (flaw 3) | **Landed** | Menu text is gone by 215–252 ms and card text arrives at 281–293 ms in all six themes. The probe found no overlap at either speed, in Lively or Calm. |
| Monolith light caps and band | **Landed** | White caps with an ink edge at rest. The pressed cap turns obsidian. The band is an 8% tint, and in the Strip it covers only the head. |
| Overdrive light caps | **Landed** | A visible ink-tinted chip face, and a dark pressed chip on the filled wedge. |
| Overdrive Strip rows and wedge gap | **Partly** | 10 keys are 5 + 5, and the wedge fills its column. At 34 keys the Strip is still nine rows of four with a last row of two (flaw 7). |
| Overdrive 34-key chip fill | **Landed** | Unfocused chips keep only their top and foot lines. |
| Separate the round caps | **Landed** | Halo: a squircle with a two-accent ring. Capsule: a glass dome with an accent edge. Orchid: a lilac disc in Space Grotesk. They no longer look alike. |
| Equal cap widths per level | **Landed, except Overdrive** | Labels form one column in five themes. Overdrive's 10 pt chip padding overflows the measured width, so F1's label sits 4–5 pt right (flaw 5). Side effect: at 34 keys every cap takes Num 1's 50–55 pt (flaw 7). |
| Centred waiting Strip under the bar | **Landed** | Waiting and help are both centred on the desk's middle (720 of 1440). The path now slides 270 pt as help widens, which contradicts the page's "the path never moves". |
| Ember Strip note jumping 9 pt | **Landed** | The path stays on the first row's line with or without the note. |
| Ember Strip head gap | **Partly** | It is down to about 40 pt, from a 108 pt minimum head (flaw 6). |
| Bench Strip names | **Landed** | No name or mode word is cut in any of the six strips. |
| Notch card: Monolith band, Orchid foot line | **Landed** | Both are present. |
| Plate crossing the `Launch` word | **Partly** | The mode word now waits for the plate. The plate still slides across the Bench name in Ember and across the title in Halo before it lands (flaw 3). |
| Orchid: path island sized to text, hint inside it | **Landed, with a regression** | Sized and tidy, but the no-key note now lives in a 37 pt box and is cut to "Nothi…" (flaw 1). |
| Capsule two-row Strip radius 22 | **Landed** | |
| Motion copy matching the page | **Partly** | The overlap and hand-off claims are now true. "The path never moves", "nothing spills past the menu" and "Calm is fades only" are not quite. |
| Phone: Strip cards at full size in a scrolling well | **Landed** | The page's `scrollWidth` is 390. A centred waiting Strip first shows empty wallpaper, with the chip cut at the right edge (flaw 8). |
| Nav clipped at 1440 | **Landed** | The nav ends at 962 pt with no overflow. |

## Key caps: the verdict

**Yes, in all six themes.** This is now the right amount of key cap: a top face, a solid edge a hair narrower than the face, and a press that travels it. Each is drawn in its theme's material, and none brings clutter back.

- **Ember** is still the reference. Forged -14° segments with a warm foot, an amber glow when pressed, and sandy caps with a warm lip in light.
- **Monolith** is fixed in light. Quiet white caps with an ink edge, and the pressed cap turns obsidian, the way the light bar marks the current Workspace. In dark the obsidian caps are excellent, and the pressed cap inverts to the brightest key.
- **Overdrive** is fixed in light. Tan chips with a 3 pt foot inside the slant, and the press fills the wedge with a dark chip on it. It is the most "pit board" thing on either page.
- **Halo** is distinct now: a squircle with a two-accent ring and a flat face, which fills with the gradient when pressed. Its edge (second accent at 40% over black) is hard to see at 1×, so it reads a little like an outlined tag.
- **Dynamic Capsule:** glass domes with an accent edge, and the last-used ring glows. In dark the specular half is faint, so the cap reads more as a disc than a key.
- **Orchid:** lilac discs with Space Grotesk figures, and in the Strip the whole island fills when pressed. In light the face and lip are too pale, so the caps read as faint dots.

## Per theme

### Monolith: min 8.5

Right in both appearances now.

- **Back** (flaw 2): clip the incoming level to the animating surface. Register `--lm-vis` and `--lm-visw` with `@property` (`<length>`) and transition them on `.lm`. Then `.lm-body { clip-path: inset(0 calc(var(--lm-w) - var(--lm-visw)) calc(var(--lm-h) - var(--lm-vis)) 0 round var(--lm-r)); }`, so the surface and its clip move together.
- **Strip head:** drop the 108 pt minimum. Size the head to the path plus 14 pt, and widen it only while a note shows.
- **34 keys:** size caps per List column or per Strip row, not per level, so one Num 1 doesn't make 30 letter caps 50 pt wide. Or show `N1` in the menu.
- **Copy:** say "the path never jumps", or keep the path fixed for centred Strips.

### Ember: min 8.5

The best caps, and the hand-off is finally clean.

- **Plate over the name** (flaw 3): hold `.bn-name` with the mode word until `data-hand="landed"`. Or end the arc from above the ear, so the plate drops onto it instead of sweeping across `WRITING` (346–396 ms at 1×).
- **Calm and reduced motion** (flaw 4): `fly()` runs unless motion is Off. In Calm, skip it and fade the plate in on its ear over 120 ms.
- **34 keys:** nine rows of four. With per-column caps, five keys fit, giving seven rows (5,5,5,5,5,5,4).
- **Head gap:** about 40 pt (see Monolith).

### Halo: min 8.5

The overprint is gone. Fade, a short beat, then the new level. The rim arc still sweeps in on open.

- **Caps:** raise the edge to `color-mix(in srgb, var(--p-accent2) 60%, #000)` in dark (55% over `#fff` in light), so it reads as an edge.
- **Back:** the incoming level is unclipped for one frame at 1× (see Monolith).
- **Hand-off:** the plate lands across the card's title (334 ms); same fix as Ember.

### Dynamic Capsule: min 8.5

Its own theme now: domes, a springy pill, the glowing last-used ring.

- **Back on the spring:** all ten rows sit outside the growing surface at 0.25×, and D Dev crosses the edge at 86–102 ms at 1×. Clip as for Monolith.
- **Dark caps:** lift the specular top to 34% white and drop the lower half to 4%, so the dome reads as a curve.
- **Head gap:** about 45 pt (see Monolith).

### Overdrive: min 8.5

Light mode fixed, and 10 keys are 5 + 5. The List and the slanted wipe remain the best on the page.

- **Cap widths** (flaw 5): `capWidth()` assumes 5 pt padding, but the chip has 10 pt. Pass the theme's padding in, or give the chip `width: max(30px, var(--capw-level)); padding: 0; justify-content: center`.
- **34-key Strip:** nine rows of four. Fix the cap widths, then share the remainder evenly.
- **Empty board:** the level wipe starts −105 pt off the edge (`--lm-sl`), so after the old level's 50 ms fade the board is empty for another ~50 ms (Back: 54–104 ms at 1×). Start level wipes at the edge, and keep the overshoot for the open.

### Orchid: min 7

Lovely islands, scrim and lilac. One regression.

- **No-key note clipped** (flaw 1): it is cut in Orchid's own layout, live and in the state sheet, in dark and in light. `.lm-say` is placed with `left: 22px; right: 8px` inside a head that is now only as wide as "Leader", so 71 pt of text gets 37 pt. Give it `right: auto; width: max-content` under the path island (the Strip already grows to 62 pt for it), or put the note inside the path island after "Leader", the way the waiting hint is. This alone caps Orchid's polish at 7.
- **Light caps:** use a 26% face and a 45% lip, so the caps don't read as faint dots on white islands.
- **34-key Strip:** nine rows of four (see Ember).

## Bench run

The six notch cards are crafted and keep every shipped timing:

- Monolith's obsidian band and inverted chip
- Ember's hatched fuse and amber block
- Halo's rim trace
- the Capsule's glowing disc well
- Overdrive's slanted cells
- Orchid's lilac foot and pill

Names now show whole.

- **Calm and reduced motion:** the plate still flies. Fly only in Lively.
- **Plate path:** it crosses the card's text before it lands (see Ember).
- **Nit:** the black shape shows empty for ~40 ms before its text. Tie the text's delay to when the menu actually ends (215 ms in Ember, 252 ms in Halo) rather than a fixed 0.36 × grow.

## Page

- **At 390 pt:** a centred waiting Strip card opens on empty wallpaper with the chip cut at the right edge. Scroll each well to centre its menu on first draw, or draw sheet Strips with `data-anchor="start"`.
- **Copy:** make "the path never moves", "nothing spills past the menu" and "Calm is fades only" true, or reword them.
- **`menu.css` line 175:** delete the stale round 2 comment above the new one.

## Motion, as watched

- **Open:** each theme still arrives from its edge or bar. Halo's arc, the Capsule's spring and Overdrive's wipe are the standouts.
- **Help reveal:** smooth, done by about 200 ms, with no jump in size. A centred Strip's path slides with its left edge.
- **Submenu and Back:** clean in every theme. Old level out by 30%, a 15–35 ms beat (about 50 ms in Overdrive), then the new level from the way you are going. The only flaw is the incoming level drawing past the growing edge on Back.
- **Press and close:** the cap travels its edge, flashes and closes within 340 ms.
- **Hand-off:** clean at both speeds. The plate's last 50 ms crosses card text.
- **Feedback:** the no-key nudge is quiet and the report glides in. In Calm there is no shake.
- **Calm, Off and reduced motion:** reduced motion maps to Calm. Calm opens with a 120 ms fade, swaps levels with an 84 ms fade, and has no rim arc and no shake. Off is instant. **Exception:** the hand-off plate flies in Calm.

## Ideas worth keeping

- Ember's forged caps, and Monolith's light-mode logic (a quiet cap at rest, obsidian when pressed): the two best cap answers on either page.
- Six cap materials from one recipe: face, an edge a hair narrower than the face, and a press that travels it.
- Old level out by 30%, then the new one, clipped to the new outline: no overprint, still directional.
- Holding the Bench card's text until the menu has gone, and the plate flying from the key into the notch.
- Overdrive's no-key note riding the wedge as a pit-board message.
- Orchid's scrim behind rimless islands.
- Two layouts with Match theme as the default, and a waiting chip that widens into help.

## Fix before this is built

1. **Orchid's clipped no-key note** in its own Strip (flaw 1). It is a regression, and it caps the theme at 7.
2. **Clip the incoming level on Back** to the animating surface (flaw 2). One `@property` change covers all themes.
3. **Calm and reduced motion: don't fly the plate** (flaw 4). Fade it in place.
4. **Cap widths per column, not per level, and Overdrive's padding in `capWidth()`** (flaws 5 and 7). This also brings the 34-key Strips back to seven rows.
5. **Small polish:** keep the plate off the card's text, trim the Strip head's 108 pt minimum, centre the 390 pt Strip wells, and make the motion copy match.
