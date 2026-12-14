#!/bin/sh
# For a release builder with Developer ID certificates and an existing notarytool profile.
set -eu
if [ "$#" != 3 ]; then
  echo "usage: sh scripts/native/sign-mac.sh <app identity> <installer identity> <notary profile>" >&2
  exit 2
fi
make desktop-build
app=target/desktop/release/bundle/macos/AnyBot.app
codesign --force --timestamp --options runtime --sign "$1" --identifier com.anybot.desktop.host "$app/Contents/MacOS/anybot-host"
codesign --force --timestamp --options runtime --sign "$1" "$app"
codesign --verify --deep --strict "$app"
sh scripts/native/mac.sh
pkg="target/native/AnyBot-$(uname -m).pkg"
signed="target/native/AnyBot-$(uname -m)-signed.pkg"
productsign --sign "$2" --timestamp "$pkg" "$signed"
pkgutil --check-signature "$signed"
xcrun notarytool submit "$signed" --keychain-profile "$3" --wait
xcrun stapler staple "$signed"
xcrun stapler validate "$signed"
spctl --assess --type install --verbose "$signed"
