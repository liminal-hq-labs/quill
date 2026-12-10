#!/usr/bin/env bash
# The dictionary is found beside the program after the current folder has moved (W16-124): on Windows 3.11 under DOSBox-X, QUILL.EXE and
# EN_CA.DIC are on one folder, a document is opened from another (File > Open moves the current folder there), and F7 on a misspelt word
# opens the Spelling dialog instead of saying "The spelling dictionary was not found."
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: [SHOTS=DIR] [KEEP=1] [EXPECT=missing] win16/tools/e2e-spell-folder-w31.sh [QUILL.EXE]   (default win16/out/QUILL.EXE, or $OUT_DIR/QUILL.EXE)
#
# Frames: `folder-opened` (the document from the other folder is open, typed over with "Teh quick brown fox jumpd over") and `folder-f7` (after
# F7). The check is the dialog's own pixels: the Spelling dialog is a tall window with a suggestion list, so its white list box and the
# button face around it cover far more of the middle of the screen than the one-line message box the missing dictionary gives. `EXPECT=missing`
# inverts the check, to show that a program without W16-124 fails it. The Windows 3.11 tree is copied for the run; exits 0 with a note when it
# is missing. Needs Docker, Xvfb, xdotool and ImageMagick; see docs/testing.md.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
EXE="${1:-${OUT_DIR:-$ROOT/win16/out}/QUILL.EXE}"
TREE="${W31_TREE:-$HOME/.cache/quill16-play/w31-base}"
IMAGE="${W31_IMAGE:-quill16-dosbox-x:local}"
NAME="${W31_SPELL_CONTAINER:-quill16-spell-folder-w31}"
BOOT="${BOOT:-30}"
BASE="${QUILL_LAUNCH_DIR:-$HOME/.cache/quill16-launch}"

log() { printf '[e2e-spell-folder-w31 %s] %s\n' "$(date +%H:%M:%S)" "$*" >&2; }
fail() {
	log "FAIL: $*"
	exit 1
}

if [ ! -f "$TREE/WINDOWS/WIN.COM" ]; then
	log "no Windows 3.11 tree at $TREE; skipping (set W31_TREE)"
	exit 0
fi
for t in docker xdotool Xvfb import magick python3; do command -v "$t" > /dev/null || fail "$t not found"; done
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
Xvfb ":$n" -screen 0 1280x1024x24 -ac -nolisten tcp > /dev/null 2>&1 &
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

WORK="$(mktemp -d "$BASE/run.XXXXXX")"
mkdir -p "$WORK/d/SUB" "$WORK/conf"
cp -a --reflink=auto "$TREE" "$WORK/c"
C="$WORK/c/WINDOWS"
# The tree's StartUp group opens Notepad and dials a modem; leave it out so only Quill starts.
sed -i '/^Group5=/Id' "$C/PROGMAN.INI"
cp "$EXE" "$WORK/d/QUILL.EXE"
cp "$ROOT/tests/docs/plain.qld" "$WORK/d/PLAIN.QLD"
cp "$ROOT/tests/docs/plain.qld" "$WORK/d/SUB/OTHER.QLD"
printf '[Quill]\r\nBlink=0\r\nAsYouType=0\r\nZoom=width\r\n' > "$WORK/d/QUILL.INI"
cp "$ROOT/tests/docs/en_ca.dic" "$WORK/d/EN_CA.DIC"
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
win /3 D:\\QUILL.EXE D:\\PLAIN.QLD
exit
CONF
docker rm -f "$NAME" > /dev/null 2>&1 || true
docker run -d --name "$NAME" --user "$(id -u):$(id -g)" --network host -v /tmp/.X11-unix:/tmp/.X11-unix -e DISPLAY="$DISPLAY" \
	-e SDL_AUDIODRIVER=dummy -e HOME=/tmp -v "$WORK/c:/c" -v "$WORK/d:/d" -v "$WORK/conf:/conf" --entrypoint dosbox-x \
	"$IMAGE" -conf /conf/run.conf -nomenu -fastlaunch > /dev/null
sleep "$BOOT"
[ ! -f "$WORK/d/STACK.LOG" ] || fail "QUILL.EXE ended by itself"
[ "$(docker inspect -f '{{.State.Running}}' "$NAME")" = true ] || fail "DOSBox-X is not running"
xdotool mousemove 500 400
sleep 0.5
xdotool click 1
sleep 1
shot first

# File > Open (Ctrl+O), a name with a folder: the dialog moves the current folder to D:\SUB.
xdotool key ctrl+o
sleep 2
shot folder-dialog
xdotool type --delay 80 'D:\SUB'
xdotool key Return
sleep 2
shot folder-dialog-sub
xdotool type --delay 80 'OTHER.QLD'
sleep 0.5
xdotool key Return
sleep 3
xdotool key ctrl+a
sleep 0.5
xdotool key Delete
sleep 1
xdotool type --delay 120 "Teh quick brown fox jumpd over "
sleep 2
shot folder-opened
xdotool key F7
sleep 8
shot folder-f7

# The dialog's own pixels: white (the list box and the fields) in the middle band of the screen, outside the page. The page is white too, so
# the frame before F7 is the baseline; the dialog adds a block of button face and white.
python3 -I - "$WORK/folder-opened.png" "$WORK/folder-f7.png" "${EXPECT:-found}" << 'PY' || fail "F7 did not open the Spelling dialog"
import sys
from PIL import Image

before, after = (Image.open(p).convert("RGB") for p in sys.argv[1:3])
width, height = before.size
changed = sum(1 for y in range(0, height, 2) for x in range(0, width, 2) if before.getpixel((x, y)) != after.getpixel((x, y)))
print("changed pixels (every other one):", changed)
# The one-line message box changes about 6,600 sampled pixels and the Spelling dialog about 11,000.
found = changed > 9000
sys.exit(0 if found == (sys.argv[3] != "missing") else 1)
PY
log "ok: F7 ${EXPECT:-found} the dictionary beside the program after the current folder moved"
xdotool key Escape
sleep 1
docker rm -f "$NAME" > /dev/null 2>&1 || true
[ -n "${KEEP:-}" ] || rm -rf "$WORK"
WORK=""
