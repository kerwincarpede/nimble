# Overdrive theme: build against prototype, and final scores

This is a review of the built theme, not of the prototype page. I rendered the production build (`src/nimble/dist`, built after commit `e1d77b97`) in headless Chromium with a fake backend and the same sample data as the prototype, and compared it with `index.html` for every panel, state, edge and display in dark and light. I also read the supplied build, real-app and paired captures.

**Result: the build matches the prototype, and the theme is ready to ship.** Five categories are at 9.5. Usability and palettes are at 9 for two small measured faults, both in fixes 1 and 2 below. Nothing from `PANELS.md` is missing in a way that caps a score.

## How it was checked

- **Styles.** For all ten panels (Overview, CPU, Memory, AI usage, Battery, Sound, Clock, Network, Bluetooth, Teams), dark and light, I compared every element's computed style and box between prototype and build. The bar got the same comparison on the top, notched top, bottom and left edges; the right edge and the light sides were compared by eye.
- **Renders.** Six palettes × dark and light × 26 panels and panel states, plus five bars each (default, AI trouble, lowest balance, bar error, left rail), at 1×, 2× and 3×. The 32 panel states were compared by eye, not style by style.
- **Contrast.** 43,356 text nodes and icons across 372 captures were measured against the surface they sit on (4.5:1 for text, 3:1 for icons and meters). Meter, track, marker and breakdown colours were resolved from the build's variables on all twelve palette sides and measured separately.
- **Behaviour.** Keyboard focus on the bar and inside panels, hover, an open capsule, the CPU chart readout by arrow keys, the calendar's paging and Today button, and the volume slider.
- **Not checked.** Motion was read in code, not recorded. The Bench fast-run flash was not captured. Windows and macOS were not rendered; only Linux real-app captures exist.

## Scores

| Category | Score | Why it is not 9.5 |
| --- | --- | --- |
| Visual appeal | 9.5 | |
| Polish | 9.5 | |
| Cohesiveness | 9.5 | |
| Cleanliness | 9.5 | |
| Usability | 9 | The Memory breakdown track has parts under 3:1 on every light side, and the signed-out provider mark is under 3:1 on seven of the twelve palette sides (fixes 1 and 2). |
| Ease of use | 9.5 | |
| Palettes | 9 | In Chrome the Memory breakdown's four parts read as two: Apps and Wired are the same tone (fix 1). |
| **Minimum** | **9** | |

Every other measured text, icon and meter passes, on the open and hovered capsule too. The two faults are confined to one track in one panel and one 13 px mark in one state, which is why they cost half a point each and no more.

## Differences between build and prototype

The prototype's frames are taken from the build's own DOM and CSS, so the two agree almost exactly. Across ten panels in dark and light the element counts, computed styles and boxes are identical apart from these:

| Where | Prototype | Build | Cause |
| --- | --- | --- | --- |
| Battery panel height | 455.8 px | 447.8 px | The prototype's `page.css` styles the visually hidden `h3.bar-device-facts-heading` and gives `figcaption` an 8 px bottom margin. The prototype shows 8 px more space between the history axis and the health list. |
| Clock panel, hidden month heading | line-height 16.9 px | 17.55 px | The same page styles leaking into a hidden heading. Nothing visible changes. |
| Font family string | adds a `"Geist Mono"` fallback name | bundled variable font | The same font renders. |
| Bar item positions | 1920 px display | 1440 or 1512 px captures | Display width only. |

All three style differences are faults in the prototype page, not in the theme. The build is the correct one. To make the page honest, scope `page.css` so its `h3` and `figcaption` rules do not reach inside `.bar-panel`.

No difference was found in: the band (30 px top and bottom, 32 px on a notched top, 46 px rails), the wedge and its 17 degree lean, capsule dividers, meters, the clock block, panel placement on any edge, the accent edge on the side away from the bar, the notch gates, Bench progress, the layout notices, or any of the six palettes.

The real-app Linux captures (top dark with CPU open, bottom light with Memory open) render the same theme with live data. The black around the panel is the uncomposited test desktop.

## PANELS.md checklist

