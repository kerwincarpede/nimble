# Halo design review · round 1

**Keep the island and split pill. Revise the interactions and Light palettes before hand-off.** The centred silhouette, black shoulders, quiet gaps and tiny gauges give Halo a recognisable identity. The bar carries no percentages or coloured underlines. Its biggest risk is losing the information and actions those icons stand for.

| Category | Score / 10 | What holds it below 9.5 |
| --- | ---: | --- |
| Visual appeal | 8.9 | Convincing silhouette. Graphite's bright edge and the thin Light numerals compete with it. |
| Polish | 7.2 | Phantom windows, stale peeks and motion that survives Reduce motion. |
| Cohesiveness | 8.1 | The palette ties windows and bar together. Charging and awake borrow unrelated accents. |
| Cleanliness | 8.8 | Good restraint. Four rings carry too many small marks and the single-account layout leaves a large hole. |
| Usability | 6.2 | Missing actions, inaccessible states and misleading power readings. |
| Ease of use | 6.6 | Desktop and close-up behave differently. Phone readers have to chase the details. |

I reviewed [the prototype](index.html) against [the inventory](../PANELS.md) sections 0 and 1 and the capsule requirements throughout, plus [Nimble's design language](../../../standards/design.md). I used the matching doctype-wrapped copy in headless Chrome, checked both appearances, measured a 1512 px viewport and a 390 × 844 viewport, and emulated reduced motion. This covers the simulated displays, not physical camera hardware or native webviews. The panel interiors are outside this review.

## Findings in priority order

### 1. Required actions lead nowhere · high

In `bind`, `pin` and `setCurrent` (lines 752–800, 840), clicking the current slot returns immediately. **+3** is a static tile. The awake cup pins “Click to stop” and a second click dismisses it. Clock promises a calendar and Sound promises scroll and mute, with no matching handlers. The desktop ignores all reading clicks. Someone trying the hero first can reasonably conclude that the icons do nothing.

- Route the current slot and **+N** to the same Overview. Keep hover on slots informational. Make the cup stop display awake on first activation and remove it after success. Let **Front app** be a passive image with a name tooltip.
- Give both views the same reading behaviour. Open the matching panel on pin with the exact reading at the top. Wire Sound's slider and mute button and Clock's calendar, or remove unsupported instructions until those controls exist. Never open a Front app or Network panel.
- Support `⌥B` or `Alt+B`, arrows, Home, End, Tab, Enter and Space. Restore trigger focus on Escape. Keep the duplicate scaled bar out of the accessible tree if the close-up is the keyboard surface.

### 2. Empty Workspaces show three windows and state goes stale · high

Select **3** or **5**. The tooltip says Empty but `rects(0)` falls through to the three-window layout (line 726). Chrome created three `.win.undefined` elements, one focused. Ghostty remains dimmed, claims two windows even on an empty desktop and can return at full opacity after a re-render. Focusing then activating **4** leaves “Showing on another display” in the peek while the slot has `aria-current=true`.

Return an empty array for zero windows. Derive windows, front app, counts, display and tooltip from one snapshot after each switch. Hide the app when empty, keep the previous app only while Nimble is in front, and supply a generic icon fallback. Update the open slot description immediately.

### 3. Battery and AI can report the wrong state · high

- **Battery** (492–505). At 20% discharging it looks normal, at 16% amber, at 0% it still has a full cell. The 96% “Full” sample is just four cells. Plugged in without charging and fully charged have no state. A missing battery leaves a blank button. Use zero cells at 0%, red at **≤20%** discharging, green for full or connected, a bolt only while charging and a plug for connected but idle. Use `#51d89a` Dark and `#08754d` Light for power, independent of accent. Remove the button when absent. Include level, power source and charge state in the label.
- **AI usage** (557–598). Lowest excludes sign-in but can select a waiting account and then hide its balance. All signed out gives no button. One hard-coded limit per account cannot represent an exhausted longer limit. Missing values can render as zero or invalid arc geometry. Select the shortest limit unless another is exhausted, then pick the lowest valid account. Preserve the last known balance and age through back-off. With no reading show a dashed provider or **AI —** in Lowest. Key by account ID so two Claude accounts do not update the same button. Add a letter fallback for unknown providers.
- The four provider examples, two modes and thresholds below 30% and 10% are present. Add a 0% sample, two accounts with one provider, missing data, failed check and stale after 15 minutes. Fade the whole stale item and dash the **arc** in Lowest. Now only the track is dashed. Announce provider, account, limit, percentage left, age and checking, stale, waiting or sign-in status. The tour retains a “12% behind” note as the balance changes. Recompute it from pace and remaining balance.

### 4. Three Light pills fail text contrast and some states rely entirely on hue · high

Halo Light reaches only 3.07:1 at the mint end. Dusk and Moss also miss 4.5:1 at one end. The MacBook always uses Dark tokens on black, so switching appearance there hides the problem. Apply the tested pairs below and review them on **External**. Use a second shape cue for severity, especially on Dusk.

The clock, number and error text compute to 13 CSS px, consistent with the shipped Ember size. In this browser artifact literal 13 pt is 17.33 CSS px. For the owner's literal minimum use `13pt` on those elements and overflow, a 24 px high pill, and slots at least 28 px wide, growing for longer numeric names. Replace the 9 px terminal text with an 18 px SVG app mark. Keep tabular figures. Recheck the width after fonts load.

### 5. Peeks clip on phones and pins are unreliable · high

**Page width passes.** Chrome reported 390 px for both viewport and document. The close-up is a separate 342 px scroller over an 869 px stage. At its left edge Claude's 422.7 px peek ran from x=32 to 455 while the viewport ended at 366. The error sample also measures 244 px inside 223 px. The current `fit()` recentres the scroller on every tour step and clock update.

- Put the peek in an overlay outside the scrolling stage. Cap it at `min(400px, scroll.clientWidth - 16px)` (326 px here), wrap lines and clamp to the visible 8 px margins. Measure after adding pinned details, then reposition on scroll, resize and content changes. Give the error tile a full row at ≤520 px and remove its 1.2× scale. Centre the close-up only on initial layout or display change.
- Pin CPU, then hover Memory. `show()` discards the pin. Clicking outside leaves it open. Changing appearance can leave an invisible pin that consumes the next click. Preserve a pin until explicit selection, same-trigger toggle, outside click or Escape. Clear timers and references on re-render. Connect the visible description using `aria-describedby` and hide inactive tips from assistive technology.
- Match the inventory's 140 ms initial delay, 60 ms hand-off, 280 ms leave grace and 6 px gap. Allow the pointer to cross into the details. The current 220/instant/160 ms and `pointer-events:none` make this difficult. Use 68% ink for secondary Light details. The current 52% ink gives about 3.6:1 over the base surface.

### 6. Reduced motion still moves and ordinary switches animate the whole page · high

With reduced motion enabled, **Motion → Rim → Play** started **59** animations of 1,100 ms each in Chrome. The selector matches every `.halo`, including state samples and palette scenes. CSS keeps 120 ms transitions and delays, and entrance still fades. Use `animation:none!important` and `transition:none!important` on elements and pseudo-elements. Route all Web Animations calls through one reduced-motion guard, including Play. On preference change cancel running effects and settle immediately. Target only the two live roots and cancel the previous turn on rapid switches.

The default sheet blinks, pulses, spins and sweeps indefinitely. Waiting can last many minutes. Replace those loops with static state marks and a single 180 ms emphasis on entry. Keep Loop as a deliberate preview only. A critical battery should stay fully visible. Animate the pill with translated ends and a scaled centre, avoiding per-frame layout from `left` and `width`. Move the peek with a transform and rotate a clipped rim layer instead of repainting an inherited gradient angle across the page.

### 7. The remaining inventory needs live examples · medium

| Requirement | What survives and what to change |
| --- | --- |
| §0 groups and platform | All eight standard kinds are represented. Keep Workspaces alone in the centre. Add a default no-account case, enable AI on first account, suppress it on Windows and demonstrate moving a reading between ends. Use app, AI, system, device and clock clusters with 2 px inside and 10 px between. Order the right side CPU, Memory, cup, Battery, Volume, Clock. Insert the cup before Battery, else Volume, else Clock, else last. |
| §0 narrow and wide | Both displays always use the compact app and clock. Add 1,499 and 1,500 logical px fixtures. Below 1,500 compact slots and keep app and memory icon-only with no date. Above it offer app name and short date in the wide sample. Preserve the owner's icon-only variant through peeks and names. Use system time including 12-hour formats and an unavailable state. |
| §0 errors | Only management off appears. Add the AI-disabled, keyboard capture, AI refresh, awake-off-only and missing awake-service examples with their full inventory text. Associate the error with its originating Workspace, clear it on switch, and show the full message on hover and focus. Remove the hard-coded Workspaces remedy for unrelated errors. The 3,200 ms fold fires after the tour clears it at 2,300 ms. Hold that step for 4,200 ms or remove folding and cancel old timers. |
| §0 panels | The compact peek is the only detail surface. Demonstrate the seven entry points with maximum widths of 720, 380, 380, 400, 340, 320 and 312 px for Overview, CPU, Memory, AI, Battery, Sound and Clock respectively. Fit content, allow 24 px shadow and 10 px edge margins. Overview height is 64 + 208 px per display row. |
| §1 slots | Current, occupied, elsewhere and empty are visible. Add a named Workspace, a numeric name differing from its position, display ID, focused/showing state and count. Use numeric names verbatim, position otherwise. Label by actual name and include status **and** count, even for current and elsewhere. Keep dot slots minimal but expose their shortcut on focus. |
| §1 overflow and off | Exercise 12 Workspaces with the current one last. Select nine by current, elsewhere, then others, retain display order and append **+3** labelled “3 more Workspaces”. Split after limiting. Give the off icon the complete accessible description “Window management is off. Turn it on from Workspaces in Nimble.” Keep Overview disabled. |
| §1 sleeve | The switch has a rim turn and cross-camera hand-off. Add Bench progress with plate, name, mode, settled/total, current item and ring, cancellation, success and problem results with Details. Use a flash alone below 300 ms, hold success 1.55 s and problems 4.2 s, pause on hover and hide during panels. Show a separate directional switch sweep and a 1.2 s layout notice sample. |
| CPU and Memory | Present readings, bands and dashed unavailable samples work visually. Make no-reading states selectable with real labels. Expire CPU after 4 s. Support pressure unavailable on macOS and omit pressure on Windows/Linux instead of interpolating “undefined”. Include pressure in the accessible description. |
| Sound and awake | Add an unmuted zero example, unavailable level distinct from no output, and the retained numeric level in the muted label. Use amber signal steam or cup, e.g. `#ffbf52` / `#915000`, with “Let the display sleep” and “Display is kept awake. Click to let it sleep.” |
| State sheet | Many examples are enlarged, inert spans with hidden SVGs. Provide a labelled button per example that loads the exact value into the close-up and opens its peek. Include a 1× size option. Generate colour descriptions from the active palette or use state names. “Cyan”, “mint” and “amber” become misleading on other palettes. |

### 8. The spec needs a usable palette contract · medium

The token block mixes illustrative syntax and data. The wallpaper entries are invalid expressions, the window edge is 2 px despite the 1 px description, and the block omits segment, segmentHigh, line, fill, chart, meter and pace. Supply valid wallpaper objects with id, name, appearance and description, and all base ThemePalette fields. In the eventual integration register `accent2` in the theme token mapping, carry per-look focus values through the frontend and backend and honour user overrides. The current override reader only maps known colours and a panel blur. A sibling `focusOpacity` in the sample JSON alone will have no effect. Bundle Geist and Geist Mono for the app. The artifact currently relies on Google Fonts.

## Palette measurements and replacements

Ratios below are to 1. I composited each surface over each of its three wallpaper base colours in sRGB, using 78% surface in Dark and 80% in Light. I then linearised RGB and divided lighter relative luminance plus 0.05 by darker plus 0.05. Ranges cover the three bases, excluding blur, glare and wallpaper highlights. The first pair is the actual on-colour against each opaque gradient endpoint. The last pair measures the two focus stops at the current opacity against the simulated window fill (#12151f or #fbfcfe), a separate estimate of prominence. I used 4.5 for small text and 3 for meaningful icon details as review thresholds.

| Palette | Number c1 / c2 | Warn | Bad | Ink | Focus c1 / c2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Halo Dark | 10.01 / 14.07 | 11.99–12.14 | 6.99–7.08 | 16.92–17.13 | 4.22 / 5.50 |
| Halo Light | **3.37 / 3.07** | 3.72–3.80 | 4.65–4.74 | 17.03–17.36 | 2.02 / 1.94 |
| Orchid Dark | 7.22 / 7.94 | 11.88–12.05 | 6.93–7.03 | 16.77–17.01 | 2.97 / 3.13 |
| Orchid Light | 5.22 / 4.52 | 3.70–3.77 | 4.62–4.71 | 16.92–17.23 | 2.28 / 2.23 |
| Dusk Dark | 10.33 / 6.78 | 14.36–14.62 | 5.77–5.88 | 16.56–16.86 | 3.02 / 2.29 |
| Dusk Light | **3.59** / 4.80 | 4.90–4.99 | 5.71–5.82 | 17.10–17.44 | 1.71 / 1.96 |
| Frost Dark | 8.92 / 9.26 | 11.76–11.96 | 6.85–6.97 | 16.59–16.88 | 3.90 / 4.02 |
| Frost Light | 4.69 / 5.11 | 3.73–3.79 | 4.66–4.74 | 17.05–17.35 | 2.33 / 2.43 |
| Moss Dark | 12.01 / 9.82 | 11.77–11.95 | 6.86–6.97 | 16.62–16.87 | 4.44 / 3.80 |
| Moss Light | 4.74 / **4.04** | 3.76–3.83 | 4.70–4.78 | 17.22–17.51 | 2.13 / 2.04 |
| Graphite Dark | 17.65 / 6.71 | 11.85–12.04 | 6.91–7.02 | 16.72–17.00 | 8.50 / 3.71 |
| Graphite Light | 16.87 / 6.13 | 3.70–3.77 | 4.62–4.71 | 16.94–17.27 | 6.14 / 3.12 |

**Weakest overall is Dusk. Halo Light has the weakest numeral. Frost is the safest starting point.** All solid warnings clear 3 on the assumed surfaces. The shared Light warning lacks headroom for text. Use `#955500` where warning text is needed, retaining Dusk's bespoke yellow-brown. Keep white Light numerals with the pairs below. The proposed focus settings aim for a steady 2 px edge near 3–4:1 on the sample windows. Check them against real app chrome before shipping.

| Palette | Dark and Light changes | Focus now → proposed Dark / Light |
| --- | --- | --- |
| Halo | Keep cyan and mint in Dark. Both separate well from warm states. Use Light `#087aad → #007c53` (4.78 / 5.24). This also fixes the original mint's 2.87 minimum against the bar. | 60% → 50% / 75%. Reduce the bright mint edge. |
| Orchid | Amber is clear. Pink competes with red in both looks. Keep Dark violet and pink but use coral bad `#ff6250`. Use Light `#7048d6 → #b73291` (5.85 / 5.41) and bad `#b80021`. | 55% → 60% / 70%. Dark is close already. |
| Dusk | Amber competes with yellow and rose with red. Keep Dark `#ffb36b`, shift rose to `#ed8bcd`, keep `#ffe066` warning and use `#ff6250` bad. Use Light `#b05009 → #ba356c` (5.25 / 5.51), `#805900` warning and `#b80021` bad. Require a shape cue even after recolouring. | 45% → 55% / 75%. The Light edge is hardest to find. |
| Frost | Keep both pairs. Cool accents separate from amber and red in both appearances. | 60% → 55% / 80%. Dark at 60% is also reasonable. |
| Moss | Keep Dark. Lime approaches yellow at a glance, particularly beside the cup. Use Light `#557f16 → #097c66` (4.74 / 5.14). Red stays distinct. | 55% → 50% / 80%. |
| Graphite | Both states stand out in both looks. White elsewhere rings compete with normal ink. Use Dark `#cbd1dc → #8f98ab` (12.67 / 6.71) and retain Light. | 70% → 60% / 70%. The original Dark white end is conspicuously bright. |

## Legibility at actual size

At 18 px the 24-unit SVG's 1.7 stroke is about 1.28 px. The four battery cells are only 1.95 px wide. At 22 px a provider mark spans roughly 6–7 px. The large state tiles exaggerate the separation. These are the pairs most likely to be mistaken, in both looks.

| Pair | Concrete change |
| --- | --- |
| Memory vs battery, especially full | The pins and terminal carry the distinction. Use three square RAM dies with 2.5 px bottom contacts and a 2 × 4 px battery terminal. Keep the bolt cut-out at least 1.5 rendered px. |
| CPU high vs very high, memory warning vs critical, low vs critical battery | Same filled silhouettes when motion stops. Cut a 2 px vertical warning stroke or a small exclamation into the critical centre. Keep CPU idle hollow and normal genuinely half-filled. |
| Medium vs high volume, muted vs unavailable in Light | The outer wave and dim cross disappear first. Give waves 1.5 px strokes and 1.5 px clear gaps. Use a 6 px X for mute, a 6 px dash for unknown level, and no ghost waves at zero. |
| Empty vs elsewhere, especially Graphite | Keep the 7 px hollow empty circle. Give elsewhere a 10 px rounded square with a 2 px border. Keep occupied solid. |
| AI fresh vs checking when still, stale vs waiting, 0% vs tiny balance | Use a fixed refresh arrow, a dashed stale arc and a pause mark respectively. Suppress the round cap at 0%. Move the pace pip outside the track with a 1 px surface halo so it cannot vanish into the same-colour fill. |
| Codex vs Antigravity, Copilot vs Claude | Enlarge simplified provider marks to 9–10 px inside the existing 22 px ring. Give Copilot two separated eyes. A lone Lowest ring needs its mode in the accessible name. |

## Centring and motion

**Geometry passes for the supplied fixtures.** At 1512 × 982 the 789 × 32 island and the 185 × 32 camera both centred at x=756. The opening ran from 663.5 to 848.5 with 6 px clearance per side. Three slots sat on each side. Lowest preserved the split but left 156 px between the left cluster and slots. The external close-up used a 578 × 34 island and 140 px Workspace group on the same centre line, with an 8 px top inset and no camera. Keep equal sides. Align the smaller cluster towards the slots with a 10–16 px gap, leaving surplus space at the outer end. Use measured camera bounds and height, reserve the gap before laying out content, remeasure after font load and test odd counts, overflow, long errors and extra accounts. Collapse optional text before sacrificing clearance.

**It reads as a customised Hyprland desktop with a Waybar-style status bar.** The 45° cyan–mint edge, tiled gaps, rounding, active pill, state glyphs and hover readings do the work. The [Hyprland example configuration](https://github.com/hyprwm/Hyprland/blob/main/example/hyprland.lua#L1120-L1162) uses the same easeOutQuint (0.23, 1, 0.32, 1), a 400 ms layer fade and almostLinear Workspace fades of 121 ms in and 194 ms out. Halo's 20% slide, spring and stretched pill are deliberate adaptations. Label them accordingly.

Keep quint for the lead and (0.05, 0.9, 0.1, 1.05) for the tail. The current 440 ms pill and 540 ms cross-camera sequence lag the 300 ms desktop. Try 280 ms total, with the lead reaching its destination at 42%, or 140 ms out plus 180 ms in starting at 100 ms across the camera. Fade the number in with the arriving pill. Use 240 ms for the slide, 400 ms for entrance with 12 ms stagger overlapping it, 180 ms for icons, 260 ms for arcs and one 500 ms rim turn. The current 620 ms notch reveal and stagger finish at different times, and the motion card lists only the 520 ms external entrance. Make the demos and timing cards share one set of values.
