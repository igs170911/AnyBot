#!/bin/sh
# Install AnyBot on this Linux desktop for the current user (no root needed).
#
#   scripts/install.sh              build, install, start the host in the background
#   scripts/install.sh --uninstall  stop it and remove what was installed (the data stays; on a Mac also its
#                                   permissions and the app's settings: scripts/uninstall-mac.sh)
#
# Puts:
#   ~/.local/lib/anybot2/anybot-desktop, anybot-host      the desktop shell and, beside it, the host
#   ~/.local/share/applications/anybot2.desktop           the app menu entry "AnyBot 2" (click → the shell)
#   ~/.local/share/icons/hicolor/512x512/apps/anybot2.png its icon
#   ~/.config/systemd/user/anybot2.service                the host, started at login and kept running
# (anybot2*: the old AnyBot's own program, menu entry and icon, anybot*, are left alone.)
# The host's data is ~/.local/share/anybot (the program's default). The shell, with no
# host remembered, opens the AnyBot on this computer, starting it when it is not running.
# Without the system's WebKit/GTK development files (the desktop shell needs them, they cannot be
# built in) it installs no shell: the menu entry runs anybot-open instead, which starts the host
# when nothing answers on 7700 and opens it in the default browser. No sudo either way.
set -eu
cd "$(dirname "$0")/.."

LIB="$HOME/.local/lib/anybot2"
APPS="$HOME/.local/share/applications"
ICON="$HOME/.local/share/icons/hicolor/512x512/apps"
UNITS="$HOME/.config/systemd/user"
UNIT=anybot2.service

have() { command -v "$1" >/dev/null 2>&1; }
# a terminal of a remote desktop (VNC, xrdp) may lack XDG_RUNTIME_DIR, and systemctl --user then cannot find the user manager
sd() { have systemctl && XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" systemctl --user "$@"; }
# the pid of an installed host started by hand (the app menu without systemd), which an upgrade replaces
own_host() {
  for p in $(pgrep -u "$(id -u)" -x anybot-host 2>/dev/null); do
    case "$(readlink "/proc/$p/exe" 2>/dev/null)" in "$LIB/anybot-host"*) echo "$p" ;; esac
  done
}

if [ "$(uname)" = Darwin ]; then
  # a Mac: make desktop builds the app and puts "AnyBot 2" in 應用程式 (/Applications)
  if [ "${1:-}" = --uninstall ]; then
    exec sh scripts/uninstall-mac.sh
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

# the desktop shell (Tauri) links the system's WebKit/GTK: build it only when their dev files are here
shell=yes
have pkg-config && pkg-config --exists webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0 || shell=no

echo "== building (the first time takes a few minutes)"
mkdir -p "$LIB" "$APPS" "$ICON" "$UNITS"
# a running program keeps its file open: replace it by renaming, not by writing into it
put() { install -m 755 "$1" "$LIB/$2.new" && mv -f "$LIB/$2.new" "$LIB/$2"; }
if [ "$shell" = yes ]; then
  make --no-print-directory desktop
  echo "== installing"
  put target/desktop/release/anybot-desktop anybot-desktop
  put target/desktop/release/anybot-host anybot-host
  rm -f "$LIB/anybot-open"
  exec_line="\"$LIB/anybot-desktop\""
  wm_class=anybot-desktop
else
  echo "   (no WebKit/GTK development files here: installing without the desktop window,"
  echo "    \"AnyBot 2\" opens in your browser. For the window: install webkit2gtk-4.1 and"
  echo "    libsoup-3.0 development packages, then run make install again.)"
  make --no-print-directory release
  echo "== installing"
  put target/release/anybot anybot-host
  rm -f "$LIB/anybot-desktop"
  cat >"$LIB/anybot-open.new" <<'EOF'
#!/bin/sh
# "AnyBot 2" without the desktop window: start the host if nothing answers, open it in the browser.
url=http://127.0.0.1:7700/
up() { (exec 3<>/dev/tcp/127.0.0.1/7700) 2>/dev/null || curl -s -o /dev/null "$url"; }
if ! up; then
  nohup "$(dirname "$0")/anybot-host" >/dev/null 2>&1 &
  i=0
  while [ $i -lt 50 ] && ! up; do sleep 0.2; i=$((i + 1)); done
fi
exec xdg-open "$url"
EOF
  chmod 755 "$LIB/anybot-open.new" && mv -f "$LIB/anybot-open.new" "$LIB/anybot-open"
  exec_line="\"$LIB/anybot-open\""
  wm_class=anybot2
fi
install -m 644 desktop/icons/icon.png "$ICON/anybot2.png"
cat >"$APPS/anybot2.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=AnyBot 2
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

# the old version keeps running until it is stopped: stop our own hand-started host so the new one takes over
if ! sd is-active --quiet "$UNIT"; then
  for p in $(own_host); do
    echo "== stopping the running AnyBot 2 (pid $p) to start the new version"
    kill "$p" 2>/dev/null || true
    i=0
    while [ $i -lt 50 ] && kill -0 "$p" 2>/dev/null; do sleep 0.2; i=$((i + 1)); done
  done
fi
if ! sd is-active --quiet "$UNIT" && have ss && ss -ltn | grep -q ':7700 '; then
  sd daemon-reload && sd enable "$UNIT" || true
  echo "== done: \"AnyBot 2\" is in your app menu. Something already listens on 7700 (an AnyBot you"
  echo "   started yourself?): it was left running; the background host starts at the next login."
elif sd daemon-reload && sd enable "$UNIT" && sd restart "$UNIT"; then
  echo "== done: \"AnyBot 2\" is in your app menu. The host runs in the background (starts at login)."
else
  echo "== done: \"AnyBot 2\" is in your app menu (no systemd here: the app starts the host itself)."
  if [ -z "$(own_host)" ]; then nohup "$LIB/anybot-host" >/dev/null 2>&1 & fi
fi
