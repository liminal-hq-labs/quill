#!/bin/bash
# Builds QUILLDOS.EXE, plays the editing script into it under headless DOSBox and compares its screens and its saved file with the host's.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: dos/tools/e2e.sh
#
# Needs the DOS tools (dos/tools/fetch-tools.sh); exits 0 with a note when they are missing, so a checkout without them is not
# failed. QUILLDOS.EXE writes each screen it shows to the file QUILL_DUMP names, read back from video memory, as `=== screen N ===`
# frames; they are compared with tests/golden/screens/, the host's goldens, character for character and attribute for attribute.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
VENDOR="$("$HERE/tools/vendor-dir.sh" "$HERE/vendor")"

if [ ! -f "$VENDOR/cwsdpmi/bin/CWSDSTUB.EXE" ] || [ -z "$(ls "$VENDOR"/dosbox/*/dosbox 2> /dev/null)" ]; then
	echo "e2e: DOS tools not present; skipping (run dos/tools/fetch-tools.sh)"
	exit 0
fi

# A release build, so a module of another build is refused as it is in a shipped program: the id without the dirty bit (CORE-94).
QUILL_BUILD_ID="$(($("$HERE/tools/build-id.sh") & 0x7FFFFFFF))"
export QUILL_BUILD_ID
# The program of the placeholder scenarios (m21-*, g21-*) has the test entry point that opens a `*.U8T` file as UTF-8 (CORE-210). It is built
# first, so the program the other scenarios (and `size-report.sh`) see is the one that ships.
QUILL_FEATURES=unicode-test QUILL_OUT=QUILLDOS-U.EXE "$HERE/build.sh"
"$HERE/build.sh"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-e2e.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
fail() { echo "e2e: FAIL: $*" >&2; exit 1; }

# The dialog module sits beside the program (WP-MOD-4); NO_DLG=1 leaves it off, for the scenario that has none.
put_dlg() { [ -n "${NO_DLG:-}" ] || cp "${DLG_FILE:-$HERE/dist/QUILLDLG.DMD}" "$1/"; }

export DOS_ENV='QUILL_DUMP=D:\DUMP.TXT'
export DOS_KEEP="$WORK/keep"
# Each scenario (tests/scenarios/NAME.keys) is played into QUILLDOS.EXE through AUTOTYPE; the same file is played on the host through the
# same quill-app code. Lines starting with @ are directives: @copy FILE (a test document put on the disk), @open FILE (a command-line
# argument), @mono (/MONO) and @rows 50 (/50). Everything else is key tokens; # starts a comment.
run_scenario() { # <name> <saved file on the disk or -> <golden saved file or ->
	local name="$1" saved="$2" golden="$3"
	[ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = "$name" ] || return 0
	local file="$ROOT/tests/scenarios/$name.keys"
	local disk="$WORK/disk-$name"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	local args=""
	while read -r d a; do
		case "$d" in
		@copy) cp "$ROOT/tests/docs/$a" "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]')" ;;
		@open) args="$args $a" ;;
		@mono) args="$args /MONO" ;;
		@rows) [ "$a" != 50 ] || args="$args /50" ;;
		esac
	done < <(grep '^@' "$file" | sed 's/#.*//')
	# The file dialog lists dates: the host's files are all from 2025-01-01, so the disk's are too.
	find "$disk" -type f ! -name QUILLDOS.EXE -exec touch -d '2025-01-01 00:00' {} +
	local keys
	keys="$(grep -v '^@' "$file" | sed 's/#.*//' | tr -s ' \n\t' ' ' | sed 's/^ //; s/ $//')"
	export DOS_ENV='QUILL_DUMP=D:\DUMP.TXT'
	export DOS_KEEP="$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 0.3 $keys"
	export DOS_TIMEOUT=240
	local rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE$args" > "$WORK/$name.out" || rc=$?
	[ "$rc" = 0 ] || fail "$name: QUILLDOS.EXE exited with $rc"
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/$name-frames.txt"
	# A file this run wrote has DOS's real time where the host has its fixed clock (the file dialog lists both).
	python3 "$HERE/tools/normalise-clock.py" "$WORK/$name-frames.txt" "$ROOT/tests/golden/screens/$name.frames.txt" > "$WORK/$name-norm.txt"
	mv "$WORK/$name-norm.txt" "$WORK/$name-frames.txt"
	diff -u "$ROOT/tests/golden/screens/$name.frames.txt" "$WORK/$name-frames.txt" > "$WORK/$name.diff" || { head -60 "$WORK/$name.diff" >&2; fail "$name: the screens differ from the host's"; }
	echo "e2e: $name: every screen matches the host's, character for character and attribute for attribute"
	if [ "$saved" != - ]; then
		cmp "$disk/$saved" "$ROOT/tests/golden/files/$golden" || fail "$name: the saved $saved differs from the host's"
		echo "e2e: $name: the saved $saved is byte-identical to the host's"
	fi
}

