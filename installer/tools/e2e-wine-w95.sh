#!/usr/bin/env bash
# Installs Quill from the Windows 95 pack with the real SETUP.EXE under Wine, with Print to PDF and Pictures ticked and unticked, runs the
# installed program, then uninstalls it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: installer/tools/e2e-wine-w95.sh
#
# Needs installer/out/windows-x86/win32 (SETUP.EXE and SETUP.LPK, made by build-disks.sh), installer/dist, wine, xvfb-run and qpdf; exits 0
# with a note when one is missing. SETUP.EXE runs with /PLAY (the wizard's own controls pressed by a script) and /DUMP. Two installs, each
# followed by the uninstaller UNINST.EXE (the third is the Pictures component, WP-MOD-9):
#
#   - `pdf32` ticked (the default): QUILLPDF.DLL is in the install folder, byte-equal to the staged module and in INSTALL.LIR with its size
#     and CRC-32; the installed QUILL32.EXE writes a PDF with `/PDF`; the uninstall removes every file.
#   - `pdf32` unticked: no QUILLPDF.DLL; `/PDF` exits with code 2 and writes nothing.
#   - `pic32` (Pictures) ticked in the first run: QUILLPIC.DLL is in the install folder, byte-equal and in INSTALL.LIR; the installed program
#     writes a PDF of a document with a PNG, which holds the picture. Unticked: no QUILLPIC.DLL, none in INSTALL.LIR, and the PDF is written
#     with the PNG as the grey box the screen shows.
#
# WINEPREFIX defaults to ~/.cache/quill-wine-w95 (made on the first run, kept).
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(dirname "$HERE")"
SRC="$HERE/out/windows-x86/win32"
DIST="$HERE/dist"
for tool in wine xvfb-run qpdf pdfimages; do
	command -v "$tool" > /dev/null || { echo "e2e-wine-w95: $tool not found; skipping"; exit 0; }
