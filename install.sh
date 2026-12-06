#!/bin/sh
# AnyBot one-step install (FR-set-31): AnyBot and what it needs on this computer.
#
#   sh install.sh                 asks (with a terminal) or picks: app with a desktop, hands without
#   sh install.sh app             this computer uses AnyBot itself
#   sh install.sh hands <host> <code>   this computer works for another AnyBot (`anybot join`)
#   sh install.sh needs           only what AnyBot needs (browser, LibreOffice, fonts, Python…)
#   sh install.sh --print         installs nothing: this computer as JSON (for programs)
#
# For programs, no questions: --yes. Other options:
#   --bin <file>      the anybot program to install (otherwise built from this source folder)
#   --from <address>  get the program from a release source: <address>/latest.json, the same
#                     release list AnyBot updates itself from (#138); its SHA-256 is checked
#   --data <dir>      AnyBot's data folder (the install log goes there)
#   --dry-run         only show what would be done
#   --sudo sudo|pkexec|none   how to get the rights for system packages (none: print the command)
#   --skip-packages   leave system packages alone
#   --desktop yes|no  whether this computer has a desktop (found by itself otherwise)
#
# What is installed: missing system packages with this computer's package manager (apt-get, dnf,
# pacman, zypper, apk, brew), listed first, one password; Python packages for skills in
# ~/AnyBot/.tools/python (no password). What is there is left alone, so it can be run again.
# No setting file of yours is changed. Every step goes to <data>/install.log (NFR-set-6).
set -eu

MODE=
HOST=
CODE=
BIN=
FROM=
tmp=
DATA=
YES=0
DRY=0
SUDO_MODE=auto
LOG=
DESKTOP_SET=
SKIP=0
R=
here=$(cd "$(dirname "$0")" 2>/dev/null && pwd || true)

usage() { sed -n '2,23p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//'; }
die() { printf 'anybot install: %s\n' "$1" >&2; log "failed: $1"; exit 1; }

while [ $# -gt 0 ]; do
  case $1 in
    app|hands|needs) [ -z "$MODE" ] || die "one mode only"; MODE=$1 ;;
    --print|print) MODE=print ;;
    --bin) BIN=${2:?--bin needs a file}; shift ;;
    --from) FROM=${2:?--from needs an address}; shift ;;
    --data) DATA=${2:?--data needs a folder}; shift ;;
    --yes|-y) YES=1 ;;
    --dry-run) DRY=1 ;;
    --sudo) SUDO_MODE=${2:?--sudo needs sudo, pkexec or none}; shift ;;
    --skip-packages) SKIP=1 ;;
    --desktop) DESKTOP_SET=${2:?--desktop needs yes or no}; shift ;;
    # for the tests: system paths are looked for under this folder
    --root) R=${2:?--root needs a folder}; shift ;;
    -h|--help|help) usage; exit 0 ;;
    -*) printf 'unknown option: %s\n' "$1" >&2; exit 2 ;;
    *)
      if [ "$MODE" = hands ] && [ -z "$HOST" ]; then HOST=$1
      elif [ "$MODE" = hands ] && [ -z "$CODE" ]; then CODE=$1
      else printf 'unexpected: %s\n' "$1" >&2; exit 2; fi ;;
  esac
  shift
done
case $SUDO_MODE in auto|sudo|pkexec|none) ;; *) printf 'unknown --sudo: %s\n' "$SUDO_MODE" >&2; exit 2 ;; esac

# ---------- this computer ----------
case $(uname -s 2>/dev/null || echo unknown) in
  Linux) OS=linux ;;
  Darwin) OS=macos ;;
  *) printf 'this script is for Linux and macOS\n' >&2; exit 1 ;;
