#!/bin/sh
# AnyBot one-step install (FR-set-31): AnyBot and what it needs on this computer.
#
# Without the source code (nothing to build, a minute or two):
#   curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh -s -- hands <host> <code>
# gets the published AnyBot (checked against its SHA-256) and opens it. What some jobs want besides
# (LibreOffice, Python…) is left for later: Manage > System > This computer.
#
# From the source folder:
#   sh install.sh                 asks (with a terminal) or picks: app with a desktop, hands without
#   sh install.sh app             this computer uses AnyBot itself
#   sh install.sh hands <host> <code>   this computer works for another AnyBot (`anybot join`)
#   sh install.sh needs           only what AnyBot needs (browser, LibreOffice, fonts, Python…)
#   sh install.sh --uninstall     remove AnyBot (your Bots and chats stay)
#   sh install.sh --print         installs nothing: this computer as JSON (for programs)
#
# For programs, no questions: --yes. Other options:
#   --bin <file>      the anybot program to install (otherwise built from this source folder, or
#                     without one the published AnyBot)
#   --from <address>  get the program from a release source: <address>/latest.json, the same
#                     release list AnyBot updates itself from (#138); its SHA-256 is checked
#   --data <dir>      AnyBot's data folder (the install log goes there)
#   --dry-run         only show what would be done
#   --sudo sudo|pkexec|none   how to get the rights for system packages (none: print the command)
#   --skip-packages   leave system packages alone
#   --desktop yes|no  whether this computer has a desktop (found by itself otherwise)
#
# From this source folder (make install) it builds AnyBot itself, and what building needs comes too:
# Rust (rustup, for this user), Node.js and, for the desktop window on Linux, WebKit/GTK. On Linux
# "AnyBot" goes in the app menu and the host runs in the background from login; on a Mac the app
# goes in Applications. Windows: install.ps1.
#
# What is installed: missing system packages with this computer's package manager (apt-get, dnf,
# pacman, zypper, apk, brew), listed first, one password; Python packages for skills in
# ~/AnyBot/.tools/python (no password). What is there is left alone, so it can be run again.
# No setting file of yours is changed. Every step goes to <data>/install.log (NFR-set-6).
set -eu

# where AnyBot's releases are published (.github/workflows/release.yml)
PUBLISHED=https://github.com/igs170911/AnyBot/releases/latest/download
SOURCE=https://raw.githubusercontent.com/igs170911/AnyBot/main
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
NODE_FROM=https://nodejs.org/dist/latest-v24.x
here=$(cd "$(dirname "$0")" 2>/dev/null && pwd || true)

usage() { sed -n '2,37p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//'; }
die() { printf 'anybot install: %s\n' "$1" >&2; log "failed: $1"; exit 1; }

while [ $# -gt 0 ]; do
  case $1 in
    app|hands|needs) [ -z "$MODE" ] || die "one mode only"; MODE=$1 ;;
    --print|print) MODE=print ;;
    --uninstall|uninstall) MODE=uninstall ;;
    --bin) BIN=${2:?--bin needs a file}; shift ;;
    --from) FROM=${2:?--from needs an address}; shift ;;
    --data) DATA=${2:?--data needs a folder}; shift ;;
    --yes|-y) YES=1 ;;
    --dry-run) DRY=1 ;;
    --sudo) SUDO_MODE=${2:?--sudo needs sudo, pkexec or none}; shift ;;
    --skip-packages) SKIP=1 ;;
    --desktop) DESKTOP_SET=${2:?--desktop needs yes or no}; shift ;;
    # for the tests: system paths are looked for under this folder; where Node.js comes from
    --root) R=${2:?--root needs a folder}; shift ;;
    --node-from) NODE_FROM=${2:?--node-from needs an address}; shift ;;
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
# An alternate Linux root describes the target independently of the build host.
platform=$(uname -s 2>/dev/null || echo unknown)
if [ -n "$R" ] && [ -f "$R/etc/os-release" ]; then platform=Linux; fi
case $platform in
  Linux) OS=linux ;;
  Darwin) OS=macos ;;
  *) printf 'this script is for Linux and macOS\n' >&2; exit 1 ;;
