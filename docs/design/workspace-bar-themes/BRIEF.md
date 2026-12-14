# Workspace bar themes: design brief

The bar styles round (`docs/design/workspace-bar-styles/`) produced 36 bar designs scored by Fable. The owner liked the direction and now wants **themes**, not just presets. A theme is the complete look of Nimble's Workspace bar:

1. **The bar on every edge**: top, bottom, left and right of a display.
2. **Notched and notchless displays**: a MacBook with a camera notch and an external display without one.
3. **Every panel themed**: the Workspaces overview, CPU, Memory, Battery, Sound, Clock and AI usage, plus the Bench progress, the layout-change notice and every capsule state.
4. **Wallpapers** made for the theme.

You are one of three designers working in parallel. Each owns one folder and never touches the others. Do not commit, push or switch branches.

| Designer | Folder | Themes to develop (from your own bar styles) |
| --- | --- | --- |
| Codex (GPT) | `docs/design/workspace-bar-themes/codex/` | **Folio** (Strip, Minimal), **Porcelain** (Card, Minimal), **Solstice** (Pill, Riced), **Transit** (Rail, Riced) |
| Antigravity (Gemini) | `docs/design/workspace-bar-themes/gemini/` | **Monolith** (Nimble, Minimal), **Vellum** (Card, Minimal), **HyprGlass Aurora** (Islands, Riced), **Dynamic Capsule** (Pill, Riced) |
| Claude Opus | `docs/design/workspace-bar-themes/opus/` | **Bead** (Pill, Minimal), **Pebbles** (Islands, Minimal), **Ember** (Strip, Riced), **Tide** (Card, Riced) |

