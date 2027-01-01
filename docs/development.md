# Developing Nimble

How to build, check and release Nimble. `./build.sh help` lists every action it can run.

## Layout

| Path | Contents |
| --- | --- |
| `src/nimble/src/` | Frontend: React, TypeScript and Vite |
| `src/nimble/src-tauri/` | Backend: Rust and Tauri 2 |
| `src/nimble-docs/` | The docs site and the one-line installer |
| `docs/standards/` | The Rust, frontend, testing, design, writing and PR standards |

The root is an npm workspace over `src/*` with the one lockfile.

## Prerequisites

1. Install [Node.js 22.23.4 or a newer LTS release](https://nodejs.org/) and stable Rust via [rustup](https://rustup.rs/), with `rustup component add rustfmt clippy`.
2. Install the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system. On Debian or Ubuntu:

   ```sh
   sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
     librsvg2-dev libxdo-dev libssl-dev patchelf build-essential curl wget file
   ```

3. Run `npm ci` from the repository root.

## Run

```sh
./build.sh dev           # live reload; Rust changes rebuild and restart the app
./build.sh dev --fresh   # a new install, starting at Welcome
./build.sh build         # an installer for this platform
```

`--fresh` builds a separate app, **Nimble Fresh**, with an empty home in `.nimble-fresh/`, so your own configuration is untouched. It has no live reload. Always start it with this command, and quit your installed Nimble first, or both copies answer the same keys. It manages your real windows once you allow it to. On macOS each run resets its permissions. On macOS and Linux, a copy still running from an earlier `--fresh` quits first. The macOS menu bar setting is shared by every app, so setup hides your real menu bar if it was showing; put it back in **Workspaces → Themes** before the next run.

The configuration folder is always `~/.config/nimble`; Nimble ignores `XDG_CONFIG_HOME`.

### Fake updates

To see the **Updates** dialog in a debug build without a newer release, run this from `src/nimble/`. `1` offers version 99.0.0; any other value is the version offered. It downloads and installs nothing.

```sh
NIMBLE_FAKE_UPDATE=1 npm run tauri dev
```

### Focus highlight on Windows

Windows draws and glides the focus highlight on the GPU through DirectComposition. If that fails, Nimble goes back to a layered window that it paints on the CPU. Set `NIMBLE_HIGHLIGHT=layered` to use the layered window from the start and compare the two:

```powershell
$env:NIMBLE_HIGHLIGHT = "layered"; npm run tauri dev
```

### Usage statistics

A published release sends the daily usage summary to the address in the `NIMBLE_STATS_URL` repository variable, which `installers.yml` passes to the build only for a release. The address is compiled in and must start with `https://`. Without it, and in every debug, test or branch build, Nimble counts and shows the preview but never sends.

Set `DO_NOT_TRACK=1` to see the switch off and locked:

```sh
DO_NOT_TRACK=1 npm run tauri dev
```

The tests in `src-tauri/src/statistics/tests.rs` send to a server on `127.0.0.1`. The receiving Worker refuses unknown fields and values, so change `summary.rs` and the Worker together.

### Live checks

`cargo test` skips these. Run them from `src/nimble/`.

```sh
# One real AI usage check with your own sign-in: claude, codex, copilot or antigravity
NIMBLE_AI_USAGE_PROVIDER=claude cargo test --manifest-path src-tauri/Cargo.toml --lib live_check -- --ignored --nocapture

# Read this computer's devices, then change the volume, mute and output and put them back (Windows and Linux)
cargo test --manifest-path src-tauri/Cargo.toml device_readings_live -- --ignored --nocapture
```

Set `NIMBLE_LIVE_TEST_PAUSE` to a number of seconds to hold each device change long enough to see it.

### Adding a Workspace bar widget

1. Add it to `WIDGETS` in both `src-tauri/src/bar/widgets.rs` and `src/bar/widgets.ts`. A Rust test keeps the two in step. A widget with a panel also needs a `PanelId` in `bar/panels.rs`; one that shows by default goes in the theme lists in `bar/styles.rs`.
2. If it needs a backend reading, build on `opt_in::Watch` (`bar/opt_in.rs`) and register its hooks in `bar/mod.rs` and `bar/registry.rs`. Record any network request in `AGENTS.md`.
3. Render it in `BarFace.tsx`, and its panel in `PanelHost.tsx` and `BarWindow.tsx`. Subscribe through `useBarReading`, so unchanged readings don't redraw the bar.
4. Add a new panel's name to `PANELS` in `src-tauri/src/statistics/counts.rs`. Teach the statistics Worker the new widget and panel names before the release, because it refuses values it doesn't know.
5. If the bar's status payload changed, rewrite its test fixture from `src/nimble/` on macOS or Linux, then run the frontend tests:

   ```sh
   NIMBLE_UPDATE_BAR_FIXTURE=1 cargo test --manifest-path src-tauri/Cargo.toml --lib owner_s_status
   ```

### Terminal commands

The desktop executable handles window manager commands before Tauri starts. To try a local build's commands, run the binary with `install-cli`, and with `uninstall-cli` before you remove the build.

On Windows, `nimble` in a terminal runs `nimble.com`, a console program beside `nimble.exe`, because terminals wait only for console programs. Hotkey tools should call `nimble.exe`, or a console window flashes up. Cargo builds it as `nimble-cli.exe` behind the `windows-cli` feature, and `windows/nimble-com.wxs` adds it to the installer.

## Checks

Run `./build.sh check` before you push. It runs the pull request checks for your platform, carries on past a failure and ends with a summary. [AGENTS.md](../AGENTS.md#checks) lists the separate commands and coverage limits. While you work, `./build.sh test changed` runs only the [related tests](standards/testing.md#related-tests).

To measure Rust coverage as CI does, install [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and the `llvm-tools-preview` rustup component, then run this from `src/nimble/`:

```sh
cargo llvm-cov --manifest-path src-tauri/Cargo.toml --summary-only
```

### Performance checks

The Rust benchmarks are in `src/nimble/src-tauri/benches/performance.rs` and use a fake desktop, so they time Nimble and not the system's window moves. The frontend ones are in `src/nimble/benchmarks/`. Compare runs made one after the other on the same machine, with other busy apps closed:

```sh
./build.sh perf save before             # on the code before the change
./build.sh perf save after              # with the change
./build.sh perf compare before after
```

`perf save` keeps a full run of a clean commit for every worktree on the machine. The next `perf save` of that commit with the same tools and settings reuses it and says so, and a comparison marks it. A checkout with changes, `--only` and a different number of rounds never reuse one. When the machine was busier or slower at the time, measure again:

```sh
./build.sh perf save before --fresh
```

The shared runs are in `nimble-perf` in your cache folder. `NIMBLE_PERF_CACHE` names another folder, and `off` neither keeps nor reuses runs, as in CI.

A benchmark counts as slower or faster when it changes by at least 10% and by more than both runs' measured noise. `./build.sh perf help` lists every option.

`./build.sh perf` alone compares with the platform's committed baseline in `src/nimble/benchmarks/baselines/`. CI does not read baselines. Refresh one with `./build.sh perf baseline` and commit it.

### Desktop tests

These open real windows and check that a test build manages them with simulated input. Pull requests run only the X11 cases, so run the others before you push a change to window, highlight, leader or Workspace bar code. From `src/nimble/`:

```sh
npm run test:desktop
npm run test:desktop -- highlight   # only the cases whose name contains "highlight"
```

Read `.playwright-mcp/desktop-tests/report.md` at the repository root first; the screenshots are beside it. A case that fails runs once more, and one that then passes is listed under **Flaky**.

| Desktop | How to run it |
| --- | --- |
| Linux (X11) | Install `xvfb openbox dbus libgtk-3-bin`. The tests use their own virtual display. |
| Sway | Install `sway grim foot wtype dbus libgtk-layer-shell0 libgtk-3-bin` and set `NIMBLE_DESKTOP_SESSION=sway`. |
| KDE Plasma, Hyprland, GNOME | With Docker, run `npm run test:desktop -- --build`, then `.github/desktops/<kwin, hyprland or gnome>/run.sh [case]` from the repository root. Most Hyprland cases run out of time without `/dev/kvm`. |
| Windows | Use a signed-in, unlocked desktop, not a service or SSH. Quit Nimble and leave the mouse and keyboard alone. If a run is killed, the next one puts back any theme, animation and dragging settings it had changed. |
| macOS | Use CI or an isolated VM, never your own desktop. Set `NIMBLE_MACOS_DESKTOP_VM=1` only inside that VM. |

To run a platform you don't have, use the [main build on your branch](#main-build).

| Variable | What it does |
| --- | --- |
| `NIMBLE_DESKTOP_WINDOW_MANAGER=xfwm4` | Uses Xfwm instead of Openbox on X11 |
| `NIMBLE_DESKTOP_COMPOSITOR=1` | Also runs `picom` on X11. The swap and zone drag cases check colours without a compositor, so they fail with one |
| `NIMBLE_DESKTOP_SESSION` | Besides `sway`: `kwin-virtual` uses KWin's own virtual displays and skips the cases that read the screen; `gnome` or `gnome-older-extension` runs one of GNOME's two passes, with the current extension or the one from before the Workspace bar |
| `NIMBLE_DESKTOP_SHARD=1/2` | Runs every second case; `2/2` runs the others |
| `NIMBLE_TEST_X11_DISPLAYS` | Gives the test build its own X11 displays, such as `LEFT=800x800+0+0 RIGHT=480x600+800+200` |
| `NIMBLE_TEST_WINDOW_PREFIX` | Changes the title prefix of the windows `cargo run --example test-windows` opens |
| `NIMBLE_DESKTOP_PROBE` | Set by the suite: hides the main window and answers test requests on standard input |

The cases are in `src-tauri/tests/desktop/`. The test build uses the `desktop-tests` Cargo feature, which includes `simulated-keys`: it accepts keys, and on Windows move-key drags, posted by other programs and has its own app identifier. A release build with `simulated-keys` fails.

To start the test build by hand, run `src-tauri/target/debug/nimble` with `HOME` (`USERPROFILE` on Windows) set to a new folder. On Windows, create `AppData\Roaming` and `AppData\Local` in it first, or Nimble stops at startup.

## CI

| Workflow | When it runs | What it does |
| --- | --- | --- |
| [`ci.yml`](../.github/workflows/ci.yml) | Pull requests that change more than docs | The frontend checks; the Rust checks on Linux; Clippy and the Rust tests on Windows and macOS; the X11 desktop tests |
| [`main.yml`](../.github/workflows/main.yml) | Every push to `main` | The checks again, every desktop suite, signed installers, then the [release](#releases) |
| [`performance.yml`](../.github/workflows/performance.yml) | By hand | Compares speed with Stable or another version |
| [`installers.yml`](../.github/workflows/installers.yml) | From the main build, or by hand | Builds installers |
| [`docs.yml`](../.github/workflows/docs.yml) | Docs site pull requests, or by hand | Builds the docs site; a run by hand on `main` deploys it. The main build has its own docs jobs |
| [`install.yml`](../.github/workflows/install.yml) | Pull requests that change `install.sh` | Tests the one-line installer on macOS and three Linux distributions |

### Main build

One build runs at a time and is never cancelled. Merges that land meanwhile are built and released together. It publishes only when every job succeeded, so a job that GitHub never found a runner for blocks the release too. When a job fails, fix the cause, or use **Re-run failed jobs** for a flaky one. Re-run only while no newer build is running or waiting, because a re-run replaces a waiting build.

To run its jobs on a branch without publishing, choose the suites:

```sh
gh workflow run main.yml --ref my-branch -f suites=windows,macos
```

Give `all`, or any of `linux`, `windows` and `macos` separated by commas. Only `all` adds the checks and installers. Runs with different suites go side by side, and a newer run with the same suites replaces the older one.

With `macos`, **Prove the macOS layout check rejects overlapping tiles** checks that the layout assertion can fail.

### Performance workflow

Run it now and again, and before promoting a release to Stable. It takes up to an hour. On `main` it opens one issue listing the slower benchmarks, unless earlier issues have already reported them all. It also captures macOS screenshots of both versions, which nothing compares automatically.

```sh
gh workflow run performance.yml                                        # main with Stable
gh workflow run performance.yml --ref my-branch                        # a branch with Stable
gh workflow run performance.yml -f against=v0.15.9 -f platform=macos   # all, linux or macos
```

### Caches

Only the main build and Performance runs on `main` save Rust caches; pull requests read them. The workflow-level `CARGO_*` variables are part of the cache key, so keep them the same in `ci.yml`, `main.yml` and `performance.yml`, and set any other `CARGO_*` variable on a step, never on a job.

### Packaging

Run `installers.yml` on a branch only when it changes bundling or needs downloadable installers. [AGENTS.md](../AGENTS.md#ci) lists what counts.

```sh
gh workflow run installers.yml --ref my-branch -f platform=windows   # all, linux, windows or macos
```

## Docs site

The site in `src/nimble-docs/` uses [Starlight](https://starlight.astro.build/) and is served at <https://kerwincarpede.github.io/nimble/>, so every link inside it starts with `/nimble`. Preview it with `./build.sh docs-dev`.

- Pages are in `src/content/docs/`, the sidebar in `astro.config.mjs`, and the home page in `src/pages/index.astro` and `src/landing/`.
- `capture/capture.mjs` explains how to retake the screenshots in `src/shots/`.
- `src/walkthroughs/scenes.ts` explains how to add an animated walkthrough. `geometry.ts` beside it copies the tiling engine's layouts, so change both together.

### One-line installer

`src/nimble-docs/public/install.sh` is POSIX `sh`. It reads `latest.json` from the Stable release and installs the `.app` on Apple silicon Macs, the `.deb` or `.rpm` where `apt`, `dnf` or `zypper` exists, and the AppImage in `~/.local/bin` on other Linux systems. It keeps an installed app or package that is newer than Stable, and installs the AppImage only if it can run.

## Releases

Each push to `main` that changes more than docs is released as a signed Edge build: a GitHub pre-release. A Stable release is an Edge release promoted later, with the same installers.

The main build reserves a version with a draft release, uploads the installers into it, and publishes it once every check passes. If only **Offer on Edge** fails, re-run it by itself. The **Protect release tags** ruleset stops anyone updating or deleting a published `v*` tag, and the files on a published release can't be changed.

### Versions

Never edit a version by hand; CI stamps it. [`release_version.py`](../.github/scripts/release_version.py) applies the highest bump that the commits since the last release ask for:

| Conventional Commit marker | Bump |
| --- | --- |
| `!` after the type, or a `BREAKING CHANGE:` footer | major |
| `feat:` | minor |
| anything else | patch |

To force a bump:

```sh
gh workflow run main.yml -f bump=minor  # patch, minor or major
```

It refuses to start when `main`'s newest commit is already released. A push that lands while it waits replaces it, so run it again then.

An Edge release's title counts the releases since Stable, such as `0.15.9-rc-3` for the tag `v0.15.9`. Promotion renames it to `0.15.9`.

### Promoting to Stable

Check first that no slowdown issue is open for the commits it brings; the workflow doesn't.

```sh
gh workflow run promote.yml                  # the newest Edge release
gh workflow run promote.yml -f version=0.2.1 # a chosen one
```

[`promote.yml`](../.github/workflows/promote.yml) waits for the owner's approval in the `stable` environment. It rebuilds nothing, and refuses a version that is not newer than the current Stable release.

### Homebrew cask

Promotion also pushes the cask to [kerwincarpede/homebrew-tap](https://github.com/kerwincarpede/homebrew-tap). This needs the `HOMEBREW_TAP_TOKEN` secret in the `stable` environment: a fine-grained token with **Contents: Read and write** on that repository only. Without it, the release is still promoted and the cask stays as it was.

If only the push fails, promotion can't run again for that version. Render the cask and commit it to the tap as `Casks/nimble.rb`:

```sh
gh release download v0.2.1 -p '*_aarch64.dmg'
python3 .github/scripts/homebrew_cask.py --version 0.2.1 \
  --url https://github.com/kerwincarpede/nimble/releases/download/v0.2.1/Nimble_0.2.1_aarch64.dmg \
  --sha256 "$(shasum -a 256 Nimble_0.2.1_aarch64.dmg | cut -d' ' -f1)" > nimble.rb
```

### Updates

Installed copies use Tauri's [updater plugin](https://v2.tauri.app/plugin/updater/), driven from `src/nimble/src-tauri/src/update.rs`.

- **Stable** reads `latest.json` from the latest GitHub release.
- **Edge** reads `edge.json` from the `updates` branch. Never delete that branch: Edge copies can't check for updates without it. GitHub caches the file for about five minutes.

The updater only offers a newer version, so a copy that moves from Edge back to Stable keeps its version until Stable passes it.

### Signing

The secrets are in the `release` environment, which only `main` may deploy to:

| Secret | What it is |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The updater key. Its public half is `plugins.updater.pubkey` in `tauri.conf.json` |
| `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD` | The self-signed macOS certificate, a base64 `.p12`, and its password |

**Never regenerate either one.** A new updater key strands every installed copy, which then has to be updated by hand. A new certificate makes macOS treat Nimble as a new app and ask for every permission again.

The owner keeps the backups in `~/.nimble-signing/`: `updater.key`, `updater.key.pub` and `updater.password` for the updater key, and `nimble-signing.p12`, `nimble-signing.password` and `cert.pem` for the certificate.

Installer runs outside a release get neither, so they make no update packages and sign the macOS app ad-hoc.
