#!/usr/bin/env bash
# Runs Liminal Installer's `liminst` on this project, building it and its three runtimes at the pinned commit when needed.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: installer/tools/liminst.sh bin                print the path of the liminst binary (built if missing)
#        installer/tools/liminst.sh runtimes           print DOS=, WIN16= and WIN32= paths of the three SETUP.EXE runtimes
#        installer/tools/liminst.sh build -t ID ...    liminst build, with the target's runtime flag added
#        installer/tools/liminst.sh ARGS...            liminst ARGS... -C installer
#
# `installer/liminst.rev` holds the installer commit this project is built with. The checkout is, in order:
#   $LIMINAL_INSTALLER   a local checkout; a warning says when its HEAD is not the pinned commit
#   $LIMINST_HOME/<sha>  a clone made here (default ~/.cache/quill16-liminst), fetched from $LIMINST_REMOTE
# Build output stays under $LIMINST_HOME, never inside the checkout that $LIMINAL_INSTALLER names. The DOS runtime needs the
# CWSDPMI stub that its `dos/tools/fetch-tools.sh` downloads; set DOS_VENDOR to a folder that already holds it to skip that.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PIN="$(tr -d '[:space:]' <"$HERE/liminst.rev")"
HOME_DIR="${LIMINST_HOME:-$HOME/.cache/quill16-liminst}"
REMOTE="${LIMINST_REMOTE:-https://github.com/liminal-hq-labs/liminal-installer.git}"

checkout() {
	if [ -n "${LIMINAL_INSTALLER:-}" ]; then
		local head
		head="$(git -C "$LIMINAL_INSTALLER" rev-parse HEAD 2>/dev/null || echo unknown)"
		[ "$head" = "$PIN" ] || echo "liminst: $LIMINAL_INSTALLER is at $head, not the pinned $PIN" >&2
		echo "$LIMINAL_INSTALLER"
		return
	fi
	local dir="$HOME_DIR/$PIN"
	if [ ! -d "$dir/.git" ]; then
		mkdir -p "$HOME_DIR"
		git clone -q "$REMOTE" "$dir" >&2
	fi
	if ! git -C "$dir" cat-file -e "$PIN^{commit}" 2>/dev/null; then git -C "$dir" fetch -q origin >&2; fi
	git -C "$dir" checkout -q "$PIN" >&2
	echo "$dir"
}

BUILD="$HOME_DIR/build-${PIN:0:12}"

# What a build at this pin produced, kept apart from the checkout and the cargo targets so CI can cache just these files: the
# `liminst` binary and each target's runtime. A restored folder means no clone, no compile and no download (the key is the pin and
# the image, so a changed toolchain builds afresh). LIMINST_NO_PREBUILT=1 ignores it.
PREBUILT="$HOME_DIR/prebuilt-${PIN:0:12}"
prebuilt() { [ -z "${LIMINST_NO_PREBUILT:-}" ] && [ -f "$PREBUILT/$1" ]; }
keep() { mkdir -p "$PREBUILT" && cp "$2" "$PREBUILT/$1"; }

# The checkout is only made when something has to be built.
SRC=""
src() { [ -n "$SRC" ] || SRC="$(checkout)"; }

bin() {
	if prebuilt liminst; then
		echo "liminst: restored $PREBUILT/liminst, nothing built" >&2
		echo "$PREBUILT/liminst"
		return
	fi
	src
	local exe="$BUILD/cli/release/liminst"
	if [ ! -x "$exe" ] || [ -n "$(find "$SRC/crates" -newer "$exe" -name '*.rs' -print -quit)" ]; then
		(cd "$SRC" && CARGO_TARGET_DIR="$BUILD/cli" cargo build --release --locked -p li-cli) >&2
	fi
	keep liminst "$exe"
	echo "$exe"
}

