#!/usr/bin/env bash
# Runs the tests that use this machine's real desktop (and, for some, a real model), one at a time:
# tells the person first (notify-send), then holds the machine-wide desktop lock for the whole run.
# Usage: scripts/real-desktop.sh [cargo test arguments after --]   (default: all of computer_eval, ignored ones too, except the paid_ ones)
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
notify-send "AnyBot real desktop test" "Starting: it will move the mouse and type for a few minutes. Please do not touch the mouse." || true
if [ "$#" -eq 0 ]; then set -- --include-ignored --skip paid_ --test-threads=1; fi
exec flock target/real-desktop.lock cargo test -p anybot-screen --test computer_eval -- "$@" --nocapture
