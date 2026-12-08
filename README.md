# Nimble

Nimble is a cross-platform Bench and leader-key manager for organising applications, window layouts, folders, URLs and startup commands across **macOS**, **Windows** and **Linux**.

On the **Benches** page, double-click an app to edit it, use **Show on map** to find its saved window, and open **Recent runs** from the Bench menu. Set preferred displays in order to keep saved windows in place as your monitors change. On macOS, a Bench can choose a different layout for each Workspace it uses.

On macOS, the **Zones** layout fills numbered areas in order and keeps each area’s space when its window closes. Open **Layout and spacing** in Workspaces and choose **Edit zones…** to set up zones for a display, a Workspace, or both. You can edit and preview zones on Windows and Linux too. Editing directly on a display is available on macOS, Windows and X11.

On macOS, click the current Workspace in the bar to choose **Tiles**, **Accordion** or **Zones**. Hold `⌘` while dragging a window to see the zones on the display under the pointer. Dropping on the highlighted zone switches that Workspace to **Zones** and leaves it there until you change its layout. Press `⌥ T` to cycle through Tiles, Accordion and Zones. Windows keep their zone order when you switch to Tiles or Accordion. Switching back restores their zone assignments. In Zones, the directional move keys place the window in an empty zone or swap it with the front window in the next zone. Change the drag modifier in **Layout and spacing** or the shortcut in **Keys**.

On macOS, choosing a window from another Workspace in Mission Control, the Dock or `⌘ Tab` switches to its Workspace.


## Install

See the [Install page](https://kerwincarpede.github.io/nimble/install/) for every way to install Nimble. On macOS (Apple silicon only) and Linux, one command installs the latest release and opens it, with no Gatekeeper prompt on macOS:

```sh
curl -fsSL https://kerwincarpede.github.io/nimble/install.sh | sh
```

With [Homebrew](https://brew.sh) on macOS (Apple silicon only):

```sh
brew install --cask kerwincarpede/tap/nimble
```

Or download the installer for your platform from the [latest release](https://github.com/kerwincarpede/nimble/releases/latest): `.msi` for Windows, `_aarch64.dmg` for macOS, and `.AppImage`, `.deb` or `.rpm` for x86_64 Linux. The installers are not signed with a paid certificate, so Windows SmartScreen and macOS Gatekeeper warn on first launch; the Install page shows how to open them.

Installed copies check for updates at startup and every six hours, and ask before installing one. Every merge to `main` is also published as an Edge pre-release on the [releases page](https://github.com/kerwincarpede/nimble/releases); to get those as updates, choose **Edge** under **Update channel** in **Settings → Updates**. The toolbar shows the version you're running and its channel.

On macOS, open **Leader Cuts → Workspace shortcuts** to see and change your Workspace keys or add other actions to the same keyboard. The gear beside it changes or turns off the Workspace key.

On Windows and X11, a Leader Cut brings an app's last used window forward or opens the app if it has no window. With **Hide apps already in front** on, pressing the cut while the app is in front minimises its windows. Press it again to restore them.

Leader menus on macOS, Windows and X11 keep your current app focused while you make a choice. On Windows and X11, press `Esc`, click outside the menu, or use a desktop shortcut such as `Alt+Tab` to close it. The menu takes focus when native capture is unavailable, including when an administrator window is active on Windows. On X11, the menu closes after 30 seconds without keyboard or pointer activity.

## Development

See [docs/development.md](docs/development.md) for building, checks, CI and releases.