# The DOS tools directory: $DOS_VENDOR when set; the shared CI image's $DOS_TOOLCHAIN when it holds CWSDPMI's stub (nothing is
# downloaded); otherwise empty, and the installer's own fetch-tools.sh fills dos/vendor (a developer's machine).
dos_vendor() {
	if [ -n "${DOS_VENDOR:-}" ]; then
		echo "$DOS_VENDOR"
	elif [ -f "${DOS_TOOLCHAIN:-/nonexistent}/cwsdpmi/bin/CWSDSTUB.EXE" ]; then
		echo "$DOS_TOOLCHAIN"
	fi
}

runtime() {
	case "$1" in
	dos)
		if prebuilt DOS-SETUP.EXE; then echo "$PREBUILT/DOS-SETUP.EXE"; return; fi
		src
		if [ ! -f "$SRC/dos/dist/SETUP.EXE" ]; then
			local vendor
			vendor="$(dos_vendor)"
			if [ -n "$vendor" ]; then
				echo "liminst: DOS tools from $vendor, nothing downloaded" >&2
			else
				bash "$SRC/dos/tools/fetch-tools.sh" >&2
			fi
			(cd "$SRC/dos" && DOS_VENDOR="${vendor:-${DOS_VENDOR:-}}" CARGO_TARGET_DIR="$BUILD/dos" bash build.sh) >&2
		fi
		keep DOS-SETUP.EXE "$SRC/dos/dist/SETUP.EXE"
		echo "$SRC/dos/dist/SETUP.EXE"
		;;
	win16)
		if prebuilt WIN16-SETUP.EXE; then echo "$PREBUILT/WIN16-SETUP.EXE"; return; fi
		src
		if [ ! -f "$SRC/retro/win16/out/SETUP.EXE" ]; then
			(cd "$SRC/retro/win16" && CARGO_TARGET_DIR="$BUILD/win16" bash build.sh) >&2
		fi
		keep WIN16-SETUP.EXE "$SRC/retro/win16/out/SETUP.EXE"
		echo "$SRC/retro/win16/out/SETUP.EXE"
		;;
	win32)
		if prebuilt WIN32-SETUP.EXE; then echo "$PREBUILT/WIN32-SETUP.EXE"; return; fi
		src
		if [ ! -f "$SRC/win32/dist/SETUP.EXE" ]; then
			(cd "$SRC/win32" && CARGO_TARGET_DIR="$BUILD/win32" bash build.sh) >&2
		fi
		keep WIN32-SETUP.EXE "$SRC/win32/dist/SETUP.EXE"
		echo "$SRC/win32/dist/SETUP.EXE"
		;;
	esac
}

# The runtime flag for a target id, from the project's targets.
flag_for() {
	case "$1" in
	dos-x86) echo "--dos-runtime $(runtime dos)" ;;
	win16-x86) echo "--win16-runtime $(runtime win16)" ;;
	windows-x86) echo "--win32-runtime $(runtime win32)" ;;
	*) echo "liminst: no runtime for target $1" >&2 && return 1 ;;
	esac
}

cmd="${1:-}"
case "$cmd" in
bin) bin ;;
runtimes)
	echo "DOS=$(runtime dos)"
	echo "WIN16=$(runtime win16)"
	echo "WIN32=$(runtime win32)"
	;;
build)
	shift
	exe="$(bin)"
	target=""
	prev=""
	for a in "$@"; do
		[ "$prev" = "-t" ] || [ "$prev" = "--target" ] && target="$a"
		prev="$a"
	done
	[ -n "$target" ] || { echo "liminst: build needs -t ID" >&2 && exit 2; }
	# Always pass the runtime: without one liminst looks for a `dos/build.sh` above the project, which here is Quill's own.
	# shellcheck disable=SC2046
	exec "$exe" -C "$HERE" build "$@" $(flag_for "$target")
	;;
"")
	echo "usage: installer/tools/liminst.sh bin | runtimes | build -t ID ... | LIMINST_ARGS..." >&2
	exit 2
	;;
*) exec "$(bin)" -C "$HERE" "$@" ;;
esac
