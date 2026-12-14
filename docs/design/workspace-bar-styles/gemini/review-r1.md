# Gemini Workspace bar styles: review, round 1

Twelve designs, two per layout (one Minimal, one Riced each), so coverage is complete. All are interactive and legible on both wallpapers, and the page has no horizontal scroll at 390 px. **No design reaches 9.5 in every category.**

The review used screenshots at 1440 px and 390 px, 3× crops of every bar on both wallpapers, the light and dark scenes, captures after switching Workspaces and opening panels, and a read of `app.js` and `styles.css`. Captures are in `shots/` (`review-*.png` and `r1-*.png`).

## Scores

| Design | Layout | Style | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `gemini-nimble-minimal` Monolith | Nimble | Minimal | 8.5 | 7 | 8 | 9 | 6.5 | 7 | **6.5** |
| `gemini-nimble-riced` Periwinkle Horizon | Nimble | Riced | 8.5 | 6.5 | 7.5 | 8 | 6.5 | 7 | **6.5** |
| `gemini-strip-minimal` Carbon Hairline | Strip | Minimal | 8 | 8.5 | 8 | 9.5 | 9 | 8.5 | **8** |
| `gemini-strip-riced` Noctalia Tape | Strip | Riced | 8.5 | 8 | 8.5 | 8.5 | 7 | 7.5 | **7** |
| `gemini-card-minimal` Vellum | Card | Minimal | 8.5 | 8.5 | 9 | 9.5 | 9 | 8.5 | **8.5** |
| `gemini-card-riced` Keycap Deck | Card | Riced | 8.5 | 8 | 8 | 7.5 | 8 | 8.5 | **7.5** |
| `gemini-islands-minimal` Pebbles | Islands | Minimal | 8.5 | 8.5 | 9 | 9.5 | 9 | 8.5 | **8.5** |
| `gemini-islands-riced` HyprGlass Aurora | Islands | Riced | 9 | 8 | 8.5 | 8.5 | 8.5 | 8.5 | **8** |
| `gemini-pill-minimal` Aperture | Pill | Minimal | 8.5 | 8.5 | 9 | 9.5 | 7.5 | 8 | **7.5** |
| `gemini-pill-riced` Dynamic Capsule | Pill | Riced | 9 | 8.5 | 9 | 9 | 8.5 | 8.5 | **8.5** |
| `gemini-rail-minimal` Margin | Rail | Minimal | 8 | 8 | 8.5 | 9 | 8 | 7 | **7** |
| `gemini-rail-riced` Caelestia Spine | Rail | Riced | 9 | 7.5 | 8.5 | 8.5 | 7 | 7 | **7** |
| Page | | | 8.5 | 8 | 8.5 | 8.5 | 8 | 8 | 8 |

## What holds every design back

These apply to all twelve and are repeated in each design's fixes only where the value differs.

1. **One shared panel.** `.bar-popover` is the same blurred 14 px glass card with periwinkle accents for a zero-radius monochrome strip, a machined keycap deck and a satin rail alike. It opens at `right: 8px` whatever was tapped (the CPU panel lands 90 to 180 px right of the CPU reading), the Sound slider is the browser's default range control, there is no closing animation, and opening or closing re-renders the whole card, which drops keyboard focus to `<body>`.
2. **Hover on Workspaces is missing in nine designs.** Only Monolith, Carbon Hairline and Margin have it. The brief asks for hover and press states on capsules.
3. **Sub-pixel values.** 0.5 and 0.75 px edges, half-pixel type sizes (8.5 to 13.5 px) and half-pixel transforms are everywhere, against the brief's "pixel alignment on whole pixels". Weights 450, 550, 650, 750 and 800 are in the CSS and spec tables but only 400, 500, 600 and 700 are loaded.
4. **Windows swap with no motion.** `switchWorkspace` replaces the window layer with `outerHTML`; only the marker moves.

## Fixes by design

### `gemini-nimble-minimal` Monolith (min 6.5)

Calm and well drawn, but the sleeve does not clear the camera housing: on a real MacBook Workspace 3 is hidden and 2 and 4 are half hidden.