esac
ARCH=$(uname -m 2>/dev/null || echo unknown)
DESKTOP=0
[ "$OS" = macos ] && DESKTOP=1
[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && DESKTOP=1
# a desktop running, as AnyBot itself tells it: an X socket or a Wayland one
[ -n "$(ls "$R/tmp/.X11-unix" 2>/dev/null)" ] && DESKTOP=1
for w in "$R"/run/user/*/wayland-*; do [ -e "$w" ] && DESKTOP=1; done
case $DESKTOP_SET in yes) DESKTOP=1 ;; no) DESKTOP=0 ;; esac
if [ -z "$DATA" ]; then
  # a Mac's disk ignores case: "anybot" is the old AnyBot's own folder, so AnyBot2 (unless this
  # AnyBot already keeps its database there)
  if [ "$OS" = macos ]; then
    DATA="$HOME/Library/Application Support/AnyBot2"
    if [ ! -e "$DATA" ] && [ -f "$HOME/Library/Application Support/anybot/anybot.db" ]; then
      DATA="$HOME/Library/Application Support/anybot"
    fi
  else DATA="${XDG_DATA_HOME:-$HOME/.local/share}/anybot"; fi
fi
LOG="$DATA/install.log"
INTERACTIVE=0
if [ "$YES" = 0 ] && [ -r /dev/tty ] && [ -w /dev/tty ] && (exec </dev/tty) 2>/dev/null; then INTERACTIVE=1; fi

log() {
  [ "$DRY" = 1 ] && return 0
  mkdir -p "$DATA" 2>/dev/null || return 0
  printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S' 2>/dev/null)" "$*" >>"$LOG" 2>/dev/null || true
}
say() { printf '%s\n' "$*"; log "$*"; }
# run <command…>: do it (and log it), or only show it with --dry-run
run() {
  if [ "$DRY" = 1 ]; then printf 'would run: %s\n' "$*"; return 0; fi
  log "run: $*"
  "$@"
}
# the first program called $1 in the usual folders (no PATH: the same places AnyBot itself looks)
tool() {
  for d in /usr/bin /usr/local/bin /bin /usr/sbin /sbin /opt/homebrew/bin; do
    [ -x "$R$d/$1" ] && { printf '%s\n' "$R$d/$1"; return 0; }
  done
  return 1
}

# ---------- how a need is found ----------
have_program() {
  for p in "$@"; do [ -f "$p" ] && [ -x "$p" ] && return 0; done
  return 1
}
have_font() {
  words=$1; shift
  for d in "$@"; do
    [ -d "$d" ] || continue
    for w in $words; do
      [ -n "$(find "$d" -maxdepth 5 -name "*$w*" 2>/dev/null | head -n 1)" ] && return 0
    done
  done
  return 1
}
PYTHON=
have_python() {
  for p in "$@"; do
    [ -x "$p" ] || continue
    if "$p" -c "import ensurepip, sys; sys.exit(0 if sys.version_info[:2] >= ($PY_MIN_MAJOR, $PY_MIN_MINOR) else 1)" >/dev/null 2>&1; then
      PYTHON=$p; return 0
    fi
  done
  return 1
}
have_python_libs() {
  for m in $PY_MODULES; do [ -d "$HOME/$PY_DIR/lib/$m" ] || return 1; done
  return 0
}

# >>> needs: made by `make gen-types` from crates/core/src/needs.rs; do not edit
NEEDS='browser libreoffice cjk_font atspi python python_libs screen_driver'
PY_DIR='AnyBot/.tools/python'
PY_MODULES='pypdf pdfplumber openpyxl docx pptx'
PIP_PACKAGES='pypdf pdfplumber openpyxl python-docx python-pptx'
PY_MIN_MAJOR=3
PY_MIN_MINOR=9
# need_applies <id> <os> <desktop 0|1>
need_applies() {
  case $1 in
    browser) case $2 in linux|macos) return 0 ;; esac ;;
    libreoffice) case $2 in linux|macos) return 0 ;; esac ;;
    cjk_font) case $2 in linux) return 0 ;; esac ;;
    atspi) case $2 in linux) [ "$3" = 1 ] && return 0 ;; esac ;;
    python) case $2 in linux|macos) return 0 ;; esac ;;
    python_libs) case $2 in linux|macos) return 0 ;; esac ;;
    screen_driver) case $2 in linux|macos) [ "$3" = 1 ] && return 0 ;; esac ;;
  esac
  return 1
}
# need_have <id>: whether it is here
need_have() {
  case $1 in
    browser) have_program "$R/usr/bin/chromium" "$R/usr/local/bin/chromium" "$R/bin/chromium" "$R/snap/bin/chromium" "$R/opt/homebrew/bin/chromium" "$R/opt/google/chrome/chromium" "$R/opt/microsoft/msedge/chromium" "$R/opt/brave.com/brave/chromium" "$R/opt/vivaldi/chromium" "$R/var/lib/flatpak/exports/bin/chromium" "$HOME/.local/share/flatpak/exports/bin/chromium" "$HOME/.local/bin/chromium" "$R/usr/bin/chromium-browser" "$R/usr/local/bin/chromium-browser" "$R/bin/chromium-browser" "$R/snap/bin/chromium-browser" "$R/opt/homebrew/bin/chromium-browser" "$R/opt/google/chrome/chromium-browser" "$R/opt/microsoft/msedge/chromium-browser" "$R/opt/brave.com/brave/chromium-browser" "$R/opt/vivaldi/chromium-browser" "$R/var/lib/flatpak/exports/bin/chromium-browser" "$HOME/.local/share/flatpak/exports/bin/chromium-browser" "$HOME/.local/bin/chromium-browser" "$R/usr/bin/google-chrome" "$R/usr/local/bin/google-chrome" "$R/bin/google-chrome" "$R/snap/bin/google-chrome" "$R/opt/homebrew/bin/google-chrome" "$R/opt/google/chrome/google-chrome" "$R/opt/microsoft/msedge/google-chrome" "$R/opt/brave.com/brave/google-chrome" "$R/opt/vivaldi/google-chrome" "$R/var/lib/flatpak/exports/bin/google-chrome" "$HOME/.local/share/flatpak/exports/bin/google-chrome" "$HOME/.local/bin/google-chrome" "$R/usr/bin/google-chrome-stable" "$R/usr/local/bin/google-chrome-stable" "$R/bin/google-chrome-stable" "$R/snap/bin/google-chrome-stable" "$R/opt/homebrew/bin/google-chrome-stable" "$R/opt/google/chrome/google-chrome-stable" "$R/opt/microsoft/msedge/google-chrome-stable" "$R/opt/brave.com/brave/google-chrome-stable" "$R/opt/vivaldi/google-chrome-stable" "$R/var/lib/flatpak/exports/bin/google-chrome-stable" "$HOME/.local/share/flatpak/exports/bin/google-chrome-stable" "$HOME/.local/bin/google-chrome-stable" "$R/usr/bin/chrome" "$R/usr/local/bin/chrome" "$R/bin/chrome" "$R/snap/bin/chrome" "$R/opt/homebrew/bin/chrome" "$R/opt/google/chrome/chrome" "$R/opt/microsoft/msedge/chrome" "$R/opt/brave.com/brave/chrome" "$R/opt/vivaldi/chrome" "$R/var/lib/flatpak/exports/bin/chrome" "$HOME/.local/share/flatpak/exports/bin/chrome" "$HOME/.local/bin/chrome" "$R/usr/bin/microsoft-edge" "$R/usr/local/bin/microsoft-edge" "$R/bin/microsoft-edge" "$R/snap/bin/microsoft-edge" "$R/opt/homebrew/bin/microsoft-edge" "$R/opt/google/chrome/microsoft-edge" "$R/opt/microsoft/msedge/microsoft-edge" "$R/opt/brave.com/brave/microsoft-edge" "$R/opt/vivaldi/microsoft-edge" "$R/var/lib/flatpak/exports/bin/microsoft-edge" "$HOME/.local/share/flatpak/exports/bin/microsoft-edge" "$HOME/.local/bin/microsoft-edge" "$R/usr/bin/microsoft-edge-stable" "$R/usr/local/bin/microsoft-edge-stable" "$R/bin/microsoft-edge-stable" "$R/snap/bin/microsoft-edge-stable" "$R/opt/homebrew/bin/microsoft-edge-stable" "$R/opt/google/chrome/microsoft-edge-stable" "$R/opt/microsoft/msedge/microsoft-edge-stable" "$R/opt/brave.com/brave/microsoft-edge-stable" "$R/opt/vivaldi/microsoft-edge-stable" "$R/var/lib/flatpak/exports/bin/microsoft-edge-stable" "$HOME/.local/share/flatpak/exports/bin/microsoft-edge-stable" "$HOME/.local/bin/microsoft-edge-stable" "$R/usr/bin/google-chrome-beta" "$R/usr/local/bin/google-chrome-beta" "$R/bin/google-chrome-beta" "$R/snap/bin/google-chrome-beta" "$R/opt/homebrew/bin/google-chrome-beta" "$R/opt/google/chrome/google-chrome-beta" "$R/opt/microsoft/msedge/google-chrome-beta" "$R/opt/brave.com/brave/google-chrome-beta" "$R/opt/vivaldi/google-chrome-beta" "$R/var/lib/flatpak/exports/bin/google-chrome-beta" "$HOME/.local/share/flatpak/exports/bin/google-chrome-beta" "$HOME/.local/bin/google-chrome-beta" "$R/usr/bin/google-chrome-unstable" "$R/usr/local/bin/google-chrome-unstable" "$R/bin/google-chrome-unstable" "$R/snap/bin/google-chrome-unstable" "$R/opt/homebrew/bin/google-chrome-unstable" "$R/opt/google/chrome/google-chrome-unstable" "$R/opt/microsoft/msedge/google-chrome-unstable" "$R/opt/brave.com/brave/google-chrome-unstable" "$R/opt/vivaldi/google-chrome-unstable" "$R/var/lib/flatpak/exports/bin/google-chrome-unstable" "$HOME/.local/share/flatpak/exports/bin/google-chrome-unstable" "$HOME/.local/bin/google-chrome-unstable" "$R/usr/bin/microsoft-edge-beta" "$R/usr/local/bin/microsoft-edge-beta" "$R/bin/microsoft-edge-beta" "$R/snap/bin/microsoft-edge-beta" "$R/opt/homebrew/bin/microsoft-edge-beta" "$R/opt/google/chrome/microsoft-edge-beta" "$R/opt/microsoft/msedge/microsoft-edge-beta" "$R/opt/brave.com/brave/microsoft-edge-beta" "$R/opt/vivaldi/microsoft-edge-beta" "$R/var/lib/flatpak/exports/bin/microsoft-edge-beta" "$HOME/.local/share/flatpak/exports/bin/microsoft-edge-beta" "$HOME/.local/bin/microsoft-edge-beta" "$R/usr/bin/microsoft-edge-dev" "$R/usr/local/bin/microsoft-edge-dev" "$R/bin/microsoft-edge-dev" "$R/snap/bin/microsoft-edge-dev" "$R/opt/homebrew/bin/microsoft-edge-dev" "$R/opt/google/chrome/microsoft-edge-dev" "$R/opt/microsoft/msedge/microsoft-edge-dev" "$R/opt/brave.com/brave/microsoft-edge-dev" "$R/opt/vivaldi/microsoft-edge-dev" "$R/var/lib/flatpak/exports/bin/microsoft-edge-dev" "$HOME/.local/share/flatpak/exports/bin/microsoft-edge-dev" "$HOME/.local/bin/microsoft-edge-dev" "$R/usr/bin/brave" "$R/usr/local/bin/brave" "$R/bin/brave" "$R/snap/bin/brave" "$R/opt/homebrew/bin/brave" "$R/opt/google/chrome/brave" "$R/opt/microsoft/msedge/brave" "$R/opt/brave.com/brave/brave" "$R/opt/vivaldi/brave" "$R/var/lib/flatpak/exports/bin/brave" "$HOME/.local/share/flatpak/exports/bin/brave" "$HOME/.local/bin/brave" "$R/usr/bin/brave-browser" "$R/usr/local/bin/brave-browser" "$R/bin/brave-browser" "$R/snap/bin/brave-browser" "$R/opt/homebrew/bin/brave-browser" "$R/opt/google/chrome/brave-browser" "$R/opt/microsoft/msedge/brave-browser" "$R/opt/brave.com/brave/brave-browser" "$R/opt/vivaldi/brave-browser" "$R/var/lib/flatpak/exports/bin/brave-browser" "$HOME/.local/share/flatpak/exports/bin/brave-browser" "$HOME/.local/bin/brave-browser" "$R/usr/bin/vivaldi" "$R/usr/local/bin/vivaldi" "$R/bin/vivaldi" "$R/snap/bin/vivaldi" "$R/opt/homebrew/bin/vivaldi" "$R/opt/google/chrome/vivaldi" "$R/opt/microsoft/msedge/vivaldi" "$R/opt/brave.com/brave/vivaldi" "$R/opt/vivaldi/vivaldi" "$R/var/lib/flatpak/exports/bin/vivaldi" "$HOME/.local/share/flatpak/exports/bin/vivaldi" "$HOME/.local/bin/vivaldi" "$R/usr/bin/vivaldi-stable" "$R/usr/local/bin/vivaldi-stable" "$R/bin/vivaldi-stable" "$R/snap/bin/vivaldi-stable" "$R/opt/homebrew/bin/vivaldi-stable" "$R/opt/google/chrome/vivaldi-stable" "$R/opt/microsoft/msedge/vivaldi-stable" "$R/opt/brave.com/brave/vivaldi-stable" "$R/opt/vivaldi/vivaldi-stable" "$R/var/lib/flatpak/exports/bin/vivaldi-stable" "$HOME/.local/share/flatpak/exports/bin/vivaldi-stable" "$HOME/.local/bin/vivaldi-stable" "$R/usr/bin/opera" "$R/usr/local/bin/opera" "$R/bin/opera" "$R/snap/bin/opera" "$R/opt/homebrew/bin/opera" "$R/opt/google/chrome/opera" "$R/opt/microsoft/msedge/opera" "$R/opt/brave.com/brave/opera" "$R/opt/vivaldi/opera" "$R/var/lib/flatpak/exports/bin/opera" "$HOME/.local/share/flatpak/exports/bin/opera" "$HOME/.local/bin/opera" "$R/Applications/Chromium.app/Contents/MacOS/Chromium" "$R/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "$R/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" "$R/Applications/Brave Browser.app/Contents/MacOS/Brave Browser" "$R/Applications/Vivaldi.app/Contents/MacOS/Vivaldi" "$R/Applications/Opera.app/Contents/MacOS/Opera" "$R/Applications/Google Chrome Beta.app/Contents/MacOS/Google Chrome Beta" "$R/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary" "$R/Applications/Microsoft Edge Beta.app/Contents/MacOS/Microsoft Edge Beta" "$HOME/Applications/Chromium.app/Contents/MacOS/Chromium" "$HOME/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "$HOME/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" "$HOME/Applications/Brave Browser.app/Contents/MacOS/Brave Browser" "$HOME/Applications/Vivaldi.app/Contents/MacOS/Vivaldi" "$HOME/Applications/Opera.app/Contents/MacOS/Opera" "$HOME/Applications/Google Chrome Beta.app/Contents/MacOS/Google Chrome Beta" "$HOME/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary" "$HOME/Applications/Microsoft Edge Beta.app/Contents/MacOS/Microsoft Edge Beta" ;;
    libreoffice) have_program "$R/usr/bin/soffice" "$R/usr/local/bin/soffice" "$R/bin/soffice" "$R/snap/bin/soffice" "$R/opt/homebrew/bin/soffice" "$R/usr/lib/libreoffice/program/soffice" "$R/opt/libreoffice/program/soffice" "$R/usr/bin/libreoffice" "$R/usr/local/bin/libreoffice" "$R/bin/libreoffice" "$R/snap/bin/libreoffice" "$R/opt/homebrew/bin/libreoffice" "$R/usr/lib/libreoffice/program/libreoffice" "$R/opt/libreoffice/program/libreoffice" "$R/Applications/LibreOffice.app/Contents/MacOS/soffice" ;;
    cjk_font) have_font 'NotoSansCJK NotoSerifCJK NotoSansTC SourceHanSans wqy- DroidSansFallback' "$R/usr/share/fonts" "$R/usr/local/share/fonts" "$HOME/.local/share/fonts" "$HOME/.fonts" ;;
    atspi) have_program "$R/usr/libexec/at-spi-bus-launcher" "$R/usr/lib/at-spi2-core/at-spi-bus-launcher" "$R/usr/libexec/at-spi2-core/at-spi-bus-launcher" "$R/usr/lib/at-spi-bus-launcher" ;;
    python) have_python "$R/usr/bin/python3" "$R/usr/local/bin/python3" "$R/bin/python3" "$R/snap/bin/python3" "$R/opt/homebrew/bin/python3" "$HOME/.local/bin/python3" ;;
    python_libs) have_python_libs ;;
    screen_driver) return 0 ;;
    *) return 1 ;;
  esac
}
# need_packages <id> <manager>: its packages (a|b: the first the manager knows; cask:x a Homebrew cask)
need_packages() {
  case "$1:$2" in
    browser:apt-get) echo 'chromium|chromium-browser' ;;
    browser:dnf) echo 'chromium' ;;
    browser:yum) echo 'chromium' ;;
    browser:pacman) echo 'chromium' ;;
    browser:zypper) echo 'chromium' ;;
    browser:apk) echo 'chromium' ;;
    browser:brew) echo 'cask:google-chrome' ;;
    libreoffice:apt-get) echo 'libreoffice-impress libreoffice-writer' ;;
    libreoffice:dnf) echo 'libreoffice-impress libreoffice-writer' ;;
    libreoffice:yum) echo 'libreoffice-impress libreoffice-writer' ;;
    libreoffice:pacman) echo 'libreoffice-fresh' ;;
    libreoffice:zypper) echo 'libreoffice-impress libreoffice-writer' ;;
    libreoffice:apk) echo 'libreoffice' ;;
    libreoffice:brew) echo 'cask:libreoffice' ;;
    cjk_font:apt-get) echo 'fonts-noto-cjk' ;;
    cjk_font:dnf) echo 'google-noto-sans-cjk-fonts|google-noto-sans-cjk-ttc-fonts' ;;
    cjk_font:yum) echo 'google-noto-sans-cjk-fonts|google-noto-sans-cjk-ttc-fonts' ;;
    cjk_font:pacman) echo 'noto-fonts-cjk' ;;
    cjk_font:zypper) echo 'noto-sans-cjk-fonts' ;;
    cjk_font:apk) echo 'font-noto-cjk' ;;
    atspi:apt-get) echo 'at-spi2-core' ;;
    atspi:dnf) echo 'at-spi2-core' ;;
    atspi:yum) echo 'at-spi2-core' ;;
    atspi:pacman) echo 'at-spi2-core' ;;
    atspi:zypper) echo 'at-spi2-core' ;;
    atspi:apk) echo 'at-spi2-core' ;;
    python:apt-get) echo 'python3 python3-venv' ;;
    python:dnf) echo 'python3' ;;
    python:yum) echo 'python3' ;;
    python:pacman) echo 'python' ;;
    python:zypper) echo 'python3' ;;
    python:apk) echo 'python3' ;;
    python:brew) echo 'python' ;;
  esac
}
# <<< needs

PM=
for m in apt-get dnf yum pacman zypper apk brew; do
  [ "$m" = brew ] && [ "$OS" != macos ] && continue
  tool "$m" >/dev/null && { PM=$m; break; }
done

# what is missing here, by code
missing() {
  out=
  for id in $NEEDS; do
    need_applies "$id" "$OS" "$DESKTOP" || continue
    need_have "$id" || out="$out $id"
  done
  printf '%s\n' "${out# }"
}

# the first of a|b|c the package manager knows (the first when it cannot tell)
pick() {
  case $1 in *'|'*) ;; *) printf '%s\n' "$1"; return ;; esac
  first=${1%%|*}
  rest=$1
  while [ -n "$rest" ]; do
    p=${rest%%|*}
    case $PM in
      apt-get) q=$(tool apt-cache || true); [ -n "$q" ] && "$q" show "$p" >/dev/null 2>&1 && { printf '%s\n' "$p"; return; } ;;
      dnf|yum) "$(tool "$PM")" info -q "$p" >/dev/null 2>&1 && { printf '%s\n' "$p"; return; } ;;
    esac
    case $rest in *'|'*) rest=${rest#*|} ;; *) rest= ;; esac
  done
  printf '%s\n' "$first"
}

# the one command that installs system packages "$@" ("cask:" ones are Homebrew casks)
install_line() {
  pm=$(tool "$PM")
  case $PM in
    apt-get) printf 'DEBIAN_FRONTEND=noninteractive %s update -qq && DEBIAN_FRONTEND=noninteractive %s install -y %s' "$pm" "$pm" "$*" ;;
    dnf|yum) printf '%s install -y %s' "$pm" "$*" ;;
    pacman) printf '%s -S --needed --noconfirm %s' "$pm" "$*" ;;
    zypper) printf '%s --non-interactive install %s' "$pm" "$*" ;;
    apk) printf '%s add %s' "$pm" "$*" ;;
    brew)
      formulas=; casks=
      for p in "$@"; do case $p in cask:*) casks="$casks ${p#cask:}" ;; *) formulas="$formulas $p" ;; esac; done
      line=
      [ -n "$formulas" ] && line="$pm install$formulas"
      [ -n "$casks" ] && line="${line:+$line && }$pm install --cask$casks"
      printf '%s' "$line" ;;
  esac
}

system_packages() {
  pkgs=
  for id in $1; do
    list=$(need_packages "$id" "$PM" || true)
    for p in $list; do pkgs="$pkgs $(pick "$p")"; done
  done
  pkgs=${pkgs# }
  [ -n "$pkgs" ] || return 0
  if [ "$SKIP" = 1 ]; then say "skipping system packages (--skip-packages): $pkgs"; return 0; fi
  if [ -z "$PM" ]; then
    if [ "$OS" = macos ]; then say "need: Homebrew (https://brew.sh) to install: $pkgs"
    else say "need: a package manager to install: $pkgs"; fi
    return 0
  fi
  say "system packages to install ($PM): $pkgs"
  # shellcheck disable=SC2086
  line=$(install_line $pkgs)
  if [ "$PM" = brew ] || [ "$(id -u)" = 0 ]; then run sh -c "$line" || die "installing system packages failed: $line"; return 0; fi
  how=$SUDO_MODE
  [ "$how" = auto ] && how=sudo
  [ "$how" = sudo ] && [ "$INTERACTIVE" = 0 ] && [ "$DRY" = 0 ] && ! "$(tool sudo || echo false)" -n true >/dev/null 2>&1 && how=none
  prog=
  [ "$how" != none ] && prog=$(tool "$how" || true)
  if [ -z "$prog" ]; then
    say "need: sudo sh -c '$line'"
    return 0
  fi
  run "$prog" /bin/sh -c "$line" || die "installing system packages failed: sudo sh -c '$line'"
}

python_libs() {
  need_have python || { say "skipping the Python packages: no Python 3.$PY_MIN_MINOR or newer"; return 0; }
  dir="$HOME/$PY_DIR"
  say "Python packages for skills into $dir: $PIP_PACKAGES"
  [ -x "$dir/venv/bin/pip" ] || run "$PYTHON" -m venv "$dir/venv" || die "making the Python environment failed"
  # shellcheck disable=SC2086
  run "$dir/venv/bin/pip" install --quiet --upgrade --target "$dir/lib" $PIP_PACKAGES || die "installing the Python packages failed"
}

# install what is missing (FR-set-33)
install_needs() {
  lack=$(missing)
  if [ -z "$lack" ]; then say "everything AnyBot needs is here"; return 0; fi
  say "missing: $lack"
  system_packages "$lack"
  case " $lack " in *" python_libs "*) python_libs ;; esac
  [ "$DRY" = 1 ] && return 0
  left=$(missing)
  if [ -n "$left" ]; then say "still missing: $left"; else say "everything AnyBot needs is here"; fi
}

# get <url> <file>: download (curl or wget; file:// works too)
get() {
  if command -v curl >/dev/null 2>&1; then curl -fsSL -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then wget -q -O "$2" "$1"
  else die "downloading needs curl or wget"; fi
}
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}
# field <name> <one file entry>: a string field of a release list entry
field() { printf '%s\n' "$2" | sed -n "s/.*\"$1\" *: *\"\([^\"]*\)\".*/\1/p"; }

# the program for this computer from the release list at $FROM (same format as crates/update: files[{os, arch, url, sha256, size}])
from_release() {
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/anybot-install.XXXXXX") || die "cannot make a temporary folder"
  get "${FROM%/}/latest.json" "$tmp/latest.json" || die "cannot get ${FROM%/}/latest.json"
  rarch=$ARCH
  case $ARCH in arm64) rarch=aarch64 ;; amd64) rarch=x86_64 ;; esac
  # one entry per line: split the list at each object
  entry=$(tr -d '\n' <"$tmp/latest.json" | tr '}' '\n' | grep "\"os\" *: *\"$OS\"" | grep "\"arch\" *: *\"$rarch\"" | head -n 1)
  [ -n "$entry" ] || die "the release list has no program for $OS $rarch"
  url=$(field url "$entry")
  want=$(field sha256 "$entry")
  [ -n "$url" ] && [ -n "$want" ] || die "the release list entry for $OS $rarch is incomplete"
  say "downloading $url"
  get "$url" "$tmp/anybot" || die "cannot download $url"
  got=$(sha256_of "$tmp/anybot")
  [ "$got" = "$want" ] || die "the download does not match the release list (sha256 $got, expected $want)"
  log "sha256 ok: $got"
  src="$tmp/anybot"
}