run_scenario m1-edit PLAIN.QLD m1-edit.qld
run_scenario m1-edit-50 PLAIN.QLD m1-edit.qld
# Boxes and clusters (tests/scenarios/m21-*.keys): a document with characters Windows-1252 lacks, shaded in a text cell and named on the status line,
# on 25 and 50 rows and with CP437's own letters, the host's screens.
EXE=QUILLDOS-U.EXE run_scenario m21-placeholders - -
EXE=QUILLDOS-U.EXE run_scenario m21-placeholders-50 - -
EXE=QUILLDOS-U.EXE run_scenario m21-cp437 - -
run_scenario m2-letter OUT.RTF m2-letter.rtf
run_scenario m20-french FR.RTF m20-french.rtf
run_scenario m2-mono - -
run_scenario m2-find - -
run_scenario m2-dialogs - -
run_scenario m4-about QUILL.INI m4-quill.ini
run_scenario m4-print OUT.PRN letter.print.txt
run_scenario m4-print-headers OUT.PRN headers.print.txt
run_scenario m7-picture OUT.QLD m7-picture.qld
run_scenario m15-picture-select - -
run_scenario m8-spelling QUILL.UDC m8-quill.udc
run_scenario m2-headers - -
run_scenario m2-lists - -
run_scenario m14-pagebreak-enter - -
run_scenario m14-page-break PARAS3.RTF m14-page-break.rtf
run_scenario m14-end-wrapped - -
# Reveal Codes (tests/scenarios/m18-codes-*.keys): the pane under the page, opened from View (AUTOTYPE cannot send Alt+F3, so m18-codes-altf3 is the host's
# alone and dos/tools/keys-x11.sh sends the real key), on 25 and 50 rows and in mono, stepping, typing at a slot, deleting a code (m18-codes-delete) and `CodesSize` from QUILL.INI.
run_scenario m18-codes-show - -
run_scenario m18-codes-show-50 - -
run_scenario m18-codes-show-mono - -
run_scenario m18-codes-step - -
run_scenario m18-codes-delete - -
run_scenario m18-codes-resized - -
run_scenario m14-paste-undo - -
run_scenario m14-cut-guard - -
run_scenario m10-menus - -
run_scenario m11-recent - -
run_scenario m12-confirm - -
run_scenario m12-confirm-mono - -
run_scenario m12-confirm-50 - -
# The clock (tests/scenarios/m13-clock.keys): a header with a Date and a Time field is printed to OUT.PRN. The host has no clock, so the
# screens are compared as usual and the printed line is checked here, by its shape: the date, the typed " at ", the time.
run_scenario m13-clock - -
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m13-clock ]; then
	grep -Eq '[0-9]+[/.-][0-9]+[/.-][0-9]+ at [0-9]+:[0-9][0-9]' "$WORK/disk-m13-clock/OUT.PRN" || { cat -v "$WORK/disk-m13-clock/OUT.PRN" >&2; fail "m13-clock: the printed header has no date and time"; }
	echo "e2e: m13-clock: the printed header shows the DOS date and time: $(grep -E ' at ' "$WORK/disk-m13-clock/OUT.PRN" | tr -s ' ' | tr -d '\r')"
fi

# With the mouse driver taken away (DOSBox's built-in one off) nothing breaks: the keyboard scenarios give the host's screens.
export DOS_CONF=$'[mouse]\nbuiltin_dos_mouse_driver = off'
run_scenario m1-edit PLAIN.QLD m1-edit.qld
run_scenario m10-menus - -
unset DOS_CONF

# The mouse (tests/scenarios/g8-mouse.keys, g8-mouse-gfx.keys): AUTOTYPE cannot drive a pointer, so the scenario itself goes onto the disk as
# MOUSE.TXT and QUILLDOS.EXE plays it (QUILL_MOUSE) in place of the keyboard and the INT 33h driver: keys and `@click`, `@dclick`, `@drag`,
# `@wheel` lines in order, the same steps the host plays. Text mode compares every screen with the host's; graphics compares the CRC-32 of
# every frame with the host's and with the video memory read back (the arrow is on the card and never in the shadow, so the read-back
# takes it off first).
# Puts what a scenario's directives name on the disk, as the host's `stage` puts it in its memory files: `@copy NAME [DIR\]` (a test document,
# in a folder), `@dir DIR`, `@many DIR N EXT` (files with the host's sizes and dates), `@readonly PATH` and `@stamp PATH DATE TIME`. Every
# file and folder gets the host's default date (2025-01-01 00:00) unless a `@stamp` names one, because the dialog lists dates and the disk's
# are the time of the copy. Names are upper case, as DOS shows them.
stage_disk() { # <scenario file> <disk>
	local file="$1" disk="$2" d a b c
	local up
	while read -r d a b c; do
		case "$d" in
		@copy)
			if [ -n "$b" ]; then
				up="$(echo "$b" | tr '[:lower:]' '[:upper:]' | tr '\\' '/')"
				mkdir -p "$disk/$up"
				cp "$ROOT/tests/docs/$a" "$disk/$up$(echo "$a" | tr '[:lower:]' '[:upper:]')"
			else
				cp "$ROOT/tests/docs/$a" "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]')"
			fi
			;;
		@dir) mkdir -p "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]' | tr '\\' '/')" ;;
		@many)
			up="$(echo "$a" | tr '[:lower:]' '[:upper:]' | tr '\\' '/')"
			mkdir -p "$disk/$up"
			local i m dd name
			for ((i = 0; i < b; i++)); do
				name="$disk/$up/$(printf 'F%04d' "$i").$(echo "$c" | tr '[:lower:]' '[:upper:]')"
				truncate -s $(((i * 7919) % 90000 + 1)) "$name"
				m=$(((i * 5) % 12 + 1))
				dd=$(((i * 3) % 28 + 1))
				touch -d "$(printf '%d-%02d-%02d %02d:%02d' $((2021 + i % 3)) "$m" "$dd" $((i % 24)) $((i % 60)))" "$name"
			done
			;;
		esac
	done < <(grep '^@' "$file" | sed 's/#.*//')
	# The default date for everything that was made, then the dates the scenario names.
	find "$disk" -mindepth 1 ! -name 'F[0-9][0-9][0-9][0-9].*' ! -name 'QUILLDOS.EXE' -exec touch -d '2025-01-01 00:00' {} +
	while read -r d a b c; do
		case "$d" in
		@stamp) touch -d "$b $c" "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]' | tr '\\' '/')" ;;
		@readonly) chmod a-w "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]' | tr '\\' '/')" ;;
		esac
	done < <(grep '^@' "$file" | sed 's/#.*//')
}

