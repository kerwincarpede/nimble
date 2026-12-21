# Workspace bar themes: Opus, round 1

All four themes cover every edge on both displays, all seven panels and two procedural wallpapers each, and the work would sit between 8 and 9.5 on its own. The caps bring every theme to 7 in four categories: the Bench hangs 130 px off-centre on the notched MacBook and draws its name over the camera, and 13 PANELS.md items are missing or wrong in every theme (14 in Pebbles, whose +N label is invisible, and in Tide, whose charging state is not green). No theme reaches 9.5 in every category.

Scores are capped at 7 where `PANELS.md` items are missing. The second table shows what each category would score without the caps, so the next round can see where the design itself stands.

## Scores

| Theme | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Minimum | Missing or wrong |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Bead (`opus-bead`) | Minimal | 8.5 | 7 | 7 | 9.5 | 7 | 7 | **7** | 13 |
| Pebbles (`opus-pebbles`) | Minimal | 9 | 7 | 7 | 9.5 | 7 | 7 | **7** | 14 |
| Ember (`opus-ember`) | Riced | 9 | 7 | 7 | 9 | 7 | 7 | **7** | 13 |
| Tide (`opus-tide`) | Riced | 9 | 7 | 7 | 9 | 7 | 7 | **7** | 14 |
| AI usage, rethought | | 9 | 8.5 | 9.5 | 9 | 7 | 7 | **7** | 4 |
| Page | | 9 | 8 | 9.5 | 8.5 | 8.5 | 9 | **8** | |

Themes at 9.5 or more in every category: **0 of 4**.

### Without the caps

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use |
| --- | --- | --- | --- | --- | --- | --- |
| Bead | 8.5 | 8.5 | 9 | 9.5 | 8.5 | 9 |
| Pebbles | 9 | 8.5 | 9.5 | 9.5 | 8 | 8.5 |
| Ember | 9 | 8 | 9.5 | 9 | 9 | 9 |
| Tide | 9 | 8.5 | 9.5 | 9 | 8 | 8.5 |
| AI usage, rethought | 9 | 8.5 | 9.5 | 9 | 9 | 9 |

## Why the caps apply

- **Polish and cohesiveness, 7, every theme.** On the notched MacBook the Bench hangs 130 px off-centre with the bar on top, left or right. Its plate, name and mode are drawn over the camera, and it covers the right-hand Workspaces and the CPU reading. The cause is one line in `app.js` `news()`, shared by all four themes.
- **Usability and ease of use, 7, every theme and the AI section.** The items listed under each theme are absent or wrong.

## What was checked

- Every theme on top, bottom, left and right, on the notched MacBook (1512 × 982) and the external display (1440 × 900), on both wallpapers, with a panel open: 64 captures. All 32 edge and display combinations render, keep the camera clear, leave room for windows, open panels downward, upward or sideways as they should, and never draw a notch on the external display.
- Bars at real size from the 1:1 close-ups, all seven panels on both wallpapers, the states sheet, Bench and notice in the live desktop on five edge and display combinations, the wallpapers, and the page at a true 390 px (no horizontal scroll).
- Source: hover 140 ms and 60 ms, close after 280 ms, click to pin, Esc and click outside, arrow keys on Workspaces and the Overview, chart slider, calendar paging through real months, and reduced motion are all implemented.
- Contact sheets are in `shots/review-r1/`.

## AI usage, rethought

The design answers the brief: the account nearest its limit is picked for you in both capsule modes, the panel opens on it, and the unused warning finally shows ("Session 5 h is 12% behind pace. At this rate it runs out at 16:40, 11 min before it resets."). The pace key and the hatched gap make the marker readable. The sample data matches the brief with the clock moved to 14:41.

Missing or wrong:

- The limit row "Weekly · OAuth apps" (PANELS 8).
- The reset values "now" and minutes only, such as "42 min" (PANELS 8).
- The letter monogram for another provider (PANELS 8).
- "Completions · Unlimited" is clipped to "Completions Unlimit…" in the panel at 400 px (PANELS 8).

Fixes:

