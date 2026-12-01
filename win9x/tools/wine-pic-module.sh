#!/usr/bin/env bash
# Runs QUILL32.EXE under Wine on a document with a PNG picture three ways: QUILLPIC.DLL beside it, absent, and from another build (WP-MOD-9).
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/tools/wine-pic-module.sh [--shots DIR]     (build first with win9x/build.sh)
#
# Opens `tests/docs/pictures.rtf` (a PNG picture, then a bitmap) at 640 by 480 and looks at the screen. With the module the PNG is drawn in
# colour and the status line has no message; without it the PNG is a plain grey box, the bitmap still draws, and the status line says
# once that the picture needs QUILLPIC.DLL. A copy from another build (QUILLPICB.DLL, a clean id one number off) is refused, by the module
# itself when the program is a development build and by the loader when it is a release build: the same grey box and message.
# QUILL_PICMOD_SIZE=1024x768 takes wider screenshots and counts nothing.
# Needs wine, Xvfb, xdotool, ImageMagick and Pillow; exits 0 with a note when they are missing. Uses its own display (QUILL_PICMOD_DISPLAY, default :177) and its own WINEPREFIX. Local only.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib-dist.sh"
# The caret stays solid so that screenshots are stable (`[Quill] Blink`, win9x/tools/wine-blink.sh).
export QUILL_NO_BLINK=1
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
SHOTS=""
if [ "${1:-}" = "--shots" ]; then SHOTS="$(mkdir -p "$2" && cd "$2" && pwd)"; fi
for t in wine Xvfb xdotool import; do
	command -v "$t" > /dev/null || { echo "wine-pic-module: $t not found; skipping"; exit 0; }
done
python3 -I -c "import PIL" 2> /dev/null || { echo "wine-pic-module: Pillow not found; skipping"; exit 0; }
[ -f "$HERE/dist/QUILL32.EXE" ] && [ -f "$HERE/dist/test/QUILLPICB.DLL" ] || { echo "wine-pic-module: build win9x/dist first (win9x/build.sh)" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-picmod.XXXXXX")"
export DISPLAY="${QUILL_PICMOD_DISPLAY:-:177}" WINEDEBUG=-all
export WINEPREFIX="${WINEPREFIX:-${XDG_CACHE_HOME:-$HOME/.cache}/quill-wine-picture}"
unset WINEARCH WAYLAND_DISPLAY
XPID=""
WPID=""
cleanup() {
	[ -z "$WPID" ] || kill "$WPID" 2> /dev/null || true
	wineserver -k 2> /dev/null || true
	[ -z "$XPID" ] || kill "$XPID" 2> /dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT
fail() { echo "wine-pic-module: FAIL: $*" >&2; exit 1; }
[ -d "$WINEPREFIX/drive_c" ] || wineboot --init > /dev/null 2>&1 || true
SIZE="${QUILL_PICMOD_SIZE:-640x480}"
Xvfb "$DISPLAY" -screen 0 "${SIZE}x24" > /dev/null 2>&1 &
XPID=$!
sleep 2

# looks MODE SHOT: the colourful pixels in the PNG's box (the first picture of the page: x 90 to 160, y 200 to 260) and the dark pixels in
# the status line's message pane (x 4 to 80, y 452 to 470).
looks() {
	python3 -I - "$1" << 'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
px = im.load()
colour = sum(1 for y in range(200, 261) for x in range(90, 161) if max(px[x, y]) - min(px[x, y]) > 120)
dark = sum(1 for y in range(452, 471) for x in range(4, 81) if max(px[x, y]) < 110)
print(colour, dark)
PY
}

try() { # mode: present, absent or other
	local mode="$1"
	local dir="$WORK/$mode"
	mkdir -p "$dir"
	cp "$HERE/dist/QUILL32.EXE" "$dir/QUILL32.EXE"
	case "$mode" in
	present) copy_modules "$dir" "" ;;
	absent) copy_modules "$dir" skip ;;
	other) copy_modules "$dir" other ;;
	esac
	cp "$ROOT/tests/docs/pictures.rtf" "$dir/PICTURES.RTF"
	(cd "$dir" && QUILL_PIC_MODULE="" wine QUILL32.EXE PICTURES.RTF > /dev/null 2>&1) &
	WPID=$!
	for _ in $(seq 1 40); do
		sleep 2
		if xdotool search --name Quill > /dev/null 2>&1; then break; fi
	done
	sleep 5
	import -window root "$WORK/$mode.png"
	if [ -n "$SHOTS" ]; then cp "$WORK/$mode.png" "$SHOTS/picture-module-$mode.png"; fi
	kill "$WPID" 2> /dev/null || true
	wineserver -k 2> /dev/null || true
	WPID=""
	sleep 1
	looks "$WORK/$mode.png"
}

# QUILL_PICMOD_SIZE=1024x768 (say) only takes the three screenshots, wide enough to read the whole message; the counts are for 640 by 480.
if [ "$SIZE" != 640x480 ]; then
	for mode in present absent other; do try "$mode" > /dev/null; done
	echo "wine-pic-module: screenshots at $SIZE taken (nothing counted)"
	exit 0
fi
read -r colour dark <<< "$(try present)"
echo "wine-pic-module: present: $colour colourful pixels in the PNG's box, $dark dark pixels in the message pane"
[ "$colour" -gt 200 ] || fail "with QUILLPIC.DLL beside it the PNG did not draw"
[ "$dark" -eq 0 ] || fail "with the module there is a message on the status line"

read -r colour dark <<< "$(try absent)"
echo "wine-pic-module: absent: $colour colourful pixels in the PNG's box, $dark dark pixels in the message pane"
[ "$colour" -eq 0 ] || fail "with no QUILLPIC.DLL the PNG drew"
[ "$dark" -gt 20 ] || fail "with no QUILLPIC.DLL the status line says nothing"

read -r colour dark <<< "$(try other)"
echo "wine-pic-module: from another build: $colour colourful pixels in the PNG's box, $dark dark pixels in the message pane"
[ "$colour" -eq 0 ] && [ "$dark" -gt 20 ] || fail "a module from another build was not refused"
echo "wine-pic-module: ok"
