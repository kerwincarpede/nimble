# AGENTS.md

Nimble is a Tauri 2 desktop app for managing Workspaces, Benches and Leader Cuts on Windows, macOS and Linux: a Rust backend in `src/nimble/src-tauri/`, a React + TypeScript frontend in `src/nimble/src/`, and a Starlight docs site in `src/nimble-docs/`, served at https://kerwincarpede.github.io/nimble/ with the one-line installer `install.sh`. The root is an npm workspace with the one lockfile.

## Code and UI glossary

- **Workspace** is a named group of live windows. The manager still uses `desk` internally. In new configuration, use `[workspaces]` in `tiling.toml` and `workspace-*` commands.
- **Bench** is a saved recipe for apps, commands and window placement. The Rust `workspace` module, TypeScript `workspace/` folder and `workspace` config namespace still refer to Bench recipes. New recipes go in `benches.toml`. The old filename `workspaces.toml` also holds Bench recipes.

## Rules that are never broken

- **Every merge to `main` ships.** Nothing lands with a failing pull request check. Merge only what is ready for users. The main build runs the desktop suites before it publishes, so a red main build means no Edge release until a fix lands: fix it first.
- **Three platforms, every time.** Code must build and behave on Windows, macOS and Linux (X11 and Wayland). Platform code sits behind `#[cfg(...)]` with a fallback for the others.
- **Nothing leaves the computer silently.** Update checks run at startup, every six hours and when the channel changes: Stable reads `latest.json` from the latest GitHub release; Edge reads `edge.json` from the repository's `updates` branch (`https://raw.githubusercontent.com/kerwincarpede/nimble/updates/edge.json`). On any system, AI usage checks only providers the user added: at the chosen interval while a visible bar shows the widget (Claude at most every 10 minutes, and every provider backs off for 10 to 30 minutes after a 429), on panel open only when a check is due, on Refresh, or once for an account right after the user reconnects it and its new sign-in is saved (skipped while that account waits after a 429). The last good readings are saved locally, so a restart does not check again until one is due. The GitHub widget checks only repositories the user added, with one POST to `https://api.github.com/graphql` for all of them, using the `gh auth token` sign-in: at the chosen interval while a visible bar shows the widget, on panel open only when a check is due, on Refresh, or once when the user adds a repository, and it waits 10 to 30 minutes after a rate limit. Nimble directly calls `https://api.anthropic.com/api/oauth/usage` for Claude and `https://api.github.com/copilot_internal/user` for Copilot. The local Codex app-server handles `https://chatgpt.com/backend-api/wham/usage` and login refresh at `https://auth.openai.com/oauth/token`; the Antigravity CLI's `/usage` handles quota calls to `cloudcode-pa.googleapis.com` (including `v1internal:retrieveUserQuota`) and login refresh at `https://oauth2.googleapis.com/token`. When the user chooses Sign in with browser for a Codex account, Nimble hands Codex's ChatGPT sign-in page (`https://auth.openai.com/`) to the system browser, and the local Codex app-server, with `CODEX_HOME` set to that account's profile folder, exchanges the sign-in at `https://auth.openai.com/oauth/token`. Its panel hands a github.com link to the system browser only when the user chooses it. Beyond that, only an action the user configured and then chose to run may reach the network: a URL handed to the system browser or another app, or a command, including a command key, a hook, or a Workspace `enter` or `leave` action (command, Bench, app or URL) in `settings.toml` or a file it includes, run on any system where Nimble manages windows when you switch Workspaces. Usage statistics: a published release sends one JSON summary at most once per UTC day, with one POST to the address in the `NIMBLE_STATS_URL` repository variable, from any system. Sharing is on by default, but nothing is counted or sent until the user chooses **Continue** on the **Help improve Nimble** page. Turning off **Share usage statistics** (`shareStatistics` in `settings.toml`) or setting `DO_NOT_TRACK=1` stops counting and sending and deletes the local counts. It retries once that day, only when the connection failed before anything was sent. Every value comes from the fixed lists in `src/nimble/src-tauri/src/statistics/summary.rs`: anything the user named or made is `custom`, and app names, window titles, commands, paths and keys are never sent. A summary has no name or ID for the user or computer; Cloudflare sees the IP address in transit, and it is used only to limit floods and never stored. No other analytics, no cloud account, no background discovery. Any new network request is added to this rule in the same PR.
- **Never touch the signing setup.** Leave the updater key, the macOS certificate and their secrets alone, and never regenerate them. Losing them strands every installed copy. The secrets live in the `release` environment, with backups in `~/.nimble-signing/`.
- **Keep startup thin.** `lib.rs` `run()` only wires modules together; logic lives in modules with their own tests.