1. Usability, ease of use: add a "Weekly · OAuth apps" row, a limit whose reset is "now", one that resets in "42 min", and an account from a fifth provider drawn with its monogram.
2. Polish: show "Completions · Unlimited" in full at 400 px: widen the name column to 170 px and narrow the meter to 84 px, or put Unlimited on the meter line as a chip.
3. Usability: print the stale account's age ("Stale · 22 min ago"); it is the one account whose age matters and the only one that hides it in a tooltip.
4. Usability: in By provider the amber pace dot is never explained on hover; the hot item's tooltip says only "58% left of Session 5 h". Add ", 12% behind pace, runs out at 16:40". Also show the hot account's reset time when the bar has room, as Lowest balance does.
5. Polish: the sample clock is 14:41 but the 429 note says "Next check at 10:52.", four hours ago. Use a time after 14:41 in the samples, or note beside it that 10:52 is the brief's literal text.
6. Polish: at 1440 px the left column ends about 700 px above the right one, leaving a blank half page. Put the three state panels in a row under both columns, or move "What changed and why" beside them.
7. Cleanliness: the panel is 793 px tall. The hot card repeats the first row's meter and the key takes two lines; make the key one line and drop each account's "2 min ago" when it matches the subtitle.
8. Visual appeal: "Grouped by provider" is claimed but each provider has one account, so nothing is grouped. Add a second Claude account ("Claude · Work") under one Claude heading to show it.

## Missing or wrong in every theme

1. Bench in the notch (PANELS 11, 14) is wrong on the notched MacBook: with the bar on top, left or right the Bench hangs 130 px off-centre (x 656 to 1116 on the 1512 pt display, camera at 666 to 846), so its plate, name and mode (x 672 to 805) are drawn over the camera and it covers the right-hand Workspaces and CPU reading.
2. CPU panel: the empty state "No active apps" (PANELS 3).
3. Memory panel: the empty state "No apps using memory" (PANELS 4).
4. Battery panel: Condition "Service recommended"; only "Normal" appears (PANELS 5).
5. Battery capsule: nothing shows or says that it is hidden without a battery (PANELS 5).
6. AI panel: the limit row "Weekly · OAuth apps" (PANELS 8).
7. AI panel: the reset values "now" and minutes only, such as "42 min" (PANELS 8).
8. AI capsule: the letter monogram for a provider other than Claude, Codex, Copilot and Antigravity; the code has it but no sample shows it (PANELS 8).
9. AI panel: the row name "Completions · Unlimited" is clipped to "Completions Unlimit…" at the real 400 px width, so the word Unlimited cannot be read (PANELS 8).
10. Clock capsule on a side bar with a 12-hour clock: AM/PM on the minutes line (PANELS 7).
11. Bench: the Cancelled result (X tile, "Cancelled", "3 of 5 settled") and the success titles "Writing arranged" and "Writing is ready" are only text lines in the messages card, never drawn as Bench states; benchHTML('cancelled') exists but nothing calls it (PANELS 11).
12. Bench with problems: the subtitle is clipped to "1 unavailable · 1 window unplac…", so "1 window unplaced" cannot be read (PANELS 11).
13. Layout-change notice: the stem shape is named in the spec but never drawn (PANELS 12).

## Fixes for every theme

1. Polish, cohesiveness: centre the hanging Bench on the camera. In app.js news(), nw = n.offsetWidth is read before classList.add('is-hang') widens .bench from 200 to 460 px, so left becomes (1512 - 200) / 2 = 656 instead of 526. Add the class before measuring, or position with left: 50% and translateX(-50%). Then the 196 px .b-ears::after spacer sits on the 180 px camera and the plate, name and mode land in the left ear.
2. Usability, ease of use: add the missing states to the states sheet: "No active apps", "No apps using memory", Condition "Service recommended", a "Weekly · OAuth apps" row, resets of "now" and "42 min", a monogram provider, a 12-hour side clock with AM/PM on the minutes line, a drawn Cancelled Bench, "Writing arranged" and "Writing is ready" as Bench results, the stem notice, and a line saying the Battery capsule hides without a battery.
3. Polish: stop clipping limit names. .ln (theme.css:458) is nowrap with an ellipsis and the name column is about 130 px; give it min-content up to 170 px and narrow the meter from about 100 to 84 px, or draw Unlimited as a chip on the meter line. "Completions · Unlimited" must read in full at 400 px.
4. Polish: let the Bench problems subtitle wrap to two lines or shorten the separator, so "1 unavailable · 1 window unplaced" is not cut.
5. Usability: show the age of a stale account as text beside the badge ("Stale · 22 min ago"). Today the fresh accounts print "2 min ago" and the stale one hides its time in a tooltip.
6. Usability: the AI panel is 793 to 878 px tall and fills a 900 pt display. Fold the two-line pace key into one line, and drop the per-account "2 min ago" when it equals the panel subtitle, to bring it under 720 px.

## Bead (`opus-bead`, Minimal)

Calm smoked glass with well-made panels on every edge, but with every capsule on the bead is a 780 to 1030 px strip, its wallpapers are close to blank, the dots move when the front app changes, and the shared Bench and completeness faults cap four categories.

Missing or wrong: the 13 shared items.


Fixes, besides the shared ones:

