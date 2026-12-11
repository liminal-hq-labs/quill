#!/usr/bin/env bash
# Fetches the remix's base disc as remix/base.pin names it, holds it to the pinned size and SHA-256, keeps it under the work folder by its SHA-256 and prints
# its path. Nothing is trusted but the pin: a download that differs in size or sum is refused and nothing of it is kept.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash site/try-reactos/remix/fetch-base.sh [--work DIR] [--pin FILE]
#   --work DIR  where the disc is kept, as DIR/base/<SHA-256>.iso (default ~/.cache/quill-remix); never inside the repository
#   --pin FILE  another pin (default base.pin beside this script); used by the tests
# The last line on standard output is the disc's path; progress goes to standard error. A disc that is already there is hashed again before it is used.
# FETCH_BASE_ALLOW_FILE=1 lets the pin's address be a file:// one (the tests); otherwise only https:// is fetched.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
work="${QUILL_REMIX_WORK:-$HOME/.cache/quill-remix}"
pin="$here/base.pin"

die() {
	echo "fetch-base: $1" >&2
	exit "${2:-1}"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--work | --pin)
		[ "$#" -ge 2 ] || die "$1 needs a value" 2
		case "$1" in
		--work) work="$2" ;;
		--pin) pin="$2" ;;
		esac
		shift 2
		;;
	*) die "usage: bash site/try-reactos/remix/fetch-base.sh [--work DIR] [--pin FILE]" 2 ;;
	esac
done

[ -f "$pin" ] || die "$pin is missing" 2
# The pin is plain KEY=VALUE; it is read, never run.
pinned() {
	grep -E "^$1=" "$pin" | head -n 1 | cut -d= -f2- || true
}
url="$(pinned BASE_URL)"
size="$(pinned BASE_SIZE)"
sum="$(pinned BASE_SHA256)"
[ -n "$url" ] || die "$pin has no BASE_URL" 2
[[ "$size" =~ ^[0-9]+$ ]] || die "$pin's BASE_SIZE is not a number: '$size'" 2
[[ "$sum" =~ ^[0-9a-f]{64}$ ]] || die "$pin's BASE_SHA256 is not a lowercase SHA-256: '$sum'" 2
case "$url" in
https://*) ;;
file://*) [ "${FETCH_BASE_ALLOW_FILE:-}" = 1 ] || die "$pin's BASE_URL is not an https address" 2 ;;
*) die "$pin's BASE_URL is not an https address" 2 ;;
esac
case "$work" in "$repo"/*) die "--work must be outside the repository: $work" 2 ;; esac

dest="$work/base/$sum.iso"

# check FILE: the size, then the sum.
check() {
	local got
	got="$(stat -c %s "$1")"
	[ "$got" = "$size" ] || {
		echo "fetch-base: $1 is $got bytes, the pin says $size" >&2
		return 1
	}
	got="$(sha256sum "$1" | cut -d' ' -f1)"
	[ "$got" = "$sum" ] || {
		echo "fetch-base: $1 has SHA-256 $got, the pin says $sum" >&2
		return 1
	}
}

if [ -f "$dest" ]; then
	if check "$dest"; then
		echo "fetch-base: $dest (kept, checked again)" >&2
		echo "$dest"
		exit 0
	fi
	echo "fetch-base: the kept disc does not match its name; fetching it again" >&2
	rm -f "$dest"
fi

mkdir -p "$work/base"
tmp="$(mktemp "$work/base/.fetch.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
echo "fetch-base: downloading $url" >&2
curl -fL --retry 3 --retry-delay 5 --silent --show-error -o "$tmp" "$url" || die "the download failed: $url"
check "$tmp" || die "the download is not the pinned disc; not kept"
mv "$tmp" "$dest"
trap - EXIT
echo "fetch-base: $dest" >&2
echo "$dest"
