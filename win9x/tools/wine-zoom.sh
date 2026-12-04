#!/usr/bin/env bash
# Drives QUILL32.EXE under Wine on a 640 by 480 Xvfb screen and checks the zoom box at the right end of the status bar.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/tools/wine-zoom.sh [--shots DIR]     (build first with win9x/build.sh)
#
# Checks that the minus and plus buttons step the levels and grey at the ends; that the box shows the zoom the view starts with; that a click on it opens the list of levels and Escape closes it without a
# change; that choosing 75% from the list (by the keys) changes the page, the box and `[Quill] Zoom` in `QUILL.INI`; that choosing
# Page Width puts the first back; that the Page Width button and Ctrl+0 set Page Width and the button greys there; that each part shows
# its tooltip and its hint and loses both when the pointer leaves; that a click on the status bar anywhere else opens nothing; and
# that a screen too narrow for the control (under 622 pixels) leaves it out, so a click at the right end opens nothing. Needs wine, Xvfb, xdotool and ImageMagick; exits 0 with a note when
# they are missing. Uses its own display (QUILL_ZOOM_DISPLAY, default :181) and a WINEPREFIX of its own under the cache directory.
# Local only: Wine paces it.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib-dist.sh"
# The caret stays solid so that screenshots are stable (`[Quill] Blink`, win9x/tools/wine-blink.sh).
export QUILL_NO_BLINK=1
HERE="$(cd "$(dirname "$0")/.." && pwd)"
SHOTS=""
if [ "${1:-}" = "--shots" ]; then SHOTS="$(mkdir -p "$2" && cd "$2" && pwd)"; fi
IM=convert
command -v magick > /dev/null && IM="magick"
for t in wine Xvfb xdotool import compare; do
	command -v "$t" > /dev/null || { echo "wine-zoom: $t not found; skipping"; exit 0; }
