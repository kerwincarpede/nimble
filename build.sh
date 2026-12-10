#!/usr/bin/env bash
# One entry point for building, checking and benchmarking Nimble.
# Run ./build.sh help for the actions. Works with the bash that ships with
# macOS (3.2), on Linux and in Git Bash on Windows.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP="$ROOT/src/nimble"
DOCS="$ROOT/src/nimble-docs"
MANIFEST="src-tauri/Cargo.toml"
ACTIONS=" help setup dev build lint fmt test check perf docs docs-dev clean "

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
  build [--debug]       Build the installer for this platform (npm run tauri build)
  docs                  Build the docs site
  docs-dev              Run the docs site with live reload
  clean                 Remove build output, coverage and saved benchmark runs

${BOLD}Check${RESET}
  lint                  ESLint, TypeScript, the production bundle, rustfmt and Clippy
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
  ensure_deps
  need cargo
  in_app npm run tauri dev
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
  rm -rf "$APP/dist" "$APP/coverage" "$APP/.agent-check" "$DOCS/dist"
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
