#!/usr/bin/env bash
# `make coverage`: line coverage of every crate's src (cargo llvm-cov) and of
# web/src (vitest + @vitest/coverage-v8), then scripts/check-coverage.mjs
# fails under 95% or under the ratchet in scripts/coverage-floor.json.
#   scripts/coverage.sh            measure and check
#   scripts/coverage.sh --check    only check the last measurement in target/cov
set -eu
cd "$(dirname "$0")/.."
mkdir -p target/cov
if [ "${1:-}" != "--check" ]; then
  # not product code: the fake agent binaries, the gen-types dev tool, test helpers,
  # test modules in their own files, and the three screen files that only talk to
  # a real Wayland or X11 desktop or start a real Xvfb (使用者 12-04; checked by crates/screen/tests/real_screen.rs, run by hand)
  cargo llvm-cov --workspace --quiet --json --summary-only \
    --ignore-filename-regex '(/src/bin/fake_|/src/bin/gen_types\.rs$|/crates/screen/src/(wlr|wlr_shot|mac_shot|x11|desktop|xvfb_desk|portal|atspi)\.rs$|/crates/screen/src/(wlr|portal|x11|atspi)/|/crates/stream/src/encoder\.rs$|test_support|/tests\.rs$|_tests\.rs$|/tests/)' \
    --output-path target/cov/rust.json
  (cd web && npm exec --no -- vitest run --coverage --reporter=dot)
fi
node scripts/check-coverage.mjs "$@"
