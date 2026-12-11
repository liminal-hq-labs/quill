#!/usr/bin/env bash
# Builds Quill's remix of Afterglow for ReactOS as a v86 image with the Remix Builder pinned in remix-builder.pin: fetches the base disc by base.pin, fills this
# folder from Quill's own build, and runs the builder's scripts/build-v86.sh. The remix's Quill-side counterpart of qagrr/build-with-rl.sh.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Usage: build-with-remix.sh [--work DIR] [--quill-dir DIR | --build-quill] [--allow-stale-quill] [--out DIR] [--iso FILE] [--keep-image] [--dry-run]
#   --work DIR       where the base disc, the Remix Builder's checkout, the Afterglow source and the engine's scratch go (default ~/.cache/quill-remix); never inside the repository
#   --quill-dir DIR  folder with QUILL.EXE, QUILL32.EXE, QUILLPIC.DLL, QUILLPDF.DLL and EN_CA.DIC (the Quill builds and the dictionary); needed unless --dry-run or --build-quill. The link helper, its modules and
#                    the tray icon are not built here: they come from site/try-reactos/vendor/v86-host-link/guest/, after tools/check-v86-host-link.sh has checked their hashes
#   --build-quill    build those four programs (win16/build.sh, win9x/build.sh) and the dictionary (quill-dict, SCOWL size 50, as scripts/build-try.sh makes it) from this checkout into
#                    WORK/quill-dir and use them
#   --allow-stale-quill  accept a --quill-dir whose programs are older than the last commit that touched the Win16, Win32, core or asset sources
#   --out DIR        the outputs: parts/, build-manifest.json, image.json and notices/ (default WORK/dist); outside every git repository
#   --iso FILE       use this disc instead of fetching the one base.pin names; it is held to the same SHA-256
#   --keep-image     keep the installed raw disk as WORK/e/images/<lock SHA-256>.img, for qagrr/check-win16.sh
#   --dry-run        check the pins and print every step with what it would run; fetch, build and write nothing
# The folder is never written: the build copies it to WORK/remix (without files/, wallpapers/ and any lock), names the disc in the copy's [base] iso_path as `remix init`
# does, makes its .remix/owned marker and fills it. Hidden, for the tests: --remix DIR (the folder to copy; default this one), --remix-builder DIR (use this checkout and do not fetch), --base-pin FILE, --rb-pin FILE,
#   --afterglow-svg FILE (the wallpaper's SVG master instead of the pinned Afterglow source).
# Environment:
#   RB_REPO        where to fetch the Remix Builder from (default https://github.com/liminal-hq-labs/remix-builder.git)
#   QUILL_COMMIT   the Quill commit recorded in the build manifest (default this checkout's HEAD)
# The build runs, in order: the pins, the base disc (fetch-base.sh), the Remix Builder at its pinned commit, the Quill programs, the vendored helpers and Ghostwriter
# (both held to their hashes), the demo files, the dictionary, QUILL.INI (demo/QUILL.INI) and the icons, the wallpaper (the pinned Afterglow SVG, `quillify.py --dither 1`), then
#   build-v86.sh --remix --iso --out --fork-commit BASE_COMMIT --notices OUT/notices --extra quill_commit=... --extra remix_builder_commit=...
# which is quill-contract/2 of the Remix Builder. The saved state, its check and the staging are the next steps (qagrr/build-state.sh and check-state.sh, tools/stage-web.py).
# Needs git, curl, python3 with numpy and Pillow, rsvg-convert, ImageMagick 7 and what the Remix Builder's build-v86.sh needs (QEMU, mtools, xorriso, zstd).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
try="$(cd "$here/.." && pwd)"
repo="$(cd "$here/../../.." && pwd)"
export PYTHONDONTWRITEBYTECODE=1

die() {
	echo "build-with-remix.sh: $1" >&2
	exit "${2:-2}"
}