# A scenario played by the program itself from a file (QUILL_MOUSE), in place of the keyboard and the INT 33h driver: keys and `@click`,
# `@dclick`, `@drag`, `@wheel`, `@wait` lines in order, the same steps the host plays. AUTOTYPE cannot hold Alt or Shift with a key and
# cannot wait, so the file dialog's scenarios (Alt+N, BackTab, type-ahead after `@wait`) go this way too. The program starts in `@cwd`'s
# folder. Text mode compares every screen with the host's; <normalise> says whether today's date and time, which DOS gives to a file or
# folder the scenario makes, are replaced by the host's fixed clock first.
run_mouse_text() { # <name> <arguments> [normalise]
	local name="$1" args="$2" norm="${3:-}"
	[ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = "$name" ] || return 0
	local file="$ROOT/tests/scenarios/$name.keys"
	local disk="$WORK/disk-$name"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	# A scenario with a `@cwd` browses the disk, so the program and its script sit in the folder QUILL, out of every listing; the
	# scenario names that folder (`@dir QUILL`, `@place Quill C:\QUILL`).
	local cwd="" open="" opts="" prog="$disk" at='C:\'
	if grep -q '^@cwd' "$file"; then
		prog="$disk/QUILL"
		at='C:\QUILL\'
		mkdir -p "$prog"
	fi
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$prog/QUILLDOS.EXE"
	put_dlg "$prog"
	cp "$file" "$prog/MOUSE.TXT"
	stage_disk "$file" "$disk"
	cwd="$(grep '^@cwd' "$file" | sed 's/#.*//' | awk '{print $2}' | sed 's/^C:\\*//' || true)"
	open="$(grep '^@open' "$file" | sed 's/#.*//' | awk '{print $2}' || true)"
	if grep -q '^@mono' "$file"; then opts="$opts /MONO"; fi
	if grep -q '^@rows 50' "$file"; then opts="$opts /50"; fi
	export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT\nQUILL_MOUSE='"$at"'MOUSE.TXT'
	export DOS_KEEP="$WORK/keep"
	unset DOS_AUTOTYPE
	export DOS_TIMEOUT=900
	local rc=0
	DOS_CWD="$cwd" "$HERE/tools/dosrun.sh" "$disk" "${at}QUILLDOS.EXE $args$opts $open" > "$WORK/$name.out" || rc=$?
	[ "$rc" = 0 ] || fail "$name: QUILLDOS.EXE exited with $rc"
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/$name-frames.txt"
	if [ -n "$norm" ]; then
		# The host's clock reads 11/25/26 2:32 PM. The date and time of what the run wrote are the real ones; they take the host's.
		python3 "$HERE/tools/normalise-clock.py" "$WORK/$name-frames.txt" "$ROOT/tests/golden/screens/$name.frames.txt" > "$WORK/$name-norm.txt"
		mv "$WORK/$name-norm.txt" "$WORK/$name-frames.txt"
	fi
	# A scenario the host cannot play (the dialog module absent) records the program's own frames the first time (E2E_RECORD=1).
	if [ -n "${E2E_RECORD:-}" ] && [ ! -f "$ROOT/tests/golden/screens/$name.frames.txt" ]; then cp "$WORK/$name-frames.txt" "$ROOT/tests/golden/screens/$name.frames.txt"; fi
	diff -u "$ROOT/tests/golden/screens/$name.frames.txt" "$WORK/$name-frames.txt" > "$WORK/$name.diff" || { head -60 "$WORK/$name.diff" >&2; fail "$name: the screens differ from the host's"; }
	echo "e2e: $name: every screen matches the host's, with the keys and pointer played from a file"
}
run_mouse_text g8-mouse "LETTER.RTF"
# M22: the dialog module absent or from another build (CORE-93): the name prompt, the reason on the status line, a typed name opens its file. The frames
# are the program's own (tests/golden/screens/m22-dialog-absent.frames.txt, recorded from DOS); both runs give the same ones.
NO_DLG=1 run_mouse_text m22-dialog-absent ""
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m22-dialog-absent-otherbuild ]; then
	QUILL_BUILD_ID=$((QUILL_BUILD_ID + 1)) "$HERE/tools/build-mods.sh" --to "$WORK/other-dlg" > "$WORK/other-dlg.log" 2>&1 || { cat "$WORK/other-dlg.log" >&2; fail "m22: the other build's QUILLDLG.DMD was not built"; }
	cmp -s "$WORK/other-dlg/QUILLDLG.DMD" "$HERE/dist/QUILLDLG.DMD" && fail "m22: the other build's module is the same file"
	E2E_ONLY=m22-dialog-absent DLG_FILE="$WORK/other-dlg/QUILLDLG.DMD" run_mouse_text m22-dialog-absent ""
fi
# Check Spelling as You Type (tests/scenarios/m10-spell-text*.keys): `@spell` turns it on; after each step the program runs the whole scan, as
# the host's drain does, and the misspelt words show in the screens' attributes (a red background, reverse in mono).
run_mouse_text m10-spell-text ""
run_mouse_text m10-spell-text-mono ""
# The real idle path (no script): with `AsYouType=1` in QUILL.INI the program checks the words 0.3 s after the last key, from its wait for a
# key, and draws the screen again with the misspelt word in a red background. The keys are typed 0.8 s apart, so the quiet comes between them.
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m10-spell-idle ]; then
	disk="$WORK/disk-m10-spell-idle"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	cp "$ROOT/tests/docs/en_ca.dic" "$disk/EN_CA.DIC"
	printf '[Quill]\r\nAsYouType=1\r\n' > "$disk/QUILL.INI"
	export DOS_ENV='QUILL_DUMP=D:\DUMP.TXT'
	export DOS_KEEP="$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 0.8 T e h space q u i c k space f10 end enter right enter"
	export DOS_TIMEOUT=240
	rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE" > "$WORK/m10-spell-idle.out" || rc=$?
	[ "$rc" = 0 ] || fail "m10-spell-idle: QUILLDOS.EXE exited with $rc"
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/m10-spell-idle-frames.txt"
	# "Teh" is on screen with attribute 47 (light grey on red) under it, and "quick" is not marked.
	python3 - "$WORK/m10-spell-idle-frames.txt" <<'PY' || fail "m10-spell-idle: no screen shows the misspelt word in red"
