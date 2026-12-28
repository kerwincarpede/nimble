# Design language

How Nimble looks and moves: the mark, colour, type, shape and motion. The tokens live in `src/nimble/src/App.css`; this page says what they are for. For UI text, see [writing.md](writing.md).

## The idea

Nimble puts things where they belong, quickly. The interface is calm and neutral so your apps and keys stand out, and it moves only to answer something you did. The cheek lives in the mark, not in the copy: UI text stays plain.

## The mark

Three windows of a layout. Two have landed; the third, the **stray tile**, hangs tilted just above its dashed slot, almost in place. It says workspaces at a glance, and the tilt gives it attitude.

`src/app/NimbleMark.tsx` draws it.

- **Sizes.** At 40 px and above the mark shows the slot and window buttons. Below that it drops them and keeps the three shapes; it reads down to 12 px.
- **Theme.** In the app the mark takes the theme's tokens, so it follows light and dark on its own. Never give it fixed colours.
- **Keep the tilt.** The stray tile is always tilted at rest. Don't straighten it, recolour one window, add a fourth, or put the mark in a box of its own.

### The logo

The logo is the mark beside the wordmark **nimble**: lowercase Instrument Sans at weight 650, tracked in to `-0.035em`, set at 0.92 of the mark's height with a gap of 0.3 of it. The i is dotless (`ı`) and dotted with its own stray tile: a small accent square, tilted like the one in the mark. `src/app/NimbleLogo.tsx` draws it as one image named "Nimble", so screen readers never spell out the wordmark.

- The toolbar shows the logo with an 18 px mark; the first-run welcome shows it with a 64 px mark.
- Where the name is part of a sentence, write "Nimble" in plain text. The lowercase wordmark is only ever the logo.

### App icon

