#!/usr/bin/env bash
# `make e2e-changed`: run only the e2e specs that cover the change
# (scripts/e2e-map.json). Unknown paths run every spec.
set -eu
cd "$(dirname "$0")/.."
eval "$(node scripts/changed.mjs "$@" --env)"
if [ "$ALL" = 1 ] || [ "$SPECSALL" = 1 ]; then
  echo "e2e-changed: running every spec (${REASON:-a shared file changed})"
  exec ./scripts/e2e.sh
fi
if [ -z "$SPECS" ]; then
  echo "e2e-changed: no e2e spec covers this change ($NFILES file(s)); nothing to run"
  exit 0
fi
echo "e2e-changed: $SPECS"
# shellcheck disable=SC2086
exec ./scripts/e2e.sh $SPECS