import sys
frames = open(sys.argv[1]).read().split("=== screen ")[1:]
for frame in frames:
    text, _, attrs = frame.partition("--- attributes ---\n")
    rows, arows = text.split("\n")[1:], attrs.split("\n")
    for row, arow in zip(rows, arows):
        at = row.find("Teh quick")
        if at >= 0:
            marked = [arow[2 * i : 2 * i + 2] for i in range(at, at + 9)]
            if marked[:3] == ["47"] * 3 and marked[3] != "47" and all(m != "47" for m in marked[4:]):
                sys.exit(0)
sys.exit(1)
PY
	echo "e2e: m10-spell-idle: with no key waiting, the idle loop checked the words and \"Teh\" showed in a red background"
fi
# The file dialog (tests/scenarios/m16-*.keys): the folders, dates and sizes of a real disk, the sorting, the type-ahead, the places, Save As.
for scen in m16-open m16-open-50 m16-open-mono m16-big m16-errors; do
	run_mouse_text "$scen" "" normalise
done
run_mouse_text m16-save-as "" normalise
# Ctrl+Page Up and Ctrl+Page Down scroll the text screen without the caret (m18-scroll-keys); a Last used file kept as a relative path goes to its own
# folder in Save As (m19-last-used).
run_mouse_text m18-scroll-keys ""
# The pointer in the Reveal Codes pane on the text screen (tests/scenarios/m18-codes-mouse.keys): clicks, a drag, the separator and the wheel.
run_mouse_text m18-codes-mouse ""
run_mouse_text m19-last-used "" normalise
# The mouse in the file dialog and in the text dialogs (tests/scenarios/g8-mouse-*.keys): the cells of every part, played from a file as the
# host plays them.
for scen in g8-mouse-file g8-mouse-open; do
	run_mouse_text "$scen" "" normalise
done
run_mouse_text g8-mouse-dialogs ""
run_mouse_text g8-mouse-recover ""
# The recovery question (tests/scenarios/m17-*.keys): the old QUILL.RCV in `RECOVER\` is offered at launch in the app's own box, and
# Recover, Discard and Later are the host's, screen for screen.
for scen in m17-recover m17-recover-50 m17-discard m17-later; do
	run_mouse_text "$scen" ""
done
# Autosave and the offer, in real time: `AutosaveSeconds=3` makes the copy due three seconds after the first change, and the keys come four
# seconds apart so the keyboard is quiet when it is. The first run is cut off (a power cut: DOSBox is stopped with the program still
# running) and leaves a copy in `RECOVER\`; the second start offers it, Recover brings back the typed letters, and Exit with No leaves
# no copy behind.
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m17-autosave ]; then
	disk="$WORK/disk-m17-autosave"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	printf '[Quill]\r\nAutosaveSeconds=3\r\n' > "$disk/QUILL.INI"
	export DOS_ENV='QUILL_DUMP=D:\DUMP.TXT'
	export DOS_KEEP="$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 4 h e l l o"
	export DOS_TIMEOUT=15
	rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE" > "$WORK/m17-autosave.out" || rc=$?
	[ "$rc" = 124 ] || fail "m17-autosave: the first run was to be cut off, and exited with $rc"
	copies=("$disk"/RECOVER/~Q*.RCV)
	[ -f "${copies[0]}" ] || fail "m17-autosave: no recovery copy in RECOVER\\ after the pause in typing"
	[ "$(head -c 4 "${copies[0]}")" = RIFF ] || fail "m17-autosave: the recovery copy is not a .QLD"
	rm -rf "$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 1 r f10 end enter right enter"
	export DOS_TIMEOUT=60
	rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE" > "$WORK/m17-autosave.out" || rc=$?
	[ "$rc" = 0 ] || fail "m17-autosave: the second run exited with $rc"
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/m17-autosave-frames.txt"
	grep -q 'Quill found an untitled document that was not saved' "$WORK/m17-autosave-frames.txt" || fail "m17-autosave: the second start did not offer the copy"
	grep -q '^ \{10\}h[a-z]*  *$' "$WORK/m17-autosave-frames.txt" || fail "m17-autosave: Recover did not bring back the typed letters"
	leftover=("$disk"/RECOVER/~Q*.RCV)
	[ ! -e "${leftover[0]}" ] || fail "m17-autosave: Exit with No left a recovery copy behind"
	echo "e2e: m17-autosave: a copy was written after the pause, offered at the next start, recovered, and gone after Exit"
