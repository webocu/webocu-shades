#!/bin/sh
# Stages the app and builds the ipk with ares-package (ares-cli-rs). Runs in the build container.
#   sh tools/package.sh <arm binary> <libSDL2-2.0.so.0> <version>
# The package: the binary, lib/libSDL2-2.0.so.0 (SDL-webOS, found through the binary's RPATH),
# scripts/ (the root helpers: autostart.sh), appinfo.json, the icons and the licences.
set -eu
BIN=$1
SDL=$2
VERSION=$3
APP_ID=${APP_ID:-webocu.shades}
NAME=webocu-shades
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NDK=${WEBOS_NDK:-/opt/arm-webos-linux-gnueabi_sdk-buildroot}
STAGE=$ROOT/build/pkg/$APP_ID

rm -rf "$ROOT/build/pkg"
mkdir -p "$STAGE/lib" "$STAGE/scripts" "$STAGE/licenses" "$ROOT/dist"
install -m 755 "$BIN" "$STAGE/$NAME"
"$NDK/bin/arm-webos-linux-gnueabi-strip" --strip-unneeded -o "$STAGE/lib/libSDL2-2.0.so.0" "$(readlink -f "$SDL")"
chmod 755 "$STAGE/lib/libSDL2-2.0.so.0"
for s in "$ROOT"/pkg/scripts/*.sh; do
    [ -f "$s" ] && install -m 755 "$s" "$STAGE/scripts/"
done
sed "s/@VERSION@/$VERSION/" "$ROOT/pkg/appinfo.json" > "$STAGE/appinfo.json"
install -m 644 "$ROOT/pkg/icon.png" "$ROOT/pkg/largeIcon.png" "$STAGE/"
install -m 644 "$ROOT/LICENSE" "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT"/pkg/licenses/*.txt "$STAGE/licenses/"

rm -f "$ROOT/dist/${APP_ID}_${VERSION}_"*.ipk
ares-package -o "$ROOT/dist" "$STAGE"
ls -l "$ROOT/dist/${APP_ID}_${VERSION}_"*.ipk