Start from your own design in `docs/design/workspace-bar-styles/<you>/` (its code, spec and Fable's latest review there). Keep what scored well; Fable's open nitpicks are fair game to fix.

## Read first

- **`PANELS.md` in this folder. It is a hard requirement.** It lists every capsule, panel, field, control, state, message and platform difference the bar has today. A theme may restyle and rearrange any of it, but nothing in it may be lost. Fable checks every item.
- `docs/design/workspace-bar-styles/BRIEF.md`: the original brief (quality bar, sample content, phone-first rules). Everything in it still applies unless this brief changes it.
- The real panels, to see how they look today: `src/nimble/src/bar/panels/`, `system/`, `device/`, `ai-usage/`, `bench/`, `notice/` and their CSS.
- `docs/standards/design.md` for Nimble's design language.

## 1. Every edge, notched and notchless

Each theme keeps its character and its home shape (a Strip is still a solid band, a Pill is still one compact pill, Islands are still separate groups with no bar surface, a Card still floats, a Rail is still a column), and works on all four edges:

- **Top and bottom**: horizontal. A bottom bar's panels open **upward**.
- **Left and right**: vertical. Capsules stack their icon over a short value, Workspaces form a column, the clock stacks hours over minutes, the front app shows its icon with the name as a tooltip. Panels open **sideways**, away from the edge, top-aligned to their capsule.
- **Notched MacBook (1512 × 982 logical, 180 × 32 px notch)**: on the top edge the bar must keep the camera clear and work with it (Workspaces either side of the notch, or capsules beside it; never content hidden behind the camera). When the bar is on another edge, show what happens in the strip beside the notch: leave it to the system menu bar, or put a small notch tab there with the Workspaces. Say which, and why.
- **External display without a notch (1440 × 900 logical shown; scale to fit)**: never draw a fake notch.
- Windows in the scene leave room for the bar on whichever edge it sits.

## 2. Every panel themed

Design all seven panels in each theme, filled with the sample data below, plus their empty, loading and error states from `PANELS.md`:

| Panel | Must include (see PANELS.md for all of it) |
| --- | --- |
| Workspaces overview | Layout picker (Tiles, Accordion, Scrolling, Zones, Use default layout), one section per display, cards with window thumbnails, badges and shortcut keys |
| CPU | Load chip, hero, 60 s history chart with average and peak and an inspect readout, per-core bars (Performance and Efficiency on macOS), top 10 apps, Open Activity Monitor ↗ |
| Memory | Pressure chip, used of installed, swap, stacked track and breakdown (macOS), history in GB, top 10 apps |
| Battery | Chip, big percentage, status line with time estimate, 12-hour history, health list, display-awake note |
| Sound | Output name, mute button, slider, value, output picker with device glyphs, error alert |
| Clock | Today block with week number, month header with Today/Previous/Next, Monday-first grid with ISO week column; pages through real months |
| AI usage | See section 3 |

Panels belong to the theme: same materials, type, colour rules and motion as the bar, and they must look right when opened from a top, bottom or side bar.

## 3. AI usage, improved

The owner wants a better AI usage panel and a better way to show AI limits in the bar. Today's capsule shows one provider mark and percentage per account ("By provider"), or one ring with the lowest balance; today's panel lists each account's limits with a meter, a pace marker, "left" and "resets in". See `PANELS.md` section 8, the current code in `src/nimble/src/bar/ai-usage/`, and the owner's in-progress accounts prototype at `/Volumes/data/dev/nimble/feature-ai-usage-provider-dialog/docs/design/ai-usage-accounts/index.html` (read only).

1. On your page, open with a short **"AI usage, rethought"** section: your improved information design for the capsule (both modes, By provider and Lowest balance) and the panel, independent of theme, with one or two sentences on what changed and why. Ideas worth exploring: a capsule that reads at a glance which account is closest to its limit and when it resets; making the pace marker and the unused "behind pace · runs out at 16:40" warning genuinely useful; grouping by provider; a clear treatment for stale, waiting (429), signed-out and not-configured accounts. Keep every field and message in `PANELS.md`.
2. Then theme that design in each of your four themes, on all four edges.

### AI sample data

| Account | Plan | Limits (left · resets in) | Notes |
| --- | --- | --- | --- |
| Claude · Personal | Max 5x | Session 5 h: 58% · 2 h 10 min (12% behind pace, runs out at 11:20, before its 11:51 reset; an earlier copy of this brief said 16:40, which was a mistake and either value is accepted); Weekly: 72% · 3 d 4 h; Weekly · Sonnet: 90% · 3 d 4 h | checked 2 min ago |
| Codex · Work | Plus | Session 5 h: 100% · 4 h 48 min; Weekly: 81% · 5 d 2 h | 2 resets available |
| Copilot · Personal | Individual Pro | Premium interactions: 94% · 17 d; Completions · Unlimited | checked 2 min ago |
| Antigravity · Personal | Pro | Group "Gemini models": Gemini 3 Pro 90% · 3 h 12 min; group "Claude models": Claude Sonnet 76% · 3 h 12 min | Stale (checked 22 min ago) |

States to show as well: Claude waiting after a 429 ("Claude is limiting usage checks, so Nimble is waiting." "Next check at 10:52."), an account under 10% (red), an account that needs sign-in, Refresh in progress ("Checking…"), and the not-configured panel.

## 4. Wallpapers

Each theme ships **at least two wallpapers made for it** (for example a dark and a light one, or a day and a night pair), designed so the bar, panels and windows look their best on them. They are part of the theme.

- Draw them procedurally (SVG, CSS gradients or canvas) so they need no image files and stay sharp at any size. They must render at both display sizes and look intentional, not like a default gradient: the bar's colour story should start in the wallpaper.
- Give each a name and a one-line description. In the spec, say how it is generated so it could be exported to a 5K PNG.
- The prototype has a wallpaper picker per theme, and the light/dark text of the bar and panels follows the chosen wallpaper.

## Deliverable

One page, `<your folder>/index.html` (plus `.css`/`.js` beside it), with the same rules as before: no network except Google Fonts, no image files, phone-first (no horizontal page scroll at 390 px; the owner reviews on a phone), `prefers-reduced-motion` respected, sticky nav between sections. Keep your screenshots in `<your folder>/shots/` and delete raw captures you no longer need.

1. **AI usage, rethought** (section 3).
2. **One section per theme**, each with:
   - **Live desktop**: controls for **Display** (Notched MacBook, External), **Edge** (Top, Bottom, Left, Right) and **Wallpaper**. The bar, windows and panels follow the controls. Tapping a capsule opens its panel, anchored as it would be for that edge. Tapping a Workspace switches with the theme's motion.
   - **Close-ups at real size** for all four edges (a horizontal bar may scroll inside its own frame or split into its zones on a phone; a vertical bar shows at real size beside a cropped window).
   - **Panel sheet**: all seven panels at real size, side by side on desktop and stacked on a phone. The Overview may scroll inside its own frame on a phone.
   - **States sheet**: capsule states (current, occupied, empty, showing elsewhere, `+N` overflow, management off, charging, low and full battery, muted, CPU "—", AI in both modes with ok, warn, bad and stale, display-awake cup, bar error, narrow display), panel states (AI not configured, 429, stale, error, Checking…; Sound with no output, an error and a single output; Battery with no battery; CPU measuring; Overview loading), Bench progress (running, with problems, success), and the layout-change notice (drop, in the bar, all).
   - **Spec**: the theme's tokens for the bar on each edge (thickness, margin, radius, material), panels (surface, radius, blur, type, chart and meter colours, ok/warn/bad tones, pace marker), wallpapers (how they are generated), and motion. Name any preset fields Nimble lacks today.
3. Give everything stable ids: `<designer>-<theme>` for a theme section (for example `opus-ember`), and `<designer>-<theme>-<panel>` for panels.

## Rating

Fable rates each theme from 0 to 10 in the same six categories as before (visual appeal, polish, cohesiveness, cleanliness, usability, ease of use). The target is **9.5 or more in every category for every theme**. Fable also checks every item in `PANELS.md`, every edge on both displays and the wallpapers: anything missing caps the affected categories at 7. Reviews are written to `<your folder>/review-r<round>.json` and `.md`.
