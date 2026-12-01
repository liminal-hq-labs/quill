# Helpers the Wine scripts share for the files that sit beside QUILL32.EXE (source this file, do not run it).
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# copy_modules DIR [skip|other]   puts QUILLPIC.DLL (win9x/dist) beside the QUILL32.EXE in DIR, because the program carries no PNG decoder
#                                 (WP-MOD-9). The optional second word is `skip` (leave it out: the module is absent) or `other` (put the
#                                 copy from another build there: a clean build refuses it, a development build accepts it). QUILLPDF.DLL
#                                 is copied by the scripts that write PDFs (wine-pdf.sh, wine-pdf-ui.sh), so Print to PDF stays greyed
#                                 everywhere else. QUILL_PIC_MODULE=skip|other in the environment is the default for the word, so any
#                                 script can be run without the module or with a foreign one.

# Where win9x/dist is, found when this file is sourced (a script may change folder afterwards).
QUILL_DIST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/dist"

copy_modules() {
	local dist="$QUILL_DIST_DIR" mode="${2:-${QUILL_PIC_MODULE:-}}"
	[ "$mode" != skip ] || return 0
	if [ "$mode" = other ]; then
		cp "$dist/test/QUILLPICB.DLL" "$1/QUILLPIC.DLL"
		return 0
	fi
	[ -f "$dist/QUILLPIC.DLL" ] || { echo "lib-dist: build $dist/QUILLPIC.DLL first (win9x/build.sh)" >&2; return 1; }
	cp "$dist/QUILLPIC.DLL" "$1/QUILLPIC.DLL"
}
