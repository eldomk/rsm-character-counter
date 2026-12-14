#!/bin/sh
# Builds the macOS disk image: target/packages/rsm-character-counter_<version>_<arch>.dmg
#
# The .app gets an ad-hoc signature (no Apple Developer ID): with it, macOS no longer
# calls the downloaded app "damaged" (which only a Terminal command could get past);
# users allow it once under System Settings > Privacy & Security > "Open Anyway".
# cargo-packager's own signing is not used: it always asks codesign for a secure
# timestamp, which an ad-hoc signature cannot have.
#
# Run on a Mac: sh packaging/macos/make-dmg.sh
set -eu

cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out=target/packages

cargo packager --release -f app
app=$out/rsm-character-counter.app

codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"

# Disk image with the app and a link to /Applications to drag it onto.
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/$(basename "$app")"
ln -s /Applications "$stage/Applications"
dmg=$out/rsm-character-counter_${version}_$(uname -m).dmg
rm -f "$dmg"
hdiutil create -volname "RSM Character Counter" -srcfolder "$stage" -format UDZO "$dmg"
echo "Wrote $dmg"
