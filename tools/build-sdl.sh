#!/bin/sh
# Builds webosbrew/SDL-webOS (zlib licence) for the TV with the NDK, with tools/sdl-webos-shades.patch,
# into build/sdl (lib/libSDL2-2.0.so.0 and the headers). Runs in the build container (make sdl).
#
# The configure flags are those of SDL-webOS's own webOS CI, with SDL_WEBOS_BROKEN_ABI=OFF so SDL_Event
# has the upstream layout and the simulator and the TV share one set of bindings (src/sdl.rs).
set -eu

TAG=${SDL_TAG:-release-2.30.12-webos.6}
REPO=${SDL_REPO:-https://github.com/webosbrew/SDL-webOS.git}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SRC=$ROOT/build/sdl-src
OUT=$ROOT/build/sdl
PATCH=$ROOT/tools/sdl-webos-shades.patch
NDK=${WEBOS_NDK:?WEBOS_NDK is not set (run through make)}

if [ ! -d "$SRC/.git" ]; then
    git clone -q --depth 1 --branch "$TAG" "$REPO" "$SRC"
fi
cd "$SRC"
git checkout -q -- .
git apply "$PATCH"

cmake -S "$SRC" -B "$ROOT/build/sdl-build" -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE="$NDK/share/buildroot/toolchainfile.cmake" \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="$OUT" \
    -DWEBOS=ON -DSDL_WEBOS_BROKEN_ABI=OFF \
    -DSDL_OFFSCREEN=OFF -DSDL_DISKAUDIO=OFF -DSDL_DUMMYAUDIO=OFF -DSDL_DUMMYVIDEO=OFF \
    -DSDL_KMSDRM=OFF -DSDL_STATIC=OFF -DSDL_TEST=OFF \
    -DSDL_VENDOR_INFO="webOS Backport (webocu-shades)" \
    "-DCMAKE_C_FLAGS=-ffile-prefix-map=$SRC=sdl-webos"
cmake --build "$ROOT/build/sdl-build"
cmake --install "$ROOT/build/sdl-build" >/dev/null
git checkout -q -- .
ls -l "$OUT/lib/libSDL2-2.0.so.0"
