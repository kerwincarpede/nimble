# Halo expanding island implementation review

Reviewed `0c4d42bd`, `181186b8`, `11843ff9` and `2cca0858` against the approved prototype, its Build notes, geometry and NOTES.md. **Request changes.** 0 blockers, 6 high, 7 medium and 3 low. Paths below start at `src/nimble/`.

## High

### H1. Layer-shell Wayland intercepts clicks across the display and drops the union

`src-tauri/src/bar/linux.rs:539–545,625`, `src-tauri/src/bar/session.rs:147–159,244–257`

Hover **Clock** on a 1920 pt top bar under Sway, Hyprland or KDE. A click at x=100, y=150 is far outside the centred 312 pt card. The code adds the whole expanded window to the input region, including that point. Hover has no click-away overlay to explain this. Place does nothing and fit returns an error that the page discards. Switching to a shorter Overview or from Overview to a narrower rail panel also immediately replaces the old surface size.

Implement session-checked placement and fitting for layer-shell. Retain the union until the page confirms completion, apply separate local row and visible body input regions, and leave the exclusive zone alone. Test a hover click in an underlying app and both switch directions on a rail.

### H2. The Windows and uncomposited X11 paint regions cut off the outgoing panel

`src-tauri/src/bar/windows.rs:1013–1035,1063–1076,1292–1300`, `src-tauri/src/bar/x11.rs:401–410,691–696`, `src-tauri/src/bar/appbar.rs:289–347`

Switch from a 720 pt Overview to a 312 pt Clock on top. The outer frame accommodates both, but the new Clock rectangle plus 24 pt on either side gives only 360 pt of drawable width once placed. Windows even starts with the old left coordinate and the new width. SetWindowRgn clips the outgoing content and morph. Uncomposited X11 also uses the hit rectangles for painting. On a rail the equivalent failure affects height.

Retain the previous painted row and card in window coordinates. Union them with the incoming bounds through settlement, reset the old card start on each session and separate paint bounds from input where supported. Test the actual native region halfway through a wide-to-narrow switch.

### H3. Native dismissal shrinks the macOS window before the close starts

`src-tauri/src/bar/macos.rs:313–318,368,1825–1849,1996–1999`, `src/bar/BarWindow.tsx:212–215,253–255`, `src/bar/HaloShape.tsx:46–48`

Click outside pinned details, let the panel lose key status or choose a Workspace in Overview. These routes bypass the awaited island close. AppKit restores the resting frame before emitting the cleared snapshot. React then tries to shrink the old body inside the short window. The body disappears abruptly and only its top strip can still draw. The ordinary Escape path does wait.

Release keyboard ownership and input promptly, but keep the current drawing frame until the page acknowledges the close for that session. Use a bounded fallback for a missing page and ignore completion after another open. Route Overview selection through the same close. Exercise click-away, blur and selection separately from Escape.

### H4. Resizing the content during close reopens the same details

`src/bar/panels/PanelHost.tsx:51–65,143–155`, `src/bar/island.ts:172–184,229–256`, `src/bar/BarWindow.tsx:212–215`

Press Escape and receive a content resize or fitted height snapshot during the shrink. The observer calls present on the closing host. That clears closing, cancels the fade and starts an open. The old close promise still calls the unqualified close command. In Chromium, adding 30 px of body padding during a Clock close made the shape shrink from 342 to 163 px, regrow to 376 px and show the content again before dismissal. A live reading or late fit can trigger the same observer.

Ignore placement and fit callbacks for the closing host, invalidate its outstanding work, and let only a new session interrupt a close. Check the closing session again before issuing and applying the close. Test a size change during both the fade delay and the shrink.

### H5. Transparent shadow space takes clicks on macOS, Windows, X11 and GNOME

`src-tauri/src/bar/appbar.rs:290–347,546–583`, `src-tauri/src/bar/macos.rs:1097–1138`, `src-tauri/src/bar/x11/geometry.rs:102–117`

The new test explicitly accepts (530, 40) for a body starting at x=546. Farther down, (530, 200) also intercepts a click, well clear of the fillet. The input rectangle includes 24 pt on either side and extends through the whole remaining window depth. During an initial 640 pt allocation or a tall-to-short switch that can include hundreds of empty points. Rails have the same issue on the other axis. The page can schedule hover leave over blank space, but it cannot deliver that click to the app below.