- **Usability (brief break):** the notch spans x 668–844 (176 px) in the 1512 px scene, but `.nm-cam-gap` is 124 px wide at 707–831. Button 3 (681–707) is fully under the camera; 2 (655–681) and 4 (831–857) are half under it. Set `.nm-cam-gap { width: 184px }` and centre it with a `1fr 184px 1fr` track (1–3 right-aligned on the left, 4–5 left-aligned on the right). The gap centre is 13 px right of the display centre today.
- **Polish:** `.nm-sleeve` is 34 px high, the notch 36 px. Match them, and draw `.macbook-camera-hardware` above the bar (`z-index: 26`) so the scene shows the overlap instead of painting over it.
- **Polish:** whole pixels: 0.5 px rim and edge on `.nm-cap` to 1 px, hover `translateY(0.5px)` to none, dash `1.5px` to 2 px, 12.5 px type to 13 px; weight 450 is not loaded.
- **Ease of use:** in Side mode the tab buttons have inline styles, so tapping Workspace 3 changes the windows while the marker stays on 1. Emit the normal track, indicator and `aria-current` markup in `renderDesktopBarHTML`.
- **Ease of use:** anchor `.bar-popover` under its trigger (`left = trigger.offsetLeft + trigger.offsetWidth / 2 - 134`, clamped 8 px inside the bar).
- **Usability:** targets are 26 × 22 px (Workspaces) and 24 px high (readings). Use 28 × 34 px slots and 30 px readings.
- **Cohesiveness:** the Side variant uses Geist Mono 9.5 px in generic dark boxes and stays dark on the light wallpaper. Build it from the `--t-cap-*` tokens and show both variants on light too.
- **Cleanliness:** on a display with no notch, give the tab the capsule glass rather than a black slab.
- **Visual appeal:** after centring the gap, balance the two halves with equal 8 px outer padding; consider the current Workspace name in the wider half.

### `gemini-nimble-riced` Periwinkle Horizon (min 6.5)

Attractive glow and rim, but the same notch overlap plus visible bugs.

- **Usability (brief break):** `.nm-cam-gap` is 120 px (710–830) against the 176 px notch: button 3 is hidden, 2 and 4 half hidden. Same fix as Monolith.
- **Polish:** `.nm-ws-name-pill { width: 64px }` wraps "2 WRITING" onto two lines. Set `width: 76px; white-space: nowrap`.
- **Polish:** `.nm-app-chip` is never updated on switch, so the Ghostty ghost sits beside "Obsidian", "Arc" and "Discord". Update it in `switchWorkspace`.
- **Polish:** the name capsule slides up to 30 px sideways as the app name changes. Put it before the front-app capsule or fix that capsule's width at 200 px.
- **Cohesiveness:** CPU has a bar, Memory a ring, Battery and Volume nothing. Use one meter idiom.
- **Cleanliness:** drop the capsule round the name chip (a bordered chip in a bordered capsule), and remove the sleeve's drop shadow on the light wallpaper.
- **Ease of use:** fix the Side mode marker, anchor panels under their triggers, and add Workspace hover (`background: rgba(130,151,255,.16); color: #fff`).
- **Polish:** 0.75 px edge to 1 px, 12.5 px to 13 px; weights 550 and 750 are not loaded.
- **Visual appeal:** sweep, glow, rim, accent chip, name chip, bar and ring all compete. Keep the rim, marker and sweep; quieten the wings (edge `rgba(130,151,255,.14)`).

### `gemini-strip-minimal` Carbon Hairline (min 8)

Disciplined and readable, but competent rather than expensive.

- **Visual appeal:** the current cell is a filled box plus a full-width underline, like a browser tab. Keep a 12 × 2 px bar under the numeral and drop the fill.
- **Visual appeal:** "Ghostty — nimble — zsh" has an added dash before a title that already has one. Remove the prefix dash.
- **Cohesiveness:** give this theme its own panel: 0 to 2 px radius, opaque `var(--t-bg)`, 1 px edge, no blur, ink-only accents, flush to the strip.
- **Polish:** 11.5 px and 9.5 px type to whole sizes; weight 650 renders as 700. Add `padding-left: 6px` so the first cell is not cut by a rounded display corner.
- **Usability:** readings are 22 px high in a 28 px strip; make them full height.
- **Ease of use:** anchor the panel under its trigger, style `.pop-slider`, and keep focus on the trigger when a panel opens.

### `gemini-strip-riced` Noctalia Tape (min 7)

Convincing concave fillets and trays; hard to read and hard to hit.