done
[ -f "$HERE/dist/QUILL32.EXE" ] || { echo "wine-zoom: build win9x/dist/QUILL32.EXE first" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-zoom.XXXXXX")"
export DISPLAY="${QUILL_ZOOM_DISPLAY:-:181}" WINEDEBUG=-all
export WINEPREFIX="${WINEPREFIX:-${XDG_CACHE_HOME:-$HOME/.cache}/quill-wine-zoom}"
unset WINEARCH
INI="$WINEPREFIX/drive_c/windows/QUILL.INI"
XPID=""
WPID=""
cleanup() {
	[ -z "$WPID" ] || kill "$WPID" 2> /dev/null || true
	wineserver -k 2> /dev/null || true
	[ -z "$XPID" ] || kill "$XPID" 2> /dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT
fail() { echo "wine-zoom: FAIL: $*" >&2; exit 1; }
shot() {
	import -window root "$WORK/$1.png"
	if [ -n "$SHOTS" ]; then cp "$WORK/$1.png" "$SHOTS/quill-zoom-win32-$1.png"; fi
}
# How many pixels differ between two screenshots.
differ() { compare -metric AE "$WORK/$1.png" "$WORK/$2.png" null: 2>&1 | cut -d' ' -f1 | cut -d. -f1 || true; }
# How many pixels differ inside a box of two screenshots: A B W H X Y.
differ_box() {
	$IM "$WORK/$1.png" -crop "$3x$4+$5+$6" +repage "$WORK/ca.png"
	$IM "$WORK/$2.png" -crop "$3x$4+$5+$6" +repage "$WORK/cb.png"
	compare -metric AE "$WORK/ca.png" "$WORK/cb.png" null: 2>&1 | cut -d' ' -f1 | cut -d. -f1 || true
}
# Takes the pointer off the status bar, so no tooltip or hint is showing when a screenshot is taken.
park() {
	xdotool mousemove 300 200
	sleep 1.5
}
# The Zoom value in QUILL.INI, or "none".
ini_zoom() {
	[ -f "$INI" ] || return 0
	tr -d '\r' < "$INI" | sed -n 's/^Zoom=//p' | head -1 || true
}

[ -d "$WINEPREFIX/drive_c" ] || WINEDEBUG=-all wineboot --init > /dev/null 2>&1 || true
Xvfb "$DISPLAY" -screen 0 640x480x24 > /dev/null 2>&1 &
XPID=$!
sleep 2
rm -f "$INI"
cp "$HERE/dist/QUILL32.EXE" "$WORK/QUILL32.EXE"
copy_modules "$WORK"
(cd "$WORK" && wine QUILL32.EXE > /dev/null 2>&1) &
WPID=$!
id=""
for _ in $(seq 1 40); do
	sleep 2
	id="$(xdotool search --name Quill 2> /dev/null | head -1 || true)"
	[ -z "$id" ] || break
done
[ -n "$id" ] || fail "no Quill window"
sleep 5
xdotool windowfocus "$id" 2> /dev/null || true
# The control is the last 150 pixels or so of the status bar, the bottom 18 pixels of the 640 by 480 screen: a minus button, the box
# (as wide as `Page Width` in the system font needs, about 70 pixels), a plus button (570 to 590 less the box's slack), the Page Width
# button (602 to 624) and the margin with the size grip (624 to 640). The centres below sit inside their parts for a box 64 to 76 wide.
MINUS_X=501
BOX_X=545
PLUS_X=589
RESET_X=610
MARGIN_X=634
BOX_Y=466
# The list opens above the box, over the page's right edge.
LIST="120 150 520 330"

shot start
echo "wine-zoom: started; QUILL.INI has no Zoom: $(ini_zoom)"

# 1. A click on the box opens the list; Escape closes it and nothing changes.
xdotool mousemove "$BOX_X" "$BOX_Y" click 1
sleep 1
shot open
read -r lw lh lx ly <<< "$LIST"
[ "$(differ_box start open "$lw" "$lh" "$lx" "$ly")" -gt 500 ] || fail "a click on the zoom box opened no list"
xdotool key Escape
sleep 1
park
shot escaped
[ "$(differ start escaped)" -eq 0 ] || fail "Escape left the window changed ($(differ start escaped) pixels)"
[ "$(ini_zoom)" = "" ] || fail "Escape changed the zoom"
echo "wine-zoom: a click opens the list; Escape closes it with no change"

# 2. 75%: the sixth entry (Page Width, 200, 150, 125, 100, 75).
xdotool mousemove "$BOX_X" "$BOX_Y" click 1
sleep 1
for _ in 1 2 3 4 5 6; do xdotool key Down; done
sleep 1
shot highlighted
xdotool key Return
sleep 2
park
shot z75
[ "$(ini_zoom)" = "75" ] || fail "choosing 75% left Zoom=$(ini_zoom) in QUILL.INI"
[ "$(differ_box start z75 600 300 10 130)" -gt 500 ] || fail "the page did not change at 75%"
[ "$(differ_box start z75 60 14 518 458)" -gt 50 ] || fail "the box's text did not change"
echo "wine-zoom: choosing 75% sets Zoom=75, redraws the page and the box"

# 3. The list ticks the current level: Down once and Return on the first entry goes back to Page Width.
xdotool mousemove "$BOX_X" "$BOX_Y" click 1
sleep 1
shot open75
xdotool key Down
xdotool key Return
sleep 2
park
shot width
[ "$(ini_zoom)" = "Width" ] || fail "choosing Page Width left Zoom=$(ini_zoom)"
[ "$(differ start width)" -eq 0 ] || fail "Page Width does not look like the start ($(differ start width) pixels)"
echo "wine-zoom: Page Width brings the first window back"

# 4. The buttons step through the levels: from Page Width (between 75 and 100 percent here) plus goes to 100, 125, 150 and 200, and
# minus comes back down through 150, 125, 100 and 75 to 50. At either end the button is greyed and a click does nothing.
step() {
	xdotool mousemove "$1" "$BOX_Y" click 1
	sleep 1
	park
}
step "$PLUS_X"
shot plus100
[ "$(ini_zoom)" = "100" ] || fail "plus from Page Width left Zoom=$(ini_zoom), not 100"
for want in 125 150 200; do
	step "$PLUS_X"
	[ "$(ini_zoom)" = "$want" ] || fail "plus left Zoom=$(ini_zoom), not $want"
done
shot plus-top
step "$PLUS_X"
shot plus-top-click
[ "$(differ plus-top plus-top-click)" -eq 0 ] || fail "plus at 200% changed the window"
[ "$(ini_zoom)" = "200" ] || fail "plus at 200% left Zoom=$(ini_zoom)"
for want in 150 125 100 75 50; do
	step "$MINUS_X"
	[ "$(ini_zoom)" = "$want" ] || fail "minus left Zoom=$(ini_zoom), not $want"
done
shot minus-bottom
step "$MINUS_X"
shot minus-bottom-click
[ "$(differ minus-bottom minus-bottom-click)" -eq 0 ] || fail "minus at 50% changed the window"
[ "$(ini_zoom)" = "50" ] || fail "minus at 50% left Zoom=$(ini_zoom)"
# The greyed button looks different from the live one, and a click on the margin does nothing.
[ "$(differ_box plus-top minus-bottom 20 14 492 458)" -gt 5 ] || fail "the minus button is not greyed at 50%"
step "$MARGIN_X"
[ "$(ini_zoom)" = "50" ] || fail "a click on the margin changed the zoom"
echo "wine-zoom: plus and minus step through the levels and grey at the ends"
xdotool mousemove "$BOX_X" "$BOX_Y" click 1
sleep 1
xdotool key Down
xdotool key Return
sleep 2
park
shot back-to-width
[ "$(ini_zoom)" = "Width" ] || fail "Page Width from the list left Zoom=$(ini_zoom)"
# The page's scroll position may differ after a trip through 200 percent, so only the status bar is compared.
[ "$(differ_box start back-to-width 640 18 0 462)" -eq 0 ] || fail "the status bar does not look like the start's again"

# 4b. The Page Width button: from 100 percent it sets Page Width (the first window's status bar again) and is greyed there, so a
# second click does nothing; Ctrl+0 does the same from the keyboard.
step "$PLUS_X"
[ "$(ini_zoom)" = "100" ] || fail "plus from Page Width left Zoom=$(ini_zoom), not 100"
shot live-reset
step "$RESET_X"
shot reset
[ "$(ini_zoom)" = "Width" ] || fail "the Page Width button left Zoom=$(ini_zoom)"
[ "$(differ_box start reset 640 18 0 462)" -eq 0 ] || fail "the status bar does not look like the start's after the Page Width button"
[ "$(differ_box live-reset reset 22 14 $((RESET_X - 11)) 458)" -gt 5 ] || fail "the Page Width button is not greyed at Page Width"
step "$RESET_X"
shot reset-click
[ "$(differ reset reset-click)" -eq 0 ] || fail "the greyed Page Width button changed the window"
step "$PLUS_X"
xdotool key ctrl+0
sleep 2
[ "$(ini_zoom)" = "Width" ] || fail "Ctrl+0 left Zoom=$(ini_zoom), not Width"
echo "wine-zoom: the Page Width button and Ctrl+0 set Page Width, and the button greys there"

# 4d. The zoom keys (WP-BAR-1K): Ctrl+numpad plus and minus and Ctrl+minus step through the same levels as the buttons, Ctrl+numpad 0
# is Page Width as Ctrl+0 is, and Ctrl+Insert and Shift+Insert keep copying and pasting. View > Zoom In and Zoom Out step too.
[ "$(ini_zoom)" = "Width" ] || fail "not at Page Width before the keys"
key_zoom() {
	xdotool key "$1"
	sleep 1.5
	[ "$(ini_zoom)" = "$2" ] || fail "$1 left Zoom=$(ini_zoom), not $2"
}
shot key-before
key_zoom ctrl+KP_Add 100
shot key-plus-100
key_zoom ctrl+KP_Add 125
key_zoom ctrl+KP_Subtract 100
key_zoom ctrl+minus 75
key_zoom ctrl+KP_0 Width
[ "$(differ_box start reset 640 18 0 462)" -eq 0 ] || fail "the status bar does not look like the start's after Ctrl+numpad 0"
key_zoom ctrl+KP_Add 100
key_zoom ctrl+0 Width
# Ctrl+minus steps down from Page Width (74 percent shown) to 50; Ctrl+numpad plus at 200 does nothing.
key_zoom ctrl+minus 50
key_zoom ctrl+minus 50
for want in 75 100 125 150 200 200; do key_zoom ctrl+KP_Add "$want"; done
key_zoom ctrl+0 Width
shot key-width-again
[ "$(differ_box key-before key-width-again 640 18 0 462)" -eq 0 ] || fail "a zoom key typed text or changed the status bar"
# View > Zoom In (Alt+V, I) and View > Zoom Out (Alt+V, O).
xdotool key alt+v
sleep 1
shot view-menu
xdotool key i
sleep 1.5
[ "$(ini_zoom)" = "100" ] || fail "View > Zoom In left Zoom=$(ini_zoom), not 100"
xdotool key alt+v
sleep 1
xdotool key o
sleep 1.5
[ "$(ini_zoom)" = "75" ] || fail "View > Zoom Out left Zoom=$(ini_zoom), not 75"
key_zoom ctrl+0 Width
# No key above typed a character: the page is still empty (the status bar says Col 1). Ctrl+Insert copies and Shift+Insert pastes:
# type a word, select all, copy, go to the end and paste, and the page gains the word again.
xdotool type --delay 80 quillword
sleep 1
xdotool key ctrl+a
xdotool key ctrl+Insert
xdotool key ctrl+End
sleep 1
shot before-paste
xdotool key shift+Insert
sleep 2
shot after-paste
[ "$(differ_box before-paste after-paste 600 300 10 130)" -gt 100 ] || fail "Ctrl+Insert, Shift+Insert did not copy and paste"
[ "$(ini_zoom)" = "Width" ] || fail "Ctrl+Insert or Shift+Insert changed the zoom"
xdotool key ctrl+z
sleep 1
echo "wine-zoom: Ctrl+numpad plus and minus, Ctrl+minus, Ctrl+numpad 0 and View > Zoom In and Out step like the buttons; Ctrl+Insert and Shift+Insert still copy and paste"

# 4e. Ctrl and the wheel (WM_MOUSEWHEEL with MK_CONTROL): a notch up is Zoom In, a notch down Zoom Out, about the pointer; the wheel
# alone still scrolls.
xdotool mousemove 300 250
sleep 1
shot wheel-before
xdotool keydown ctrl click 4 keyup ctrl
sleep 1.5
shot wheel-in
[ "$(ini_zoom)" = "75" ] || fail "Ctrl+wheel up left Zoom=$(ini_zoom), not 75 (the step from the 74 percent Page Width shows)"
xdotool keydown ctrl click 4 keyup ctrl
sleep 1.5
[ "$(ini_zoom)" = "100" ] || fail "Ctrl+wheel up again left Zoom=$(ini_zoom), not 100"
xdotool keydown ctrl click 5 keyup ctrl
sleep 1.5
xdotool keydown ctrl click 5 keyup ctrl
sleep 1.5
shot wheel-out
[ "$(ini_zoom)" = "50" ] || fail "Ctrl+wheel down twice left Zoom=$(ini_zoom), not 50"
xdotool click 5
sleep 1.5
shot wheel-plain
[ "$(ini_zoom)" = "50" ] || fail "the wheel alone changed the zoom"
xdotool key ctrl+0
sleep 1.5
echo "wine-zoom: Ctrl+wheel zooms one level a notch; the wheel alone does not"

# 4c. Tooltips and hints: the pointer resting on a part shows its tooltip above the status bar and its sentence in the first pane;
# moving off takes both away.
for part in MINUS BOX PLUS RESET; do
	eval "px=\$${part}_X"
	xdotool mousemove 300 200
	sleep 1
	shot "tip-before-$part"
	xdotool mousemove "$((px - 2))" "$BOX_Y" mousemove "$px" "$BOX_Y"
	sleep 3
	shot "tip-$part"
	[ "$(differ_box "tip-before-$part" "tip-$part" 200 18 0 462)" -gt 50 ] || fail "no hint in the first pane over the $part part"
	[ "$(differ_box "tip-before-$part" "tip-$part" 160 22 $((px - 130)) 436)" -gt 50 ] || fail "no tooltip above the $part part"
	xdotool mousemove 300 200
	sleep 2
	shot "tip-gone-$part"
	[ "$(differ_box "tip-before-$part" "tip-gone-$part" 640 36 0 444)" -eq 0 ] || fail "the $part part's tooltip or hint stayed after the pointer left"
done
echo "wine-zoom: each part shows its tooltip and its hint, and both go when the pointer leaves"

# 5. A click elsewhere on the status bar opens nothing.
xdotool mousemove 300 200
sleep 1
shot before-elsewhere
xdotool mousemove 60 466 click 1
sleep 1
shot elsewhere
[ "$(differ before-elsewhere elsewhere)" -eq 0 ] || fail "a click on the status bar's message pane changed the window"

# 6. A screen too narrow for the box leaves it out: the window is as wide as the screen, 520 pixels, and a click at its right end opens
# no list.
kill "$WPID" 2> /dev/null || true
WPID=""
wineserver -k 2> /dev/null || true
kill "$XPID" 2> /dev/null || true
wait "$XPID" 2> /dev/null || true
Xvfb "$DISPLAY" -screen 0 520x400x24 > /dev/null 2>&1 &
XPID=$!
sleep 2
rm -f "$INI"
(cd "$WORK" && wine QUILL32.EXE > /dev/null 2>&1) &
WPID=$!
for _ in $(seq 1 40); do
	sleep 2
	id="$(xdotool search --name Quill 2> /dev/null | head -1 || true)"
	[ -z "$id" ] || break
done
sleep 5
xdotool windowfocus "$id" 2> /dev/null || true
shot narrow
xdotool mousemove 490 386 click 1
sleep 1
shot narrow-click
[ "$(differ narrow narrow-click)" -eq 0 ] || fail "the narrow window opened a list ($(differ narrow narrow-click) pixels)"
echo "wine-zoom: a window too narrow for the box leaves it out"
echo "wine-zoom: ok"
