# Astra · Pairs: review, round 1

**Overall 8.5.** Pairs answers the owner's direction well: one layout, a key and a short label, a single submenu chevron, no icons or type colours. It is calm, fast and readable at 390 and 1440 px, and every Leader and Bench state is present. Behaviour holds it back more than looks: submenus drift away from bottom and right placements, the submenu snaps size behind a crossfade that leaves a ghost, See-through 80 is about 71% opaque, the Bench card shares one anatomy across themes and never shows the Bench's own glyph, and the hand-off leaves a visible gap between the menu and the notch. Halo, Ember and Overdrive also need more of their own material.

Scored on Chrome renders at 1440 px and a true 390 px (`shots/review-r1-390.html`), with the live desktops driven by real key events (Space, D, R, ⌫, Q, A, B, T, Esc, PageUp), frames captured at 0.25×, an emulated `prefers-reduced-motion`, and the source (`studio.js`, `design.css`).

| Theme | Visual appeal | Polish | Cohesiveness | Cleanliness | Usability | Ease of use | Motion | Min |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Monolith | 9 | 8.5 | 9 | 9.5 | 8.5 | 9 | 8 | **8** |
| Ember | 8.5 | 8.5 | 8.5 | 9 | 8.5 | 9 | 8 | **8** |
| Halo | 8.5 | 8.5 | 8 | 9.5 | 8.5 | 9 | 8 | **8** |
| Dynamic Capsule | 9 | 8.5 | 9 | 9 | 8.5 | 9 | 8.5 | **8.5** |
| Overdrive | 8.5 | 8 | 8.5 | 8.5 | 8.5 | 9 | 8 | **8** |
| Orchid | 9 | 8.5 | 9 | 9 | 8.5 | 9 | 8 | **8** |

| Bench run | Visual appeal | Polish | Cohesiveness | Motion |
| --- | --- | --- | --- | --- |
| All themes | 8.5 | 8.5 | 8 | 8 |

| Page | Visual appeal | Polish | Cleanliness | Usability |
| --- | --- | --- | --- | --- |
| Prototype | 9 | 9 | 9 | 8.5 |

Contact sheets: `shots/review-r1-live-1440.jpg`, `review-r1-states-a.jpg` / `-b.jpg`, `review-r1-bench-a.jpg` / `-b.jpg`, `review-r1-bench-details.jpg`, `review-r1-motion-submenu.jpg`, `review-r1-motion-handoff.jpg`, `review-r1-motion-open-miss.jpg`, `review-r1-settings.jpg`, `review-r1-390.jpg`.

## The earlier draft's complaints

- **Submenu transition distorting text and sliding the panel: fixed, with a new flaw.** No text scales and the panel no longer travels: keys and path slide 12 px while the old surface fades out in 90 ms. But the panel snaps from 376×224 to 254×173 with the old surface still drawn behind it, so for the first frames you see the old Docs and Reapply rows beside the new panel. Orchid's islands make this most obvious (`review-r1-motion-submenu.jpg`).
- **Bench card letting the bar show through: fixed.** The card is opaque `--solid` and sits below the bar.
- **Bench card looking the same in every theme: improved, not solved.** Each theme now has its own meter (hairline, slanted segments, a ring for Halo, an inset well, hatched cells, rounded cells) and ratio chip, but the anatomy is identical in all six, and Monolith, Ember and Overdrive read as one family (`review-r1-bench-a.jpg`, `-b.jpg`).

## Missing or wrong, all themes

- **Submenus ignore Place.** `position()` pins Dev and Repos to the root panel's top-left corner, so with Bottom right, Right or Bottom the smaller submenu floats up and left, away from where you put the menu (`review-r1-settings.jpg`, top row). The README says a path change "keeps the opening corner"; the code does not.
- **See-through 80 is about 71% opaque.** The 64% `--bed` backing is fixed, so the 0 and 80 studies look nearly the same on blurred themes. The README says this is for legibility, but the setting no longer does what its name says.
- **The "Launch Studio" study** is a static three-key menu and does not show the hand-off.
- **The Bench's own plate colour and glyph** (`plateColour`, `plateGlyph`) never appear; every run shows a generic ◈ in the theme accent.
- Endpoint studies combine 0% with 0 px and 80% with 28 px; there is no 80% square or 0% round study.

Everything else the brief lists is present in each theme: waiting and delayed help (bounds identical before and after reveal, with no jump), help, two-level path with Back, press, no key, inline failure, the report with Esc, empty, 3, 10 and 34 keys (34 scrolls with a position marker, and PageUp fires off-screen), light and dark, palette variants, nine spots and Pointer, Screen, Keys for macOS and Windows/Linux, Toggle apps, Motion Lively, Calm and Off, reduced motion (verified: Lively becomes Calm, 90 ms opacity only, and 0.25× is disabled), and every Bench state: per-kind steps, success, fast flash, cancelling and cancelled, unplaced, unavailable, layout issue, failure with details on hover, notch and no notch.

## Monolith: min 8

*The calmest, most legible of the six: square silver caps on frosted slate sit right next to the grouped bar.*

- **Polish:** pin the corner the panel opened from. In `position()` keep `left + width·x` and `top + height·y` fixed between depths (x and y from Place: 0, 0.5 or 1), so a bottom-right menu stays tucked in as it shrinks.
- **Motion:** animate the size change on Submenu and Back (width and height or a clip-path inset, 140 ms on the same ease) and drop the 90 ms departing copy.
- **Usability:** scale the backing with the setting, e.g. `--bed: max(0, .5 − seeThrough/160)`, so 80 lands near 45% opaque; keep legibility with a 1 px text shadow or stronger blur.
- **Visual appeal:** raise the top hairline from 14% to about 22% `--line` so the panel catches light like the bar islands.

