#!/usr/bin/env bash
# Opens a document with characters Windows-1252 lacks on Windows 3.11 under DOSBox-X, takes pictures of the boxes the window draws and closes it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: [SHOTS=DIR] [KEEP=1] win16/tools/e2e-boxes-w31.sh [QUILL.EXE]   (default win16/out-u/QUILL.EXE: the test build, `OUT_DIR=out-u W16_FEATURES=unicode-test win16/build.sh`)
#
# The test build opens a file named `*.U8T` as UTF-8 text without narrowing it to Windows-1252 (CORE-210), the one way a character outside that
# code page gets into a document before WP-UNI-4 to WP-UNI-7; the shipped QUILL.EXE has no such door. The steps, on the harness of
# e2e-openarg-w31.sh (a private virtual X server, a container of its own, the owner's Windows 3.11 tree copied to a run folder; the script
# exits 0 with a note when the tree is missing):
#
#   1. Windows starts as `win /3 D:\QUILL.EXE D:\SHOW.U8T`. The window opens and draws a box for each character the system font has no glyph for.
#   2. A click in the page and Ctrl+Home, then Down and Right keys put the caret beside a Cyrillic letter. The pictures show it; what the
#      status bar says is checked by e2e-boxes-play-w31.sh (the 800 by 600 capture does not reach the bar).
#   3. File > Exit. The document is unchanged, so it ends at once; STACK.LOG must appear, with a margin of at least 2,048 bytes between the
#      stack and the data (check_stack_log.py).
#
# Needs the same as e2e-launch-w31.sh; W31_TREE, QUILL_BOXES_DIR and W31_BOXES_CONTAINER (here quill16-boxes-w31) work the same way. A manual
# test: the tree is the owner's and is never committed. SHOTS=DIR keeps boxes-open.png, boxes-named.png, boxes-exit.png and the logs.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
EXE="${1:-${OUT_DIR:-$ROOT/win16/out-u}/QUILL.EXE}"
TREE="${W31_TREE:-$HOME/.cache/quill16-play/w31-base}"
IMAGE="${W31_IMAGE:-quill16-dosbox-x:local}"
NAME="${W31_BOXES_CONTAINER:-quill16-boxes-w31}"
BOOT="${BOOT:-20}"
OPEN_ARG="D:\\SHOW.U8T"
HOLD="${HOLD:-5}"
BASE="${QUILL_BOXES_DIR:-$HOME/.cache/quill16-boxes}"

log() { printf '[e2e-boxes-w31 %s] %s\n' "$(date +%H:%M:%S)" "$*" >&2; }
fail() {
	log "FAIL: $*"
	exit 1
}

if [ ! -f "$TREE/WINDOWS/WIN.COM" ]; then
	log "no Windows 3.11 tree at $TREE; skipping (set W31_TREE)"
	exit 0
fi
for t in docker xdotool Xvfb import cmp python3; do command -v "$t" > /dev/null || fail "$t not found"; done
[ -f "$EXE" ] || fail "$EXE is missing; build it with win16/build.sh"
if ! docker image inspect "$IMAGE" > /dev/null 2>&1; then
	docker build -q -t "$IMAGE" -f "$HERE/dosbox-x.Dockerfile" "$HERE" > /dev/null
fi

mkdir -p "$BASE"
WORK="$(mktemp -d "$BASE/run.XXXXXX")"
XPID=""
cleanup() {
	set +e
	docker rm -f "$NAME" > /dev/null 2>&1
	[ -z "$XPID" ] || { kill "$XPID" 2> /dev/null && wait "$XPID" 2> /dev/null; }
	[ -n "${KEEP:-}" ] || rm -rf "$WORK"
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
	[ -z "${SHOTS:-}" ] || for f in STACK.LOG PICS.LOG QUILL.INI SHOW.U8T; do [ ! -f "$WORK/d/$f" ] || cp "$WORK/d/$f" "$SHOTS/boxes-$f"; done
}

