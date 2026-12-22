#!/usr/bin/env bash
# One entry point for building, checking and benchmarking Nimble.
# Run ./build.sh help for the actions. Works with the bash that ships with
# macOS (3.2), on Linux and in Git Bash on Windows.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP="$ROOT/src/nimble"
DOCS="$ROOT/src/nimble-docs"
MANIFEST="src-tauri/Cargo.toml"
FRESH="$ROOT/.nimble-fresh"
ACTIONS=" help setup dev build lint fmt test check perf docs docs-dev clean "
# The desktop tests need this feature, so clippy --all-targets skips them.
DESKTOP_TESTS=(--features desktop-tests --bin nimble --example test-windows --test desktop)

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  BOLD=$'\033[1m'; DIM=$'\033[2m'; RED=$'\033[31m'; GREEN=$'\033[32m'; YELLOW=$'\033[33m'; RESET=$'\033[0m'
else
  BOLD=""; DIM=""; RED=""; GREEN=""; YELLOW=""; RESET=""
fi

usage() {
  cat <<EOF
${BOLD}Usage:${RESET} ./build.sh <action> [arguments] [<action> [arguments] ...]

Actions run in the order given and stop at the first failure, so
${DIM}./build.sh lint test${RESET} lints and then tests.

${BOLD}Set up and run${RESET}
  setup                 Install the npm dependencies (npm ci)
  dev                   Run Nimble with live reload (npm run tauri dev)
  dev --fresh           Build Nimble and start it as a new install. It starts
                        empty each time, keeps everything in .nimble-fresh/ and
                        leaves your configuration alone. No live reload
  build [--debug]       Build the installer for this platform (npm run tauri build)
  docs                  Build the docs site
  docs-dev              Run the docs site with live reload
  clean                 Remove build output, coverage, saved benchmark runs and .nimble-fresh/

${BOLD}Check${RESET}
  lint                  ESLint, TypeScript, the production bundle, rustfmt and Clippy,
                        also on the desktop tests
  fmt                   Format the Rust code
  test [suite]          Run the frontend and Rust tests. Suites:
                          changed    only the tests related to your changes
                          frontend   the Vitest tests
                          rust       the Rust tests
                          coverage   the Vitest tests with coverage limits
                          desktop    the desktop tests (real windows)
  check                 Every check CI runs, with a summary at the end

${BOLD}Performance${RESET}
  perf                  Run the benchmarks and compare them with the baseline
  perf check            The same, failing when anything is slower
  perf save <name>      Save a run as <name>, such as before or after
  perf compare <a> <b>  Compare two saved runs
  perf baseline         Record this platform's baseline in the repository
  perf list             List the saved runs
  perf help             Every perf option

${BOLD}Examples${RESET}
  ./build.sh setup check
  ./build.sh dev --fresh          ${DIM}# try first-run setup${RESET}
  ./build.sh perf save before     ${DIM}# on the code before your change${RESET}
  ./build.sh perf save after      ${DIM}# with your change${RESET}
  ./build.sh perf compare before after --fail
EOF
}

step() { printf '\n%s==> %s%s\n' "$BOLD" "$*" "$RESET"; }
fail() { printf '%s%s%s\n' "$RED" "$*" "$RESET" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "$1 is not installed. See docs/development.md#prerequisites."; }
in_app() { (cd "$APP" && "$@"); }
cargo_app() { in_app cargo "$1" --manifest-path "$MANIFEST" "${@:2}"; }

ensure_deps() {
  need node
  need npm
  if [ ! -d "$ROOT/node_modules" ]; then
    step "Installing npm dependencies"
    (cd "$ROOT" && npm ci)
  fi
}

action_setup() {
  need node
  need npm
  step "Installing npm dependencies"
  (cd "$ROOT" && npm ci)
}

action_dev() {
  local fresh=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --fresh) fresh=1 ;;
      *) fail "Unknown dev option \"$1\". Use --fresh." ;;
    esac
    shift
  done
  ensure_deps
  need cargo
  if [ "$fresh" -eq 1 ]; then dev_fresh; else in_app npm run tauri dev; fi
}

