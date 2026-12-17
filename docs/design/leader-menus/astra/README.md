# Pairs · Leader menus by Astra

**Read the label, press the key.** Each choice has one key and a short name. Only a submenu gets a `›`, because it changes what the next key does. The current Workspace marker supplies the shape of the key, and each theme uses one quiet accent. The menu has no title, count, action icons, type colours, persistent instructions or footer. The path and Back appear only when there is somewhere to go back to.

Open [index.html](index.html) directly. Try `Space`, `D`, `R`, `Backspace`, then `Esc`. Try `Space`, `B` for the Studio Bench. On a phone, tap **Space Leader** and the keys. The controls outside the wallpaper belong to the prototype. Actions are simulations; only Google Fonts uses the network.

## One layout instead of four

Pairs keeps the reading order of **Glass list**, without row dividers or metadata. Up to five entries use one column. Longer menus split down the middle into two balanced columns, read down the left and then down the right. The same ten choices fit in five rows at both 390 and 1440 px. Above eight rows both columns scroll together, with a slim position marker and snapping to whole rows. The last 28 px fade until you reach the end. A physical key works even if the row is out of view.

This replaces **Key grid** without making people scan unused keys, **Dock** without hiding choices off the side of a phone, and **Ring** without an unfamiliar reading path or a second tap to inspect a label. Retire **Style**: map all four existing values to this renderer without rewriting people's saved key bindings, order or placement. There is no new layout preference.

| Theme | Menu | Bench | Alternate |
| --- | --- | --- | --- |
| Monolith | Square obsidian caps on frosted slate, with a fine silver edge | Inverted header joined to the notch in silver | Lagoon |
| Ember | Slanted caps with upright lettering. The warm segment extends under the active row. | Skewed step row and slanted meter | Saffron |
| Halo | Glass pills, a lit rim on menus and notices, a gradient on the active cap | A circular gauge and a lit notch seam | Orchid |
| Dynamic Capsule | Crystal pills in recessed wells, a smaller well for the path and a slight spring | A progress line tucked inside the well | Mauve |
| Overdrive | Clipped corners and an accent wedge only on the active key | Solid ratio block and hatched cells | Gulf |
| Orchid | Pastel caps on separate lilac islands. The path tucks into the keys. | Header and step islands unfold 40 ms apart | Sakura |

## Motion

The first frame accepts keys. Rows arrive in pairs, 10 ms apart with a 56 ms ceiling. Delayed help reserves the final bounds invisibly; the only visible object until reveal is the small prompt. Submenu and Back resize one surface over 140 ms on the theme’s curve. The chosen corner, edge midpoint or centre stays fixed. Pointer centres on the last point, clamped to the desktop. Only the incoming keys and path slide 12 px. No outgoing copy remains and text never stretches. Back restores the root scroll position.

Each key has a 24 px face and a 2 px lip. The face travels down those 2 px in 58 ms without moving the label. The action starts immediately. The menu closes in 122 ms (80 ms for Overdrive). The app confirmation waits until 180 ms so it never covers the keys.

Launch and Switch pull the closing menu up to 40 px towards the notch. At 48 ms the Bench’s own plate appears at the bottom of the notch. At 180 ms the outlined tab widens from 78 to 146 px. At 300 ms the card unfolds from that seam, or beneath the bar on a notchless display. The longest single move is the **260 ms fold**. Its 48 ms lead lets the text leave first, so the full exit takes 308 ms. The 560 ms fast confirmation and result dwells are reading time, not a continuous animation.

**Calm** uses only 90 ms fades. **Off** changes state instantly. Reduced motion maps Lively to Calm and keeps the fast acknowledgement static. **0.25×** stretches Lively playback, including simulated work, but not the help preference. The sticky **Replay** repeats the last demonstration or physical key in the current section.

## Coverage

The same controls, state sheet and live renderer are available in each theme. Tap a study title to replay it on the main desktop.

