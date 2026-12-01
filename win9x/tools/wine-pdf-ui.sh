#!/usr/bin/env bash
# Drives File > Print to PDF in QUILL32.EXE under Wine, with QUILLPDF.DLL beside it and without, and takes a screenshot of each step.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/tools/wine-pdf-ui.sh [SHOT_DIR]     (needs wine, Xvfb, xdotool and ImageMagick's import; exits 0 with a note when one is missing)
#
# Present: the File menu offers Print to PDF, Ctrl+Shift+P opens the Save dialog, the name is typed and the file is written (checked with
# qpdf), and the status line says where. Absent: the File menu has the item greyed, its hint names the component, and Ctrl+Shift+P says
# so on the status line and writes nothing. The run has an X server of its own on a free display and stops only its own process ids.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib-dist.sh"
cd "$(dirname "$0")/../.."
for tool in wine Xvfb xdotool import qpdf; do
	command -v "$tool" > /dev/null || { echo "wine-pdf-ui: $tool not found; skipping"; exit 0; }
done
exe=win9x/dist/QUILL32.EXE
dll=win9x/dist/QUILLPDF.DLL
[ -f "$exe" ] && [ -f "$dll" ] || { echo "wine-pdf-ui: build win9x/dist first (win9x/build.sh)"; exit 1; }
shots="${1:-$(mktemp -d "${TMPDIR:-/tmp}/quill-pdf-ui.XXXXXX")}"
mkdir -p "$shots"
work="$(mktemp -d "${TMPDIR:-/tmp}/quill-pdf-ui-work.XXXXXX")"
export WINEPREFIX="${WINEPREFIX:-$HOME/.cache/quill-wineprefix}" WINEDEBUG=-all
unset WINEARCH WAYLAND_DISPLAY XAUTHORITY
xpid=""
wpid=""
cleanup() {
	set +e
	[ -z "$wpid" ] || { kill "$wpid" 2> /dev/null; wait "$wpid" 2> /dev/null; }
	[ -z "$xpid" ] || { kill "$xpid" 2> /dev/null; wait "$xpid" 2> /dev/null; }
	rm -rf "$work"
}
trap cleanup EXIT
fail() { echo "wine-pdf-ui: FAIL: $*" >&2; exit 1; }
n=90
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 1024x768x24 -ac -nolisten tcp > /dev/null 2>&1 &
xpid=$!
export DISPLAY=":$n"
for _ in $(seq 1 50); do
	[ -S "/tmp/.X11-unix/X$n" ] && break
	sleep 0.1
done
[ -S "/tmp/.X11-unix/X$n" ] || fail "the virtual X server did not start"

ini="$WINEPREFIX/drive_c/windows/QUILL.INI"
mkdir -p "$(dirname "$ini")"
rm -f "$ini"
cp "$exe" "$work/QUILL32.EXE"
cp tests/docs/letter.qld "$work/LETTER.QLD"
shot() { import -window root "$shots/$1.png"; }
settle() { sleep "${1:-1.5}"; }
start() { # the sample under Wine, with the window found
	(cd "$work" && exec wine QUILL32.EXE LETTER.QLD > /dev/null 2>&1) &
	wpid=$!
	for _ in $(seq 1 120); do
		xdotool search --onlyvisible --name "Quill" > /dev/null 2>&1 && break
		sleep 0.5
	done
	settle 3
}
stop() {
	xdotool key alt+F4 2> /dev/null || true
	sleep 1
	kill "$wpid" 2> /dev/null || true
	wait "$wpid" 2> /dev/null || true
	wpid=""
}

# --- the module present
cp "$dll" "$work/QUILLPDF.DLL"
copy_modules "$work"
start
xdotool key alt+f
settle 1
shot present-1-file-menu
xdotool key Escape Escape
settle 0.5
xdotool key ctrl+shift+p
settle 2
shot present-2-save-dialog
xdotool key ctrl+a
xdotool type --delay 40 'C:\users\Public\present.pdf'
xdotool key Return
settle 3
shot present-3-printed
stop
out="$WINEPREFIX/drive_c/users/Public/present.pdf"
[ -s "$out" ] || fail "present: no PDF was written to $out"
qpdf --check "$out" > /dev/null 2>&1 || fail "present: qpdf --check failed"
cp "$out" "$shots/present.pdf"
rm -f "$out"
echo "wine-pdf-ui: present: the PDF was written ($(wc -c < "$shots/present.pdf") bytes) and qpdf checks it"

# --- the module absent
rm -f "$work/QUILLPDF.DLL"
start
xdotool key alt+f
settle 1
shot absent-1-file-menu
# The item's hint shows on the status line while the pointer is over it (a greyed item cannot be reached with the arrow keys).
xdotool mousemove 130 249
sleep 0.3
xdotool mousemove 132 250
settle 0.5
shot absent-2-menu-hint
xdotool key Escape Escape
settle 0.5
xdotool key ctrl+shift+p
settle 1.5
shot absent-3-status
stop
[ ! -e "$WINEPREFIX/drive_c/users/Public/present.pdf" ] || fail "absent: a PDF was written"
echo "wine-pdf-ui: absent: nothing was written; screenshots in $shots"