# Quits the copy an earlier "dev --fresh" left running, before its home is
# deleted. "nimble quit" brings its windows back, and fails once it has stopped.
# It finds the copy through HOME, which Windows doesn't use, so there it could
# reach the installed Nimble instead.
quit_fresh() {
  local nimble="$1/nimble" home="$2" tries=0
  case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) return 0 ;; esac
  [ -x "$nimble" ] && [ -S "$home/.nimble-ipc/v1.sock" ] || return 0
  while HOME="$home" "$nimble" quit >/dev/null 2>&1; do
    [ "$tries" -gt 0 ] || step "Quitting the Nimble Fresh that is still running"
    tries=$((tries + 1))
    [ "$tries" -le 50 ] || fail "Nimble Fresh is still running. Quit it, then try again."
    sleep 0.2
  done
}

# Runs Nimble as a new install, with an empty home inside the repository. This
# starts a built app, not "tauri dev": Restart Nimble in setup ends "tauri dev",
# and macOS would give its permissions to the terminal. The app's own identifier
# keeps it apart from an installed copy.
dev_fresh() {
  local home="$FRESH/home" config="$FRESH/tauri.conf.json" name="Nimble Fresh" id="com.kerwincarpede.nimble.fresh"
  local built="${CARGO_TARGET_DIR:-$APP/src-tauri/target}/debug" environment=() plist_home
  quit_fresh "$built" "$home"
  rm -rf "${FRESH:?}"
  mkdir -p "$home/.config" "$home/.local/share" "$home/.local/state" "$home/.cache" \
    "$home/AppData/Roaming" "$home/AppData/Local"
  cat >"$config" <<EOF
{
  "productName": "$name",
  "identifier": "$id",
  "bundle": { "macOS": { "signingIdentity": "-", "infoPlist": "$FRESH/Info.plist" } }
}
EOF

  step "Building Nimble"
  case "$(uname -s)" in
    Darwin)
      # The webview finds ~/Library with CFFIXED_USER_HOME. "open" passes on the
      # caller's environment, and so does Restart Nimble. The copy in the app is
      # for a start without one.
      environment=("HOME=$home" "CFFIXED_USER_HOME=$home")
      plist_home="$(printf '%s' "$home" | sed 's/&/\&amp;/g; s/</\&lt;/g')"
      cat >"$FRESH/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>LSEnvironment</key>
  <dict>
    <key>HOME</key>
    <string>$plist_home</string>
    <key>CFFIXED_USER_HOME</key>
    <string>$plist_home</string>
  </dict>
</dict>
</plist>
EOF
      in_app npm run tauri build -- --debug --bundles app --config "$config"
      # A new build is a new app to macOS, so an earlier run's permissions no longer work.
      tccutil reset Accessibility "$id" >/dev/null 2>&1 || true
      tccutil reset ListenEvent "$id" >/dev/null 2>&1 || true
      ;;
    MINGW* | MSYS* | CYGWIN*)
      in_app npm run tauri build -- --debug --no-bundle --config "$(cygpath -m "$config")"
      home="$(cygpath -w "$home")"
      environment=("USERPROFILE=$home" "APPDATA=$home\\AppData\\Roaming" "LOCALAPPDATA=$home\\AppData\\Local")
      ;;
    *)
      in_app npm run tauri build -- --debug --no-bundle --config "$config"
      environment=("HOME=$home" "XDG_CONFIG_HOME=$home/.config" "XDG_DATA_HOME=$home/.local/share"
        "XDG_STATE_HOME=$home/.local/state" "XDG_CACHE_HOME=$home/.cache")
      ;;
  esac

  step "Starting Nimble as a new install in .nimble-fresh/"
  printf 'Quit your installed Nimble first, or both copies will answer the same keys.\n'
  if [ "$(uname -s)" = "Darwin" ]; then
    env "${environment[@]}" open -n -W "$built/bundle/macos/$name.app"
  else
    env "${environment[@]}" "$built/nimble"
  fi
}

