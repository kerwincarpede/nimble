# Leader menus for every theme: design brief

Nimble's Workspace bar now ships six themes: **Monolith**, **Ember**, **Halo**, **Dynamic Capsule**, **Overdrive** and **Orchid** (`src/nimble/src/bar/themes/themes.ts`). The Leader menu, the overlay that opens when you press a leader key, still has one look of its own: four layouts (Glass list, Key grid, Dock, Ring) on a generic tinted glass, with simple pop-in animations. It does not feel like it belongs to whichever theme the owner picked.

The owner wants **fresh Leader menu designs for each of the six themes, with much more polished animations**, and the **Bench run animations** (the progress that drops out of the notch when a Bench runs) updated to match.

Two designers work in parallel, each on all six themes, each in its own folder. Never touch the other folder. Do not commit, push or switch branches: other agents edit this worktree at the same time, so create or change files only inside your folder.

| Designer | Folder |
| --- | --- |
| GPT-6.3 Astra | `docs/design/leader-menus/astra/` |
| Claude Opus 5.5 | `docs/design/leader-menus/opus/` |

A Claude reviewer scores both prototypes with `RATING.md` in this folder (read it: it is how you will be judged), and you will get its review to fix, up to two times.

## Read first

- `AGENTS.md` (glossary: Workspace, Bench, Leader Cuts) and `docs/standards/design.md` (tokens, type, shape, **motion**), `docs/standards/writing.md` (plain UI text, British spelling).
- The Leader menu today: `src/nimble/src/leader/Overlay.tsx`, `OverlayStyles.tsx`, `overlay.css`, `menuLayout.ts`, `menuKeys.ts`, `menuSettings.ts`, `keymap.ts` (`KIND_ICONS`, item kinds), `types.ts` (`helpMode`), and the action-kind colours `--ty-*` in `src/nimble/src/App.css`.
- The themes: `src/nimble/src/bar/themes/themes.ts` (palettes, fonts, panel radius and blur), `themes.css`, `theme-panels.css`, `capsule.css`, `orchid.css`, `overdrive.css`, `palettes.json`, and their design pages in `docs/design/workspace-bar-themes/` (`README.md` maps each theme to its prototype; `orchid/` and `overdrive/` are the most faithful to the shipped CSS).
- The Bench run in the notch: `src/nimble/src/bar/bench/NotchBenchProgress.tsx`, `bench.css`, `benchProgress.ts` (states, tones, dwell and fold timings), `useBenchNotch.ts`; and `src/nimble/src/workspace/RunProgress.tsx` with `workspace.css` for the in-app run view.

## What to design

### 1. A Leader menu for each theme

**The owner's direction, which overrides anything below it:** "The ring layout is confusing and I don't love the amount of detail the leader menus are showing. They feel distracting. The leader menu needs to be minimal, useful, simple and must look amazing. I'm not tied to the existing layouts."

So:

- **Minimal first.** Show only what helps you pick the next key: the key and a short label. Everything else (action kind icons, type colours, trigger text, footers, ghost keys, hints) earns its place or goes. Prefer one quiet accent over many colours. Less chrome, more whitespace, fewer borders.
- **Keys look like key caps.** After round 1 the owner preferred Astra's Pairs design and asked for the keys to look "slightly more like key caps": a cap with a little depth (a top face, an edge or lip, a press that travels), drawn in the theme's own material, while staying quiet.
- **You are not tied to Glass list, Key grid, Dock or Ring.** Drop the Ring. Propose the smallest set of layouts that serves people well (one is fine if it is right; at most two or three), and say in your README which current layouts they replace and why. The current `Style` setting can shrink or go.
- **Every theme is unmistakably itself** with that restraint: its material (glass, obsidian, slanted segments, pastel islands, halo glow…), its font, palette (dark and light, and at least one palette variant from `palettes.json`), panel radius, blur and accent. It should look like it came out of the same bar, and be calm and fast to read: this opens on every leader keypress.
- Keep the other settings in `menuSettings.ts` (Place with its nine spots and Pointer, Screen, See-through 0–80, Roundness 0–28, Motion Lively / Calm / Off) working, or drop one with a clear reason.

Draw every state the overlay has:

