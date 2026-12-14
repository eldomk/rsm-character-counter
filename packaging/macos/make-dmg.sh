#!/bin/sh
# Builds the macOS disk image: target/packages/rsm-character-counter_<version>_<arch>.dmg
# and the auto-update archive of the app next to it:
#   rsm-character-counter_<version>_<arch>.app.tar.gz (+ .sig)
# The archive is signed when CARGO_PACKAGER_SIGN_PRIVATE_KEY (and _PASSWORD) are set, as
# for the other packages; packaging/make-latest-json.sh then adds it to latest.json.
#
# The .app gets an ad-hoc signature (no Apple Developer ID): with it, macOS no longer
# calls the downloaded app "damaged" (which only a Terminal command could get past);
# users allow it once under System Settings > Privacy & Security > "Open Anyway".
# cargo-packager's own signing is not used: it always asks codesign for a secure
# timestamp, which an ad-hoc signature cannot have.
#
# The disk image opens on a window with the app, a link to /Applications and an arrow
# between them (dmg-background.svg), and the mounted disk has the app's icon. The
# window is laid out through Finder: the first run asks to let Terminal control Finder.
#
# Run on a Mac: sh packaging/macos/make-dmg.sh
set -eu

cd "$(dirname "$0")/../.."
here=packaging/macos
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out=target/packages
volume="RSM Character Counter"
# Named after CFBundleName, so that Finder shows the translated name (Info.plist).
app_name="RSM Character Counter.app"

cargo packager --release -f app
app=$out/rsm-character-counter.app

codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"

# Auto-update archive: the signed .app in a .tar.gz (the updater replaces the installed
# .app with its content). Architecture as the updater names it (aarch64 / x86_64).
arch=$(uname -m)
[ "$arch" = arm64 ] && arch=aarch64
archive=$out/rsm-character-counter_${version}_${arch}.app.tar.gz
rm -f "$archive" "$archive.sig"
archive_dir=$(mktemp -d)
ditto "$app" "$archive_dir/$app_name"
# COPYFILE_DISABLE: no AppleDouble (._*) files, which would break the app's signature.
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$archive_dir" "$app_name"
rm -rf "$archive_dir"
if [ -n "${CARGO_PACKAGER_SIGN_PRIVATE_KEY:-}" ]; then
    cargo packager signer sign "$archive"
else
    echo "CARGO_PACKAGER_SIGN_PRIVATE_KEY is not set: $archive is not signed," \
        "so it cannot be offered as an auto-update." >&2
fi

work=$(mktemp -d)
mount=""
cleanup() {
    if [ -n "$mount" ]; then hdiutil detach "$mount" -quiet -force || true; fi
    rm -rf "$work"
}
trap cleanup EXIT

# Contents of the disk.
stage=$work/stage
mkdir -p "$stage/.background"
ditto "$app" "$stage/$app_name"
ln -s /Applications "$stage/Applications"
# Retina background: both sizes in one TIFF.
tiffutil -cathidpicheck "$here/dmg-background.png" "$here/dmg-background@2x.png" \
    -out "$stage/.background/background.tiff"
cp assets/icon.icns "$stage/.VolumeIcon.icns"

# Writable image to lay out, then compressed.
rw=$work/rw.dmg
# Room to spare for what Finder writes while laying it out.
size=$(( $(du -sm "$stage" | cut -f1) + 20 ))
hdiutil create -volname "$volume" -srcfolder "$stage" -fs HFS+ -format UDRW -size "${size}m" -ov "$rw"
mount=$(hdiutil attach "$rw" -readwrite -noverify -noautoopen | grep -o '/Volumes/.*' | tail -n 1)
[ -d "$mount" ] || { echo "Could not mount $rw" >&2; exit 1; }

# The disk's custom icon (.VolumeIcon.icns): the "has custom icon" Finder flag.
xattr -wx com.apple.FinderInfo \
    0000000000000000040000000000000000000000000000000000000000000000 "$mount"

osascript <<OSA
tell application "Finder"
    tell disk "$(basename "$mount")"
        open
        set current view of container window to icon view
        set toolbar visible of container window to false
        set statusbar visible of container window to false
        set the bounds of container window to {200, 120, 840, 548}
        set viewOptions to the icon view options of container window
        set arrangement of viewOptions to not arranged
        set icon size of viewOptions to 128
        set text size of viewOptions to 13
        set background picture of viewOptions to file ".background:background.tiff"
        set position of item "$app_name" of container window to {170, 190}
        set position of item "Applications" of container window to {470, 190}
        close
        open
        update without registering applications
        delay 2
        close
    end tell
end tell
OSA

sync
hdiutil detach "$mount" -quiet
mount=""

dmg=$out/rsm-character-counter_${version}_$(uname -m).dmg
rm -f "$dmg"
hdiutil convert "$rw" -format UDZO -imagekey zlib-level=9 -o "$dmg"
echo "Wrote $dmg"
