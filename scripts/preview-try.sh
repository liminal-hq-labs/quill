#!/usr/bin/env bash
# Serves the try-me pages (Try Quill on DOS and Quill on ReactOS, with their licences pages) on this computer, the way Pages serves them under /quill/, so they can be
# looked at before anything is published. Opens no window: it prints the addresses, and --shots takes headless pictures instead.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash scripts/preview-try.sh [--data TAR] [--dos] [--port N] [--shots DIR] [--no-start]
#   --data TAR    unpack a data tar (scripts/fetch-web-data.sh --local) first, so Start works on the ReactOS page; without it the page shows its
#                 "not available" cover, as it will while site/try-reactos/web-data.pin is `none`
#   --dos         build the DOS page's disk bundle first (scripts/build-try.sh --build; needs mtools and the DOS toolchain), so its Start works
#   --port N      the port on 127.0.0.1 (default 8080)
#   --shots DIR   do not stay running: serve, take headless pictures of every page into DIR (harness/preview-shots.ts; Chromium and bun), and stop
#   --no-start    with --shots, do not press Start on the ReactOS page
#
# The emulator (v86) is fetched once by tools/fetch-v86.sh. The server is Python's, bound to 127.0.0.1 only, and serves a folder that holds one link, quill -> site/, so
# the pages are at /quill/try/ and /quill/try-reactos/. Nothing is written outside site/ (the fetched, git-ignored files) and a temporary folder.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
site="$root/site"
port=8080
data=""
dos=0
shots=""
start=1

die() {
	echo "preview-try: $1" >&2
	exit "${2:-1}"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--dos)
		dos=1
		shift
		;;
	--no-start)
		start=0
		shift
		;;
	--data | --port | --shots)
		[ "$#" -ge 2 ] || die "$1 needs a value" 2
		case "$1" in
		--data) data="$2" ;;
		--port) port="$2" ;;
		--shots) shots="$2" ;;
		esac
		shift 2
		;;
	*) die "usage: bash scripts/preview-try.sh [--data TAR] [--dos] [--port N] [--shots DIR] [--no-start]" 2 ;;
	esac
done
[[ "$port" =~ ^[0-9]+$ ]] || die "--port is not a number" 2

if [ ! -f "$site/try-reactos/v86/libv86.mjs" ]; then
	bash "$site/try-reactos/tools/fetch-v86.sh"
fi
if [ -n "$data" ]; then
	bash "$here/fetch-web-data.sh" --local "$data"
fi
if [ "$dos" = 1 ]; then
	bash "$here/build-try.sh" --build
elif [ ! -f "$site/try/try-manifest.json" ]; then
	echo "preview-try: the DOS page's disk bundle is not built, so its Start will say so (add --dos to build it)"
fi

serve_dir="$(mktemp -d)"
log="$(mktemp)"
server_pid=""
cleanup() {
	[ -z "$server_pid" ] || kill "$server_pid" 2>/dev/null || true
	rm -f "$serve_dir/quill" "$log"
	rmdir "$serve_dir" 2>/dev/null || true
}
trap cleanup EXIT
ln -s "$site" "$serve_dir/quill"

python3 -I -m http.server "$port" --bind 127.0.0.1 --directory "$serve_dir" >"$log" 2>&1 &
server_pid=$!
for _ in $(seq 1 50); do
	curl --silent --fail --output /dev/null "http://127.0.0.1:$port/quill/try-reactos/" && break
	kill -0 "$server_pid" 2>/dev/null || die "the server did not start (is port $port in use?): $(cat "$log")"
	sleep 0.2
done
curl --silent --fail --output /dev/null "http://127.0.0.1:$port/quill/try-reactos/" || die "the server does not answer on port $port"

echo "preview-try: serving $site"
echo "  Try Quill on DOS         http://127.0.0.1:$port/quill/try/"
echo "  Quill on ReactOS         http://127.0.0.1:$port/quill/try-reactos/"
echo "  ReactOS licences         http://127.0.0.1:$port/quill/try-reactos/licences.html"
echo "  DOS licences             http://127.0.0.1:$port/quill/try/licences.html"

if [ -n "$shots" ]; then
	cd "$site/try-reactos/harness"
	[ -d node_modules/playwright-core ] || bun install
	args=("$shots")
	[ "$start" = 1 ] || args+=(--no-start)
	status=0
	BASE="http://127.0.0.1:$port/quill" bun preview-shots.ts "${args[@]}" || status=$?
	exit "$status"
fi

echo "preview-try: press Ctrl+C to stop"
wait "$server_pid"
