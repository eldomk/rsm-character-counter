#!/bin/sh
# Writes target/packages/latest.json, the auto-update manifest of a release.
#
# Run after building the packages with the signing key set
# (CARGO_PACKAGER_SIGN_PRIVATE_KEY), so that each has its .sig file next to it:
#   target/packages/rsm-character-counter_<version>_x64-setup.exe(.sig)       Windows
#   target/packages/rsm-character-counter_<version>_x86_64.AppImage(.sig)     Linux
#   target/packages/rsm-character-counter_<version>_<arch>.app.tar.gz(.sig)   macOS
# The macOS archives (aarch64 and/or x86_64, from packaging/macos/make-dmg.sh on a Mac)
# are copied here first; any that are missing are left out, with a warning.
# Then upload latest.json to the release together with the packages (the .sig files are
# not needed there: their content is in latest.json).
#
# Usage: packaging/make-latest-json.sh [version]   (default: the version in Cargo.toml)
set -eu

cd "$(dirname "$0")/.."
version=${1:-$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)}
repo=https://github.com/eldomk/rsm-character-counter
dir=target/packages
exe=rsm-character-counter_${version}_x64-setup.exe
appimage=rsm-character-counter_${version}_x86_64.AppImage

for file in "$exe" "$appimage"; do
    for f in "$dir/$file" "$dir/$file.sig"; do
        if [ ! -f "$f" ]; then
            echo "Missing $f" >&2
            exit 1
        fi
    done
done

# The signatures are single-line base64, safe to put in JSON as is.
sig() { tr -d '\r\n' < "$dir/$1.sig"; }

# One "platforms" entry: key, file, format.
entry() {
    printf '    "%s": {\n' "$1"
    printf '      "url": "%s/releases/download/v%s/%s",\n' "$repo" "$version" "$2"
    printf '      "signature": "%s",\n' "$(sig "$2")"
    printf '      "format": "%s"\n' "$3"
    printf '    }'
}

entries=$(entry windows-x86_64 "$exe" nsis)
entries="$entries,
$(entry linux-x86_64 "$appimage" appimage)"
for arch in aarch64 x86_64; do
    app=rsm-character-counter_${version}_${arch}.app.tar.gz
    if [ -f "$dir/$app" ] && [ -f "$dir/$app.sig" ]; then
        entries="$entries,
$(entry "macos-$arch" "$app" app)"
    else
        echo "Note: no signed $app: macOS $arch gets no auto-update." >&2
    fi
done

cat > "$dir/latest.json" <<EOF
{
  "version": "$version",
  "pub_date": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "platforms": {
$entries
  }
}
EOF
echo "Wrote $dir/latest.json for $version"
