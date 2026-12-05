#!/bin/bash
# Types the DOS zoom keys through the real INT 16h of DOSBox's keyboard, with xdotool in a virtual X server of its own.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: dos/tools/keys-x11.sh [shots-dir]
#
# Needs Xvfb, xdotool and ImageMagick's `import`, and the DOS tools (dos/tools/fetch-tools.sh); exits 0 with a note when they are missing.
# Starts an Xvfb on a free display of its own (never the desktop's: DISPLAY is set explicitly for every command, and only the PID this
# script started is stopped), runs QUILLDOS.EXE in graphics under DOSBox's x11 output and types Alt+= (83h, Zoom In), Alt+minus (82h),
# Alt+minus, Alt+= twice, Alt+0 (81h) and Alt+=, the scenario tests/scenarios/g11-real-keys.keys. The scancodes the program
# reads are DOSBox's BIOS's, so the last frame it drew before the keys that exit must be the host's, which has `Key::Alt(b'+')`,
# `Key::Alt(b'-')` and `Key::Alt(b'0')` from `quill_app::bios::decode` (tests/golden/gfx/g11-real-keys.{16,256}.final).
# It types Alt+F3 (AH 6Ah, Reveal Codes) into the graphics screen too (tests/scenarios/g18-real-keys.keys), and into the text screen, whose frames are character cells: every screen it dumps
# must be the host's, cell for cell and attribute for attribute, for tests/scenarios/m18-codes-altf3.keys.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
VENDOR="$("$HERE/tools/vendor-dir.sh" "$HERE/vendor")"
SHOTS="${1:-}"
for t in Xvfb xdotool import; do
	command -v "$t" > /dev/null || { echo "keys-x11: $t not found; skipping"; exit 0; }
done
if [ ! -f "$VENDOR/cwsdpmi/bin/CWSDSTUB.EXE" ] || [ -z "$(ls "$VENDOR"/dosbox/*/dosbox 2> /dev/null)" ]; then
	echo "keys-x11: DOS tools not present; skipping (run dos/tools/fetch-tools.sh)"
	exit 0