| § | Item | Build | Notes |
| --- | --- | --- | --- |
| 0 | Panel rules: one panel at a time, hover open and close delays, anchoring, 6 px gap, kept inside the screen, Tab and arrow keys | Present | Delays are in `hover.ts` (140, 60 and 280 ms); keys in `keyboard.ts`. Panels open down, up and sideways correctly on all four edges. |
| 1 | Workspace switcher: current, showing elsewhere, occupied, empty, overflow "+N", management off, tooltips, labels | Present | Tooltip and label text checked in `WorkspaceButtons.tsx`. |
| 2 | Overview panel: cards, Current and Showing badges, shortcut keys, layout picker, arrow keys | Present | The app now draws a layout silhouette, not window tiles with app initials and tooltips, and "Empty" is text. `Overview.tsx` is unchanged on this branch, so this is app behaviour and `PANELS.md` is out of date here. |
| 3 | Front app: icon and name, icon only when narrow or on a rail | Present | |
| 4 | CPU capsule and panel: meter, redline, history, average, peak, per-core bars, top apps, footer button, loading and unavailable states | Present | The chart is a keyboard slider with a readout ("4 s ago: 24%"). |
| 5 | Memory capsule and panel: pressure levels, breakdown, history, top apps, swap | Present | See fix 1 for the breakdown track. |
| 6 | AI usage capsule: by provider and lowest balance; ok, warn, bad, stale, sign-in, waiting, error, none | Present | Lowest balance now has warn and stale tiles as well. |
| 7 | AI usage panel: lead block, limits, pace marker and key, plan, resets, alerts, Refresh, sign-in | Present | Refresh is reachable by Tab. |
| 8 | Battery: charging, low, full, no battery; history, health facts | Present | |
| 9 | Sound: slider, mute, outputs, error | Present | The slider takes focus on open and shows a ring from the keyboard. |
| 10 | Clock: time and date wedge, calendar, paging, Today, awake cup | Present | Today is disabled on the current month and enabled elsewhere. On a narrow display the app keeps a short date ("Mon 14"); `PANELS.md` says no date. App behaviour. |
| 11 | Bench progress: running, finishing, done, cancelled, problem with Details, notched display | Present | The fast-run flash was not captured. Its rim comes from base `bench.css` (nitpick 9). |
| 12 | Layout notices | Present | The app now has three styles (drop, in the bar, all), each shown on both displays. The four shapes named in `PANELS.md` no longer exist as such. |
| 13 | Bar error, percentages off, icons-only, narrow display | Present | The error text is cut at `min(220px, 12vw)` by base `bar.css`. App behaviour. |
| 14 | Edges and displays: top, bottom, left, right; external and notched | Present | Nothing sits behind the camera. |
| 15 | Widgets not yet built | Out of date | Network, Bluetooth and Teams now exist, with capsules, panels and states, and the theme covers all three. |

**Missing: nothing.** Sections 2, 10, 12 and 15 of `PANELS.md` describe an older app and should be brought up to date, but that is a docs task, not a theme one.

## Round 3 fixes, checked

Read after the scores above were set.

| # | Round 3 fix | Status in the build |
| --- | --- | --- |
| 1 | Open and hovered capsule band from 12% to 6% | **Done.** `color-mix(in oklab, var(--bar-ink) 6%, transparent)` on capsules, hovered Workspaces and keyboard focus. Every tone on the band measures 4.6:1 or better for text across all twelve sides. |
| 2 | Clock wedge keeps full accent when open or hovered | **Done.** The wedge stays `var(--bar-accent)`; open draws a 2 px line in the wedge's text colour; hover draws it at half opacity. |
| 3 | AI lead block's lone "h" | **Done.** The name spans the block on one line (342 px) and the value sits on the caption row. "Antigravity · Personal · Claude Sonnet" fits with no overflow. There is no `text-overflow: ellipsis`, so a longer name would be cut without a mark (nitpick 7). |
| 4 | Weak Wi-Fi glyph | **Done.** The dot is 6.2 to 9.1:1 and the inner arc 3.9 to 6.3:1 on the six sides measured; the outer arcs are drawn at .42. |
| 5 | Three muted tones | **Done.** Chrome light `#4b535f`, Gulf light `#43596b`, Paddock light `#4b5846`. |
| 6 | Warn against accent: spec wording and a clearer split | **Done.** The spec now says the split cell and marker tell warn from accent in Original and Volt. AI meters are 10 px high like the others. |
| 7 | Lowest-balance warn and stale tiles | **Done.** Both are in the prototype and in the build captures. |

