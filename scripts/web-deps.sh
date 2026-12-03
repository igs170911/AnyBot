#!/usr/bin/env bash
# Make sure web/node_modules matches package-lock.json before a web step.
# In a worktree node_modules is a symlink to the main repo's: `npm ci` there
# would wipe the main repo's packages for every lane, so it never runs; the
# step stops and says to install in the main repo instead.
set -euo pipefail
cd "$(dirname "$0")/../web"
[ node_modules/.package-lock.json -nt package-lock.json ] && exit 0
if [ -L node_modules ]; then
  echo "web/node_modules is shared with the main repo and older than package-lock.json." >&2
  echo "Run 'cd $(readlink -f node_modules)/.. && npm ci' in the main repo (do not run it here)." >&2
  exit 1
fi
npm ci
