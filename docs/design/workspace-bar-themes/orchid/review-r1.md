# Orchid: review, round 1

| Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Palettes | Minimum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 9.5 | 9 | 9.5 | 9.5 | **7** (9 without the cap) | **7** (9 without the cap) | 8.5 | **7** |

**Verdict:** The bar, the panels and the two wallpapers are close to shippable and the three round-3 nitpicks are fixed, but the states sheet leaves out several `PANELS.md` items, which caps usability and ease of use at 7 under `RATING.md`, and the palettes have three colour problems to fix.

Usability and ease of use would both be 9 once the missing states are added (fix 1). Nothing else is capped: every edge works on both displays, and every panel stays on screen.

## How it was reviewed

- Playwright with Chromium 1148, at 1440 px and at a real 390 px mobile viewport, device scale 1 to 4. Scripts and captures are in `/tmp/orchid-review-r1` (nothing was written to the worktree except this file and `review-r1.json`).
- Looked at zoomed crops of the bar on all four edges of both displays in dark and light, each of the ten panels, the fourteen panel states, the ten capsule states at 4x, the Bench card and the three layout notices, and all six palettes in dark and light.
- Measured: page overflow (none at either width), console errors (none), network (Google Fonts only), island, window and camera geometry, the position of all seven panels on all eight edge and display combinations, text and icon contrast from tokens and from rendered pixels, and colour separation under simulated protanopia, deuteranopia and tritanopia (Machado matrices, distance in OKLab × 100; under about 10 is hard to tell apart at icon size).
- Tested: Workspace switching by click, arrows, Home, End and Enter; hover timing; pinning; Esc; click outside; calendar paging; slider; mute; outputs; layout picker; Refresh; Run a Bench; Change layout; Tab order and focus rings; Reduce motion.

## What works

- **Edges.** Islands stay separate on every edge. On the MacBook top edge the Workspace islands sit 6 px either side of the camera; the clock island is centred to the pixel on the other edges. Islands and windows now share the 10 px edge.
- **Panels.** All 56 panel placements stay on screen, 6 px from the bar. A bottom bar opens upwards, side bars open sideways and top-aligned, and the panel is clamped to the rail's end when it would overflow.
- **Round-3 nitpicks.** The moon is clear of every island on every edge, the 10 px edge matches the windows, and each panel takes its reading's colour.
- **Interaction.** Hover opens after 140 ms, moves between readings in 60 ms, stays while the pointer is on the panel and closes 280 ms after leaving. Click pins, a second click closes, Esc closes and returns focus, a click outside closes. The calendar pages through real months with correct ISO weeks (December 2025, February 2027 checked), and Today is disabled on the current month. Focus rings are a clear 2 px ring, 2 px off the shape.
- **Reduce motion.** No animation or transition runs.
- **Contrast.** Every palette's ink, muted ink, three accents and three state colours reach 4.5:1 on the panel and the island, and text on the filled Workspace reaches 5.2:1 or more.

## Missing `PANELS.md` items

1. **AI usage, lowest balance:** only the warning ring (24%) is shown. The fine, bad and stale (faded, dashed arc) rings and "AI —" are absent.
2. **Battery panel with no battery:** the "No battery" card is absent. The coverage table says the reading is absent, but the brief asks for the panel state.
3. **Overview, "No Workspaces"** is absent (only "Loading Workspaces…").
4. **CPU, "No samples yet":** the measuring state draws an empty chart with no message.
5. **Narrow display clock:** it still shows "Mon 14" although the caption and `PANELS.md` say the date is dropped.
6. **Workspace switch motion:** the spec says the fill glides, but nothing animates in the bar when the Workspace changes (no transition or animation was running 50 ms after a switch), and the windows are replaced without moving. The brief asks for the theme's motion on a switch.
7. Not required by the brief's states list, but in `PANELS.md` and not shown: Bench "Cancelled" and "Finishing current step…", and the AI Refresh error alert.

## Fixes

