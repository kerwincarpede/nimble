# Monolith and Ember, refined — designer notes (Claude Opus)

Page: `index.html` (with `styles.css`, `app.js`, `data.js`). Sections `#changes`, `#opus-monolith`, `#opus-ember`; each theme has `-live`, `-edges`, `-caps`, `-panels` and `-spec`.

## Self-scores

| Category | Score | Why |
| --- | --- | --- |
| Visual appeal | 9.5 | Both themes keep their character and now read as finished: the obsidian sleeve and the lit Ember cap make the camera part of the bar, and Ember's panels pick up the slant in every meter. |
| Polish | 9.5 | Shared baseline, reserved tabular widths, 8 pt camera gaps on both sides, matched radii (8 / 6 / 11 / 12 Monolith, 2 / 4 Ember), no glow, unit glyphs sized down. Measured on the real-size close-ups. |
| Cohesiveness | 9.5 | One capsule family per theme; panels, key hints, focus ring and switch motion use the same materials and curves as the bar. |
| Cleanliness | 9.5 | Colour only as a signal (warn, bad, ok, the cup); Monolith's icons are ink; Ember lost the current-Workspace glow. |
| Usability | 9.5 | Hover peeks with pinning, menu-bar style moves between capsules, ⌥ shortcuts that toggle (hold ⌥ to see each capsule's letter) with a key strip, Esc returns focus, hit targets to the screen edge, every capsule state in the sheet. |
| Ease of use | 9.5 | Notch Auto / On / Off per display reads at a glance in the six close-ups; the focus slider updates the live window and the real-size ring together, with the recommended value one click away. |

## Recommended focus defaults

Monolith: the accent at 50% (Obsidian), 55% (Lagoon, Iris, Glacier), 50% (Orchid, Lichen); light looks 40–50%. Ember: the accent eased 34% toward the ink (18% on light) at 45%, Carbon 40%, Juniper and Damson 50%. The spec table lists every hex.

## Round update from the lead

- **AI rings kept (#380) and refined.** By provider stays a ring round each provider mark with the % beside it. Monolith: 20 pt ring, 1.75 pt round-ended arc in the accent (ink on Obsidian) on an 18% ink track, 11 pt mark. Ember: an 18 pt ring of ten cells, like its meters, on a 17% accent track, 10 pt mark. The even-pace pip sits on the ring when an account runs behind (a haloed amber dot, an amber diamond on Ember); 30% and 10% turn ring and value warn and bad; a 429 wait dots the track and adds ◷, a lost sign-in slashes the mark. Lowest balance keeps the 16 pt ring, the name, ↘, the % and the reset hint.
- **Option keys replace the leader.** ⌥A AI usage, ⌥B Battery, ⌥P CPU, ⌥M Memory, ⌥S Sound, ⌥D Clock, ⌥W Workspaces; the same key again closes; ← → move to the neighbour; Esc closes. Holding ⌥ shows each capsule's letter; the key strip in a keyboard-opened panel says "⌥A or esc closes". On a phone, Show ⌥ keys shows the hints and takes a plain letter.

## Decisions worth a second look

- **The Overview opens on hover** after 450 ms, against PANELS.md section 2 ("never opens on hover"), because the owner asked for Workspaces among the hover capsules. The longer delay keeps a click on a number from triggering it.
- **Pinned panels follow the pointer along the bar**, like menus in a menu bar, instead of staying put.
- **Monolith's row is 32 pt everywhere**, so a desk with a MacBook and an external display has one bar height. Ember stays 28 pt on a display with no notch and grows to 32 pt with Notch On.
- **Off on the MacBook** keeps the row at 32 pt (a bar under the notch would leave the camera hanging below it), and puts the Workspaces 10 pt left of the camera.
- **The AI Left column shows "58%"** under a "Left" heading instead of "58% left", so Ember's mono panel fits 400 pt; the aria label still says "58% left".
- **The slider is labelled Focus opacity**: the brief's Focus transparency, measured like Nimble's existing `opacity` setting (100 = solid).

## Remaining weaknesses

- CPU, Memory, Sound, Clock and the Overview are compact versions for the live desktop. They keep their main fields, but the CPU chart has no hover or slider inspect readout, the Overview has no arrow-key grid, and Bench progress and the layout-change notice were not redrawn this round.
- At Fit zoom on a laptop the live bar is about 60% of real size. The real-size close-ups and 1:1 zoom cover that, but a loupe would be nicer.
- Only the top and bottom edges are shown, as the brief asks; side rails are unchanged from the shipped themes.
- On Windows and Linux browsers some ⌥ (Alt) letters are taken by the browser itself (Alt+D focuses the address bar); the page's Show ⌥ keys button is the fallback there. The real bar has no such conflict.
- The focus ring uses CSS relative colour syntax (`rgb(from …)`), so it needs Safari 16.4 or later on the owner's phone.
- Light looks are drawn but less tuned than dark; Carbon has no light look of its own (palettes.json gives it the same values).

## Checked

- 1440 px and a true 390 px (iframe wrapper `shots/phone.html`): no horizontal page scroll; crops, stage, tables and code scroll inside their own frames.
- Hover open, move along the bar, grace close, click to pin, ⌥A open and ⌥A again to close, ⌥D then ←, Esc, Workspace switch on both themes, bottom edge opening upward, light look. No console errors.
- `prefers-reduced-motion`: CSS turns animations and transitions off; the switch marker and panel height easing are skipped in JS.

Screenshots are in `shots/`; the capture scripts beside them use playwright-core with the system Chrome.