fi
# Autosave as you work, in real time (CORE-161): `AutosaveMode=work` with `AutosavePause=2` writes a copy at the first pause of two
# seconds once ten seconds have passed since the first change, and the keys come four seconds apart so the keyboard is quiet at each
# pause. The first run is cut off (a power cut) and leaves a copy in `RECOVER\`; the second start offers it, Recover brings back the
# typed letters, and Exit with No leaves no copy behind.
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m17-autosave-work ]; then
	disk="$WORK/disk-m17-autosave-work"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	printf '[Quill]\r\nAutosaveMode=work\r\nAutosavePause=2\r\n' > "$disk/QUILL.INI"
	export DOS_ENV='QUILL_DUMP=D:\DUMP.TXT'
	export DOS_KEEP="$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 4 h e l l o"
	export DOS_TIMEOUT=24
	rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE" > "$WORK/m17-autosave-work.out" || rc=$?
	[ "$rc" = 124 ] || fail "m17-autosave-work: the first run was to be cut off, and exited with $rc"
	copies=("$disk"/RECOVER/~Q*.RCV)
	[ -f "${copies[0]}" ] || fail "m17-autosave-work: no recovery copy in RECOVER\\ after a pause in typing"
	[ "$(head -c 4 "${copies[0]}")" = RIFF ] || fail "m17-autosave-work: the recovery copy is not a .QLD"
	rm -rf "$WORK/keep"
	export DOS_AUTOTYPE="-w 2 -p 1 r f10 end enter right enter"
	export DOS_TIMEOUT=60
	rc=0
	"$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE" > "$WORK/m17-autosave-work.out" || rc=$?
	[ "$rc" = 0 ] || fail "m17-autosave-work: the second run exited with $rc"
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/m17-autosave-work-frames.txt"
	grep -q 'Quill found an untitled document that was not saved' "$WORK/m17-autosave-work-frames.txt" || fail "m17-autosave-work: the second start did not offer the copy"
	grep -q '^ \{10\}h[a-z]*  *$' "$WORK/m17-autosave-work-frames.txt" || fail "m17-autosave-work: Recover did not bring back the typed letters"
	leftover=("$disk"/RECOVER/~Q*.RCV)
	[ ! -e "${leftover[0]}" ] || fail "m17-autosave-work: Exit with No left a recovery copy behind"
	echo "e2e: m17-autosave-work: a copy was written at a pause as the person worked, offered at the next start, recovered, and gone after Exit"
fi
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = m16-save-as ]; then
	cmp "$WORK/disk-m16-save-as/DOCS/NEW.RTF" "$ROOT/tests/golden/files/m16-new.rtf" || fail "m16-save-as: the saved NEW.RTF differs from the host's"
	cmp "$WORK/disk-m16-save-as/DOCS/LETTER.RTF" "$ROOT/tests/golden/files/m16-letter.rtf" || fail "m16-save-as: the saved LETTER.RTF differs from the host's"
	echo "e2e: m16-save-as: the saved NEW.RTF and LETTER.RTF are byte-identical to the host's"
fi

# The graphics shell (tests/scenarios/g6-gfx.keys): the same keys are played into QUILLDOS.EXE in graphics mode and on the host through
# quill-paint's shell. QUILL.FNT on the disk is the committed test font, so a frame is the same bytes on both: every frame's CRC-32 must
# equal the host's golden (tests/golden/gfx/g6-gfx.{16,256}.sums), equal the CRC-32 of the video memory read back (the presenter put
# every changed row there), and the saved file must be the host's.
run_gfx_scenario() { # <label> <machine> <arguments> <16|256> [scenario, default g6-gfx]
	local label="$1" machine="$2" args="$3" depth="$4" scen="${5:-g6-gfx}" pace="${6:-0.6}"
	[ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = "$label" ] || return 0
	local file="$ROOT/tests/scenarios/$scen.keys"
	local disk="$WORK/disk-$label"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	cp "$ROOT/tests/fonts/QUILLTST.FNT" "$disk/QUILL.FNT"
	local open=""
	while read -r d a; do
		case "$d" in
		@copy) cp "$ROOT/tests/docs/$a" "$disk/$(echo "$a" | tr '[:lower:]' '[:upper:]')" ;;
		@open) open="$a" ;;
		esac
	done < <(grep '^@' "$file" | sed 's/#.*//')
	local keys
	keys="$(grep -v '^@' "$file" | sed 's/#.*//' | tr -s ' \n\t' ' ' | sed 's/^ //; s/ $//')"
	export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT\nQUILL_TIMES=D:\\TIMES.TXT'
	# `@prompt` keeps the one-line name prompt in place of the file dialog, as the host does.
	if grep -q '^@prompt' "$file"; then DOS_ENV+=$'\nQUILL_PROMPT=1'; fi
	export DOS_KEEP="$WORK/keep"
	# A frame takes longer to draw than a text screen, and a busy host stretches it: the keys go in slowly enough that the BIOS buffer never fills.
	export DOS_AUTOTYPE="-w 2 -p $pace $keys"
	export DOS_TIMEOUT="${E2E_TIMEOUT:-1200}"
	local rc=0
	DOS_MACHINE="$machine" "$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE $args $open" > "$WORK/$label.out" || rc=$?
	[ "$rc" = 0 ] || fail "$label: QUILLDOS.EXE exited with $rc"
	[ ! -s "$WORK/$label.out" ] || { cat "$WORK/$label.out" >&2; fail "$label: it printed something, so it did not stay in graphics"; }
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/$label-frames.txt"
	grep '^frame' "$WORK/$label-frames.txt" | sed 's/ video .*//' > "$WORK/$label-sums.txt"
	diff -u "$ROOT/tests/golden/gfx/$scen.$depth.sums" "$WORK/$label-sums.txt" > "$WORK/$label.diff" || { head -40 "$WORK/$label.diff" >&2; fail "$label: a frame differs from the host's"; }
	if awk '/^frame/ && $4 != $6 { bad = 1; print > "/dev/stderr" } END { exit bad }' "$WORK/$label-frames.txt"; then :; else
		fail "$label: the video memory differs from the frame drawn (the presenter missed a row)"
	fi
	echo "e2e: $label: all $(grep -c '^frame' "$WORK/$label-frames.txt") frames equal the host's, and the video memory read back equals each frame"
	if [ "$scen" = g6-gfx ]; then
		cmp "$disk/LETTER.RTF" "$ROOT/tests/golden/files/g6-gfx.rtf" || fail "$label: the saved LETTER.RTF differs from the host's"
		echo "e2e: $label: the saved LETTER.RTF is byte-identical to the host's"
	fi
}