## Ember: min 8

*Slanted mono keycaps belong to the Ember bar, but the panel is a plain dark box and sits close to Overdrive.*

- **Cohesiveness:** bring the bar's segment material into the rows: a `--segment` slab skewed −14° behind the hovered row, not only on the caps.
- **Visual appeal:** add a 1 px `--line` border (rgb(244 162 89 / 12%)) so the #1d1612 panel separates from the dark dunes.
- **Polish:** the report detail wraps in mono inside 254 px; widen mono notices to 288 px or set the detail at 12.5 px.
- **Motion:** use the −9 px lateral entry only for Left and Right places; a sideways slide on a centred menu reads as misalignment. Use a 4 px rise elsewhere.
- **Usability:** add a See-through 80 · 6 px study.

## Halo: min 8

*Clean and readable, but the promised edge light is invisible, so it reads as Monolith with cyan pills.*

- **Cohesiveness:** give the panel Halo's lit rim: a 1 px `--accent` → `--accent2` gradient border at 60% plus `0 0 24px` accent at 35%, matching the bar's glow.
- **Visual appeal:** let the hovered pill use the bar's active-workspace gradient (120°, accent → accent2).
- **Motion:** `scale(.97)` over 194 ms is almost invisible. Make Halo's open about light: fade the rim in over 160 ms, 40 ms after the panel.
- **Polish:** the pressed glow uses `--tint` (accent at 14%), so it cannot be seen; use the accent at about 55%.

## Dynamic Capsule: min 8.5

*The strongest idea on the page: the bar's recessed strip becomes two crystal wells, with a slight spring.*

- **Polish:** the path sits on the outer lip while keys sit in the well; put the path in its own 26 px pill well or inside the well's top edge.
- **Cleanliness:** four layered shadows (white top line, 2 px ring, accent bottom line, drop) is one too many; drop the accent bottom line from the menu.
- **Motion:** use the same spring for the submenu's size change so the wells stretch rather than snap.
- **Usability:** anchor to the opened corner, as in Monolith.

## Overdrive: min 8

*The square plate and hard wedge caps fit the bar, but the detached wedge reads as a typed "/" before every key.*

- **Cleanliness:** join the 5 px accent wedge (`kbd:before`, `translateX(2px)`) to the cap: translateX(0) and clip it inside the cap polygon, or use a 3 px accent left edge.
- **Polish:** on Windows/Linux, "Enter" and "PgUp" caps outgrow the column and push "Review" and "Up" out of line. Give mono caps a fixed 44 px min-width, or set 4+ character legends at 10 px.
- **Cohesiveness:** separate it from Ember with what only Overdrive has: a 2 px solid accent bottom edge on the plate (as its Bench card has) and the hatched meter motif.
- **Motion:** a hard theme deserves a hard cut: open with opacity 1, a 6 px translateX, 120 ms on `cubic-bezier(.2,0,0,1)`.

## Orchid: min 8

*Two lilac islands with wallpaper between them are unmistakably Orchid and lovely in light, but they make the crossfade ghosting obvious.*

- **Motion:** clip the departing islands to the new bounds, or fade them in 60 ms before the new ones arrive, and animate island width.
- **Polish:** in "Two levels deep" the lower island's bottom corners are cut by the study frame; add 24 px of height.
- **Polish:** the feedback pill (#211b32) disappears on the #241a35 hill, so "No key for Q" looks like loose text; use `--segmentHigh` or a 1 px `--line` border.
- **Cohesiveness:** set legend digits in Orchid's figure font, as the bar's Workspace numbers are.

## Bench run

- **Cohesiveness:** give each theme one structural move beyond the meter: Overdrive's ratio in the bar's solid accent block, Orchid's ears and step as two islands, Monolith's header inverted, Ember's step row skewed. Halo's ring and Capsule's well already do this.
- **Missing:** show the Bench's glyph in its plate colour in the notch tab and the card header.
- **Motion:** close the hand-off gap. The menu is gone by 180 ms and the card starts at 300 ms, and in between there is only a barely visible 34×22 tab (`review-r1-motion-handoff.jpg`). Start the seam at 180 ms, or send the menu's last 60 ms toward the notch.
- **Motion:** the card unfolds 13 px below the bar, not out of the notch. On notch displays start the clip at the notch's bottom edge and join the card's top corners to it.
- **Polish:** "Details ↗" opens in place; use a chevron. In Ember and Overdrive the failure detail wraps to two lines; widen mono cards to 384 px.

## Page

- **Usability:** draw the hand-off in the state sheet as a three-frame strip.
- **Usability:** turn the collapsed, prose-only Specification into a per-theme table (event, property, from → to, duration, delay, curve).
- **Usability:** add macOS and Windows/Linux legend studies (↩ / Enter, ⇞ / PgUp, esc / Esc).
- **Polish:** at 390 px the sticky nav and transport take two rows (about 92 px); fit them in one.

## Worth keeping

- **One layout, balanced two columns above five keys.** Ten keys in five rows at both widths, read down then across, with no icons or type colours. It replaces Glass list, Key grid, Dock and Ring with a clear reason.
- **Delayed help that reserves its bounds invisibly**, so the reveal never moves or resizes the panel.
- **Capsule's wells and Orchid's islands**: the menu is built from the bar's own shapes, not a tinted card.
- **Fast timings**: 58 ms press, 122 ms close, 10 ms row stagger capped at 56 ms, a 308 ms longest exit, keys live on the first frame, and Calm/Off/reduced motion done properly.
- **The Bench card is opaque and keeps every widget visible**, with hover or tap to pin details and a 360 ms grace period after expiry.
