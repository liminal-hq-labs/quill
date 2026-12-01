#!/usr/bin/env bash
# Plays the placeholder scenario on Windows 3.11 under DOSBox-X and compares every screen it writes with the host's.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: [SHOTS=DIR] [KEEP=1] win16/tools/e2e-boxes-play-w31.sh [QUILL.EXE]   (default win16/out-u/QUILL.EXE, the test build: `OUT_DIR=out-u W16_FEATURES=unicode-test win16/build.sh`)
#
# `/PLAY KEYS /DUMP OUT` plays a key script on the text grid and writes every screen, as every other build does, so the frames are compared
# with the host's (tests/golden/screens/m21-placeholders.frames.txt): the document `show.u8t` opened as UTF-8 (CORE-210, the test build
# only), its characters outside Windows-1252 shaded, the open message and the status sentences that name a character, all of which Windows
# 3.x reads from resources (the tables `UNITAB.BIN` and the strings, W16-116). Windows 3.1's `run=` line takes no arguments, so they are left
# in QUILL.CMD beside the program. Needs the same as e2e-launch-w31.sh; the tree is the owner's, so this is a manual test and exits 0 with a
# note when it is missing. W31_TREE, QUILL_BOXPLAY_DIR and W31_BOXPLAY_CONTAINER (here quill16-boxplay-w31) work the same way.

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
EXE="${1:-${OUT_DIR:-$ROOT/win16/out-u}/QUILL.EXE}"
TREE="${W31_TREE:-$HOME/.cache/quill16-play/w31-base}"
IMAGE="${W31_IMAGE:-quill16-dosbox-x:local}"
NAME="${W31_BOXPLAY_CONTAINER:-quill16-boxplay-w31}"
BOOT="${BOOT:-20}"
HOLD="${HOLD:-5}"
BASE="${QUILL_BOXPLAY_DIR:-$HOME/.cache/quill16-boxplay}"

log() { printf '[e2e-boxes-play-w31 %s] %s\n' "$(date +%H:%M:%S)" "$*" >&2; }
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
	[ -z "${SHOTS:-}" ] || for f in STACK.LOG PICS.LOG QUILL.INI SHOW.U8T; do [ ! -f "$WORK/d/$f" ] || cp "$WORK/d/$f" "$SHOTS/boxplay-$f"; done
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
{ printf '@prompt\r\n'; sed 's/$/\r/' "$ROOT/tests/scenarios/m21-placeholders.keys"; } > "$WORK/d/SCRIPT.TXT"
printf '/PLAY SCRIPT.TXT /DUMP OUT.TXT\r\n' > "$WORK/d/QUILL.CMD"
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
win /3 D:\\QUILL.EXE
exit
CONF
docker rm -f "$NAME" > /dev/null 2>&1 || true
docker run -d --name "$NAME" --user "$(id -u):$(id -g)" --network host -v /tmp/.X11-unix:/tmp/.X11-unix -e DISPLAY="$DISPLAY" \
	-e SDL_AUDIODRIVER=dummy -e HOME=/tmp -v "$WORK/c:/c" -v "$WORK/d:/d" -v "$WORK/conf:/conf" --entrypoint dosbox-x \
	"$IMAGE" -conf /conf/run.conf -nomenu -fastlaunch > /dev/null
start="$(date +%s)"


# Windows starts, plays the script, writes OUT.TXT and ends when the script has closed the window.
t=0
while [ "$t" -lt "${WAIT:-600}" ] && [ "$(docker inspect -f '{{.State.Running}}' "$NAME" 2> /dev/null)" = true ]; do
	sleep 2
	t=$((t + 2))
done
shot boxplay-end
keep_logs
[ -f "$WORK/d/OUT.TXT" ] || fail "the program wrote no OUT.TXT"
tr -d '\r' < "$WORK/d/OUT.TXT" > "$WORK/frames.txt"
diff -q "$ROOT/tests/golden/screens/m21-placeholders.frames.txt" "$WORK/frames.txt" > /dev/null || { diff "$ROOT/tests/golden/screens/m21-placeholders.frames.txt" "$WORK/frames.txt" | head -20 >&2; fail "the screens differ from the host's"; }
log "ok: all $(grep -c '^=== screen' "$WORK/frames.txt") screens equal the host's"
