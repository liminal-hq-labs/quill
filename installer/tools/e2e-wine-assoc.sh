#!/usr/bin/env bash
# Installs Quill from the Windows 95 pack with the real SETUP.EXE under Wine and checks what it writes for `.TXT` and `.RTF`: nothing
# unless the person ticks "Open .TXT files with Quill" or "Open .RTF files with Quill", and the previous owner back after the uninstall.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: installer/tools/e2e-wine-assoc.sh
#
# Needs installer/out/windows-x86/win32 (SETUP.EXE and SETUP.LPK; QUILL_ASSOC_SRC names another folder that holds them), wine and xvfb-run;
# exits 0 with a note when one is missing. The programs in the pack can be stand-ins: nothing here runs them. Each run is a fresh Wine
# prefix, so the registry starts with Wine's own `.txt` (`txtfile`) and `.rtf` (`rtffile`) owners:
#
#   - nothing touched: the components page offers both unticked, `.QLD` is registered and `.TXT` and `.RTF` keep their owners;
#   - both ticked: `.TXT` and `.RTF` are Quill's, and the uninstall puts `txtfile` and `rtffile` back and removes every Quill key;
#   - only `.TXT` ticked: `.TXT` is Quill's and `.RTF` is not;
#   - the uninstall of the nothing-touched install leaves `.TXT` and `.RTF` as they were, and `.QLD` gone.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
SRC="${QUILL_ASSOC_SRC:-$HERE/out/windows-x86/win32}"
for tool in wine xvfb-run; do
	command -v "$tool" > /dev/null || { echo "e2e-wine-assoc: $tool not found; skipping"; exit 0; }
done
[ -f "$SRC/SETUP.EXE" ] && [ -f "$SRC/SETUP.LPK" ] || { echo "e2e-wine-assoc: $SRC is empty; run installer/tools/build-disks.sh" >&2; exit 1; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/quill-wine-assoc.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
export WINEDEBUG=-all
unset WINEARCH WAYLAND_DISPLAY
fail() { echo "e2e-wine-assoc: FAIL: $*" >&2; exit 1; }
# The X server must outlive every process the program starts (the uninstaller hands over to a copy of itself), so wait for the wineserver.
win() { (cd "$1" && shift && timeout 240 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine "$@"; rc=$?; wineserver -w; exit $rc' wine "$@" > /dev/null 2>&1); }
WDIR='C:\Program Files (x86)\Quill'

# The default value of HKLM\Software\Classes\NAME in the prefix's registry files (empty when the key or value is absent).
owner() {
	python3 -I - "$WINEPREFIX" "$1" << 'PY'
import os, re, sys
prefix, name = sys.argv[1], sys.argv[2]
head = "[Software\\\\Classes\\\\" + name.replace("\\", "\\\\") + "]"
for reg in ("system.reg", "user.reg"):
	path = os.path.join(prefix, reg)
	if not os.path.exists(path):
		continue
	inside = False
	for line in open(path, encoding="utf-8", errors="replace"):
		if line.startswith("["):
			inside = line.startswith(head)
		elif inside and line.startswith('@="'):
			print(line[3:].rstrip().rstrip('"'))
			sys.exit(0)
PY
}
quill_keys() { # the keys of the registry files that name Quill's registered types
	grep -h -i '^\[Software.*\(hq\.liminal\.quill\|\\\\\.qld\]\)' "$WINEPREFIX/system.reg" "$WINEPREFIX/user.reg" 2> /dev/null || true
}

install() { # a name for the run, then the play script's lines; a fresh prefix each time
	local name="$1"
	shift
	export WINEPREFIX="$WORK/prefix-$name"
	printf '%s\n' 'licence choose licence.accepted yes' "$@" > "$WORK/$name.play"
	win "$SRC" SETUP.EXE /PLAY "$WORK/$name.play" /DUMP "$WORK/$name.dump" || fail "$name: SETUP.EXE did not finish ok"
	[ -f "$WINEPREFIX/drive_c/Program Files (x86)/Quill/UNINST.EXE" ] || fail "$name: nothing was installed"
}
uninstall() {
	printf '' > "$WORK/empty.play"
	win "$WORK" "$WDIR\\UNINST.EXE" /U "$WDIR" /PLAY "$WORK/empty.play" /DUMP "$WORK/undump.txt" || true
	[ -z "$(find "$WINEPREFIX/drive_c/Program Files (x86)/Quill" -type f 2> /dev/null)" ] || fail "the uninstall left files behind"
}
expect() { # NAME WANTED: the owner of the extension now
	[ "$(owner "$1")" = "$2" ] || fail "$CASE: $1 is owned by '$(owner "$1")', wanted '$2'"
}

# --- Nothing touched: the associations start unticked
CASE=default
install default
grep -q '^  \[ \] Open \.TXT files with Quill' "$WORK/default.dump" || fail "$CASE: the components page does not offer .TXT unticked"
grep -q '^  \[ \] Open \.RTF files with Quill' "$WORK/default.dump" || fail "$CASE: the components page does not offer .RTF unticked"
expect .qld hq.liminal.quill.qld
expect .txt txtfile
expect .rtf rtffile
quill_keys | grep -qi 'quill\.\(txt\|rtf\)' && fail "$CASE: a Quill .txt or .rtf class was written: $(quill_keys)"
echo "e2e-wine-assoc: default: .TXT and .RTF start unticked and keep their owners; .QLD is Quill's"
uninstall
expect .txt txtfile
expect .rtf rtffile
[ -z "$(owner .qld)" ] || fail "$CASE: .qld is still owned after the uninstall"
[ -z "$(quill_keys)" ] || fail "$CASE: the uninstall left Quill's keys: $(quill_keys)"
echo "e2e-wine-assoc: default: uninstalled; .TXT and .RTF are as they were and no Quill key is left"

# --- Both ticked
CASE=both
install both 'components toggle assoc-rtf32' 'components toggle assoc-txt32'
expect .txt hq.liminal.quill.txt
expect .rtf hq.liminal.quill.rtf
echo "e2e-wine-assoc: both: .TXT and .RTF are Quill's"
uninstall
expect .txt txtfile
expect .rtf rtffile
[ -z "$(quill_keys)" ] || fail "$CASE: the uninstall left Quill's keys: $(quill_keys)"
echo "e2e-wine-assoc: both: uninstalled; the previous owners are back"

# --- Only .TXT ticked
CASE=txt
install txt 'components toggle assoc-txt32'
expect .txt hq.liminal.quill.txt
expect .rtf rtffile
echo "e2e-wine-assoc: txt: only .TXT is Quill's"
uninstall
expect .txt txtfile
echo "e2e-wine-assoc: ok"
