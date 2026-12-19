# Themed Leader menus (Claude Opus 5.5)

Open `index.html` in a browser. The page has a layout matrix, the motion story, then one section per theme (`#opus-monolith`, `#opus-ember`, `#opus-halo`, `#opus-capsule`, `#opus-overdrive`, `#opus-orchid`), each with a live desktop, a state sheet, the Bench run and a spec. The top bar holds Motion (Lively, Calm, Off), a 0.25× slow-motion toggle and the key text platform (macOS or Windows and Linux).

## The idea

The Leader menu opens on every leader keypress, so it should be the quietest thing on screen and still look like it came out of the bar you chose. Each menu shows a key cap and a short label, nothing else; a submenu adds one chevron. The caps have a little depth (a top face over a 2 pt lip, a press that travels the lip), drawn in each theme's material. Each theme brings its material (Monolith's smoked glass and obsidian keys, Ember's forged -14° segments, Halo's rimlit island, the Dynamic Capsule's crystal, Overdrive's pit board, Orchid's pastel islands) and spends its one accent on the key you press. Two layouts replace today's four. The Bench run that drops from the notch is restyled per theme, and when a Leader key launches a Bench, the Bench's plate flies from the key into the card growing out of the notch.

## Layouts

| New layout | Replaces | Why |
| --- | --- | --- |
| **List** | Glass list, Key grid | A column you read top to bottom is the fastest way to find a label. Past 12 keys it flows into a second and then a third column instead of scrolling (36 keys at 12 rows; more keys make the three columns taller). Key grid's keyboard map is useful when you are assigning keys, so it belongs in Nimble's editor, not on every keypress. |
| **Strip** | Dock, Ring | One band of key and label pairs that comes out of the bar, for a menu placed at the top or bottom. Its rows are balanced, up to 980 pt wide: the fewest rows that fit, with the keys shared evenly between them (10 keys are two rows of five in every theme; 34 keys share the rows evenly). Waiting, it is only as wide as its one line: centred under the bar when placed at a centre spot (it then widens both ways), or held at its edge from a left or right spot. Below 560 pt Match theme falls back to the List, and a Strip chosen on purpose narrows to fit. The Ring is dropped: keys round a circle make your eye hunt, and its small tier hid the labels. |

`Style` shrinks to **Match theme** (the new default), **List** and **Strip**. Match theme picks the layout that suits the theme:

| Theme | Match theme picks | Because |
| --- | --- | --- |
| Monolith | List | The minimal theme's most readable shape. |
| Ember | Strip | Its bar is a strip of slanted segments. |
| Halo | List | A glass island with a rim, like its centred bar. |
| Dynamic Capsule | Strip | The bar's pill grows into a longer pill. |
| Overdrive | List | A pit board: rows and one sliding wedge. |
| Orchid | Strip | A row of islands with nothing behind them, like its bar. |

Both layouts exist in every theme and are drawn in each theme's state sheet at every size (empty, 3, 10 and 34 keys).

### What was cut, and why

Following the owner's direction, everything that does not help you pick the next key is gone: action kind icons and colours (the label already says "Launch Writing"), trigger text, the footer and its hints (Esc always closes; the back key shows only in a submenu, as a key in the path), ghost keys, the Ring, and the help timer. What stays: the path as the only heading, one line while waiting ("Press a key, or ? for options."), a key and a label per row, the submenu chevron, and one short note beside the path when a key has nothing on it.

## Key caps

Every cap is a top face over a solid 2 pt edge, drawn a hair narrower than the face so it reads as an edge, not a shadow. The press travels the edge (60 ms) and the face takes the theme's fire. Every cap in a level is as wide as its widest key (`F1`, `Num 1`), so labels keep one column.

