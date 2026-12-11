#!/usr/bin/env bash
# Fetches the Try Quill on ReactOS page's data (the saved desktop and the disk parts) from the release named in web-data.pin, checks it, and unpacks it into
# site/try-reactos/ (data/ and web-manifest.json), as the Pages build needs.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash scripts/fetch-web-data.sh [--local TAR] [--pin FILE] [--site DIR]
#   --local TAR   use TAR instead of downloading it: the same checks and the same unpacking, for a local run. With a pin that names data, TAR is held to its
#                 size and SHA-256 as a download is; with `none`, TAR is taken as it is and its sum is printed (a local look at a build that is not released)
#   --pin FILE    the pin (default site/try-reactos/web-data.pin)
#   --site DIR    the page's folder (default site/try-reactos)
#
# The pin's first line that is not a comment is `none` (nothing is fetched and nothing is written) or `URL SHA256 SIZE`. The tar's root is the page's folder:
# `web-manifest.json` and `data/`, nothing else. Nothing is written until the size, the SHA-256 and every member's name have been checked, and the unpacked
# data has to pass tools/stage-web.py --check. The release's address is read, never trusted: the sum in the pin is what is trusted.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
site="$root/site/try-reactos"
pin=""
local_tar=""

die() {
	echo "fetch-web-data: $1" >&2
	exit "${2:-1}"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--local | --pin | --site)
		[ "$#" -ge 2 ] || die "$1 needs a value" 2
		case "$1" in
		--local) local_tar="$2" ;;
		--pin) pin="$2" ;;
		--site) site="$2" ;;
		esac
		shift 2
		;;
	*) die "usage: bash scripts/fetch-web-data.sh [--local TAR] [--pin FILE] [--site DIR]" 2 ;;
	esac
done
[ -n "$pin" ] || pin="$site/web-data.pin"
[ -f "$pin" ] || die "$pin is missing"

entry=""
while IFS= read -r line || [ -n "$line" ]; do
	line="${line%$'\r'}"
	case "$line" in "" | "#"*) continue ;; esac
	entry="$line"
	break
done <"$pin"
[ -n "$entry" ] || die "$pin has no entry: write \`none\` or \`URL SHA256 SIZE\`"

url=""
want_sha=""
want_size=""
if [ "$entry" = "none" ]; then
	if [ -z "$local_tar" ]; then
		echo "fetch-web-data: no data pinned in $(basename "$pin"); nothing fetched, and the page keeps its \"not available\" wording"
		exit 0
	fi
else
	read -r url want_sha want_size extra <<<"$entry"
	[ -z "${extra:-}" ] && [ -n "$want_size" ] || die "the entry in $pin is not \`URL SHA256 SIZE\`"
	[[ "$url" =~ ^https://[^[:space:]]+$ ]] || die "the address in $pin is not an https address"
	[[ "$want_sha" =~ ^[0-9a-f]{64}$ ]] || die "the SHA-256 in $pin is not 64 lower-case hex digits"
	[[ "$want_size" =~ ^[0-9]+$ ]] || die "the size in $pin is not a number of bytes"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

tar_file="$work/data.tar"
if [ -n "$local_tar" ]; then
	[ -f "$local_tar" ] || die "$local_tar is not a file"
	tar_file="$local_tar"
	echo "fetch-web-data: using $local_tar"
else
	echo "fetch-web-data: downloading $url"
	curl --fail --silent --show-error --location --retry 5 --retry-all-errors --output "$tar_file" "$url"
fi

got_size="$(stat -c %s "$tar_file")"
got_sha="$(sha256sum "$tar_file" | cut -d' ' -f1)"
if [ -n "$want_sha" ]; then
	[ "$got_size" = "$want_size" ] || die "the tar is $got_size bytes, the pin says $want_size; nothing was written"
	[ "$got_sha" = "$want_sha" ] || die "the tar's SHA-256 is $got_sha, the pin says $want_sha; nothing was written"
else
	echo "fetch-web-data: not pinned: $got_size bytes, SHA-256 $got_sha"
fi

# Only web-manifest.json and files under data/, as plain files and folders: no absolute path, no `..`, no link or device.
listing="$work/listing"
tar -tvf "$tar_file" >"$listing" || die "the tar cannot be read"
while IFS= read -r row; do
	kind="${row:0:1}"
	[ "$kind" = "-" ] || [ "$kind" = "d" ] || die "the tar holds something that is not a plain file or folder: $row"
done <"$listing"
names="$work/names"
tar -tf "$tar_file" >"$names"
while IFS= read -r name; do
	name="${name#./}"
	case "$name" in
	*..* | /* | *\\*) die "the tar names an unsafe path: $name" ;;
	web-manifest.json | data | data/*) ;;
	*) die "the tar holds a file outside web-manifest.json and data/: $name" ;;
	esac
done <"$names"

unpacked="$work/unpacked"
mkdir "$unpacked"
tar -xf "$tar_file" -C "$unpacked" --no-same-owner --no-same-permissions
[ -f "$unpacked/web-manifest.json" ] || die "the tar has no web-manifest.json"
[ -d "$unpacked/data" ] || die "the tar has no data/ folder"

# What the page staged before is replaced as a whole, so data/ holds only what this manifest names. Each path is named; nothing is globbed.
mkdir -p "$site"
[ ! -e "$site/data" ] || rm -rf "$site/data"
[ ! -e "$site/web-manifest.json" ] || rm -f "$site/web-manifest.json"
mv "$unpacked/data" "$site/data"
mv "$unpacked/web-manifest.json" "$site/web-manifest.json"

python3 -I "$root/site/try-reactos/tools/stage-web.py" --check --out "$site" --v86 "$site/v86" || die "the unpacked data does not match its web-manifest.json"
echo "fetch-web-data: $(du -sb "$site/data" | cut -f1) bytes of data are in ${site#"$root"/}/"
