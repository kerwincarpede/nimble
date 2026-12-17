# Astra · Pairs: review, round 2

**Overall 9.** Round 2 lands almost every round 1 fix, and I checked each one on the page rather than in the notes. Submenus keep their corner in every place, and Submenu and Back are one anchored 140 ms resize with no ghost. See-through 80 is really 20% opaque. The Bench's own plate colour and glyph carry from the notch tab to the card, and each theme's Bench card now has its own structure. The menu is still a key and a short label with one chevron; no icons, type colours, footers or hints came back. What keeps it at 9: illegible macOS ↩ and ⇞ legends and a tiny Back mark in the mono themes, Halo's notices without the rim, Overdrive's repeated wedges, and a hand-off where the menu still closes far from the notch. On dark themes you also cannot see where the card joins the notch.

Scored on headless Chrome at 1440 px and a true 390 px (`shots/review-r2-390.html`, plus a device-metrics run to measure overflow), driving the live desktops with real key events over the DevTools protocol. I measured panel bounds at every depth in six places per theme, captured frames at 0.25× for open, fire, submenu, Back and hand-off, ran all nine Bench outcomes per theme (notch, no notch, hover for details), and checked Calm, Off and an emulated `prefers-reduced-motion`.

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 9 | 9 | 9 | 9.5 | 9 | 9.5 | 9 | **9** |
| Ember | 9 | 8.5 | 9 | 9 | 9 | 9 | 9 | **8.5** |
| Halo | 9 | 9 | 8.5 | 9 | 9 | 9.5 | 9 | **8.5** |
| Dynamic Capsule | 9.5 | 9 | 9.5 | 9 | 9 | 9.5 | 9 | **9** |
| Overdrive | 9 | 8.5 | 9 | 8.5 | 9 | 9 | 9 | **8.5** |
| Orchid | 9.5 | 9 | 9.5 | 9 | 9 | 9.5 | 9 | **9** |

| Bench run | Visual appeal | Polish | Cohesiveness | Motion |
| --- | --- | --- | --- | --- |
| All themes | 9 | 9 | 9 | 9 |

| Page | Visual appeal | Polish | Cleanliness | Usability |
| --- | --- | --- | --- | --- |
| Prototype | 9 | 9 | 9 | 9 |

