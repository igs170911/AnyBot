#!/bin/sh
# Check the shell fragments that actually ship, including those inside heredocs.
set -eu
for f in scripts/native/*.sh scripts/native/*-cli scripts/native/anybot-run scripts/native/mac/*; do sh -n "$f"; done
for tag in SCRIPT CLI; do
  for source in scripts/native/deb.sh scripts/native/mac.sh; do
    awk -v tag="$tag" '
      $0 == tag { if (close("sh -n") != 0) exit 1; inside=0; next }
      inside { print | "sh -n" }
      index($0, "<<" sprintf("%c",39) tag sprintf("%c",39)) { inside=1 }
      END { if (inside) exit 1 }
    ' "$source"
  done
done
if [ "$(uname)" = Darwin ]; then
  mkdir -p target/native
  agent=$(mktemp "$PWD/target/native/agent.XXXXXX")
  trap 'rm -f "$agent"' EXIT
  host=/Applications/AnyBot.app/Contents/MacOS/anybot-host
  hand="$PWD/target/native/hand & data"
  label=com.anybot.desktop.hand
  sed -n '/^write_agent() {/,/^}/p' scripts/native/mac-cli >target/native/agent-test.sh
  . ./target/native/agent-test.sh
  write_agent
  plutil -lint "$agent"
  test "$(plutil -extract ProgramArguments.1 raw "$agent")" = join
  test "$(plutil -extract ProgramArguments.3 raw "$agent")" = "$hand"
  sed -n '/^<?xml/,/^<\/dict>/p' scripts/native/mac/postinstall | plutil -lint -
  if sh scripts/native/mac/preinstall package path /Volumes/Other; then exit 1; fi
fi
echo "Installer script checks passed"