mkdir -p "$WORK/d" "$WORK/conf"
cp -a --reflink=auto "$TREE" "$WORK/c"
C="$WORK/c/WINDOWS"
# The tree's StartUp group opens Notepad and dials a modem; leave it out so only Quill starts.
sed -i '/^Group5=/Id' "$C/PROGMAN.INI"
cp "$EXE" "$WORK/d/QUILL.EXE"
# The caret stays steady, so every frame is the same whatever moment it is taken at ([Quill] Blink=0, W16-17).
printf '[Quill]\r\nBlink=0\r\n' > "$WORK/d/QUILL.INI"
[ ! -f "$(dirname "$EXE")/QUILL.HLP" ] || cp "$(dirname "$EXE")/QUILL.HLP" "$WORK/d/"
# The document the program is told to open.
cp "$ROOT/tests/docs/show.u8t" "$WORK/d/SHOW.U8T"
# WIN.INI's run= line takes no arguments, so Windows starts from the DOS prompt with the program and its file on the command line.
awk 'BEGIN { IGNORECASE = 1 } /^[ \t]*run[ \t]*=/ { printf "run=\r\n"; next } { print }' "$C/WIN.INI" > "$C/WIN.INI.new"
mv "$C/WIN.INI.new" "$C/WIN.INI"

cat > "$WORK/conf/run.conf" << CONF
[sdl]
output=surface
fullscreen=false
windowresolution=800x600
autolock=false
mouse_emulation=always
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
set PATH=c:\windows;c:\utils
cd \windows
win /3 D:\\QUILL.EXE ${OPEN_ARG}
exit
CONF
docker rm -f "$NAME" > /dev/null 2>&1 || true
docker run -d --name "$NAME" --user "$(id -u):$(id -g)" --network host -v /tmp/.X11-unix:/tmp/.X11-unix -e DISPLAY="$DISPLAY" \
	-e SDL_AUDIODRIVER=dummy -e HOME=/tmp -v "$WORK/c:/c" -v "$WORK/d:/d" -v "$WORK/conf:/conf" --entrypoint dosbox-x \
	"$IMAGE" -conf /conf/run.conf -nomenu -fastlaunch > /dev/null
start="$(date +%s)"


# Windows starts and the window opens. STACK.LOG appears only when the program's message loop has ended.
quit_early() {
	shot boxes-early
	keep_logs
	fail "QUILL.EXE ended by itself $(($(date +%s) - start)) s after the start (STACK.LOG: $(tr -d '\r\n' < "$WORK/d/STACK.LOG"))"
}
t=0
while [ "$t" -lt "$((BOOT + HOLD))" ]; do
	sleep 1
	t=$((t + 1))
	[ ! -f "$WORK/d/STACK.LOG" ] || quit_early
done
[ "$(docker inspect -f '{{.State.Running}}' "$NAME")" = true ] || fail "DOSBox-X is not running"
shot boxes-open

# Down to the first line of the Latin paragraph, then 22 Rights: the caret is before the first Cyrillic letter.
xdotool mousemove 400 300
sleep 0.5
xdotool click 1
sleep 0.5
xdotool key ctrl+Home
sleep 0.5
xdotool key Down
xdotool key Home
for _ in $(seq 1 22); do
	xdotool key Right
	sleep 0.2
done
sleep 1
shot boxes-named
# The document has not changed, so File > Exit ends the program without a question.
xdotool key alt+f
sleep 1
xdotool key x
t=0
while [ "$t" -lt 20 ] && [ ! -f "$WORK/d/STACK.LOG" ]; do
	sleep 1
	t=$((t + 1))
done
sleep 2
shot boxes-exit
keep_logs
[ -f "$WORK/d/STACK.LOG" ] || fail "File > Exit did not end the program (no STACK.LOG after 20 s)"
python3 "$HERE/check_stack_log.py" "$WORK/d/STACK.LOG" 2048 || fail "the stack margin is too small: $(tr -d '\r\n' < "$WORK/d/STACK.LOG")"
log "ok: the window ran with boxes on the page and ended with File > Exit; $(tr -d '\r\n' < "$WORK/d/STACK.LOG")"