work="${QUILL_REMIX_WORK:-$HOME/.cache/quill-remix}"
quill_dir=
out=
iso=
remix="$here"
rb_dir=
base_pin="$here/base.pin"
rb_pin="$here/remix-builder.pin"
svg=
dry_run=0
keep=()
build_quill=0
allow_stale=0
while [ "$#" -gt 0 ]; do
	case "$1" in
	--dry-run)
		dry_run=1
		shift
		;;
	--build-quill)
		build_quill=1
		shift
		;;
	--keep-image)
		keep=(--keep-image)
		shift
		;;
	--allow-stale-quill)
		allow_stale=1
		shift
		;;
	--work | --quill-dir | --out | --iso | --remix | --remix-builder | --base-pin | --rb-pin | --afterglow-svg)
		[ "$#" -ge 2 ] || die "$1 needs a value"
		case "$1" in
		--work) work="$2" ;;
		--quill-dir) quill_dir="$2" ;;
		--out) out="$2" ;;
		--iso) iso="$2" ;;
		--remix) remix="$2" ;;
		--remix-builder) rb_dir="$2" ;;
		--base-pin) base_pin="$2" ;;
		--rb-pin) rb_pin="$2" ;;
		--afterglow-svg) svg="$2" ;;
		esac
		shift 2
		;;
	*) die "unknown argument: $1" ;;
	esac