esac
ARCH=$(uname -m 2>/dev/null || echo unknown)
# a terminal running under Rosetta says x86_64 on an Apple silicon Mac
[ "$OS" = macos ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] && ARCH=arm64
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
  # `curl … | sh`: the rest of this script is on stdin, not for the command to read
  if [ -t 0 ]; then "$@"; else "$@" </dev/null; fi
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
# have_node <oldest major version> <path…>: a Node.js that new, with its npx (on a real computer also the PATH's, such as nvm's)
have_node() {
  min=$1; shift
  [ -n "$R" ] || set -- "$@" "$(command -v node 2>/dev/null || true)"
  for p in "$@"; do
    [ -n "$p" ] && [ -x "$p" ] && [ -x "$(dirname "$p")/npx" ] || continue
    v=$("$p" --version 2>/dev/null) || continue
    v=${v#v}; v=${v%%.*}
    case $v in ''|*[!0-9]*) continue ;; esac
    [ "$v" -ge "$min" ] && return 0
  done
  return 1
}
have_python_libs() {
  for m in $PY_MODULES; do [ -d "$HOME/$PY_DIR/lib/$m" ] || return 1; done
  return 0
}

# the sandbox the external agents run their own commands in (Codex): bubblewrap that can really start one
have_sandbox() {
  b=$(tool bwrap || true)
  [ -n "$b" ] && "$b" --unshare-net --ro-bind / / true >/dev/null 2>&1
}

# the administrator's part of agent_sandbox besides the package: Ubuntu 23.10+ lets no program make user
# namespaces until an AppArmor rule allows it, so one rule for bwrap alone (empty when not needed)
sandbox_root() {
  case " $1 " in *" agent_sandbox "*) ;; *) return 0 ;; esac
  [ "$(cat "$R/proc/sys/kernel/apparmor_restrict_unprivileged_userns" 2>/dev/null)" = 1 ] || return 0
  [ -d "$R/etc/apparmor.d" ] || return 0
  printf '%s' 'printf "abi <abi/4.0>,\ninclude <tunables/global>\nprofile anybot-bwrap /usr/bin/bwrap flags=(unconfined) {\n  userns,\n}\n" > /etc/apparmor.d/anybot-bwrap && apparmor_parser -r /etc/apparmor.d/anybot-bwrap'
}