Nitpicks 9, 10 and 11 from that round (rail volume glyph at 14 px, footer buttons hugging the left, space after the behind-pace arrow) are also done.

## Fixes, most important first

### Real defects

**1. Memory breakdown parts cannot be told apart in Chrome, and two are too faint on light (usability, palettes).**

- Element: the Memory panel's breakdown track and its legend swatches (Apps, Wired, Compressed, Cached).
- Property now: Wired `color-mix(in oklab, var(--p-meter) 45%, var(--p-ink))`, Compressed `color-mix(in oklab, var(--p-meter) 62%, var(--p-surface))`, Cached `color-mix(in oklab, var(--p-ink) 42%, var(--p-surface))`.
- What is wrong: in Chrome the meter colour is close to the ink (1.6 to 1.7:1), so Apps and Wired come out the same white in dark and the same black in light. On light sides Compressed is 2.2 to 2.9:1 against the surface in Original, Volt, Afterglow and Gulf, and Cached is 2.3 to 2.9:1 on every light side and 2.5:1 in Chrome dark. Cached is 1.6 to 2.2:1 against the free track beside it.
- Value: stop deriving all four from two colours and add a cue beyond tone, as the theme already does for warn and stale:
  - Apps: `var(--p-meter)`, solid.
  - Wired: `var(--p-meter)` with a diagonal hatch, `repeating-linear-gradient(-45deg, var(--p-meter) 0 2px, var(--p-surface) 2px 4px)`.
  - Compressed: `color-mix(in oklab, var(--p-ink) 60%, var(--p-surface))`, solid. This measures 3.4 to 5.9:1 against the surface on all twelve sides.
  - Cached: the same tone, hatched the same way.
  - Give each legend swatch the same fill as its part.
- Why: meters must hold 3:1, and a four-part track that reads as two parts is wrong information. I did not render this change; check it in Chrome and Original, dark and light, at 1×.

**2. The signed-out provider mark is under 3:1 (usability).**

- Element: `.bar-ai-provider-balance[data-state="signin"] .bar-ai-mark` and `.bar-ai-monogram`, in the bar and in the AI panel.
- Property now: `opacity: 0.55`, from base `ai-usage.css`, on a mark the theme colours `var(--bar-ink-muted)`.
- What is wrong: the mark measures 2.24 to 2.40:1 on every light side and 2.70:1 in Chrome dark.
- Value: override in `overdrive.css` with `opacity: .75`. At .7 the mark is already 3.1:1 or better on all twelve sides.
- Why: icons must hold 3:1. The 2 px warn slash already says "signed out", so the mark does not need to fade this far to make the point.

### Nitpicks

None of these holds a score down.

