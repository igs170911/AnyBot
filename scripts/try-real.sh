#!/usr/bin/env bash
# Try AnyBot on a copy of the real data: the live host's data folder
# (~/.local/share/anybot, read only) is copied into target/try-real/data, made
# harmless (no schedules fire, no cut-off turn goes on by itself, no
# workflow webhook, no phone push, no command keys or site logins, external MCP
# servers off, no backup into the person's folder, listens on 127.0.0.1 only),
# given a known password, and started on its own port. Model providers and
# their keys are kept (master.key is copied), so a real model can answer.
#   scripts/try-real.sh start [--port 7790] [--bin <anybot>] [--from <data dir>]
#   scripts/try-real.sh status
#   scripts/try-real.sh stop
# Log in: POST /api/auth/login {"password": <target/try-real/password>};
# from Playwright or node use scripts/try-real-login.mjs.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
dir=$root/target/try-real
data=$dir/data
pidf=$dir/pid
log=$dir/host.log

running() { [ -f "$pidf" ] && kill -0 "$(cat "$pidf")" 2>/dev/null; }

stop() {
  if ! running; then
    rm -f "$pidf"
    echo "try-real: not running"
    return 0
  fi
  pid=$(cat "$pidf")
  # only the AnyBot this script started: its command line names our data folder
  if [ "$(uname)" = Darwin ]; then
    cmd=$(ps -ww -p "$pid" -o command=) || return 1
  else
    cmd=$(tr '\0' ' ' <"/proc/$pid/cmdline") || return 1
    cmd=${cmd% }
  fi
  if [[ "$cmd" != *" --data $data" ]]; then
    echo "try-real: PID $pid is not the copy's AnyBot; not stopping it" >&2
    exit 1
  fi
  kill "$pid"
  for _ in $(seq 1 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  rm -f "$pidf"
  echo "try-real: stopped PID $pid"
}

status() {
  if running; then
    echo "try-real: running, PID $(cat "$pidf"), $(cat "$dir/url")"
  else
    echo "try-real: not running"
  fi
}

# The database: an online backup (consistent while the live host writes its
# WAL), then the changes that keep the copy from acting on the outside world.
copy_db() {
  python3 -I - "$1/anybot.db" "$data/anybot.db" "$2" <<'PY'
import json, sqlite3, sys, time
src_path, dst_path, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
src = sqlite3.connect(f"file:{src_path}?mode=ro", uri=True)
dst = sqlite3.connect(dst_path)
src.backup(dst)
src.close()
now = int(time.time() * 1000)
tables = {r[0] for r in dst.execute("SELECT name FROM sqlite_master WHERE type = 'table'")}
done = []
def run(table, sql, args=()):
    if table in tables:
        n = dst.execute(sql, args).rowcount
        done.append(f"{table}: {n}")
run("jobs", "UPDATE jobs SET paused_ms = ?, paused_why = 'try-real copy', next_ms = NULL WHERE paused_ms IS NULL", (now,))
run("flow_runs", "UPDATE flow_runs SET state = 'stopped', why = 'try-real copy', ended_ms = ? WHERE ended_ms IS NULL", (now,))
run("flow_hooks", "DELETE FROM flow_hooks")
run("push_subscriptions", "DELETE FROM push_subscriptions")
run("secrets", "DELETE FROM secrets WHERE kind IN ('command_key', 'login')")
run("mcp_servers", "UPDATE mcp_servers SET enabled = 0 WHERE enabled != 0")
# a turn the live host is in the middle of would go on by itself after a start
# (auto resume): close each open turn as stopped
if "events" in tables:
    open_turns = dst.execute(
        """SELECT s.bot_id, s.thread_id, s.turn_id FROM events s
           WHERE s.kind = 'turn.started' AND s.thread_id IS NOT NULL
             AND s.seq = (SELECT MAX(seq) FROM events x WHERE x.kind = 'turn.started' AND x.thread_id = s.thread_id)
             AND NOT EXISTS (SELECT 1 FROM events e WHERE e.thread_id = s.thread_id
                             AND e.kind = 'turn.ended' AND e.seq > s.seq)"""
    ).fetchall()
    body = json.dumps({"reason": "stopped", "note": "try-real copy"})
    for bot, thread, turn in open_turns:
        dst.execute(
            "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, kind, actor, body, v) VALUES (?, ?, ?, ?, 'turn.ended', 'bot', ?, 1)",
            (now, bot, thread, turn, body),
        )
    done.append(f"open turns closed: {len(open_turns)}")
settings = {"server.port": port, "server.bind": "127.0.0.1", "server.https": False}
for key, value in settings.items():
    dst.execute(
        "INSERT INTO settings (scope, owner, key, value_json, updated_ms) VALUES ('system', '', ?, ?, ?) "
        "ON CONFLICT (scope, owner, key) DO UPDATE SET value_json = excluded.value_json, updated_ms = excluded.updated_ms",
        (key, json.dumps(value), now),
    )
dst.execute("DELETE FROM settings WHERE scope = 'system' AND key IN ('backup.dir', 'backup.auto')")
dst.execute("INSERT INTO settings (scope, owner, key, value_json, updated_ms) VALUES ('system', '', 'backup.auto', 'false', ?)", (now,))
dst.commit()
dst.close()
print("try-real: made the copy harmless (" + ", ".join(done) + ")")
PY
}

start() {
  port=7790
  bin=$root/target/release/anybot
  from=$HOME/.local/share/anybot
  while [ $# -gt 0 ]; do
    case $1 in
      --port) port=$2; shift 2 ;;
      --bin) bin=$2; shift 2 ;;
      --from) from=$2; shift 2 ;;
      *) echo "try-real: unknown option $1" >&2; exit 2 ;;
    esac
  done
  if running; then status; exit 0; fi
  [ -x "$bin" ] || { echo "try-real: $bin is missing; build it with 'make release' (or pass --bin <anybot>)" >&2; exit 1; }
  [ -f "$from/anybot.db" ] || { echo "try-real: no AnyBot data in $from" >&2; exit 1; }
  [ "$port" != 7700 ] || { echo "try-real: 7700 is the live host's port; pick another" >&2; exit 1; }
  if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$port/"; then
    echo "try-real: port $port is already in use" >&2
    exit 1
  fi

  mkdir -p "$dir"
  rm -rf "$data"
  mkdir -p "$data"
  # files: everything but the database (copied below), the lock, the logs, the
  # backups, and the browser profiles (the person's site logins stay out)
  rsync -a --exclude '/anybot.db' --exclude '/anybot.db-*' --exclude '/anybot.lock' \
    --exclude '/backups/' --exclude '/logs/' --exclude '/browser/' --exclude '/install.log' \
    "$from/" "$data/"
  copy_db "$from" "$port"

  if [ ! -s "$dir/password" ]; then
    (umask 077; od -An -N12 -tx1 /dev/urandom | tr -d ' \n' >"$dir/password")
  fi
  chmod 600 "$dir/password"
  pw=$(cat "$dir/password")
  printf '%s\n%s\n' "$pw" "$pw" | "$bin" reset-password --data "$data" >/dev/null 2>"$dir/reset.log" ||
    { echo "try-real: reset-password failed:" >&2; cat "$dir/reset.log" >&2; exit 1; }

  "$bin" --data "$data" >"$log" 2>&1 &
  echo $! >"$pidf"
  url=http://127.0.0.1:$port
  for _ in $(seq 1 300); do
    if [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "$url/api/auth/state")" = 200 ]; then
      echo "$url" >"$dir/url"
      echo "try-real: running, PID $(cat "$pidf"), $url"
      echo "try-real: password in $dir/password; log in $log"
      return 0
    fi
    running || { echo "try-real: AnyBot exited; last lines of $log:" >&2; tail -20 "$log" >&2; rm -f "$pidf"; exit 1; }
    sleep 0.2
  done
  echo "try-real: no answer on $url after 60 s; see $log (still running as PID $(cat "$pidf"))" >&2
  exit 1
}

case ${1:-} in
  start) shift; start "$@" ;;
  stop) stop ;;
  status) status ;;
  *) echo "usage: scripts/try-real.sh start [--port 7790] [--bin <anybot>] [--from <data dir>] | status | stop" >&2; exit 2 ;;
esac
