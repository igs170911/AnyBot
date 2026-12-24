#!/bin/sh
# Remove AnyBot from this Mac so it can be built and installed again from scratch:
#   - stops AnyBot (the app and the host it started), by process id
#   - removes "AnyBot.app" (and a leftover "AnyBot.app") from /Applications and ~/Applications
#   - takes back its permissions (Accessibility, Screen Recording, …): macOS asks again on the next start
#   - forgets the app's own settings (which host it opens, its language), so it asks again
# Kept: the build output in target/ (the next `make desktop` is quick), and your Bots and chats in
# ~/Library/Application Support/AnyBot2.
set -eu

BUNDLE_ID=com.anybot.desktop

# the processes of AnyBot: the installed app, or the app as built in target/, and what its host started from
# its data folder (the Bot's browser, the screen driver); never the old AnyBot.app
ours() {
  ps -axo pid=,command= | awk '$2 != "awk" &&
    (index($0, "/AnyBot.app/Contents/MacOS/") || index($0, "/AnyBot.app/Contents/MacOS/") || index($0, "/bundle/macos/AnyBot.app/Contents/MacOS/") ||
    index($0, "/Application Support/AnyBot2/")) { print $1 }'
}

pids=$(ours)
if [ -n "$pids" ]; then
  echo "== stopping AnyBot (pids: $(echo $pids))"
  # shellcheck disable=SC2086
  kill $pids 2>/dev/null || true
  n=0
  while [ -n "$(ours)" ] && [ $n -lt 10 ]; do
    sleep 0.5
    n=$((n + 1))
  done
  left=$(ours)
  # shellcheck disable=SC2086
  [ -z "$left" ] || kill -9 $left 2>/dev/null || true
fi

echo "== removing the app"
# an app put in by the installer package belongs to root, and has a command beside it
rm -rf "/Applications/AnyBot.app" "$HOME/Applications/AnyBot.app" 2>/dev/null ||
  sudo rm -rf "/Applications/AnyBot.app"
if grep -qxF '# AnyBot Desktop launcher' /usr/local/bin/anybot 2>/dev/null; then sudo rm -f /usr/local/bin/anybot; fi

echo "== taking back its permissions"
tccutil reset All "$BUNDLE_ID" >/dev/null 2>&1 || echo "   (macOS kept some: remove AnyBot by hand in System Settings > Privacy & Security)"

echo "== forgetting the app's settings"
rm -rf "$HOME/Library/Application Support/$BUNDLE_ID" "$HOME/Library/Caches/$BUNDLE_ID" \
  "$HOME/Library/WebKit/$BUNDLE_ID" "$HOME/Library/Saved Application State/$BUNDLE_ID.savedState"

echo "AnyBot removed. Kept: target/ (build again with: make desktop) and your Bots and chats in"
echo "~/Library/Application Support/AnyBot2."