# The graphics mouse scenario, on both depths: same frames as the host, and the saved file after a double click and typing over the word.
run_mouse_gfx() { # <label> <machine> <arguments> <16|256> [scenario, default g8-mouse-gfx]
	local label="$1" machine="$2" args="$3" depth="$4" scen="${5:-g8-mouse-gfx}"
	[ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = "$label" ] || return 0
	local file="$ROOT/tests/scenarios/$scen.keys"
	local doc open=""
	doc="$(grep '^@copy' "$file" | sed 's/#.*//' | awk '{print $2}')"
	open="$(grep '^@open' "$file" | sed 's/#.*//' | awk '{print $2}' || true)"
	local disk="$WORK/disk-$label"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	# MODULE_FILE is the picture module this run has beside the program (none when unset); SUMS_TAG names the golden of a run that has
	# none or a refused one (`.absent`), whose frames are the grey box and the status line's message, recorded from DOS itself.
	if [ -n "${MODULE_FILE:-}" ]; then cp "$MODULE_FILE" "$disk/QUILLPIC.DMD"; fi
	cp "$ROOT/tests/fonts/QUILLTST.FNT" "$disk/QUILL.FNT"
	if grep -q '^@recovery' "$file"; then
		# A scenario with a recovery copy stages its files, in their folders, as the text scenarios do.
		stage_disk "$file" "$disk"
	else
		cp "$ROOT/tests/docs/$doc" "$disk/$(echo "$doc" | tr '[:lower:]' '[:upper:]')"
	fi
	cp "$file" "$disk/MOUSE.TXT"
	export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT\nQUILL_MOUSE=MOUSE.TXT'
	if grep -q '^@prompt' "$file"; then DOS_ENV+=$'\nQUILL_PROMPT=1'; fi
	export DOS_KEEP="$WORK/keep"
	unset DOS_AUTOTYPE
	export DOS_TIMEOUT=400
	local rc=0
	DOS_MACHINE="$machine" "$HERE/tools/dosrun.sh" "$disk" "QUILLDOS.EXE $args $open" > "$WORK/$label.out" || rc=$?
	[ "$rc" = 0 ] || fail "$label: QUILLDOS.EXE exited with $rc"
	[ ! -s "$WORK/$label.out" ] || { cat "$WORK/$label.out" >&2; fail "$label: it printed something, so it did not stay in graphics"; }
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/$label-frames.txt"
	grep '^frame' "$WORK/$label-frames.txt" | sed 's/ video .*//' > "$WORK/$label-sums.txt"
	local golden="$ROOT/tests/golden/gfx/$scen.$depth${SUMS_TAG:-}.sums" what="the host's"
	[ -z "${SUMS_TAG:-}" ] || what="the recorded golden"
	if [ -n "${SUMS_TAG:-}" ] && [ -n "${E2E_RECORD:-}" ]; then cp "$WORK/$label-sums.txt" "$golden"; fi
	diff -u "$golden" "$WORK/$label-sums.txt" > "$WORK/$label.diff" || { head -40 "$WORK/$label.diff" >&2; fail "$label: a frame differs from $what"; }
	if awk '/^frame/ && $4 != $6 { bad = 1; print > "/dev/stderr" } END { exit bad }' "$WORK/$label-frames.txt"; then :; else
		fail "$label: the video memory differs from the frame drawn"
	fi
	echo "e2e: $label: all $(grep -c '^frame' "$WORK/$label-frames.txt") frames equal $what, and the video memory read back equals each frame"
	[ -n "$open" ] || return 0
	cmp "$disk/$open" "$ROOT/tests/golden/files/$scen.rtf" || fail "$label: the saved $open differs from the host's"
	echo "e2e: $label: the saved $open is byte-identical to the host's"
}

run_gfx_scenario g6-gfx-12h svga_s3 /G16 16
run_gfx_scenario g6-gfx-vbe svga_s3 /G 256
# Boxes in graphics at 8, 12 and 24 points (tests/scenarios/g21-gfx-placeholders.keys): the same frames as the host's in both modes.
EXE=QUILLDOS-U.EXE run_gfx_scenario g21-gfx-placeholders-12h svga_s3 /G16 16 g21-gfx-placeholders 0.9
EXE=QUILLDOS-U.EXE run_gfx_scenario g21-gfx-placeholders-vbe svga_s3 /G 256 g21-gfx-placeholders 0.9
run_mouse_gfx g8-mouse-12h svga_s3 /G16 16
run_mouse_gfx g8-mouse-vbe svga_s3 /G 256
# G8 (graphics): the pointer on the menus, the dialogs, the toolbars and the scroll bar, in both graphics modes (the same frames as the host's).
for scen in menus dialogs toolbar scroll hscroll fields ruler drag; do
	run_mouse_gfx "g8-gfx-$scen-12h" svga_s3 /G16 16 "g8-gfx-$scen"
	run_mouse_gfx "g8-gfx-$scen-vbe" svga_s3 /G 256 "g8-gfx-$scen"