| State or setting | Where to see it |
| --- | --- |
| Layout, empty, short, typical, overflow | **Keys** 0 / 3 / 10 / 34. One layout; the 34-key study scrolls. |
| Waiting and help | **Help** Always / Delayed / Never. **Wait** uses the two-second delay, `?` reveals early, **Help** demonstrates the shortcut. Never still accepts action keys. |
| All actions | `D` submenu, `B` launch Bench, `A` app, `F` folder, `W` URL, `T` command, `S` switch, `P` back, `R` rearrange, `E` reapply. Action kinds drive behaviour, not decoration. |
| Platform labels | Compare **macOS** and **Windows/Linux** studies for Return, Page Up and Escape. The macOS symbols use 15 px system type in a 34 px column. Windows/Linux word legends use 12 px mono in a 46 px column (54 px for Ember and Overdrive). Tap either title to see the last rows of **34**. |
| Submenu, breadcrumbs, Back | **Submenu**, **Repos**, **Back** or `D`, `R`, `⌫`. The 16 px Back icon has a 32 × 28 px target. |
| Press, close, toggle, hand-off | **Fire**, **Close**, **Hand-off**. Try `A` across two openings with **Toggle apps** On or Off. |
| Miss, inline failure, persistent report | `Q` or **No key**; **Failed** for a transient action error. `T` or **Report** for a persistent build error. `Esc` or `⌫` dismisses it. |
| Position | **Place** offers all nine spots and Pointer. Tap the wallpaper or move the pointer while closed. **Screen** simulates the pointer display (Workspace 2) and Main (Workspace 1, mirrored wallpaper). |
| Appearance and material | **Appearance**, **Palette**, **See-through** 0–80, **Roundness** 0–28. Compare all four endpoint combinations, plus Ember at 80% and 6 px. |
| Motion settings | Sticky **Motion**, **0.25×**, **Replay** and the individual replay buttons. |
| Bench origin and modes | **Display** Notch / No notch. **Hand-off** uses the Leader desktop; the outcome buttons use the second desktop. **Success** opens an app, runs a command, opens a URL and folder, and switches Workspace. **Switch** moves and focuses windows. **Rearrange** places them. |
| Clean, fast, cancelling, cancelled | **Success** holds 1,550 ms. **Fast** settles at 180 ms without a card. **Cancel** finishes the current step, then shows the partial count. |
| Warnings and failure | **Unplaced**, **Unavailable**, **Layout issue**, **Failure**. Details and 4,200 ms dwell. Reduced clean/problem dwells are 1,000/3,200 ms. |
| Details and hold | Hover or focus for steps. Tap to pin and again to release. Leaving after expiry allows 360 ms to return. |

## Implementation notes

Each **Specification** includes both keycap widths, CSS, a TypeScript profile, resolved palette values and a motion table grouped by Leader, Hand-off and Bench. **Launch Studio** shows the press, catch and unfold against the bar, stacked on phones. [tokens.js](tokens.js) snapshots the shipped themes and first palette override per theme. [studio.js](studio.js) contains `menu`, `position`, `show`, `help`, `press`, `startRun` and `finish`. [design.css](design.css) separates the panel, bar and Bench treatments.

- `themes.ts`: pass the bar's resolved theme, appearance and overrides to the overlay, not a second theme picker. Add an optional inherited value for radius and transparency if the settings cannot distinguish defaults from explicit choices.
- `OverlayStyles.tsx` and `overlay.css`: use the existing key legends, labels and submenu flag. Set surface alpha to `1 - seeThrough / 100`. At 80% the tint is 20% opaque, with no backing layer. Blur and a text shadow help preserve contrast.
- Use `plateColour` and `plateGlyph` for both the tab and header. Try `B` (Studio), `S` (Focus) and `P` (Writing) to compare the sample profiles.
- `NotchBenchProgress.tsx` and `bench.css`: keep the existing threshold and dwell policy. Replace simulated 490 ms steps with actual events. Inline details need the in-app step results, not only the aggregate notch payload. The opaque card starts at the seam beneath the camera or bar.

**Open questions:** should saved 16 px / 30% defaults count as explicit overrides during migration? Should the persistent Bench error also offer a link to the full editor for recovery?
