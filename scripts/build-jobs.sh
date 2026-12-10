#!/usr/bin/env bash
# `scripts/build-jobs.sh` — cargo jobs tuned for THIS machine (the fastest plan):
#   jobs = min(nproc, cgroup cpu quota, floor(RAM GiB / 1.5), 32)
# Why each limit:
#   nproc           baseline parallel units (cargo's own default)
#   cgroup quota    containers/VMs report the host's cores but only get a
#                   quota; oversubscribing gets throttled and is slower
#   RAM / 1.5       each rustc unit takes ~1-2 GB; more jobs than RAM allows
#                   starts swapping, which is far slower than fewer jobs
#   cap 32          beyond 32 the lock/link tail gains nothing, adds contention
# Usage:
#   scripts/build-jobs.sh            # print the number
#   scripts/build-jobs.sh --json     # {nproc, quota, mem_gib, jobs, reason}
#   scripts/build-jobs.sh --eval     # "CARGO_BUILD_JOBS=N" for `eval`
#   scripts/build-jobs.sh --help
set -euo pipefail

nproc=$(nproc)

# cgroup v2 "quota period" (cpu.max), cgroup v1 fallback (cfs_quota_us/cfs_period_us)
quota=""
if [ -r /sys/fs/cgroup/cpu.max ]; then
  read -r q p < /sys/fs/cgroup/cpu.max
  [ "$q" = max ] || quota=$(( q / p ))
elif [ -r /sys/fs/cgroup/cpu/cpu.cfs_quota_us ] && [ -r /sys/fs/cgroup/cpu/cpu.cfs_period_us ]; then
  q=$(cat /sys/fs/cgroup/cpu/cpu.cfs_quota_us)
  p=$(cat /sys/fs/cgroup/cpu/cpu.cfs_period_us)
  [ "$q" = -1 ] || quota=$(( q / p ))
fi

mem_gib=$(awk '/MemTotal/ { printf "%d", int($2 / 1024 / 1024) }' /proc/meminfo)
mem_jobs=$(( mem_gib * 2 / 3 )) # floor(mem_gib / 1.5)

jobs=$nproc
reason=nproc
if [ -n "$quota" ] && [ "$quota" -lt "$jobs" ]; then
  jobs=$quota
  reason=cgroup-quota
fi
if [ "$mem_jobs" -lt "$jobs" ]; then
  jobs=$mem_jobs
  reason=ram
fi
if [ "$jobs" -gt 32 ]; then
  jobs=32
  reason=cap
fi
[ "$jobs" -ge 1 ] || jobs=1

case "${1:-}" in
  --json)
    printf '{ "nproc": %d, "quota": %s, "mem_gib": %d, "jobs": %d, "reason": "%s" }\n' \
      "$nproc" "${quota:-null}" "$mem_gib" "$jobs" "$reason"
    ;;
  --eval) printf 'CARGO_BUILD_JOBS=%d\n' "$jobs" ;;
  --help)
    sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
    ;;
  "") printf '%d\n' "$jobs" ;;
  *) echo "unknown flag: $1 (see --help)" >&2; exit 2 ;;
esac