# >>> needs: made by `make gen-types` from crates/core/src/needs.rs; do not edit
NEEDS='browser libreoffice cjk_font atspi python python_libs own_desktop agent_sandbox node screen_driver'
NODE_DIR='AnyBot/.tools/node'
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
    own_desktop) case $2 in linux) [ "$3" = 1 ] && return 0 ;; esac ;;
    agent_sandbox) case $2 in linux) return 0 ;; esac ;;
    node) case $2 in linux|macos) return 0 ;; esac ;;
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
    own_desktop) have_program "$R/usr/bin/Xvfb" "$R/usr/local/bin/Xvfb" "$R/bin/Xvfb" "$R/snap/bin/Xvfb" "$R/opt/homebrew/bin/Xvfb" "$HOME/.local/bin/Xvfb" ;;
    agent_sandbox) have_sandbox ;;
    node) have_node 22 "$HOME/AnyBot/.tools/node/bin/node" "$R/usr/bin/node" "$R/usr/local/bin/node" "$R/opt/homebrew/bin/node" ;;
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
    own_desktop:apt-get) echo 'xvfb openbox' ;;
    own_desktop:dnf) echo 'xorg-x11-server-Xvfb openbox' ;;
    own_desktop:yum) echo 'xorg-x11-server-Xvfb openbox' ;;
    own_desktop:pacman) echo 'xorg-server-xvfb openbox' ;;
    own_desktop:zypper) echo 'xorg-x11-server-Xvfb openbox' ;;
    own_desktop:apk) echo 'xvfb openbox' ;;
    agent_sandbox:apt-get) echo 'bubblewrap' ;;
    agent_sandbox:dnf) echo 'bubblewrap' ;;
    agent_sandbox:yum) echo 'bubblewrap' ;;
    agent_sandbox:pacman) echo 'bubblewrap' ;;
    agent_sandbox:zypper) echo 'bubblewrap' ;;
    agent_sandbox:apk) echo 'bubblewrap' ;;
    node:apk) echo 'nodejs npm' ;;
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
    # the external agents run on the host, never on a hand
    [ "$MODE$id" != handsnode ] || continue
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
  [ -n "${2:-}" ] && pkgs="$pkgs $2"
  pkgs=${pkgs# }
  root=$(sandbox_root "$1")
  [ -n "$pkgs$root" ] || return 0
  if [ "$SKIP" = 1 ]; then say "skipping system packages (--skip-packages): $pkgs"; return 0; fi
  if [ -n "$pkgs" ] && [ -z "$PM" ]; then
    if [ "$OS" = macos ]; then say "need: Homebrew (https://brew.sh) to install: $pkgs"
    else say "need: a package manager to install: $pkgs"; fi
    return 0
  fi
  line=
  if [ -n "$pkgs" ]; then
    say "system packages to install ($PM): $pkgs"
    # shellcheck disable=SC2086
    line=$(install_line $pkgs)
  fi
  [ -n "$root" ] && { say "allowing the external agents' sandbox (an AppArmor rule for bwrap)"; line="${line:+$line && }$root"; }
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

# Node.js for this user alone (no password), checked against its publisher's list: Claude Code and Codex are
# connected through it, and most systems' own package is too old
node_here() {
  case $ARCH in arm64|aarch64) narch=arm64 ;; amd64|x86_64) narch=x64 ;; *) say "skipping Node.js: none published for $ARCH"; return 0 ;; esac
  case $OS in macos) nos=darwin ;; *) nos=linux ;; esac
  dir="$HOME/$NODE_DIR"
  say "Node.js for connecting Claude Code and Codex, into $dir"
  if [ "$DRY" = 1 ]; then printf 'would download Node.js from %s\n' "$NODE_FROM"; return 0; fi
  ntmp=$(mktemp -d "${TMPDIR:-/tmp}/anybot-node.XXXXXX") || die "cannot make a temporary folder"
  # not having it stops only those two: the rest of the install goes on
  if get "$NODE_FROM/SHASUMS256.txt" "$ntmp/list" &&
    line=$(grep -E "^[0-9a-f]{64}  node-v[0-9.]+-$nos-$narch\.tar\.gz\$" "$ntmp/list") &&
    get "$NODE_FROM/${line#*  }" "$ntmp/node.tar.gz" bar &&
    [ "$(sha256_of "$ntmp/node.tar.gz")" = "${line%% *}" ] &&
    rm -rf "$dir.new" && mkdir -p "$dir.new" &&
    tar -xzf "$ntmp/node.tar.gz" -C "$dir.new" --strip-components=1 &&
    "$dir.new/bin/node" --version >/dev/null 2>&1 &&
    rm -rf "$dir" && mv "$dir.new" "$dir"
  then log "Node.js ok: ${line#*  }"
  else rm -rf "$dir.new"; say "could not install Node.js from $NODE_FROM: Claude Code and Codex cannot be used until it is here"; fi
  rm -rf "$ntmp"
}

# ---------- the coding agents a subscription is used through (Claude Code, Codex, OpenCode) ----------
# agent_line <program>: its maker's own one-line install
agent_line() {
  case $1 in
    claude) echo 'curl -fsSL https://claude.ai/install.sh | bash' ;;
    codex) echo 'curl -fsSL https://chatgpt.com/codex/install.sh | CODEX_NON_INTERACTIVE=1 sh' ;;
    opencode) echo 'curl -fsSL https://opencode.ai/v2/install | bash' ;;
  esac
}
agent_at() { (PATH=$AGENT_PATH; command -v "$1") 2>/dev/null; }
# say which AnyBot finds from where it runs, and offer to install the others (asked one by one: they are other
# makers' programs, each with its own account)
coding_agents() {
  [ "$DRY" = 0 ] || return 0
  AGENT_PATH=$("$LIB/anybot-host" __anybot_run --print-path 2>/dev/null </dev/null) || return 0
  [ -n "$AGENT_PATH" ] || return 0
  for a in claude codex opencode; do
    if at=$(agent_at "$a"); then say "found $a: $at"; continue; fi
    line=$(agent_line "$a")
    answer=
    if [ "$INTERACTIVE" = 1 ]; then
      printf '%s is not here. Install it? (%s) [y/N]: ' "$a" "$line"
      read -r answer </dev/tty || answer=
    fi
    case $answer in
      y|Y|yes|YES) ;;
      *) say "not here: $a (to install it: $line)"; continue ;;
    esac
    log "run: $line"
    sh -c "$line" </dev/null || true
    if at=$(agent_at "$a"); then say "installed $a: $at (sign in once: run $a)"
    else say "could not install $a; try it yourself: $line"; fi
  done
}