| Theme | Cap |
| --- | --- |
| Monolith | Square (4 pt). Dark: an obsidian face with a black edge; the pressed cap inverts to ink. Light: a white face with a 26% ink edge; the pressed cap turns obsidian, as the light bar shows the current Workspace. |
| Ember | A -14° segment with a warmer top and a dark foot; the pressed cap glows amber. |
| Halo | A squircle (7 pt) with a flat 10% ink face, a 1 pt ring in the rim's two accents and an edge in the second accent; the pressed cap fills with the gradient. |
| Dynamic Capsule | A round glass dome: a specular top half, an accent-tinted face and a 45% accent edge. The last key you used keeps the glowing Workspace ring; the pressed cap becomes the glowing disc. |
| Overdrive | A slanted chip whose 3 pt edge is drawn inside the slant (a visible ink-tinted face in light); the press travels 2 pt and the wedge fills. Past 12 keys the chips lose their fill and keep only their top and foot lines. |
| Orchid | A round lilac cap with a deeper lilac lip and Space Grotesk figures; the pressed cap (in the Strip, its whole island) fills solid. |

## Settings

| Setting | Now |
| --- | --- |
| Style | Match theme (new default), List, Strip. |
| Place | Unchanged: nine spots and Pointer. At the top the menu comes out of the bar; at an edge it comes from that edge; at the pointer it grows from the pointer. |
| Screen | Unchanged (with the pointer, or the main display). |
| See-through 0–80 | Unchanged formula (`alpha = (100 - see) / 100`). Blur becomes `max(theme blur, see × 0.3 px)`, so opaque themes stay legible at 80. Starts at the theme's value. Orchid's Strip has no slab, so it applies to each island. |
| Roundness 0–28 | Unchanged; keys follow it (`cap radius = roundness × .45`, capped by the theme's key shape). Starts at the theme's value. |
| Motion | Unchanged: Lively, Calm, Off; reduced motion plays Lively as Calm. |

Fields Nimble lacks today: `MenuSettings.style` gains `"theme"` and loses `"keyGrid"`, `"dock"` and `"ring"` (map them to List, Strip and Strip on load); `seeThrough` and `roundness` need a "follow the theme" value (`null`); `ThemeDefinition` gains a `leader` block (style, roundness, see-through, key shape, motion); the overlay window needs the bar's theme id, palette and appearance with each activation; and a hand-off event from the overlay to the bar window carrying the fired key's screen rect and the Bench id.

## Motion

- **Usable on the first frame.** Keys are live before anything moves; a key pressed during the open fires at once. Only transform, opacity, clip-path and the surface's height animate.
- **Arrive from somewhere.** Each theme's open (table below) starts from the placement edge, the bar, or the pointer.
- **The path never moves.** Waiting, the menu is the path and one line; help unrolls the surface below it (no jump in size or position). Submenus glide the surface to the new length.
- **Directional levels, never overprinted.** Into a submenu, the old keys fade 6 pt the other way over the first 30% of the move, clipped to the menu's new outline so nothing spills; only then do the new ones arrive, 10 pt from the way you are going. Back reverses it, and the key you came from glows once (420 ms) so you keep your place. The new crumb slides in.
- **Press, flash, close.** The cap travels its lip (50–60 ms), flashes in the theme's fire (80–90 ms), and the menu closes (120–160 ms). Nimble should send the run on the key's frame rather than after `FLASH_MS`. A note left from an earlier key clears the moment you press a valid one.
- **Quiet feedback.** No key: a nudge of three decaying swings under 5 pt and a note beside the path. A report glides the surface to its height with a warn dot and no shake.
- **Calm** is fades only: 120 ms open, 100 ms close, no stagger, no shake; the breadcrumb and the note fade in place. **Off** is instant. Reduced motion maps Lively to Calm.
- **Longest move: 320 ms**, the bright arc swinging 240° round Halo's rim to rest at the top left, a deliberate one-off as the menu appears. Every theme's last key settles by 340 ms. The Bench keeps its shipped 360 ms grow.

| Theme | Open | Keys | Submenu | Press + flash | Close | Character |
| --- | --- | --- | --- | --- | --- | --- |
| Monolith | 200 ms `cubic-bezier(.2,.8,.2,1)` | 160 ms, 12 ms apart | 180 ms | 60 + 80 ms | 130 ms | Drops 6 pt, no overshoot |
| Ember | 180 ms `cubic-bezier(.2,.9,.15,1)` | 180 ms, 18 ms apart | 170 ms | 60 + 80 ms | 120 ms | Keys slide out along the row; snaps |
| Halo | 300 ms `cubic-bezier(.22,1,.36,1)` | 220 ms, 14 ms apart | 220 ms | 60 + 80 ms | 150 ms | Scales from .96; a bright arc swings 240° round the rim in 320 ms |
| Dynamic Capsule | 300 ms `cubic-bezier(.34,1.4,.64,1)` for a one-row pill, `cubic-bezier(.3,1.2,.5,1)` for a taller slab | 220 ms, 16 ms apart | 200 ms | 60 + 80 ms | 160 ms | Grows out of the pill on the bar's spring |
| Overdrive | 165 ms `cubic-bezier(.5,0,.1,1)` | with the wipe | 165 ms | 50 + 90 ms | 120 ms | Wipes on the -17° slant; the wedge slides 165 ms |
| Orchid | 260 ms `cubic-bezier(.3,1.3,.5,1)` | 220 ms, 20 ms apart | 220 ms | 60 + 80 ms | 160 ms | Islands spread from the middle, gather on close |

## Per theme

- **Monolith.** Smoked glass (blur 28) with a 17% ink edge, and a band behind the path (obsidian in dark, an 8% ink tint in light): across the top of the List, behind the head row of the Strip. Square caps (see Key caps); square 4 pt rows. Bench: an obsidian head band and an inverted ink ratio chip.
- **Ember.** One opaque warm block with the bar's amber hairline along its foot; a slanted amber tab leads the path in uppercase mono. Caps are -14° segments; the pressed cap glows amber. Bench: warm black, slanted plate, a hatched fuse along the foot, the ratio on a glowing slanted amber block.
- **Halo.** The glass island with a 1.5 pt conic rim in the palette's two accents, strong enough to hold in light mode, and an accent glow. On open a bright arc swings round the rim and rests at the top left. Round filled caps; the pressed cap becomes the gradient pill. Bench: the card's own rim traces the progress; the ratio rides the gradient pill.
- **Dynamic Capsule.** Crystal with the bar's shine: a 16% white specular line, a 26% second-colour hairline, a specular sheen down the top half and a 24 pt accent halo. One row is a true pill. Glass dome caps; the key you used last keeps the glowing Workspace ring, so the accent shows on open. Bench: a glowing disc rides a 70 pt well; the ratio rides the glowing disc; an accent glow under the card.
- **Overdrive.** Square, opaque, one hairline. The leader's name rides the accent wedge at full height, then ⌫ and the path. In the List the note sits beside the path; in the Strip it replaces the name on the wedge, in the warn colour, as a pit-board message, and the wedge fills its column so no gap opens before the first key. Caps are slanted chips; one wedge slides to the key under the pointer and fills when you press. Bench: the band unrolls flat, a wedge plate, eight slanted cells, the ratio and Details on accent wedges.
- **Orchid.** The List is one plump island; the Strip is a row of islands over a soft 45% scrim with a 12 pt blur, so windows behind don't show through. The path island is sized to its text, and while waiting the hint sits inside the same island. Key islands have no rim (the path island keeps it), 6 pt gaps and equal widths per column. Round lilac caps; the pressed cap (in the Strip, its whole island) fills solid. Bench: round plate, a three-colour ring, a lilac foot line, the ratio on a filled lilac pill.

## Bench run

Every state `benchProgress.ts` and `NotchBenchProgress.tsx` handle is kept with its timings: running per item kind (app, command, URL, folder), switch (with its kick), rearrange ("Placing window…"), cancelling, cancelled, ready (dwell 1550 ms, reduced 1000 ms, then a 360 ms fold back), warnings (unplaced, unavailable, layout incomplete) and failure with detail (dwell 4200 ms, reduced 3200 ms, Details ↗), the fast clean run under 300 ms (no card, the notch rim flashes for 560 ms), and hover holding the card open (closing 360 ms after the pointer leaves). On a notchless display the card unrolls under the bar in the theme's material. Each theme changes the plate, the progress mark, type and motion; under a notch the card stays the camera's colour, as shipped.

Under a notch the card is the camera's black in both appearances, so it always takes the dark palette; each theme's mark is the ratio chip drawn as that theme's current-Workspace marker (inverted ink, amber segment, gradient pill, glowing disc, accent wedge, lilac pill). The left ear takes two thirds of the spare width, so the name and the mode both show.

**The hand-off.** Pressing a Bench key sends the run at 0 ms. The cap travels its lip (0–60 ms) and flashes (60–140 ms); the menu leaves upward toward the bar in about 100 ms (140–245 ms). From 140 ms the card's black shape grows from the notch (360 ms), but its text is held until about 270 ms, after the menu has gone. The Bench's plate arcs from the key to where the card's left ear will rest (measured on the closed card, before it grows) and lands at 440 ms; the mode word appears as it lands. Menu text and card text are never on screen together (filmed at 1× and 0.25×).

## Coverage

| Current state, setting or Bench state | Where on the page (each theme section) |
| --- | --- |
| Waiting: "Press a key, or ? for options." | State sheet · Waiting; live desktop, Help: After 2 s |
| Help showing: key cap (macOS, Windows/Linux), label, submenu mark | State sheet · Help showing, Help, Windows and Linux; top bar key text |
| Action kinds | Left out on purpose (see above); the 10-key menu has one of each so the labels show it |
| Submenu, breadcrumbs, Back (⌫) | State sheet · Submenu (both layouts); live D then R, ⌫; Replay · Submenu in, Back out |
| Firing and the hand-off | State sheet · Firing; Replay · Press and close, Hand-off to Bench; live W |
| Feedback: no key | State sheet · No key, No key before help; live Q; Replay · No key |
| Report: failed action, Esc to close | State sheet · Report; live D then X; Replay · Report |
| Empty, 3, 10, 34 keys | State sheet · Every layout at every size (both layouts) |
| Light and dark; a palette variant | State sheet · Appearance and settings; live Appearance and Palette |
| See-through 0 and 80; Roundness 0 and 28 | State sheet · Appearance and settings; live sliders |
| Style | Live Style (Match theme, List, Strip); layout matrix |
| Place (nine spots, Pointer), Screen | Live Place grid and Pointer (click the desktop to move the pointer); Screen says where the menu would open |
| Motion: Lively, Calm, Off, reduced motion, slow motion | Top bar; every Replay button |
| Bench: appear from the notch or under the bar | Bench run · MacBook / External |
| Bench: each item kind's progress | Bench strip · app, command, URL, folder |
| Bench: success fold-back; fast clean run | Bench run · Clean run, Fast (<300 ms) |
| Bench: switch, rearrange, cancelled, unplaced, unavailable, layout incomplete, failure | Bench run buttons and strip |
| Bench: hover to keep it, Details | Point at a finished card; Details on a problem |

## Files

`index.html`, `page.css` (the page), `desk.css` (bars and wallpapers), `menu.css` (the overlay: structure and six materials), `bench.css` (the Bench run), `data.js` (themes, motion, menus, Bench data), `palettes.js` (generated from `themes.ts` and `palettes.json`), `menu.js` (renderer and the live state machine, after `Overlay.tsx`), `bench.js` (renderer and simulator, after `benchProgress.ts`), `app.js` (page assembly and spec tables). `shots/` holds renders at 1440 px and 390 px; `shots/sheet.html?t=<theme>` is a real-size contact sheet of one theme.

## Open questions

1. Should Match theme also pick the placement (Strip at Top, List at Centre), so a theme change gives the intended first impression without touching Place?
2. With kinds gone, should a Bench key show its Bench's plate colour as a 6 pt dot? It would help tell Launch, Switch and Rearrange apart, at the cost of one colour.
3. The overlay is a separate window: is it acceptable for it to read the bar's theme and palette on each activation (one IPC read), or should the bar push it on change?
4. Should the run really be sent on the key's frame (dropping `FLASH_MS`)? It removes 140 ms of latency but means the overlay window must stay up for the close animation after the action starts.
5. The List stops at three columns and grows taller after 36 keys. Is that rare enough, or should a fourth column appear on wide displays?