install_binary() {
  dest="$HOME/.local/bin/anybot"
  src=$BIN
  if [ -z "$src" ] && [ -n "$FROM" ]; then
    if [ "$DRY" = 1 ]; then printf 'would download the program for %s %s from %s/latest.json\n' "$OS" "$ARCH" "${FROM%/}"; return 0; fi
    from_release
  fi
  if [ -z "$src" ] && [ -n "$here" ] && [ -f "$here/crates/app/Cargo.toml" ]; then
    command -v cargo >/dev/null 2>&1 && command -v npm >/dev/null 2>&1 \
      || die "building from source needs cargo (https://rustup.rs) and npm; or pass --bin <file> or --from <release address>"
    run make -C "$here" release || die "building failed"
    src="$here/target/release/anybot"
  fi
  if [ -z "$src" ]; then
    [ -x "$dest" ] && { say "keeping $dest"; return 0; }
    die "no AnyBot program: pass --bin <file> or --from <release address>"
  fi
  run mkdir -p "$HOME/.local/bin"
  run cp "$src" "$dest"
  run chmod 755 "$dest"
  [ -n "${tmp:-}" ] && rm -rf "$tmp"
  say "installed $dest"
  case ":${PATH:-}:" in *":$HOME/.local/bin:"*) ;; *) say "add $HOME/.local/bin to PATH to type just: anybot" ;; esac
}