# install what is missing (FR-set-33)
install_needs() {
  lack=$(missing)
  extra=$(build_packages)
  if [ -z "$lack$extra" ]; then say "everything AnyBot needs is here"; return 0; fi
  [ -n "$lack" ] && say "missing: $lack"
  [ -n "$extra" ] && say "to build AnyBot here: $extra"
  system_packages "$lack" "$extra"
  case " $lack " in *" python_libs "*) python_libs ;; esac
  case " $lack " in *" node "*) [ "$PM" = apk ] || node_here ;; esac
  [ "$DRY" = 1 ] && return 0
  left=$(missing)
  if [ -n "$left" ]; then say "still missing: $left"; else say "everything AnyBot needs is here"; fi
}

# get <url> <file> [bar]: download (curl or wget; file:// works too), with how far it is for a person to see
get() {
  if command -v curl >/dev/null 2>&1; then
    if [ "${3:-}" = bar ] && [ -t 2 ]; then curl -fL --progress-bar -o "$2" "$1"; else curl -fsSL -o "$2" "$1"; fi
  elif command -v wget >/dev/null 2>&1; then wget -q -O "$2" "$1"
  else die "downloading needs curl or wget"; fi
}
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}
# field <name> <one file entry>: a string field of a release list entry
field() { printf '%s\n' "$2" | sed -n "s/.*\"$1\" *: *\"\([^\"]*\)\".*/\1/p"; }

# from_release <kind> <name>: the file for this computer from the release list at $FROM (same format as
# crates/update: files[{os, arch, url, sha256, size}]), checked, at $src
from_release() {
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/anybot-install.XXXXXX") || die "cannot make a temporary folder"
  trap 'rm -rf "$tmp"' EXIT
  get "${FROM%/}/latest.json" "$tmp/latest.json" || die "cannot get ${FROM%/}/latest.json (check the connection, or pass --bin <file>)"
  rarch=$ARCH
  case $ARCH in arm64) rarch=aarch64 ;; amd64) rarch=x86_64 ;; esac
  # one entry per line: split the list at each object
  entry=$(tr -d '\n' <"$tmp/latest.json" | tr '}' '\n' | grep "\"os\" *: *\"$1\"" | grep "\"arch\" *: *\"$rarch\"" | head -n 1)
  [ -n "$entry" ] || die "the release list has no program for $1 $rarch"
  url=$(field url "$entry")
  want=$(field sha256 "$entry")
  [ -n "$url" ] && [ -n "$want" ] || die "the release list entry for $1 $rarch is incomplete"
  say "downloading $url"
  get "$url" "$tmp/$2" bar || die "cannot download $url"
  got=$(sha256_of "$tmp/$2")
  [ "$got" = "$want" ] || die "the download does not match the release list (sha256 $got, expected $want)"
  log "sha256 ok: $got"
  src="$tmp/$2"
}

# ---------- where AnyBot goes ----------
LIB="$HOME/.local/lib/anybot2"
CMD="$HOME/.local/bin/anybot"
APPS="$HOME/.local/share/applications"
ICON="$HOME/.local/share/icons/hicolor/512x512/apps"
UNITS="$HOME/.config/systemd/user"
UNIT=anybot2.service
SHELL_BIN=

