#!/bin/sh
# Stage the same files as DEB, then let rpmbuild calculate shared-library dependencies.
set -eu
root=$1
package=$2
version=$3
conflicts=$4
work=$(mktemp -d "$PWD/target/native/rpm.XXXXXX")
trap 'rm -rf "$work"' EXIT
touch "$root/usr/lib/anybot/rpm"
mkdir -p "$work"/BUILD "$work"/RPMS "$work"/SOURCES "$work"/SPECS "$work"/SRPMS
tar -C "$root" --exclude=DEBIAN -cf "$work/SOURCES/files.tar" .
spec=$work/SPECS/anybot.spec
cat > "$spec" <<SPEC
%global debug_package %{nil}
Name: $package
Version: $version
Release: 1
Summary: AnyBot with embedded web interface
License: Apache-2.0
Source0: files.tar
Requires: systemd
Conflicts: $conflicts
SPEC
if [ "$package" = anybot ]; then
  echo 'Requires(pre): shadow-utils' >>"$spec"
fi
cat >> "$spec" <<'SPEC'
%description
AnyBot with its web interface and native service.
%install
mkdir -p "%{buildroot}"
tar -xf "%{SOURCE0}" -C "%{buildroot}"
%files
/usr/bin/anybot
/usr/lib/anybot
SPEC
if [ "$package" = anybot ]; then
  cat >> "$spec" <<'SPEC'
/usr/lib/systemd/system/anybot*.service
%pre
if ! getent passwd anybot >/dev/null; then
  useradd --system --user-group --home-dir /var/lib/anybot --no-create-home --shell /sbin/nologin anybot || exit 1
fi
[ "$(id -u anybot)" != 0 ] && [ "$(getent passwd anybot | cut -d: -f6)" = /var/lib/anybot ] || exit 1
%post
systemctl daemon-reload
if [ "$1" -eq 1 ]; then systemctl enable --now anybot.service
else systemctl try-restart anybot.service anybot-native-hand.service; fi
%preun
if [ "$1" -eq 0 ]; then systemctl disable --now anybot.service anybot-native-hand.service; fi
%postun
systemctl daemon-reload
SPEC
else
  cat >> "$spec" <<'SPEC'
/usr/lib/systemd/user/anybot*.service
/usr/share/applications/anybot.desktop
/usr/share/pixmaps/anybot.png
/etc/xdg/autostart/anybot.desktop
SPEC
fi
rpmbuild --define "_topdir $work" -bb "$spec"
for rpmfile in "$work"/RPMS/*/*.rpm; do
  rpm -qpl "$rpmfile"
  cp "$rpmfile" target/native/
done
