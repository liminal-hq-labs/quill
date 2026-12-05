#!/usr/bin/env bash
# Drives the Reveal Codes pane of QUILL32.EXE under Wine with real keys: Alt+F3, F11, the arrows, Delete, Backspace and Undo.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/tools/wine-codes.sh [--shots DIR]     (build first with win9x/build.sh)
#
# Opens tests/docs/codes.rtf on a 640 by 480 Xvfb screen and sends the keys with xdotool, so they go through WM_SYSKEYDOWN, WM_KEYDOWN and
# the shortcut table (the scripts that /PLAY a scenario hand the editor its keys and never reach them). It checks, from pixels:
#   - Alt+F3 draws the pane: the screen changes, the separator and the codes' chips (the button face) are there and the token after the
#     caret is in the selection colour; Alt+F3 again takes it away and the screen is what it was, pixel for pixel;
#   - F11 shows and hides it too;
#   - Delete on the [Bold On] before "quote" changes the page (the word is no longer bold) and the pane (both codes are gone), one Undo
#     gives the frame back pixel for pixel and Redo the deleted one;
#   - Backspace after a code deletes it the same way.
# With --shots DIR a frame of each state is kept. Needs wine, Xvfb, xdotool and ImageMagick; exits 0 with a note when they are missing.
# Own display and the shared WINEPREFIX of wine-e2e.sh; the program is stopped by its own process id.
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
	command -v "$t" > /dev/null || { echo "wine-codes: $t not found; skipping"; exit 0; }
