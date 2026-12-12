#!/usr/bin/env bash
# Checks out the commit performance.yml compares HEAD with and installs its
# frontend dependencies: the commit before a merge to main, or where a branch
# left main.
# Usage: checkout_base.sh <new folder>
set -euo pipefail

base="$(git merge-base HEAD origin/main)"
if [ "$base" = "$(git rev-parse HEAD)" ]; then
  base="$(git rev-parse HEAD^)"
fi
echo "Comparing $(git rev-parse --short=10 HEAD) with $(git log -1 --format='%h %s' "$base")"
git worktree add --detach "$1" "$base"
cd "$1"
npm ci
