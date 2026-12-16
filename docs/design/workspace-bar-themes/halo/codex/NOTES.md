# Tide

[Open the prototype](index.html). Start with **External**, **Dark** and **Shoal**. Switch to **MacBook** and select the outlined square to see the marker cross the camera gap. **Play states** runs 18 examples. The full sheet has 93 selectable samples.

## Self-review

These scores reflect my assessment of the browser prototype after iteration. They are subjective. I have no independent usability study.

| Category | Out of 10 | Reason |
| --- | ---: | --- |
| Visual appeal | 9.7 | The sun and sea motif ties the drawn landscape, terminal and page mark together. |
| Polish | 9.5 | A clipped hand-off keeps the camera clear. Bench notices and long error messages fit on the phone after revision. |
| Cohesiveness | 9.7 | One colour set drives the capsules, panels, terminal and window edge. Status colours keep their roles in both appearances. |
| Cleanliness | 9.6 | A single number anchors the row. Shapes carry the readings and the account rings give the pace without extra labels. |
| Usability | 9.5 | The same controls drive both scales. Keyboard access, persistent details and a real calendar work across the samples. |
| Ease of use | 9.5 | The tour, jump buttons and return link keep the catalogue usable on a phone. |

## Design references

[Waybar’s Hyprland module](https://github.com/Alexays/Waybar/wiki/Module%3A-Hyprland) distinguishes active, visible, persistent and empty slots. Tide uses a numbered marker, a square outline, a solid dot and a hollow dot. The [Hyprland example](https://github.com/hyprwm/Hyprland/blob/main/example/hyprland.lua) defines the layer fade and the easeOutQuint and almostLinear curves. The clipped hand-off and single sweep are Tide’s own adaptations. The page generates the timing sheet from the animation settings.

## Checks

- Headless Chrome on macOS at 390 × 844 and 1440 × 844. Ran every state in both display modes, checked the simulated width, measured the centre, checked visible peeks against the viewport and checked for horizontal page overflow. The 1,499 and 1,500 samples select a flat display.
- Exercised all seven panel triggers, Escape focus restoration, Alt+B, End, Enter, Sound mute, the calendar crossing into January, stopping display awake, empty and elsewhere switches, and Bench details. Checked the cross-camera animation with motion enabled, then changed the system preference mid-flight. Ran the entire tour with a virtual clock and reduced motion. No animations remained.
- The initial Bench notice clipped in the phone scroller. It now occupies its own row. Long errors exceeded the MacBook width by 11 px in the first pass. Compact mode shortens the line and keeps the full message accessible. Retested with all readings on either end, wide labels, a 12-hour clock, long errors and 5, 6 or 12 Workspaces.
- Minimum measured WCAG contrast across the ten opaque colour sets was 6.56∶1 for the active number, 6.23∶1 for warning, 5.72∶1 for critical and 13.85∶1 for ink. Ratios use the specified solid colours before antialiasing.

## Remaining limitations

- This is a top-edge simulation. Camera dimensions are a fixture. Physical cutouts, native webviews, Windows and Linux font metrics and assistive technology still need native testing. The offline page uses local fonts with system fallbacks.
- The phone keeps the actual-size bar in a horizontal scroller. A MacBook camera takes much of that width. Use **Apps**, **Slots** and **System** to jump between groups. The centre belongs to Workspaces, so the visible outer groups can have different lengths.
- The panels use illustrative readings and a subset of the full app interiors. Commands, AI checks, output changes, Bench actions and display awake only change local sample data. The sample expiry demonstrates a missed CPU update. There is no live system polling.
- The implementation section supplies theme data and registration snippets. The application still needs a Tide effects profile, camera geometry and per-look focus wiring. The snippets have not been compiled in Nimble.
