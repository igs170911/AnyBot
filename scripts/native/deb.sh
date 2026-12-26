#!/bin/sh
set -eu
[ "$(uname)" = Linux ] || exit 1
version=$(node -p 'require("./desktop/tauri.conf.json").version')

mkdir -p target/native
root=$(mktemp -d "$PWD/target/native/deb.XXXXXX")
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/DEBIAN" "$root/usr/bin"
install -Dm755 target/release/anybot "$root/usr/lib/anybot/anybot-host"
# every service starts through it, so the host finds the person's own programs (Claude Code…)
install -m755 scripts/native/anybot-run "$root/usr/lib/anybot/anybot-run"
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
ExecStart=/usr/lib/anybot/anybot-run --data /var/lib/anybot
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
# installed with sudo: run as that person (anybot run-as), with their sign-ins and programs
if [ -z "${2:-}" ]; then /usr/bin/anybot __installed fresh
else /usr/bin/anybot __installed upgrade; fi
SCRIPT
  cat > "$root/DEBIAN/prerm" <<'SCRIPT'
#!/bin/sh
set -eu
if [ "$1" = remove ]; then systemctl disable --now anybot.service anybot-native-hand.service; fi
SCRIPT
  chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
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
ExecStart=/usr/lib/anybot/anybot-run
Restart=on-failure
RestartSec=5
UNIT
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
install -m 755 scripts/native/linux-cli "$root/usr/bin/anybot"
if [ "$1" = server ]; then
  scope=system
  data=/var/lib/anybot-hand
  target=multi-user.target
else
  scope=user
  target=graphical-session.target
  data=%h/.local/share/anybot-hand
fi
cat > "$root/usr/lib/systemd/$scope/anybot-native-hand.service" <<UNIT
[Unit]
Description=AnyBot paired hand
ConditionPathExists=$data/hand.json
[Service]
ExecStart=/usr/lib/anybot/anybot-run join --data $data
Restart=on-failure
RestartSec=5
[Install]
WantedBy=$target
UNIT
if [ "$scope" = system ]; then
  sed -i '/^\[Service\]/a User=anybot' "$root/usr/lib/systemd/$scope/anybot-native-hand.service"
else
  sed -i '/^\[Unit\]/a PartOf=graphical-session.target' "$root/usr/lib/systemd/$scope/anybot-native-hand.service"
fi
# Codex's sandbox: on Ubuntu 23.10+ an administrator has to allow bwrap (the same one rule as install.sh)
rule=$(sed -n "s/^  printf '%s' '\(printf \"abi.*\)'$/\1/p" install.sh)
[ -n "$rule" ] || { echo "install.sh has no AppArmor rule for bwrap any more" >&2; exit 1; }
[ -f "$root/DEBIAN/postinst" ] || printf '#!/bin/sh\nset -eu\n[ "$1" = configure ] || exit 0\n' > "$root/DEBIAN/postinst"
cat >> "$root/DEBIAN/postinst" <<SCRIPT
if [ "\$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = 1 ] && [ -d /etc/apparmor.d ]; then
  { $rule; } || echo "Codex's sandbox is not allowed yet: AnyBot, Manage > System > This computer" >&2
fi
SCRIPT
cat > "$root/DEBIAN/postrm" <<'SCRIPT'
#!/bin/sh
[ "$1" != remove ] && [ "$1" != purge ] || rm -f /etc/apparmor.d/anybot-bwrap
SCRIPT
chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/postrm"
sh -n "$root/DEBIAN/postinst"
sh -n "$root/usr/bin/anybot"
recommends="libreoffice-impress, libreoffice-writer, fonts-noto-cjk, at-spi2-core, python3, python3-venv, xvfb, openbox, bubblewrap"
if [ "${2:-deb}" = rpm ]; then
  sh scripts/native/rpm.sh "$root" "$package" "$version" "$conflicts"
  exit 0
fi
arch=$(dpkg --print-architecture)
# what jobs want besides (crates/core/src/needs.rs): apt and the graphical installers put these in too. Not a
# browser: AnyBot gets a Chromium itself when there is none, and Node.js and the Python packages
cat > "$root/DEBIAN/control" <<EOF
Package: $package
Version: $version
Architecture: $arch
Maintainer: AnyBot
Depends: $deps
Recommends: $recommends
Conflicts: $conflicts
Description: AnyBot $1 with embedded web interface
EOF
out="target/native/${package}_${version}_$arch.deb"
dpkg-deb --root-owner-group --build "$root" "$out"
test "$(dpkg-deb -f "$out" Package)" = "$package"
dpkg-deb -c "$out"