done
# G12 (graphics): Ctrl+Page Up and Ctrl+Page Down scroll the page without the caret.
run_mouse_gfx g12-gfx-scroll-keys-12h svga_s3 /G16 16 g12-gfx-scroll-keys
run_mouse_gfx g12-gfx-scroll-keys-vbe svga_s3 /G 256 g12-gfx-scroll-keys
# G14 (graphics): Ctrl+Enter breaks the page (tests/scenarios/g14-gfx-page-break.keys): the second sheet, the mark under the first one's last line, Undo, Redo and
# the flag-only break; the same frames as the host's in both modes.
run_mouse_gfx g14-gfx-page-break-12h svga_s3 /G16 16 g14-gfx-page-break
run_mouse_gfx g14-gfx-page-break-vbe svga_s3 /G 256 g14-gfx-page-break
# G18 (graphics): Reveal Codes (tests/scenarios/g18-gfx-codes.keys): the pane of chips under the page and its splitter, stepping through a cluster, deleting a code and
# Undo, the pointer in the pane and on the splitter; the same frames as the host's in both modes, and the saved file.
run_mouse_gfx g18-gfx-codes-12h svga_s3 /G16 16 g18-gfx-codes
run_mouse_gfx g18-gfx-codes-vbe svga_s3 /G 256 g18-gfx-codes
# G11 (graphics): the zoom (tests/scenarios/g11-gfx-zoom.keys): the control at the right end of the status line, the list of levels, the buttons and
# View > Zoom, the page drawn at 150, 125, 100, 75, Page Width, 50 and 200 percent, and the pointer's clicks in the page, the scroll bar and the
# margin at those zooms. The same frames as the host's in both modes, and the saved file.
run_mouse_gfx g11-gfx-zoom-12h svga_s3 /G16 16 g11-gfx-zoom
run_mouse_gfx g11-gfx-zoom-vbe svga_s3 /G 256 g11-gfx-zoom
# G19 (graphics): a PNG and a bitmap on the page (tests/scenarios/g19-gfx-picture.keys), the PNG decoded by QUILLPIC.DMD (WP-MOD-3). With the
# module beside the program every frame equals the host's, which decodes the same PNG with the code linked in. With it absent, and with a
# module from another build (refused in a release build: the program's build id has no dirty bit here), the PNG is the grey box and the
# status line says why: the frames are the program's own, recorded in `.absent.sums`, and the two runs give the same frames.
MODULE_FILE="$HERE/dist/QUILLPIC.DMD" run_mouse_gfx g19-gfx-picture-12h svga_s3 /G16 16 g19-gfx-picture
MODULE_FILE="$HERE/dist/QUILLPIC.DMD" run_mouse_gfx g19-gfx-picture-vbe svga_s3 /G 256 g19-gfx-picture
SUMS_TAG=.absent run_mouse_gfx g19-gfx-picture-absent-12h svga_s3 /G16 16 g19-gfx-picture
SUMS_TAG=.absent run_mouse_gfx g19-gfx-picture-absent-vbe svga_s3 /G 256 g19-gfx-picture
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = g19-gfx-picture-otherbuild-12h ]; then
	QUILL_BUILD_ID=$((QUILL_BUILD_ID + 1)) "$HERE/tools/build-mods.sh" --to "$WORK/other" > "$WORK/other.log" 2>&1 || { cat "$WORK/other.log" >&2; fail "g19: the other build's QUILLPIC.DMD was not built"; }
	cmp -s "$WORK/other/QUILLPIC.DMD" "$HERE/dist/QUILLPIC.DMD" && fail "g19: the other build's module is the same file"
	MODULE_FILE="$WORK/other/QUILLPIC.DMD" SUMS_TAG=.absent run_mouse_gfx g19-gfx-picture-otherbuild-12h svga_s3 /G16 16 g19-gfx-picture