Use the drawn row and body bounds for Halo input, excluding shadow and unused union space. Account for the fillets and rounded corners. Keep paint padding separate. On macOS recalculate pass-through after a fit even with a stationary pointer, since update_panel resets ignoresMouseEvents. Test both transparent points and an adjacent point inside the body.

### H6. Custom multi-island Halo bars lose their panel surface

`src/bar/BarFace.tsx:360–365`, `src/bar/themes/theme-panels.css:465–481`, `src-tauri/src/bar/placement.rs:41–45`

Use a custom preset with `skin = "halo"` and `length = "islands"`. Rust retains separate placement and React omits HaloShape. CSS still strips the panel fill, border, shadow and gap. Chromium confirmed a transparent Clock dialog and no shape behind it. Text sits directly over applications.

Gate the expanding-panel CSS on the same eligibility as HaloShape, preferably with a shared rendered attribute. Restore the previous separate Halo panel style otherwise. Test a custom multi-island preset with the production styles.

## Medium

### M1. Initial closed Halo has one square corner

`src/bar/island.ts:163–168,326–332`, `src/bar/notchPath.ts:88–98`

On first paint the zero-width body starts at coordinate zero. Clamping puts it at the row start, leaving no room for the first inner corner. Chromium produced a straight line to (0, 34) on the floating row and (10, 32) on the camera housing. After opening and closing Clock those corners were correctly rounded. The same geometry rotates onto the other edges and applies to the drawn notch.

Centre the initial collapsed body and compute both normal row corners independently of the body span at zero depth. Assert identical closed silhouettes before the first open and after closing a wide Overview on each edge.

### M2. A capped early fit can discard the union while a switch is running

`src/bar/panels/PanelHost.tsx:143–151`, `src-tauri/src/bar/macos.rs:1722–1738`, `windows.rs:1413–1428`, `x11.rs:878–891` and `gnome.rs:817–831` in the same Rust directory

On a 620 pt rail with zero inset, switch from 720 pt Overview to 380 pt CPU with more than 596 pt of content. CPU already has the maximum 596 pt height. The page immediately requests more. The clamped result equals the current height, so the backend treats the request as settlement and shrinks the rail window by 340 pt during the morph. Conversely a growing request that arrives last can retain excess room. Height comparison cannot identify animation completion.

Send an explicit grow-only or settled phase with a monotonic measurement number. Allow only the latest settled measurement to shrink either dimension. Test a capped request during a switch, delayed delivery and a subsequent switch before settlement.

### M3. Fit and place can apply stale geometry

`src/bar/panels/PanelHost.tsx:50–60,139–151`, `src-tauri/src/bar/macos.rs:1730–1736,1950–1976`, `src-tauri/src/bar/gnome.rs:731–762`, `src-tauri/src/bar/windows.rs:1091–1110`

On a rail send two starts for the same session as a short panel grows. Deliver the second placement first. The late first start overwrites the correct one, and a fit preserves it. The hit area can miss visible controls. GNOME also checks the session before queuing work, then applies the start to whichever panel is open on the main thread. Windows reads the detail before taking the desktop lock, allowing a switch or close between validation and resize. These last two races predate the change.

Version placement and size together or atomically send one measured rectangle. Validate session and generation at the point of mutation under the same serialisation as close and switch. Test reversed delivery within a session and a queued old placement after a hand-off.

### M4. Short details jump along a rail after opening

`src/bar/panels/PanelHost.tsx:52–60,143–151`, `src-tauri/src/bar/placement.rs:151–163`

On an 850 pt side bar Chromium measured Sound at 245 pt tall with the row centred at 425. Its intended start is 302.5. The initial 640 pt allowance sets lastStart to 186, so it opens 116.5 pt too high. After the delayed fit the host jumps to the new start while the outline animates towards it. Layer-shell never fits it.

Clamp against the measured host height and the available end boundary, for example lastStart + allotted height − measured height. Place and draw from that same measurement before the first frame. Test both rails with a short and a scrollable panel.

### M5. The bottom bar still plays the separate panel animation

`src/bar/themes/theme-panels.css:465–477`, `src/bar/effects/morph.css:18`, `src/bar/BarWindow.tsx:25–34`, `src/bar/island.test.tsx:80–90`

With normal motion and the shipped morph profile, Chromium reported fx-morph-panel-up on the bottom dialog and none on the other edges. The later bottom rule ties the Halo rule in specificity. The old clip and scale run alongside the new fade. The four-edge test omits the effects stylesheets.

