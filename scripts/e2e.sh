#!/usr/bin/env bash
# Build, start the server on a free port with a throwaway data dir, run the
# browser specs, and stop the server (by PID) however the run ends.
set -u
cd "$(dirname "$0")/.."
root=$PWD
data=$root/target/e2e-data
log=$root/target/e2e-server.log

(cd web && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; } && npm run build) || exit 1
cargo build -p anybot-app || exit 1
cargo build -p anybot-provider --bin fake_acp_agent || exit 1

rm -rf "$data" "$root/target/screens"
mkdir -p "$data" "$root/target/screens"
# A master key file in the throwaway data dir, so the run never touches the
# real OS keyring (the server uses master.key when it exists).
(umask 077; od -An -N32 -tx1 /dev/urandom | tr -d ' \n' >"$data/master.key")
"$root/target/debug/anybot" --data "$data" >"$log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null' EXIT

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

cd web && E2E_URL=$url npx playwright test "$@"
