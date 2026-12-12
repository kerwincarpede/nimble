#!/usr/bin/env bash
# Builds the two apps performance.yml compares a commit with: a release build
# for timing and a test build for screenshots.
# Usage: build_macos_base.sh <checkout> <output folder>
# Run npm ci in the checkout first. Set CARGO_TARGET_DIR to an absolute path.
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
checkout="$(cd "$1" && pwd)"
mkdir -p "$2"
output="$(cd "$2" && pwd)"

cd "$checkout/src/nimble"
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  npm run tauri -- build --no-bundle --target aarch64-apple-darwin
cp "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/nimble" "$output/nimble"

python3 "$scripts/prepare_macos_visual_base.py" "$checkout"
# The same targets as scripts/test-desktop.mjs, so both share dependencies.
cargo build --locked --manifest-path src-tauri/Cargo.toml --features desktop-tests \
  --bin nimble --example test-windows --test desktop
cp "$CARGO_TARGET_DIR/debug/nimble" "$output/nimble-visual"
