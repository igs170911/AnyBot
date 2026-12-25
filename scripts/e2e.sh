#!/usr/bin/env bash
# Build, start the server on a free port with a throwaway data dir, run the
# browser specs, and stop the server (by PID) however the run ends.
set -u
cd "$(dirname "$0")/.."
root=$PWD
# One e2e at a time on this computer, across every worktree: the lock file sits
# in the main checkout's target/ (git's common dir is shared by all worktrees).
lockdir=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)/target
mkdir -p "$lockdir"
exec 9>"$lockdir/e2e.lock"
if ! flock -n 9; then
  echo "e2e: another e2e is running on this computer; waiting for it"
  flock 9
fi
data=$root/target/e2e-data
log=$root/target/e2e-server.log

(cd web && ../scripts/web-deps.sh && npm run build) || exit 1
# the fake screen is only here: a data folder that has a `fake-screen` file gets it (screen-live.spec.ts); a release build has no such code
cargo build -p anybot-app --features fake-screen || exit 1
cargo build -p anybot-provider --bin fake_acp_agent || exit 1

rm -rf "$data" "$root/target/screens"
mkdir -p "$data" "$root/target/screens"
# A master key file in the throwaway data dir, so the run never touches the
# real OS keyring (the server uses master.key when it exists).
(umask 077; od -An -N32 -tx1 /dev/urandom | tr -d ' \n' >"$data/master.key")
# the memory embedding model (#137, ~95 MB) is kept between runs instead of downloading it every time;
# (the server reuses a model file whose size matches the pinned one, and downloads it with a sha256 check otherwise)
models=$root/target/e2e-models
[ -d "$models" ] && cp -r "$models" "$data/models"
# `gh` is a stand-in: no test opens a pull request on the real GitHub (code-pull.spec.ts)
rm -rf "$root/target/e2e-gh"
PATH=$root/web/e2e/bin:$PATH "$root/target/debug/anybot" --data "$data" >"$log" 2>&1 &
pid=$!
# on exit: stop the server, then sweep test leftovers older than a day
trap 'kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; [ -d "$data/models" ] && rm -rf "$models" && cp -r "$data/models" "$models"; "$root/scripts/clean-scratch.sh"' EXIT

url=
for _ in $(seq 1 100); do
  url=$(sed -n 's/.*url \(http:\/\/[^ ]*\).*/\1/p' "$log" | head -1)
  [ -n "$url" ] && break
  kill -0 "$pid" 2>/dev/null || { cat "$log"; exit 1; }
  sleep 0.1
done
[ -n "$url" ] || { echo "server did not start"; cat "$log"; exit 1; }
url=${url/0.0.0.0/127.0.0.1}
echo "server pid $pid at $url"

cd web && E2E_URL=$url npm exec --no -- playwright test "$@"
