# Workspace bar themes

The design reference for Workspace bar themes ([#371](https://github.com/kerwincarpede/nimble/issues/371), [#372](https://github.com/kerwincarpede/nimble/issues/372)). A theme is the complete look of the bar: the bar on the top, bottom, left and right edges, on notched and notchless displays, all seven panels and every state, and wallpapers made for it.

- `BRIEF.md`: what a theme must include, the sample data and the deliverable.
- `PANELS.md`: everything the bar and its panels show today. **Nothing in it may be lost.** Implementation PRs tick it off item by item.
- `RATING.md`: how Fable scored the prototypes.
- `codex/`, `gemini/`, `opus/`: one interactive prototype per designer. Open `index.html` in a browser. Each page opens with its "AI usage, rethought" section, then one section per theme: a live desktop with Display, Edge and Wallpaper controls, real-size close-ups of every edge, a panel sheet, a states sheet and a spec of tokens.
- `overdrive/`: the Overdrive prototype, drawn from the app's own markup and the theme's CSS, with each review round's scores and fixes.
- `review-r1.md` and `review-r1.json` in each designer folder: Fable's scores, the missing `PANELS.md` items and the fixes it asked for.

## Themes

Each theme has an id, which is its section on the designer's page (for example `gemini/index.html#gemini-monolith`).

| Theme | Id | Style | Grew from | Fable round 1, lowest |
| --- | --- | --- | --- | --- |
| Monolith | `gemini-monolith` | Minimal | Nimble | 6.5 |
| Ember | `opus-ember` | Riced | Strip | 7 |
| Folio | `codex-folio` | Minimal | Strip | 8.5 |
| Porcelain | `codex-porcelain` | Minimal | Card | 7 |
| Solstice | `codex-solstice` | Riced | Pill | 7 |
| Transit | `codex-transit` | Riced | Rail | 8.5 |
| Vellum | `gemini-vellum` | Minimal | Card | 7 |
| HyprGlass Aurora | `gemini-hyprglass-aurora` | Riced | Islands | 7 |
| Dynamic Capsule | `gemini-dynamic-capsule` | Riced | Pill | 6.5 |
| Bead | `opus-bead` | Minimal | Pill | 7 |
| Pebbles | `opus-pebbles` | Minimal | Islands | 7 |
| Tide | `opus-tide` | Riced | Card | 7 |

Orchid was designed later, in its own folder with one page:

| Theme | Folder | Style | Grew from | Fable round 3, lowest |
| --- | --- | --- | --- | --- |
| Orchid | `orchid/` | Riced | Islands · Riced (`../workspace-bar-styles/opus/`, `opus-islands-riced`) | 9.5 |

Orchid's page draws the app's own markup and CSS, copied into `orchid/data.js` and `orchid/bar.css`. Change the theme in `src/nimble/src/bar/`, not there.

#371 builds Monolith and Ember with the theme engine; #372 builds the other ten in pairs.

## Status

The design rounds stopped on 14 December 2026, after one scored round:

- **Codex**: a second round fixed every round 1 point, including the overlapping states and the AI capsule. Fable has not scored it.
- **Gemini**: a second round was stopped partway. The page renders, with some round 1 fixes in (the `+2` AI overflow, the notch tab policy) and others not.
- **Opus**: round 1 as scored.

Most round 1 scores are capped at 7 because `PANELS.md` items were missing. **The review files are part of the reference**: an implementation builds the prototype's look, adds every `PANELS.md` item the review lists as missing, and fixes the defects the review names (for example Opus's off-centre notch Bench and Monolith's Overview opening off screen from the notch tab).

## AI usage design

#371 builds the "AI usage, rethought" design with the highest lowest score in the final review. With these reviews that is **Codex's** (lowest 8.5; Gemini's and Opus's are 7), at `codex/index.html`.

## Earlier round

`../workspace-bar-styles/` holds the bar styles round the themes grew from: 36 bar designs across the six layouts, scored over three rounds.
