#!/bin/sh
# Install AnyBot on this Linux desktop for the current user (no root needed).
#
#   scripts/install.sh              build, install, start the host in the background
#   scripts/install.sh --uninstall  stop it and remove what was installed (the data stays)
#
# Puts:
#   ~/.local/lib/anybot2/anybot-desktop, anybot-host      the desktop shell and, beside it, the host
#   ~/.local/share/applications/anybot2.desktop           the app menu entry "AnyBot 2" (click → the shell)
#   ~/.local/share/icons/hicolor/512x512/apps/anybot2.png its icon
#   ~/.config/systemd/user/anybot2.service                the host, started at login and kept running
# (anybot2*: the old AnyBot's own program, menu entry and icon, anybot*, are left alone.)
# The host's data is ~/.local/share/anybot (the program's default). The shell, with no
# host remembered, opens the AnyBot on this computer, starting it when it is not running.
set -eu
cd "$(dirname "$0")/.."

LIB="$HOME/.local/lib/anybot2"
APPS="$HOME/.local/share/applications"
ICON="$HOME/.local/share/icons/hicolor/512x512/apps"
UNITS="$HOME/.config/systemd/user"
UNIT=anybot2.service

have() { command -v "$1" >/dev/null 2>&1; }
sd() { have systemctl && systemctl --user "$@"; }

if [ "$(uname)" = Darwin ]; then
  # a Mac: make desktop builds the app and puts "AnyBot 2" in 應用程式 (/Applications)
  if [ "${1:-}" = --uninstall ]; then
    rm -rf "/Applications/AnyBot 2.app" "$HOME/Applications/AnyBot 2.app"
    echo "AnyBot 2 removed. Your Bots and chats are still in ~/Library/Application Support/AnyBot2."
    exit 0
  fi
  echo "== building (the first time takes a few minutes)"
  exec make --no-print-directory desktop
fi
if [ "$(uname)" != Linux ]; then
  echo "This installs on Linux and macOS."
  exit 1
fi

if [ "${1:-}" = --uninstall ]; then
  sd disable --now "$UNIT" 2>/dev/null || true
  rm -rf "$LIB"
  rm -f "$UNITS/$UNIT" "$APPS/anybot2.desktop" "$ICON/anybot2.png"
  sd daemon-reload 2>/dev/null || true
  have update-desktop-database && update-desktop-database "$APPS" 2>/dev/null || true
  echo "AnyBot 2 removed. Your Bots and chats are still in ~/.local/share/anybot."
  exit 0
fi

echo "== building (the first time takes a few minutes)"
make --no-print-directory desktop

echo "== installing"
mkdir -p "$LIB" "$APPS" "$ICON" "$UNITS"
# a running program keeps its file open: replace it by renaming, not by writing into it
for f in anybot-desktop anybot-host; do
  install -m 755 "target/desktop/release/$f" "$LIB/$f.new" && mv -f "$LIB/$f.new" "$LIB/$f"
done
install -m 644 desktop/icons/icon.png "$ICON/anybot2.png"
cat >"$APPS/anybot2.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=AnyBot 2
Comment=Your own AI bots
Comment[zh_TW]=你的 AI Bot（新版）
Exec="$LIB/anybot-desktop"
Icon=anybot2
Terminal=false
Categories=Utility;Office;
StartupWMClass=anybot-desktop
EOF
cat >"$UNITS/$UNIT" <<EOF
[Unit]
Description=AnyBot 2
After=network-online.target

[Service]
ExecStart="$LIB/anybot-host"
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
EOF
have update-desktop-database && update-desktop-database "$APPS" 2>/dev/null || true
have gtk-update-icon-cache && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

if ! sd is-active --quiet "$UNIT" && have ss && ss -ltn | grep -q ':7700 '; then
  sd daemon-reload && sd enable "$UNIT" || true
  echo "== done: \"AnyBot 2\" is in your app menu. Something already listens on 7700 (an AnyBot you"
  echo "   started yourself?): it was left running; the background host starts at the next login."
elif sd daemon-reload && sd enable "$UNIT" && sd restart "$UNIT"; then
  echo "== done: \"AnyBot 2\" is in your app menu. The host runs in the background (starts at login)."
else
  echo "== done: \"AnyBot 2\" is in your app menu (no systemd here: the app starts the host itself)."
fi