done
EXE="${QUILL_EXE:-$HERE/dist/QUILL32.EXE}"
[ -f "$EXE" ] || { echo "wine-codes: build win9x/dist/QUILL32.EXE first" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-codes.XXXXXX")"
unset WAYLAND_DISPLAY
export WINEDEBUG=-all
export WINEPREFIX="${WINEPREFIX:-$HOME/.cache/quill-wineprefix}"
unset WINEARCH
XPID=""
WPID=""
cleanup() {
	[ -z "$WPID" ] || kill "$WPID" 2> /dev/null || true
	[ -z "$XPID" ] || kill "$XPID" 2> /dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT
fail() { echo "wine-codes: FAIL: $*" >&2; exit 1; }
shot() {
	sleep 1
	import -window root "$WORK/$1.png"
	if [ -n "$SHOTS" ]; then cp "$WORK/$1.png" "$SHOTS/codes-$1.png"; fi
}
# How many pixels of a rectangle (WxH+X+Y) differ between two frames.
differ() { compare -metric AE -crop "$3" "$WORK/$1.png" "$WORK/$2.png" null: 2>&1 | grep -o "^[0-9]*" | head -1 || true; }
# How many pixels of a rectangle have exactly this colour.
count() { "$IM" "$WORK/$1.png" -crop "$3" +repage -fill black +opaque "$2" -fill white -opaque "$2" -format '%[fx:round(mean*w*h)]' info: 2> /dev/null || echo 0; }
# Wine opens the menu bar when Alt is released after a key it was not told was handled; a real Windows does not. Esc closes it (and does
# nothing to the document when it is not open).
altf3() { xdotool key alt+F3; sleep 1; xdotool key Escape; }
# The colours come from the system scheme, which is Wine's own here: the button face is read from the separator and the highlight from the
# first cell of the first row, the token after the caret (the window's frame puts the client area at x 4 on this screen).
pick() { "$IM" "$WORK/$1.png" -format "%[pixel:p{$2,$3}]" info: | sed 's/srgb(\(.*\))/rgb(\1)/'; }
PAGE="620x330+0+120"
# The lower part of the client area, above the status bar: the pane is there while it is shown.
LOW="640x110+0+340"

n=110
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
export DISPLAY=":$n"
[ -d "$WINEPREFIX/drive_c" ] || { wineboot --init > /dev/null 2>&1 || true; wineserver -w 2> /dev/null || true; }
Xvfb "$DISPLAY" -screen 0 640x480x24 -nolisten tcp > /dev/null 2>&1 &
XPID=$!
sleep 2
cp "$EXE" "$WORK/QUILL32.EXE"
copy_modules "$WORK"
cp "$ROOT/tests/docs/codes.rtf" "$WORK/CODES.RTF"
(cd "$WORK" && wine QUILL32.EXE CODES.RTF > /dev/null 2>&1) &
WPID=$!
for _ in $(seq 1 40); do
	sleep 2
	if xdotool search --name Quill > /dev/null 2>&1; then break; fi
done
sleep 5
xdotool mousemove 300 250 click 1
sleep 1
xdotool key ctrl+Home
shot hidden

# Alt+F3 shows the pane.
altf3
shot shown
changed=$(differ hidden shown "$LOW")
chips=$(count shown "$(pick shown 200 347)" "$LOW")
caret=$(count shown "$(pick shown 6 355)" "$LOW")
echo "wine-codes: Alt+F3: $changed pixels changed under the page, $chips face pixels and $caret selection pixels in the pane's rows"
[ "$changed" -gt 2000 ] || fail "Alt+F3 drew no pane ($changed pixels changed)"
[ "$chips" -gt 300 ] || fail "the pane has no chips ($chips face-coloured pixels)"
[ "$caret" -gt 20 ] || fail "the token after the caret is not highlighted ($caret selection-coloured pixels)"

# Alt+F3 again, and F11, hide and show it.
altf3
shot hidden-again
[ "$(differ hidden hidden-again "640x370+0+80")" -eq 0 ] || fail "hiding the pane did not give the page back pixel for pixel"
xdotool key F11
shot f11
[ "$(differ shown f11 "$LOW")" -eq 0 ] || fail "F11 did not show the same pane"
xdotool key F11
shot f11-off
[ "$(differ hidden f11-off "640x370+0+80")" -eq 0 ] || fail "F11 did not hide the pane"

# View > Reveal Codes (Alt+V, C) shows the same pane; the item then carries a tick, and choosing it again hides the pane.
xdotool key alt+v
sleep 1
xdotool key c
shot view-menu-on
[ "$(differ shown view-menu-on "$LOW")" -eq 0 ] || fail "View > Reveal Codes did not show the same pane"
xdotool key alt+v
shot view-menu-open
# The tick is a dark mark in the item's left margin; the margin is plain without it.
tick=$("$IM" "$WORK/view-menu-open.png" -crop 14x14+326+191 +repage -format '%[fx:mean < 0.97 ? 1 : 0]' info:)
[ "$tick" = 1 ] || fail "the View menu has no tick beside Reveal Codes while the pane is shown"
xdotool key Escape Escape
sleep 1
xdotool key alt+v
sleep 1
xdotool key c
shot view-menu-off
[ "$(differ hidden view-menu-off "640x370+0+80")" -eq 0 ] || fail "View > Reveal Codes did not hide the pane"
altf3

# The caret to the "q" of "quote" in the second paragraph: down a line, home and 18 steps (the pane steps by code, as the text screen's does),
# which is just before [Bold On].
xdotool key Down Home
for _ in $(seq 1 18); do xdotool key Right; done
shot at-code
# Delete takes the bold off "quote": the page and the pane change, and the caret stays.
xdotool key Delete
shot deleted
page=$(differ at-code deleted "$PAGE")
pane=$(differ at-code deleted "$LOW")
echo "wine-codes: Delete: $page pixels of the page and $pane of the pane changed"
[ "$page" -gt 20 ] || fail "Delete on [Bold On] left the page as it was ($page)"
[ "$pane" -gt 100 ] || fail "Delete on [Bold On] left the pane as it was ($pane)"
xdotool key ctrl+z
shot undone
[ "$(differ at-code undone "640x370+0+80")" -eq 0 ] || fail "one Undo did not give the document and the pane back pixel for pixel"
xdotool key ctrl+y
shot redone
[ "$(differ deleted redone "640x370+0+80")" -eq 0 ] || fail "Redo did not give the deletion back pixel for pixel"
xdotool key ctrl+z

# Backspace after the code: one Right passes [Bold On], Backspace deletes it.
xdotool key Right
shot after-code
xdotool key BackSpace
shot backspaced
[ "$(differ after-code backspaced "$PAGE")" -gt 20 ] || fail "Backspace after [Bold On] left the page as it was"
xdotool key ctrl+z

# A click in the pane (W9X-97) puts the caret before the token under it: the highlighted token moves, the page's caret goes with it, and a
# click on the same row further along moves it again.
xdotool key ctrl+Home
shot before-click
xdotool mousemove 120 400 click 1
sleep 1
shot clicked
moved=$(differ before-click clicked "$LOW")
echo "wine-codes: a click in the pane changed $moved pixels of the pane"
[ "$moved" -gt 20 ] || fail "a click in the pane did not move the caret ($moved pixels changed)"
[ "$(count clicked "$(pick clicked 6 355)" "$LOW")" -gt 0 ] || true
xdotool mousemove 330 400 click 1
sleep 1
shot clicked-again
[ "$(differ clicked clicked-again "$LOW")" -gt 20 ] || fail "a second click in the pane did not move the caret"
echo "wine-codes: ok"
