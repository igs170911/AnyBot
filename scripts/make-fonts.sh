#!/usr/bin/env bash
# Rebuilds web/public/fonts/gensen/ (woff2 slices + gensen.css + OFL.txt).
# Needs the three source OTFs of GenSenRounded2 TW v2.100 (ButTaiwan/gensen-font,
# SIL OFL 1.1) in one folder, and the zip they came in for the license text:
#   scripts/make-fonts.sh <folder-with-otfs> <gensen-tw.zip>
# fonttools is pinned and fetched by uv; the word-frequency list (jieba, pinned
# commit) is downloaded into target/fonts/ once. Takes a few minutes.
set -eu
cd "$(dirname "$0")/.."
src=${1:?folder with GenSenRounded2TW-R.otf, -M.otf, -B.otf}
zip=${2:?gensen-tw.zip (for the license text)}
freq=target/fonts/dict.txt.big
mkdir -p target/fonts
[ -f "$freq" ] || curl -sSL -o "$freq" \
  https://raw.githubusercontent.com/fxsjy/jieba/67fa2e36e72f69d9134b8a1037b83fbb070b9775/extra_dict/dict.txt.big
echo "b16011275c42955ccd81fc1adecc93a59dbb7926af69d93fc95d4943d40f6aad  $freq" | sha256sum -c -
out=web/public/fonts/gensen
rm -rf "$out"
# fonttools 4.69.1 and brotli 1.2.1 (woff2 writer): the newest releases at the time of writing
uv run --no-project --with 'fonttools==4.69.1' --with 'brotli==1.2.1' \
  python -I scripts/make_fonts.py "$src" "$freq" "$out"
unzip -p "$zip" '*SIL_Open_Font_License_1.1.txt' >"$out/OFL.txt"
du -sh "$out"
