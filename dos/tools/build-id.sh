#!/bin/bash
# Prints the build id QUILLDOS.EXE and its modules say they are from: the first eight hex digits of HEAD as a decimal number, with the top
# bit set when the tree has uncommitted changes (`quill_modabi::build_id`, CORE-94). QUILL_BUILD_ID, when set, is printed as it is.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: dos/tools/build-id.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
if [ -n "${QUILL_BUILD_ID:-}" ]; then
	echo "$QUILL_BUILD_ID"
	exit 0
fi
commit="$(git -C "$ROOT" rev-parse --short=8 HEAD)"
id=$((16#$commit & 0x7FFFFFFF))
if ! git -C "$ROOT" diff --quiet HEAD -- . 2> /dev/null; then id=$((id | 0x80000000)); fi
echo "$id"