3. **Open capsule line on a bottom bar and on rails.** `[aria-expanded="true"]::after` always draws `inset 0 -2px 0 var(--bar-accent)`, the bottom edge. On a bottom bar that is the screen edge, away from the panel; on a rail it sits under the capsule, not on the panel's side. Use `inset 0 2px 0` on a bottom bar, `inset -2px 0 0` on a left rail and `inset 2px 0 0` on a right rail, so the line always faces the panel.
4. **Open clock in dark.** The 2 px line in the wedge's text colour is nearly the colour of the desktop below, so the wedge only looks 2 px shorter. Inset the line 3 px from the wedge's bottom edge so accent shows on both sides of it.
5. **Lit cells against the unlit track** are 2.77:1 in Original light and 2.76:1 in Volt light, and 2.15:1 on a hovered or open capsule, where the track darkens to 26% ink. Lit cells are 3.9:1 against the surface, so the reading is not lost. Lighten the two tracks a step, or darken the hovered track to 20% ink on light sides only.
6. **Paddock light redline.** The bad cells are 1.36:1 against the green lit cells beside them, a red and green pair at equal lightness. The number turns red too and the redline is always the last two cells, so the state is not lost. A 1 px surface gap before the redline would mark it for everyone.
7. **AI lead block name** has `overflow: hidden` and `white-space: nowrap` but no `text-overflow: ellipsis`. Add it so an overlong account name is not cut mid-letter.
8. **At 1×** the 23 px AI meters and the hollow stale cells go soft, since a 1 px gap on a slant falls between pixels. The rail clock's "Mon 14" (10 px, `letter-spacing: -.05em`) is tight; `-.02em` would ease it.
9. **Bench fast-run flash.** The rim in base `bench.css` has a hard-coded green glow, `0 4px 12px -4px rgb(63 207 142 / 0.65)`, in a theme with no glows. Override `.bar-bench-fast-rim` with `box-shadow: inset 0 -3px 0 var(--theme-ok)`. Not captured; read from code.
10. **Charging bolt on light.** The bolt in the 22 px battery glyph is hard to pick out. Draw it in `var(--bar-ink)`.
11. **"All" layout notice** hangs flush with the screen's left edge while the drop notice hangs about 21 px in. Give both the same inset.
12. **Muted volume** still shows "46%" at full strength beside the muted icon. `PANELS.md` accepts this. Drawing the number in `var(--bar-ink-muted)` while muted would say it twice.
13. **Prototype page.** Scope `page.css` so it does not restyle headings and captions inside `.bar-panel` (see Differences).

## What would bring each category to 9.5

- **Usability:** fixes 1 and 2.
- **Palettes:** fix 1.
- Visual appeal, polish, cohesiveness, cleanliness and ease of use are at 9.5 now.

## Captures

In `.playwright-mcp/fidelity/review/` (ignored by Git): `build/` (the build per palette and scheme, with the contrast audit as JSON), `proto/` (the prototype per palette and scheme), `sheets/` (contact sheets, among them `memory-tracks.png` for fix 1), `extra/` (1× and 3× renders, hover, focus, open capsules, and `vars.json` with the resolved colours), and `r3/` (weak Wi-Fi and the long AI name).

## Final scores

A fresh review of the build after commit `84b8a137`, scored before reading anything above. I looked at the supplied build captures for every edge, panel, state and palette in dark and light, notched and not, at 1× and at 2× to 3× crops, beside the prototype frames in `.playwright-mcp/fidelity/pairs/`, and at the real-app Linux captures. Contrast was measured from pixels in the build captures and from the palette values, which are identical in `palettes.json` and the prototype's `palettes.js`.

**Result: ship it.** Every category is at 9.5. Only nitpicks remain, and none of them needs fixing first.

| Category | Score | Note |
| --- | --- | --- |
| Visual appeal | 9.5 | |
| Polish | 9.5 | |
| Cohesiveness | 9.5 | |
| Cleanliness | 9.5 | |
| Usability | 9.5 | |
| Ease of use | 9.5 | |
| Palettes | 9.5 | |
| **Minimum** | **9.5** | |

Nothing is at 10 because of the nitpicks listed below.

### Build against prototype

I found no visible difference in the theme itself: the band, wedge, dividers, meters, rails, notch gates, all ten panels and their states, Bench progress, the three layout notices and the six palettes match frame for frame. The only differences are in the framing, and none is a finding:

- Backdrops and crops differ, and the prototype draws a system menu bar beside the notch when the bar is on another edge.
- In the build's left and right edge captures the tall CPU panel runs off the bottom of the frame. That is the capture harness. The real app keeps the panel on screen (`real-app/left-dark-cpu.png`).

### Contrast measured

- Muted text is 5.9:1 or better on the surface and 5.3:1 or better on headers and filled blocks, on all twelve palette sides.
- Text on the accent (wedge, current Workspace, Current badge, panel titles) is 4.5:1 or better. Original light (4.53:1) and Volt light (4.57:1) pass with no room to spare, so do not lighten either accent.
- Lit meter cells are 3.9:1 or better against the surface. The computed light warn fill (`--od-warn`) is 3.4 to 3.8:1 on the surface and 3.1 to 3.4:1 on the lead block's fill; warn text is 5.2:1 or better.
- A stale AI reading in the bar is 5.2:1 or better for the number and 3.8:1 or better for the provider mark. The disabled Today button is 5.6:1.
- On an open capsule, text and meters keep the figures above, since the band is only 6% ink.

