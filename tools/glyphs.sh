#!/bin/sh
# Renders the glyphs assets/svg/icon-*.svg (Lucide's, ISC, and WebOCU Dock's) into assets/: 80px, white strokes,
# tinted when drawn and scaled down to 32-48px. Runs in the container (make glyphs).
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$ROOT/build"
for svg in "$ROOT"/assets/svg/icon-*.svg; do
    name=$(basename "$svg" .svg)
    sed 's/currentColor/#ffffff/g' "$svg" > "$ROOT/build/$name.svg"
    rsvg-convert -w 80 -h 80 "$ROOT/build/$name.svg" -o "$ROOT/assets/$name.png"
done
ls "$ROOT/assets"
