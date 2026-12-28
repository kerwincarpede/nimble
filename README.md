<div align="center">

<a href="https://kerwincarpede.github.io/nimble/"><img src="src/nimble-docs/public/favicon.svg" width="96" height="96" alt="Nimble"></a>

# Nimble

**Every window, right where you want it.**

Nimble opens what a project needs, puts each window in its place, and keeps it all one key away.<br>
A free, open-source tiling window manager and launcher for Windows, macOS and Linux.

[![Latest release](https://img.shields.io/github/v/release/kerwincarpede/nimble?label=release&color=8297ff)](https://github.com/kerwincarpede/nimble/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/kerwincarpede/nimble/main.yml?branch=main&label=build)](https://github.com/kerwincarpede/nimble/actions/workflows/main.yml)
![Windows, macOS and Linux](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-2b2d30)

[**Website**](https://kerwincarpede.github.io/nimble/) · [**Get started**](https://kerwincarpede.github.io/nimble/get-started/) · [**Install**](#install) · [**Releases**](https://github.com/kerwincarpede/nimble/releases)

<br>

<a href="https://kerwincarpede.github.io/nimble/"><img src="src/nimble-docs/public/social.jpg" width="900" alt="Nimble's home page: sample windows for code, a browser, design, chat and music tiled side by side under the Workspace bar"></a>

</div>

## Install

On macOS and Linux, one command installs the latest Nimble and opens it, with no Gatekeeper prompt on macOS:

```sh
curl -fsSL https://kerwincarpede.github.io/nimble/install.sh | sh
```

Or use [Homebrew](https://brew.sh) on macOS:

```sh
brew install --cask kerwincarpede/tap/nimble
```

| Platform | Download |
| --- | --- |
| **Windows** 10 and 11 | `.msi` from the [latest release](https://github.com/kerwincarpede/nimble/releases/latest) |
| **macOS** on Apple silicon | `_aarch64.dmg` from the [latest release](https://github.com/kerwincarpede/nimble/releases/latest) |
| **Linux** on x86_64 | `.deb`, `.rpm` or `.AppImage` from the [latest release](https://github.com/kerwincarpede/nimble/releases/latest) |

The installers are not signed with a paid certificate, so Windows SmartScreen and macOS Gatekeeper warn the first time you open one. The [Install page](https://kerwincarpede.github.io/nimble/install/) shows how to get past that, and every other way to install.

Then follow [your first five minutes](https://kerwincarpede.github.io/nimble/get-started/#your-first-five-minutes).

## What it does

### Leader Cuts: tap one key, then one more

Tap your leader key and a menu opens while the app you're in keeps focus. Press a key to open an app, folder or website, run a command, or start a whole Bench. Nothing to memorise: the menu shows you. It takes the theme of the Workspace bar on that screen. You can also turn `Caps Lock` into a [Hyper key](https://kerwincarpede.github.io/nimble/hyper-key/) while you're at it. On Wayland, a shortcut opens the menu.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: light)" srcset="src/nimble-docs/src/shots/menu-monolith-light.webp">
  <img src="src/nimble-docs/src/shots/menu-monolith-dark.webp" width="640" alt="A leader menu with two columns of key caps, for a browser, code, music, photos, an agenda, a server command and two Benches">
</picture>
</p>

[Read about Leader Cuts →](https://kerwincarpede.github.io/nimble/leader-cuts/)

### Benches: sit down to a desk that's already set

A Bench is a saved recipe for a project: its apps, folders, websites and commands, and where each window goes. Save the windows you have open now, then bring them all back with one key, on the right displays even as your monitors change.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: light)" srcset="src/nimble-docs/src/shots/benches-light.webp">
  <img src="src/nimble-docs/src/shots/benches-dark.webp" width="820" alt="The Benches page, with an online shop Bench that opens a terminal, a browser and code, each in its saved place">
</picture>
</p>

[Read about Benches →](https://kerwincarpede.github.io/nimble/benches/)

### Workspaces: windows that arrange themselves

On macOS, Windows and [most Linux desktops](#where-each-part-works), group live windows into Workspaces and switch between them with `⌥ 1`, `⌥ 2` and so on (`Alt+1`, `Alt+2` on Windows and Linux). Each Workspace tiles its windows as **Tiles**, **Split**, **Main and stack**, **Accordion**, **Scrolling**, which keeps one window in the centre, or **Zones**, the numbered areas you draw yourself. On macOS, Windows and Linux with X11, drag a window onto another to swap them, onto an edge to insert it there, or hold `⌘` (`Ctrl` on Windows and Linux) to drop it in a zone.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: light)" srcset="src/nimble-docs/src/shots/layouts-light.webp">
  <img src="src/nimble-docs/src/shots/layouts-dark.webp" width="820" alt="The Layout and spacing page, with the choice of Tiles, Split, Main and stack, Accordion, Scrolling or Zones, a spacing preview and four Workspaces in the menu">
</picture>
</p>

[Read about Workspaces →](https://kerwincarpede.github.io/nimble/workspaces/) · [Try the Zones editor →](https://kerwincarpede.github.io/nimble/zones/#try-it-here)

### Workspace bar: your computer at a glance

A bar above your windows switches Workspaces and changes layouts. On Linux it runs on X11, on Sway, Hyprland and KDE, and on GNOME 50 and 51 with Nimble's extension. Open a reading for CPU, memory, the network, Bluetooth, Microsoft Teams, your GitHub builds and reviews, battery, sound, the calendar, or, on macOS and Linux, how much Claude, Codex, Copilot and Antigravity you have left.

<p align="center">
  <img src="src/nimble-docs/src/shots/panel-cpu.webp" width="260" alt="The CPU panel, showing every core and the busiest apps">
  <img src="src/nimble-docs/src/shots/panel-clock.webp" width="260" alt="The clock panel, showing the date, week number and a calendar">
  <img src="src/nimble-docs/src/shots/panel-ai.webp" width="260" alt="The AI usage panel, showing how much Claude, Codex and Copilot is left">
</p>

[Try the Workspace bar →](https://kerwincarpede.github.io/nimble/workspace-bar/#try-it-here)

### Themes: one look for the bar and your windows

Choose one of nine themes, such as **Monolith**, **Folio**, **Transit** or **Tide**, pick its colours, and every display follows. Each display keeps its own widgets, bar position and notch. You can also add a theme of your own as a TOML file.

[Read about themes →](https://kerwincarpede.github.io/nimble/themes/)

### Window focus: always know where you're typing

A **Frame** or **Aura** mark follows the window you're typing in, in your theme's colour, on Windows, macOS and Linux with X11 or a [supported Wayland desktop](#where-each-part-works).

[Read about window focus →](https://kerwincarpede.github.io/nimble/focus-highlight/)

## Where each part works

Nimble runs on Windows, macOS and Linux. What it can do on Linux depends on your desktop:

- **X11:** window managers that follow the EWMH standard, such as those of KDE, Xfce and Cinnamon.
- **GNOME on Wayland:** GNOME 50 and 51, with [Nimble's extension](https://kerwincarpede.github.io/nimble/gnome/). You sign out and in again after installing or updating it.
- **Sway, KDE Plasma 6 and Hyprland:** Hyprland needs version 0.55 or later with a Lua config. See [what each one needs](https://kerwincarpede.github.io/nimble/compositors/).
- **Other Wayland desktops:** Leader Cuts and Benches open apps, but Nimble can't move windows.

On Wayland, leaders use a shortcut unless you turn on the [keyboard helper](https://kerwincarpede.github.io/nimble/wayland-keyboard-helper/). Dragging windows to rearrange them, and animation, work everywhere except Wayland.

[See what works on each system →](https://kerwincarpede.github.io/nimble/platforms/)

Coming from another tiling window manager? See [Coming from AeroSpace or yabai](https://kerwincarpede.github.io/nimble/aerospace-yabai/), [GlazeWM or komorebi](https://kerwincarpede.github.io/nimble/glazewm-komorebi/), [FancyZones](https://kerwincarpede.github.io/nimble/fancyzones/) and [Nimble on Hyprland, niri and Sway](https://kerwincarpede.github.io/nimble/hyprland-niri/).

## Updates and privacy

Nimble checks for updates when it starts and every six hours, and asks before installing one. Every merge to `main` that changes more than docs is published as an Edge pre-release; choose **Edge** under **Update channel** in **Settings → Updates** to get those.

No account. Once you choose **Continue** on the **Help improve Nimble** page, Nimble sends one small usage summary a day: your version and system, which parts are on, rough counts of what you use, and whether something went wrong. It never holds app names, window titles, commands, paths, keys or names you chose. Turn it off with **Share usage statistics** in **Settings → Privacy**, or set `DO_NOT_TRACK=1`.

Your settings stay on your computer in plain TOML files you can back up or keep with your dotfiles. The [Privacy page](https://kerwincarpede.github.io/nimble/privacy/) lists everything Nimble contacts, and when.

## Development

Nimble is a [Tauri 2](https://tauri.app) app with a Rust backend and a React and TypeScript frontend. See [docs/development.md](docs/development.md) for building, checks, CI and releases, and [CONTRIBUTING.md](CONTRIBUTING.md) before you open an issue or pull request.

## Licence

Nimble is under the [MIT License](LICENSE).