1. Visual appeal: the wallpapers read as a default gradient. Linen is nearly blank: raise the nacre ring from 12% to about 20% and the weave from 2.5% to 5%. Pearl: raise the nacre rim from 9% to about 16% and the hairlines from 4% to 8%.
2. Visual appeal, cohesiveness: the pearl sits at 50% / 8%, under a top bar only. Generate it per edge (50% / 92% for bottom, 4% / 50% for left, 96% / 50% for right) so the wallpaper story holds on all four edges.
3. Visual appeal: on the MacBook the sleeve is 1010 px of black because both ears pad to the wider one. Default Bead's AI capsule to Lowest balance, or pad the ears only up to 40 px, so the sleeve stays near 700 px and still reads as a bead.
4. Polish: no layout shift on switch. At the MacBook bottom edge the dots move from x 702 to 696 to 692 as the front app goes Obsidian, Firefox, Slack, because the centred pill resizes. Give .app-nm a fixed 72 px box with an ellipsis, or centre the pill on the Workspaces group.
5. Polish: in the All notice the white marker covers the chosen layout's glyph. Put .n-mk behind the glyphs and draw the chosen glyph in the bar colour on top of it, as Tide does.
6. Usability: Workspace targets are 18 px wide (18 x 24 round the camera). Widen .slot to 24 px and keep the dot sizes.
7. Usability, ease of use: a Workspace's number never shows (.slot .fig is display: none). Reveal the numbers on hover, focus and while Option+B is active, as Pebbles does, so nobody counts dots.
8. Usability: the Lowest balance capsule drops the reset time in the pill. Add a compact "2h10" after the figure when the pill is under 700 px wide.

## Pebbles (`opus-pebbles`, Minimal)

The most complete idea of the four, with stones in the bar, the panels and the wallpaper, but the +N overflow label is invisible until you point at it and the shared Bench and completeness faults cap four categories.

Missing or wrong: the 13 shared items, plus:

- Workspaces overflow (PANELS 1): the "+3" label is invisible at rest on both wallpapers. looks.css:105 sets opacity 0 on every .slot .fig, which includes .slot.more, so the stone ends in a blank gap until the pointer is over it.

Fixes, besides the shared ones:

1. Usability, ease of use: looks.css:105, change the selector to [data-theme="pebbles"] .slot:not(.more) .fig so "+3" always shows at 11 px / 600 in --ink2.
2. Usability: numbers appear only on hover or focus, which a glance and a touch never get. Also reveal them for 800 ms after each switch and while Option+B is active.
3. Visual appeal: Shore says the stones keep "away from the bar", but a bottom or right bar sits on them and the device stone turns grey over the big stone. Mirror the drift per edge, or keep it above y 880 and left of x 1400 in the 1600 x 1000 art.
4. Polish: inside the inner stones "Premium interactions" clips to "Premium interacti…" as well as the Unlimited row. Drop the inner stone's side padding from 12 to 8 px on .lims, or apply the wider name column.
5. Polish: in the All notice the black (light) or white (dark) marker hides the chosen layout's glyph. Put .n-mk behind the glyphs and invert the chosen glyph.

## Ember (`opus-ember`, Riced)

The strongest character and the clearest Workspaces, with dunes that carry the bar's slant, but JetBrains Mono does not fit the panel widths, so text wraps and clips in many places, and the shared Bench and completeness faults cap four categories.

Missing or wrong: the 13 shared items.


Fixes, besides the shared ones:

1. Polish: the mono type overflows the panels. Hot card: "Session 5 h · resets in 2 h 10 min" wraps and leaves "min" alone; make that line nowrap and shorten it to "Session 5 h · resets 2 h 10 min". Codex header: "2 min ago" drops to its own line; hide .acct-age when the resets badge is present. Battery: "… until full" and "Keeping the display awake for 1 h 30 min" wrap; set the panel body to 12 px with -0.01 em tracking, and use non-breaking spaces inside durations.
2. Polish: "Premium interactions" clips to "Premium interac…" and at 390 px "Weekly · Sonnet" and "Claude Sonnet" clip too. Apply the wider name column and the 12 px body size.
3. Polish, usability: at 878 px the AI panel is taller than the 856 px left above a bottom bar on the 900 pt display, so the pace key is cut and the panel scrolls. Bring it under 720 px.
4. Polish: in the messages card the long bar errors run out of the card ("Turn on the AI usage widget on the Workspace bar page…"). .msg-caps .err-t is set to wrap but the slanted cap keeps nowrap; set white-space: normal on .msg-caps .c-err and let the block grow.
5. Polish: in the All notice the amber marker hides the chosen layout's glyph. Put .n-mk behind the glyphs and draw the chosen glyph in {#15100D} on top.
6. Cleanliness: three underline colours (amber AI, rust system, sage device) plus the amber block and amber clock caps compete in a 28 px strip. Keep the underline only on the hovered or open segment, or drop it to 30% until then.
7. Ease of use: Workspace numbers have no hover state (only .cap:hover is styled). Add [data-theme="ember"] .slot:not([data-s="cur"]):hover with an amber 14% block and a cream figure.
8. Visual appeal: on Sandstone the notched strip is cream with a black camera block in it. Tint the 32 px strip to {#2A1D14} behind the camera only (a 200 px slanted segment), so the camera reads as one more ember segment.

## Tide (`opus-tide`, Riced)

A handsome rimmed card whose rings and gradient carry through every panel, but Workspaces are glyphs with no numbers, charging looks like running on battery, the in-the-bar notice has a stray square rim, and the shared Bench and completeness faults cap four categories.

Missing or wrong: the 13 shared items, plus:

- Battery capsule (PANELS 5): Charging and Full or plugged in are not green. All three healthy states draw the same violet ring, and charging differs only by a 3 px bolt inside the 10 px glyph, so 84% charging and 62% on battery look the same.

Fixes, besides the shared ones:

1. Polish: the in-the-bar notice draws a square-cornered gradient rectangle inside the pill on both wallpapers, because the rim on .g-ws.g-notice is a border-image, which ignores the radius. Remove the rim from .g-notice, or draw it with a masked ::before as the card does.
2. Usability: give the Battery ring the charging tone ({#2DD4BF}, light {#0E9384}) while charging or full, and move the bolt outside the ring at 8 px so it can be seen.
3. Usability, ease of use: glyphs alone do not say which Workspace is which, and with 12 Workspaces 1 and 7 share the code glyph. Show the number as a 9 px badge on hover, focus and while Option+B is active, and fall back to the number in the disc when a glyph repeats.
4. Polish: the plain bar draws separators between system, device and clock, but the two notched cards draw none, and neither draws one between front app and AI. Use the 1 x 12 px separator between every kind in both forms.
5. Ease of use: Workspace discs have no hover state. Add [data-theme="tide"] .slot:not([data-s="cur"]):hover with the disc at 12% and the glyph at full ink.
6. Cleanliness: every reading shows its value twice, as a ring and as a figure, next to glyph discs and a gradient rim. On displays under 1500 pt drop the figure for Battery and Volume (keep it in the tooltip), or thin the rings from 2 to 1.5 px.
7. Visual appeal: the caustic lines are even sines at one weight, so both wallpapers look machine-ruled. Vary the stroke from 0.8 to 3 px along each path and break a third of the paths into segments so the net reads as light on water.

## Page

1. Polish: the panel sheet is not at real size. .pnl is width: min(var(--pw), 100%) inside shrink-to-fit figures, so Battery draws at 323 px (335 in Tide) under a "340 px" caption, Sound at 251 to 262 under "320 px" and Clock at 285 to 297 under "312 px"; the AI figure is 582 px wide round a 400 px panel. Set .ps-item and .sp to width: min(var(--pw), 100%).
2. Polish: the same rule shrinks the state panels: CPU measuring 221 px, Overview loading 221, Clock unavailable 165, Battery low 250, AI error 292. They should be at their real widths.
3. Polish: in the Pebbles states grid the Front app cell stretches to the height of the Side bar cell; add align-self: start to .sc. In the AI error state the alert touches the column headings; add 10 px below .alert.
4. Polish: at 390 px the long bar errors in the messages card are cut at the right edge in every theme, and the Bench problems card is about 10 px wider than its frame.
5. Cleanliness: the page is 105,904 px tall at 390 px, about 25,000 px per theme, of which the states sheet is 13,000. Put Messages, Panels states and Spec in closed <details>, or give each theme tabs, so a phone review does not need a hundred screens of scrolling.
6. Usability: on a phone the live desktop is scaled to 0.24, so capsules are about 7 px tall and cannot be tapped. Under 600 px, send a tap on the live desktop to the matching real-size close-up, or say so above it.
7. Usability: Run a Bench and Change layout play only in the live desktop, where the Bench is at its smallest; add them to the real-size Top close-up, and add buttons for the problems and cancelled results.
8. Visual appeal: the AI section's two columns end 700 px apart at 1440 px (see the AI fixes).
9. Ease of use: the theme's local nav (Live desktop, Wallpapers, Edges, Panels, States, Spec) scrolls away; make it sticky under the top nav inside its theme.
10. Not counted against the designer: index.html gained a fixed "← All styles" hub link at 14:35 during this review; it sits bottom left over the page on a phone.