- **Usability:** CPU, Memory and Volume are three unlabelled rings. Add the 13 px icons or 9 px tags.
- **Usability:** Workspace buttons are 22 × 18 px and readings 18 px high. Use 24 px trays and 24 × 24 px slots.
- **Usability:** the top-right pip reads as a notification badge. Move it under the numeral or use a 6 × 2 px underbar.
- **Polish:** the 58 px name slot leaves a dead gap after "Code"; use 48 px or centre it. Whole-pixel type; weights 750 and 450 are not loaded.
- **Cohesiveness:** panel in the tray language (opaque `--t-pill`, 7 px radius, ring gauges).
- **Cleanliness:** on light the frame (#ebeff7) melts into the wallpaper; darken to about #dfe5f1 or add a bottom hairline.
- **Ease of use:** add Workspace hover (`background: var(--t-hover)`), anchor the panel.
- **Visual appeal:** make the volume ring follow the slider and animate arcs in.

### `gemini-card-minimal` Vellum (min 8.5)

The most balanced Minimal.

- **Visual appeal:** the "hairline" ring is 1.5 px full ink, the heaviest mark on the card. Use 1 px at 70% ink plus a 6% fill.
- **Polish:** 0.75 px edge to 1 px, 12.5 px type to 13 px; weight 650 renders as 700. Drop the 1 px hover lift on readings.
- **Cohesiveness:** panel with Vellum's own radius (12 px), gradient, rim and a neutral badge.
- **Usability:** occupied dots 3 px at 56% ink are faint on light; use 4 px at 70%.
- **Ease of use:** add the missing Workspace hover rule and anchor the panel.

### `gemini-card-riced` Keycap Deck (min 7.5)

A real idea that is Nimble's own, but busy.

- **Cleanliness:** eleven raised boxes in 38 px. Keep keycaps for Workspaces; set the four readings flat in one recessed well.
- **Cleanliness:** keep amber for the time only; set the date in `var(--t-ink-m)`.
- **Usability:** current and occupied keys share one cap. Light the current cap (`rgba(130,151,255,.28)` to `.14` gradient on dark, `#e4e9ff` on light).
- **Polish:** `translateY(-0.5px)` puts the current key on half pixels; 1.5 px and 0.5 px shadows to 2 and 1 px. Use a light-wallpaper shadow (`0 12px 26px -12px rgba(34,48,96,.22)`) instead of the black smear.
- **Cohesiveness:** panel with the chassis gradient, 2 px lip, 6 px radius and the amber signal colour.
- **Ease of use:** the spec's "LED highlight on hover" has no CSS for Workspace keys; add it. Anchor the panel.
- **Visual appeal:** 12 px legends with the top-left highlight of Nimble's `.kc` keys.

### `gemini-islands-minimal` Pebbles (min 8.5)

Clean, with an unmistakable inverted current marker.

- **Visual appeal:** give it one signature detail (a soft glow under the current disc, or a taller clock island with a 13 px 700 time).
- **Polish:** 0.75 px edge to 1 px, 12.5 px to 13 px; weights 550 and 650 are not loaded. Use one padding rule on all islands (5 px beside a button, 12 px beside text).
- **Cohesiveness:** panel with 17 px radius, island material and the ink disc for "today".
- **Usability:** occupied dots to 4 px at 75% ink.
- **Ease of use:** remove the island lift on hover (it moves the control under the pointer), add Workspace hover, anchor the CPU and Volume panels.

### `gemini-islands-riced` HyprGlass Aurora (min 8)

The best-looking rice in the set.

- **Polish:** the "4" and "1" of 09:41 collide in `.ir-clock-time`. Set `font-variant-numeric: normal; letter-spacing: 0` or use Geist 700.
- **Polish:** numerals drop 1 px when they become current (`padding-bottom` 2 px to 0). Keep 2 px in both states.
- **Polish:** 3.5 px dot, half-pixel type and `translateY(-1.5px)` to whole values; weight 750 is not loaded.
- **Cohesiveness:** the date chip reuses the CPU colours. Give it a neutral chip.
- **Cleanliness:** drop the divider after the well; lower chip fills to 12%.
- **Usability:** the clock button is 17 px high; give it 24 px. Add Workspace hover.
- **Ease of use:** remove the island lift; anchor panels under their chips and tint each panel's headline with the chip's colour.
- **Visual appeal:** a 1 px gradient inner border (periwinkle to cyan at 30%) instead of the flat ring.

### `gemini-pill-minimal` Aperture (min 7.5)

A lovely quiet pill that goes too far.

- **Usability:** occupied (58% ink) and empty (34%) differ only in opacity. Add a 3 px dot under occupied numerals.
- **Usability:** the AI ring does not say it is Claude. Add a 10 px spark or a 9 px "AI" tag.
- **Usability:** Workspace buttons are 20 × 24 px; use 24 px wide and the full 30 px height.
- **Ease of use:** add Workspace hover, with a faint bar previewing where the marker will land.
- **Polish:** 2.5 px marker to 2 px, 0.75 px edge to 1 px. Keep true sizes in the phone close-up (it shrinks to 11.5 px while labelled 1:1).
- **Cohesiveness:** panel in the pill's material, growing from the pill's width.
- **Visual appeal:** replace the near-invisible 3 px separator dots with 1 × 12 px dividers at 14% ink, or remove them.

### `gemini-pill-riced` Dynamic Capsule (min 8.5)

A jewel-like capsule; closest Riced design to the target.

- **Polish:** same 1 px numeral drop as Aurora; keep `padding-bottom: 2px` on the current one.
- **Polish:** 0.75 px chip edge to 1 px, 11.5 px to 12 px; weight 750 is not loaded. Keep true size on the phone.
- **Usability:** 22 × 22 px Workspace slots to 26 × 26 px.
- **Ease of use:** add Workspace hover and an open state for the clock.
- **Cleanliness:** the eight-point asterisk reads as a loading mark. Draw a softer four-point spark or add a 12 px quota ring.
- **Cohesiveness:** panel with the capsule's double rim, starting at the capsule's width.
- **Visual appeal:** raise the close-up's bottom padding to 40 px so the wallpaper tag does not sit in the glow.

### `gemini-rail-minimal` Margin (min 7)

Sober, with a clear edge-bar marker.

- **Ease of use (broken on phone):** at 390 px only 109 of the panel's 260 px show; `.rail-closeup-clip { overflow: hidden }` cuts it off. Render the panel in `.rail-closeup-card` and place it under the pair at 640 px and below.
- **Ease of use:** align the panel with its trigger instead of `bottom: 14px`.
- **Usability:** values at 9.5 px muted and the day at 8.5 px are too small. Use 11 px full ink and 10 px.
- **Usability:** the front app is a bare icon with only a tooltip. Show the app name under it or open a small title panel.
- **Polish:** 2.5 px marker and half-pixel type to whole values; weights 550 and 650 are not loaded. Drop tracking on "MON 14".
- **Cohesiveness:** panel with 6 px radius, opaque rail colour, ink-only accents, attached to the rail edge.
- **Cleanliness:** dock the app icon under the Workspaces with a rule rather than leaving it adrift mid-rail.
- **Visual appeal:** give the rail one signature (marker and slot fill moving as one piece; a stronger 14 px 700 clock).

### `gemini-rail-riced` Caelestia Spine (min 7)

The most striking design, with a good three-state Workspace language.

- **Usability:** three unlabelled rings; add an icon in each or a tag under each.
- **Usability:** 8.5 px values inside 30 px rings; move the value below the ring at 10 px.
- **Ease of use (broken on phone):** panel clipped as for Margin (panel x 86–346, frame x 28–190).
- **Polish:** "4" and "1" collide in `.rr-mm`. Set `font-variant-numeric: normal` or use Geist 700.
- **Polish:** the current tile is off centre (5 px left, 3 px right); use `left: 4px`.
- **Polish:** "DEC 14" at 8 px sits 2 px from the tray edges and drops the weekday; use "MON 14" at 9 px. Ring stroke 2.2 to 2; weights 650 and 800 are not loaded.
- **Cohesiveness:** panel in tray material with a 56 px ring as its headline.
- **Cleanliness:** give the app tile the plain tray border and no shadow so it stops competing with the current Workspace.
- **Ease of use:** add Workspace hover and a clock open state; drop `scale(1.06)` on hover.
- **Visual appeal:** animate ring arcs and make the volume ring follow the slider.

## Page

- Coverage is complete: 6 layouts × Minimal and Riced.
- No horizontal page scroll at 390 px; fonts load; the sticky nav works.
- Panels need per-theme styling, anchoring, a styled slider, a closing animation and no full re-render (see above).
- Rail panels are clipped at 390 px.
- Nine designs lack Workspace hover.
- Windows change with no motion.
- The Nimble no-notch and side close-ups are static, dark only, and the side one omits Battery, Volume and the clock. In those modes the scene label says "1440 × 900 display" while the stage is 1512 × 982.
- On the phone, Strip and Card are re-flowed into boxed fragments up to 100 px tall. Prefer a real-size bar in a frame that scrolls inside itself, or two true 1:1 crops of its ends.
- The hero eyebrow breaks into three ragged columns on the phone, and the wallpaper tag overlaps the pill glow in both Pill close-ups.
- The 12 px frame radius cuts the first Strip cell and the Rail's corners; use square frames for edge-to-edge layouts.

## Summary

None of the twelve reaches 9.5 in every category. The two Nimble designs hide Workspaces behind the camera housing, the Rail panels are clipped on a phone, several Riced designs use unlabelled gauges, and all share one generic panel and sub-pixel finish. Vellum, Pebbles and Dynamic Capsule are closest (minimum 8.5); HyprGlass Aurora and Caelestia Spine have the most visual promise.
