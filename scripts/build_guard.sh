#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" = Darwin ]] || { echo "macOS 13+ required" >&2; exit 1; }
mkdir -p dist
stage="$(mktemp -d "$PWD/dist/guard-build.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/AOS Guard.app"
mkdir -p "$app/Contents/"{MacOS,Helpers,Resources}
cargo build --locked --release -p aos-cli
cp target/release/aos "$app/Contents/Helpers/"
cp guard/macos/Info.plist "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
mkdir "$stage/Guard.iconset"
swift guard/macos/Icon.swift "$stage/Guard.iconset"
iconutil -c icns "$stage/Guard.iconset" -o "$app/Contents/Resources/Guard.icns"
swiftc -O -parse-as-library -swift-version 5 -target "$(uname -m)-apple-macos13.0" guard/macos/Guard.swift -o "$app/Contents/MacOS/AOSGuard"
codesign -fs - "$app/Contents/Helpers/aos"
codesign -fs - "$app"
codesign --verify --strict --deep "$app"
"$app/Contents/MacOS/AOSGuard" --smoke
if [[ -e 'dist/AOS Guard.app' ]]; then mv 'dist/AOS Guard.app' "$stage/old.app"; fi
mv "$app" dist/
archive="dist/AOS-Guard-macOS-$(uname -m).zip"
ditto -c -k --keepParent 'dist/AOS Guard.app' "$archive"
shasum -a 256 "$archive" > "$archive.sha256"
echo "Local ad-hoc build ready in dist/AOS Guard.app"
