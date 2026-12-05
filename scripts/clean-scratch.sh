#!/usr/bin/env bash
# Remove test leftovers older than a day under this checkout's target/:
# Rust test scratch folders (target/*-tests/*, target/test-tmp, target/tmp/*) and
# the throwaway e2e server data (target/e2e-*/, not e2e-results). A test removes
# its own folders when it ends (anybot_store::scratch); this sweeps what a killed
# run left. Also says when target/debug/incremental has grown past 20 GB.
# Run by `make check-all` and scripts/e2e.sh at the end; safe to run any time.
set -u
cd "$(dirname "$0")/.."
t=target
[ -d "$t" ] || exit 0
day=1440 # minutes

n=$(
  {
    find "$t" -mindepth 2 -maxdepth 2 -path "$t/*-tests/*" -mmin +$day -print
    find "$t/tmp" -mindepth 1 -maxdepth 1 -mmin +$day -print 2>/dev/null
    find "$t" -mindepth 1 -maxdepth 1 \( -name 'test-tmp' -o -name 'e2e-*' \) \
      -type d ! -name 'e2e-results' -mmin +$day -print
  } | while IFS= read -r p; do rm -rf -- "$p" && echo "$p"; done | wc -l
)
[ "$n" -gt 0 ] && echo "clean-scratch: removed $n test leftovers older than a day"

inc=$t/debug/incremental
if [ -d "$inc" ]; then
  gb=$(( $(du -sk "$inc" | cut -f1) / 1024 / 1024 ))
  if [ "$gb" -ge 20 ]; then
    echo "clean-scratch: $inc is ${gb} GB; to free it: rm -rf $inc (the next build is slower once)"
  fi
fi
exit 0
