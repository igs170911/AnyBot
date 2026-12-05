#!/usr/bin/env bash
# The tests that cost money (#585, user 12-05: not in the regular checks, run only when the person asks):
# Grok (xAI) for pictures, the real external agents (claude, codex, gemini) on the person's subscription,
# and the real desktop driven by Grok. Usage: scripts/paid-tests.sh [rust|acp|desktop|e2e]... (default: all)
set -uo pipefail
cd "$(dirname "$0")/.."
parts=("$@"); [ "${#parts[@]}" -eq 0 ] && parts=(rust acp desktop e2e)
fail=0
for p in "${parts[@]}"; do
  case "$p" in
    rust) cargo test --workspace -- --ignored '::paid_xai_' --test-threads=1 || fail=1 ;;
    acp) cargo test -p anybot-provider --test real_acp -- --ignored paid_acp_ --test-threads=1 || fail=1 ;;
    desktop) ./scripts/real-desktop.sh --ignored paid_desktop_ --test-threads=1 || fail=1 ;;
    e2e) E2E_PAID=1 ./scripts/e2e.sh upload.spec.ts || fail=1 ;;
    *) echo "unknown part: $p (rust|acp|desktop|e2e)"; exit 2 ;;
  esac
done
exit "$fail"