fi
# Check Spelling as You Type in graphics (tests/scenarios/g10-gfx-spell.keys): `@spell` runs the whole scan after each frame, as the host's
# does, and the waves are in the frames' CRCs.
# G17: the recovery question on the graphics screen (tests/scenarios/g17-gfx-recover.keys): the old QUILL.RCV in `RECOVER\` is offered at launch as a
# dialog of bevelled buttons, Tab moves the focus and a click on Recover brings the copy back, in both modes with the host's frames.
run_mouse_gfx g17-gfx-recover-12h svga_s3 /G16 16 g17-gfx-recover
run_mouse_gfx g17-gfx-recover-vbe svga_s3 /G 256 g17-gfx-recover
run_mouse_gfx g10-gfx-spell-12h svga_s3 /G16 16 g10-gfx-spell
run_mouse_gfx g10-gfx-spell-vbe svga_s3 /G 256 g10-gfx-spell
# The file dialog in graphics (tests/scenarios/g9-gfx-*.keys): the dialog's folders, dates and sizes come from a real disk, as in the text
# scenarios (`stage_disk`), and the keys are played from a file (Alt chords and waits). The program and its font sit in the folder QUILL,
# out of every listing; the CRC-32 of every frame must equal the host's in both graphics modes, and the video memory read back equal each
# frame. No frame lists the drive's root, where DOS keeps the DPMI swap file with the real date, and the scenarios end before a file they
# wrote is listed, so no date has to be swapped for the host's as the text scenarios do.
run_dialog_gfx() { # <label> <machine> <arguments> <16|256> <scenario>
	local label="$1" machine="$2" args="$3" depth="$4" scen="$5"
	[ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = "$label" ] || return 0
	local file="$ROOT/tests/scenarios/$scen.keys"
	local disk="$WORK/disk-$label"
	rm -rf "$disk" "$WORK/keep"
	mkdir -p "$disk/QUILL"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILL/QUILLDOS.EXE"
	put_dlg "$disk/QUILL"
	cp "$ROOT/tests/fonts/QUILLTST.FNT" "$disk/QUILL/QUILL.FNT"
	cp "$file" "$disk/QUILL/MOUSE.TXT"
	stage_disk "$file" "$disk"
	local cwd open
	cwd="$(grep '^@cwd' "$file" | sed 's/#.*//' | awk '{print $2}' | sed 's/^C:\\*//' || true)"
	open="$(grep '^@open' "$file" | sed 's/#.*//' | awk '{print $2}' || true)"
	export DOS_ENV=$'QUILL_DUMP=D:\\DUMP.TXT\nQUILL_FNT=C:\\QUILL\\QUILL.FNT\nQUILL_MOUSE=C:\\QUILL\\MOUSE.TXT'
	export DOS_KEEP="$WORK/keep"
	unset DOS_AUTOTYPE
	export DOS_TIMEOUT=1200
	local rc=0
	DOS_CWD="$cwd" DOS_MACHINE="$machine" "$HERE/tools/dosrun.sh" "$disk" "C:\\QUILL\\QUILLDOS.EXE $args $open" > "$WORK/$label.out" || rc=$?
	[ "$rc" = 0 ] || fail "$label: QUILLDOS.EXE exited with $rc"
	[ ! -s "$WORK/$label.out" ] || { cat "$WORK/$label.out" >&2; fail "$label: it printed something, so it did not stay in graphics"; }
	tr -d '\r' < "$WORK/keep/DUMP.TXT" > "$WORK/$label-frames.txt"
	grep '^frame' "$WORK/$label-frames.txt" | sed 's/ video .*//' > "$WORK/$label-sums.txt"
	diff -u "$ROOT/tests/golden/gfx/$scen.$depth.sums" "$WORK/$label-sums.txt" > "$WORK/$label.diff" || { head -40 "$WORK/$label.diff" >&2; fail "$label: a frame differs from the host's"; }
	if awk '/^frame/ && $4 != $6 { bad = 1; print > "/dev/stderr" } END { exit bad }' "$WORK/$label-frames.txt"; then :; else
		fail "$label: the video memory differs from the frame drawn"
	fi
	echo "e2e: $label: all $(grep -c '^frame' "$WORK/$label-frames.txt") frames equal the host's, and the video memory read back equals each frame"
	if [ "$scen" = g9-gfx-save-as ]; then
		cmp "$disk/DOCS/NEW.RTF" "$ROOT/tests/golden/files/m16-new.rtf" || fail "$label: the saved NEW.RTF differs from the host's"
		echo "e2e: $label: the saved NEW.RTF is byte-identical to the host's"
	fi
	if [ "$scen" = g9-gfx-save-as-drops ]; then
		cmp "$disk/DOCS/NEW.RTF" "$ROOT/tests/golden/files/g9-gfx-save-as-drops.rtf" || fail "$label: the saved NEW.RTF differs from the host's"
		echo "e2e: $label: the saved NEW.RTF is byte-identical to the host's"
	fi
	if [ "$scen" = g9-gfx-save-as-mouse ]; then
		cmp "$disk/DOCS/LETTER.RTF" "$ROOT/tests/golden/files/g9-gfx-save-as-mouse.rtf" || fail "$label: the saved LETTER.RTF differs from the host's"
		echo "e2e: $label: the saved LETTER.RTF is byte-identical to the host's"
	fi
}
# G9: the file dialog (Open and Save As), drawn by the same painter, in both graphics modes, with the keyboard and with the pointer.
for scen in open save-as open-mouse save-as-mouse save-as-drops; do
	run_dialog_gfx "g9-gfx-$scen-12h" svga_s3 /G16 16 "g9-gfx-$scen"
	run_dialog_gfx "g9-gfx-$scen-vbe" svga_s3 /G 256 "g9-gfx-$scen"
done
# G13: a Last used file kept as a relative path goes to its own folder in Save As.
run_dialog_gfx g13-gfx-last-used-12h svga_s3 /G16 16 g13-gfx-last-used
run_dialog_gfx g13-gfx-last-used-vbe svga_s3 /G 256 g13-gfx-last-used
# G7: the pull-down menus and every dialog, drawn by the same painter.
# The dialog frames take longer to draw than the menus, so these keys go in more slowly still.
run_gfx_scenario g7-menus-12h svga_s3 /G16 16 g7-menus 0.8
run_gfx_scenario g7-menus-vbe svga_s3 /G 256 g7-menus 0.8
run_gfx_scenario g7-dialogs-12h svga_s3 /G16 16 g7-dialogs 0.9
run_gfx_scenario g7-dialogs-vbe svga_s3 /G 256 g7-dialogs 0.9
# G6b: the toolbar, the formatting bar, the scroll bars, and the View menu's choices that give their rows to the page.
run_gfx_scenario g6-toolbar-12h svga_s3 /G16 16 g6-toolbar 0.8
run_gfx_scenario g6-toolbar-vbe svga_s3 /G 256 g6-toolbar 0.8
# A card whose VBE has no linear frame buffer gets mode 12h under /G, and with no QUILL.FNT graphics gives way to text with a note.
run_gfx_scenario g6-gfx-nolfb vesa_nolfb /G 16
if [ -z "${E2E_ONLY:-}" ] || [ "$E2E_ONLY" = g6-gfx-nofont ]; then
	disk="$WORK/disk-nofont"
	rm -rf "$disk"
	mkdir -p "$disk"
	cp "$HERE/dist/${EXE:-QUILLDOS.EXE}" "$disk/QUILLDOS.EXE"
	put_dlg "$disk"
	rc=0
	DOS_AUTOTYPE="-w 2 -p 0.3 f10 end enter" "$HERE/tools/dosrun.sh" "$disk" 'QUILLDOS.EXE /G' > "$WORK/nofont.out" || rc=$?
	[ "$rc" = 0 ] || fail "g6-gfx-nofont: QUILLDOS.EXE exited with $rc"
	grep -q 'graphics mode was not used (QUILL.FNT was not found); it ran in text mode' "$WORK/nofont.out" || { cat "$WORK/nofont.out" >&2; fail "g6-gfx-nofont: no note"; }
	echo "e2e: g6-gfx-nofont: without QUILL.FNT it runs in text mode and says why"
fi
echo "e2e: ok"
