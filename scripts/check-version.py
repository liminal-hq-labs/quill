#!/usr/bin/env python3
# Checks that every version Quill carries is the same one, and that a release tag names it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""usage: check-version.py [--root DIR] [--tag vX.Y.Z[-rc.N]]

The version is the root `Cargo.toml`'s `[workspace.package]` version. Every other version the repository writes down must equal it:
the literal `version` of each `[package]` in any other `Cargo.toml`, the entries of each `Cargo.lock` for those packages, and the file
version of the Windows 95 resource (`win9x/resources/quill.json`, its first three numbers; the fourth is the build number).

With `--tag`, the tag's `X.Y.Z` must equal it as well. A release candidate `vX.Y.Z-rc.N` carries `X.Y.Z`: the `-rc.N` lives in the tag
alone, so the programs a candidate ships are byte for byte the ones the final release ships when nothing else changes (CI-6).

Exit 0 when every version agrees, 1 with one line per disagreement otherwise. Standard library only.
"""

import argparse
import json
import re
import sys
import tomllib
from pathlib import Path

SKIP_DIRS = {"target", ".git", "node_modules", "vendor"}
TAG = re.compile(r"v((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))(?:-rc\.[1-9][0-9]*)?")
RESOURCE = Path("win9x") / "resources" / "quill.json"


def walk(root: Path, name: str):
	"""Every file called `name` under `root`, skipping build output and vendored trees."""
	for path in sorted(root.rglob(name)):
		if not SKIP_DIRS.intersection(path.relative_to(root).parts[:-1]):
			yield path


def workspace_version(root: Path) -> str:
	manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
	try:
		return manifest["workspace"]["package"]["version"]
	except KeyError:
		raise SystemExit("check-version: the root Cargo.toml has no [workspace.package] version")


def tag_version(tag: str) -> str | None:
	"""The `X.Y.Z` of a release tag, or None when `tag` has the wrong shape."""
	match = TAG.fullmatch(tag)
	return match.group(1) if match else None


def problems(root: Path, tag: str | None = None) -> list[str]:
	"""Every disagreement with the workspace version, as `where: found, expected` lines."""
	expected = workspace_version(root)
	found: list[str] = []

	def check(where: str, version: str) -> None:
		if version != expected:
			found.append(f"{where}: {version}, expected {expected}")

	names: set[str] = set()
	for path in walk(root, "Cargo.toml"):
		package = tomllib.loads(path.read_text(encoding="utf-8")).get("package", {})
		if "name" in package:
			names.add(package["name"])
		version = package.get("version")
		# `version.workspace = true` reads back as a table: it is the workspace version by construction.
		if isinstance(version, str) and path.parent != root:
			check(str(path.relative_to(root)), version)
	for path in walk(root, "Cargo.lock"):
		for entry in tomllib.loads(path.read_text(encoding="utf-8")).get("package", []):
			if "source" not in entry and entry["name"] in names:
				check(f"{path.relative_to(root)} ({entry['name']})", entry["version"])
	resource = root / RESOURCE
	if resource.is_file():
		quad = json.loads(resource.read_text(encoding="utf-8"))["version"]["file"]
		check(str(RESOURCE), ".".join(str(part) for part in quad[:3]))
	if tag is not None:
		wanted = tag_version(tag)
		if wanted is None:
			found.append(f"{tag}: not a release tag (vX.Y.Z or vX.Y.Z-rc.N)")
		elif wanted != expected:
			found.append(f"{tag}: names {wanted}, but the workspace version is {expected}")
	return found


def main() -> int:
	parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
	parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
	parser.add_argument("--tag")
	args = parser.parse_args()
	found = problems(args.root, args.tag)
	if found:
		for line in found:
			print(f"check-version: {line}", file=sys.stderr)
		return 1
	print(f"check-version: {workspace_version(args.root)}" + (f", {args.tag}" if args.tag else ""))
	return 0


if __name__ == "__main__":
	sys.exit(main())
