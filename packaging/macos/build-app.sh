#!/usr/bin/env bash
# Baut reihenweise.app (Universal: Apple Silicon + Intel) und ein .dmg.
# Aufruf auf macOS: packaging/macos/build-app.sh <version>
set -euo pipefail
VERSION="${1:?Version fehlt}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

OUT="dist"
APP="$OUT/reihenweise.app"
rm -rf "$OUT" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

lipo -create \
  target/aarch64-apple-darwin/release/reihenweise \
  target/x86_64-apple-darwin/release/reihenweise \
  -output "$APP/Contents/MacOS/reihenweise"

sed "s/__VERSION__/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"

# Icon (.icns) aus den PNGs
ICONSET="$OUT/reihenweise.iconset"
mkdir -p "$ICONSET"
# Nur Namen, die iconutil kennt (kein 64x64): 16, 32, 128, 256, 512 jeweils mit @2x.
for s in 32 128 256 512; do cp "packaging/icons/reihenweise-$s.png" "$ICONSET/icon_${s}x${s}.png"; done
cp packaging/icons/reihenweise-64.png  "$ICONSET/icon_32x32@2x.png"
cp packaging/icons/reihenweise-256.png "$ICONSET/icon_128x128@2x.png"
cp packaging/icons/reihenweise-512.png "$ICONSET/icon_256x256@2x.png"
sips -z 16 16 packaging/icons/reihenweise-32.png --out "$ICONSET/icon_16x16.png" >/dev/null
cp packaging/icons/reihenweise-32.png "$ICONSET/icon_16x16@2x.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/reihenweise.icns"
rm -rf "$ICONSET"

# Ad-hoc-Signatur: läuft lokal, ist aber nicht notarisiert.
codesign --force --deep --sign - "$APP"

DMG="$OUT/reihenweise-$VERSION-macos-universal.dmg"
hdiutil create -volname "reihenweise" -srcfolder "$APP" -ov -format UDZO "$DMG"
echo "$DMG"
