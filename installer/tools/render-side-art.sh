#!/usr/bin/env bash
# Renders Quill's Windows 95 Setup side picture from its SVG master to the bitmap the installer loads.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: installer/tools/render-side-art.sh
#
# assets/installer/quill-setup-side.svg (164 x 328) becomes installer/themes/quill-classic/side.bmp: Windows BMP version 3, uncompressed,
# bottom-up, 8 bits a pixel on a 64-colour palette (no dithering, so the picture holds on a 256-colour display). Needs rsvg-convert and
# ImageMagick. Commit the SVG and the bitmap together.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SVG="$ROOT/assets/installer/quill-setup-side.svg"
OUT="$ROOT/installer/themes/quill-classic/side.bmp"
im() { if command -v magick > /dev/null; then magick "$@"; else convert "$@"; fi; }
TMP="$(mktemp -d "${TMPDIR:-/tmp}/quill-side.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
rsvg-convert -w 164 -h 328 "$SVG" -o "$TMP/side.png"
im "$TMP/side.png" -background '#070d24' -alpha remove -alpha off -colors 64 +dither -type Palette -compress None "BMP3:$OUT"
echo "render-side-art: wrote $OUT ($(stat -c %s "$OUT") bytes)"
