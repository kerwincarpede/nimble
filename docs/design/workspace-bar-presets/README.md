# Workspace bar presets

The design reference for bar presets: one preset per display, chosen by the kind of display, with each capsule configured on its own. Build the Workspace bar page and the bar to match this page and `index.html`.

- `index.html` is the interactive prototype. Open it in a browser. **Setup** (marked Prototype) switches between three sets of displays; reloading resets everything.
- `screenshots/` shows the main flows at 1440 × 900: the Office, Laptop and Desk setups, the assignment choice, trying presets, a floating rail, a full-length bar, AI usage with an override, **Overridden only**, the catalogue, rail settings, a preset with two bars, and the light theme.
- `research.md` is the survey of popular Linux and macOS bar styles the built-in presets come from.

## Why

- On a MacBook Pro, the bar wraps around the camera notch. That works, and it has to keep working on newer models whose notch is smaller.
- On other displays the bar draws a notch tab where there is no notch, and leaves wide screens unused.
- Settings are spread out. The glass style is global, the layout and readings are set per display, and capsule settings such as AI usage sit on the main bar page instead of with their capsule.
- More capsules are coming, so the page has to scale to dozens of them.

## Terms

| Term | Meaning |
| --- | --- |
| **Preset** | Everything one display's bar needs: its bars, the capsules in each, capsule overrides, glass, type and motion. |
| **Bar** | One strip on one edge of a display. A preset has one or more. |
| **Capsule** | One module in a bar, such as Workspaces, Clock or AI usage. |
| **Shared defaults** | Each capsule's settings that every preset uses unless it overrides them. |
| **Override** | A capsule setting a preset changes for itself. |
| **Display kind** | Notched built-in, Built-in without notch, External, or Ultrawide (≥ 21:9). |
| **Rule** | The preset a display kind uses. |
| **Display override** | A preset chosen for one display, which wins over its rule. |

## Presets

A preset holds:

- **Bars**: one or more, each with an edge, a length, its own settings, and capsules in three zones.
- **Capsule overrides**: only the fields that differ from the shared defaults.
- **Glass and type**: the values today's preset holds (material, tint, blur, radii, font, size, weight, current Workspace marker and so on).
- **Motion**: speed, bounce, stagger, how panels open, notch sweep and opening.

Built-in presets ship with Nimble and are read-only. **Duplicate to edit** makes a copy you can change; it doesn't change which displays use what. Edits to a preset reach every display that uses it, and the editor names those displays.

### Bars