Exclude expanding Halo from the old effect or set animation-name on the stronger bottom selector. Run the computed-style test with the shipped preset and all styles in production order.

### M6. Keyboard focus enters details before the user asks

`src/bar/panels/PanelHost.tsx:84,116–118`, `src/bar/device/DevicePanel.tsx:181`, `src/bar/BarWindow.tsx:266–293`, `src/bar/island.test.tsx:134–147`

Open CPU or Sound with the keyboard. CPU takes title focus and Sound immediately focuses its range input, confirmed for Sound in Chromium. Left and right then adjust volume instead of continuing along the bar. The open-panel handler has no inward arrow action. The test manually refocuses CPU before pressing Right.

Keep focus on the initiating Halo capsule. Use along-edge arrows to switch and the inward arrow to enter the title or slider. Preserve slider keys once inside and Escape return to the current trigger. Test the real shortcut through Sound and back without manual focus changes.

### M7. Rapid hover hand-offs flash the outgoing content

`src/bar/island.ts:195–216,335–346`, `src/bar/hover.ts:3–5`

Switch again after 60 ms, before the 108 ms default reveal delay. cloneNode copies the DOM without the running Web Animation. The outgoing clone fades from full opacity, potentially showing a panel that never became visible. In a slowed Chromium switch the original body was at 0.53 opacity and the clone body at 1. Its independent rectangle can also paint beyond the shrinking outline.

Skip the clone if the content is invisible. Otherwise capture its current opacity and translation and clip the outgoing layer to the current shape. Test a three-capsule sweep before and during the reveal, including a tall-to-short switch.

## Low

### L1. The rim ignores speed and running motion ignores a change to reduced motion

`src/bar/island.ts:266–287,350–384`

At speed 3 the details take twice the default time but the rim still turns in 320 ms. Switching reduced motion on during a slow tween leaves the scheduled frames and Web Animations running. Starting with reduced motion already enabled does take the instant path.

Use the same speed multiplier for the rim and finish active motion, delayed closes and fades on a media-query change. Test the preference change mid-open and mid-close.

### L2. The benchmark measures path construction only

`benchmarks/bar.bench.tsx:201–210`, `src/bar/island.ts:362–384,403–435`

The varying depth makes this a useful path microbenchmark. A regression in per-frame style writes, gradient updates or synchronous measurement would leave its result unchanged. The tween itself stops at settlement and does not read layout on each tick. Actual rendering cost is unverified.

Keep a named path benchmark and add a representative frame through the real tween and DOM writes. Check a complete open, switch and close in a rendering trace for paint cost and idle frames.

### L3. New comments conflict with the repository standards

`src/bar/HaloShape.tsx:4–9`, `src/bar/island.ts:4–24`, `src/bar/themes/themes.css:450–452`, `src-tauri/src/bar/placement.rs:20–23`

The additions include explanatory comments in TypeScript, TSX, CSS and Rust, including Rust doc comments. The frontend and Rust standards explicitly prohibit them.

Move enduring design and protocol decisions into the design notes and express the rest through names and behavioural tests.

## Verification and remaining coverage

- Passed 107 Vitest tests across island, notchPath, halo and themes, plus 11 Rust placement and 23 appbar tests. The mock accepts fit and place without applying them. The Rust union test checks rectangle arithmetic alone. Neither exercises the full measurement and settlement sequence.
- Used the supplied Chromium harness and its existing bundle with mocked IPC, without launching Tauri. Checked the closed paths, all four animation names, rail placement, focus, interrupted close, outgoing opacity and custom multi-island fallback. The injected padding was a controlled resize. A real provider update during close remains unverified.
- No direct regression found in Monolith or Ember gap, hover or glass selection. Halo still selects only the floating row for native glass. The live dialog keeps its labelled role. The outgoing clone is inert, aria-hidden and stripped of IDs and dialog role.
- No change to reserved space found by inspection. Windows resize uses the existing appbar strip, X11 retains its strut, GNOME sends its existing strip, layer-shell changes surface size without setting a new exclusive zone, and macOS uses the closed reservation. Verify tiled window bounds before, during and after a switch on each desktop.
- **Unverified on native desktops** — actual AppKit frame timing and pointer delivery, Windows and X11 clipping, GNOME and layer-shell input, work-area stability, hardware and drawn notch appearance in WebKit, and screen-reader output. Native findings above follow the code paths and geometry. No desktop suite, full CI run or performance comparison was run.
