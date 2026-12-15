# Halo · expanding island

[Open the prototype](index.html). It loads with the AI usage details open on the MacBook. Use **Details** to compare the v2 separate panel with the expanding island on the same desktop. Then try each **Edge**, and **External** for the floating island.

## What changed from v2

- Details open by growing the island itself into one outline: a T-shape with concave fillets when the panel is narrower than the bar, or one slab when it is as wide or wider. The row never moves. The body grows below a top bar, above a bottom bar, or beside a side bar.
- The body is always centred on the island's centre line, so on a MacBook it is centred on the camera. The housing keeps its 10 pt concave shoulders, and its bottom corners grow from 14 to 24 as it opens.
- The separate panel's gradient border is gone. See the rim decision below.
- Motion: opening takes 240 ms on `cubic-bezier(0.2, 1.25, 0.32, 1)`, with about 2% overshoot. Switching takes 220 ms on easeOutQuint with a crossfade. Closing fades the content in 70 ms, then shrinks the shape over 200 ms. Content fades in from 45% of the morph. Reduced motion makes every step instant; Chrome reports 0 running animations after an open.
- Interaction: 140 ms to open on hover, 60 ms to hand off along the bar and 280 ms of grace. A click pins the details. Esc closes them and returns focus to the trigger. The arrows walk the bar and switch the open details. ↓ (toward the details) moves focus in, onto the title or the Sound slider. ⌥B, ⌥A/P/M/E/S/D and ⌥W also work.
- Every panel from PANELS.md is shown at its maximum width (Overview 720, AI 400, CPU 380, Memory 380, Battery 340, Sound 320 and Clock 312), live and in a 28-scene gallery.
- The page includes implementation notes mapped onto `BarFace.tsx`, `PanelHost.tsx`, `themes.css`, `theme-panels.css`, `glass.ts`, `barMotion.ts`, `notchPath.ts`, `placement.rs` and `macos.rs`.

## Rim decision

**The floating island keeps its own 1 pt rim, dimmed while open: 55% to 28% in Dark and 75% to 40% in Light. The camera housing has no rim once it grows: 60% to 0.**

A 94% floating surface over dark windows needs an edge, and the island already has this one. Tracing the grown outline with it keeps the shape reading as one object. Dimming it stops a large shape from turning into the bright frame the owner disliked. The housing is hardware, black growing out of black, so a coloured edge would make the camera look drawn.

## Checks run

These ran in headless Chrome with playwright-core. Screenshots are in `.playwright-mcp/expand/`.

- **Widths.** At 1440 and 390 px, `scrollWidth` equals the viewport. Wide stages scroll inside their own boxes.
- **Network.** The page loads only from fonts.googleapis.com and fonts.gstatic.com. There are no image files and no console errors.
- **Pointer and keyboard journey.**
  - The details stay shut at 100 ms of hover and open by 160 ms.
  - Moving to the next icon hands off, and the pointer can move into the body without closing it.
  - The details are still open 200 ms after the pointer leaves and closed at 400 ms.
  - A click pins them. → switches CPU to Memory, and ↓ focuses the title.
  - Esc closes the details and focuses Memory. ⌥S focuses the slider after ↓, ⌥W opens the Overview, and a click outside closes it.
  - Both motion modes pass.
- **Mid-morph frames.** Open, switch and close were captured mid-flight.

## Scores

| Category | Score | Note |
| --- | ---: | --- |
| Visual appeal | 9.6 | The housing growing around the camera, with its fillets and larger corners, reads as hardware. Light External keeps v2's look. |
| Polish | 9.5 | No console errors and no page scroll at 390 px. Reduced motion is clean, and clipping, nbsp durations and calendar dimming are handled. |
| Cohesiveness | 9.6 | One shape engine draws the live bar, the 1× stage, the gallery and the motion stage. One timing table drives the cards, the timeline and the bar. |
| Cleanliness | 9.5 | The panel rim and the gap are gone, with a faint hairline only where the body is a full slab. |
| Usability | 9.5 | There's no gap to cross. Pins, Esc, arrows, ↓ into details and the shortcuts work. Every inventory field and state is reachable from Scenario. |
| Ease of use | 9.5 | The page opens with details showing, and one toggle compares against v2. Each scenario loads its state and opens its details. |

## Remaining weaknesses

- **The body is centred on the camera, not the trigger.** Details for the leftmost AI ring open about 300 pt from it. The trigger keeps its hover fill, but nobody has tested this with users. On a side rail, the body centres on the rail's middle too.
- **On a phone, the 1× close-up shows mostly windows.** You scroll sideways to reach the capsules, and the Overview at 720 pt also needs a sideways scroll. The scaled desktop above it shows the whole picture.
- **Some shipped pieces are left out.** On a MacBook, side and bottom bars use the floating island and don't show the shipped notch tab. Bench progress and the layout notice aren't drawn. Both stay hidden while the island is open, as today.
- **The prototype's shadow isn't production-ready.** It's a CSS blur on a full-display SVG, which is fine here but not for the app. The engineer should use the existing `--halo-shadow` box shadow on a row-sized element and a cheaper shadow for the body.
- **The gallery is heavy.** It builds 28 full desktops, which takes about a second on first load.
- **The overshoot is subtle.** At 2% it shows on tall panels (about 10 pt) and is almost invisible on small ones. Reviewers may want 3–4%.
- **The biggest build risk is the window frame.** The native window must already be at the union of the old and new sizes before a switch morph starts, and must shrink only after it settles. Today `show_detail`, `fit_detail` and `shrink_detail` each set the frame as soon as their IPC lands, and `barPanelFit` arrives after the content renders. Click-through and pointer-leave must also treat the transparent pixels beside a T's body as outside.