| Setting | Values | Notes |
| --- | --- | --- |
| Edge | **Top**, **Bottom**, **Left**, **Right**, **Outer side** | See [Outer side](#outer-side). |
| Length | **Floating**, **Full length**, **Islands**, **Fit to content** | See below. |
| Thickness | 26–60 px | Height of a top or bottom bar, width of a side bar. A top bar on a notched display is never shorter than the notch. |
| Gap to windows | 0–32 px | Space between the bar and tiled windows. |
| Margin | 1–24 px | Floating, Islands and Fit to content only. |
| Corner radius | 0–30 px | Floating, Islands and Fit to content only. |
| Style | **Plain**, **Segments**, **Curved corners** | Full length only. Segments is the powerline look; Curved corners curves the bar's inner corners into the screen. |
| Alignment | Start, centre, end | Fit to content only. |
| Fallback | Left or Right | Outer side only. |
| System readings and AI usage on main display only | On or off | When on, CPU, memory, battery, volume, network and AI usage show only on the main display's bar. |

**Lengths**

- **Floating**: one bar, inset from the screen edges by its margin, with rounded ends.
- **Full length**: edge to edge, square at the screen edges, like a classic panel.
- **Islands**: no bar surface. Each zone floats as its own group.
- **Fit to content**: one pill sized to its capsules, at the start, centre or end of the edge.

**Zones.** A top or bottom bar has **Left**, **Centre** and **Right**. A side bar has **Top**, **Centre** and **Bottom**. Each capsule appears at most once per preset.

**Side bars** stack their content instead of rotating it:

- Workspaces form a column, and the current one is a taller accent pill.
- The clock shows hours over minutes.
- A reading shows its icon over a short value.
- Capsules that are mostly text, such as Front app, show their icon. Details open in a panel beside the bar.

**Notch.** A top bar on a notched built-in display keeps the camera clear and hugs the notch at the width the system reports, so it tightens on the newer, smaller notch. The prototype's notch widths are illustrative. Nimble never draws a notch on a display without one.

**Room for windows.** Every bar reserves its thickness, its margin and its gap to windows on its edge, so tiled windows leave room for it.

### Outer side

**Outer side** puts a bar on the edge that faces away from the neighbouring displays, using the arrangement the system reports:

- a display with neighbours only on its right gets the bar on its left edge;
- a display with neighbours only on its left gets it on its right edge;
- a display with no side neighbours, or neighbours on both sides, uses the bar's **Fallback**.

The editor and the Displays overview show where it resolved: "Outer side · left here". With this, one rule (External → **Outer rail**) gives two side-by-side displays rails on their outer edges and keeps the space between them clear.

### Built-in presets

| Preset | Purpose | Bars |
| --- | --- | --- |
| **Notch** | Keep Workspaces either side of the camera. | Top, Islands, 36 px. Left: Front app, AI usage. Centre: Workspaces around the notch. Right: Battery, Volume, Clock. |
| **Floating bar** | Inset a single bar across the top. | Top, Floating, 36 px, 8 px margin, 12 px corners. |
| **Outer rail** | Keep the space between displays clear. | Outer side, Full length, 44 px, fallback Left. Top: Workspaces. Centre: Front app. Bottom: readings, Clock. Readings on main display only. |
| **Islands** | Spread three groups across a wide display. | Top, Islands, 34 px, 17 px corners. Left: Workspaces, Front app. Centre: Clock. Right: CPU, Memory, AI usage, Volume. |
| **Left rail** | Stack Workspaces down the left edge. | Left, Full length, 44 px. |
| **Right rail** | Stack Workspaces down the right edge. | Right, Full length, 44 px. |
| **Strip** | Fit status and Workspaces in 28 px. | Top, Full length, 28 px, Plain. |
| **Bottom bar** | Keep the top clear for the menu bar. | Bottom, Floating, 40 px. |
| **Centre pill** | Keep Workspaces and time within sight on wide screens. | Top, Fit to content, centred, 32 px, 16 px corners. Workspaces, Clock. |
| **Floating rail** | Inset the rail on the outer edge. | Outer side, Floating, 44 px. |
| **Frame** | Curve the top panel into the corners. | Top, Full length, 36 px, Curved corners. |
| **Top and bottom** | Separate status above from Workspaces below. | Top: Full length, 32 px, Front app and readings. Bottom: Fit to content, 52 px, 14 px corners, Workspaces and Focus. |

Default rules:

| Display kind | Preset |
| --- | --- |
| Notched built-in | Notch |
| Built-in without notch | Floating bar |
| External | Outer rail |
| Ultrawide (≥ 21:9) | Islands |

With these, an office setup of a closed MacBook, two 27″ displays side by side and an ultrawide above them gets a left rail, a right rail and Islands across the top with no setup.

## Choosing a preset for a display

- A display's preset comes from, in order: its display override, then the Ultrawide rule if it is at least 21:9, then its kind's rule.
- Choosing a preset for a display (**Choose preset…**, or **Use preset** in the editor) asks where it applies:
  - **Every <kind> display** updates the rule and clears this display's override. Other overrides stay.
  - **Only this display** sets a display override and leaves the rule alone.
- **Follow rule** clears a display override.
- Display overrides are kept by display ID, so they survive unplugging. **Used before** lists displays that aren't connected and lets you change their preset. A closed built-in display shows as "Closed".
- **Try a preset** and **Try on every display** preview a preset without assigning anything. Leaving the page or choosing **Done** ends the preview.

## Capsule settings

Each capsule has shared defaults. In the editor, its settings open beside the preview with **This preset** selected, so a change becomes an override by default.

- An overridden field says "Overridden · Shared: <value>" and offers **Reset to shared**. **Reset all** clears every override on that capsule.
- **Shared defaults** edits the shared values, which every preset without an override picks up.
- Each capsule lists the presets that use it ("In 12 presets") and which of them override it.
- The capsule list can show **Overridden only**.
- Sign-ins are always shared. The AI usage capsule's accounts belong to Nimble, not to a preset; a preset can override only the display mode, the check interval and which accounts it shows.

### AI usage

| Setting | Shared | Per preset |
| --- | --- | --- |
| Accounts and sign-ins | Yes | No; a preset can hide accounts. |
| Display mode (Lowest balance, By provider) | Yes | Override |
| Check interval | Yes | Override |

The check runs once for the whole app, not once per bar. When displays use presets with different intervals, Nimble checks at the shortest interval among the visible bars. It still never checks Claude more than once every 10 minutes, and backs off after a 429, as the network rule in `AGENTS.md` says.

## Capsule catalogue

- **Catalogue** lists every capsule by category (Essentials, System, Work, Personal and so on) with search, and filters for **Enabled**, **In use** and **Overridden only**.
- Each entry shows where it is used ("In 3 presets") and marks capsules that reach the network: **Uses the network**. A capsule that makes a new network request is added to the network rule in `AGENTS.md` in the same PR that adds it.
- `Escape` closes the catalogue and any dialog.

## The page

- **Workspaces → Workspace bar** opens the Displays overview: the connected displays drawn in their real arrangement and aspect ratios, each with its bar, plus close-ups of each bar at actual size (vertical close-ups for side bars). **Tiled windows** shows the room the bars leave.
- Selecting a display shows its preset, where it comes from (rule or override), **Try a preset**, **Choose preset…**, **View preset** and **Duplicate to edit**.
- **Display rules** sit beside it.
- The editor has three columns: the capsule list, the live preview with its bars and zones, and the selected capsule's settings. Tabs switch between **Bars and capsules**, **Glass and type** and **Motion**. Capsules move by drag and drop or **Move to…**. **+ Bar** adds a bar.
- Both themes, and no horizontal scrolling at the main window's minimum size.

## Platforms

| Platform | Top | Bottom | Left and right | Notes |
| --- | --- | --- | --- | --- |
| macOS | Below the menu bar, unless it hides | Avoid the Dock's edge | Yes | No public API reserves screen space; Nimble's own tiling leaves the room. |
| Windows | Yes | Clashes with the taskbar unless it moves or hides | Yes | Appbars reserve any edge, one auto-hide appbar per edge per monitor. Register a floating bar's rectangle with its margin. |
| Linux X11 | Yes | Yes | Yes | `_NET_WM_STRUT_PARTIAL` reserves any edge. |
| Linux Wayland (wlroots, Hyprland, Niri, KDE) | Yes | Yes | Yes | Layer-shell gives all four edges. Nimble offers no rails on Wayland today; that limit goes. |
| GNOME Wayland | Yes | Fallback | Fallback | Mutter has no layer-shell. Reserve room in Nimble's tiling only, or hide presets it can't place and say why. |

A preset that a platform can't place falls back to **Floating bar** on that display, and the page says so.

## Settings files

Everything lives in the user's Nimble config folder: `~/.config/nimble` by default (under the home folder on Windows too), or the folder chosen in **Settings → Configuration**.

```text
~/.config/nimble/
├── settings.toml          rules, display overrides, shared capsule settings
└── presets/
    ├── studio.toml        type = "bar"
    └── office-ultrawide.toml
```

### `presets/`

- `presets/` sits directly in the config folder and holds custom presets of every kind, one file each. Each file says what it is with `type`; bar presets are `type = "bar"`. Other features can add their own types later (a focus highlight style, say) without a new folder.
- The file name, without `.toml`, is the preset's ID, which rules and display overrides refer to. IDs are unique across the folder, whatever the type. `name` inside the file is what the page shows.
- Nimble reads every `*.toml` file at the top of the folder and keeps those whose `type` it knows; no `include` line is needed. It creates the folder when the first preset is saved. A file with no `type` is skipped and the page says so. A file whose `type` this version doesn't know is left alone and not reported, so a newer version's presets survive. Subfolders are ignored.
- New and duplicated presets get an ID made from their name in lowercase kebab-case (`Office ultrawide` → `office-ultrawide`), with `-2`, `-3` and so on added if the ID is taken.
- Renaming a preset on the page renames its file and updates every rule and display override that names it, in one save. Deleting a preset deletes its file; displays that used it go back to their rule, and a rule that named it goes back to its default.
- Built-in presets ship inside the app and are never written to the folder, so an update can improve them. Their IDs (`notch`, `floating-bar`, `outer-rail` and so on) are reserved: a file with a built-in's ID is skipped and the page says so. Duplicating a built-in writes a new file with `basedOn` naming its source.
- Editing a file by hand updates the bar, as with `settings.toml`. A file that doesn't parse is skipped; the page names the file and the error, and displays that used it fall back to their rule's built-in default until it is fixed.
- Sharing a preset is copying its file into someone else's `presets/`. Import and export buttons can come later.
- The config watcher watches the config folder without recursing into subfolders today (`runtime/watch.rs`), so it needs to watch `presets/` too.

`presets/studio.toml`:

```toml
type = "bar"
name = "Studio"
basedOn = "outer-rail"

[[bars]]
edge = "outer"          # top, bottom, left, right or outer
length = "full"         # floating, full, islands or fit
thickness = 44
gap = 10
# margin = 8            # floating, islands and fit
# radius = 14           # floating, islands and fit
# align = "centre"      # fit: start, centre or end
# finish = "plain"      # full: plain, segments or curved
fallback = "left"
mainDisplayReadings = true
start = ["workspaces"]   # left, or top on a side bar
centre = ["frontApp"]
end = ["cpu", "memory", "volume", "clock"]   # right, or bottom on a side bar

[overrides.aiUsage]
intervalMinutes = 15

[style]
# today's preset fields: theme, blur, tint, capR, font, speed, …
```

### `settings.toml`

```toml
[settings.bar]
enabled = true

[settings.bar.rules]
notched = "notch"
builtin = "floating-bar"
external = "outer-rail"
ultrawide = "islands"

[settings.bar.displays."DELL U2723QE 1"]
preset = "studio"

[settings.bar.shared.aiUsage]
display = "byProvider"
intervalMinutes = 5

[settings.bar.shared.clock]
format = "dayAndTime"
```

- `[settings.aiUsage]` keeps the accounts and sign-ins. Its `display` and `intervalMinutes` move to `[settings.bar.shared.aiUsage]`.
- Keys a version doesn't know are kept, as elsewhere in Nimble's settings.

### Moving today's settings across

- Today's style presets (`bar.preset`, `bar.presets`) become the `style` of a preset per display layout in use, named after the display it came from, each written to `presets/` with `type = "bar"`.
- Each display's `layout` and `widgets` become that display's override: `capsules` and `full` map to Floating bar or Strip, `centre-wing` to Islands, `rail-left` and `rail-right` to Left rail and Right rail, and the notch tab to Notch on a notched display and Floating bar elsewhere.
- Displays with no saved layout follow the default rules.
- Nimble writes the new shape on the first save and keeps reading the old keys until then.

## Open questions

- Should a Workspace be able to switch its display to another preset (a quieter one for focus, say)?
- How should two bars on the same edge stack (for example a rail and a floating rail)? The prototype allows one bar per edge, and Outer side counts as both side edges.