fi
"$HERE/build.sh" > /dev/null
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-mouse.XXXXXX")"
XPID=""
cleanup() {
	[ -z "$XPID" ] || kill "$XPID" 2> /dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT
fail() { echo "keys-x11: FAIL: $*" >&2; exit 1; }

# A display number nobody uses.
N=""
for n in $(seq 60 98); do
	if [ ! -e "/tmp/.X11-unix/X$n" ] && [ ! -e "/tmp/.X$n-lock" ]; then N=$n; break; fi
done
[ -n "$N" ] || fail "no free display"
Xvfb ":$N" -screen 0 1024x768x24 -nolisten tcp > "$WORK/xvfb.log" 2>&1 &
XPID=$!
for _ in $(seq 1 50); do [ -e "/tmp/.X11-unix/X$N" ] && break; sleep 0.2; done
[ -e "/tmp/.X11-unix/X$N" ] || fail "the virtual X server did not start"
x() { DISPLAY=":$N" "$@"; }

# The pace of the emulated program is its own, so each action is given time to be seen, drawn and dumped.
SETTLE="${MOUSE_SETTLE:-7}"
run() { # <label> <arguments> <16|256> [document, default letter.rtf] [golden, default g11-real-keys] [keys, default the zoom keys]
	local label="$1" args="$2" depth="$3" doc="${4:-letter.rtf}" golden="${5:-g11-real-keys}" keys="${6:-alt+equal alt+minus alt+minus alt+equal alt+equal alt+0 alt+equal}"
	local disk="$WORK/disk-$label" keep="$WORK/keep-$label"
	mkdir -p "$disk"
	cp "$HERE/dist/QUILLDOS.EXE" "$disk/"
	cp "$ROOT/tests/fonts/QUILLTST.FNT" "$disk/QUILL.FNT"
	cp "$ROOT/tests/docs/$doc" "$disk/$(echo "$doc" | tr '[:lower:]' '[:upper:]')"
	(
		export DISPLAY=":$N" DOS_X11=1 DOS_KEEP="$keep" DOS_TIMEOUT=300 DOS_VENDOR="$VENDOR"
		export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT'
		export DOS_CONF=$'[sdl]\nwindowresolution = 640x480'
		"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE $args $(echo "$doc" | tr '[:lower:]' '[:upper:]')" > "$WORK/$label.out" 2>&1
	) &
	local pid=$! win="" i
	for i in $(seq 1 60); do
		win="$(x xdotool search --class dosbox 2> /dev/null | head -1 || true)"
		[ -z "$win" ] || break
		sleep 1
	done
	[ -n "$win" ] || fail "$label: DOSBox's window did not appear"
	local X Y
	eval "$(x xdotool getwindowgeometry --shell "$win")"
	shot() { [ -z "$SHOTS" ] || { mkdir -p "$SHOTS"; x import -window root -crop "640x480+$X+$Y" +repage "$SHOTS/$1"; }; }
	sleep "$SETTLE"
	x xdotool windowfocus "$win" 2> /dev/null || true
	shot "$label-start.png"
	# Each key is given time to be read, drawn and dumped. DOSBox's BIOS gives the program no key at all for Alt with the keypad's plus or minus
	# (the real BIOS gives AH 4Eh and 4Ah, RBIL), so the plus is typed as Alt+= (AH 83h), which Quill reads as the same key.
	local n=0 k
	for k in $keys; do
		n=$((n + 1))
		x xdotool key "$k"; sleep "$SETTLE"
		shot "$label-$n-${k//+/-}.png"
	done
	# File > Exit by the keys (F10, End, Enter), typed after the last zoom key has been drawn.
	x xdotool key F10; sleep 2; x xdotool key End; sleep 2; x xdotool key Return
	local rc=0
	wait "$pid" || rc=$?
	[ "$rc" = 0 ] || { cat "$WORK/$label.out" >&2; fail "$label: QUILLDOS.EXE or DOSBox exited with $rc"; }
	tr -d '\r' < "$keep/DUMP.TXT" > "$WORK/$label-frames.txt"
	local total last want
	total="$(grep -c '^frame' "$WORK/$label-frames.txt")"
	# The keys that exit (F10, End, Enter) change nothing on the page, so the last frame is the page as the zoom keys left it.
	last="$(grep '^frame' "$WORK/$label-frames.txt" | tail -1 | awk '{print "crc32 " $4}')"
	want="$(cat "$ROOT/tests/golden/gfx/$golden.$depth.final")"
	[ "$last" = "$want" ] || { grep '^frame' "$WORK/$label-frames.txt" | awk '{print $1, $2, $4}' >&2; fail "$label: the last frame before the exit is '$last' and the host's is '$want' ($total frames)"; }
	echo "keys-x11: $label: the keys through INT 16h end on the host's frame ($total frames drawn)"
}

# The text screen: QUILLDOS.EXE dumps each screen as `=== screen N ===` and the host's golden for the same keys (`golden`) has the same
# frames, so the first N the program drew (the start and one for each key) are compared whole. The keys that exit come after them.
run_text() { # <label> <document> <golden scenario> <keys>
	local label="$1" doc="$2" golden="$3" keys="$4"
	local disk="$WORK/disk-$label" keep="$WORK/keep-$label"
	mkdir -p "$disk"
	cp "$HERE/dist/QUILLDOS.EXE" "$disk/"
	cp "$ROOT/tests/docs/$doc" "$disk/$(echo "$doc" | tr '[:lower:]' '[:upper:]')"
	(
		export DISPLAY=":$N" DOS_X11=1 DOS_KEEP="$keep" DOS_TIMEOUT=300 DOS_VENDOR="$VENDOR"
		export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT'
		export DOS_CONF=$'[sdl]\nwindowresolution = 640x480'
		"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE $(echo "$doc" | tr '[:lower:]' '[:upper:]')" > "$WORK/$label.out" 2>&1
	) &
	local pid=$! win=""
	for _ in $(seq 1 60); do
		win="$(x xdotool search --class dosbox 2> /dev/null | head -1 || true)"
		[ -z "$win" ] || break
		sleep 1
	done
	[ -n "$win" ] || fail "$label: DOSBox's window did not appear"
	local X Y
	eval "$(x xdotool getwindowgeometry --shell "$win")"
	shot() { [ -z "$SHOTS" ] || { mkdir -p "$SHOTS"; x import -window root -crop "640x480+$X+$Y" +repage "$SHOTS/$1"; }; }
	sleep "$SETTLE"
	x xdotool windowfocus "$win" 2> /dev/null || true
	shot "$label-start.png"
	local n=0 k
	for k in $keys; do
		n=$((n + 1))
		x xdotool key "$k"; sleep "$SETTLE"
		shot "$label-$n-${k//+/-}.png"
	done
	# File > Exit by the keys (F10, End, Enter).
	x xdotool key F10; sleep 2; x xdotool key End; sleep 2; x xdotool key Return
	local rc=0
	wait "$pid" || rc=$?
	[ "$rc" = 0 ] || { cat "$WORK/$label.out" >&2; fail "$label: QUILLDOS.EXE or DOSBox exited with $rc"; }
	tr -d '\r' < "$keep/DUMP.TXT" > "$WORK/$label-frames.txt"
	local want got frames
	frames=$((n + 1))
	# The first `frames` screens of each, from the `=== screen N ===` line to the next: the host's scenario goes on to the keys that exit.
	got="$(awk -v n="$frames" '/^=== screen /{c++} c<=n{print}' "$WORK/$label-frames.txt")"
	want="$(awk -v n="$frames" '/^=== screen /{c++} c<=n{print}' "$ROOT/tests/golden/screens/$golden.frames.txt")"
	[ "$got" = "$want" ] || { diff <(echo "$want") <(echo "$got") | head -40 >&2; fail "$label: the first $frames screens are not the host's for $golden"; }
	echo "keys-x11: $label: Alt+F3 through INT 16h gives the host's $frames screens"
}

# KEYS_ONLY=text runs the text screen's Alt+F3 check alone (the graphics runs take most of the time).
if [ "${KEYS_ONLY:-}" != text ]; then
	run g11-real-keys-12h /G16 16
	run g11-real-keys-vbe /G 256
	# Ctrl+Page Down three times, Ctrl+Page Up once (scan codes 76h and 84h): the scroll keys, from tests/scenarios/g12-real-keys.keys.
	run g12-real-keys-12h /G16 16 scroll.rtf g12-real-keys "ctrl+Next ctrl+Next ctrl+Next ctrl+Prior"
	run g12-real-keys-vbe /G 256 scroll.rtf g12-real-keys "ctrl+Next ctrl+Next ctrl+Next ctrl+Prior"
	# Ctrl+Enter (INT 16h code 0Ah, scan code 1Ch): Insert > Page Break, from tests/scenarios/g14-real-keys.keys.
	run g14-real-keys-12h /G16 16 paras3.rtf g14-real-keys "Down Right Right ctrl+Return ctrl+s"
	run g14-real-keys-vbe /G 256 paras3.rtf g14-real-keys "Down Right Right ctrl+Return ctrl+s"
	# Alt+F3 (INT 16h AL 0, AH 6Ah) on the graphics screen: the pane opens, Left and Delete take the title's bold off, Ctrl+Z puts it back and Ctrl+S saves,
	# from tests/scenarios/g18-real-keys.keys.
	run g18-real-keys-12h /G16 16 letter.rtf g18-real-keys "alt+F3 Left Delete ctrl+z ctrl+s"
	run g18-real-keys-vbe /G 256 letter.rtf g18-real-keys "alt+F3 Left Delete ctrl+z ctrl+s"
fi
# Alt+F3 (INT 16h AL 0, AH 6Ah): View > Reveal Codes' key, from tests/scenarios/m18-codes-altf3.keys; the frames are the text screen's.
run_text m18-codes-altf3 letter.rtf m18-codes-altf3 "alt+F3 Down Down alt+F3"
echo "keys-x11: ok"
