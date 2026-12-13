# Popular bar styles on Linux and macOS: research for Nimble bar presets

Researched 13 December 2026. Star counts are from the GitHub API on that date. Sizes are logical pixels at 1x. They are typical ranges taken from defaults and widely copied configs, not fixed rules.

## Where the ecosystem stands

- **Tools.** Polybar has 15.4k stars, eww 12.8k, Waybar 12.2k and SketchyBar 12.7k. The Quickshell-based full shells have taken over the top of r/unixporn: end-4/dots-hyprland has 16.9k, Caelestia 13.7k, Noctalia 12.7k and DankMaterialShell 9.4k. HyDE has 9.8k and ML4W 5.1k. JaKooLit's Hyprland-Dots (3.6k), HyprPanel (2.2k), ironbar (1.5k) and simple-bar (1.6k) are smaller.
- **Trends.** Waybar "islands" are still the default look for dotfile bundles. Quickshell shells add Material-style bars that hug the screen edge and vertical rails. Powerline segments come from the Polybar era and are now rare in new posts, but people still recognise them.
- Nearly every modern tool docks to **all four edges**. Waybar, Noctalia and Caelestia do this through Wayland layer-shell. Noctalia exposes a useful vocabulary: `thickness` (height on a horizontal bar, width on a vertical one), `margin_edge` (a positive value makes the bar float), `margin_ends` (in px or %), `radius`, `concave_edge_corners`, and a `capsule` on each widget with `capsule_thickness = 0.76` of the bar ([Noctalia bar docs](https://docs.noctalia.dev/noctalia/v5.6.0/bar/)).

## 1. Ranked styles

### 1. Floating islands (grouped capsules)
- **Edge and shape.** Top edge. The bar background is transparent, with 2 to 4 rounded groups pinned left, centre and right. The wallpaper shows in the gaps.
- **Size.** 30–40 px tall, 6–10 px from the edge, 4–8 px between groups. Corners are 10–16 px or a full pill.
- **Layout.** Left: launcher or logo, then workspaces. Centre: the focused window title or the clock. Right: tray, network, audio, battery, then clock or power.
- **Workspaces.** Numbers or dots. The active one is a wider, accent-filled pill, and occupied ones are dimmed.
- **Colour.** Translucent dark surfaces at 70–90% opacity, often blurred, with an accent border or accent text. This is the catppuccin and rose-pine look.
- **Examples.** [HyDE Waybar groups ("islands")](https://hydeproject.pages.dev/en/configuring/waybar), the [HANCORE waybar-themes island version](https://github.com/HANCORE-linux/waybar-themes), and [FelixKratz's SketchyBar setup](https://github.com/FelixKratz/dotfiles), which groups items in brackets.

### 2. Full-span strip (classic)
- **Edge and shape.** Top edge, occasionally bottom. One solid strip from edge to edge, square corners, no margin.
- **Size.** 24–34 px tall. i3bar and Polybar sit near 24–28 px, the GNOME top bar near 32 px, and Noctalia defaults to `thickness = 34`.
- **Layout.** Left: workspaces. Centre: the window title, or the clock as GNOME does it. Right: status and tray.
- **Workspaces.** Numbered boxes, with the focused one filled.
- **Colour.** Opaque theme background, single-colour text.
- **Examples.** The i3bar default, the [Hyprland wiki's list of status bars](https://wiki.hypr.land/0.50.0/useful-utilities/Status-Bars), and the GNOME Shell top bar.

### 3. Floating full-length bar
- **Edge and shape.** Top edge, or bottom on KDE. One rounded bar with a margin on every side, so it reads as a card.
- **Size.** 32–44 px tall, 6–12 px margins, 10–16 px corners. One published SketchyBar config uses 36 px height, 12 px corners, 12 px margin and an 8 px y-offset ([esh2n](https://esh2n.github.io/dotfiles/en/workspace/sketchybar)). The KDE Plasma 6 panel floats by default at about 44 px and drops its margin when a window touches it ([KDE proposal](https://invent.kde.org/plasma/plasma-desktop/-/issues/73)).
- **Layout.** Same left, centre and right layout as the strip.
- **Colour.** Opaque or blurred, sometimes a 1 px outline, often a shadow.
- **Examples.** The [SketchyBar bar properties](https://felixkratz.github.io/SketchyBar/config/bar) (`margin`, `y_offset`, `corner_radius`) and the KDE Plasma 6 default panel.

### 4. Vertical rail
- **Edge and shape.** Left edge, sometimes right. A narrow column the full height of the screen, either flush or floating.
- **Size.** 36–56 px wide.
- **Layout.** Top: logo, then workspaces. Middle: the active window's icon, or a media icon. Bottom: tray, status icons, a stacked clock, then power.
- **Workspaces.** Dots or shapes in a vertical list. The active one is a taller pill. Some rails show each workspace's app icons.
- **Colour.** Opaque, matching the frame or panels.
- **Examples.** [Caelestia](https://www.starryhope.com/linux/caelestia-shell-hyprland/) uses a left rail by default. Its workspaces have `displayType: "shapes"`, `showWindows`, `perMonitor: true` and `maxWindowIcons: 5` ([README](https://github.com/caelestia-dots/shell)). The [Waybar wiki examples](https://github-wiki-see.page/m/Alexays/Waybar/wiki/Examples) include vertical right-side bars and a Niri setup with bars on both the left and right.

### 5. Edge-hugging frame (concave corners)
- **Edge and shape.** Top or left edge. A bar attached to the screen edge whose inner corners curve inward, so it melts into the wallpaper. It is often continued as a thin border around the whole screen.
- **Size.** Bar 32–44 px. Caelestia's border is 10 px thick with 25 px rounding.
- **Layout.** The same as the strip or the rail. Pop-out panels open seamlessly from the bar.
- **Colour.** One opaque surface colour for the bar, frame and panels, with Material You colours taken from the wallpaper.
- **Examples.** Caelestia `border.thickness 10, rounding 25`, Noctalia `concave_edge_corners`, and [end-4/dots-hyprland](https://github.com/end-4/dots-hyprland).

### 6. Single centred pill
- **Edge and shape.** Top centre. One compact island holding only workspaces and the clock, sometimes growing to show media or notifications. It is a cousin of the "dynamic island".
- **Size.** 28–36 px tall, sized to its content or 15–30% of the width, 6–10 px from the edge, full-pill corners.
- **Layout.** Workspaces, then the clock, sometimes with battery or volume icons.
- **Colour.** Dark and translucent. The space around it lets clicks through.
- **Examples.** A highly upvoted r/unixporn post with "just one pill that morphs into everything" ([mirror](https://r.datuan.dev/r/unixporn)), Noctalia `margin_ends = "15%"` with `click_through`, and the ML4W "Glass Center" theme with workspaces in the centre ([ML4W Waybar wiki](https://github.com/mylinuxforwork/dotfiles/wiki/Waybar)).

### 7. Bare text (no background)
- **Edge and shape.** Top or bottom. Text and icons float straight on the wallpaper, with no bar surface.
- **Size.** 20–28 px tall.
- **Layout.** Sparse: workspaces left, clock right.
- **Workspaces.** Plain numbers or glyphs, with the active one in an accent colour or underlined.
- **Colour.** Transparent, with text shadows or wallpaper-matched colours.
- **Examples.** lemonbar and yambar setups, and minimal [simple-bar](https://www.jeantinland.com/toolbox/simple-bar) themes on macOS.

### 8. Segmented powerline
- **Edge and shape.** Top edge. A full strip of colour blocks joined by arrow, slant or round separators.
- **Size.** 24–30 px tall, flush.
- **Layout.** A gradient of segments from each end towards the middle.
- **Workspaces.** Numbered blocks, with the active one in the strongest colour.
- **Colour.** A different background on each segment. Glyphs come from Nerd Fonts.
- **Examples.** [adi1090x/polybar-themes](https://github.com/adi1090x/polybar-themes) (6.3k stars), the most copied source of this look.

### 9. Bottom dock or taskbar
- **Edge and shape.** Bottom edge, sometimes left. Either a centred dock that floats and auto-hides, or a full taskbar.
- **Size.** Dock 48–64 px with 8–16 px corners. Taskbar 40–48 px.
- **Layout.** App and window icons in the centre or on the left, with a tray and clock on the right for the taskbar form.
- **Workspaces.** Shown through the running apps rather than workspace numbers.
- **Colour.** Blurred glass.
- **Examples.** [Dash to Panel and Dash to Dock](https://www.omgubuntu.co.uk/2025/09/dash-to-panel-extension-gnome-49/amp), which offer intellihide and length as a % of the screen, the KDE task manager, and the ML4W dock.

### 10. Notch-split bar (macOS)
- **Edge and shape.** Top edge. The menu-bar area is split around the MacBook notch, so items sit to the left and right and nothing goes behind the notch.
- **Size.** It matches the notch height (about 32–38 px). SketchyBar has `notch_display_height` and `notch_offset` for this.
- **Layout.** Left: spaces and the front app. Right: status and clock. Nothing in the centre; simple-bar's own README warns that its centred process widget breaks on notched displays ([fork note](https://github.com/whexy/simple-bar)).

### 11. Top and bottom pair
Status on top (style 2, 3 or 1) with a dock or taskbar at the bottom (style 9). This is the default on GNOME with Dash to Dock, and the bar-plus-dock layout ML4W and HyDE ship.

## 2. Vertical bar specifics

- **Text.** Most rails **stack** content and use **icons only**. Rotated text is supported but rare. Waybar's `rotate` accepts 0, 90, 180 or 270, and inside a group on a vertical bar the modules stack sideways unless you set an orientation ([waybar(5)](https://man.archlinux.org/man/waybar.5)). Rotation is used mainly for a window title or a long clock.
- **Clock.** Shown stacked, hours over minutes: `HH` on one line and `MM` on the next, sometimes with a small date or weekday line under them. Waybar breaks the line with `\n` in the format ([waybar-clock(5)](https://man.archlinux.org/man/waybar-clock.5)). Noctalia has a separate clock format for vertical bars.
- **Modules.** Icons only, with values shown as a progress ring or a short number of up to 3 characters. Details go in tooltips or pop-outs opening to the side, which Noctalia does on purpose. Typical modules: workspaces, the active app icon, tray (stacked or collapsed), volume, network, battery, a CPU or memory ring, the clock and power.
- **Width.** 36–56 px. 40–48 px is the sweet spot, fitting an 18–22 px icon with padding.
- **Support.** Waybar, Noctalia, Caelestia, DankMaterialShell, eww, AGS and Quickshell all handle the left and right edges well on wlroots, Hyprland, Niri and KDE Wayland (layer-shell). Polybar and i3bar are horizontal only. SketchyBar is top or bottom only.

## 3. Multi-monitor conventions

- **Per-monitor overrides are standard.** HyprPanel has `bar.layouts` keyed by monitor ([options](https://mynixos.com/home-manager/option/programs.hyprpanel.settings)). Noctalia has `[bar.<name>.monitor.<match>]` with its own position, and uses `margin_ends` in % so bars keep their proportions on monitors of different widths. Caelestia has `excludedScreens`, and can hide the bar on one monitor.
- **Outer edges.** In side-by-side setups people put vertical bars on the **outer** edges (left monitor: left, right monitor: right), so the inner edge stays free for moving the pointer across, and use a top bar on the centre or primary monitor.
- **Tray on the primary only.** Waybar and Polybar setups commonly show the tray on one output only. Secondary monitors get a lighter bar with workspaces and the clock.
- **Workspaces per monitor.** Most bars show only the workspaces on the current output (Caelestia `perMonitor: true`, and simple-bar can limit spaces to chosen displays).

## 4. Recommended Nimble presets

These names are neutral and describe shape, never a theme. Capsules use Nimble's existing capsule model.

| Preset | Purpose | Edge | Shape and size | Capsule layout |
|---|---|---|---|---|
| **Strip** | Classic and dense | Top or bottom | Full span, flush, 28 px, square corners, opaque | Left: workspaces and front app. Centre: none. Right: CPU, memory, battery, volume, AI usage, clock |
| **Floating bar** | Modern default | Top or bottom | Full length with 8 px margins, 36 px, 12 px corners | Same as Strip, inside one card |
| **Islands** | The rice look (existing idea) | Top | Transparent bar, three capsule groups, 34 px, 8 px from the edge, full-pill corners | Left: workspaces. Centre: front app or clock. Right: system group and clock |
| **Centre pill** | Minimal; ultrawides | Top | One pill sized to content, 32 px, clicks pass through around it | Workspaces, clock, optional AI usage |
| **Rail** | Side monitors (existing left rail) | Left **or** right (mirrored) | Full height, flush, 44 px wide, icons only, stacked HH/MM clock | Top: workspaces as vertical pills with app icons. Middle: front app icon. Bottom: CPU and memory rings, battery, volume, clock |
| **Floating rail** | A rail that doesn't touch the edge | Left or right | 44 px wide with 8 px margins, 14 px corners, full height or sized to content | Same as Rail |
| **Frame** | Attached to the edge with curved inner corners | Top or left | Flush, 36 px, concave 12 px corners | Same as Strip or Rail |
| **Notch** | MacBook display (existing) | Top | Split around the notch, matches its height | Left of the notch: workspaces and front app. Right: status and clock |
| **Top and bottom** | Status plus a launcher (existing) | Top and bottom | Strip or Floating bar on top, plus a centred bottom dock, 52 px, 14 px corners, auto-hide | Top: status. Bottom: window icons and workspace dots |

**For the user's three monitors:** left 4K uses **Rail (left)**, right 4K uses **Rail (right)**, and the ultrawide uses **Islands** or **Centre pill** (a 32 px top bar wastes little height on a 21:9 or 32:9 screen). Put the system tray and AI usage only on the ultrawide, and show each monitor's own workspaces.

**Segments** (powerline) is better as a visual *style* on top of Strip than as a separate layout preset.

### OS caveats

- **Linux Wayland.** Layer-shell gives all four edges, an exclusive zone, margins, blur and click-through on wlroots, Hyprland, Niri and KDE. **GNOME (Mutter) does not implement layer-shell**, so docked or space-reserving bars there need a fallback such as an ordinary window, or only reserving the space inside Nimble's own tiling. On X11, use `_NET_WM_STRUT_PARTIAL` on any edge.
- **Windows.** Appbars ([SHAppBarMessage](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage)) reserve space on any edge of any monitor, but allow only one auto-hide appbar per edge per monitor. For a floating bar, register the appbar rectangle including its margin. A bottom bar clashes with the taskbar unless the taskbar is hidden or moved. Vertical rails work well.
- **macOS.** There is no public API to reserve screen space, and the menu bar always owns the top unless the user sets it to auto-hide. A top preset must sit below the menu bar, or ask the user to hide it, as SketchyBar users do. Left and right rails are the easiest fit on macOS, because Nimble's own tiling can leave room for them. Avoid the edge the Dock is on.
