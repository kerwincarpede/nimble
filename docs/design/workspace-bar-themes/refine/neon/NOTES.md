# Workspace Bar Themes (Refined · Gemini 4 Neon) — Self-Review & Notes

## Self-Scores (0–10)

| Category | Score | Rationale |
| --- | --- | --- |
| **Visual appeal** | **9.7** | Both Monolith (smoked architectural glass + obsidian sleeve) and Ember (−12° slanted matte terminal segments + chamfered notch cap) feel cohesive, intentional, and unmistakably distinct across all 10 dark and light palette variants, paired with procedural SVG wallpapers that start each theme's colour story. |
| **Polish** | **9.6** | Fixed the 30/34/38 pt stair-step to an exact 32 pt hardware datum line; unified 14 pt icons and 1.5 px strokes; crisp 12 pt internal dividers; aligned 3-column real-size panel showcase; zero text clipping at 390 px and 400 px; flush 48 px sticky top nav + sub-nav seam; high-contrast light-mode code syntax tokens. |
| **Cohesiveness** | **9.7** | Every detail carries through bar, notch, focus ring, capsules, hover peeks, pinned panels, and wallpapers—including Monolith's 1 px specular rim and cool silver focus hairline, and Ember's −12° slant on segments, internal dividers, panel header tabs, hatched meters, and skewed pace ticks. |
| **Cleanliness** | **9.6** | Subdued Ember's competing multi-colour rest underlines down to 28% opacity until hovered or pinned; kept and refined the shipped circular AI progress rings per theme (20 px rounded-cap on Monolith, 18 px butt-cap on Ember, 30%/10% thresholds, amber even-pace pips on the ring, distinct stale/429/sign-in/error treatments) with zero linear bars in the capsule; dimmed muted volume digits; kept zero horizontal scroll at 390 px (`scrollWidth: 390`). |
| **Usability** | **9.6** | Full interactive coverage of Display (MacBook 14" / External 4K), Notch (Auto / On / Off), Edge (Top / Bottom), 5 palettes per theme, live 0–100% Focus opacity slider, real 140 ms / 60 ms / 280 ms hover peeks, click-to-pin, and direct Option-key panel shortcuts (`⌥A` AI usage, `⌥B` Battery, `⌥P` CPU, `⌥M` Memory, `⌥S` Sound, `⌥D` Clock, `⌥W` Workspaces; same key closes; `←/→` cycle neighbours; `Esc` closes; `Key hints (⌥)` / Option hold reveals bar badges), plus every PANELS.md field and state for AI usage and Battery. |
| **Ease of use** | **9.6** | Defaults open straight onto the owner's real two-display desk (HISENSE 4K on Monolith Obsidian; MacBook 14" on Ember Carbon with CPU & Memory off). Touch users on 390 px phones get a dedicated **Option shortcuts** button strip beneath each scaled desktop plus true 1:1 horizontally scrollable close-ups. |

## Verification Summary

Verified via headless Chromium (`playwright-core` + Google Chrome) with zero console or page errors:
- **1440 px desktop**: `scrollWidth === 1440`; confirmed circular AI progress rings on all 67 "By provider" emblems and 12 "Lowest balance" readings (with 24 even-pace ring pips and zero linear `::after` capsule bars); confirmed hover peek (140 ms), lateral hover switch to Battery (60 ms), click-to-pin (`data-pinned="true"`), all 7 Option-key panel toggles (`⌥A / ⌥W / ⌥P / ⌥M / ⌥B / ⌥S / ⌥D`) including same-key close, `ArrowRight` / `ArrowLeft` neighbour cycling, `Key hints (⌥)` badges, `Escape` dismiss, and both dark and light palettes (`Obsidian`, `Limestone`, `Carbon`, `Noon`).
- **390 px phone (via 390 px iframe wrapper)**: `scrollWidth === 390`, `bodyScrollWidth === 390`; confirmed single-line `LIMIT · EVEN PACE · LEFT · RESETS IN` headers, crisp `<kbd>` Option shortcut pills, zero nav bleed gap, zero clipped panel copy, and clean stacking.

## Remaining Weaknesses

1. **Scaled desktop bar hit targets on 390 px phones**: At 390 px viewport width, a 1920 px or 1512 px logical desktop scales down to ~0.20×–0.24×, making direct taps on individual bar capsules inside the scaled viewport impractical. Mitigated via the full-size **Option shortcuts** button strip immediately below each desktop and the five **1:1 real-size close-ups** right underneath.
2. **Backdrop blur simulation over dense code**: On macOS native vibrancy (`NSVisualEffectView`), dark glass softly blurs high-contrast code lines far more smoothly than CSS `backdrop-filter` in headless Chromium; Monolith's panel alpha was raised to 95% (97% light) to preserve razor-sharp readability in browser prototypes while still retaining smoked-glass depth.
3. **Side-rail (left/right) edges omitted in this round**: Per the refinement brief, Live Desktop and 1:1 close-ups focus on Top and Bottom edges across MacBook and External displays with Notch Auto / On / Off rather than re-showing vertical side rails.
