#!/usr/bin/env bash
# `make check-fast`: the static gates (format, lint, types, UI and repo rules) on
# what the change touches (scripts/changed.mjs). No tests run here: the author
# runs the tests they touched, and `make check-all` runs every test once per
# batch on main (AGENTS.md 第五節). Unclear or build/config change = static gates
# on the whole repo.
#   scripts/check-fast.sh [--staged]    (the pre-commit hook passes --staged)
set -eu
cd "$(dirname "$0")/.."
eval "$(node scripts/changed.mjs "$@" --env)"

# the desktop shell (desktop/, its own cargo workspace) only when it changed
root="$PWD"
desktop() { if [ "$DESKTOP" = 1 ]; then make --no-print-directory -C "$root" desktop-check; fi; }

if [ "$ALL" = 1 ]; then
  echo "check-fast: static gates on the whole repo ($REASON)"
  make --no-print-directory check-static
  desktop
  exit 0
fi
echo "check-fast: $NFILES changed file(s); rust crates: ${CRATES:-none}; web files: ${WEBFILES:-none}"

# cheap whole-repo guards (milliseconds)
make --no-print-directory file-size
node scripts/check-i18n.mjs
node scripts/check-tests.mjs
node scripts/check-deps.mjs
node scripts/check-loop-core.mjs
node scripts/check-prompt-budget.mjs
node scripts/check-invariants.mjs
node scripts/check-tool-wrappers.mjs
node scripts/check-web-rules.mjs

if [ "$RUST" = 1 ]; then
  cargo fmt --all --check
  # shellcheck disable=SC2086
  cargo clippy $CRATES --all-targets --quiet -- -D warnings
fi

if [ "$WEB" = 1 ]; then
  cd web
  ../scripts/web-deps.sh
  npm run --silent typecheck
  # shellcheck disable=SC2086
  [ -z "$WEBFILES" ] || npm exec --no -- biome check --error-on-warnings --no-errors-on-unmatched $WEBFILES
  npm run --silent check-ui
fi
desktop
echo "check-fast: ok"
