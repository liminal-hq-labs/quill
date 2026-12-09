#!/usr/bin/env bash
# Packs a staged build of the Quill on ReactOS page into the files of a data release: the tar that scripts/fetch-web-data.sh unpacks, SHA256SUMS, the
# image's source and credits notices, and licences.md. Prints the web-data.pin line that names the tar once the release exists.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash site/try-reactos/remix/pack-web.sh --site DIR --notices DIR --out DIR [--tag TAG] [--repo OWNER/NAME]
#   --site DIR     the page's folder after tools/stage-web.py: web-manifest.json and data/ (default site/try-reactos)
#   --notices DIR  the image's licence package, which the Remix Builder's build-v86.sh --notices copies out of its stage (quill-contract/2):
#                  SOURCE.txt, CREDITS.txt, REMIX-CHANGES.txt, REMIX-README.txt, inventory.json and LICENSES/. Needs the Remix Builder change that adds
#                  --notices; until it is pinned in remix-builder.pin, make the folder with `remix-engine remix-iso` as the launch plan's fallback says
#   --out DIR      where the release's files go: a folder that does not exist or is empty
#   --tag TAG      the release's tag (default try-reactos-data-0.1.0-alpha.1), used for the address in the pin line
#   --repo OWNER/NAME  the release's repository (default liminal-hq-labs/quill)
#
# Writes, into OUT: try-reactos-data-<first 12 hex of its SHA-256>.tar (web-manifest.json and data/, in sorted order, with the build's own time, root as
# owner: the same input gives the same tar), SOURCE.txt, CREDITS.txt, REMIX-CHANGES.txt, LICENSES.tar, licences.md and SHA256SUMS (all of them), and
# pin-line.txt (the line for site/try-reactos/web-data.pin; not a release asset). The release is made by the owner; this script uploads nothing.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
site="$root/site/try-reactos"
notices=""
out=""
tag="try-reactos-data-0.1.0-alpha.1"
repo="liminal-hq-labs/quill"

die() {
	echo "pack-web: $1" >&2
	exit "${2:-1}"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--site | --notices | --out | --tag | --repo)
		[ "$#" -ge 2 ] || die "$1 needs a value" 2
		case "$1" in
		--site) site="$2" ;;
		--notices) notices="$2" ;;
		--out) out="$2" ;;
		--tag) tag="$2" ;;
		--repo) repo="$2" ;;
		esac
		shift 2
		;;
	*) die "usage: bash site/try-reactos/remix/pack-web.sh --site DIR --notices DIR --out DIR [--tag TAG] [--repo OWNER/NAME]" 2 ;;
	esac
