# AGENTS.md

Nimble is a Tauri 2 desktop app for managing Workspaces, Benches and Leader Cuts on Windows, macOS and Linux: a Rust backend in `src/nimble/src-tauri/`, a React + TypeScript frontend in `src/nimble/src/`, and a Starlight docs site in `src/nimble-docs/`, served at https://kerwincarpede.github.io/nimble/ with the one-line installer `install.sh`. The root is an npm workspace with the one lockfile.

## Code and UI glossary

- **Workspace** is a named group of live windows. The manager still uses `desk` internally. In new configuration, use `[workspaces]` in `tiling.toml` and `workspace-*` commands.
- **Bench** is a saved recipe for apps, commands and window placement. The Rust `workspace` module, TypeScript `workspace/` folder and `workspace` config namespace still refer to Bench recipes. New recipes go in `benches.toml`. The old filename `workspaces.toml` also holds Bench recipes.

## Rules that are never broken

- **Every merge to `main` ships.** Nothing lands with a failing check. Merge only what is ready for users.
- **Three platforms, every time.** Code must build and behave on Windows, macOS and Linux (X11 and Wayland). Platform code sits behind `#[cfg(...)]` with a fallback for the others.
- **Nothing leaves the computer silently.** Update checks run at startup and every six hours: Stable reads `latest.json` from the latest GitHub release; Edge reads `edge.json` from the repository's `updates` branch (`https://raw.githubusercontent.com/kerwincarpede/nimble/updates/edge.json`). On any system, AI usage checks only providers the user added: at the chosen interval while a visible bar shows the widget (Claude at most every 10 minutes, and every provider backs off for 10 to 30 minutes after a 429), on panel open only when a check is due, on Refresh, or once for an account right after the user reconnects it and its new sign-in is saved (skipped while that account waits after a 429). The last good readings are saved locally, so a restart does not check again until one is due. Nimble directly calls `https://api.anthropic.com/api/oauth/usage` for Claude and `https://api.github.com/copilot_internal/user` for Copilot. The local Codex app-server handles `https://chatgpt.com/backend-api/wham/usage` and login refresh at `https://auth.openai.com/oauth/token`; the Antigravity CLI's `/usage` handles quota calls to `cloudcode-pa.googleapis.com` (including `v1internal:retrieveUserQuota`) and login refresh at `https://oauth2.googleapis.com/token`. When the user chooses Sign in with browser for a Codex account, Nimble hands Codex's ChatGPT sign-in page (`https://auth.openai.com/`) to the system browser, and the local Codex app-server, with `CODEX_HOME` set to that account's profile folder, exchanges the sign-in at `https://auth.openai.com/oauth/token`. Beyond that, only an action the user configured and then chose to run may reach the network: a URL handed to the system browser or another app, or a command, including a command key, a hook, or a Workspace `enter` or `leave` action (command, Bench, app or URL) in `settings.toml` or a file it includes, run on any system where Nimble manages windows when you switch Workspaces. No analytics, no telemetry, no cloud account, no background discovery. Any new network request is added to this rule in the same PR.
- **Never touch the signing setup.** Leave the updater key, the macOS certificate and their secrets alone, and never regenerate them. Losing them strands every installed copy. The secrets live in the `release` environment, with backups in `~/.nimble-signing/`.
- **Keep startup thin.** `lib.rs` `run()` only wires modules together; logic lives in modules with their own tests.

## Tests

Start a bug fix with a failing behavioural test that reproduces the problem. Use the tiling scenario builder for engine tests and the stateful IPC fake for Bench and Workspace journeys. Use roles, labels and text to find controls and `user-event` to interact with them.

From `src/nimble/`, run `node scripts/agent-check.mjs changed` for related tests before running the full checks. See the [testing standards](docs/standards/testing.md).

## Performance

