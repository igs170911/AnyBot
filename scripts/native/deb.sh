#!/bin/sh
set -eu
[ "$(uname)" = Linux ] || exit 1
version=$(node -p 'require("./desktop/tauri.conf.json").version')
arch=$(dpkg --print-architecture)
mkdir -p target/native
root=$(mktemp -d "$PWD/target/native/deb.XXXXXX")
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/DEBIAN" "$root/usr/bin"
install -Dm755 target/release/anybot "$root/usr/lib/anybot/anybot-host"
case "$1" in
server)
  package=anybot
  conflicts=anybot-desktop
  deps="systemd, adduser"
  mkdir -p "$root/usr/lib/systemd/system"
  cat > "$root/usr/lib/systemd/system/anybot.service" <<'UNIT'
[Unit]
Description=AnyBot Server
After=network.target
[Service]
User=anybot
StateDirectory=anybot
StateDirectoryMode=0700
WorkingDirectory=/var/lib/anybot
ExecStart=/usr/lib/anybot/anybot-host --data /var/lib/anybot
Restart=on-failure
RestartSec=5
[Install]
WantedBy=multi-user.target
UNIT
  cat > "$root/DEBIAN/postinst" <<'SCRIPT'
#!/bin/sh
set -eu
[ "$1" = configure ] || exit 0
if ! getent passwd anybot >/dev/null; then
  adduser --system --group --no-create-home --home /var/lib/anybot anybot
fi
[ "$(id -u anybot)" != 0 ] && [ "$(getent passwd anybot | cut -d: -f6)" = /var/lib/anybot ] || exit 1
systemctl daemon-reload
if [ -z "${2:-}" ]; then systemctl enable --now anybot.service
else systemctl try-restart anybot.service; fi
SCRIPT
  cat > "$root/DEBIAN/prerm" <<'SCRIPT'
#!/bin/sh
set -eu
if [ "$1" = remove ]; then systemctl disable --now anybot.service; fi
SCRIPT
  chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
  cat > "$root/usr/bin/anybot" <<'CLI'
#!/bin/sh
case "${1:-status}" in
  status|start|stop|restart) exec systemctl "${1:-status}" anybot.service ;;
  logs) exec journalctl -u anybot.service -f ;;
  reset-password) exec runuser -u anybot -- /usr/lib/anybot/anybot-host reset-password --data /var/lib/anybot ;;
  *) exec /usr/lib/anybot/anybot-host "$@" ;;
esac
CLI
  ;;
desktop)
  package=anybot-desktop
  conflicts=anybot
  deps="systemd, libwebkit2gtk-4.1-0, libayatana-appindicator3-1, libgtk-3-0, libxdo3"
  install -Dm755 target/desktop/release/anybot-desktop "$root/usr/lib/anybot/anybot-desktop"
  install -Dm644 desktop/icons/icon.png "$root/usr/share/pixmaps/anybot.png"
  mkdir -p "$root/usr/share/applications" "$root/etc/xdg/autostart" "$root/usr/lib/systemd/user"
  cat > "$root/usr/lib/systemd/user/anybot2.service" <<'UNIT'
[Unit]
Description=AnyBot Desktop Host
After=graphical-session-pre.target
PartOf=graphical-session.target
[Service]
ExecStart=/usr/lib/anybot/anybot-host
Restart=on-failure
RestartSec=5
UNIT
  cat > "$root/usr/bin/anybot" <<'CLI'
#!/bin/sh
set -eu
case "${1:-}" in
  status|start|stop|restart) exec systemctl --user "$1" anybot2.service ;;
  logs) exec journalctl --user -u anybot2.service -f ;;
  ''|--background)
    systemctl --user start anybot2.service
    exec /usr/lib/anybot/anybot-desktop "$@" ;;
  *) exec /usr/lib/anybot/anybot-host "$@" ;;
esac
CLI
  cat > "$root/usr/share/applications/anybot.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=AnyBot
Exec=/usr/bin/anybot
Icon=anybot
Terminal=false
Categories=Utility;
ENTRY
  sed 's|^Exec=.*|Exec=/usr/bin/anybot --background|' "$root/usr/share/applications/anybot.desktop" > "$root/etc/xdg/autostart/anybot.desktop"
  ;;
*) exit 1 ;;
esac
chmod 755 "$root/usr/bin/anybot"
sh -n "$root/usr/bin/anybot"
cat > "$root/DEBIAN/control" <<EOF
Package: $package
Version: $version
Architecture: $arch
Maintainer: AnyBot
Depends: $deps
Conflicts: $conflicts
Description: AnyBot $1 with embedded web interface
EOF
out="target/native/${package}_${version}_$arch.deb"
dpkg-deb --root-owner-group --build "$root" "$out"
test "$(dpkg-deb -f "$out" Package)" = "$package"
dpkg-deb -c "$out"
