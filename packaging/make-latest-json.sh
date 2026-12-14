#!/bin/sh
# Writes target/packages/latest.json, the auto-update manifest of a release.
#
# Run after building both packages with the signing key set
# (CARGO_PACKAGER_SIGN_PRIVATE_KEY), so that each has its .sig file next to it:
#   target/packages/rsm-character-counter_<version>_x64-setup.exe(.sig)
#   target/packages/rsm-character-counter_<version>_x86_64.AppImage(.sig)
# Then upload latest.json to the release together with the two packages (the .sig
# files are not needed there: their content is in latest.json).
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

cat > "$dir/latest.json" <<EOF
{
  "version": "$version",
  "pub_date": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "platforms": {
    "windows-x86_64": {
      "url": "$repo/releases/download/v$version/$exe",
      "signature": "$(sig "$exe")",
      "format": "nsis"
    },
    "linux-x86_64": {
      "url": "$repo/releases/download/v$version/$appimage",
      "signature": "$(sig "$appimage")",
      "format": "appimage"
    }
  }
}
EOF
echo "Wrote $dir/latest.json for $version"
