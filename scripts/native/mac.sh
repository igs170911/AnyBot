#!/bin/sh
set -eu
app=target/desktop/release/bundle/macos/AnyBot.app
version=$(node -p 'require("./desktop/tauri.conf.json").version')
mkdir -p target/native
work=$(mktemp -d "$PWD/target/native/pkg.XXXXXX")
trap 'rm -rf "$work"' EXIT
root=$work/root
mkdir -p "$root/Applications" "$root/usr/local/bin"
ditto "$app" "$root/Applications/AnyBot.app"
cat > "$root/usr/local/bin/anybot" <<'CLI'
#!/bin/sh
# AnyBot Desktop launcher
if [ "$#" -eq 0 ]; then exec open /Applications/AnyBot.app; fi
exec /Applications/AnyBot.app/Contents/MacOS/anybot-host "$@"
CLI
chmod 755 "$root/usr/local/bin/anybot"
pkgbuild --analyze --root "$root" "$work/components.plist"
plutil -replace 0.BundleIsRelocatable -bool false "$work/components.plist"
out="$PWD/target/native/AnyBot-$(uname -m).pkg"
pkgbuild --root "$root" --component-plist "$work/components.plist" --scripts scripts/native/mac \
  --identifier com.anybot.desktop.pkg --version "$version" --install-location / "$work/test.pkg"
pkgutil --expand-full "$work/test.pkg" "$work/expanded"
payload=$work/expanded/Payload
bundle=$payload/Applications/AnyBot.app
codesign --verify --deep --strict "$bundle"
for exe in anybot-host anybot-desktop; do
  test -x "$bundle/Contents/MacOS/$exe"
  cmp "$bundle/Contents/MacOS/$exe" "$app/Contents/MacOS/$exe"
done
test -x "$payload/usr/local/bin/anybot"
sh -n "$payload/usr/local/bin/anybot"
for script in preinstall postinstall; do
  test -x "$work/expanded/Scripts/$script"
  sh -n "$work/expanded/Scripts/$script"
done
sed -n '/^<?xml/,/^<\/dict>/p' "$work/expanded/Scripts/postinstall" | plutil -lint -
mv "$work/test.pkg" "$out"
echo "Verified local package: $out"
