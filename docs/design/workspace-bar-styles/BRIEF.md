# Workspace bar styles: design brief

Nimble's Workspace bar works, but its looks are only "okay". The owner wants bars that feel as good as the best r/unixporn rices (Waybar islands, Quickshell shells such as Caelestia, Noctalia, end-4, HyprPanel, SketchyBar setups), while still offering calm, minimal options for people who want the bar to disappear. Every design must feel polished, cohesive and deliberate.

You are one of three designers working in parallel. Each designer owns one folder and never touches the others:

| Designer | Folder |
| --- | --- |
| Codex (GPT) | `docs/design/workspace-bar-styles/codex/` |
| Antigravity (Gemini) | `docs/design/workspace-bar-styles/gemini/` |
| Claude Opus | `docs/design/workspace-bar-styles/opus/` |

Do not edit anything outside your folder. Do not commit, push or change branches.

## Read first

- `src/nimble-docs/src/content/docs/workspace-bar.mdx`, section "Choose a preset": the six layouts and what each shows.
- `src/nimble/src/bar/bar.css`, `src/nimble/src/bar/motion.css`, `src/nimble/src/bar/effects/*.css`, `src/nimble/src/bar/BarFace.tsx`, `src/nimble/src/bar/preset.ts`: how the bar is drawn today. This is the baseline to beat.
- `docs/design/workspace-bar-presets/research.md`: survey of popular Linux and macOS bars.
- `docs/standards/design.md`: Nimble's design language (Geist for the bar, periwinkle accent `#8297ff`, motion answers the user then stops).

## The six layouts

Design **at least two** distinct styles for **every** layout: at least one **Minimal** (quiet, disappears, monochrome or near it) and at least one **Riced** (expressive, the kind of thing people post on r/unixporn). Three per layout is welcome if each is strong. That is at least 12 designs.

| Layout | Shape | Positions | Capsules |
| --- | --- | --- | --- |
| **Nimble** | Capsules either side of the MacBook camera notch; the Workspaces sit in a black sleeve wrapped round the notch. On a display without a notch, the Workspaces sit in a tab at the top centre. Down a side, a tab at the top holds the Workspaces and the capsules run down the side. | Top, Left, Right | Front app, Workspaces, CPU, Memory, Battery, Volume, Clock |
| **Strip** | Solid panel edge to edge, about 28 px high. | Top, Bottom | Workspaces, Front app, CPU, Memory, Volume, Clock |
| **Card** | One floating rounded bar inset from the edge, about 36 px high, 8 px from the edge. | Top, Bottom | Workspaces, Front app, CPU, Memory, Battery, Volume, Clock |
| **Islands** | No bar surface. Three floating groups: Workspaces and front app (left), clock (centre), readings (right). | Top, Bottom | Workspaces, Front app, Clock, CPU, Memory, Volume |
| **Pill** | One small centred pill sized to its content. | Top, Bottom | Workspaces, Clock, AI usage |
| **Rail** | A column down one side, about 44 px wide: Workspaces at the top, front app in the middle, readings and a stacked clock at the bottom. | Left, Right | Workspaces, Front app, CPU, Memory, Volume, Clock |

You may change sizes, colours, materials, type, markers and motion freely. Keep each layout recognisable (a Strip is still edge to edge, Islands still has no bar surface, and so on). The **Nimble** layout must be shown on a notched MacBook top edge, and also show its no-notch tab or side variant.

### Sample content

Use the same believable data everywhere so designs compare fairly:

- Workspaces: 5, named `1 Code`, `2 Writing`, `3 Web`, `4 Chat`, `5 Music`. Workspace 1 is current; 2, 3 and 4 have windows; 5 is empty. Decide how your design shows current, occupied and empty, and whether it shows numbers, names, dots or app icons.
- Front app: Ghostty, window "nimble — zsh".
- CPU 23%, Memory 61% (9.8 of 16 GB), Battery 84% charging, Volume 40%, Clock `Mon 14 Dec  09:41`.
- AI usage: Claude 42% of the 5-hour limit, resets in 2 h 10 min.

Icons are inline SVG you draw yourself (simple, consistent stroke weight). No emoji as icons, no icon fonts, no external images.

## What to build

One self-contained page per designer: `<your folder>/index.html`, plus any `.css`/`.js` files beside it in the same folder if you prefer. Rules:

- **No network** except Google Fonts stylesheets (for example Geist, Geist Mono, Inter, JetBrains Mono, Space Grotesk). No CDNs, no scripts from elsewhere, no remote images. Wallpapers are drawn with CSS gradients or inline SVG.
- **Phone first for viewing.** The owner reviews on a phone (390 px wide) and on a desktop. No horizontal page scroll at 390 px. Respect `prefers-reduced-motion`.
- A sticky top nav jumps between the six layouts.
- Each design is a section with: its **name**, layout, **Minimal** or **Riced**, a one-line pitch, and who it is for.
  1. **Close-up**: the bar at real size (1 CSS px = 1 bar px) on a cropped piece of wallpaper, readable on a phone. For wide bars, show it in a box that scrolls horizontally *inside itself*, or split it into its left, centre and right parts stacked; for rails, show the rail at real size beside a cropped window.
  2. **Desktop scene**: the whole display (1440 × 900, or a 1512 × 982 MacBook with a notch for Nimble) with the bar, two or three tiled app windows respecting the bar's reserved space, and wallpaper, scaled down to fit the column.
  3. **Live interaction**: tapping a Workspace switches to it with the design's own motion (the current marker moves, the windows in the scene change). Hover and press states on capsules. Opening one panel (for example tapping CPU or the clock shows a small panel) is a strong plus.
  4. **Spec**: a compact table of the values that would make this a Nimble preset: thickness, margin, radius, material (opaque, blur amount, tint), palette tokens, font and size, current/occupied/empty markers, motion (duration, easing, what moves). Name any new preset fields the design needs that `preset.ts` lacks.
- Show each design on both a dark and a light wallpaper (a toggle per page or per design is fine). Text must stay legible on both.
- Quality bar: pixel alignment on whole pixels, consistent spacing rhythm, optical centring of icons and numbers, tabular figures for readings, no clipped text, no default browser focus rings (draw your own visible ones), no layout shift when switching Workspaces.

## Rating

Claude Fable rates every design from 0 to 10 in each category below, from screenshots at 1440 px and 390 px and from reading the source for interaction and motion. The target is **9.5 or more in every category for every design**. Designs below target get specific fixes and another round.

| Category | What 10 looks like |
| --- | --- |
| **Visual appeal** | Makes you want to screenshot your desktop. Distinct character; the Riced ones hold their own against top r/unixporn posts, the Minimal ones look expensive and calm. |
| **Polish** | Every pixel deliberate: alignment, spacing rhythm, icon weight, type, edges, shadows, motion timing. Nothing looks default or unfinished. |
| **Cohesiveness** | Every capsule, marker, panel and motion speaks one language; it fits Nimble and sits naturally on the desktop. |
| **Cleanliness** | Uncluttered, clear hierarchy, nothing competes with your apps; legible on light and dark wallpapers. |
| **Usability** | Current, occupied and empty Workspaces are obvious at a glance; readings scan instantly; targets are big enough; states are clear. |
| **Ease of use** | You know what to tap and what happens without learning anything; interactions answer quickly and predictably. |

Reviews are written to `docs/design/workspace-bar-styles/<folder>/review-r<round>.json` and `.md`. In a revision round, read the latest review and fix every point it raises for designs under 9.5, without breaking what already scores well.
