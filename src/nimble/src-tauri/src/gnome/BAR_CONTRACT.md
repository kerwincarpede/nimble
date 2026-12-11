# Workspace bar on GNOME: what the extension does (delete before the PR)

Already implemented on `feature/245-gnome-bar` and checked on GNOME 50 and 51 by
`.github/scripts/gnome_shell_bar_check.py`, which doubles as usage examples.
Same bus name, path and interface as the rest (`gnome/client.rs`). All
coordinates are GNOME's logical pixels, origin top-left, as in `Displays`.

## PlaceBar

    PlaceBar(s title, (iiii) frame, (iiii) strip, b keyboard) -> ()

Rust body: `&(title, (x, y, w, h), (sx, sy, sw, sh), keyboard)`.

- `title`: the bar window's title. A Wayland app can't learn its GNOME window
  id, so the title is the key, among windows of Nimble's own process. **Each
  display's bar needs its own title**, e.g. `Workspace bar monitor-0`. Set it
  when the window is built.
- `frame`: where the window goes. Grow it downwards for an open panel.
- `strip`: the bar's row, the space kept clear. It stays the same while a panel
  is open. `(0, 0, 0, 0)` reserves nothing.
- No edge or display argument: the extension takes the display from `strip` and
  runs the reserved space to that display's nearest edge (top half: top).
- `keyboard`: `true` gives the bar the keyboard once, on the change from false
  to true. Repeat `true` to resize an open panel; it never steals focus back.
  `false` hands the keyboard to the window that had it before.

Call it any time, even before the window is open: the extension remembers the
request and applies it when a window with that title opens, so **no retry loop
is needed**. Send it only when something changed. The window becomes a dock:
above windows, below fullscreen apps, on every GNOME workspace, not in Alt+Tab,
and a click on it never moves the keyboard.

## Removing a bar

    ReleaseSurface(s title) -> ()

Frees the space and forgets the bar. Call it when the bar is turned off or its
display goes. If the window closes by itself the space is freed at once, but
the request is remembered for a window that reopens with that title. If Nimble
exits, everything is released.

**Do not hide the window for a fullscreen app.** Hiding frees the space and
re-tiles the windows behind. The dock is already covered.

## Focus and clicks away: no new signal

    FocusChanged(t id)        (existing signal)

- After `keyboard: true`, one arrives with the bar's own window id.
- When the user clicks a window, empty desktop or GNOME's top bar, or uses
  Alt+Tab, one arrives with another id, or `0` for none. The click is not
  swallowed. On that signal, if a bar holds the keyboard, close its panel and
  send `PlaceBar` with the closed frame and `keyboard: false`. That does not
  move the focus again.
- Tell a bar's id from others through `Windows`: the entry with `nimble: true`
  and the bar's title.

## Displays: two new fields per display

- `clearArea` `{x, y, width, height}`: the work area without Nimble's own
  reserved space. **Place the bar from this.** Placing it from `workArea` would
  put it below itself.
- `fullscreen` `bool`: a window covers this display. Use it for "is the bar
  visible" (AI usage checks), not to hide the window.

`workArea` already leaves the bar's space out, so tiling must not subtract it
again: `Support { shows_bar: true, reserves_space: true, notch: false, menu_bar: false }`
and no `reservation(id)` on GNOME.

    DisplaysChanged()         (existing signal)

Now also sent when the work area or fullscreen state changes, and when the
extension starts or is turned back on. On each one: read `Displays`, and place
every bar again. **After the extension was off it has forgotten all bars**, so
send `PlaceBar` even when the geometry did not change since the last time; a
repeat with the same values changes nothing and causes no further signal.

## An older extension

`Version() -> (u protocol, u version)`: protocol stays 1, `metadata.json`
version is now **3**. The bar needs `protocol == 1 && version >= 3`.

- An older copy answers `PlaceBar` with the D-Bus error
  `org.freedesktop.DBus.Error.UnknownMethod`, and `Displays` without
  `clearArea` and `fullscreen` (so make `clearArea` an `Option`).
- Tiling keeps working with it. Show no bar, and say: "Update Nimble's GNOME
  extension in Settings, then sign out and in again to show the bar."
  `gnome::current_state()` already returns `UpdateAvailable`, then
  `SignInNeeded`.

Never call these from the manager or GTK main thread: calls block until GNOME
answers (3 s limit).

## Rust already on this branch

`Shell::place_bar(title, frame, strip, keyboard)`, `gnome::places_bars(running)`
(pass `Shell::version().ok()`), `Display::clear_area: Option<Frame>` and
`Display::fullscreen`. Drop their `allow(dead_code)` once used.
