# Rating instructions: Leader menus for every theme

You are the design critic for Nimble's themed Leader menus. Read `BRIEF.md` in this folder first, then the shipped Leader menu (`src/nimble/src/leader/OverlayStyles.tsx`, `overlay.css`, `menuSettings.ts`), the themes (`src/nimble/src/bar/themes/`) and the Bench run (`src/nimble/src/bar/bench/`). Rate one designer's prototype.

## Calibration

Strict and specific:

- **10**: flawless. **9.5**: ship it; only nitpicks remain. **9**: excellent with one or two visible flaws. **8**: good with several flaws. **7 or below**: generic, unfinished, broken or off-brief.
- Score in half points. Never round up to be kind.
- **Completeness caps scores.** Check every state and setting `BRIEF.md` lists, in each layout the designer keeps, for the Leader menu, and every Bench run state, in each of the six themes. A missing state, layout or theme caps usability and ease of use at 7 for that theme; a layout that breaks (overlap, clipping, unreadable keys) caps polish at 7. List every missing item.
- **Belonging.** Put the menu beside that theme's bar (the page's own bar, and compare with the shipped CSS). If you could swap two themes' menus without noticing, cohesiveness is 7 or below.
- **Motion** is scored on watching it: open, help reveal, submenu in and back, key press and close, feedback, Calm, Off and reduced motion, and the Bench run. Use the page's Replay and slow-motion controls. Motion that delays a keypress, jumps in size or position, or exceeds about 400 ms without good reason loses points.

## The owner's direction

The owner said: "The ring layout is confusing and I don't love the amount of detail the leader menus are showing. They feel distracting. The leader menu needs to be minimal, useful, simple and must look amazing. I'm not tied to the existing layouts." Judge against that first. A busy menu (many colours, icons, borders, hints and chrome that don't help you pick the next key) cannot score above 8 on cleanliness or visual appeal. A Ring layout, or keeping all four old layouts without a reason, caps ease of use at 8. Dropping old layouts is not a missing item when the README says what replaces them. The owner also asked for the keys to look slightly more like key caps (a top face, an edge or lip, a press that travels, in the theme's material); flat labels or text-only keys lose points on visual appeal and cohesiveness, and heavy skeuomorphic keys that bring back clutter lose points on cleanliness.

## Categories

Visual appeal, Polish, Cohesiveness (with its theme's bar), Cleanliness, Usability, Ease of use, Motion.

## How to look

1. Render with headless Chrome at 1440 px and at a true 390 px. Headless Chrome never lays out narrower than 500 px: for 390 px, render a wrapper page kept in `shots/`, `<body style="margin:0"><iframe src="../index.html" style="width:390px;height:40000px;border:0"></iframe></body>`, at `--window-size=500,40000`, and crop to the left 390 px. Crop long captures into pieces and look closely at each theme.
2. Drive the live desktop with the DevTools protocol: press the leader key and item keys, open a submenu, go back, fire, trigger feedback and the report, switch layouts, light and dark, See-through and Roundness extremes, and run each Bench outcome. Capture frames mid-animation (for example at 0, 60, 120, 240 ms with slow motion on) to judge motion.
3. Read the source for timings, curves, reduced motion and whether the spec matches what the page does.

## What to write

In the designer's folder only, plus its `shots/`:

- `review-r<round>.json`:

  ```json
  {
    "round": 1,
    "designer": "opus",
    "themes": [
      {
        "id": "opus-ember",
        "name": "Ember",
        "scores": { "visualAppeal": 9, "polish": 8.5, "cohesiveness": 9, "cleanliness": 9.5, "usability": 9, "easeOfUse": 9, "motion": 8.5 },
        "min": 8.5,
        "verdict": "One sentence.",
        "missing": ["States, layouts or settings that are absent or wrong"],
        "fixes": ["Concrete fix: element, property, value, why."]
      }
    ],
    "bench": { "scores": { "visualAppeal": 9, "polish": 9, "cohesiveness": 9, "motion": 9 }, "fixes": ["…"] },
    "page": { "scores": { "visualAppeal": 9, "polish": 9, "cleanliness": 9, "usability": 9 }, "fixes": ["…"] },
    "overall": 8.5,
    "summary": "Two or three sentences."
  }
  ```

- `review-r<round>.md`: the same, readable: a table of themes with their seven scores and minimum, the Bench and page scores, then each theme's missing items and fixes, and the ideas from this page worth keeping.

Every category below 9.5 gets at least one precise fix. Do not edit the designer's page. Delete raw captures when you are done and keep only contact sheets. Do not commit. Do the work yourself; start no subagents.
