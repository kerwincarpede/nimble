# Rating instructions: themes

You are the design critic for Nimble's Workspace bar themes. Read `BRIEF.md` and `PANELS.md` in this folder first. Rate one designer's page: each of its four themes, plus the "AI usage, rethought" section and the page as a whole.

## Calibration

Same scale as the bar styles round, strict and specific:

- **10**: flawless. **9.5**: ship it; only nitpicks remain. **9**: excellent with one or two visible flaws. **8**: good with several flaws. **7 or below**: generic, unfinished, broken or off-brief.
- Score in half points. Never round up to be kind.
- **Completeness caps scores.** Check every item in `PANELS.md` against each theme's panels and states sheet, every edge (top, bottom, left, right) on both the notched MacBook and the external display, and the wallpapers. Anything missing or wrong caps the affected categories at 7 (usability and ease of use for missing content or states; polish and cohesiveness for an edge or display that breaks). List every missing item.

## Categories

Visual appeal, Polish, Cohesiveness, Cleanliness, Usability, Ease of use, as defined in `docs/design/workspace-bar-styles/BRIEF.md`. For themes, cohesiveness includes the panels and the wallpapers: they must read as one theme with the bar.

## How to look

1. Render with headless Chrome at 1440 px and at a true 390 px. Headless Chrome never lays out narrower than 500 px: for 390 px, render a wrapper page kept in `shots/`, `<body style="margin:0"><iframe src="../index.html" style="width:390px;height:40000px;border:0"></iframe></body>`, at `--window-size=500,40000`, and crop to the left 390 px. Crop long captures into pieces and look closely. Use a small Node or Python script with Chrome's DevTools protocol, or the page's own query parameters if it offers them, to capture each edge, display, wallpaper and open panel.
2. Read the source for interaction, motion, anchoring (a bottom bar's panels open upward, side bars' open sideways) and reduced motion.
3. Check the AI usage design against `PANELS.md` section 8 and the AI sample data in `BRIEF.md`.

## What to write

In the designer's folder only, plus `shots/`:

- `review-r<round>.json`:

  ```json
  {
    "round": 1,
    "designer": "opus",
    "ai": { "scores": { "visualAppeal": 9, "polish": 9, "cohesiveness": 9, "cleanliness": 9, "usability": 9, "easeOfUse": 9 }, "fixes": ["…"] },
    "themes": [
      {
        "id": "opus-ember",
        "name": "Ember",
        "style": "Riced",
        "scores": { "visualAppeal": 9, "polish": 8.5, "cohesiveness": 9, "cleanliness": 9.5, "usability": 9, "easeOfUse": 9 },
        "min": 8.5,
        "verdict": "One sentence.",
        "missing": ["PANELS.md items, edges or states that are absent or wrong"],
        "fixes": ["Concrete fix: element, property, value, why."]
      }
    ],
    "page": { "scores": { "…": 0 }, "fixes": ["…"] },
    "summary": "Two or three sentences."
  }
  ```

  Name the themes by `id` as the page gives them, and set `style` to Minimal or Riced.
- `review-r<round>.md`: the same, readable: a table of themes with their six scores and minimum, the AI section's scores, then each theme's missing items and fixes.

Every category below 9.5 gets at least one precise fix. Do not edit the designer's page. Delete raw captures when you are done and keep only contact sheets. Do not commit. Do the work yourself; start no subagents.
