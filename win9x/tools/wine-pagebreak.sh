#!/usr/bin/env bash
# Presses Ctrl+Enter in QUILL32.EXE under Wine and looks for the page break's mark on the first sheet.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/tools/wine-pagebreak.sh [--shots DIR]     (build first with win9x/build.sh)
#
# Opens tests/docs/paras3.rtf ("one", "two" and "three", one to a paragraph) on a 640 by 480 Xvfb screen, moves the caret between the w
# and the o of "two" and presses Ctrl+Enter with xdotool, so the key goes through WM_KEYDOWN and the shortcut table (the scripts that
# /PLAY a scenario hand the editor its keys and never reach it). The break splits "two" and starts the second sheet. Back at the top of the
# first sheet there must be a dotted line of grey dots under the "tw" (W9X-151): the page area differs from the top of the unbroken page by
# at least a line of dots, Undo takes the mark off again (the frame differs from the broken one by a line of dots), and Redo gives the
# broken frame back pixel for pixel. With --shots a frame at the end of
# the document, where the "o" is on the second sheet, is kept too. Needs wine, Xvfb, xdotool and
# ImageMagick's compare; exits 0 with a note when they are missing. Own display and a WINEPREFIX of its own under the cache directory.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib-dist.sh"
export QUILL_NO_BLINK=1
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
SHOTS=""
if [ "${1:-}" = "--shots" ]; then SHOTS="$(mkdir -p "$2" && cd "$2" && pwd)"; fi
IM=convert
command -v magick > /dev/null && IM="magick"
for t in wine Xvfb xdotool import compare; do
	command -v "$t" > /dev/null || { echo "wine-pagebreak: $t not found; skipping"; exit 0; }
done
EXE="${QUILL_EXE:-$HERE/dist/QUILL32.EXE}"
[ -f "$EXE" ] || { echo "wine-pagebreak: build win9x/dist/QUILL32.EXE first" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-pagebreak.XXXXXX")"
unset WAYLAND_DISPLAY
export WINEDEBUG=-all
export WINEPREFIX="${WINEPREFIX:-${XDG_CACHE_HOME:-$HOME/.cache}/quill-wine-pagebreak}"
unset WINEARCH
XPID=""
WPID=""
cleanup() {
	[ -z "$WPID" ] || kill "$WPID" 2> /dev/null || true
	WINEPREFIX="$WINEPREFIX" wineserver -k 2> /dev/null || true
	[ -z "$XPID" ] || kill "$XPID" 2> /dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT
fail() { echo "wine-pagebreak: FAIL: $*" >&2; exit 1; }
shot() {
	import -window root "$WORK/$1.png"
	if [ -n "$SHOTS" ]; then cp "$WORK/$1.png" "$SHOTS/pagebreak-$1.png"; fi
}
# How many pixels of the page area differ between two frames.
differ() { compare -metric AE -crop "620x310+0+120" "$WORK/$1.png" "$WORK/$2.png" null: 2>&1 | grep -o "^[0-9]*" | head -1 || true; }

n=100
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
export DISPLAY=":$n"
[ -d "$WINEPREFIX/drive_c" ] || { wineboot --init > /dev/null 2>&1 || true; wineserver -w 2> /dev/null || true; }
Xvfb "$DISPLAY" -screen 0 640x480x24 -nolisten tcp > /dev/null 2>&1 &
XPID=$!
sleep 2
cp "$EXE" "$WORK/QUILL32.EXE"
copy_modules "$WORK"
cp "$ROOT/tests/docs/paras3.rtf" "$WORK/PARAS3.RTF"
(cd "$WORK" && wine QUILL32.EXE PARAS3.RTF > /dev/null 2>&1) &
WPID=$!
for _ in $(seq 1 40); do
	sleep 2
	if xdotool search --name Quill > /dev/null 2>&1; then break; fi
done
sleep 5
xdotool mousemove 300 250 click 1
sleep 1
xdotool key ctrl+Home ctrl+Home
sleep 1
shot top
xdotool key Down Right Right
sleep 1
xdotool key ctrl+Return
sleep 2
xdotool key ctrl+Home ctrl+Home
sleep 2
shot broken
xdotool key ctrl+z
sleep 1
xdotool key ctrl+Home ctrl+Home
sleep 2
shot undone
xdotool key ctrl+y
sleep 1
xdotool key ctrl+Home ctrl+Home
sleep 2
shot redone
broken=$(differ top broken)
undone=$(differ broken undone)
redone=$(differ broken redone)
echo "wine-pagebreak: pixels that differ from the top of the unbroken page: $broken after Ctrl+Enter; from the broken page: $undone after Undo and $redone after Redo"
[ "$broken" -gt 150 ] || fail "Ctrl+Enter changed no pixels of the first sheet ($broken)"
[ "$undone" -gt 150 ] || fail "Undo left the mark on the first sheet ($undone pixels differ from the broken page)"
[ "$redone" -eq 0 ] || fail "Redo did not give the break back ($redone pixels differ)"
# The second sheet: the "o" is on it, so the end of the document is not on the first.
xdotool key ctrl+End
sleep 2
shot end
echo "wine-pagebreak: ok"
