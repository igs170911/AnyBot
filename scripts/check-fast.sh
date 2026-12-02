#!/usr/bin/env bash
# `make check-fast`: run only what the change touches (scripts/changed.mjs).
# Anything it cannot tell, or a build/config/scripts change, runs everything.
#   scripts/check-fast.sh [--staged]    (the pre-commit hook passes --staged)
set -eu
cd "$(dirname "$0")/.."
eval "$(node scripts/changed.mjs "$@" --env)"

if [ "$ALL" = 1 ]; then
  echo "check-fast: running everything ($REASON)"
  exec make --no-print-directory check-full
fi
echo "check-fast: $NFILES changed file(s); rust crates: ${CRATES:-none}; web files: ${WEBFILES:-none}"

# cheap whole-repo guards (milliseconds)
make --no-print-directory file-size
node scripts/check-i18n.mjs
node scripts/check-tests.mjs
node scripts/check-deps.mjs

if [ "$RUST" = 1 ]; then
  cargo fmt --all --check
  # shellcheck disable=SC2086
  cargo clippy $CRATES --all-targets --quiet -- -D warnings
  # shellcheck disable=SC2086
  cargo test $CRATES --quiet
fi

if [ "$WEB" = 1 ]; then
  cd web
  { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; }
  npm run --silent typecheck
  # shellcheck disable=SC2086
  [ -z "$WEBFILES" ] || npm exec --no -- biome check --error-on-warnings --no-errors-on-unmatched $WEBFILES
  npm run --silent tokens
  # shellcheck disable=SC2086
  [ -z "$WEBFILES" ] || npm exec --no -- vitest related --run --passWithNoTests $WEBFILES
fi
echo "check-fast: ok"
