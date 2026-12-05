#!/usr/bin/env bash
# Opens and closes the Reveal Codes pane on Windows 3.11 under DOSBox-X with the real keys: Alt+F3 shows it, Left and Delete take the code before the
# title's bold, Ctrl+Z puts it back, View > Reveal Codes (Alt+V, C) and Alt+F3 hide it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: [SHOTS=DIR] [KEEP=1] win16/tools/e2e-codes-w31.sh [QUILL.EXE]   (default win16/out/QUILL.EXE, or $OUT_DIR/QUILL.EXE)
#
# One fresh Windows 3.11 opens tests/docs/letter.rtf at 100 percent with the caret at its start (the title, bold, in a heading). Frames: `codes-hidden`
# (the window as it opens), `codes-shown` (Alt+F3: the page's area is shorter, the pane stands under it with its separator and chips),
# `codes-left` (Left stepped to the code before the title's bold), `codes-deleted` (Delete took the bold off the title: the page and the pane changed),
# `codes-undone` (Ctrl+Z gave the page back: its pixels equal `codes-shown`'s), `codes-menu` (View > Reveal Codes by the menu hid the pane: the
# window above the status bar equals `codes-hidden`'s) and `codes-again` (Alt+F3 showed it again and the frame equals `codes-shown`'s). `check_codes.py`
# reads the frames (W16-100): the vertical bar, which spans the page only, is shorter by the pane's rows, the pane has the separator's band, white rows and
# chips, and the stack margin is the others' (at least 2,048 bytes) with the pane drawn. The caret blink is off, so frames can be equal.
#
# Exits 0 with a note when the Windows 3.11 tree is missing, as the launch test does. The Windows menu is driven from the keyboard.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
EXE="${1:-${OUT_DIR:-$ROOT/win16/out}/QUILL.EXE}"
TREE="${W31_TREE:-$HOME/.cache/quill16-play/w31-base}"
IMAGE="${W31_IMAGE:-quill16-dosbox-x:local}"
NAME="${W31_CODES_CONTAINER:-quill16-codes-w31}"
BOOT="${BOOT:-30}"
BASE="${QUILL_LAUNCH_DIR:-$HOME/.cache/quill16-launch}"

log() { printf '[e2e-codes-w31 %s] %s\n' "$(date +%H:%M:%S)" "$*" >&2; }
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


# How many pixels of the window differ between two frames.
differ() { compare -metric AE "$WORK/$1.png" "$WORK/$2.png" null: 2>&1 | grep -o "^[0-9]*" | head -1 || true; }
key() { xdotool key "$@"; sleep 1.5; }

boot letter.rtf 100
shot codes-hidden
key alt+F3
shot codes-shown
key Left
shot codes-left
key Delete
shot codes-deleted
key ctrl+z
shot codes-undone
key alt+v
key c
key ctrl+Home
shot codes-menu
key alt+F3
key ctrl+Home
shot codes-again
python3 -I "$HERE/check_codes.py" "$WORK" "$BX" "$BY0" || fail "the frames do not show the pane (check_codes.py)"
# File > Exit: the document changed, so the question is answered with No; the stack must have kept its margin with the pane drawn.
key alt+f
key x
sleep 2
key n
sleep 5
[ -f "$WORK/d/STACK.LOG" ] || fail "no STACK.LOG after File > Exit"
python3 -I "$HERE/check_stack_log.py" "$WORK/d/STACK.LOG" || fail "the stack came too near the data with the pane drawn"
keep_logs codes
log "ok"