done
work="$(realpath -m "$work")"
out="$(realpath -m "${out:-$work/dist}")"
case "$work" in "$repo"/*) die "--work must be outside the repository: $work" ;; esac
case "$out" in "$repo"/*) die "--out must be outside the repository: $out" ;; esac
[ "$build_quill" = 0 ] || [ -z "$quill_dir" ] || die "--build-quill and --quill-dir exclude each other"
[ -f "$remix/remix.toml" ] || die "$remix is not a remix folder (no remix.toml)"

# The pins. Each is read, never run.
[ -f "$base_pin" ] || die "$base_pin is missing"
[ -f "$rb_pin" ] || die "$rb_pin is missing"
base_value() {
	grep -E "^$1=" "$base_pin" | head -n 1 | cut -d= -f2- || true
}
fork_commit="$(base_value BASE_COMMIT)"
base_sha="$(base_value BASE_SHA256)"
[[ "$fork_commit" =~ ^[0-9a-f]{40}$ ]] || die "$base_pin's BASE_COMMIT is not a 40-digit commit: '$fork_commit'" 1
[[ "$base_sha" =~ ^[0-9a-f]{64}$ ]] || die "$base_pin's BASE_SHA256 is not a SHA-256: '$base_sha'" 1
# The first line that is not a comment is the tag (`none` until the builder has one); the second is the commit.
rb_lines="$(grep -Ev '^[[:space:]]*(#|$)' "$rb_pin" || true)"
rb_tag="$(sed -n 1p <<<"$rb_lines")"
rb_commit="$(sed -n 2p <<<"$rb_lines")"
[ -n "$rb_tag" ] || die "$rb_pin has no tag line (use none)" 1
[[ "$rb_commit" =~ ^[0-9a-f]{40}$ ]] || die "$rb_pin holds no 40-digit commit on its second line" 1

# The saver's sum, from the vendored folder's own SHA256SUMS.
saver_dir="$try/vendor/afterglow-savers"
saver_sum="$(grep -E '(^|[ *])AGQUILL\.SCR$' "$saver_dir/SHA256SUMS" | head -n 1 | cut -d' ' -f1 || true)"
[[ "$saver_sum" =~ ^[0-9a-f]{64}$ ]] || die "$saver_dir/SHA256SUMS names no AGQUILL.SCR sum" 1

quill_commit="${QUILL_COMMIT:-$(git -C "$repo" rev-parse HEAD 2>/dev/null || true)}"
[[ "$quill_commit" =~ ^[0-9a-f]{40}$ ]] || die "the Quill commit is unknown: set QUILL_COMMIT to a 40-digit commit" 1

rb_cache="${RB_SRC_CACHE:-$work/remix-builder}"
afterglow_cache="$work/afterglow"
rb_repo="${RB_REPO:-https://github.com/liminal-hq-labs/remix-builder.git}"

# step TEXT: print the step; with --dry-run nothing else is done.
step() {
	echo "== $1" >&2
}

step "pins: the disc $base_sha (fork commit $fork_commit), the Remix Builder $rb_commit (tag $rb_tag), Quill $quill_commit"

if [ "$dry_run" = 1 ]; then
	if [ -n "$iso" ]; then step "would use the disc $iso, held to the pinned SHA-256"; else step "would run fetch-base.sh --work $work (download, size and SHA-256 check, kept as $work/base/$base_sha.iso)"; fi
	if [ -n "$rb_dir" ]; then step "would use the Remix Builder checkout $rb_dir"; else step "would fetch $rb_repo at $rb_commit into $rb_cache/$rb_commit"; fi
	if [ "$build_quill" = 1 ]; then step "would build QUILL.EXE (win16/build.sh), QUILL32.EXE, QUILLPIC.DLL and QUILLPDF.DLL (win9x/build.sh) and EN_CA.DIC (quill-dict, SCOWL size 50) into $work/quill-dir"; else step "would use the programs in ${quill_dir:-the --quill-dir folder}"; fi
	step "would check the host-link helpers (tools/check-v86-host-link.sh) and AGQUILL.SCR (tools/check-vendored-saver.sh)"
	step "would copy $remix to $work/remix, name the disc in its [base] iso_path and fill its files/ (the programs, the dictionary, QUILL.INI, the helpers, the demo files, the icons, AGQUILL.SCR) and wallpapers/"
	if [ -n "$svg" ]; then step "would make the wallpaper from $svg with quillify.py --dither 1"; else step "would fetch the pinned Afterglow source (fetch-afterglow.sh into $afterglow_cache) and make the wallpaper with quillify.py --dither 1"; fi
	step "would make $work/remix/.remix/owned (the engine's marker)"
	step "would run build-v86.sh --remix $work/remix --iso DISC --out $out --work $work/e --fork-commit $fork_commit --notices $out/notices${keep[*]:+ ${keep[*]}} --extra quill_commit=$quill_commit --extra remix_builder_commit=$rb_commit"
	exit 0
fi

# The base disc.
if [ -n "$iso" ]; then
	[ -f "$iso" ] || die "$iso is not a file"
	iso="$(realpath "$iso")"
	[ "$(sha256sum "$iso" | cut -d' ' -f1)" = "$base_sha" ] || die "$iso is not the pinned disc ($base_sha)" 1
else
	step "the base disc"
	iso="$(bash "$here/fetch-base.sh" --work "$work" --pin "$base_pin" | tail -n 1)"
fi

# The Remix Builder: exactly the pinned commit, checked after the fetch.
if [ -z "$rb_dir" ]; then
	step "the Remix Builder at $rb_commit"
	rb_dir="$rb_cache/$rb_commit"
	if [ "$(git -C "$rb_dir" rev-parse HEAD 2>/dev/null || true)" != "$rb_commit" ]; then
		rm -rf "$rb_dir"
		mkdir -p "$rb_dir"
		git -C "$rb_dir" init -q
		git -C "$rb_dir" fetch -q --depth 1 "$rb_repo" "$rb_commit"
		git -C "$rb_dir" checkout -q --detach FETCH_HEAD
		[ "$(git -C "$rb_dir" rev-parse HEAD)" = "$rb_commit" ] || die "fetched the wrong Remix Builder commit" 1
	fi
fi
[ -f "$rb_dir/scripts/build-v86.sh" ] || die "$rb_dir has no scripts/build-v86.sh" 1

if [ "$build_quill" = 1 ]; then
	quill_dir="$work/quill-dir"
	step "build the Quill programs into $quill_dir"
	mkdir -p "$quill_dir"
	OUT_DIR="$quill_dir" bash "$repo/win16/build.sh"
	bash "$repo/win9x/build.sh"
	cp "$repo/win9x/dist/QUILL32.EXE" "$repo/win9x/dist/QUILLPIC.DLL" "$repo/win9x/dist/QUILLPDF.DLL" "$quill_dir/"
	# The Canadian English dictionary, from the SCOWL lists in dict/scowl at size 50 (quill-dict's default), as scripts/build-try.sh makes it for the DOS page.
	rm -rf "$work/dic"
	(cd "$repo" && CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$work/target-host}" cargo run -q --release --locked -p quill-dict -- "$work/dic")
	cp "$work/dic/EN_CA.DIC" "$quill_dir/"
fi
[ -n "$quill_dir" ] || die "--quill-dir or --build-quill is needed"
for name in QUILL.EXE QUILL32.EXE QUILLPIC.DLL QUILLPDF.DLL EN_CA.DIC; do
	[ -f "$quill_dir/$name" ] || die "$quill_dir/$name is missing (win16/build.sh, win9x/build.sh and quill-dict make it)" 1
done

# A program older than its sources is the mistake this guards against: a cached folder once made a disk whose Windows 3.x Quill crashed on a bug that main had fixed.
if [ "$allow_stale" = 0 ]; then
	newest="$(git -C "$repo" log -1 --format=%ct -- win16 win9x crates assets Cargo.lock 2>/dev/null || echo 0)"
	for name in QUILL.EXE QUILL32.EXE; do
		if [ "$(stat -c %Y "$quill_dir/$name")" -lt "${newest:-0}" ]; then
			die "$quill_dir/$name is older than the last commit that touched the sources; rebuild it (--build-quill) or pass --allow-stale-quill" 1
		fi
	done
fi

step "the vendored helpers and Ghostwriter"
bash "$repo/tools/check-v86-host-link.sh"
bash "$repo/tools/check-vendored-saver.sh"
[ "$(sha256sum "$saver_dir/AGQUILL.SCR" | cut -d' ' -f1)" = "$saver_sum" ] || die "AGQUILL.SCR is not the one SHA256SUMS names" 1

step "copy $remix to $work/remix and name the disc"
case "$iso" in *[\"\\]*) die "the disc's path has a quote or a backslash: $iso" ;; esac
src="$remix"
remix="$work/remix"
rm -rf "$remix"
mkdir -p "$remix"
cp -R "$src/remix.toml" "$remix/"
for sub in reg licences; do [ ! -d "$src/$sub" ] || cp -R "$src/$sub" "$remix/$sub"; done
# `remix init` writes the disc's path under [base], and the engine stops with base.missing without it.
grep -q '^\[base\]$' "$remix/remix.toml" || die "$src/remix.toml has no [base] table" 1
sed -i "/^\[base\]\$/a iso_path = \"$iso\"" "$remix/remix.toml"
# The engine writes remix.lock.json only into a folder that holds .remix/owned.
mkdir -p "$remix/.remix"
: >"$remix/.remix/owned"

step "fill $remix"
files="$remix/files/Quill"
mkdir -p "$files" "$remix/files/system32" "$remix/wallpapers"
cp "$quill_dir/QUILL.EXE" "$quill_dir/QUILL32.EXE" "$quill_dir/QUILLPIC.DLL" "$quill_dir/QUILLPDF.DLL" "$files/"
# The dictionary beside the programs (both look for it there) and the settings that turn Check Spelling as You Type on in both. Windows reads text with CR LF line ends.
cp "$quill_dir/EN_CA.DIC" "$files/"
sed 's/$/\r/' "$try/demo/QUILL.INI" >"$files/QUILL.INI"
cp "$try"/vendor/v86-host-link/guest/*.EXE "$try"/vendor/v86-host-link/guest/*.DLL "$files/"
cp "$try/demo/demo.qld" "$files/DEMO.QLD"
cp "$try/demo/demo.rtf" "$files/DEMO.RTF"
cp "$try/demo/demo16.qld" "$files/DEMO16.QLD"
cp "$try/demo/demo16.rtf" "$files/DEMO16.RTF"
cp "$try/demo/QUILL.HLP" "$files/QUILL.HLP"
cp "$saver_dir/AGQUILL.SCR" "$remix/files/system32/AGQUILL.SCR"
python3 -I "$try/guest/make_desk_icon.py" "$files/QUILLDESK.ICO"
python3 -I "$try/guest/make_desk_icon.py" --win31 "$files/QUILL31DESK.ICO"

# The wallpaper: the Afterglow scene the pin names, with the Quill emblem on its sun, cut to 1024 x 768 with Afterglow's own seeded dither.
if [ -z "$svg" ]; then
	step "the pinned Afterglow source"
	afterglow="$(bash "$try/guest/fetch-afterglow.sh" "$afterglow_cache" | tail -n 1)"
	scene="$(grep -E '^AFTERGLOW_WALLPAPER=' "$try/guest/afterglow.pin" | head -n 1 | cut -d= -f2-)"
	[ -n "$scene" ] || die "guest/afterglow.pin names no AFTERGLOW_WALLPAPER" 1
	svg="$afterglow/$scene"
fi
[ -f "$svg" ] || die "the wallpaper's SVG is missing: $svg" 1
step "the wallpaper from $svg"
python3 -I "$try/guest/quillify.py" "$svg" "$remix/wallpapers/quill-afterglow.bmp" --dither 1

step "build-v86.sh at the Remix Builder $rb_commit"
mkdir -p "$work/e"
bash "$rb_dir/scripts/build-v86.sh" \
	--remix "$remix" --iso "$iso" --out "$out" --work "$work/e" \
	--fork-commit "$fork_commit" --notices "$out/notices" \
	--extra "quill_commit=$quill_commit" --extra "remix_builder_commit=$rb_commit" "${keep[@]}"
echo "== done: $out" >&2
