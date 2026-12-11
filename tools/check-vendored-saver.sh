#!/usr/bin/env bash
# Checks site/try-reactos/vendor/afterglow-savers/: AGQUILL.SCR matches SHA256SUMS, nothing else is there but SHA256SUMS and PROVENANCE.md, and the sum is the
# one the remix's build is told to expect.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: bash tools/check-vendored-saver.sh
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/site/try-reactos/vendor/afterglow-savers"
fail() { echo "check-vendored-saver: $*" >&2; exit 1; }

[ -f "$dir/SHA256SUMS" ] || fail "SHA256SUMS is missing"
[ -f "$dir/PROVENANCE.md" ] || fail "PROVENANCE.md is missing"
(cd "$dir" && sha256sum --check --strict --quiet SHA256SUMS) || fail "AGQUILL.SCR does not match SHA256SUMS; vendor a new build instead of editing the file"

listed="$(awk '{ print $2 }' "$dir/SHA256SUMS" | LC_ALL=C sort)"
present="$(cd "$dir" && find . -type f ! -name SHA256SUMS ! -name PROVENANCE.md | sed 's|^\./||' | LC_ALL=C sort)"
[ "$listed" = "$present" ] || fail "the files here and the files in SHA256SUMS differ"
[ "$listed" = "AGQUILL.SCR" ] || fail "only AGQUILL.SCR is vendored"

# PROVENANCE.md names the sum, so a replaced file with a stale page is caught.
sum="$(awk '{ print $1 }' "$dir/SHA256SUMS")"
grep -q "$sum" "$dir/PROVENANCE.md" || fail "PROVENANCE.md does not name the sum in SHA256SUMS"
echo "check-vendored-saver: AGQUILL.SCR matches SHA256SUMS"