### Earlier fixes

| # | Fix | Status |
| --- | --- | --- |
| 1 | Memory breakdown parts | **Done.** Apps is solid accent, Wired is striped accent, Compressed is a solid 60% ink tone and Cached is the same tone striped, with matching legend swatches. All four read as separate parts in every palette, Chrome included (`final/memory-breakdown-palettes.png`). Compressed measures 3.4 to 5.9:1 against the surface. |
| 2 | Signed-out provider mark | **Done.** `opacity: .78`, which is 3.6:1 or better on all twelve sides. |
| 3 | Open capsule line faces the panel | **Done.** `--od-open` changes with the bar's side. |
| 4 | Open clock line inset | **Done.** Accent shows on both sides of the line, in dark and light. |
| 6 | Paddock light redline | **Done.** A surface gap sits before the redline cells. |
| 7 | AI lead block name ellipsis | **Done.** |
| 13 | Prototype page styles | **Done.** `page.css` no longer reaches inside the theme. |

Nitpick 10 (charging bolt on light) is also done: the bolt is drawn in ink and is clear in both schemes. Half of nitpick 5 is done: a hovered or open capsule's track is now 20% ink.

The `PANELS.md` checklist above still holds against the new captures. Nothing is missing. The Overview silhouettes, the short date on a narrow display, the three notice styles and the Network, Bluetooth and Teams widgets are app behaviour that `PANELS.md` has not caught up with.

### Nitpicks left

None holds a score down. The first two are new.

1. **Muted volume slider on light.** Element: `.bar-device-volume-row input[type="range"][data-muted]`. Property: `filter: grayscale(1) opacity(.6)`. The lit cells measure 2.3:1 against the surface in Original light (4.3:1 in dark). Value: `opacity(.8)`, about 3.2:1. The muted icon and the printed "46%" already carry the state, so the cells need not fade below 3:1. I did not render this change (`final/sound-muted-light-slider.png` shows it as it is now).
2. **Peak cell in Paddock dark and Volt dark.** Element: `.bar-system-columns i[data-peak]`. It is drawn in ink, which is 1.06:1 against Paddock dark's cream cells and 1.16:1 against Volt dark's, so the marker disappears into the column (1.4 to 1.6:1 in the other dark palettes). The "peak 74%" label and the column's height still say it. Value: keep the ink colour and set the cell apart by shape, for example a 1 px `var(--p-surface)` line through its middle, as the warn cells have.
3. **Bench fast-run flash** (earlier nitpick 9). Base `bench.css` still gives `.bar-bench-fast-rim` a green glow, and the theme has no override. Value: `box-shadow: inset 0 -3px 0 var(--theme-ok)`. Read from code, not captured.
4. **"All" layout notice** (earlier 11) still hangs flush with the left screen edge while the drop notice hangs about 21 px in.
5. **Lit cells against the unlit track** (earlier 5) are still 2.8:1 in Original light and Volt light. They are 3.9:1 against the surface, so the reading holds.
6. **Layout notice glyphs** keep slightly rounded corners in a theme that is square everywhere else. Square them off, as the Overview silhouettes are. I did not check which property rounds them.
7. Earlier nitpicks 8 (the rail date's `letter-spacing: -.05em`, softness of the 23 px AI meters at 1×) and 12 (the muted "46%" at full strength) are unchanged.

### Not checked

Motion was read in code only: the theme uses the `snap` effect, and `motion.css` turns every transition off under reduced motion. Hover was not captured. Windows and macOS were not rendered.

New captures are in `.playwright-mcp/fidelity/final/` (ignored by Git).

### Fixed after this review

Nitpicks 1, 2 and 3 were fixed once the scores were in. The muted slider fades to 80%, a line runs through the peak cell, and the Bench flash uses the palette's own ok colour. The scores above were given before these changes.
