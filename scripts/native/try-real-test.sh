#!/bin/bash
# Exercise the packaged Mac host against a copy. Never take over another try-real run.
set -eu
app="$PWD/target/desktop/release/bundle/macos/AnyBot.app"
[ ! -e target/try-real/pid ] || { echo "try-real already in use" >&2; exit 1; }
scripts/try-real.sh start --from "${1:?source folder required}" --bin "$app/Contents/MacOS/anybot-host"
trap 'scripts/try-real.sh stop' EXIT
node --input-type=module <<'JS'
import { tryRealCookie, tryRealUrl } from "./scripts/try-real-login.mjs";
const r = await fetch(tryRealUrl() + "/api/system/update", {headers:{cookie:await tryRealCookie()}});
if (!r.ok || (await r.json()).package !== "macos-pkg") throw Error("wrong package");
JS
scripts/try-real.sh stop
trap - EXIT
test ! -e target/try-real/pid
