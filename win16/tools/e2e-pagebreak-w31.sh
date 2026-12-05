#!/usr/bin/env bash
# Breaks the page on Windows 3.11 under DOSBox-X: Insert > Page Break from the menu and Ctrl+Enter from the keyboard, each of which has to
# split "two" and show the mark of a manual break under "tw" on the first sheet.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: [SHOTS=DIR] [KEEP=1] win16/tools/e2e-pagebreak-w31.sh [QUILL.EXE]   (default win16/out/QUILL.EXE, or $OUT_DIR/QUILL.EXE)
#
# One fresh Windows 3.11 opens tests/docs/paras3.rtf ("one", "two" and "three", one to a paragraph). The caret goes between the w and the
# o of "two"; Alt+I opens the Insert menu (`pagebreak-menu`, the Page Break item first, with Ctrl+Enter beside it) and B chooses the item.
# Ctrl+Home brings the first sheet back (`pagebreak-menu-done`): a dotted line with the words `Page break` has to be under the "tw", so the
# window differs from the frame taken before (`pagebreak-top`) by at least a line of dots (W16-123). Ctrl+Z takes the break back in one step
# (`pagebreak-undone` differs from `pagebreak-menu-done` by the line of dots) and the keys Down, Right, Right, Ctrl+Enter break it again (`pagebreak-key`):
# the key goes through WM_KEYDOWN and the shortcut table, and the frame equals the menu's. The caret blink is off, so frames can be equal.
#
# Exits 0 with a note when the Windows 3.11 tree is missing, as the launch test does. The Windows menu is driven from the keyboard.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
EXE="${1:-${OUT_DIR:-$ROOT/win16/out}/QUILL.EXE}"
TREE="${W31_TREE:-$HOME/.cache/quill16-play/w31-base}"
IMAGE="${W31_IMAGE:-quill16-dosbox-x:local}"
NAME="${W31_PAGEBREAK_CONTAINER:-quill16-pagebreak-w31}"
BOOT="${BOOT:-30}"
BASE="${QUILL_LAUNCH_DIR:-$HOME/.cache/quill16-launch}"

log() { printf '[e2e-pagebreak-w31 %s] %s\n' "$(date +%H:%M:%S)" "$*" >&2; }
fail() {
	log "FAIL: $*"
	exit 1
}

if [ ! -f "$TREE/WINDOWS/WIN.COM" ]; then
	log "no Windows 3.11 tree at $TREE; skipping (set W31_TREE)"
	exit 0
fi
for t in docker xdotool Xvfb import compare python3; do command -v "$t" > /dev/null || fail "$t not found"; done
[ -f "$EXE" ] || fail "$EXE is missing; build it with win16/build.sh"
if ! docker image inspect "$IMAGE" > /dev/null 2>&1; then
	docker build -q -t "$IMAGE" -f "$HERE/dosbox-x.Dockerfile" "$HERE" > /dev/null
fi

mkdir -p "$BASE"
WORK=""
XPID=""
cleanup() {
	set +e
	docker rm -f "$NAME" > /dev/null 2>&1
	[ -z "$XPID" ] || { kill "$XPID" 2> /dev/null && wait "$XPID" 2> /dev/null; }
	[ -n "${KEEP:-}" ] || [ -z "$WORK" ] || rm -rf "$WORK"
}
trap cleanup EXIT

# A private X server on a free display number, stopped by its own process id.
unset WAYLAND_DISPLAY XAUTHORITY
n=90
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 1024x768x24 -ac -nolisten tcp > /dev/null 2>&1 &
XPID=$!
export DISPLAY=":$n"
for _ in $(seq 1 50); do
	[ -S "/tmp/.X11-unix/X$n" ] && break
	sleep 0.1
done
[ -S "/tmp/.X11-unix/X$n" ] || fail "the virtual X server did not start"

[ -z "${SHOTS:-}" ] || { mkdir -p "$SHOTS" && SHOTS="$(cd "$SHOTS" && pwd)"; }
shot() {
	timeout 20 import -window root "$WORK/$1.png" 2> /dev/null || return 0
	[ -z "${SHOTS:-}" ] || cp "$WORK/$1.png" "$SHOTS/$1.png"
}
keep_logs() {
	[ -z "${SHOTS:-}" ] || for f in STACK.LOG PICS.LOG QUILL.INI; do [ ! -f "$WORK/d/$f" ] || cp "$WORK/d/$f" "$SHOTS/$1-$f"; done
}

