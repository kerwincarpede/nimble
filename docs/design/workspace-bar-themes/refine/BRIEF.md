# Workspace bar themes, refined: design brief

Nimble will ship **two** Workspace bar themes: **Monolith** and **Ember**. Every other shipped preset (Nimble, Strip, Rail, Card, Islands, Pill) is being cut. Your job is to make these two themes look absolutely amazing, and to show it in one interactive prototype.

Two designers work in parallel, each on **both** themes, each in its own folder. Never touch the other folder. Do not commit, push or switch branches; other agents edit this worktree at the same time, so only create or change files inside your folder.

| Designer | Folder |
| --- | --- |
| Claude Opus | `docs/design/workspace-bar-themes/refine/opus/` |
| Gemini 4 Neon | `docs/design/workspace-bar-themes/refine/neon/` |

## Read first

- `docs/design/workspace-bar-themes/README.md`, `BRIEF.md` and `PANELS.md` (the previous round; `PANELS.md` is still the no-loss list for panels).
- The previous prototypes the shipped themes came from: `docs/design/workspace-bar-themes/gemini/index.html#gemini-monolith` and `docs/design/workspace-bar-themes/opus/index.html#opus-ember`, with their `review-r1.md`.
- The shipped implementation, which is what the owner sees every day: `src/nimble/src/bar/themes/` (`themes.ts`, `themes.css`, `theme-panels.css`, `palettes.json`), `src/nimble/src/bar/BarFace.tsx`, `bar.css`, `capsules.ts`, `WorkspaceButtons.tsx`, and the bar looks in `src/nimble/src-tauri/src/bar/styles.rs` (`monolith_look`, `ember_look`, their templates and `nimble_zone`).
- `docs/standards/design.md` for Nimble's design language.

## What the owner said

> I do like having the workspaces showing up as they do at the moment. I don't want to lose that, but I do feel like the capsules need to be improved.

> They need to accommodate the notch on MacBook Pro built-in displays better. They should offer the ability to use a notch on the main or external displays.

> Themes should also define the focus color, but also its transparency. If I'm looking at the current Ember orange with the black theme, the focus window is also orange, but it's too orange or too distracting.

> I don't like having to click on the AI capsule to see the details, as well as the battery and the other capsules. Hovering over them should be better.

His real setup: a 14-inch MacBook Pro built-in display (1512 × 982 logical, notch about 185 × 32 pt, centred) running **Ember** with the Carbon palette and capsules front app, AI usage, Workspaces, Battery, Volume and Clock (CPU and Memory off), plus a HISENSE 4K external display (render it at 1920 × 1080 logical) running **Monolith**. Use those as the default scene.

## Keep

- The arrangement: front app (and AI) on the left, **Workspaces centred and split either side of the notch**, readings on the right. On a notchless display the Workspaces sit centred as one group.
- Each theme's character: Monolith is a calm, minimal obsidian and smoked-glass bar with crisp white ink; Ember is warm, riced, mono-type, slanted segments on near-black. Keep both palettes and the palette variants in `palettes.json` (show at least two variants per theme).
- **The AI usage capsule's circular progress rings** (shipped in #380, `src/nimble/src/bar/ai-usage/AiUsageWidget.tsx` and `ai-usage.css`): in "By provider" each account is a ring around its provider icon, with the percentage beside it, the 30% and 10% thresholds and the even-pace pip on the ring. Refine the rings (weight, size, track contrast, theme colours); do not replace them with linear bars.
- Every panel field from `PANELS.md`. You do not need to redraw every panel this round; see the deliverable.

## Change

1. **Capsules.** Redesign every capsule in both themes: front app, AI usage (both "By provider" and "Lowest balance"), Workspaces (current, occupied, empty, showing on another display, `+N` overflow), CPU, Memory, Battery (charging, low, full), Volume (muted), Clock, the display-awake cup, and the bar error. Fix spacing, optical alignment, icon weight, number widths (tabular), hit targets, grouping and dividers. They should feel like one designed family per theme. Say what you changed and why.
2. **The notch.**
   - **Built-in notched MacBook**: the bar's height, baseline and corner treatment fit the camera housing exactly (the bar row is the notch height; nothing sits behind the camera; the Workspaces split evenly with matching gaps on each side; the black housing reads as part of the theme, not a hole). Show the top edge at real size.
   - **A drawn notch on any display**: a new per-display option **Notch: Auto / On / Off**. Auto draws it only where the hardware has one; On draws a theme-matched notch (a black housing on Monolith, a segment-coloured cap on Ember, or whatever you design) on a main or external display, so a desk with a MacBook and an external screen looks consistent; Off removes it even on the MacBook (the Workspaces then sit as one group beside the camera, with nothing behind it). Show all three on both displays.
3. **Focus colour and transparency.** Each theme defines a **focus** token: the colour of the focus highlight around the front window, and its **opacity**. Ember's must be calm enough to live with all day (for example a softer amber at 40–60%, or a thinner warm ring). Draw a front window with its focus ring in each theme, add a **Focus transparency** slider (0–100%) that updates it live, and say the default you recommend for each theme and palette variant.
4. **Hover peeks.** Hovering a capsule (AI, Battery, CPU, Memory, Volume, Clock, Workspaces) opens its panel after a short delay without a click; moving along the bar switches panels without closing; leaving closes after a grace period; a click **pins** it open. Design how a hovered panel differs from a pinned one (if at all), the open and switch motion for each theme, and how it looks when opened by a **keyboard shortcut** (⌥A AI usage, ⌥B Battery, ⌥P CPU, ⌥M Memory, ⌥S Sound, ⌥D Clock, ⌥W Workspaces; pressing it again closes; ← and → move to the neighbouring capsule's panel; Esc closes). Show a visible key hint treatment if you think one helps.
5. **AI usage panel and Battery panel** in both themes, at real size, as the hover peek. Keep everything `PANELS.md` lists for them.

## Deliverable

One page, `<your folder>/index.html` (plus `.css` and `.js` beside it). No network except Google Fonts, no image files, phone-first (no horizontal page scroll at 390 px; the owner reviews on a phone), `prefers-reduced-motion` respected, sticky nav between sections.

1. **What changed**: a short list of every change from the shipped themes and why.
2. **One section per theme** (ids `<designer>-monolith` and `<designer>-ember`), each with:
   - **Live desktop** with controls for Display (MacBook, External), Notch (Auto, On, Off), Edge (Top, Bottom), Palette variant and Focus transparency. Hover and click capsules to open panels; tap a Workspace to switch with the theme's motion; press the shortcut keys from item 4.
   - **Close-ups at real size**: the top edge on the notched MacBook, the external display with Notch On and Off, and the bottom edge.
   - **Capsule sheet**: every capsule state from item 1.
   - **Panels**: AI usage and Battery as hover peeks, plus a pinned one.
   - **Spec**: every token (bar height per display and notch mode, margins, radius, material, type, capsule paddings and gaps, focus colour and opacity per palette variant, motion timings), written so an engineer can drop it into `themes.ts`, `themes.css` and `styles.rs`. Name any field Nimble lacks today.
3. Keep screenshots in `<your folder>/shots/`, and check your page at 390 px and 1440 px wide before you finish.

## Quality bar

Score your own page 0–10 on visual appeal, polish, cohesiveness, cleanliness, usability and ease of use, and keep iterating until each is 9.5 or more. Write the scores and the remaining weaknesses in `<your folder>/NOTES.md`. When you finish, reply with the path to `index.html`, the scores and the three changes you're proudest of.