from_source() { [ -z "$BIN" ] && [ -z "$FROM" ] && [ -n "$here" ] && [ -f "$here/crates/app/Cargo.toml" ]; }
# whether the desktop window can be built: a Mac needs nothing more, Linux the system's WebKit/GTK development files
can_shell() {
  { [ "$MODE" = app ] && [ "$DESKTOP" = 1 ] && from_source; } || return 1
  [ "$OS" = macos ] && return 0
  command -v pkg-config >/dev/null 2>&1 && pkg-config --exists webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0
}
# what building from this source folder needs from the package manager and is not here (asked with the same one password)
build_packages() {
  from_source || return 0
  out=
  command -v npm >/dev/null 2>&1 || case $PM in
    brew) out="$out node" ;;
    apt-get|dnf|yum|pacman|zypper|apk) out="$out nodejs npm" ;;
  esac
  if [ "$OS" = linux ]; then
    command -v cc >/dev/null 2>&1 || case $PM in
      apt-get) out="$out build-essential" ;;
      dnf|yum|zypper) out="$out gcc gcc-c++ make" ;;
      pacman) out="$out base-devel" ;;
      apk) out="$out build-base" ;;
    esac
    if [ "$MODE" = app ] && [ "$DESKTOP" = 1 ] && ! can_shell; then
      case $PM in
        apt-get) out="$out pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev" ;;
        dnf|yum) out="$out pkgconf-pkg-config webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel" ;;
        pacman) out="$out pkgconf webkit2gtk-4.1 libappindicator-gtk3 librsvg xdotool" ;;
      esac
    fi
  fi
  printf '%s\n' "${out# }"
}
# Rust for this user only (no password); the version pinned in rust-toolchain.toml comes with it
ensure_rust() {
  PATH="$HOME/.cargo/bin:${PATH:-/usr/bin:/bin}"; export PATH
  command -v cargo >/dev/null 2>&1 && return 0
  say "installing Rust for this user (rustup, no password)"
  [ "$DRY" = 1 ] && return 0
  mkdir -p "$DATA"
  get https://sh.rustup.rs "$DATA/rustup-init.sh" || die "cannot download rustup from https://sh.rustup.rs"
  run sh "$DATA/rustup-init.sh" -y --no-modify-path --profile minimal --default-toolchain none || die "installing Rust failed"
  rm -f "$DATA/rustup-init.sh"
  (cd "$here" && rustup toolchain install) || die "installing the Rust version in rust-toolchain.toml failed"
}
# a Mac builds with Apple's command line tools: macOS installs them from its own window
ensure_xcode() {
  [ "$OS" = macos ] || return 0
  xcode-select -p >/dev/null 2>&1 && return 0
  run xcode-select --install || true
  die "macOS is installing its command line tools: finish that window, then run this again"
}
# how the host is started in the background: with the PATH the person's terminal has (a version from before
# `__anybot_run` is started as it always was)
run_arg() { if "$LIB/anybot-host" __anybot_run --print-path >/dev/null 2>&1 </dev/null; then echo ' __anybot_run'; fi; }
# what seeing and working the screen needs, fetched now rather than at the first start (AnyBot brings it: no
# password). Not having it does not end the install: AnyBot tries again by itself
screen_driver() {
  { [ "$DESKTOP" = 1 ] && [ "$DRY" = 0 ] && [ -n "$(run_arg)" ]; } || return 0
  say "getting what working the screen needs"
  if why=$("$LIB/anybot-host" __anybot_screen_driver "$DATA" 2>&1 >/dev/null </dev/null); then say "screen: ready to use"
  else say "screen: not yet ($why); AnyBot tries again when it starts, or press Retry in Manage > Machines"; fi
}
put() { run install -m 755 "$1" "$LIB/$2.new" && run mv -f "$LIB/$2.new" "$LIB/$2"; }
# the `anybot` command (join, reset-password): a link to the host, never over another program
link_command() {
  if [ -e "$CMD" ] || [ -L "$CMD" ]; then
    case "$(readlink "$CMD" 2>/dev/null)" in
      "$LIB/"*) ;;
      *) say "left alone: $CMD is another program; AnyBot's command is $LIB/anybot-host"; return 0 ;;
    esac
  fi
  run mkdir -p "$HOME/.local/bin"
  run ln -sfn "$LIB/anybot-host" "$CMD"
  case ":${PATH:-}:" in *":$HOME/.local/bin:"*) ;; *) say "add $HOME/.local/bin to PATH to type just: anybot" ;; esac
}

