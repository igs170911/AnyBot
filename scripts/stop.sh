#!/usr/bin/env bash
# Stop the anybot this checkout started with `make run` (or a stray debug run).
# Finds them by the executable path under this checkout's target/, never by
# name, so the old AnyBot and anything in Docker are left alone. Left running:
# test servers (their data dir is e2e-data, or a test's own data dir) and the
# worktrees under target/wt/ (other lanes' builds and tests). `all` stops those
# test servers too; `-n` only lists.
set -u
cd "$(dirname "$0")/.."
target=$PWD/target/

pids=()
for exe in /proc/[0-9]*/exe; do
  path=$(readlink "$exe" 2>/dev/null) || continue
  case $path in "$target"*) ;; *) continue ;; esac
  case $path in "$target"wt/*) continue ;; esac
  pid=${exe#/proc/}; pid=${pid%/exe}
  [ "$pid" = "$$" ] && continue
  cmd=$(tr '\0' ' ' <"/proc/$pid/cmdline" 2>/dev/null)
  if [ "${1:-}" != "all" ]; then
    case $cmd in *e2e-data*|*/target/e2e-*|*/tmp/*) continue ;; esac
    case $path in */fake_*) continue ;; esac
  fi
  echo "$pid $(tr '\0' ' ' <"/proc/$pid/cmdline")"
  pids+=("$pid")
done

[ ${#pids[@]} -eq 0 ] && { echo "沒有在跑的服務"; exit 0; }
[ "${1:-}" = "-n" ] && exit 0

kill "${pids[@]}" 2>/dev/null
for _ in $(seq 1 50); do
  alive=()
  for p in "${pids[@]}"; do kill -0 "$p" 2>/dev/null && alive+=("$p"); done
  [ ${#alive[@]} -eq 0 ] && { echo "已停止 ${#pids[@]} 個"; exit 0; }
  sleep 0.1
done
echo "5 秒內沒停，強制結束：${alive[*]}"
kill -9 "${alive[@]}" 2>/dev/null