# Starts Windows 3.11 with QUILL.EXE open on the test document $1 (a file of tests/docs) at the zoom $2 (what QUILL.INI holds), waits
# for the window, takes the pointer and finds the page area ($BX and $BY0: the vertical bar's x and its top).
boot() {
	WORK="$(mktemp -d "$BASE/run.XXXXXX")"
	mkdir -p "$WORK/d" "$WORK/conf"
	cp -a --reflink=auto "$TREE" "$WORK/c"
	local C="$WORK/c/WINDOWS" doc
	doc="$(basename "$1" | tr '[:lower:]' '[:upper:]')"
	# The tree's StartUp group opens Notepad and dials a modem; leave it out so only Quill starts.
	sed -i '/^Group5=/Id' "$C/PROGMAN.INI"
	cp "$EXE" "$WORK/d/QUILL.EXE"
	[ ! -f "$(dirname "$EXE")/QUILL.HLP" ] || cp "$(dirname "$EXE")/QUILL.HLP" "$WORK/d/"
	cp "$ROOT/tests/docs/$1" "$WORK/d/$doc"
	printf '[Quill]\r\nBlink=0\r\nZoom=%s\r\n' "$2" > "$WORK/d/QUILL.INI"
	# WIN.INI's run= line takes no arguments, so Windows starts from the DOS prompt with the program and its file on the command line.
	awk 'BEGIN { IGNORECASE = 1 } /^[ \t]*run[ \t]*=/ { printf "run=\r\n"; next } { print }' "$C/WIN.INI" > "$C/WIN.INI.new"
	mv "$C/WIN.INI.new" "$C/WIN.INI"
	cat > "$WORK/conf/run.conf" << CONF
[sdl]
output=surface
fullscreen=false
windowresolution=800x600
autolock=true
mouse_emulation=locked
[dosbox]
machine=svga_s3
memsize=32
[cpu]
core=normal
cputype=pentium
cycles=max
[dos]
ems=false
xms=true
umb=true
[autoexec]
@echo off
mount c /c
mount d /d
c:
set PATH=c:\\windows;c:\\utils
cd \\windows
win /3 D:\\QUILL.EXE D:\\$doc
exit
CONF
	docker rm -f "$NAME" > /dev/null 2>&1 || true
	docker run -d --name "$NAME" --user "$(id -u):$(id -g)" --network host -v /tmp/.X11-unix:/tmp/.X11-unix -e DISPLAY="$DISPLAY" \
		-e SDL_AUDIODRIVER=dummy -e HOME=/tmp -v "$WORK/c:/c" -v "$WORK/d:/d" -v "$WORK/conf:/conf" --entrypoint dosbox-x \
		"$IMAGE" -conf /conf/run.conf -nomenu -fastlaunch > /dev/null
	# Waits for Windows to start and the window to open.
	sleep "$BOOT"
	[ ! -f "$WORK/d/STACK.LOG" ] || fail "QUILL.EXE ended by itself"
	[ "$(docker inspect -f '{{.State.Running}}' "$NAME")" = true ] || fail "DOSBox-X is not running"
	# The emulator takes the host pointer on the first click and from then on passes only how far it moves; Windows scales that (a move
	# of four or more pixels goes twice as far), so the pointer is steered by looking at where it is.
	xdotool mousemove 500 400
	sleep 0.5
	xdotool click 1
	sleep 1
	shot first
	read -r BX BY0 _ < <(python3 -I "$HERE/find_vbar.py" "$WORK/first.png")
	log "vertical bar at x=$BX, page area from y=$BY0"
}


# How many pixels of the window differ between two frames.
differ() { compare -metric AE "$WORK/$1.png" "$WORK/$2.png" null: 2>&1 | grep -o "^[0-9]*" | head -1 || true; }
key() { xdotool key "$@"; sleep 1.5; }

boot paras3.rtf 100
key ctrl+Home ctrl+Home
shot pagebreak-top
key Down Right Right
key alt+i
shot pagebreak-menu
key b
key ctrl+Home ctrl+Home
shot pagebreak-menu-done
key ctrl+z
key ctrl+Home ctrl+Home
shot pagebreak-undone
key Down Right Right
key ctrl+Return
key ctrl+Home ctrl+Home
shot pagebreak-key
menu=$(differ pagebreak-top pagebreak-menu-done)
undone=$(differ pagebreak-menu-done pagebreak-undone)
keyed=$(differ pagebreak-menu-done pagebreak-key)
log "pixels that differ from the unbroken first sheet: $menu after Insert > Page Break, $undone after Undo (against the broken frame); Ctrl+Enter against the menu's: $keyed"
[ "$menu" -gt 150 ] || fail "Insert > Page Break changed no pixels of the first sheet ($menu)"
[ "$undone" -gt 150 ] || fail "Undo left the mark on the first sheet ($undone pixels differ from the broken frame)"
[ "$keyed" -eq 0 ] || fail "Ctrl+Enter did not give what the menu item gave ($keyed pixels differ)"
keep_logs pagebreak
log "ok"
