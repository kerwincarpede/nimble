# Developing Nimble

Nimble is built with Rust and [Tauri 2](https://tauri.app/), with a React + TypeScript frontend. This page covers building it from source and running the checks.

## Layout

| Path | Contents |
| --- | --- |
| `package.json` | npm workspace root over `src/*`; holds the one lockfile |
| `build.sh` | One entry point to set up, run, build, check and benchmark Nimble; `./build.sh help` lists the actions |
| `src/nimble/` | The Tauri project |
| `src/nimble/src/` | Frontend: React + TypeScript + Vite. `app/` holds what the window shares, such as the typed commands in `api.ts` |
| `src/nimble/src-tauri/` | Backend: Rust |
| `src/nimble/src-tauri/icons/` | App icons, generated from the SVGs in `icons/source/` (see the README there) |
| `src/nimble-docs/` | The docs site: [Starlight](https://starlight.astro.build/), published at <https://kerwincarpede.github.io/nimble/>, with the one-line installer in `public/install.sh` |
| `AGENTS.md` | The rules every change follows, and which standard to read for which task |
| `docs/standards/` | The Rust, frontend, design, writing and PR standards |

## Prerequisites

1. Install [Node.js 22.23.4 or a newer LTS release](https://nodejs.org/) and the stable Rust toolchain via [rustup](https://rustup.rs/), with `rustup component add rustfmt clippy`.
2. Install the Tauri system dependencies for your OS, see [Tauri prerequisites](https://tauri.app/start/prerequisites/). On Debian/Ubuntu:

   ```sh
   sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
     librsvg2-dev libxdo-dev libssl-dev patchelf build-essential curl wget file
   ```

3. Install the frontend dependencies from the repository root, which is an npm workspace over `src/*`:

   ```sh
   npm ci
   ```

## Run

```sh
./build.sh dev
```

`./build.sh dev` runs `npm run tauri dev` in `src/nimble/`, after installing the npm dependencies if they are missing.

This starts Vite on port 1420 and opens the Nimble window. Frontend changes reload at once; Rust changes rebuild and restart the app.

The window shows **Workspaces**, **Benches** and **Leader Cuts**, with **Settings** in a dialog. **Workspaces → Themes** sets how the Workspace bar and the focused window look, and where each display's bar sits; **Workspaces → Widgets** arranges each display's widgets and sets up AI usage and GitHub. Setup opens only when there are no leaders and no Benches, and it has not been finished or skipped on this computer; **Workspaces → Keys → Set up Nimble…** opens it again while no keys are set. Finishing or skipping it is remembered in the webview's local storage (`nimble.setupDismissed`), apart from the configuration. On a new Mac, the permissions dialog opens over Welcome and Nimble restarts once Accessibility is allowed. macOS counts Input Monitoring as allowed with it, so setup asks for that only when it is still missing after the restart; nothing is saved yet, so setup opens at Welcome again and brings its window to the front (`nimble.setupInFront`). Window management stays off after that restart until setup or the user turns it on (`window-management.json` in the data folder). Permissions that are still missing after the last choice are asked for then. Setup saves every choice before that and sets `nimble.setupResume`, so a restart or a new sign-in reopens it at Done. If tiling still needs a permission, `nimble.setupTileLater` turns it on once the permission arrives. Windows and X11 show no permissions dialog. The frontend tests fake the backend with `mockCommands`, so no test needs the Rust side running.

### A new install

To try first-run setup without touching your own configuration:

```sh
./build.sh dev --fresh
```

It builds a debug app named **Nimble Fresh** and starts it with an empty home in `.nimble-fresh/` at the repository root, which Git ignores. Each run deletes that folder and starts again at Welcome; `./build.sh clean` deletes it too. Quit your installed Nimble first, or both copies answer the same keys. The app manages your real windows once you allow it to.

It starts a built app rather than `tauri dev`, so there is no live reload: **Restart Nimble** in setup would end `tauri dev`, and macOS would give the permissions to your terminal. It stays isolated after a restart. Always start it with this command, not from Finder. On macOS, each run also resets its Accessibility and Input Monitoring permissions.

Nimble's configuration folder is always `~/.config/nimble` and ignores `XDG_CONFIG_HOME`, so the script changes `HOME` (`USERPROFILE` on Windows).

### Fake updates

To see the **Updates** dialog without a newer release, set `NIMBLE_FAKE_UPDATE` in a debug build. `1` offers version 99.0.0 with a sample of what it brings; any other value is the version offered:

```sh
NIMBLE_FAKE_UPDATE=1 npm run tauri dev
```

Choosing **Install and restart** on a fake update pretends to download for about four seconds, so the progress bar can be seen, then closes the dialog. It downloads nothing and does not restart. Release builds ignore the variable.

### Live AI usage check

`cargo test` fakes the AI providers. To make one real check with your own sign-in, name `claude`, `codex`, `copilot` or `antigravity` in `NIMBLE_AI_USAGE_PROVIDER` and run the ignored test from `src/nimble`. It needs your real home folder, and prints each limit but never the sign-in:

```sh
NIMBLE_AI_USAGE_PROVIDER=claude cargo test --manifest-path src-tauri/Cargo.toml --lib live_check -- --ignored --nocapture
```

In PowerShell, set the variable first with `$env:NIMBLE_AI_USAGE_PROVIDER = "claude"`.

The Themes page's tests read `src/test/fixtures/bar-status-owner.json`, the status the backend builds for a MacBook and an external display. A Rust test checks that the file still matches the backend on macOS and Linux. After an intended change to that status, rewrite the file from `src/nimble`, then run the frontend tests:

```sh
NIMBLE_UPDATE_BAR_FIXTURE=1 cargo test --manifest-path src-tauri/Cargo.toml --lib owner_s_status
```

### Adding a Workspace bar widget

Each Workspace bar widget is listed in two tables that a Rust test keeps in step: `src/nimble/src-tauri/src/bar/widgets.rs` and `src/nimble/src/bar/widgets.ts`.

1. **Declare the widget in Rust.** Add an entry to `WIDGETS` in `src/nimble/src-tauri/src/bar/widgets.rs` with its saved ID, display name, optional `PanelSpec` (`PanelId`, `bar-panel` command name, panel key and width), optional `ReadingKind`, whether it is opt-in, and whether it runs on Windows. If it has a panel, add the variant to `PanelId` in `bar/panels.rs`. If it should show by default in shipped themes or sit in a non-default zone, add it to the theme lists in `bar/styles.rs`.
2. **Add its backend reading, if it needs one.** Opt-in widgets reuse `opt_in::Watch` (`bar/opt_in.rs`) for worker lifecycle, `bar-*` command checks, panel guards and event publishing, and register their `prepare` and `follow` hooks in `bar/mod.rs` and `bar/registry.rs`. Any widget that reaches the network must also be recorded in `AGENTS.md`.
3. **Declare the widget in TypeScript.** Add the matching entry to `WIDGETS` in `src/nimble/src/bar/widgets.ts` with its ID, label, icon, optional note (`words`), default group, panel, hover selector, `configurable` flag and sample reading. `hover.ts`, `SampleReadings.tsx`, `PanelHost.tsx` and the Themes page's `WidgetBoard.tsx` all read from this table.
4. **Render the widget and subscribe to its readings.** Add the widget component to `BarFace.tsx`, its panel (if any) to `PanelHost.tsx` and `BarWindow.tsx`, and subscribe through `useBarReading` / `barReadings` (`src/nimble/src/bar/useBarReading.ts`), which keeps unchanged readings from redrawing the bar. If the widget changes the status payload, update `bar-status-owner.json` with `NIMBLE_UPDATE_BAR_FIXTURE=1` above.

### Installers

To build an installer for your platform, run `./build.sh build`, which runs `npm run tauri build` in `src/nimble/`.

## Dependencies

| Dependency | Why |
| --- | --- |
| `tauri` features `tray-icon`, `image-png` | The tray or menu-bar icon |
| `tauri-plugin-dialog`, XDG portal backend | Folder and file pickers for the configuration folder, import and export. On Linux the pickers come from the desktop portal (`xdg-desktop-portal`), which GNOME and KDE provide |
| `tauri-plugin-global-shortcut` | The root leader shortcut |
| `tauri-plugin-autostart` | Opt-in **Start at login** |
| `tauri-plugin-single-instance` | A second launch reopens the running copy |
| `notify-debouncer-mini` | Watches the configuration folder |
| `smol_str` | Keeps short app names and bundle IDs inside window records so copying the window list avoids an allocation for each name and ID |
| `core-graphics` (macOS), `windows` (Windows), `x11rb` with `xtest` (Linux) | Native key interception backends; each reuses a version tauri already locks |
| `objc2-app-kit` `NSWorkspace` and `objc2-foundation` `NSBundle` (macOS), `windows` `Win32_UI_Shell`, `Win32_System_Com` and `Win32_Storage_EnhancedStorage` (Windows), `gio` (Linux) | The installed apps a workspace item can open, read from app bundles, the shell's Apps folder and desktop entries; features of crates already locked |
| `ashpd` 0.13 and `futures-util` (Linux) | The Wayland GlobalShortcuts portal; 0.13 reuses tauri's zbus 5 |
| `tempfile` (dev) | Temporary folders for the configuration and desktop tests |
| `tao` and `png` (dev) | The desktop tests' windows and screenshots; both reuse a version tauri already locks |

All are called from Rust, so the page needs no plugin permissions; the overlay window has its own capability, `capabilities/overlay.json`. On Linux the tray needs `libayatana-appindicator3`, already in the prerequisites above.

## Checks

Run these before you push. CI runs the same checks. `./build.sh check` runs them all from the repository root, carries on past a failure and prints a pass or fail summary at the end. `./build.sh lint` and `./build.sh test` run parts of them; `./build.sh help` lists every action, and several run in order, such as `./build.sh lint test`.

To run them one at a time, start from the repository root: install dependencies and test the CI scripts.

```sh
npm ci
python3 -m unittest discover .github/scripts
```

From `src/nimble/`, run `node scripts/agent-check.mjs changed` to run tests related to committed, staged and local changes since the merge-base with `origin/main`. The [testing standards](standards/testing.md) explain which tests the command selects.

From `src/nimble/`, run `npm run verify:frontend` before pushing. It runs lint and the production build concurrently and reports failure if either fails. Also run the coverage and Rust checks below.

| Command | What it checks |
| --- | --- |
| `npm run verify:frontend` | ESLint, TypeScript checks and the production bundle |
| `npm run test` | The Vitest tests |
| `npm run test:coverage` | The Vitest tests, failing below 90% of lines or 83% of branches |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Rust formatting |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Rust lints, with warnings as errors |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --features desktop-tests --bin nimble --example test-windows --test desktop -- -D warnings` | The same lints on the desktop tests, which `--all-targets` skips |
| `cargo test --manifest-path src-tauri/Cargo.toml` | The Rust tests |

The coverage report is written to `src/nimble/coverage/`.

CI runs the Rust tests under `cargo llvm-cov` instead of `cargo test`. To measure Rust coverage locally, install [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and the `llvm-tools-preview` rustup component, then run:

```sh
cargo llvm-cov --manifest-path src-tauri/Cargo.toml --summary-only
```

On Windows, Tauri embeds the Common Controls 6 manifest only in the app, so the test executables would fail to start. `build.rs` turns that off and has the linker embed `windows-app-manifest.xml`, the same manifest, in every binary instead.

### Performance checks

Benchmarks cover what people do many times a minute. The [main build](#main-build) runs them after a merge, not on pull requests, so running them yourself is optional. Run them from the repository root:

| Area | Benchmarks |
| --- | --- |
| Window management | Tiling 10, 50 and 200 windows; checking 10, 50 and 200 windows that are already in place, as every tick does; moving focus and moving a window right and back among 10 and 50 tiled windows; moving focus past the edge of 10 and 50 tiled windows; moving focus along a Scrolling strip of 10 and 50 windows and back; switching between two Workspaces of 10 and 50 windows each and back; showing where a dragged window would land, as a tile and as zones, and working out one animation frame, with 10 and 50 windows |
| Focus highlight | The highlight window following 12 focus changes |
| Workspace bar | Opening the bar with 200 windows, as Nimble, Rail and Pill; each of those bars showing a Workspace switch and back; Halo's island working out its outline, switching details, and drawing one frame of a switch while the last details fade out |
| Desktop map | Drawing the map with 200 windows, with bars it has drawn before and with new ones |
| Configuration | Loading a configuration folder with tiling rules, Workspaces and Bench recipes; reading the tiling settings from that folder, as each window shortcut does |

The Rust benchmarks use [Criterion](https://bheisler.github.io/criterion.rs/book/) in `src/nimble/src-tauri/benches/performance.rs` with a fake desktop, so they time Nimble's own work and not the system's window moves. A Workspace switch there covers the new desk view and the retile; hiding and showing windows is platform code that the [main build](#main-build) times on macOS. The frontend benchmarks use Vitest in jsdom, in `src/nimble/benchmarks/`. The first run builds the optimised Rust benchmarks, which takes a few minutes.

```sh
./build.sh perf                         # run, save as latest, compare with the baseline
./build.sh perf check                   # the same, exiting with an error when anything is slower
./build.sh perf save before             # save a run under a name
./build.sh perf compare before after    # compare two saved runs; add --fail to exit with an error when anything is slower
./build.sh perf baseline                # record this platform's baseline in the repository
./build.sh perf list                    # list the saved runs
```

A run goes through each suite three times, one round after another, and keeps the middle of the three medians, so one busy or quiet moment on the machine cannot decide the result. A benchmark's noise is the larger of the spread between rounds and its usual variation within a round. Each run is saved in `src/nimble/.agent-check/` as `snapshot-latest.json`, and the run before it becomes `snapshot-previous.json`. A run records each benchmark's median latency, its noise and each round's median, with the commit, the time and the machine. A comparison prints a table grouped by area. When it compares with the baseline it also shows the change since the previous run. It writes the same comparison as Markdown to `.agent-check/report.md`, and as JSON beside it.

A change counts as **slower** or **faster** when it is beyond the sum of both runs' measured noise and at least 10% (set another limit with `--threshold <percent>`). Within a round, Criterion measures noise with the median's confidence interval, and Vitest with the median absolute deviation. Smaller changes are **the same**. Other options: `--only rust` or `--only frontend` runs half the benchmarks, `--rounds <count>` sets how many rounds to run, `--quick` runs one round for a first look, `--against <run>` compares `perf` and `perf check` with a saved run instead of the baseline, `--markdown` prints the report instead of the table and `--verbose` shows the full Cargo, Criterion and Vitest output. Run `./build.sh perf help` for the full list.

#### Baselines

`src/nimble/benchmarks/baselines/` holds one committed run per platform, such as `macos-arm64.json`. `./build.sh perf` and `./build.sh perf check` compare with the baseline for the platform they run on, and with the previous run when there is none. Timings depend on the machine, so the comparison warns when the baseline was recorded on a different processor. CI does not read these files. To refresh one, run `./build.sh perf baseline` and commit the file. `./build.sh perf baseline --from after` records a saved run instead of running again.

#### Before and after a change

Compare runs from the same machine, made one after the other, so the code is the only difference:

```sh
./build.sh perf save before             # on the code before the change
# make the change
./build.sh perf save after
./build.sh perf compare before after
```

Close other busy apps while the benchmarks run, and run again when a result looks wrong.

Run just the Rust benchmarks with `cargo bench --manifest-path src-tauri/Cargo.toml --bench performance` or just the frontend benchmarks with `npm exec vitest -- bench --run` from `src/nimble/`. Benchmark runs are separate from the normal test and coverage commands.

### Desktop tests

The desktop tests open real windows and check that a test build of Nimble manages them with simulated input. They are apart from `cargo test`, which needs no display. The [main build](#main-build) runs them on every desktop before it publishes; pull requests do not. Run them yourself before you push a change to window, highlight, leader or Workspace bar code, and run the Windows or macOS suite on your branch with `gh workflow run main.yml --ref <branch> -f suites=windows` (or `macos`). From `src/nimble/`, run them on Linux, Windows or an isolated macOS desktop:

```sh
npm run test:desktop
npm run test:desktop -- highlight   # only the cases whose name contains "highlight"
```

The command builds the app, gives Nimble a throwaway home folder and closes everything it opened. A case that fails runs once more on the same desktop. If it passes then, the run passes, the report lists the case under **Flaky** with its first failure, the screenshot of that failure is kept as `first-failure-<case>.png`, and the command prints a `::warning::` line that GitHub shows on the run. The command exits with an error when a case fails twice. The result, the commit and a screenshot of each case are in `.playwright-mcp/desktop-tests/` at the repository root: read `report.md` first. `NIMBLE_DESKTOP_SHARD=1/2` runs every second case and `2/2` the others, so two jobs can share the suite.

- **Linux:** install `xvfb`, `openbox`, `dbus` and `libgtk-3-bin` (for `gtk-launch`) first (`sudo apt-get install -y xvfb openbox dbus libgtk-3-bin`). The tests run on their own virtual display and D-Bus session, never on yours. Set `NIMBLE_DESKTOP_WINDOW_MANAGER=xfwm4` to use Xfwm instead of Openbox, or `NIMBLE_DESKTOP_COMPOSITOR=1` to run `picom` as well; install the one you use. CI runs the cases that change Workspace during a drag or a glide both ways. The swap and zone drag cases check the drop preview's colours as they look without a compositor, so they fail with one.
- **Sway:** set `NIMBLE_DESKTOP_SESSION=sway` and install `sway`, `grim`, `foot`, `wtype`, `dbus`, `libgtk-layer-shell0` and `libgtk-3-bin`. The tests start their own headless Sway with two displays.
- **KDE Plasma and Hyprland:** build the suite with `npm run test:desktop -- --build`, then run `.github/desktops/kwin/run.sh` or `.github/desktops/hyprland/run.sh` from the repository root. Both take part of a case's name and need only Docker. KWin 6 runs in a container, with its two displays as windows on a private X display so the tests can read the screen and press keys. `NIMBLE_DESKTOP_SESSION=kwin-virtual` uses KWin's own virtual displays instead and skips the cases that read the screen. Hyprland needs a graphics device, so it runs in a throwaway virtual machine with a virtual one. Without `/dev/kvm`, most Hyprland cases run out of time. None of this proves how a real graphics card or monitor behaves.
- **GNOME:** build the suite the same way, then run `.github/desktops/gnome/run.sh` from the repository root. It needs only Docker and takes part of a case's name. GNOME Shell 50.1 runs headless in a container with two virtual displays and Nimble's extension, and the tests move the pointer and press keys through the shell's own virtual devices. The script runs the suite twice: with the extension this Nimble installs, then with the one from before the Workspace bar (`tests/desktop/gnome/older-extension`), as someone who hasn't chosen **Update** has it. That report is in `older-extension/` in the report folder. `NIMBLE_DESKTOP_SESSION=gnome` or `gnome-older-extension` runs one of them. The container has no graphics card, so the tests turn off WebKit's DMA-BUF renderer, which otherwise draws a frame every few seconds there.
- **Windows:** run it inside a signed-in, unlocked desktop, not as a service or over SSH. Close any other copy of Nimble first, and leave the mouse and keyboard alone while it runs.
- **macOS:** use the main build's macOS job (`gh workflow run main.yml --ref <branch> -f suites=macos`) or an isolated macOS VM, never your own desktop. Set `NIMBLE_MACOS_DESKTOP_VM=1` only inside that VM. The job sets up Accessibility and Input Monitoring. On a manual run, select **Prove the macOS layout check rejects overlapping tiles** to check that the layout assertion fails when the test windows overlap.

On Windows and X11 the leader cases use native text fields to check that the menu leaves focus in the current app and that text still reaches it after dismissal. The Windows case simulates the session lock notification so the desktop stays signed in. The X11 cases press keys on the virtual display's own keyboard, because Nimble replays keys on the separate XTEST keyboard.

The drag cases in `src-tauri/tests/desktop/drag_cases.rs` press the title bar or border, move the pointer and let go. They check the preview while the button is down, then the frames: swap, insert, zone drop, a cancelled drag and a resize, with and without animation. They save the previews as `drag-*.png` in the report folder. On Windows they turn **Show window contents while dragging** on, print what it was and put it back afterwards. The cases named "an outline" turn it off instead, so Windows moves only an outline until you let go, as it does on GitHub's runners and with **Adjust for best performance**.

Each `nimble` command, PowerShell step and probe request the suite sends has its own time limit, shorter than a case's, so a case that stalls names the step it stalled on.

The X11 and Windows cases are in `src-tauri/tests/desktop/cases.rs`; the cases every Wayland desktop shares are in `wayland.rs`, run by `sway.rs`, `kwin.rs`, `hyprland.rs` and `gnome.rs`; the macOS regression cases are in `src-tauri/tests/desktop/macos_cases.rs`. The Scrolling case in `scrolling.rs` runs on all of them. `x11.rs`, `windows.rs` and `macos.rs` beside them read windows, press keys and take screenshots without using Nimble's code. The test windows come from `src-tauri/examples/test-windows.rs`, which also runs on its own: `cargo run --manifest-path src-tauri/Cargo.toml --example test-windows -- 3` opens three windows (set `NIMBLE_TEST_WINDOW_PREFIX` to change the window title prefix). Type `open`, `close <n>`, `minimise <n>`, `restore <n>`, `reset <n>`, `fullscreen <n> on|off` or `quit`.

On X11, `NIMBLE_TEST_X11_DISPLAYS` gives a build with the `desktop-tests` feature its own list of displays, such as `LEFT=800x800+0+0 RIGHT=480x600+800+200`, so a case can use displays of different sizes.

Two Cargo features make the test build:

| Feature | What it does |
| --- | --- |
| `simulated-keys` | On Windows and macOS, accepts keys and modifier states posted by another program, which Nimble otherwise ignores. Everywhere, uses the identifier `com.kerwincarpede.nimble.test`, so app data and the webview profile stay apart from an installed Nimble. A release build with this feature fails |
| `desktop-tests` | Adds `simulated-keys`, the built frontend and the test connection. With `NIMBLE_DESKTOP_PROBE` set, Nimble hides its main window, answers Bench and macOS regression probe requests as JSON lines on standard input, and quits when the input closes |

To try the test build by hand after a run, start `src-tauri/target/debug/nimble` (`nimble.exe` on Windows) with `HOME` or `USERPROFILE` pointing at a new folder. On Windows, first create `AppData\Roaming` and `AppData\Local` in that folder, or Nimble stops at startup. Its app data and, on Windows and Linux, its webview profile then stay in there, so deleting the folder removes them. On macOS, WebKit may ignore the new `HOME`, so deleting the folder can leave WebKit data in `~/Library`.

On Windows, the `terminal commands` case also leaves the test build's `nimble.com` beside `nimble.exe`. To make it without running the tests, from `src/nimble/`:

```powershell
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --features desktop-tests,windows-cli --bin nimble --bin nimble-cli
Copy-Item src-tauri/target/debug/nimble-cli.exe src-tauri/target/debug/nimble.com
```

### Live device test

Plain `cargo test` skips this test. On Windows or Linux, it prints the clock, battery, sound and keep-awake readings from your computer, then changes the volume, mute and output and puts them back:

```sh
cd src/nimble
cargo test --manifest-path src-tauri/Cargo.toml device_readings_live -- --ignored --nocapture
```

Set `NIMBLE_LIVE_TEST_PAUSE` to a number of seconds to hold each change long enough to see it in the system's own controls. The output changes only when there are at least two. The keep-awake tests on Linux need `dbus-daemon`. The Windows one skips itself without administrator rights.

## CI

Two workflows check code. Pull requests run three quick jobs, and the main build runs everything else once per build after a merge.

### Pull requests

[`.github/workflows/ci.yml`](../.github/workflows/ci.yml) runs on every pull request except those that change only `src/nimble-docs/`, `docs/` or Markdown, and never publishes anything.

| Job | Runs on | What it does |
| --- | --- | --- |
| Checks | Ubuntu 24.04 | `npm run verify:frontend` (ESLint, TypeScript and the production build), the CI script tests and `npm run test:coverage`, then `cargo fmt --check`, `cargo clippy` with warnings as errors (once for every target and once for the desktop tests) and the Rust tests under `cargo llvm-cov`. The Rust steps run even after an earlier step fails, so one run reports every check |
| Rust tests (Windows), Rust tests (macOS) | Windows, macOS (Apple silicon) | The same two `cargo clippy` runs and `cargo test`, so code behind `#[cfg(windows)]` or `#[cfg(target_os = "macos")]` is compiled, linted and tested before it merges |

Checks measures coverage while it runs the tests. `npm run test:coverage` fails below 90% of lines or 83% of branches. `cargo llvm-cov` (pinned in [`.github/actions/checks`](../.github/actions/checks/action.yml)) prints a line summary in the job log and fails below 59% of lines (1 point below the coverage measured when the floor was set, and never above 68%; raise it as Rust code gains tests). The HTML and lcov reports are uploaded as the `coverage` artifact, even when a test or a floor fails.

The desktop tests need the `desktop-tests` feature, so `cargo clippy --all-targets` skips them; the second Clippy run lints them and the code behind that feature.

### Main build

[`.github/workflows/main.yml`](../.github/workflows/main.yml) runs on every push to `main`. A **Changes** job compares the push with the last release, the newest `v*` tag behind it, and decides what to run: a push that changes only docs deploys the docs site and releases nothing.

| Job | Runs on | What it does |
| --- | --- | --- |
| Version | Ubuntu 24.04 | Reserves the release version with a draft (see [Releases](#releases)) |
| Checks | Ubuntu 24.04 | The pull request job again, on the merged commit |
| Desktop tests (X11 and Sway) | Ubuntu 24.04 | `npm run test:desktop` on X11 with Openbox, the cases that change Workspace during a drag again with a compositor and with Xfwm, then the suite in a headless Sway session |
| Desktop tests (KDE Plasma, GNOME and Hyprland) | Ubuntu 24.04 | Builds the suite once and runs it on KWin 6 and GNOME Shell 50.1 in containers and on Hyprland in a virtual machine. GNOME also runs the Workspace bar cases, then the suite again with the extension from before the bar. A desktop that fails does not stop the others |
| Desktop tests (Windows) | Windows | `cargo clippy`, `cargo test` and `npm run test:desktop` |
| macOS | macOS (Apple silicon) | `cargo clippy`, `cargo test` and the desktop suite. Then, without failing the job (publishing waits for it, but its result never stops a release), it times 90 interleaved Workspace switches on normal builds of this commit and the last release, which counts as slower when the median is over 25% and over 25 ms slower and a rank test gives noise less than a 1% chance of explaining it, and captures the bar, Overview panel, zone preview and highlight on test builds of both. Nothing compares the screenshots automatically |
| GNOME Shell 50, 50.1, 51 | Ubuntu 24.04 containers | Checks the extension in headless GNOME Shell when the extension or these checks changed since the last release |
| Installers | Ubuntu 24.04, Windows, macOS | Calls [`installers.yml`](#packaging) to build signed installers into the draft |
| Benchmarks | Ubuntu 24.04 | Runs the [benchmarks](#performance-checks) on this commit and the last release with [`compare_benchmarks.py`](../.github/scripts/compare_benchmarks.py). When one is slower, it runs both again and counts only the benchmarks that are slower both times. Never fails the build |
| Open a performance issue | Ubuntu 24.04 | Opens an issue with the reports when the benchmarks or the macOS timing found a slowdown, once per release compared with |
| Publish release, Offer on Edge | Ubuntu 24.04 | Publish the Edge release once Checks, the desktop tests, GNOME Shell and the installers pass |
| Docs | Ubuntu 24.04 | Builds and deploys the [docs site](#docs-site) when it changed |

Each desktop job uploads its reports and screenshots (`desktop-tests-*`, `macos-performance-report`, `benchmark-report`), even when a case fails.

One build runs at a time and is never cancelled. A push that lands meanwhile waits, and a newer push replaces one still waiting, so a burst of merges is built and released once, as its newest commit. When a job fails, fix the cause, or use **Re-run failed jobs** for a flaky one: the draft stays, and the release finishes once the job passes. Re-run only while no newer build is running or waiting, because a re-run replaces a waiting build; otherwise the next build releases the same commits. Publishing deletes drafts that failed builds left behind more than a day ago.

To run the main build's jobs on a branch before merging, choose the suites. A branch run compares with the commit where it left `main`, publishes nothing, saves no cache and opens no issue:

```sh
gh workflow run main.yml --ref my-branch -f suites=windows      # all, linux, windows, macos or performance
```

On a manual run with `macos`, select **Prove the macOS layout check rejects overlapping tiles** to check that the layout assertion fails when the test windows overlap.

### Stable performance

[`.github/workflows/stable-performance.yml`](../.github/workflows/stable-performance.yml) runs after every push to `main` that changes more than docs. It compares the [benchmarks](#performance-checks) with the Stable release, the way the main build compares them with the last release, and uploads `stable-benchmark-report`. This catches a slowdown that built up over several releases or was only partly fixed. It opens an issue when a benchmark is slower, once per benchmark and Stable release. It never delays or stops a release.

To compare a branch with Stable, which opens no issue:

```sh
gh workflow run stable-performance.yml --ref my-branch
```

### Caches

GitHub keeps 10 GB of caches per repository. Pull requests read Rust caches but never save them, since a pull request's copy is no use to any other. The main build saves each cache when the job that uses it passes, so an early failure cannot store an old cache under a new key: `linux` (Checks), `linux-desktop` (the Linux desktop jobs), `windows` (Desktop tests (Windows)), `macos` (macOS), `bench` (Benchmarks, which Stable performance also reads) and `installers` (each Installers job). The workflow-level `CARGO_*` variables are part of the cache key, so keep them the same in `ci.yml`, `main.yml` and `stable-performance.yml`, and set any other `CARGO_*` variable on a step, never on a job.

GitHub runs at most five macOS jobs at a time per account, so a branch that repeats tests to track down a flaky one holds up every pull request. Run one such probe at a time, name its workflow `Probe` rather than `CI`, give it `timeout-minutes: 20`, and cancel it once it has answered the question.

On Linux, [`.github/scripts/install_linux_deps.py`](../.github/scripts/install_linux_deps.py) installs the Tauri build dependencies with bounded downloads, falling back to a second Ubuntu mirror when the first is slow or broken. It skips translated package descriptions so an out-of-sync translation index cannot block the build.

### Packaging

[`.github/workflows/installers.yml`](../.github/workflows/installers.yml) (**Build installers**) builds installers with the shipping profile in `Cargo.toml` and uploads them as one artifact per runner (`nimble-<runner>`): `.deb`, `.rpm` and `.AppImage` for x86_64 Linux, `.msi` for Windows, and an Apple silicon `_aarch64.dmg` for macOS. macOS builds target `aarch64-apple-darwin` only, so Rust compiles once rather than building both Apple silicon and Intel binaries. On Linux it then checks that release builds reject `simulated-keys`. On Windows, [`check_msi.ps1`](../.github/scripts/check_msi.ps1) fails the run unless the `.msi` installs `nimble.exe` and `nimble.com`, and not `nimble-cli.exe`.

The main build calls it with `version` and `release_id` to build and upload signed installers for all three platforms before publishing. Run it on a branch only when the branch changes bundling (the `bundle` or updater settings in `tauri*.conf.json`, icons, installer templates, a binary in `src/bin/`, `check_msi.ps1`, `installers.yml` or `.github/actions/setup-native-build/`) or needs downloadable installers. Open **Actions → Build installers → Run workflow** on GitHub and choose a platform (`all`, `linux`, `windows` or `macos`), or from a terminal:

```sh
gh workflow run installers.yml --ref my-branch
gh workflow run installers.yml --ref my-branch -f platform=windows
```

## Docs site

The site in `src/nimble-docs/` is built with [Starlight](https://starlight.astro.build/) and served from GitHub Pages at <https://kerwincarpede.github.io/nimble/>, so every link inside it starts with the `/nimble` base. The home page is `src/pages/index.astro`, with its scripts and styles in `src/landing/`. Its opening plays once per visit; the logo, or `?intro` in the address, plays it again. Download links ask the GitHub API for the latest release (`src/landing/release.js`) and fall back to the release page. The docs pages are in `src/content/docs/`, such as `install.mdx` at `/nimble/install/`, and the sidebar is set in `astro.config.mjs`. The screenshots in `src/shots/` come from Nimble's production build with sample data; `capture/capture.mjs` explains how to retake them. The animated walkthroughs are `<Walkthrough scene="…" />`: each scene is a few lines in `src/walkthroughs/scenes.ts`, whose header explains how to add one. `src/walkthroughs/geometry.ts` places the sample windows as the tiling engine does, so change it when the engine's layouts change. It is a workspace of the root `package.json`, so its dependencies are in the one lockfile. To preview it, from the repository root:

```sh
npm ci
cd src/nimble-docs
npm run dev     # or: npm run build, into dist/
```

[`.github/workflows/docs.yml`](../.github/workflows/docs.yml) builds the site on pull requests that change it or the lockfile, and the [main build](#main-build) deploys it to GitHub Pages when such a change reaches `main`. `gh workflow run docs.yml` builds and deploys `main`'s site by hand. Pages uses **GitHub Actions** as its source (`gh api -X POST repos/kerwincarpede/nimble/pages -f build_type=workflow`). `ci.yml` and the main build's release skip changes that touch only docs, so a docs change is never released.

### One-line installer

`src/nimble-docs/public/install.sh` is served at <https://kerwincarpede.github.io/nimble/install.sh>, for `curl -fsSL https://kerwincarpede.github.io/nimble/install.sh | sh`. It is POSIX `sh`, wrapped in `main()` so a download cut short runs nothing. It reads `latest.json` from the latest (Stable) release, the manifest the updater uses, and installs the package for the machine from it:

| Platform | What it installs |
| --- | --- |
| macOS (Apple silicon only) | The `darwin-aarch64-app` `.app.tar.gz`, unpacked into `/Applications` without the quarantine flag, so Gatekeeper does not ask. An Intel Mac is refused. |
| Linux with `apt` | The `.deb`, through `sudo` unless run as root |
| Linux with `dnf` or `zypper` | The `.rpm`, through `sudo` unless run as root |
| Any other Linux | The AppImage in `~/.local/bin`, with an app menu entry and icon |

It then opens Nimble. It needs `curl`, `tar`, and `jq` or `python3`. [`.github/workflows/install.yml`](../.github/workflows/install.yml) runs ShellCheck on it and installs the latest release with it on macOS, Ubuntu (`.deb`), Fedora (`.rpm`) and Arch Linux (AppImage), for pull requests that change it or that workflow.

## Releases

Each non-docs push to `main`, such as a merged code pull request, is released as an Edge build: a [GitHub release](https://github.com/kerwincarpede/nimble/releases) of that commit, marked as a pre-release and never as the latest release, with the installers attached (`.msi` for Windows, an Apple silicon `_aarch64.dmg` for macOS, and `.AppImage`, `.deb` and `.rpm` for x86_64 Linux). Copies on the Edge channel update to them. A Stable release is an Edge release promoted later, with the same installers (see [Promoting to Stable](#promoting-to-stable)), and installed copies offer only those.

The [main build](#main-build) releases. Its release jobs:

| Job | What it does |
| --- | --- |
| Version | Reserves the next version and opens a draft release for it |
| Installers | Builds installers for all three platforms with that version and uploads them into the draft |
| Publish release | Once Checks, the desktop tests, GNOME Shell and the installers pass, writes `latest.json`, attaches it, and publishes the draft as an Edge pre-release, which creates its tag |
| Offer on Edge | Copies the release's `latest.json` to `edge.json` on the `updates` branch, which copies on the Edge channel read. If only this job fails, re-run it by itself |

One build runs at a time, so merges that land during a build are released together by the next one.

To force a bump the commits would not give, open **Actions → Main build → Run workflow**, or from a terminal:

```sh
gh workflow run main.yml -f bump=minor  # force patch, minor or major
gh run watch                            # follow it
```

A run started by hand waits for the build in progress, and a push that lands while it waits replaces it, so run it again then. It refuses to start when `main`'s newest commit is already released: push a new commit first.

A release runs only from `main`, and refuses a commit that is already released. The **Protect release tags** ruleset lets publishing a draft create a `v*` tag, but no one can update or delete one afterwards.

### Versions

Versions come from published `v*` tags and from drafts that reserve versions for builds still running. [`.github/scripts/release_version.py`](../.github/scripts/release_version.py) walks main's first-parent history from the nearest reservation and releases the code commits since then together, skipping docs-only commits (the site in `src/nimble-docs/`, `docs/` or Markdown, as the main build skips). The default `auto` bump is the highest [Conventional Commits](https://www.conventionalcommits.org/) bump any of those commits asks for, from its message and any commits it merges, including the subjects GitHub lists in a squash message, applied once:

| Conventional Commit marker | Bump |
| --- | --- |
| `!` after the type, or a `BREAKING CHANGE:` footer | major |
| `feat:` | minor |
| anything else | patch |

The first release, made while main has no `v*` tag or draft, takes the version in `src/nimble/src-tauri/tauri.conf.json` (0.1.0), however many commits came before it. CI stamps the reserved version into `tauri.conf.json` before building, so no version field is bumped by hand.

A failed or cancelled build keeps its draft, so **Re-run failed jobs** finishes the same release with the same version. A later build releases after it, and its publishing removes drafts more than a day old. Older failed releases recorded their commit and version under a `release-reservations/v*` tag, which still counts as a reservation. The notes of each release open with a one-line **Edge build** paragraph.

Release titles say which channel a release is on; tags and installers keep the plain version. An Edge release is titled with its version and how many Edge releases it is since the current Stable one, for example `0.15.9-rc-3` for the tag `v0.15.9`; a draft still building is titled `0.15.9 (building)`. Lower versions still building count, so overlapping releases get different numbers. [`.github/scripts/release_titles.py`](../.github/scripts/release_titles.py) picks the title and finds the abandoned drafts. Promotion renames the release to its plain version, `0.15.9`.

Before publishing, the workflow cleans up GitHub's generated **What's Changed** list: it removes Conventional Commits prefixes and skips `ci`, `docs`, `chore`, `build`, `refactor`, `style` and `test` entries. Releases are immutable once published, so every asset, `latest.json` included, is attached first.

### Promoting to Stable

[`.github/workflows/promote.yml`](../.github/workflows/promote.yml) makes an Edge release the latest release, which installed copies update to. Nothing is rebuilt. Run it from `main` with **Actions → Promote to Stable → Run workflow**, or:

```sh
gh workflow run promote.yml                  # the newest Edge release
gh workflow run promote.yml -f version=0.2.1 # a chosen one
```

Check first that no slowdown issue is open for the commits it brings (see [Main build](#main-build)). The workflow does not check this.

It runs in the `stable` environment, which only `main` may deploy to, and waits there until the owner approves it. [`.github/scripts/promote.py`](../.github/scripts/promote.py) picks the newest `v*` pre-release when no version is given, and refuses a draft or any version not newer than the current Stable release. [`.github/scripts/check_manifest.py`](../.github/scripts/check_manifest.py) checks that the release's `latest.json` has the right version and a signed HTTPS package for every platform. The workflow then drops the **Edge build** line from the notes, renames the release to its plain version, and marks the release as the latest and no longer a pre-release.

### Homebrew cask

Homebrew users install the Apple silicon `_aarch64.dmg` through the cask in [kerwincarpede/homebrew-tap](https://github.com/kerwincarpede/homebrew-tap), `Casks/nimble.rb` (`brew install --cask kerwincarpede/tap/nimble`). After publishing, promotion downloads the promoted release's `.dmg`, renders the cask for it with [`.github/scripts/homebrew_cask.py`](../.github/scripts/homebrew_cask.py) and pushes it to the tap, so Homebrew installs only Stable. The cask depends on `arch: :arm64`, sets `auto_updates true` because Nimble updates itself (so `brew upgrade` leaves it alone), clears the quarantine flag in a `postflight` so Nimble opens without the Gatekeeper prompt, and lists the app's data and its Start at login LaunchAgent for `brew uninstall --zap`.

The push needs the `HOMEBREW_TAP_TOKEN` secret in the `stable` environment: a fine-grained token with **Contents: Read and write** on `kerwincarpede/homebrew-tap` only. Without it, the release is still promoted, the run shows a notice, and the cask stays as it was. The cask is pushed after the release is published, so if that push fails, running the workflow again is refused (the version is already Stable): render the cask by hand and commit it to the tap:

```sh
gh release download v0.2.1 -p '*_aarch64.dmg'
python3 .github/scripts/homebrew_cask.py --version 0.2.1 \
  --url https://github.com/kerwincarpede/nimble/releases/download/v0.2.1/Nimble_0.2.1_aarch64.dmg \
  --sha256 "$(shasum -a 256 Nimble_0.2.1_aarch64.dmg | cut -d' ' -f1)" > nimble.rb
```

### Updates

Installed copies update themselves with Tauri's [updater plugin](https://v2.tauri.app/plugin/updater/), driven from Rust (`src/nimble/src-tauri/src/update.rs`). Each copy has an update channel, saved as `updateChannel` in `settings.toml`, and changed with **Update channel** in **Settings → Updates** (`update_channel` and `set_update_channel`). `check_update` reads the chosen channel's manifest and keeps the update it finds:

- **Stable** reads the latest release's manifest, `https://github.com/kerwincarpede/nimble/releases/latest/download/latest.json`, the same address as `plugins.updater.endpoints` in `tauri.conf.json`.
- **Edge** reads `https://raw.githubusercontent.com/kerwincarpede/nimble/updates/edge.json`, a copy of the newest Edge release's `latest.json`. The **Offer on Edge** job in the main build keeps it on the `updates` branch, which holds only that file, because `main` takes changes only through pull requests. [`.github/scripts/edge_manifest.py`](../.github/scripts/edge_manifest.py) never replaces a newer version with an older one, since releases can finish out of order. GitHub caches the file for about five minutes, so a new release can take that long to appear. Never delete the branch: Edge copies cannot check for updates without it. The next release creates it again.

The updater only offers a version newer than the running one, so moving from Edge back to Stable keeps the Edge version until Stable passes it. Switching channel forgets the pending update, and a check that started before the switch keeps nothing. `check_update` returns the update's version, its date and the `changes` its `latest.json` lists for each version since the running one (falling back to its notes). `install_update` downloads and installs the package for the platform and installer type, reporting the download's progress over a Tauri `Channel` at most every 100 ms.

The page (`src/nimble/src/app/useUpdates.ts`) checks at startup, every six hours and on **Check now**, and shows the version and channel immediately to the right of **Settings** in the toolbar. A check never opens anything by itself. When there is a newer version, the version button becomes an **Update available** chip in the same spot, which opens the **Updates** dialog (`src/nimble/src/app/UpdateDialog.tsx`) with what the update brings, **Later** and **Install and restart**. While it installs, the dialog and the chip show the download's progress; then Nimble restarts with `relaunch()` from the process plugin. **Later** only closes the dialog: the chip stays until the update is installed. **Check now** and **Install…** in **Settings → Updates** open the same dialog, which also says when Nimble is up to date and why a check or an install failed, including the 404 before the first Stable release.

A release builds the update packages because CI turns on `bundle.createUpdaterArtifacts` when it stamps the version: the `.app.tar.gz` on macOS, and the installers themselves elsewhere, each with a `.sig`. The publish job writes `latest.json` from those signatures ([`.github/scripts/updater_manifest.py`](../.github/scripts/updater_manifest.py)) and refuses to publish a release that is missing macOS, Linux or Windows.

### Signing

Releases run in the `release` environment, which only `main` may deploy to. Its secrets:

| Secret | What it is |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The updater key. The updater accepts only packages signed with it; its public half is `plugins.updater.pubkey` in `tauri.conf.json` |
| `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD` | The "Nimble Self-Signed Code Signing" certificate, a base64 `.p12`, and its password |

Pull request builds get neither, so they make no update packages and sign the macOS app ad-hoc.

macOS remembers permissions and keychain access by an app's signature. An ad-hoc signature is tied to one exact build, so every update would look like a new app; the certificate gives every release the same identity. Tauri's own `APPLE_CERTIFICATE` import accepts only Apple-issued certificates, so CI imports this one into a temporary keychain itself, hands its name to Tauri as `APPLE_SIGNING_IDENTITY`, and fails the build if the signature is not tied to it. An `APPLE_SIGNING_IDENTITY` secret (a paid certificate) would take precedence. The certificate was made once with [`.github/scripts/make_macos_signing_cert.sh`](../.github/scripts/make_macos_signing_cert.sh), valid for 20 years; the script passes `-legacy` to `openssl pkcs12` only when that openssl supports it, since macOS reads only the older encryption.

**Never regenerate either one.** A new updater key strands every installed copy, which then has to be updated by hand; a new certificate makes macOS treat Nimble as a new app. The owner keeps the backups in `~/.nimble-signing/`: `updater.key`, `updater.key.pub` and `updater.password` for the updater key, and `nimble-signing.p12`, `nimble-signing.password` and `cert.pem` for the certificate.

The desktop executable dispatches window manager CLI commands before Tauri starts. To exercise a local build, run the binary with `install-cli`, then use the installed command with the settings window closed. Use `uninstall-cli` before removing the build.

On Windows, `nimble` in a terminal runs `nimble.com`, a console program installed beside `nimble.exe`. Terminals wait only for console programs, so this keeps the output and the exit code. Without a command it opens the app. Hotkey tools and programs without a console should call `nimble.exe`, or a console window flashes up. Cargo builds `nimble.com` as `nimble-cli.exe`, behind the `windows-cli` feature. `tauri.windows.conf.json` turns that on through `windows-bundle`, so Tauri doesn't also install `nimble-cli.exe`, and `windows/nimble-com.wxs` adds the file to the installer.

On Windows, `install-cli` adds the folder holding `nimble.exe` to your user `PATH` and `uninstall-cli` removes it, leaving the other entries alone. Open a new terminal to see the change. Commands reach the running app over a named pipe that only the signed-in user can open, and other computers cannot connect to it. On macOS and Linux they use a Unix socket.
