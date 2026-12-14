# Gemini: Workspace bar themes, review round 1

No theme reaches 9.5 in every category. HyprGlass Aurora and Vellum are the most finished, and all four hold their shape on every edge of both displays with the camera clear, panels opening the right way and two named wallpapers each. Usability and ease of use are capped at 7 throughout because the panels and states are one shared kit that leaves out 21 PANELS.md items in every theme; Monolith's Overview also breaks from the notch tab on three MacBook edges, and Dynamic Capsule drops the front app and two AI accounts.

Target: 9.5 or more in every category for every theme. **Themes that reach it: 0 of 4.**

## Themes

| Theme | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Minimum | Missing items |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith (`gemini-monolith`) | Minimal | 8.5 | 7 | 7 | 9 | 6.5 | 7 | **6.5** | 23 |
| Vellum (`gemini-vellum`) | Minimal | 8.5 | 8 | 8 | 9 | 7 | 7 | **7** | 22 |
| HyprGlass Aurora (`gemini-hyprglass-aurora`) | Riced | 9 | 8 | 8.5 | 8.5 | 7 | 7 | **7** | 21 |
| Dynamic Capsule (`gemini-dynamic-capsule`) | Riced | 8.5 | 7.5 | 8 | 9 | 6.5 | 7 | **6.5** | 23 |

## AI usage, rethought and the page

| Section | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Minimum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AI usage, rethought | 8.5 | 8 | 8.5 | 8.5 | 7 | 7 | **7** |
| Page | 8.5 | 8 | 8.5 | 8 | 7 | 7.5 | **7** |

## Why the scores are capped

- **Usability and ease of use are capped at 7 in every theme and in the AI section.** The seven panels, the states sheet, the Bench card and the notices are one shared kit with different tokens, so the same 21 PANELS.md items are absent from all four themes.
- **Monolith: polish and cohesiveness are capped at 7.** On a notched MacBook with the bar on the bottom, left or right, tapping the current Workspace in the notch tab opens the Overview off-screen, over the camera, or off the left edge (`shots/review-r1-monolith-notch-tab-overview-bug.png`).
- **Dynamic Capsule: usability 6.5.** The front app is absent on six of the eight edge and display combinations, and By provider shows two of the four accounts.

## What was checked and passed

