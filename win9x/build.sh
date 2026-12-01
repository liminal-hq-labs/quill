#!/usr/bin/env bash
# Builds QUILL32.EXE into win9x/dist/ with no C compiler and no C library: Rust, rust-lld's lld-link and a Pentium target.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win9x/build.sh [--bench]       (set CARGO_TARGET_DIR to keep the build output outside the tree)
#   --unicode-test  builds with the `unicode-test` feature (a `*.U8T` file opens as UTF-8) into dist/QUILL32-U.EXE, and leaves dist/QUILL32.EXE alone
#   --bench  builds with the `bench` feature (it counts the GDI and USER calls of the paint and key paths, times the phases and writes a
#            log; see docs/progress.md) into dist/QUILL32-BENCH.EXE, and leaves dist/QUILL32.EXE alone
#
# One build id (QUILL_BUILD_ID: the first eight hex digits of HEAD, the top bit set when the tree has uncommitted changes) goes to the
# program and every module, so they always come from one build (CORE-94, W9X-135). The modules and the loader's test files land in dist/
# and dist/test/ (the test files are never staged on a disk).
set -euo pipefail
cd "$(dirname "$0")"
export RUSTC_BOOTSTRAP=1
commit="$(git rev-parse --short=8 HEAD)"
build=$((0x$commit & 0x7fffffff))
if [ -n "$(git status --porcelain)" ]; then build=$((build | 0x80000000)); fi
export QUILL_BUILD_ID="$(printf '%08x' "$build")"
# The resources: the menu tree from the app, packed into a .res (see tools/res_pack.py).
(cd .. && RUSTC_BOOTSTRAP=0 cargo run -q -p quill-host --bin emit-resources > win9x/resources/quill.json)
python3 -I tools/res_pack.py resources/quill.json resources/quill.res ../assets/icon/QUILL.ICO ../assets/dialogs/dialogs.json
python3 -I tools/test_res_pack.py resources/quill.json resources/quill.res ../assets/dialogs/dialogs.json
bench=0
if [ "${1:-}" = "--bench" ]; then
	bench=1
	cargo build --release --locked -p quill-win9x --features bench
	out=dist/QUILL32-BENCH.EXE
elif [ "${1:-}" = "--unicode-test" ]; then
	# The program of the placeholder goldens: a `*.U8T` file opens as UTF-8 (CORE-210). It is a test build and is never shipped.
	bench=1
	cargo build --release --locked -p quill-win9x --features unicode-test
	out=dist/QUILL32-U.EXE
else
	cargo build --release --locked -p quill-win9x
	out=dist/QUILL32.EXE
fi
target="${CARGO_TARGET_DIR:-$PWD/target}"
mkdir -p dist
cp "$target/win9x/release/quill32.exe" "$out"
echo "build: $out ($(wc -c < "$out") bytes)"
[ "$bench" = 0 ] || exit 0

# HOSTLINK.EXE, the ReactOS demo's guest helper: the same target and link line as QUILL32.EXE, without its resource file (the env
# variable replaces the config's rustflags, which name quill.res). A budget guard keeps it tiny: 24 KiB.
flags=(-C link-arg=/NODEFAULTLIB -C link-arg=/ENTRY:start -C link-arg=/SUBSYSTEM:WINDOWS,4.0 -C link-arg=/FIXED -C link-arg=/DYNAMICBASE:NO -C llvm-args=-min-jump-table-entries=1000)
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; echo "${flags[*]}") cargo build --release --locked -p quill-hostlink-exe
cp "$target/win9x/release/hostlink.exe" dist/HOSTLINK.EXE
# HLCLIP.EXE is the same package's test-only program (the end-to-end check's RTF copy); it is never put on a product disk.
cp "$target/win9x/release/hlclip.exe" dist/HLCLIP.EXE
size=$(wc -c < dist/HOSTLINK.EXE)
echo "build: dist/HOSTLINK.EXE ($size bytes)"
[ "$size" -le 24576 ] || { echo "build: HOSTLINK.EXE is over its 24 KiB budget" >&2; exit 1; }