action_build() {
  ensure_deps
  need cargo
  step "Building Nimble"
  in_app npm run tauri build -- "$@"
}

action_lint() {
  ensure_deps
  need cargo
  step "Frontend lint and production build"
  in_app npm run verify:frontend
  step "Rust formatting"
  cargo_app fmt --check
  step "Clippy"
  cargo_app clippy --all-targets -- -D warnings
  step "Clippy on the desktop tests"
  cargo_app clippy "${DESKTOP_TESTS[@]}" -- -D warnings
}

action_fmt() {
  need cargo
  cargo_app fmt
}

action_test() {
  ensure_deps
  local suite="${1:-all}"
  case "$suite" in
    all)
      step "Frontend tests"
      in_app npm run test
      need cargo
      step "Rust tests"
      cargo_app test
      ;;
    changed) in_app node scripts/agent-check.mjs changed ;;
    frontend) in_app npm run test ;;
    coverage) in_app npm run test:coverage ;;
    rust) need cargo; cargo_app test ;;
    desktop) need cargo; in_app npm run test:desktop -- "${@:2}" ;;
    *) fail "Unknown test suite \"$suite\". Use changed, frontend, rust, coverage or desktop." ;;
  esac
}

# Runs every CI check, carrying on past failures so the summary shows them all.
action_check() {
  ensure_deps
  need cargo
  need python3
  local results=() failed=0 started label status
  run_check() {
    label="$1"
    shift
    step "$label"
    started=$SECONDS
    if "$@"; then status="${GREEN}PASS${RESET}"; else status="${RED}FAIL${RESET}"; failed=1; fi
    results+=("$(printf '%s  %-28s %4ss' "$status" "$label" "$((SECONDS - started))")")
  }
  run_check "CI script tests" bash -c "cd \"$ROOT\" && python3 -m unittest discover .github/scripts"
  run_check "Frontend lint and build" in_app npm run verify:frontend
  run_check "Frontend tests with coverage" in_app npm run test:coverage
  run_check "Rust formatting" cargo_app fmt --check
  run_check "Clippy" cargo_app clippy --all-targets -- -D warnings
  run_check "Clippy on the desktop tests" cargo_app clippy "${DESKTOP_TESTS[@]}" -- -D warnings
  run_check "Rust tests" cargo_app test

  printf '\n%sCheck summary%s\n' "$BOLD" "$RESET"
  printf '%s\n' "${results[@]}"
  [ "$failed" -eq 0 ] || fail "Some checks failed."
  printf '%sEvery check passed.%s\n' "$GREEN" "$RESET"
}

action_perf() {
  ensure_deps
  need cargo
  in_app node scripts/agent-check.mjs perf "$@"
}

action_docs() {
  ensure_deps
  step "Building the docs site"
  (cd "$DOCS" && npm run build)
}

action_docs_dev() {
  ensure_deps
  (cd "$DOCS" && npm run dev)
}

action_clean() {
  step "Removing build output"
  rm -rf "$APP/dist" "$APP/coverage" "$APP/.agent-check" "$DOCS/dist" "$FRESH"
  if command -v cargo >/dev/null 2>&1; then cargo_app clean; fi
}

is_action() { case "$ACTIONS" in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

main() {
  if [ $# -eq 0 ]; then
    usage
    exit 0
  fi
  is_action "$1" || { usage >&2; fail "Unknown action \"$1\"."; }

  # Split the arguments into actions: a known action name starts the next one.
  local action="" args=()
  run_action() {
    case "$action" in
      help) usage ;;
      docs-dev) action_docs_dev ${args[@]+"${args[@]}"} ;;
      *) "action_$action" ${args[@]+"${args[@]}"} ;;
    esac
  }
  while [ $# -gt 0 ]; do
    if is_action "$1" && [ "$action" != "perf" ]; then
      if [ -n "$action" ]; then run_action; fi
      action="$1"
      args=()
    else
      args+=("$1")
    fi
    shift
  done
  run_action
}

main "$@"