# a Mac's published AnyBot is its installer package (the app, the menu bar, the start at login): the same as a double-click
install_mac_package() {
  if [ "$DRY" = 1 ]; then printf 'would download and install AnyBot.app for %s from %s/latest.json\n' "$ARCH" "${FROM%/}"; return 0; fi
  from_release macos-pkg AnyBot.pkg
  say "installing AnyBot in Applications (macOS asks for this Mac's password)"
  run sudo installer -pkg "$src" -target / || die "installing AnyBot.app failed"
  say "done: \"AnyBot\" is in Applications and starts at login (menu bar)"
}

install_binary() {
  src=$BIN
  if [ -z "$src" ] && [ -n "$FROM" ]; then
    if [ "$DRY" = 1 ]; then printf 'would download the program for %s %s from %s/latest.json\n' "$OS" "$ARCH" "${FROM%/}"; return 0; fi
    from_release "$OS" anybot
    # tried before it takes the place of a version that works
    chmod 755 "$src"
    why=$("$src" __anybot_version 2>&1 >/dev/null </dev/null) || die "the published program does not run on this computer (Linux needs Ubuntu 22.04, Debian 12, Fedora 36 or newer): $why"
  fi
  if [ -z "$src" ] && from_source; then
    ensure_xcode
    ensure_rust
    command -v npm >/dev/null 2>&1 || [ "$DRY" = 1 ] || die "building needs npm (Node.js), which could not be installed; install it, then run this again"
    if can_shell; then
      say "building AnyBot and its desktop window (the first time takes a few minutes)"
      run make -C "$here" desktop || die "building failed"
      SHELL_BIN="$here/target/desktop/release/anybot-desktop"
    else
      say "building AnyBot (the first time takes a few minutes)"
      run make -C "$here" release || die "building failed"
    fi
    src="$here/target/release/anybot"
  fi
  if [ -z "$src" ]; then
    [ -x "$LIB/anybot-host" ] && { say "keeping $LIB/anybot-host"; link_command; return 0; }
    die "no AnyBot program: pass --bin <file> or --from <release address>"
  fi
  run mkdir -p "$LIB"
  put "$src" anybot-host
  if [ "$OS" = linux ] && [ -n "$SHELL_BIN" ]; then put "$SHELL_BIN" anybot-desktop; fi
  [ -n "$tmp" ] && rm -rf "$tmp"
  say "installed $LIB/anybot-host"
  link_command
}

