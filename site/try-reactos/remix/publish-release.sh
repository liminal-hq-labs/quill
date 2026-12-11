#!/usr/bin/env bash
# Creates the Quill pre-release that holds the try-me data, from the files the data workflow packed, and refuses to touch a release or a tag that already exists.
# Run by .github/workflows/reactos-remix.yml's publish job only; the owner starts that workflow, and nothing else calls this.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash site/try-reactos/remix/publish-release.sh --dir DIR --tag TAG --repo OWNER/NAME --target SHA [--check-only]
#   --dir DIR      the downloaded artefact: files/ (the pack's output) and release-notes.md
#   --tag TAG      the release's tag; must be `try-reactos-data-` and a version, so it can never be a `v*` tag that release.yml would act on
#   --repo OWNER/NAME  the repository the release goes to
#   --target SHA   the commit the new tag points at (the run's own commit)
#   --check-only   only check that the release and the tag are free (the workflow does this before it spends hours building)
# Needs the GitHub command line, authenticated through GH_TOKEN (contents: write to create; contents: read to check). The release is made as a pre-release, not the
# latest, with every file of files/ except pin-line.txt; it is read back afterwards. A release or tag that exists, in any state (a draft too), stops the script with
# exit 1 and nothing changes: a published release is never edited or replaced (SITE-155).
set -euo pipefail

dir=""
tag=""
repo=""
target=""
check_only=0

die() {
	echo "publish-release: $1" >&2
	exit "${2:-1}"
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--check-only)
		check_only=1
		shift
		;;
	--dir | --tag | --repo | --target)
		[ "$#" -ge 2 ] || die "$1 needs a value" 2
		case "$1" in
		--dir) dir="$2" ;;
		--tag) tag="$2" ;;
		--repo) repo="$2" ;;
		--target) target="$2" ;;
		esac
		shift 2
		;;
	*) die "usage: bash site/try-reactos/remix/publish-release.sh --dir DIR --tag TAG --repo OWNER/NAME --target SHA [--check-only]" 2 ;;
	esac
done
[[ "$tag" =~ ^try-reactos-data-[0-9][A-Za-z0-9._-]*$ ]] || die "the tag must look like try-reactos-data-0.1.0-alpha.2" 2
[[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "--repo is not OWNER/NAME" 2
[[ "$target" =~ ^[0-9a-f]{40}$ ]] || die "--target is not a 40-digit commit" 2
command -v gh >/dev/null || die "the GitHub command line is needed" 2

# Free means: no release of that tag (drafts count), and no such tag. A lookup that fails for any other reason than "not found" stops the script, because
# `gh release create` would quietly reuse an existing tag.
listed="$(gh release list --repo "$repo" --limit 1000 --json tagName --jq '.[].tagName')" || die "could not list the releases of $repo"
if grep -qxF "$tag" <<<"$listed"; then die "a release $tag already exists in $repo; a published release is never replaced"; fi
if answer="$(gh api "repos/$repo/git/ref/tags/$tag" 2>&1)"; then
	die "the tag $tag already exists in $repo; a published release is never replaced"
elif ! grep -q 'Not Found' <<<"$answer"; then
	die "could not tell whether the tag $tag exists: $answer"
fi
echo "publish-release: $tag is free in $repo"
[ "$check_only" = 0 ] || exit 0

[ -d "$dir/files" ] || die "$dir/files is missing"
[ -f "$dir/release-notes.md" ] || die "$dir/release-notes.md is missing"
[ -f "$dir/files/SHA256SUMS" ] || die "$dir/files/SHA256SUMS is missing"
[ -f "$dir/files/pin-line.txt" ] || die "$dir/files/pin-line.txt is missing"

# What is attached is what the pack summed, and the pin line names the one tar of it.
(cd "$dir/files" && sha256sum --check --strict --quiet SHA256SUMS) || die "the files do not match SHA256SUMS"
read -r url sum size <<<"$(cat "$dir/files/pin-line.txt")"
name="${url##*/}"
[ "$url" = "https://github.com/$repo/releases/download/$tag/$name" ] || die "the pin line's address is not this release's: $url"
[ -f "$dir/files/$name" ] || die "$name is not among the files"
[ "$(sha256sum "$dir/files/$name" | cut -d' ' -f1)" = "$sum" ] || die "$name does not have the sum in the pin line"
[ "$(stat -c %s "$dir/files/$name")" = "$size" ] || die "$name does not have the size in the pin line"

assets=()
while IFS= read -r file; do
	assets+=("$dir/files/$file")
done < <(cd "$dir/files" && find . -maxdepth 1 -type f ! -name pin-line.txt -printf '%P\n' | LC_ALL=C sort)
[ "${#assets[@]}" -ge 2 ] || die "there is nothing to attach"

gh release create "$tag" "${assets[@]}" \
	--repo "$repo" --target "$target" \
	--title "Quill on ReactOS data 0.1.0 alpha 2 (unofficial pre-release)" \
	--notes-file "$dir/release-notes.md" \
	--prerelease --latest=false

# Read it back: a pre-release, not a draft, holding every file.
seen="$(gh release view "$tag" --repo "$repo" --json isPrerelease,isDraft,assets --jq 'select(.isPrerelease and (.isDraft | not)) | .assets | length')" || die "could not read the release back"
[ "$seen" = "${#assets[@]}" ] || die "the release holds ${seen:-no} files, not ${#assets[@]}"
echo "publish-release: created the pre-release $tag with ${#assets[@]} files"
echo "publish-release: the line for site/try-reactos/web-data.pin:"
cat "$dir/files/pin-line.txt"