Window management, focus moves, the focus highlight and the Workspace bar run on every keypress and focus change, so they must never get slower by accident. When a change touches the tiling engine, window or focus actions, Workspace switching, the focus highlight, the Workspace bar, the desktop map or config loading:

1. Before editing, run `./build.sh perf save before` from the repository root. If you have already changed the code, use the committed baseline instead: `./build.sh perf check` compares with it.
2. After the change, run `./build.sh perf save after`, then `./build.sh perf compare before after --fail`.
3. Paste `src/nimble/.agent-check/report.md` in the PR.
4. A benchmark marked **slower** blocks the merge. Make it fast again, or explain in the PR why the cost is worth it and get the user's agreement.
5. When the PR changes performance on purpose or adds a benchmark, run `./build.sh perf baseline` and commit `src/nimble/benchmarks/baselines/<platform>.json` with it.
6. A new hot path gets a benchmark: Rust in `src/nimble/src-tauri/benches/performance.rs`, frontend in `src/nimble/benchmarks/`.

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
cargo test --manifest-path src-tauri/Cargo.toml
```

`npm run test:coverage` fails below 90% of lines or 83% of branches. CI runs the Rust tests under `cargo llvm-cov`, which needs the `llvm-tools-preview` rustup component, instead of `cargo test`, and fails below 59% of lines.

For changes to window, highlight or leader code on Linux or Windows, also run `npm run test:desktop` from `src/nimble`. Pull request CI runs it on Ubuntu 24.04 and Windows. See [docs/development.md](docs/development.md#desktop-tests).

## CI

`.github/workflows/ci.yml` runs Checks on Linux, Clippy and the Rust tests on Windows, the Rust tests on macOS, the desktop tests on Ubuntu 24.04 and Windows, the same tests on Sway, KDE Plasma, Hyprland and GNOME (`.github/desktops/`), the GNOME extension in headless GNOME Shell 50, 50.1 and 51 containers (`.github/scripts/gnome_shell_check.py` and `gnome_shell_bar_check.py`), and links the app without bundling on three runners for every pull request. GitHub runs at most five macOS jobs at a time per account, so run one CI probe at a time, name its workflow `Probe`, give it `timeout-minutes: 20`, and cancel it once it has answered the question. `warm-caches.yml` saves the caches pull requests read on each push to `main`.

`.github/workflows/installers.yml` is the separate installer check. Pull requests do not run it automatically. Run it on your branch whenever a change touches packaging inputs (`src-tauri/` outside `src/`, `tests/` and `benches/`, a binary in `src-tauri/src/bin/`, `.github/scripts/`, `.github/actions/`, workflows, `package.json`, `package-lock.json`, `.cargo/` or `.gitattributes`) or needs downloadable installers:

```sh
gh workflow run installers.yml --ref <branch>
gh workflow run installers.yml --ref <branch> -f platform=windows   # all, linux, windows or macos
```

Use `-f platform=<platform>` when only one platform's packaging changed; use `all` (the default) for shared packaging changes. Releases (`release.yml`) always run `installers.yml` on all three platforms before publishing. See [docs/development.md](docs/development.md#ci).

`.github/workflows/docs.yml` builds the docs site on PRs and deploys it to GitHub Pages from `main`; `install.yml` smoke-tests `install.sh` on macOS and three Linux distributions. `ci.yml` and `release.yml` skip changes that touch only `src/nimble-docs/`. See [docs/development.md](docs/development.md#docs-site).

## Releases

Every non-docs merge to `main` runs `.github/workflows/release.yml`, which publishes a signed Edge pre-release with `latest.json` and copies that file to `edge.json` on the `updates` branch, which copies on the Edge channel read. Never delete that branch. `.github/workflows/promote.yml` makes a chosen Edge release Stable in the `stable` environment. Installed copies check their channel (Stable by default, or Edge) at startup and every six hours, and ask before installing an update. The signing secrets live in the `release` environment, with backups in `~/.nimble-signing/`. See [docs/development.md](docs/development.md#releases).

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