# ---------- the app on Linux: app menu, background host, the new version taking over ----------
sd() {
  s=$(tool systemctl) || return 1
  XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" "$s" --user "$@"
}
# hosts of this install started by hand (the app without systemd): an upgrade replaces them
own_host() {
  pg=$(tool pgrep) || return 0
  for p in $("$pg" -u "$(id -u)" -x anybot-host 2>/dev/null); do
    case "$(readlink "/proc/$p/exe" 2>/dev/null)" in "$LIB/anybot-host"*) echo "$p" ;; esac
  done
}
stop_own_hosts() {
  for p in $(own_host); do
    say "stopping the running AnyBot (pid $p) to start the new version"
    kill "$p" 2>/dev/null || true
    i=0
    while [ $i -lt 50 ] && kill -0 "$p" 2>/dev/null; do sleep 0.2; i=$((i + 1)); done
  done
}
finish_linux() {
  [ "$DRY" = 1 ] || with_path=$(run_arg)
  if [ "$DRY" = 1 ]; then printf 'would add "AnyBot" to the app menu and run the host in the background\n'; return 0; fi
  mkdir -p "$APPS" "$ICON" "$UNITS"
  if [ -x "$LIB/anybot-desktop" ] && [ -n "$SHELL_BIN" ]; then
    rm -f "$LIB/anybot-open"
    exec_line="\"$LIB/anybot-desktop\""
    wm_class=anybot-desktop
  else
    rm -f "$LIB/anybot-desktop"
    cat >"$LIB/anybot-open.new" <<EOF
#!/bin/sh
# "AnyBot" without the desktop window: start the host if nothing answers, open it in the browser.
url=http://127.0.0.1:7700/
up() { (exec 3<>/dev/tcp/127.0.0.1/7700) 2>/dev/null || curl -s -o /dev/null "\$url"; }
if ! up; then
  nohup "\$(dirname "\$0")/anybot-host"$with_path >/dev/null 2>&1 &
  i=0
  while [ \$i -lt 50 ] && ! up; do sleep 0.2; i=\$((i + 1)); done
fi
exec xdg-open "\$url"
EOF
    chmod 755 "$LIB/anybot-open.new" && mv -f "$LIB/anybot-open.new" "$LIB/anybot-open"
    exec_line="\"$LIB/anybot-open\""
    wm_class=anybot2
  fi
  if [ -n "$here" ] && [ -f "$here/desktop/icons/icon.png" ]; then install -m 644 "$here/desktop/icons/icon.png" "$ICON/anybot2.png"; fi
  cat >"$APPS/anybot2.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=AnyBot
Comment=Your own AI bots
Comment[zh_TW]=你的 AI Bot（新版）
Exec=$exec_line
Icon=anybot2
Terminal=false
Categories=Utility;Office;
StartupWMClass=$wm_class
EOF
  cat >"$UNITS/$UNIT" <<EOF
[Unit]
Description=AnyBot
After=network-online.target
[Service]
ExecStart="$LIB/anybot-host"$with_path
Restart=on-failure
RestartSec=5
[Install]
WantedBy=default.target
EOF
  # best effort (gtk-update-icon-cache fails where the folder has no index.theme): never the end of the install
  u=$(tool update-desktop-database) && { "$u" "$APPS" 2>/dev/null || true; }
  g=$(tool gtk-update-icon-cache) && { "$g" -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true; }
  # the old version keeps running until it is stopped
  sd is-active --quiet "$UNIT" 2>/dev/null || stop_own_hosts
  # without a desktop nobody logs in to start it: the person's services run from boot (best effort)
  if [ "$DESKTOP" = 0 ]; then
    l=$(tool loginctl) && { "$l" enable-linger </dev/null >/dev/null 2>&1 || say "to keep AnyBot running after you log out: sudo loginctl enable-linger $(id -un)"; }
  fi
  if sd daemon-reload 2>/dev/null && sd enable "$UNIT" 2>/dev/null && sd restart "$UNIT" 2>/dev/null; then
    say "done: \"AnyBot\" is in your app menu, the host runs in the background (from login): http://localhost:7700"
  else
    [ -n "$(own_host)" ] || nohup "$LIB/anybot-host" $with_path >"$DATA/host.log" 2>&1 &
    say "done: \"AnyBot\" is in your app menu (no systemd here: the app starts the host): http://localhost:7700"
  fi
}
# after the published AnyBot is in: wait for the host, then open it (or say where to)
first_open() {
  [ "$DRY" = 1 ] && return 0
  url=http://127.0.0.1:7700
  i=0
  while [ $i -lt 60 ] && ! get "$url/api/auth/state" /dev/null 2>/dev/null; do sleep 0.5; i=$((i + 1)); done
  [ $i -lt 60 ] || die "AnyBot does not answer at $url; why: journalctl --user -u $UNIT, or $DATA/host.log"
  # no source folder with the icon: the host has it
  [ -f "$ICON/anybot2.png" ] || get "$url/icon-512.png" "$ICON/anybot2.png" 2>/dev/null || true
  if [ "$DESKTOP" = 1 ]; then
    say "opening AnyBot in your browser: set a password, then connect a model"
    "$LIB/anybot-open" </dev/null >/dev/null 2>&1 &
  else
    ip=$(hostname -I 2>/dev/null | cut -d' ' -f1)
    say "next: open http://${ip:-<this computer>}:7700 now and set a password (until then anyone on this network can)"
  fi
}