done
[ -f "$SRC/SETUP.EXE" ] && [ -f "$SRC/SETUP.LPK" ] || { echo "e2e-wine-w95: $SRC is empty; run installer/tools/build-disks.sh" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-wine-w95.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
export WINEPREFIX="${WINEPREFIX:-$HOME/.cache/quill-wine-w95}" WINEDEBUG=-all
unset WINEARCH WAYLAND_DISPLAY
fail() { echo "e2e-wine-w95: FAIL: $*" >&2; exit 1; }
# The X server must outlive every process the program starts (the uninstaller hands over to a copy of itself), so wait for the wineserver.
win() { (cd "$1" && shift && timeout 240 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine "$@"; rc=$?; wineserver -w; exit $rc' wine "$@" > /dev/null 2>&1); }
cp "$ROOT/tests/docs/letter.qld" "$WORK/LETTER.QLD"
cp "$ROOT/tests/docs/pictures.rtf" "$WORK/PICTURES.RTF"

PF="$WINEPREFIX/drive_c/Program Files (x86)"
DIR="$PF/Quill"
WDIR='C:\Program Files (x86)\Quill'

receipt() { # NAME.DLL: the file is in INSTALL.LIR with its size and CRC-32
	python3 -I - "$DIR" "$1" << 'PY'
import os, sys, zlib
d, want = sys.argv[1], sys.argv[2]
lines = open(os.path.join(d, "INSTALL.LIR"), encoding="utf-8", errors="replace", newline="").read().split("\r\n")
for line in lines:
	if line.startswith("F ") and line[2:].rsplit(" ", 2)[0].upper().endswith(want):
		name, size, crc = line[2:].rsplit(" ", 2)
		data = open(os.path.join(d, want), "rb").read()
		assert len(data) == int(size) and zlib.crc32(data) == int(crc, 16)
		sys.exit(0)
sys.exit(1)
PY
}

run() { # a name for the run, then the play script's lines
	local name="$1"
	shift
	printf '%s\n' 'licence choose licence.accepted yes' "$@" > "$WORK/$name.play"
	rm -f "$WORK/$name.dump"
	win "$SRC" SETUP.EXE /PLAY "$WORK/$name.play" /DUMP "$WORK/$name.dump" || fail "$name: SETUP.EXE did not finish ok"
	[ -f "$DIR/QUILL32.EXE" ] || fail "$name: nothing was installed in $DIR"
	cmp "$DIR/QUILL32.EXE" "$DIST/windows-x86/QUILL32.EXE" || fail "$name: QUILL32.EXE differs from the staged program"
	cmp "$DIR/NOTICES.TXT" "$DIST/common/NOTICES.TXT" || fail "$name: NOTICES.TXT was not installed, or differs from the staged notices"
}

pdf() { # the exit code of the installed program writing a PDF of a document (default LETTER.QLD), with the file left in $WORK
	rm -f "$WORK/OUT.PDF"
	local code=0
	win "$WORK" "$WDIR\\QUILL32.EXE" "${1:-LETTER.QLD}" /PDF 'Z:'"$(printf '%s' "$WORK/OUT.PDF" | tr '/' '\\')" || code=$?
	echo "$code"
}

uninstall() {
	printf '' > "$WORK/empty.play"
	win "$WORK" "$WDIR\\UNINST.EXE" /U "$WDIR" /PLAY "$WORK/empty.play" /DUMP "$WORK/undump.txt" || true
	# No file is left. The empty SAMPLES folder stays behind, as it does on Windows 95 (e2e-w95.sh notes it).
	[ -z "$(find "$DIR" -type f 2> /dev/null)" ] || fail "the uninstall left files in $DIR: $(find "$DIR" -type f)"
}

# --- Print to PDF ticked (the default)
run ticked
grep -q '^  \[x\] Print to PDF' "$WORK/ticked.dump" || fail "the components page does not offer Print to PDF ticked"
[ -f "$DIR/QUILLPDF.DLL" ] || fail "ticked: QUILLPDF.DLL was not installed"
cmp "$DIR/QUILLPDF.DLL" "$DIST/windows-x86/QUILLPDF.DLL" || fail "ticked: QUILLPDF.DLL differs from the staged module"
receipt QUILLPDF.DLL || fail "ticked: INSTALL.LIR does not list QUILLPDF.DLL with its size and CRC-32"
echo "e2e-wine-w95: ticked: QUILLPDF.DLL is installed, byte-equal to the staged module and in the receipt with its size and CRC-32"
code="$(pdf)"
[ "$code" = 0 ] || fail "ticked: the installed QUILL32.EXE /PDF exited $code"
[ -s "$WORK/OUT.PDF" ] || fail "ticked: no PDF was written"
qpdf --check "$WORK/OUT.PDF" > /dev/null 2>&1 || fail "ticked: qpdf --check failed"
echo "e2e-wine-w95: ticked: the installed program wrote a PDF ($(wc -c < "$WORK/OUT.PDF") bytes) that qpdf checks"
grep -q '^  \[x\] Pictures' "$WORK/ticked.dump" || fail "the components page does not offer Pictures ticked"
[ -f "$DIR/QUILLPIC.DLL" ] || fail "ticked: QUILLPIC.DLL was not installed"
cmp "$DIR/QUILLPIC.DLL" "$DIST/windows-x86/QUILLPIC.DLL" || fail "ticked: QUILLPIC.DLL differs from the staged module"
receipt QUILLPIC.DLL || fail "ticked: INSTALL.LIR does not list QUILLPIC.DLL with its size and CRC-32"
echo "e2e-wine-w95: ticked: QUILLPIC.DLL is installed, byte-equal to the staged module and in the receipt with its size and CRC-32"
code="$(pdf PICTURES.RTF)"
[ "$code" = 0 ] || fail "ticked: the installed QUILL32.EXE /PDF of PICTURES.RTF exited $code"
qpdf --check "$WORK/OUT.PDF" > /dev/null 2>&1 || fail "ticked: qpdf --check failed on the PDF with pictures"
images="$(pdfimages -list "$WORK/OUT.PDF" 2> /dev/null | tail -n +3 | wc -l)"
[ "$images" -ge 2 ] || fail "ticked: the PDF of PICTURES.RTF holds $images pictures, wanted the PNG and the bitmap"
cp "$WORK/OUT.PDF" "$WORK/WITH-PNG.PDF"
echo "e2e-wine-w95: ticked: the installed program wrote a PDF with $images pictures (the PNG through QUILLPIC.DLL)"
uninstall
echo "e2e-wine-w95: ticked: uninstalled; QUILLPDF.DLL, QUILLPIC.DLL and every other file are gone"

# --- Print to PDF unticked
run unticked "components toggle pdf32"
[ ! -e "$DIR/QUILLPDF.DLL" ] || fail "unticked: QUILLPDF.DLL was installed"
! grep -qi 'QUILLPDF' "$DIR/INSTALL.LIR" || fail "unticked: INSTALL.LIR names QUILLPDF.DLL"
code="$(pdf)"
[ "$code" = 2 ] || fail "unticked: /PDF exited $code, not 2"
[ ! -e "$WORK/OUT.PDF" ] || fail "unticked: a PDF was written"
echo "e2e-wine-w95: unticked: no QUILLPDF.DLL; /PDF exits with code 2 and writes nothing"
uninstall
echo "e2e-wine-w95: unticked: uninstalled"

# --- Pictures unticked
run nopictures "components toggle pic32"
[ ! -e "$DIR/QUILLPIC.DLL" ] || fail "no pictures: QUILLPIC.DLL was installed"
! grep -qi 'QUILLPIC' "$DIR/INSTALL.LIR" || fail "no pictures: INSTALL.LIR names QUILLPIC.DLL"
[ -f "$DIR/QUILLPDF.DLL" ] || fail "no pictures: QUILLPDF.DLL went missing with it"
code="$(pdf PICTURES.RTF)"
[ "$code" = 0 ] || fail "no pictures: /PDF of PICTURES.RTF exited $code"
qpdf --check "$WORK/OUT.PDF" > /dev/null 2>&1 || fail "no pictures: qpdf --check failed"
images="$(pdfimages -list "$WORK/OUT.PDF" 2> /dev/null | tail -n +3 | wc -l)"
[ "$images" -ge 2 ] || fail "no pictures: the PDF holds $images pictures, wanted a box for the PNG and the bitmap"
# The PNG is a flat grey box in the PDF, as it is on the screen, so the file is smaller than the one with the picture drawn.
[ "$(wc -c < "$WORK/OUT.PDF")" -lt "$(wc -c < "$WORK/WITH-PNG.PDF")" ] || fail "no pictures: the PDF is not smaller than the one with the PNG"
! cmp -s "$WORK/OUT.PDF" "$WORK/WITH-PNG.PDF" || fail "no pictures: the PDF is the same as the one with the PNG"
echo "e2e-wine-w95: no pictures: no QUILLPIC.DLL; the PDF has the PNG as a grey box ($(wc -c < "$WORK/OUT.PDF") bytes against $(wc -c < "$WORK/WITH-PNG.PDF"))"
uninstall
echo "e2e-wine-w95: no pictures: uninstalled"
echo "e2e-wine-w95: ok"