# The modules, after the program: each one is a `cdylib` with its own link flags (its build.rs), copied here as an upper-case NAME.DLL.
# QUILLPDF.DLL is staged for the `pdf32` component (WP-MOD-10); the loader's test module and its variants go to dist/test/, which
# installer/tools/stage.sh never reads. The variants are the same code linked or labelled differently, so the test program can tell
# a refusal from an acceptance: another build id (clean, and development), another interface major, the program's own base.
mkdir -p dist/test
clean="$(printf '%08x' $((build & 0x7fffffff)))"
other="$(printf '%08x' $(((build & 0x7fffffff) ^ 1)))"
development="$(printf '%08x' $((((build & 0x7fffffff) ^ 1) | 0x80000000)))"
tst() { # the file's stem, then the variables to set (VAR=value ...) and the cargo features
	local name="$1"
	shift
	env "$@" cargo build --release --locked -p quill-mod-tst
	cp "$target/win9x/release/quilltst.dll" "dist/test/$name.DLL"
}
tst QUILLTST QUILL_BUILD_ID="$clean"
tst QUILLTSTR QUILL_BUILD_ID="$clean" QUILLTST_BASE=0x00400000 QUILLTST_MAP=QUILLTSTR.MAP
tst QUILLTSTB QUILL_BUILD_ID="$other" QUILLTST_MAP=QUILLTSTB.MAP
tst QUILLTSTD QUILL_BUILD_ID="$development" QUILLTST_MAP=QUILLTSTD.MAP
# QUILLPDF.DLL from another build, for the shell's refusal of a module that is not its own (never staged).
QUILL_BUILD_ID="$other" QUILLPDF_MAP=QUILLPDFB.MAP cargo build --release --locked -p quill-mod-pdf
cp "$target/win9x/release/quillpdf.dll" dist/test/QUILLPDFB.DLL
# QUILLPDF.DLL linked at the program's own base (0x00400000, always taken, so the loader must relocate it), for wine-pdf.sh (never staged).
QUILLPDF_BASE=0x00400000 QUILLPDF_MAP=QUILLPDFR.MAP cargo build --release --locked -p quill-mod-pdf
cp "$target/win9x/release/quillpdf.dll" dist/test/QUILLPDFR.DLL
# QUILLPIC.DLL (WP-MOD-9): from another build (the shell's refusal, the same grey box as a missing file), and linked at the program's own
# base so the loader must relocate it. Neither is staged.
QUILL_BUILD_ID="$other" QUILLPIC_MAP=QUILLPICB.MAP cargo build --release --locked -p quill-mod-pic
cp "$target/win9x/release/quillpic.dll" dist/test/QUILLPICB.DLL
QUILL_BUILD_ID="$clean" QUILLPIC_BASE=0x00400000 QUILLPIC_MAP=QUILLPICR.MAP cargo build --release --locked -p quill-mod-pic
cp "$target/win9x/release/quillpic.dll" dist/test/QUILLPICR.DLL
# The same module with the clean id whatever the tree is, so MODHOST.EXE (which carries the clean id) can cycle it.
QUILL_BUILD_ID="$clean" QUILLPIC_MAP=QUILLPICT.MAP cargo build --release --locked -p quill-mod-pic
cp "$target/win9x/release/quillpic.dll" dist/test/QUILLPICT.DLL
# The modules that are staged are built last, so the next build starts from the same artefacts.
cargo build --release --locked -p quill-mod-pdf
cp "$target/win9x/release/quillpdf.dll" dist/QUILLPDF.DLL
cargo build --release --locked -p quill-mod-pic
cp "$target/win9x/release/quillpic.dll" dist/QUILLPIC.DLL
env QUILL_BUILD_ID="$clean" QUILLTST_MAP=QUILLTSTM.MAP cargo build --release --locked -p quill-mod-tst --features wrong-major
cp "$target/win9x/release/quilltst.dll" dist/test/QUILLTSTM.DLL
QUILL_BUILD_ID="$clean" cargo build --release --locked -p quill-mod-host
cp "$target/win9x/release/modhost.exe" dist/test/MODHOST.EXE
echo "build: dist/test/ ($(ls dist/test | wc -l) files for the loader's test)"
