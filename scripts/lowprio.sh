#!/usr/bin/env bash
# Lowers process <pid> (the make that runs a long check) to the lowest CPU and, where ionice exists, disk
# priority, so everything it starts goes on behind this computer's other work (the person's host).
# Makefile calls it for check, check-full, check-all and coverage; it never fails and prints nothing.
pid="${1:-}"
[ -n "$pid" ] || exit 0
renice -n 19 -p "$pid" >/dev/null 2>&1 || true
if command -v ionice >/dev/null 2>&1; then ionice -c3 -p "$pid" >/dev/null 2>&1 || true; fi
exit 0