## Tests

Start a bug fix with a failing behavioural test that reproduces the problem. Use the tiling scenario builder for engine tests and the stateful IPC fake for Bench and Workspace journeys. Use roles, labels and text to find controls and `user-event` to interact with them.

From `src/nimble/`, run `node scripts/agent-check.mjs changed` for related tests before running the full checks. See the [testing standards](docs/standards/testing.md).

## Performance

Window management, focus moves, the focus highlight and the Workspace bar run on every keypress and focus change, so keep them fast. Neither pull requests nor the main build run performance tests. `.github/workflows/performance.yml` compares the benchmarks and the macOS Workspace switch with Stable, or with another tag or commit, only when someone starts it.

1. Run `gh workflow run performance.yml` now and again, and before promoting a release to Stable. Fix a slowdown in a follow-up PR before the promotion, and check the fix with `gh workflow run performance.yml --ref <branch>`.
2. Local benchmarks are optional. Run them when a change is likely to be slow or the work is about speed: `./build.sh perf save before`, make the change, `./build.sh perf save after`, then `./build.sh perf compare before after`. A clean commit already measured on this machine is reused, from any worktree; add `--fresh` to measure again. To compare a branch with one commit instead of Stable, add `-f against=<tag or commit>` to the workflow run.
3. A new hot path gets a benchmark: Rust in `src/nimble/src-tauri/benches/performance.rs`, frontend in `src/nimble/benchmarks/`.

