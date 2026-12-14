#!/bin/sh
# Check the shell fragments that actually ship, including those inside heredocs.
set -eu
for f in scripts/native/*.sh scripts/native/mac/*; do sh -n "$f"; done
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
  sed -n '/^<?xml/,/^<\/dict>/p' scripts/native/mac/postinstall | plutil -lint -
  if sh scripts/native/mac/preinstall package path /Volumes/Other; then exit 1; fi
fi
echo "Installer script checks passed"