White and grey windows and a blue stray tile (`#8297ff`, the dark theme's accent) on a rounded black tile. The docs site uses the same tile for its logo and favicon. The macOS menu bar shows the small mark alone, in outline, as a template image; Windows and Linux show the app icon in the tray. The [icon README](../../src/nimble/src-tauri/icons/source/README.md) covers small sizes and how to regenerate.

## Colour

Colour is a role, not decoration. Each role has a token, redefined for dark mode; the dark theme is designed on its own, not inverted.

| Role | Tokens | Used for |
| --- | --- | --- |
| Neutrals (graphite) | `--bg`, `--chrome`, `--surface`, `--surface-2`, `--sunk`, `--line`, `--line-2`, `--ink`, `--ink-2`, `--ink-3` | Almost everything. Ink steps from primary text to hints. |
| Accent (periwinkle) | `--accent`, `--accent-hover`, `--accent-soft`, `--accent-edge`, `--focus` | The main action, selection, focus rings, and the mark's stray tile. |
| Signal (amber) | `--signal`, `--signal-2`, `--signal-ink`, `--signal-soft` | Leader keys and what belongs to them, and active states toggled by a key, such as keeping the display awake. Not a warning colour. |
| States | `--ok`, `--warn`, `--bad`, `--info`, each with `-soft` | Readiness and results. |
| Action kinds | `--ty-app`, `--ty-folder`, `--ty-url`, `--ty-cmd`, `--ty-launch`, `--ty-rearrange`, `--ty-menu`, `--ty-workspace` | What a leader key does, on the keyboard map and in the overlay. `--ty-workspace` marks Workspace and window keys on the Workspace shortcuts map. |
| Tints | `--t1`…`--t6` (`-bg`, `-fg`), `--c1`…`--c6` | `--t*`: an app's initials on a coloured tile. `--c*`: a Bench's colour plate. |
| Sample desktop | `--demo-*` | The desktop drawn in setup and **Change key style**. It looks the same in light and dark. Use these nowhere else. |

The Hyper mark blends accent into signal through OKLCH, the one place the two meet.

## Type

- **Instrument Sans** (`--ui`) for the interface, at 13.5 px with tabular figures.
- **IBM Plex Mono** (`--mono`) for anything you could type: keys, commands, paths, URLs, and small uppercase eyebrows.
- The Workspace bar uses **Geist** at 13 points with tabular figures and **Geist Mono** for keys, paths and section labels. Some themes differ: Ember and Overdrive use Geist Mono throughout, Overdrive at 12 points; Tide, Transit and Orchid use Geist for keys and labels too; Orchid sets figures and headings in **Space Grotesk**; Folio sets headings in **Newsreader**.
- Headings are short, semi-bold and slightly tight (`letter-spacing` around `-0.03em`).

## Shape

- Small radii that grow with the object: 5 px for tags and tiles, 6–7 px for keycaps, buttons and inputs, 8–11 px for plates, cards and floating bars, about 22% of the side for the app icon.
- **Keycaps are the recurring object** (`.kc`): a raised top with a hard bottom edge (`--key-edge`) that sinks when pressed. Anything you press to trigger something can borrow that feel.
- Depth comes from one soft shadow (`--lift`) or a floating one (`--pop`), never stacked borders.

## Motion

Motion answers something you did, then stops. At rest, nothing moves.

- **Tokens.** `--ease` for most moves; `--snap`, which overshoots, for things settling into place; durations `--d1` (120 ms) for presses and hovers, `--d2` (180 ms) for colour, `--d3` (260 ms) for views and panels arriving.
- **Small and quick.** Prefer transform and opacity. Keep a move under 300 ms unless it is a deliberate moment, such as the mark shuffling.
- **Reduced motion.** Under `prefers-reduced-motion`, `App.css` turns animations and transitions off everywhere; feature stylesheets set `transition: none` on what they animate. Write the query as `@media (prefers-reduced-motion: reduce)`, never nested in another rule, and ask `reducedMotion()` in code: on macOS, Nimble passes on the system setting itself and switches those rules (`src/app/motion.ts`).

### How the Workspace bar moves

The bar's motion comes from its theme, not the app tokens. Each shipped theme has a motion profile, named by its look's `effects` and kept in `src/nimble/src/bar/effects/<profile>.css`, with the Workspace switch, the same for every theme, in `src/nimble/src/bar/barMotion.ts`. Users pick a theme; they don't tune its motion. `src/nimble/src/bar/motion.css` holds what every profile shares, and `src/nimble/src/bar/themes/` what only one theme does.

**Monolith** (`nimble`, drop and glide) moves as follows.

- **Opening.** When the bar appears, capsules drop in one after another. A tab round the camera unrolls from the top edge.
- **Hover and press.** A capsule settles half a point under the pointer; a pressed reading or Workspace shrinks slightly and springs back.
- **Switching.** On a Mac with a notch and the bar at the bottom or a side, the Workspaces sit in a tab round the camera. After a switch, a light runs along that tab the way it went.
- **Panels.** A panel grows from the capsule that holds its reading. A panel that replaces another moves across from it, and a closing panel shrinks back into its capsule before the window lets it go.

The other themes:

- **Ember** and **Folio** (`quiet`). The bar fades in over 120 ms and nothing moves. A reading's backing fades up on hover. No bounce anywhere.
- **Tide** (`rise`). The card rises 10 pt from its edge as it fades in. A reading lifts a point on hover.
- **Orchid** (`spread`). The middle island appears, then the side islands spread out from it with a small overshoot; round a notch, where there is no middle island, the sides spread at once. An island lifts a point on hover.
- **Halo** (`morph`). The island drops in 8 pt as it fades in; at a camera, its black housing grows out from the camera. Panels grow out of the island, and a Workspace switch turns the rim once.
- **Dynamic Capsule** (`morph`). The pill drops in with a small overshoot; round a notch, it opens out from its centre. Panels grow out of the pill.
- **Overdrive** (`snap`). The band wipes in on the wedge's slant. Panels unroll away from the bar without a fade.
- **Transit** (`slide`). The band slides in from its screen edge, then its groups fade in and the stations arrive one after another. A reading's backing fades up on hover.

Whatever the theme:

- **Switching Workspaces.** The new Workspace's slot is highlighted in full on the first frame, so the bar never trails the windows. Apart from Monolith's light and Halo's rim, only the old highlight moves: it fades out over 80 ms. A switch within 300 ms of the last one has no motion at all.
- **Bench progress.** The card takes the theme's colours. It unfolds from the camera or the bar's edge and folds back into it, with no overshoot. Its text fades in after the shape starts growing and fades out first. Orchid's is two islands that unfold 40 ms apart.
- **Layout changes.** The notice takes the theme's colours and grows out of the notch extension or the bar as one shape, with no overshoot. When it is wider than the extension, both grow together from the screen edge. On a bar, **Drop** and **All layouts** hang only where the bar is wide enough to hold them; anywhere else, and always with Orchid and Tide, they float 6 points clear as a card. On a bottom bar it opens upwards. **All layouts** is always one row. In **Drop** and **In the bar**, three tiny windows move from the old layout to the new one. Another change while it is open updates it in place and restarts its wait.
- Movement uses only transform, opacity and clip-path, with three exceptions: the Bench progress card also widens, Halo's island is redrawn at each size as its panel opens and closes, and meters and rings change length with their reading. Colours may fade. Nothing moves at rest. Under Reduce motion every bar animation and transition is instant, for every theme.

### How the mark moves

| When | What it does |
| --- | --- |
| Nimble's window first opens, and on the first-run welcome | **Shuffles**: the stray tile straightens, the three windows step through two other layouts, then come home and the tile pops back to its tilt (2.2 s). |
| A Bench launch or rearrange finishes, wherever it started | The toolbar mark shuffles again: the windows are where they belong. |
| You hover it | The stray tile leans toward its slot and thinks better of it. The wordmark's tittle leans with it. |

The logo's tittle straightens and tilts back with the mark. The mark never animates on a timer.

### Poses, while Nimble waits

The update dialog is the one place the mark loops, and only while Nimble is waiting on something. Each state has a pose (`pose` on `NimbleMark`), drawn at 44 px so the slot shows:

| State | Pose | What it does |
| --- | --- | --- |
| Checking for updates | `peek` | The stray tile rocks on its corner, looking around. |
| An update is available | `float` | The tile hovers above its slot, about to drop in. |
| Installing | `swap` | The old tile is flicked away and a fresh one drops into place, over and over. The slot fills from the bottom with the download's progress (`fill`), or stays empty when the size is unknown. |
| Up to date | `home` | The tile settles into its slot and stays: the only time it sits straight. |
| Something went wrong | none | A warning icon instead; the mark doesn't joke about failures. |