1. **[usability, ease of use] States sheet (`app.js`, `CAPSULES` and `PANEL_STATES`; `data.js`).** Add the items above: three more lowest-balance capsules (fine, under 10%, stale with a dashed arc) and "AI —"; a Battery panel with "No battery"; an Overview with "No Workspaces"; "No samples yet" in the CPU measuring chart; and make the narrow clock match its caption (drop "Mon 14", or change the caption if the app now keeps a short date). This removes the cap.
2. **[polish] Current Workspace fill (`.bar-workspace[aria-current]`).** Make the fill glide to the new slot as the spec says: one shared marker moved with `transform` over about 190 ms with the `spread` overshoot, and no transition under Reduce motion. Today the fill jumps. In the live desktop also keep the `.win` elements and move them, so their existing 320 ms transition runs.
3. **[palettes, usability] Warning is not distinct from the accents in two palettes.** Marigold light: `accent` #95600c against `warn` #925206 is 4 apart (dark: 9), so the current Workspace, the CPU icon and every warning share one colour. Eucalyptus: `accent2`, which fills the AI meters, against `warn` is 7 in light and 10 in dark, and 3 for protan and deutan eyes, so a behind-pace meter cannot be told from a normal one. Give the behind-pace fill a cue that is not colour: `.bar-ai-meter` fill with `background-image: repeating-linear-gradient(135deg, transparent 0 3px, rgb(0 0 0 / 22%) 3px 5px)`. Then move Marigold's `accent` away from amber until the pair reaches 12 in both modes. I did not test replacement values; a dark yellow at 4.5:1 on white is always close to amber, so in light the lead may need to be a deeper orange or the hatch has to carry the difference.
4. **[palettes, usability] Bad reads as ordinary ink for protan eyes in every light palette.** `bad` (#841635 and its five siblings) is 2 to 7 from `ink` under protanopia, so "9%" or "8%" in bad looks like any other figure. A brighter red is not the answer: #c2183f reaches 12 from ink but falls to 4 from `warn` for deutan eyes. Add a shape instead: set bad figures at `font-weight: 700` and put the warn triangle (10 px, `bad`) before the value in the AI hero, the limit row and the Battery hero. The low battery glyph in the bar already has its own shape.
5. **[usability] AI usage by provider (`.bar-ai-reading`).** The tone of an account is carried only by a 1.5 px arc round a 16 px mark; at 8% the red arc is about 4 px long and the figure stays in ink, while a low battery turns its figure red. Colour the figure: `.bar-ai-value` takes `warn` under 30% and `bad` under 10%, as the ring already does. Do the same for the "24%" beside the lowest-balance ring.
6. **[polish] MacBook, left and right (`.oc[data-under]`, `page.css`).** The rail starts at y 32, touching the menu bar strip, while the windows start at 42. Set `top: 42px` so the rail keeps its 10 px margin and lines up with the windows, as its bottom end already does.
7. **[polish, usability] Small text below 4.5:1 in light.** Measured on the Original palette; the other five are within 0.2:
   - Chart axis labels ("100%", "50%", "36 GB"): #867a9b on #fdfaff, 3.85:1. Use `inkMuted` (#685a82, 6.0:1) or #746889 (5.0:1).
   - Stale AI value in the bar ("90%"): #877d96, 3.6:1. Fade no further than #756a87 (4.7:1); the dimmed ring already says stale.
   - "Unlimited" on its track: `ok` #146d71 on #d4d6e0, 4.2:1. Use #0f5f63 (5.1:1) or lighten the track.
   - Bench subtitle ("Opening app…"): #847b94, 3.9:1. Use `inkMuted`.
   - Days outside the month: 2.4:1 in light and 3.05:1 in dark. They are meant to recede, but #8d829f (3.5:1) in light keeps them legible.
8. **[polish] AI limit row under 10% (`aiWarn` state).** The meter fill is bad red but its "8%" is warning amber, because behind pace recolours the value. Bad should win: under 10% the value takes `bad`.
9. **[ease of use] Focus when a panel opens (`mountPanel`, `app.js`).** Focus stays on the capsule. `PANELS.md` says Sound focuses its slider and CPU, Memory and AI usage focus their title; without it the arrow keys do not move the slider after opening Sound from the keyboard.
10. **[ease of use] Hover stops working after choosing a Workspace in the Overview (`app.js`, card click handler).** `pinned` stays true after `closePanel`, so readings no longer open on hover until you click empty space. Set `pinned = false` there.
11. **[usability] Hit areas.** Workspace slots are 26 × 26 and readings are 26 high inside a 34 px island. Extend each with `::after { content: ""; position: absolute; inset: -4px -1px; }` so the whole island height is clickable.
12. **[cleanliness] The round pill at the start of the first island.** It has the shape and backing of a slot but is not a button and has no label or tooltip. Either make it the Overview trigger or draw it without the round backing so it reads as a mark.
13. **[cohesiveness] Battery panel.** The header icon is always `ok`, but the gauge and the chip dot are the main accent, and the icon stays green when the battery is low. Take the gauge and icon from the state: `ok` when charging or full, `bad` when low, and the accent only for the "On battery" bars in the history.
14. **[polish] Pace marker at 100% (Codex, Session 5 h).** The 2 px marker sits past the rounded end of the track. Clamp it: `left: clamp(1px, var(--pace), calc(100% - 3px))`.
15. **[polish] Display awake note.** "Keeping the display awake for 45 min" breaks before "min". Add `text-wrap: balance` or a non-breaking space between the number and the unit.
16. **[polish] Side edges in light.** With no shadow, the island (#fbf6fd at 94%) is held against the pale Petal wallpaper by a 0.5 px line at 16%. Raise it to `0 0 0 1px` at 12% of ink on rails.
17. **[polish] Layout notice, in the bar, on an external display.** The notice replaces the whole first island, so the front app and AI usage vanish for 1.2 s. Replace only the Workspace numbers, as `PANELS.md` describes, or centre the notice in the island and keep the app and AI readings.
18. **[palettes] Good against warning for deutan eyes in dark.** `ok` and `warn` are 9 to 11 apart in all six dark palettes (Eucalyptus 9). They are also told apart by words and icons in chips, so this is a nitpick: moving `warn` towards orange (#f2b23c) raises it to about 13.
19. Nitpick: on a phone the AI hero name "Claude · Personal · Session 5 h" wraps to two lines beside "58% left". Let the percentage drop below the name under 360 px.

## Palettes

All six read as designed palettes with their own hue relationships, not rotations of one: Sakura swaps the roles (pink leads, wisteria second), Hydrangea is a cool analogous set, Eucalyptus and Marigold bring a warm second colour against a cool or warm lead, and Anemone is near monochrome with two small tints. The wallpapers are redrawn from each palette and look intended. Text and icon contrast passes on tokens in all twelve variants. The score is 8.5 because of fixes 3, 4 and 18, and the light small-text values in fix 7.

| Palette | Dark | Light |
| --- | --- | --- |
| Original | Good. Peach against warning is 9, tolerable because they never share a role. | Good. Bad against ink is 6 for protan eyes. |
| Sakura | Good. | Pink lead against bad is 15; fine. Bad against ink is 5 for protan eyes. |
| Hydrangea | Good. CPU and Memory icons are 6 apart, which suits the palette. | Sea blue equals good (3); harmless. |
| Eucalyptus | Terracotta against warning is 10, and 2 for tritan eyes. | Terracotta against warning is 7, and 3 for protan and deutan eyes. |
| Marigold | Honey against warning is 9. | Lead equals warning (4). |
| Anemone | Good. | Dusty rose against bad is 10; bad against ink is 7 for protan eyes. |

## Page and sample data, not the theme

- **Phone, live desktop.** At 390 px the desktop is drawn at half size (6.5 px text) and scrolls 398 px past its right edge into an empty frame, because the scroll width is the unscaled 1512 px. Give `.fit` an inner wrapper sized to `W × scale`. The close-ups below it are at real size and work well.
- Dragging the slider changes the panel's value but not the bar's "45%".
- The mute button keeps the tooltip and label "Mute" after it is pressed; it should say "Unmute".
- Bench "Problems" shows "5 / 5" with "2 problems"; the count should be lower.
- The cup's steam animates for as long as the display is kept awake. This is the app's shipped behaviour, though `docs/standards/design.md` says nothing moves at rest.

## Wording (shipped text, not scored)

- Battery panel: the title "Battery" has the subtitle "Battery".
- AI usage, limited checks: "Claude has limited usage checks. Nimble will try again in 12 minutes." where `PANELS.md` has "Claude is limiting usage checks, so Nimble is waiting." and "Next check at 10:52."
- AI usage, no accounts: "Add accounts to check in AI usage settings." where `PANELS.md` has "Add accounts to check on the Workspace bar page."
- AI usage, signed out: "Run claude and sign in again." where `PANELS.md` has "Sign in with Claude Code to check limits."
- The AI panel's legend shows "Behind pace" when no limit is behind pace.
- Column heading "Even pace" where `PANELS.md` lists the meter column without a name; this one is an improvement.