- All 32 theme, display and edge combinations render. The camera is 180 × 32 px and no capsule touches it; windows leave room for the bar on every edge; nothing leaves the canvas; the external display never draws a notch.
- Anchoring, measured on 48 open panels: top-edge panels open 6 px below their capsule, bottom-edge panels open upward, side panels open sideways and top-aligned, and all are kept on screen (Monolith's notch tab excepted).
- Each theme states its notch policy for other edges: Monolith keeps a notch tab, the other three leave the strip to the system menu bar.
- Two named wallpapers per theme, drawn as inline SVG, with a description and a recipe; bar and panel text follow the chosen wallpaper.
- The calendar pages through real months, Monday first, with ISO weeks and six rows.
- Page rules: no horizontal scroll at a true 390 px, sticky nav, stable ids (`gemini-<theme>` and `gemini-<theme>-<panel>`), no network beyond Google Fonts, no image files, and a global `prefers-reduced-motion` rule.
- The AI sample uses "runs out at 16:40", which the brief accepts.

## AI usage, rethought

What works: the By provider capsule adds a health bar under each account and a reset tag on the account that is behind pace; the Lowest ring names its provider; the panel shows "12% behind pace · runs out at 16:40" under the row with an "even pace" legend for the marker; 429 gets a Waiting badge and "Next check at 10:52."

**Missing**

- Capsule no-reading forms: a By provider item showing "—" and the Lowest balance "AI —".
- By provider on rails: the vertical capsule is always the Lowest ring.
- By provider when space is short (notched top edge, and every edge of Dynamic Capsule): two of the four accounts are dropped with no cue.
- Panel: "Checked at an unknown time", the "Weekly · OAuth apps" row and the reset value "now".
- Seven of the ten messages in PANELS 8 (see the themes' lists).
- A distinct signed-out treatment: the account that needs sign-in shows only "No reading. Reconnect Work on the Workspace bar page to check limits." with no Needs sign-in badge, and the capsule has no signed-out or waiting form.

**Fixes**

- Usability: add capsule forms for no reading ("—", "AI —"), waiting after a 429 (mark with a small clock, value faded) and signed out (mark with a slash), and show them in the capsule strip beside ok, warn, bad and stale.
- Usability: design By provider for rails and for short space instead of falling back to the ring or slicing to two accounts (app.js:88 and :106): marks with health bars for all accounts, percentage only on the tightest.
- Ease of use: the Stale badge keeps its checked time in a tooltip, which a phone cannot reach. Write it beside the badge ("Stale · 22 min ago"), and give the signed-out account a Needs sign-in badge and a Reconnect link to the Workspace bar page.
- Polish: the Lowest balance samples do not match their caption (app.js:1484–1490). The caption reads Healthy · Warn (<30%) · Critical · Stale · Rail, but the samples are 58% drawn amber, 81% blue, 8% red, 76% stale; there is no sample under 30%, and 58% is amber here while the same value is periwinkle in every live bar. Order the samples to the caption and colour the ring by the 30% and 10% thresholds only, leaving the pip to say behind pace.
- Polish: at 390 px `.ai-limit-name` truncates "Completions · Unlimited" to "Completions · Unl…" and "Premium interactions" to "Premium interact…". Let the name wrap to two lines or narrow the meter column to 72 px below 420 px.
- Cleanliness: the unlimited row draws a full green meter, which reads as 100% of a limit. Replace the meter with a dashed track or the word "Unlimited" and keep "∞" out of the Left column.
- Cohesiveness: "Checking accounts…" replaces the Checked subtitle while a refresh runs, but the combined state tile shows "Checked just now" together with "Checking…" and an HTTP 500 alert. Show each of those as its own state.
- Visual appeal: the section spends four text cards (about 900 px on a phone) before the first capsule. Lead with the capsule strip and the panel, and cut the rationale to the two sentences the brief asks for.

## Monolith (Minimal), minimum 6.5

The black sleeve with its inverted ink marker is the best notch treatment on the page, but the Overview cannot be used from the notch tab on a MacBook with the bar on the bottom, left or right, and the panels and states are a shared kit with 23 PANELS.md gaps.

**Missing or wrong (23)**

1. Overview from the notch tab on a notched MacBook is broken on three edges: with the bar at the bottom the panel is placed above the screen (top −464 px, nothing appears); with the bar on the left it opens beside the "1" and covers the right half of the notch tab and the camera; with the bar on the right it runs off the left edge of the display (left −134 px).
2. Workspace states in the states sheet (PANELS 1): Current is drawn as a generic periwinkle rounded square for every theme, while Monolith's marker is a white inverted ink pill, so the sheet does not show this theme's Current, Occupied, Showing elsewhere and Empty states.
3. Bar error (PANELS 0): only two of the five messages are drawn, joined into one pill; the other three exist only in a tooltip, and the rail form (icon only, text hidden) is captioned but not drawn.
4. Workspaces overflow (PANELS 1): the +N state is drawn as plain numerals with a generic button, not with the theme's own slots, current marker and +N button.
5. Workspaces group (PANELS 1): the fast-run rim flash and the switch sweep are not shown.
6. Overview (PANELS 2): no arrow-key or Enter navigation, and the Choose Workspace layout shortcut (⌥⇧T / Alt+Shift+T) is neither shown nor wired.
7. CPU (PANELS 3): the High load and Very high load chips are absent; only Normal load is shown.
8. CPU and Memory footer (PANELS 3, 4): only Open Activity Monitor ↗ is shown; the Windows and Linux monitor names (Task Manager, System Monitor, Mission Center, Resources) and the hidden-footer case are absent.
9. Memory (PANELS 4): the Pressure warning and Critical pressure chips are absent.
10. Memory (PANELS 4): no Windows or Linux variant (one used bar, no pressure chip, Page file line). The only Page file text sits in a state tile that also shows the macOS-only Pressure unavailable chip, which cannot happen.
11. Battery (PANELS 5): the chips Fully charged, Plugged in, On power and On battery are absent; only Charging and Low battery are shown.
12. Battery (PANELS 5): the status lines Charging · estimating time, On battery · estimating time, Fully charged, On power · not charging, and the Windows and Linux forms (Charging, On battery, Plugged in · not charging) are absent.
13. Sound (PANELS 6): the errors "The default sound output has changed." and "Could not change volume for this output." are absent; "The sound service refused the request." appears only in brackets inside another error.
14. AI capsule (PANELS 8): the no-reading forms are absent: a By provider item showing "—" and the Lowest balance "AI —".
15. AI capsule on the left and right edges (BRIEF 3): By provider is not designed for rails. renderAiCapsuleContent forces the Lowest ring whenever the bar is vertical, so the AI mode control does nothing on two of the four edges.
16. AI capsule on the notched top edge (PANELS 8): By provider shows only Claude and Codex; Copilot and Antigravity are dropped with no +2 or other cue (compact mode slices the list to two).
17. AI panel (PANELS 8): the subtitle "Checked at an unknown time", the limit row "Weekly · OAuth apps" and the reset value "now" are absent.
18. AI panel messages (PANELS 8): seven of the ten are absent: "Install Claude Code to check limits.", "Sign in with Claude Code to check limits.", "The Claude check timed out.", "Could not check Claude limits.", "Claude returned no limits for this account.", "Could not read the Claude usage response.", "Codex sign-in was cancelled." (AI_ERROR_MESSAGES is defined in data.js and never rendered.)
19. Display awake cup (PANELS 10): the error "This desktop has no service for keeping the display awake." is absent.
20. Bench progress (PANELS 11): the Rearrange mode, the cancelling state ("Finishing current step…"), the cancelled state ("Cancelled", "3 of 5 settled"), the steps "Running command…", "Opening URL…" and "Opening folder…", the problem "Layout incomplete", the results "Writing arranged" and "Writing is ready", and the tri and cross glyphs are absent.
21. Bench progress placement (PANELS 11): it is drawn only as a detached card. It is never shown in the notch sleeve with ears either side of the camera, in the Monolith notch tab, or floating from a notchless bar.
22. Layout-change notice (PANELS 12): the hang, stem, slab and row shapes are not shown, and the in-the-bar style is a loose pill, not drawn replacing the numbers in the theme's bar.
23. Opening and closing (PANELS 13): no hover open or close, focus is not moved to the panel title or the Sound slider, Esc does not return focus (every click rebuilds the section and focus drops to the page body), clicking outside closes only over the windows, and the bar keyboard (⌥B, arrows, Home, End) is absent.

**Fixes**

- Polish and usability: in `positionAnchoredPanel` (app.js:1604) treat a trigger inside `.monolith-notch-tab-wrap` as a top-edge trigger whatever the bar edge: `top = tBottom + 6`, centred on the tab and clamped to the 10 px screen margin, so the Overview always drops below the notch tab.
- Cohesiveness: the theme promises "strictly signal-only colour", yet `.mem-seg-wired` is cyan and `.mem-seg-compressed` is amber, which is also the warn tone. Step the four memory segments in neutral slate (100, 62, 40 and 24% ink) and keep amber for warnings.
- Cohesiveness: build the Workspace state tiles with `renderWsButtons` inside the theme's own bar class in place of the inline-styled `.st-ws-slot` (app.js:1176), and draw the Bench card and the three notices inside this theme's sleeve, card, island or pill, so the states sheet is this theme and not a shared kit.
- Visual appeal: Limestone Gallery is three pale polygons on a pale gradient and reads close to a blank light desktop. Add a cast shadow under each slab (6–8% #182032, 40 px blur) and a 3% feTurbulence grain so the planes have weight; show a real thumbnail in the wallpaper picker in place of the flat `.wp-swatch` chip.
- Visual appeal: the seven panels are the same template as the other three themes with different tokens. Give Monolith its own panel signature, for example a 2 px black top band that continues the sleeve, and inverted ink chips for Current, the selected layout and today.
- Cleanliness: `.nm-cap-front` is 112 px wide for a 77 px label, leaving about 35 px of dead glass after "Ghostty". Size it to its content with a 160 px maximum and an ellipsis.
- Polish: `.ov-meta` in the Overview cards wraps, so the shortcut key sits beside the count on cards without a badge and drops to a second line on cards with one. Put the name and `kbd.np-kbd` on one row (grid `1fr auto`) and the count and badges on the next, so every card reads the same.
- Polish: the CPU chart readout says "14 s ago: 30%" (app.js:289, default index 22) while no cursor is drawn. Default it to "now: 23%", or draw the cursor at that sample.
- Polish: the rail cup is labelled "Awk" (app.js:845). Drop the text and centre the cup in its 36 px square, or show the duration ("1 h").
- Polish: in the CPU state tile the error and the button share one row, so "Open Activity Monitor ↗" wraps onto two lines. Put `.np-footer-err` on its own line above the button and give `.np-btn` `white-space: nowrap`.
- Polish: every click runs `section.innerHTML = …` (app.js:1760), so the Workspace indicator is a new node that glides from slot 1 each time (measured: mid-transition x = 19 px on its way from 0 to 61) and the open panel replays its entrance on every control click (mute, next month, Refresh). Keep the bar and popover nodes between renders, or set the indicator's previous transform before the frame and add the `from-*` animation class only when `openPanel` changes.
- Usability: add the missing PANELS.md states to the states sheet as real tiles: High and Very high load, Pressure warning and Critical, the four absent battery chips and their status lines, a Windows tile (Task Manager, Page file, one used bar, no pressure chip), the two absent Sound errors, AI "—" and "AI —", the seven absent AI messages (render AI_ERROR_MESSAGES as one note list), Bench cancelling, cancelled and Rearrange, and the four notice shapes.
- Usability: design By provider for rails in `renderAiCapsuleContent` (app.js:88) rather than forcing the ring: four 12 px provider marks stacked, each over a 2 px health bar, with the tightest account's percentage as the value. On the notched top edge (app.js:106) keep all four marks and show the percentage only for the tightest account, or add a "+2" item, so no account is dropped.
- Ease of use: after `render()` restore focus to the control that was activated, focus `.np-title` on open (`.snd-slider` for Sound) and return focus to the capsule on Esc. Add a 140 ms hover open and 280 ms close on `(hover: hover)` devices so the PANELS 13 behaviour can be felt.

## Vellum (Minimal), minimum 7

A calm, legible floating card that holds its shape on every edge and both displays, held back by panels that ignore its hairline-ring marker, a near-blank light wallpaper and the shared PANELS.md gaps.

**Missing or wrong (22)**

1. Workspace states in the states sheet (PANELS 1): Current is drawn as a generic periwinkle rounded square for every theme, while Vellum's marker is a hairline ring, so the sheet does not show this theme's Current, Occupied, Showing elsewhere and Empty states.
2. Bar error (PANELS 0): only two of the five messages are drawn, joined into one pill; the other three exist only in a tooltip, and the rail form (icon only, text hidden) is captioned but not drawn.
3. Workspaces overflow (PANELS 1): the +N state is drawn as plain numerals with a generic button, not with the theme's own slots, current marker and +N button.
4. Workspaces group (PANELS 1): the fast-run rim flash and the switch sweep are not shown.
5. Overview (PANELS 2): no arrow-key or Enter navigation, and the Choose Workspace layout shortcut (⌥⇧T / Alt+Shift+T) is neither shown nor wired.
6. CPU (PANELS 3): the High load and Very high load chips are absent; only Normal load is shown.
7. CPU and Memory footer (PANELS 3, 4): only Open Activity Monitor ↗ is shown; the Windows and Linux monitor names (Task Manager, System Monitor, Mission Center, Resources) and the hidden-footer case are absent.
8. Memory (PANELS 4): the Pressure warning and Critical pressure chips are absent.
9. Memory (PANELS 4): no Windows or Linux variant (one used bar, no pressure chip, Page file line). The only Page file text sits in a state tile that also shows the macOS-only Pressure unavailable chip, which cannot happen.
10. Battery (PANELS 5): the chips Fully charged, Plugged in, On power and On battery are absent; only Charging and Low battery are shown.
11. Battery (PANELS 5): the status lines Charging · estimating time, On battery · estimating time, Fully charged, On power · not charging, and the Windows and Linux forms (Charging, On battery, Plugged in · not charging) are absent.
12. Sound (PANELS 6): the errors "The default sound output has changed." and "Could not change volume for this output." are absent; "The sound service refused the request." appears only in brackets inside another error.
13. AI capsule (PANELS 8): the no-reading forms are absent: a By provider item showing "—" and the Lowest balance "AI —".
14. AI capsule on the left and right edges (BRIEF 3): By provider is not designed for rails. renderAiCapsuleContent forces the Lowest ring whenever the bar is vertical, so the AI mode control does nothing on two of the four edges.
15. AI capsule on the notched top edge (PANELS 8): By provider shows only Claude and Codex; Copilot and Antigravity are dropped with no +2 or other cue (compact mode slices the list to two).
16. AI panel (PANELS 8): the subtitle "Checked at an unknown time", the limit row "Weekly · OAuth apps" and the reset value "now" are absent.
17. AI panel messages (PANELS 8): seven of the ten are absent: "Install Claude Code to check limits.", "Sign in with Claude Code to check limits.", "The Claude check timed out.", "Could not check Claude limits.", "Claude returned no limits for this account.", "Could not read the Claude usage response.", "Codex sign-in was cancelled." (AI_ERROR_MESSAGES is defined in data.js and never rendered.)
18. Display awake cup (PANELS 10): the error "This desktop has no service for keeping the display awake." is absent.
19. Bench progress (PANELS 11): the Rearrange mode, the cancelling state ("Finishing current step…"), the cancelled state ("Cancelled", "3 of 5 settled"), the steps "Running command…", "Opening URL…" and "Opening folder…", the problem "Layout incomplete", the results "Writing arranged" and "Writing is ready", and the tri and cross glyphs are absent.
20. Bench progress placement (PANELS 11): it is drawn only as a detached card. It is never shown in the notch sleeve with ears either side of the camera, in the Monolith notch tab, or floating from a notchless bar.
21. Layout-change notice (PANELS 12): the hang, stem, slab and row shapes are not shown, and the in-the-bar style is a loose pill, not drawn replacing the numbers in the theme's bar.
22. Opening and closing (PANELS 13): no hover open or close, focus is not moved to the panel title or the Sound slider, Esc does not return focus (every click rebuilds the section and focus drops to the page body), clicking outside closes only over the windows, and the bar keyboard (⌥B, arrows, Home, End) is absent.

**Fixes**

- Cohesiveness: the bar marks the current Workspace with a hairline ring, but the panels mark selection with solid ink (`.ov-layout-btn[aria-pressed="true"]`, the calendar's `td[aria-current="date"] span`, the current Overview card). Use the bar's language: a 1 px ink ring with a 6% ink wash and no fill.
- Cohesiveness: build the Workspace state tiles with `renderWsButtons` inside the theme's own bar class in place of the inline-styled `.st-ws-slot` (app.js:1176), and draw the Bench card and the three notices inside this theme's sleeve, card, island or pill, so the states sheet is this theme and not a shared kit.
- Visual appeal: Cotton Rag is almost a blank off-white with one faint crest, close to a default gradient. Add a second and third fold with a 5–7% #9aa7c2 shadow under each crest and a 3% paper grain (feTurbulence, baseFrequency 0.9), so it reads as paper.
- Visual appeal: the panels are the shared template with Vellum tokens. Give them the card's own detail: the 1 px edge plus specular top rim from the bar, and hairline section rules in place of the filled `.np-card` wells.
- Polish: on the left and right edges the card is 934 px tall with three groups and two empty stretches of about 200 px. Either size the card to its content like the Pill, or space the three groups start, centre and end with visible `.cm-vert-rule` dividers.
- Cleanliness: on the notched top edge the left card holds Ghostty and two AI items, then about 330 px of empty card before 1 2 3. Shrink each split card to its content and let them hug the camera, or move the AI item beside the Workspaces.
- Polish: `.ov-meta` in the Overview cards wraps, so the shortcut key sits beside the count on cards without a badge and drops to a second line on cards with one. Put the name and `kbd.np-kbd` on one row (grid `1fr auto`) and the count and badges on the next, so every card reads the same.
- Polish: the CPU chart readout says "14 s ago: 30%" (app.js:289, default index 22) while no cursor is drawn. Default it to "now: 23%", or draw the cursor at that sample.
- Polish: the rail cup is labelled "Awk" (app.js:845). Drop the text and centre the cup in its 36 px square, or show the duration ("1 h").
- Polish: in the CPU state tile the error and the button share one row, so "Open Activity Monitor ↗" wraps onto two lines. Put `.np-footer-err` on its own line above the button and give `.np-btn` `white-space: nowrap`.
- Polish: every click runs `section.innerHTML = …` (app.js:1760), so the Workspace indicator is a new node that glides from slot 1 each time (measured: mid-transition x = 19 px on its way from 0 to 61) and the open panel replays its entrance on every control click (mute, next month, Refresh). Keep the bar and popover nodes between renders, or set the indicator's previous transform before the frame and add the `from-*` animation class only when `openPanel` changes.
- Usability: add the missing PANELS.md states to the states sheet as real tiles: High and Very high load, Pressure warning and Critical, the four absent battery chips and their status lines, a Windows tile (Task Manager, Page file, one used bar, no pressure chip), the two absent Sound errors, AI "—" and "AI —", the seven absent AI messages (render AI_ERROR_MESSAGES as one note list), Bench cancelling, cancelled and Rearrange, and the four notice shapes.
- Usability: design By provider for rails in `renderAiCapsuleContent` (app.js:88) rather than forcing the ring: four 12 px provider marks stacked, each over a 2 px health bar, with the tightest account's percentage as the value. On the notched top edge (app.js:106) keep all four marks and show the percentage only for the tightest account, or add a "+2" item, so no account is dropped.
- Ease of use: after `render()` restore focus to the control that was activated, focus `.np-title` on open (`.snd-slider` for Sound) and return focus to the capsule on Esc. Add a 140 ms hover open and 280 ms close on `(hover: hover)` devices so the PANELS 13 behaviour can be felt.

## HyprGlass Aurora (Riced), minimum 7

The strongest of the four: chip tints carry from the bar into each panel and both ribbon wallpapers suit the glass, but tap targets are small and it shares every PANELS.md gap.

**Missing or wrong (21)**

1. Bar error (PANELS 0): only two of the five messages are drawn, joined into one pill; the other three exist only in a tooltip, and the rail form (icon only, text hidden) is captioned but not drawn.
2. Workspaces overflow (PANELS 1): the +N state is drawn as plain numerals with a generic button, not with the theme's own slots, current marker and +N button.
3. Workspaces group (PANELS 1): the fast-run rim flash and the switch sweep are not shown.
4. Overview (PANELS 2): no arrow-key or Enter navigation, and the Choose Workspace layout shortcut (⌥⇧T / Alt+Shift+T) is neither shown nor wired.
5. CPU (PANELS 3): the High load and Very high load chips are absent; only Normal load is shown.
6. CPU and Memory footer (PANELS 3, 4): only Open Activity Monitor ↗ is shown; the Windows and Linux monitor names (Task Manager, System Monitor, Mission Center, Resources) and the hidden-footer case are absent.
7. Memory (PANELS 4): the Pressure warning and Critical pressure chips are absent.
8. Memory (PANELS 4): no Windows or Linux variant (one used bar, no pressure chip, Page file line). The only Page file text sits in a state tile that also shows the macOS-only Pressure unavailable chip, which cannot happen.
9. Battery (PANELS 5): the chips Fully charged, Plugged in, On power and On battery are absent; only Charging and Low battery are shown.
10. Battery (PANELS 5): the status lines Charging · estimating time, On battery · estimating time, Fully charged, On power · not charging, and the Windows and Linux forms (Charging, On battery, Plugged in · not charging) are absent.
11. Sound (PANELS 6): the errors "The default sound output has changed." and "Could not change volume for this output." are absent; "The sound service refused the request." appears only in brackets inside another error.
12. AI capsule (PANELS 8): the no-reading forms are absent: a By provider item showing "—" and the Lowest balance "AI —".
13. AI capsule on the left and right edges (BRIEF 3): By provider is not designed for rails. renderAiCapsuleContent forces the Lowest ring whenever the bar is vertical, so the AI mode control does nothing on two of the four edges.
14. AI capsule on the notched top edge (PANELS 8): By provider shows only Claude and Codex; Copilot and Antigravity are dropped with no +2 or other cue (compact mode slices the list to two).
15. AI panel (PANELS 8): the subtitle "Checked at an unknown time", the limit row "Weekly · OAuth apps" and the reset value "now" are absent.
16. AI panel messages (PANELS 8): seven of the ten are absent: "Install Claude Code to check limits.", "Sign in with Claude Code to check limits.", "The Claude check timed out.", "Could not check Claude limits.", "Claude returned no limits for this account.", "Could not read the Claude usage response.", "Codex sign-in was cancelled." (AI_ERROR_MESSAGES is defined in data.js and never rendered.)
17. Display awake cup (PANELS 10): the error "This desktop has no service for keeping the display awake." is absent.
18. Bench progress (PANELS 11): the Rearrange mode, the cancelling state ("Finishing current step…"), the cancelled state ("Cancelled", "3 of 5 settled"), the steps "Running command…", "Opening URL…" and "Opening folder…", the problem "Layout incomplete", the results "Writing arranged" and "Writing is ready", and the tri and cross glyphs are absent.
19. Bench progress placement (PANELS 11): it is drawn only as a detached card. It is never shown in the notch sleeve with ears either side of the camera, in the Monolith notch tab, or floating from a notchless bar.
20. Layout-change notice (PANELS 12): the hang, stem, slab and row shapes are not shown, and the in-the-bar style is a loose pill, not drawn replacing the numbers in the theme's bar.
21. Opening and closing (PANELS 13): no hover open or close, focus is not moved to the panel title or the Sound slider, Esc does not return focus (every click rebuilds the section and focus drops to the page body), clicking outside closes only over the windows, and the bar keyboard (⌥B, arrows, Home, End) is absent.

**Fixes**

- Usability: Workspace slots are 26 × 24 px and the display-awake cup is a 14 × 14 px button. Give `.theme-aurora .nbar-ws-btn` a 28 × 28 px minimum and the cup (`.nbar-reading.is-awake`) a 26 × 26 px hit area with the glyph centred.
- Visual appeal: Boreal Refraction is one ribbon over three soft blooms. Add a second, thinner ribbon crossing behind it and a faint star grain (feTurbulence at 2–3%) so it holds up against the r/unixporn wallpapers it is aimed at.
- Cohesiveness: the cup is the only reading in the right island without a chip, so it floats between the Memory and Battery chips. Give it the amber `.ir-chip` treatment, and draw the Bench card and notices as islands with the gradient rim.
- Cleanliness: five tinted chips, a tinted AI capsule and a tinted Workspace well sit in one row. Lower the resting chip fill to 8–10% and raise it to the current 18% only on hover or when its panel is open.
- Polish: on the notched top edge the clock reads "MON 14" while every other edge reads "MON 14 DEC". Keep one form: drop the date entirely there, as the narrow rule does, or keep the month.
- Polish: `.ov-meta` in the Overview cards wraps, so the shortcut key sits beside the count on cards without a badge and drops to a second line on cards with one. Put the name and `kbd.np-kbd` on one row (grid `1fr auto`) and the count and badges on the next, so every card reads the same.
- Polish: the CPU chart readout says "14 s ago: 30%" (app.js:289, default index 22) while no cursor is drawn. Default it to "now: 23%", or draw the cursor at that sample.
- Polish: the rail cup is labelled "Awk" (app.js:845). Drop the text and centre the cup in its 36 px square, or show the duration ("1 h").
- Polish: in the CPU state tile the error and the button share one row, so "Open Activity Monitor ↗" wraps onto two lines. Put `.np-footer-err` on its own line above the button and give `.np-btn` `white-space: nowrap`.
- Polish: every click runs `section.innerHTML = …` (app.js:1760), so the Workspace indicator is a new node that glides from slot 1 each time (measured: mid-transition x = 19 px on its way from 0 to 61) and the open panel replays its entrance on every control click (mute, next month, Refresh). Keep the bar and popover nodes between renders, or set the indicator's previous transform before the frame and add the `from-*` animation class only when `openPanel` changes.
- Usability: add the missing PANELS.md states to the states sheet as real tiles: High and Very high load, Pressure warning and Critical, the four absent battery chips and their status lines, a Windows tile (Task Manager, Page file, one used bar, no pressure chip), the two absent Sound errors, AI "—" and "AI —", the seven absent AI messages (render AI_ERROR_MESSAGES as one note list), Bench cancelling, cancelled and Rearrange, and the four notice shapes.
- Usability: design By provider for rails in `renderAiCapsuleContent` (app.js:88) rather than forcing the ring: four 12 px provider marks stacked, each over a 2 px health bar, with the tightest account's percentage as the value. On the notched top edge (app.js:106) keep all four marks and show the percentage only for the tightest account, or add a "+2" item, so no account is dropped.
- Ease of use: after `render()` restore focus to the control that was activated, focus `.np-title` on open (`.snd-slider` for Sound) and return focus to the capsule on Esc. Add a 140 ms hover open and 280 ms close on `(hover: hover)` devices so the PANELS 13 behaviour can be felt.

## Dynamic Capsule (Riced), minimum 6.5

The eclipse wallpapers and the round disc marker make the best pairing of bar and wallpaper here, but the pill drops the front app on six of eight edge and display combinations, shows two of four AI accounts, and stretches to 936 px on the MacBook.

**Missing or wrong (23)**

1. Front app (PANELS 0, 9): absent from the pill on the external top and bottom edges and from the vertical pill on both displays; it appears only on the notched top edge, as an icon.
2. AI capsule By provider (PANELS 8): shows only Claude and Codex on every edge (compact mode), not one item per account; Copilot and Antigravity are dropped with no cue.
3. Workspace states in the states sheet (PANELS 1): Current is drawn as a generic periwinkle rounded square for every theme, while Dynamic Capsule's marker is a round glowing disc, so the sheet does not show this theme's Current, Occupied, Showing elsewhere and Empty states.
4. Bar error (PANELS 0): only two of the five messages are drawn, joined into one pill; the other three exist only in a tooltip, and the rail form (icon only, text hidden) is captioned but not drawn.
5. Workspaces overflow (PANELS 1): the +N state is drawn as plain numerals with a generic button, not with the theme's own slots, current marker and +N button.
6. Workspaces group (PANELS 1): the fast-run rim flash and the switch sweep are not shown.
7. Overview (PANELS 2): no arrow-key or Enter navigation, and the Choose Workspace layout shortcut (⌥⇧T / Alt+Shift+T) is neither shown nor wired.
8. CPU (PANELS 3): the High load and Very high load chips are absent; only Normal load is shown.
9. CPU and Memory footer (PANELS 3, 4): only Open Activity Monitor ↗ is shown; the Windows and Linux monitor names (Task Manager, System Monitor, Mission Center, Resources) and the hidden-footer case are absent.
10. Memory (PANELS 4): the Pressure warning and Critical pressure chips are absent.
11. Memory (PANELS 4): no Windows or Linux variant (one used bar, no pressure chip, Page file line). The only Page file text sits in a state tile that also shows the macOS-only Pressure unavailable chip, which cannot happen.
12. Battery (PANELS 5): the chips Fully charged, Plugged in, On power and On battery are absent; only Charging and Low battery are shown.
13. Battery (PANELS 5): the status lines Charging · estimating time, On battery · estimating time, Fully charged, On power · not charging, and the Windows and Linux forms (Charging, On battery, Plugged in · not charging) are absent.
14. Sound (PANELS 6): the errors "The default sound output has changed." and "Could not change volume for this output." are absent; "The sound service refused the request." appears only in brackets inside another error.
15. AI capsule (PANELS 8): the no-reading forms are absent: a By provider item showing "—" and the Lowest balance "AI —".
16. AI capsule on the left and right edges (BRIEF 3): By provider is not designed for rails. renderAiCapsuleContent forces the Lowest ring whenever the bar is vertical, so the AI mode control does nothing on two of the four edges.
17. AI panel (PANELS 8): the subtitle "Checked at an unknown time", the limit row "Weekly · OAuth apps" and the reset value "now" are absent.
18. AI panel messages (PANELS 8): seven of the ten are absent: "Install Claude Code to check limits.", "Sign in with Claude Code to check limits.", "The Claude check timed out.", "Could not check Claude limits.", "Claude returned no limits for this account.", "Could not read the Claude usage response.", "Codex sign-in was cancelled." (AI_ERROR_MESSAGES is defined in data.js and never rendered.)
19. Display awake cup (PANELS 10): the error "This desktop has no service for keeping the display awake." is absent.
20. Bench progress (PANELS 11): the Rearrange mode, the cancelling state ("Finishing current step…"), the cancelled state ("Cancelled", "3 of 5 settled"), the steps "Running command…", "Opening URL…" and "Opening folder…", the problem "Layout incomplete", the results "Writing arranged" and "Writing is ready", and the tri and cross glyphs are absent.
21. Bench progress placement (PANELS 11): it is drawn only as a detached card. It is never shown in the notch sleeve with ears either side of the camera, in the Monolith notch tab, or floating from a notchless bar.
22. Layout-change notice (PANELS 12): the hang, stem, slab and row shapes are not shown, and the in-the-bar style is a loose pill, not drawn replacing the numbers in the theme's bar.
23. Opening and closing (PANELS 13): no hover open or close, focus is not moved to the panel title or the Sound slider, Esc does not return focus (every click rebuilds the section and focus drops to the page body), clicking outside closes only over the windows, and the bar keyboard (⌥B, arrows, Home, End) is absent.

**Fixes**

- Usability: add the front app icon (name as tooltip) to `.pr-pill` and `.pr-vert-pill` (app.js:1048–1096), after the Workspace well, so the capsule keeps every default capsule.
- Usability: in By provider show all four accounts in the pill as 12 px marks over 2 px health bars, with the percentage only on the tightest account ("58%"), in place of `items.slice(0, 2)` (app.js:106).
- Polish: on the notched MacBook `.pr-notch-capsule` is 936 px wide and its left ear has about 185 px of empty black before the front app icon, so it is no longer one compact pill. Size each ear to its content (the ears need not be equal), or move CPU and Memory to the left ear to balance them.
- Cohesiveness: on Porcelain Halo the notched top capsule is solid black while the same pill on every other edge is light crystal. Keep only the 180 px camera core black and give the ears the light crystal material and double rim.
- Visual appeal: the eclipse sits dead centre, where tiled windows cover it; only slivers show in the gaps. Offer an off-centre variant (disc at 72% x, 38% y) or move the corona up so the ring shows around the pill on the top edge.
- Cleanliness: the Lowest capsule carries a ring, a provider mark, a percentage and an amber pip in 82 px. Drop the pip when the ring is already amber or red, and keep it only for behind-pace accounts that are still above 30%.
- Cohesiveness: build the Workspace state tiles with `renderWsButtons` inside the theme's own bar class in place of the inline-styled `.st-ws-slot` (app.js:1176), and draw the Bench card and the three notices inside this theme's sleeve, card, island or pill, so the states sheet is this theme and not a shared kit.
- Polish: `.ov-meta` in the Overview cards wraps, so the shortcut key sits beside the count on cards without a badge and drops to a second line on cards with one. Put the name and `kbd.np-kbd` on one row (grid `1fr auto`) and the count and badges on the next, so every card reads the same.
- Polish: the CPU chart readout says "14 s ago: 30%" (app.js:289, default index 22) while no cursor is drawn. Default it to "now: 23%", or draw the cursor at that sample.
- Polish: the rail cup is labelled "Awk" (app.js:845). Drop the text and centre the cup in its 36 px square, or show the duration ("1 h").
- Polish: in the CPU state tile the error and the button share one row, so "Open Activity Monitor ↗" wraps onto two lines. Put `.np-footer-err` on its own line above the button and give `.np-btn` `white-space: nowrap`.
- Polish: every click runs `section.innerHTML = …` (app.js:1760), so the Workspace indicator is a new node that glides from slot 1 each time (measured: mid-transition x = 19 px on its way from 0 to 61) and the open panel replays its entrance on every control click (mute, next month, Refresh). Keep the bar and popover nodes between renders, or set the indicator's previous transform before the frame and add the `from-*` animation class only when `openPanel` changes.
- Usability: add the missing PANELS.md states to the states sheet as real tiles: High and Very high load, Pressure warning and Critical, the four absent battery chips and their status lines, a Windows tile (Task Manager, Page file, one used bar, no pressure chip), the two absent Sound errors, AI "—" and "AI —", the seven absent AI messages (render AI_ERROR_MESSAGES as one note list), Bench cancelling, cancelled and Rearrange, and the four notice shapes.
- Usability: design By provider for rails in `renderAiCapsuleContent` (app.js:88) rather than forcing the ring: four 12 px provider marks stacked, each over a 2 px health bar, with the tightest account's percentage as the value. On the notched top edge (app.js:106) keep all four marks and show the percentage only for the tightest account, or add a "+2" item, so no account is dropped.
- Ease of use: after `render()` restore focus to the control that was activated, focus `.np-title` on open (`.snd-slider` for Sound) and return focus to the capsule on Esc. Add a 140 ms hover open and 280 ms close on `(hover: hover)` devices so the PANELS 13 behaviour can be felt.

## Page

- Usability: at 390 px the live desktop is scaled to 0.22, so a 28 × 34 px Workspace slot is about 6 × 8 px and an opened panel is unreadable; the owner reviews on a phone. Below 680 px show the canvas at 1:1 in a frame that pans (overflow auto, scrolled to the bar's edge), or add a zoom control, and open panels in a 1:1 sheet under the stage.
- Ease of use: every click rebuilds the whole theme section, which drops keyboard focus to the page body and resets the scroll position of the close-up and Overview frames. Update only the parts that changed.
- Polish: at 390 px the Overview loading and empty tiles are wider than their frame, so "Loading Workspaces…" and "No Workspaces" are clipped at the right edge, and the All notice wraps with Zones alone on a second row. Cap those tiles at 100% width and let the notice scroll.
- Polish: each wallpaper SVG is inlined nine times with the same gradient ids (mo-bg × 9 and so on). Suffix the ids per instance, as providerMarkSvg already does.
- Cleanliness: the page is about 52,750 px tall at 390 px, with a 4,100 px states sheet per theme laid out as a ragged wrap. Lay the states out as a grid with equal tile widths per group and collapse the panel states behind a per-panel disclosure.
- Cohesiveness: close-ups show the bottom, left and right edges on the external display only. Add the MacBook forms (Monolith's notch tab with a bottom bar, the menu-bar strip for the other three) so both displays are covered at real size.
- Visual appeal: the wallpaper picker uses a flat dark or light chip. Use a 28 × 18 px thumbnail of the wallpaper itself.
- Usability: the external display is 1440 pt wide, under the 1500 pt narrow threshold, yet shows the wide layout (Memory with its value, the date, the front app name). Apply the narrow rules there or state the threshold each theme uses in its spec.
- Usability: side panels open 12 px from the bar (`tRight + gap + 6`, app.js:1650) where PANELS.md gives a 6 px panel gap.

## Contact sheets

In `shots/`, all prefixed `review-r1-`:

- `<theme>-edges.png`: four edges (rows) on the MacBook and the external display, on both wallpapers.
- `<theme>-open-panels.png`: twelve open panels across the four edges.
- `<theme>-closeups-panels-states.png`: close-ups, the panel sheet and the states sheet.
- `monolith-notch-tab-overview-bug.png`: the Overview opened from the notch tab with the bar at the bottom, left and right.
- `ai-section-and-capsule-by-provider.png`, `wallpapers.png`, `mobile-390-a.png`, `-b.png`, `-c.png`.