# ---------- the app on a Mac: it starts at login, in the menu bar, and starts the host ----------
AGENT="$HOME/Library/LaunchAgents/com.anybot.desktop.plist"
finish_macos() {
  app="/Applications/AnyBot.app"
  [ -d "$app" ] || app="$HOME/Applications/AnyBot.app"
  [ -d "$app" ] || { say "done. Start it with: anybot   then open http://localhost:7700"; return 0; }
  if [ "$DRY" = 1 ]; then printf 'would start "%s" at login\n' "$app"; return 0; fi
  mkdir -p "$(dirname "$AGENT")"
  cat >"$AGENT" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.anybot.desktop</string>
  <key>ProgramArguments</key>
  <array><string>$app/Contents/MacOS/anybot-desktop</string><string>--background</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
EOF
  launchctl bootout "gui/$(id -u)" "$AGENT" >/dev/null 2>&1 || true
  launchctl bootstrap "gui/$(id -u)" "$AGENT" >/dev/null 2>&1 || true
  say "done: \"AnyBot\" is in Applications and starts at login (menu bar): http://localhost:7700"
}

uninstall() {
  if [ "$OS" = macos ]; then
    if [ "$DRY" = 0 ] && [ -f "$AGENT" ]; then
      launchctl bootout "gui/$(id -u)" "$AGENT" >/dev/null 2>&1 || true
      rm -f "$AGENT"
    fi
    off="$here/scripts/uninstall-mac.sh"
    if [ ! -f "$off" ] && [ "$DRY" = 0 ]; then
      tmp=$(mktemp -d "${TMPDIR:-/tmp}/anybot-install.XXXXXX") || die "cannot make a temporary folder"
      off="$tmp/uninstall-mac.sh"
      get "$SOURCE/scripts/uninstall-mac.sh" "$off" || die "cannot get $SOURCE/scripts/uninstall-mac.sh"
    fi
    run sh "$off" || die "removing AnyBot.app failed"
    [ -n "$tmp" ] && rm -rf "$tmp"
  fi
  if [ "$DRY" = 1 ]; then printf 'would remove %s and its app menu entry and service\n' "$LIB"; return 0; fi
  sd disable --now "$UNIT" >/dev/null 2>&1 || true
  for p in $(own_host); do kill "$p" 2>/dev/null || true; done
  [ "$(readlink "$CMD" 2>/dev/null)" = "$LIB/anybot-host" ] && rm -f "$CMD"
  rm -rf "$LIB"
  rm -f "$UNITS/$UNIT" "$APPS/anybot2.desktop" "$ICON/anybot2.png"
  sd daemon-reload >/dev/null 2>&1 || true
  say "AnyBot removed. Your Bots and chats are still in $DATA."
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

if [ "$MODE" = uninstall ]; then
  uninstall
  exit 0
fi

# no source folder and no program given: the published AnyBot, to use on this computer unless told otherwise
QUICK=0
if [ "$MODE" != needs ] && [ -z "$BIN$FROM" ] && ! from_source; then
  QUICK=1
  FROM=$PUBLISHED
  [ -n "$MODE" ] || MODE=app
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
# the quick way leaves the big packages for later; a hand has no page to get them from
if [ "$QUICK" = 1 ] && [ "$MODE" = app ]; then log "needs left for Manage > System: $(missing)"
else install_needs; fi
[ "$MODE" = needs ] && exit 0
if [ "$QUICK$MODE$OS" = 1appmacos ]; then install_mac_package; exit 0; fi
install_binary
screen_driver

if [ "$MODE" = app ]; then
  [ "$QUICK" = 1 ] || coding_agents
  if [ "$OS" = linux ]; then finish_linux; [ "$QUICK" = 0 ] || first_open
  elif [ -n "$SHELL_BIN" ]; then finish_macos
  else say "done. Start it with: anybot   then open http://localhost:7700"; fi
  exit 0
fi

if [ -z "$HOST" ] && [ "$INTERACTIVE" = 1 ]; then
  printf 'Host address (Enter to skip): '; read -r HOST </dev/tty || HOST=
  [ -n "$HOST" ] && { printf 'Pairing code: '; read -r CODE </dev/tty || CODE=; }
fi
if [ -n "$HOST" ] && [ -n "$CODE" ]; then
  log "join $HOST"
  if [ "$DRY" = 1 ]; then printf 'would run: %s join %s %s\n' "$LIB/anybot-host" "$HOST" "$CODE"; exit 0; fi
  exec "$LIB/anybot-host" join "$HOST" "$CODE"
fi
say "done. On the host: Manage > Machines > Add, then here: anybot join <host> <code>"
