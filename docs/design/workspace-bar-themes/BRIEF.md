# Workspace bar themes: design brief

A theme is the complete look of the Workspace bar:

1. **The bar on every edge**: top, bottom, left and right of a display.
2. **Notched and notchless displays**: a MacBook with a camera notch and an external display without one.
3. **Every panel themed**: the Workspaces overview, CPU, Memory, Battery, Sound, Clock and AI usage, plus the Bench progress, the layout-change notice and every capsule state.

## Read first

- **`PANELS.md` in this folder. It is a hard requirement.** It lists every capsule, panel, field, control, state, message and platform difference the bar has today. A theme may restyle and rearrange any of it, but nothing in it may be lost.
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

## 3. AI usage

Theme the AI usage design Nimble ships on all four edges, in both capsule modes. Keep every field and message in `PANELS.md`.

### AI sample data

| Account | Plan | Limits (left · resets in) | Notes |
| --- | --- | --- | --- |
| Claude · Personal | Max 5x | Session 5 h: 58% · 2 h 10 min (12% behind pace, runs out at 11:20, before its 11:51 reset; an earlier copy of this brief said 16:40, which was a mistake and either value is accepted); Weekly: 72% · 3 d 4 h; Weekly · Sonnet: 90% · 3 d 4 h | checked 2 min ago |
| Codex · Work | Plus | Session 5 h: 100% · 4 h 48 min; Weekly: 81% · 5 d 2 h | 2 resets available |
| Copilot · Personal | Individual Pro | Premium interactions: 94% · 17 d; Completions · Unlimited | checked 2 min ago |
| Antigravity · Personal | Pro | Group "Gemini models": Gemini 3 Pro 90% · 3 h 12 min; group "Claude models": Claude Sonnet 76% · 3 h 12 min | Stale (checked 22 min ago) |

States to show as well: Claude waiting after a 429 ("Claude is limiting usage checks, so Nimble is waiting." "Next check at 10:52."), an account under 10% (red), an account that needs sign-in, Refresh in progress ("Checking…"), and the not-configured panel.