- Waiting for a key before help shows (`helpMode` delayed): "Press a key, or ? for options."
- Help showing: the items, each with its key cap (platform key text, macOS and Windows/Linux) and label, and a clear submenu mark. Action kinds (app, folder, URL, command, launch Bench, switch, back, rearrange, reapply) may be shown only if it stays minimal; say what you chose.
- A submenu: breadcrumbs (`Leader › Dev › Repos`), Back (⌫).
- Firing: the pressed key's press and the hand-off as the menu closes.
- Feedback: a message such as "No key for Q" or a failed action, and the **report** state (an error with Esc to close).
- Empty menu ("Nothing in this menu yet."), a short menu (3 keys), a typical one (10 keys) and an overflowing one (30+ keys) in each layout you keep.
- Light and dark for each theme; See-through at 0 and 80; Roundness at 0 and 28.

### 2. Polished motion

Design the whole motion story per theme, with timings and curves an engineer can copy:

- **Open**: how the menu arrives (from the pointer, the screen spot, or the bar), and how the keys stagger in for each layout.
- **Help reveal** after the delay, without a jump in size or position.
- **Submenu in and Back out**: a directional transition that keeps your place; breadcrumbs that animate.
- **Key press**: the keycap press, the fire flash, and the **close** as the action runs.
- **Feedback and report**: how a "no key" shake or an error arrives without being alarming.
- **Calm** (fades only, short) and **Off** (no motion), and `prefers-reduced-motion` mapping Lively to Calm.
- Keep it fast: the menu must be usable on the first frame; nothing should delay a keypress. State the longest duration and justify it.

### 3. The Bench run, refreshed

Restyle the Bench run that drops out of the notch for each theme, and polish its motion: appear from the notch (or the bar on a notchless display), each item's progress (app, command, URL, folder, switch), the success fold-back, a fast clean run (under 300 ms: the brief flash), cancelled, a warning (unplaced or unavailable) and a failure with its detail, hover to open details. Keep every state `benchProgress.ts` and `NotchBenchProgress.tsx` handle, and the timings' intent (`SUCCESS_DWELL_MS`, `ERROR_DWELL_MS`, reduced-motion dwell). Show how a Leader key that launches a Bench hands off from the closing Leader menu to the Bench run in the notch: this is the moment the two meet.

## Deliverable

One interactive prototype page, `<your folder>/index.html`, with its `.css` and `.js` beside it, plus `<your folder>/README.md`.

- No network except Google Fonts; no image files (draw with CSS or inline SVG); no external scripts.
- Phone-first: no horizontal page scroll at 390 px (the owner reviews on a phone), and good at 1440 px. Sticky navigation between themes.
- `prefers-reduced-motion` respected, plus an on-page Motion control (Lively, Calm, Off) and a **Replay** button for each animation so a reviewer can watch it again. A slow-motion toggle (for example 0.25×) is welcome.
- For each theme (section id `<designer>-<theme>`, for example `opus-ember`): a **live desktop** with that theme's bar and wallpaper where you press real keys (the leader key, then item keys, Backspace, Esc, `?`) to drive the menu, with controls for Layout (the ones you keep), Place, See-through, Roundness, Light/Dark and palette variant; a **state sheet** of every state above; the **Bench run** with buttons for each outcome; and a **spec**: every token and timing, written so an engineer can drop it into `overlay.css`, `OverlayStyles.tsx`, `bench.css` and `themes.ts`. Name any setting or field Nimble lacks today.
- `README.md`: the idea in a paragraph, which layouts you keep and which current ones they replace, the motion principles, a per-theme summary, a **coverage table** mapping every current Leader menu state, setting and Bench run state to where your page shows it, and open questions.
- Keep screenshots in `<your folder>/shots/`. Render your page at 390 px and 1440 px with headless Chrome and look at it before you finish.

## Quality bar

Score your own page 0–10 on visual appeal, polish, cohesiveness (with its theme's bar), cleanliness, usability, ease of use and **motion**, and keep iterating until each is 9 or more. Write the scores and the remaining weaknesses in `<your folder>/NOTES.md`. When you finish, reply with the path to `index.html`, your scores and the three things you're proudest of.
