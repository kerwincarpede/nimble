#!/bin/bash
# Runs the desktop tests on a real GNOME Shell 50.1 in a container, first with
# the extension from before the Workspace bar, as someone who has not chosen
# Update yet has it, then with the extension this Nimble installs.
# Usage: run.sh [part of a case's name]
# Build the suite first: npm run test:desktop -- --build, from src/nimble.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$here/../../.." && pwd)
image=${NIMBLE_DESKTOP_IMAGE:-nimble-gnome}
reports="$tree/.playwright-mcp/desktop-tests"
# The Ubuntu archive sometimes stalls, so a build that fails or takes over ten
# minutes, when it needs about three, runs once more.
build() { timeout "${NIMBLE_GNOME_BUILD_LIMIT:-600}" docker build --quiet --tag "$image" "$here" > /dev/null; }
build || build
session() {
  docker run --rm --init --user "$(id -u):$(id -g)" --env HOME=/tmp \
    --volume /etc/passwd:/etc/passwd:ro \
    --env NIMBLE_DESKTOP_SESSION="$1" \
    --env NIMBLE_DESKTOP_TESTS_BINARY="$tree/src/nimble/src-tauri/target/debug/desktop-tests" \
    --volume "$tree:$tree" --workdir "$tree/src/nimble" "$image" node scripts/test-desktop.mjs "${@:2}"
}
if [ -n "${NIMBLE_DESKTOP_SESSION:-}" ]; then
  session "$NIMBLE_DESKTOP_SESSION" "$@"
  exit
fi
failed=0
session gnome-older-extension "$@" || failed=1
rm -rf "$reports-older-extension"
if [ -d "$reports" ]; then mv "$reports" "$reports-older-extension"; fi
session gnome "$@" || failed=1
if [ -d "$reports-older-extension" ]; then
  mkdir -p "$reports"
  mv "$reports-older-extension" "$reports/older-extension"
fi
exit "$failed"