Contact sheets in `shots/`: `review-r2-live-1440.jpg`, `review-r2-states-a.jpg` / `-b.jpg`, `review-r2-endpoints-handoff.jpg`, `review-r2-bench-a.jpg` / `-b.jpg` (each theme's grid: Success mid and done, Fast, Cancelling and Cancelled, Unplaced, Unavailable, Layout issue, Failure and Failure details, Switch, Rearrange, then No notch Success and Failure), `review-r2-motion-open-fire.jpg`, `review-r2-motion-submenu.jpg` (Bottom right, Submenu then Back), `review-r2-motion-handoff.jpg` (0–600 ms), `review-r2-390.jpg`, `review-r2-details.jpg`.

## Round 1 fixes: what landed

| Round 1 item | Result |
| --- | --- |
| Submenus ignore Place | **Fixed.** Anchor point identical within 1 px at root, Dev, Repos and Back for Bottom right, Right, Bottom, Top left, Top right and Centre, in all six themes, and held through the Lively resize. |
| Size snap behind a ghosting crossfade | **Fixed.** One surface animates left, top, width and height over 140 ms (Capsule on its spring), clipped. No departing copy. Only the incoming keys and path slide 12 px. |
| See-through 80 is about 71% opaque | **Fixed.** Computed alpha is 0.20, blur at least 12.6 px, and a 0.9 text shadow keeps labels legible. |
| "Launch Studio" study is static | **Fixed.** It is now a three-frame strip (Pressed, Caught, Opening). It is tiny at 390 px (see Page). |
| Bench never shows its plate colour and glyph | **Fixed.** The plate appears in the notch tab at 48 ms and in the card header. |
| Endpoint studies combined | **Fixed.** Four combinations of 0 / 80 and 0 / 28, plus Ember 80% · 6 px. |
| Monolith: 22% top hairline | **Fixed.** |
| Ember: border, segment under the active row, 288 px notice, lateral entry only at Left and Right | **Fixed.** |
| Halo: lit gradient rim, gradient pill, rim fades in 40 ms late, visible press glow | **Fixed** for menus. **Not carried** to the report, empty menu, prompt or feedback pill. |
| Capsule: path in its own well, one shadow fewer, spring on resize | **Fixed.** |
| Overdrive: join the wedge, 44 px caps, accent bottom edge, hard cut | **Fixed** as asked. The joined wedge still reads as '/D' (see Overdrive). |
| Orchid: ghosting islands, clipped study, feedback edge, figure font | **Fixed.** |
| Bench: one structural move per theme | **Fixed.** Inverted Monolith header, skewed Ember step and ratio, Halo ring, Capsule step well, Overdrive ratio block with hatched cells, Orchid islands. |
| Bench: hand-off gap | **Mostly fixed.** The plate tab bridges 48–300 ms and the seam widens from 180 ms, but the menu still closes 200 px from the notch, and the seam is hard to see on dark themes. |
| Bench: card unfolds below the bar | **Fixed in the geometry**: it starts at the notch's bottom edge with concave corners. On Monolith and Halo the connector is the same dark as the wallpaper, so it looks detached. |
| Bench: "Details ↗", mono cards wrapping | **Fixed.** "Details ›" turns to ⌄ when open; mono cards are 384 px. |
| Page: spec table, platform studies, one-row nav at 390 | **Fixed.** Per-theme motion table; macOS and Windows/Linux studies; nav 49 px tall with a theme picker. |

**No clutter came back.** The menu is still key, label and one chevron. The new material (Halo's rim, Ember's segment, Overdrive's edge, Capsule's path well) is each theme's identity, not information. The one place it tips over is Overdrive's wedge on every cap.

Everything else the brief lists is present in each theme: delayed help (bounds identical before and after `?`, auto reveal at 2 s), help, two-level path with Back, press, miss, inline failure, the report with Esc, empty, 3, 10 and 34 keys (PageUp fires the off-screen 'Up'), light, dark and palette variants, nine places and Pointer, Screen, macOS and Windows/Linux keys, Toggle apps, Lively, Calm (90 ms opacity only) and Off (no animations), and reduced motion (Lively shows "Lively → Calm", 0.25× is disabled, every animation is a 90 ms fade). No horizontal scroll at 390 px.

## Missing or wrong, all themes

- **macOS legends are unreadable.** ↩ and ⇞ render as 6 px blobs at 12 px Geist Mono, and the wider `esc` cap pushes "Close" 15 px out of line (`review-r2-details.jpg`).
- **The hand-off still asks the eye to jump.** The menu closes in place (−9 px, scale .97), while the plate drops under the notch up to 200 px away.
- **Long menus barely signal that they scroll**: a 2 px marker at 52% opacity is the only cue.

## Monolith: min 9

*Calm, legible and now well behaved; let down by the macOS legends and a Bench card that floats under the notch.*

- **Polish:** set ↩ and ⇞ at `500 15px/1 system-ui` on macOS (12 px stays for "Enter" and "PgUp"), and give `esc` the shared 34 px cap.
- **Visual appeal:** add `0 0 0 1px rgb(from var(--ink) r g b / .08)` to the panel shadow so its sides and bottom don't dissolve into the slate.
- **Cohesiveness:** paint the Bench notch connector in `--accent` (the inverted header) so the silver header meets the notch.
- **Usability:** fade the last visible row on `.long .keys` with `mask-image: linear-gradient(#000 calc(100% - 28px), transparent)`, removed at the end of the scroll.
- **Motion:** for launch and switch only, close toward the bar: `translateY(-min(40px, distance))` and `scale(.94)` over the same 122 ms.

## Ember: min 8.5

*Now clearly Ember, but the Back mark is too small and ten orange legends are too loud.*

- **Polish:** the path's ⌫ renders about 8 px high in mono, half of Halo's. Use a 16 px inline SVG back icon (all themes). Fix the macOS legends.
- **Ease of use:** give that Back button a 32 × 28 px hit area with `--segment` on hover; it is the pointer's only way out of a submenu.
- **Cleanliness:** resting legends at `rgb(from var(--ink) r g b / .8)`; keep the accent for the hovered or pressed key only.
- **Cohesiveness:** make the "No key for Q" pill a −14° skewed `--segment` slab with upright text, like the bar's clock.
- **Visual appeal:** in Light, use `--segmentHigh` for caps; cream on cream is faint.
- **Usability / Motion:** overflow fade and close toward the notch (see Monolith).

## Halo: min 8.5

*The rim makes the menu Halo's, but the report, empty menu, prompt and feedback have no rim.*

- **Missing:** the rim on `.panel.notice`, `.prompt` and `.feedback`. `menu()` returns those before adding `.rim`.
- **Cohesiveness:** add the rim (60% gradient border plus 24 px glow) to every one of those states.
- **Cleanliness:** the gradient pill, its 12 px glow and the rim's glow make three light effects; drop the pill's glow on hover and keep it for the 104 ms fire flash.
- **Visual appeal:** resting caps are accent at 14% with accent legends; use ink on `--fill` so the gradient pill is the only bright thing.
- **Polish:** macOS legends; outline the Bench connector with the rim line so the card visibly joins the notch.
- **Usability / Motion:** overflow fade and close toward the notch.

## Dynamic Capsule: min 9

*The strongest idea, and the spring on the size change is just right.*

- **Cleanliness:** with wells present, drop the panel's 2 px inset `--line` ring; the panel, wells and circular caps are three nested outlines.
- **Polish:** macOS legends. A finished Cancelled run shows only "2 / 5", not "40%".
- **Usability:** overflow fade inside `.wells i`.
- **Motion:** close toward the notch; keep the spring's overshoot under 2%.

## Overdrive: min 8.5

*A hard cut and a solid accent edge set it apart from Ember; the wedge on every cap is too much.*

- **Cleanliness:** draw the accent wedge and fill only on hover and press ("Press a key to fill it", as the profile says). Resting caps `--segmentHigh` with ink legends.
- **Visual appeal:** that leaves the plate's accent edge and the active key, as the bar has one solid accent block.
- **Polish:** the SVG Back icon; macOS legends; in the hand-off strip's third frame use `inset(0 0 13%)` so the "0 / 5" block isn't cut.
- **Cohesiveness:** make the feedback pill a slanted block, `clip-path: polygon(7px 0,100% 0,calc(100% - 7px) 100%,0 100%)`.
- **Usability / Ease of use:** Back icon and overflow fade.
- **Motion:** close as hard as it opens: opacity 1 → 0 over 80 ms, toward the notch on launch.

## Orchid: min 9

*Lovely, and the islands now resize as one with no ghost.*

- **Motion:** mid-unfold, one clip-path cuts both Bench islands into square strips. Unfold the header island first, then the step island 40 ms later with its own rounded clip.
- **Cleanliness:** in submenus, drop the path island's shadow and tuck it 4 px into the keys island so they read as one stack.
- **Polish / Usability:** macOS legends; overflow fade.

## Bench run

- **Polish:** paint the notch connector in each header's own fill, or give it the card's 1 px `--line`. It vanishes on Monolith and Halo.
- **Polish:** finished Cancelled runs drop the "40%".
- **Motion:** give the widening tab a 1 px `--line` ring or a 30% plate-colour bottom edge; the 78 → 146 px seam barely registers on dark themes.
- **Visual appeal:** Orchid's two-island unfold (see Orchid).

## Page

- **Polish:** the "Notes opened" toast appears on the first frame over the closing menu's right column. Delay it to 180 ms or move it under the bar.
- **Usability:** at 390 px the hand-off strip is three 120 px frames; stack them or run two per row with the card frame full width.
- **Visual appeal:** draw a 34 px slice of the theme's bar behind the notch in each hand-off frame; today the notch is a floating black block.
- **Cleanliness:** group the 24-row motion table under Leader, Hand-off and Bench subheadings.

## Worth keeping

- **One layout, two balanced columns above five keys**, key and label only. It answers the owner's direction and replaces all four old layouts with a stated reason.
- **The anchored resize**: Submenu and Back change one surface's bounds in 140 ms while the chosen corner stays put, with only the incoming keys moving 12 px.
- **Delayed help that reserves its bounds**, so the reveal never jumps.
- **The Bench's own plate in the notch tab at 48 ms**, which links the key you pressed to the run that starts.
- **Per-theme Bench structure**: Monolith's inverted header, Halo's ring, Capsule's well, Overdrive's ratio block, Orchid's islands, Ember's skewed step.
- **Fast, honest timings**: keys live on the first frame, a 58 ms press, a 122 ms close, and Calm, Off and reduced motion that do exactly what they say.