json_list() {
  sep=; printf '['
  for w in $1; do printf '%s"%s"' "$sep" "$w"; sep=,; done
  printf ']'
}

REC=hands
[ "$DESKTOP" = 1 ] && REC=app

if [ "$MODE" = print ]; then
  printf '{"os":"%s","arch":"%s","manager":"%s","desktop":%s,"recommended":"%s","missing":%s,"modes":["app","hands","needs"],"commands":{"app":"sh install.sh app --yes","hands":"sh install.sh hands <host> <code> --yes","needs":"sh install.sh needs --yes"}}\n' \
    "$OS" "$ARCH" "$PM" "$([ "$DESKTOP" = 1 ] && echo true || echo false)" "$REC" "$(json_list "$(missing)")"
  exit 0
fi

if [ -z "$MODE" ]; then
  MODE=$REC
  if [ "$INTERACTIVE" = 1 ]; then
    printf 'AnyBot on %s %s. Install as:\n  1 app (use it on this computer)\n  2 hands (another AnyBot works on this computer)\nPick 1 or 2 [%s]: ' "$OS" "$ARCH" "$([ "$REC" = app ] && echo 1 || echo 2)"
    read -r choice </dev/tty || choice=
    case $choice in 1) MODE=app ;; 2) MODE=hands ;; '') ;; *) die "pick 1 or 2" ;; esac
  fi
fi

log "install $MODE on $OS $ARCH (manager: ${PM:-none}, desktop: $DESKTOP)"
install_needs
[ "$MODE" = needs ] && exit 0
install_binary

if [ "$MODE" = app ]; then
  # the desktop shell (#250) puts its own install next to this one
  [ -n "$here" ] && [ -f "$here/desktop/install.sh" ] && run sh "$here/desktop/install.sh"
  say "done. Start it with: anybot   then open http://localhost:7700"
  exit 0
fi

if [ -z "$HOST" ] && [ "$INTERACTIVE" = 1 ]; then
  printf 'Host address (Enter to skip): '; read -r HOST </dev/tty || HOST=
  [ -n "$HOST" ] && { printf 'Pairing code: '; read -r CODE </dev/tty || CODE=; }
fi
if [ -n "$HOST" ] && [ -n "$CODE" ]; then
  log "join $HOST"
  if [ "$DRY" = 1 ]; then printf 'would run: %s join %s %s\n' "$HOME/.local/bin/anybot" "$HOST" "$CODE"; exit 0; fi
  exec "$HOME/.local/bin/anybot" join "$HOST" "$CODE"
fi
say "done. On the host: Manage > Machines > Add, then here: anybot join <host> <code>"
