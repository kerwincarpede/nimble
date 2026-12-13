#!/usr/bin/env bash
# Checks out the commit main.yml compares HEAD with and installs its frontend
# dependencies: the given commit (the last release, or where a branch left
# main), or else where HEAD left main, or the commit before it on main.
# Usage: checkout_base.sh <new folder> [<commit>]
set -euo pipefail

base="${2:-}"
if [ -z "$base" ]; then
  base="$(git merge-base HEAD origin/main)"
  if [ "$base" = "$(git rev-parse HEAD)" ]; then
    base="$(git rev-parse HEAD^)"
  fi
fi
echo "Comparing $(git rev-parse --short=10 HEAD) with $(git log -1 --format='%h %s' "$base")"
git worktree add --detach "$1" "$base"
cd "$1"
npm ci
