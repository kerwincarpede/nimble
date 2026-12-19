# Notes: self-review (Claude Opus 5.5)

Rendered with headless Chrome at 1440 px (`shots/w1440-page-*.png`) and at a true 390 px through `shots/phone.html` (`shots/phone-390-*.png`); at 390 px the document's scrollWidth is 390. Real-size contact sheets of every theme, dark and light, List and Strip, every overlay state: `shots/sheet-<theme>.png` (regenerate with `shots/sheet.html?t=<theme>`). No console errors.

## Round 3: what changed, and how it was checked

Review round 2 scored 8 overall (Overdrive 7.5). Two round 1 fixes had not landed, so this round every motion fix was **filmed**, not reasoned about: frames captured with their real timestamps at 1× and at 0.25×.

1. **Overlaps.**
   - Submenu and Back: the outgoing level is clipped to the menu's new outline (`clip-path` from `--lm-w`, `--lm-visw`, `--lm-h`, `--lm-vis`), fades over the first 30% of the move, and the new level starts only then. Filmed: `shots/r3-motion-halo-submenu-0.25x.png` (old level fades inside the outline, a beat of empty surface, then the new level; no frame shows both) and `shots/r3-motion-monolith-back-1x.png`.
   - Hand-off: the cause was a bug. Measuring the plate's resting place switched the card's transition off for one frame, which snapped its text visible at once. The plate is now measured on the closed card before it opens, the card's text is held until about 270 ms (after the menu has gone, about 245 ms), and the mode word appears when the plate lands at 440 ms. Filmed at 1×: `shots/r3-motion-ember-handoff-1x.png` (12, 66, 115, 180, 248 ms…: menu, then menu fading with the black shape growing, then card text alone).
   - The page's motion copy, the spec table and the hand-off timeline now describe exactly this.
2. **Light-mode caps.** Monolith light: white caps with a 26% ink edge at rest; the pressed cap turns obsidian, as the light bar shows the current Workspace; the band is an 8% ink tint, and in the Strip it covers only the head row. Overdrive light: an ink-tinted chip face (`color-mix(ink 12%, segment)`).
3. **Overdrive's Strip.** 10 keys are two rows of five. The no-key note rides the wedge itself in the warn colour (a pit-board message), so no column is reserved beside it; the wedge fills its column, so there is no gap before the first key. Past 12 keys the List's and Strip's chips lose their fill.
4. **Round caps.** Halo: a squircle with a flat face and a 1 pt ring in the rim's two accents. Capsule: a round glass dome with a specular top half and a 45% accent edge. Orchid: a lilac circle with Space Grotesk figures. The edge is solid and a hair narrower than the face, so it reads as an edge, not a drop shadow (`shots/r3-round-caps.png`). Ember keeps its soft foot.
5. **Polish.** Every cap in a level takes the widest key's width (`F1`, `Num 1`), so labels stay in one column. A centred Strip waits centred under the bar and widens both ways; from a left or right spot it keeps that edge. The Bench strip frames show the whole name (`WRITING Launch`). On a phone the Strip cards show at full size in a well that scrolls sideways. The nav no longer clips at 1440 px. Under the notch, Monolith's Bench card has its obsidian head band and Orchid's a lilac foot line. Orchid's path island is sized to its text, the waiting hint sits inside it, and a one-row strip grows to hold the note. The Capsule's two-row strip uses a 22 pt radius.

## Scores

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 |
| Ember | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 |
| Halo | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 | 9.5 |
| Dynamic Capsule | 9 | 9.5 | 9 | 9.5 | 9.5 | 9.5 | 9.5 |
| Overdrive | 9.5 | 9.5 | 9.5 | 9 | 9.5 | 9.5 | 9.5 |
| Orchid | 9.5 | 9 | 9.5 | 9 | 9.5 | 9.5 | 9.5 |
| Bench run | 9.5 | 9.5 | 9.5 | — | — | — | 9.5 |
| Page | 9.5 | 9.5 | — | — | 9.5 | 9.5 | — |

## Remaining weaknesses

- **The submenu change has a beat of empty surface** (about 30% of the move, 50–65 ms at 1×) between the old level leaving and the new one arriving. That is the price of never drawing both; it reads as a cut, not a flash.
- **The Capsule** is still the least distinctive theme at thumbnail size, though its glass dome caps, glow and last-used ring set it apart at real size.
- **Orchid's note** sits under the path island, so a one-row Orchid strip grows 18 pt while a note shows.
- **Overdrive's no-key note** replaces the leader's name on the wedge until the next key; the path stays beside it.
- Strip geometry is measured once the web fonts load; if a font fails, the first draw can wrap differently until the page redraws.
- **Screen** cannot be shown on a one-display desktop; the control says where the menu would open.