done
[ -n "$notices" ] || die "--notices is needed: the image's licence package (SOURCE.txt, CREDITS.txt, REMIX-CHANGES.txt, LICENSES/)" 2
[ -n "$out" ] || die "--out is needed" 2
[[ "$tag" =~ ^[A-Za-z0-9._-]+$ ]] || die "the tag has characters a release address cannot hold"
[[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "--repo is not OWNER/NAME"

[ -f "$site/web-manifest.json" ] || die "$site/web-manifest.json is missing: stage the build first (tools/stage-web.py)"
for need in SOURCE.txt CREDITS.txt REMIX-CHANGES.txt; do
	[ -f "$notices/$need" ] || die "$notices/$need is missing"
done
[ -d "$notices/LICENSES" ] || die "$notices/LICENSES is missing"

# What goes into the tar is what the manifest names and nothing else; check it before packing.
python3 -I "$root/site/try-reactos/tools/stage-web.py" --check --out "$site" --v86 "$site/v86" || die "the staged data does not match its web-manifest.json"

built="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["built"])' "$site/web-manifest.json")"
epoch="$(date -u -d "$built" +%s)" || die "the manifest's built time is not a date: $built"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
tar_args=(--sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" --format=gnu)

tar "${tar_args[@]}" -cf "$work/data.tar" -C "$site" web-manifest.json data
sha="$(sha256sum "$work/data.tar" | cut -d' ' -f1)"
size="$(stat -c %s "$work/data.tar")"
name="try-reactos-data-${sha:0:12}.tar"
tar "${tar_args[@]}" -cf "$work/LICENSES.tar" -C "$notices" LICENSES

# The facts the notes state are read from the manifest, not typed.
facts="$(python3 -I - "$site/web-manifest.json" <<'PY'
import json, sys
m = json.load(open(sys.argv[1]))
base = m.get("base") or {}
print("built=" + str(m.get("built", "")))
print("quill=" + str(m.get("quill", "")))
print("builder=" + str(m.get("remixBuilder", "")))
print("fork=" + str(base.get("fork", "")))
print("iso=" + str(base.get("iso", "")))
print("parts=" + str(m.get("partsSha256", "")))
print("state=" + str(m.get("stateSha256", "")))
print("stateBytes=" + str(m.get("stateBytes", "")))
PY
)"
fact() { grep -m1 "^$1=" <<<"$facts" | cut -d= -f2-; }

# OUT is a folder of its own: a release's files are never mixed with an earlier one's.
if [ -d "$out" ] && [ -n "$(ls -A "$out")" ]; then die "$out is not empty; give each pack its own folder"; fi
mkdir -p "$out"
mv "$work/data.tar" "$out/$name"
mv "$work/LICENSES.tar" "$out/LICENSES.tar"
cp "$notices/SOURCE.txt" "$notices/CREDITS.txt" "$notices/REMIX-CHANGES.txt" "$out/"

{
	echo "# Quill on ReactOS: the data release $tag"
	echo
	echo "The saved desktop and the disk parts the Quill on ReactOS page is served with, for an **unofficial** build of ReactOS 0.4.16 made by Liminal HQ Labs through Afterglow for ReactOS 0.1.0 alpha 1. **Pre-release and experimental:** tried only in virtual machines and in the v86 emulator. It is not made, endorsed or supported by the ReactOS Project, and it is not for installing on a real computer."
	echo
	echo "## This build"
	echo
	echo "- **Tar:** \`$name\`, $size bytes, SHA-256 \`$sha\` (the page's \`web-data.pin\` names it)"
	echo "- **Built:** $(fact built)"
	[ -z "$(fact quill)" ] || echo "- **Quill commit:** \`$(fact quill)\`"
	[ -z "$(fact builder)" ] || echo "- **Remix Builder commit:** \`$(fact builder)\`"
	[ -z "$(fact fork)" ] || echo "- **Afterglow for ReactOS fork commit:** \`$(fact fork)\`, tag \`v0.1.0-alpha.1\`: <https://github.com/liminal-hq-labs/afterglow-for-reactos/tree/$(fact fork)>"
	[ -z "$(fact iso)" ] || echo "- **Disc SHA-256:** \`$(fact iso)\`"
	echo "- **Disk parts SHA-256:** \`$(fact parts)\`"
	echo "- **Saved desktop SHA-256:** \`$(fact state)\` ($(fact stateBytes) bytes)"
	echo
	echo "## What the release holds"
	echo
	echo "- \`$name\`: \`web-manifest.json\` and \`data/\`, the files \`scripts/fetch-web-data.sh\` unpacks into \`site/try-reactos/\`"
	echo "- \`SOURCE.txt\`: every source of the image and where to get it, with its commit"
	echo "- \`CREDITS.txt\`, \`REMIX-CHANGES.txt\` and \`LICENSES.tar\`: the credits, every change made to the disc, and the licence texts"
	echo "- \`SHA256SUMS\`: the sum of each of these files"
	echo
	echo "## Source and the written offer"
	echo
	echo "The corresponding source for the ReactOS parts is the fork repository at the tag above. If you cannot get the source of any program in the image that is under the GNU General Public Licence or the GNU Lesser General Public Licence from the addresses in \`SOURCE.txt\`, ask in Quill's issue tracker, <https://github.com/$repo/issues>, and say which build you were served. The offer is valid for at least three years from the date you were served the image, and any charge will be no more than the cost of physically providing the copy."
	echo
	echo "ReactOS is a trademark of the ReactOS Project. Windows is a trademark of Microsoft."
} >"$out/licences.md"

(cd "$out" && sha256sum "$name" SOURCE.txt CREDITS.txt REMIX-CHANGES.txt LICENSES.tar licences.md >SHA256SUMS)

url="https://github.com/$repo/releases/download/$tag/$name"
echo "$url $sha $size" >"$out/pin-line.txt"

echo "pack-web: wrote $name ($size bytes) and its notes to $out"
echo "pack-web: the line for site/try-reactos/web-data.pin, once the release $tag has these files:"
cat "$out/pin-line.txt"