See the [performance checks](docs/development.md#performance-checks).

## Checks

Run these before you push; `./build.sh check` runs them all from the repository root and prints a summary. CI runs the same ones:

```sh
npm ci                                   # repository root
python3 -m unittest discover .github/scripts
cd src/nimble
npm run verify:frontend                   # lint and production build concurrently
npm run test:coverage
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --features desktop-tests --bin nimble --example test-windows --test desktop -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

`npm run test:coverage` fails below 90% of lines or 83% of branches. CI runs the Rust tests under `cargo llvm-cov`, which needs the `llvm-tools-preview` rustup component, instead of `cargo test`, and fails below 59% of lines.

Pull requests run the desktop tests on X11 only; the main build runs them on every desktop before it publishes. Before you push a change to window, highlight, leader or Workspace bar code:

- On Linux, run `npm run test:desktop` from `src/nimble`, and the matching `.github/desktops/<desktop>/run.sh` for KDE Plasma, Hyprland or GNOME code, or `NIMBLE_DESKTOP_SESSION=sway npm run test:desktop` for Sway code.
- For Windows or macOS code, which you cannot test on your own desktop, run that platform's suite on your branch: `gh workflow run main.yml --ref <branch> -f suites=windows` (or `macos`, or `windows,macos` for both at once). It publishes nothing.
- For the GNOME extension, run the GNOME Shell container check the main build runs.

See [docs/development.md](docs/development.md#desktop-tests).

## CI

`.github/workflows/ci.yml` runs on each pull request that changes more than docs: Checks (frontend) (lint, the CI script tests and the frontend tests with coverage), Checks (Rust) (rustfmt, Clippy and the Rust tests with coverage, on Linux), Clippy and the Rust tests on Windows and on macOS, and the X11 desktop tests in two halves. Each Clippy run also lints the desktop tests. Push once per finished change: every push starts the run again.

`.github/workflows/main.yml` is the one build after a merge to `main`. It runs both Checks jobs again, the desktop tests on X11, Sway, KDE Plasma, GNOME and Hyprland (`.github/desktops/`), Windows and macOS, the GNOME extension in headless GNOME Shell 50, 50.1 and 51 containers (`.github/scripts/gnome_shell_check.py` and `gnome_shell_bar_check.py`) when the extension changed, and signed installers; then it publishes the release, only when every one of those jobs succeeded. One build runs at a time; merges that land meanwhile are built together. On a branch, `gh workflow run main.yml --ref <branch> -f suites=<suites>` (`all`, or any of `linux`, `windows` and `macos` separated by commas) runs the same jobs without publishing. Runs with different suites go side by side; a newer run with the same suites replaces the older one. When one job fails on `main`, fix the cause, or use **Re-run failed jobs** for a flaky one while no newer build is running or waiting: a re-run replaces a waiting build. Otherwise the next build releases the same commits.

GitHub runs at most five macOS jobs at a time per account, so run one CI probe at a time, name its workflow `Probe`, give it `timeout-minutes: 20`, and cancel it once it has answered the question.

`.github/workflows/installers.yml` is the separate installer check. Pull requests do not run it automatically. The main build makes installers before every release, so run it on your branch only when a change touches bundling (the `bundle` or updater settings in `tauri*.conf.json`, icons, installer templates, a new binary in `src-tauri/src/bin/`, `.github/scripts/check_msi.ps1`, `installers.yml` or `.github/actions/setup-native-build/`) or needs downloadable installers:

```sh
gh workflow run installers.yml --ref <branch>
gh workflow run installers.yml --ref <branch> -f platform=windows   # all, linux, windows or macos
```

Use `-f platform=<platform>` when only one platform's packaging changed; use `all` (the default) for shared packaging changes. The main build always runs `installers.yml` on all three platforms before publishing. See [docs/development.md](docs/development.md#ci).

`.github/workflows/docs.yml` builds the docs site on PRs, and the main build deploys it to GitHub Pages (`gh workflow run docs.yml` deploys it by hand); `install.yml` smoke-tests `install.sh` on macOS and three Linux distributions. `ci.yml` and the main build's release skip changes that touch only docs. See [docs/development.md](docs/development.md#docs-site).

## Releases

The main build (`.github/workflows/main.yml`) of every non-docs merge to `main` publishes a signed Edge pre-release with `latest.json` and copies that file to `edge.json` on the `updates` branch, which copies on the Edge channel read. Never delete that branch. `.github/workflows/promote.yml` makes a chosen Edge release Stable in the `stable` environment. Installed copies check their channel (Stable by default, or Edge) at startup and every six hours, and ask before installing an update. The signing secrets live in the `release` environment, with backups in `~/.nimble-signing/`. See [docs/development.md](docs/development.md#releases).

## Read before you start

Load only what the task touches.

| When you are... | Read |
| --- | --- |
| Changing Rust in `src-tauri/` | [docs/standards/rust.md](docs/standards/rust.md) |
| Changing the frontend in `src/nimble/src/` | [docs/standards/frontend.md](docs/standards/frontend.md) |
| Designing UI, motion, the mark or the app icon | [docs/standards/design.md](docs/standards/design.md) |
| Writing UI text, docs or a PR title | [docs/standards/writing.md](docs/standards/writing.md) |
| Branching, committing or opening a PR | [docs/standards/pull-requests.md](docs/standards/pull-requests.md) |
| Setting up or running the app | [docs/development.md](docs/development.md) |
| Changing releases, promotion, signing or updates | [docs/development.md](docs/development.md#releases) |
