#!/bin/bash
# Builds QUILLDOS.EXE into dos/dist/ with no C compiler and no C library.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: dos/build.sh            (needs dos/tools/fetch-tools.sh to have run, for CWSDSTUB.EXE)
#
#   dos/quill-dos (Rust, no_std)     --cargo -Zbuild-std, target dos-elf.json, linked by rust-lld with link.ld--> ELF
#   the ELF + CWSDPMI's CWSDSTUB.EXE --dos/tools/elf2go32.py-------------------------------------------------> dist/QUILLDOS.EXE
#
# QUILL_FEATURES names cargo features of quill-dos to build with (the placeholder goldens use `unicode-test`) and QUILL_OUT the file to write
# in dist/ (default QUILLDOS.EXE); a build with a feature is for tests and is never shipped.
#
# CWSDSTUB.EXE is a go32 stub with the CWSDPMI DPMI host inside it, so QUILLDOS.EXE needs no CWSDPMI.EXE beside it. Set
# CARGO_TARGET_DIR to keep the build output out of the checkout.
set -euo pipefail
cd "$(dirname "$0")"

VENDOR="$(tools/vendor-dir.sh "$PWD/vendor")"
STUB="$VENDOR/cwsdpmi/bin/CWSDSTUB.EXE"
[ -f "$STUB" ] || { echo "build: $STUB not found; run dos/tools/fetch-tools.sh" >&2; exit 1; }

# The program and its modules say which build they are from (CORE-94): one id for the whole run, so a release build can require it.
QUILL_BUILD_ID="$(tools/build-id.sh)"
export QUILL_BUILD_ID

# Only the program: building the whole workspace would turn on `rt`'s `module` feature for it too (rt-test needs it), and an unreferenced
# loader still moves the linker's layout. `quill-dos` asks for the feature itself, in the package that first loads a module.
RUSTC_BOOTSTRAP=1 cargo build --release --locked -p quill-dos ${QUILL_FEATURES:+--features "$QUILL_FEATURES"}
TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
mkdir -p dist
OUT="${QUILL_OUT:-QUILLDOS.EXE}"
tools/elf2go32.py "$STUB" "$TARGET_DIR/dos-elf/release/quill-dos" "dist/$OUT"
echo "build: dist/$OUT ($(wc -c < "dist/$OUT") bytes)"
tools/build-mods.sh
