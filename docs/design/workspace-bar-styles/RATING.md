# Rating instructions

You are the design critic for Nimble's Workspace bar styles. Read `BRIEF.md` in this folder first: it says what each designer had to build and defines the six categories.

## Calibration

Be strict and specific. The owner wants **9.5 or more in every category for every design**, so scores must mean something:

- **10**: flawless; nothing you would change.
- **9.5**: ship it; you would screenshot it for r/unixporn or an Apple design award reel. Only nitpicks remain.
- **9**: excellent, with one or two visible flaws.
- **8**: good, with several flaws a designer would notice at once.
- **7 or below**: generic, unfinished, broken or off-brief.

Score in half points. Never round up to be kind. A design that breaks the brief (wrong layout shape, missing capsules, unreadable on a phone, horizontal page scroll, no working Workspace switch) cannot score above 7 in the affected categories.

## How to look

1. Render the page with headless Chrome at desktop and phone widths, for example:

   ```sh
   CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
   "$CHROME" --headless=new --hide-scrollbars --window-size=1440,16000 --screenshot=<folder>/shots/review-desktop.png file://<folder>/index.html
   "$CHROME" --headless=new --hide-scrollbars --window-size=390,30000 --screenshot=<folder>/shots/review-mobile.png file://<folder>/index.html
   ```

   **Phone width caveat:** headless Chrome never lays a page out narrower than 500 px, so `--window-size=390,…` shows a 500 px layout cropped to 390 px. Do not mark a design down for clipping seen only that way. For a true 390 px layout, render a wrapper page kept in `shots/`, such as `<body style="margin:0"><iframe src="../index.html" style="width:390px;height:30000px;border:0"></iframe></body>`, at `--window-size=500,30000`, and crop to the left 390 px.

   Long screenshots can be cropped into pieces with `sips` (macOS) or Python, so you can look at each design closely. If the page has a light/dark wallpaper toggle, also capture the other state (for example by adding a query string or class the page supports, or by temporarily rendering a copy with the toggle set, kept in `shots/`).
2. Read the source to judge interaction, states and motion (switching Workspaces, hover, press, panels, reduced motion).
3. Look at every design at close-up size: alignment, spacing, icon weight, type, contrast on light and dark.

## What to write

Write both files in the designer's folder, and nothing else outside `shots/`:

- `review-r<round>.json`:

  ```json
  {
    "round": 1,
    "designer": "codex",
    "designs": [
      {
        "id": "codex-strip-minimal",
        "layout": "Strip",
        "style": "Minimal",
        "name": "…",
        "scores": { "visualAppeal": 9, "polish": 8.5, "cohesiveness": 9, "cleanliness": 9.5, "usability": 9, "easeOfUse": 9 },
        "min": 8.5,
        "verdict": "One sentence.",
        "fixes": ["Concrete, actionable fix with the exact element and value.", "…"]
      }
    ],
    "page": { "scores": { "…": 0 }, "fixes": ["Page-level issues: nav, phone layout, toggles."] },
    "summary": "Two or three sentences."
  }
  ```

- `review-r<round>.md`: the same, readable: a table of designs with their six scores and minimum, then each design's fixes.

Give every design below 9.5 in any category at least one fix per low category, precise enough that the designer can act without guessing (element, property, value, why). Also list missing designs if a layout has fewer than two, or lacks a Minimal or a Riced one.

Do not edit the designer's page. Do not commit.
