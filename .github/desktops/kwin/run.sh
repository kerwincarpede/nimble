#!/bin/bash
# Runs the desktop tests on a real KWin 6 in a container.
# Usage: run.sh [part of a case's name]
# Build the suite first: npm run test:desktop -- --build, from src/nimble.
# NIMBLE_DESKTOP_SESSION=kwin-virtual uses KWin's virtual displays, which
# nothing can take a picture of.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$here/../../.." && pwd)
image=${NIMBLE_DESKTOP_IMAGE:-nimble-kwin}
docker build --quiet --tag "$image" "$here" > /dev/null
exec docker run --rm --init --user "$(id -u):$(id -g)" --env HOME=/tmp \
  --volume /etc/passwd:/etc/passwd:ro \
  --env NIMBLE_DESKTOP_SESSION="${NIMBLE_DESKTOP_SESSION:-kwin}" \
  --env NIMBLE_DESKTOP_TESTS_BINARY="$tree/src/nimble/src-tauri/target/debug/desktop-tests" \
  --volume "$tree:$tree" --workdir "$tree/src/nimble" "$image" node scripts/test-desktop.mjs "$@"
