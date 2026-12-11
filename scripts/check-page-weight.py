#!/usr/bin/env python3
# Checks the weight of the two try pages before Start: HTML, CSS and the scripts they load at start-up (SITE-138).
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I scripts/check-page-weight.py [--list]
#
# Starting from each page's index.html it follows `<link rel="stylesheet">`, `<script src>` and `<img class="qp-still">`, then every
# static `import ... from "x"` and `import "x"` in a followed script and every `@import` in a followed style sheet, and sums the bytes
# of the files in the repository: uncompressed, with 1 KB = 1,024 bytes. A dynamic `import()`, the emulator, the disk, the state
# and the js-dos player are loaded after Start (or by it) and are not counted. Query strings (`?v=`) are ignored. The pages' budgets
# are the one table below. A followed style sheet that names a web font, or a followed file that is a font, fails the check, and so
# does a framework or an icon font in a followed file name. `--list` prints every file and its size.
#
# The budgets are what the pages need today, rounded up to the next KB with about 1 KB of headroom (the plan's 16 KB for each page's
# HTML was a guess made before the folds and tips were written); the shell's own files are held to the plan's figures.

import html.parser
import os
import re
import sys
import urllib.parse

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site"))
KB = 1024

# The budgets, in KB. One table, one place. "page" is a page's index.html; "total" is everything the page follows before Start
# except its still; "still" is the cover's picture.
BUDGETS = {
	"shell css": 10,  # site/css/player.css, both pages
	"shell js": 14,  # site/js/player.js with the icon sprite, both pages
	"reactos page": 24,  # site/try-reactos/index.html
	"dos page": 19,  # site/try/index.html
	"reactos total": 290,  # everything the ReactOS page follows before Start (the plan's 260 was set before the link library and the kit; 286 held the time message and the kit's time module, SITE-142; 288 holds the unofficial and pre-release wording, SITE-153; 289 holds the narrow-layout rules, SITE-160, with the pages that came after; 290 holds the link-preview tags, SITE-173)
	"dos total": 140,  # everything the DOS page follows before Start
	"still": 110,  # a cover still, JPEG or PNG-8
}
PAGES = {
	"reactos": ("try-reactos/index.html", "reactos page", "reactos total"),
	"dos": ("try/index.html", "dos page", "dos total"),
}
SHELL = {"css/player.css": "shell css", "js/player.js": "shell js"}
FORBIDDEN_SUFFIXES = (".woff", ".woff2", ".ttf", ".otf", ".eot")
FORBIDDEN_NAMES = re.compile(r"(?i)(^|[/\-_.])(jquery|react|vue|angular|bootstrap|tailwind|fontawesome|font-awesome)([/\-_.]|$)")

IMPORT_RE = re.compile(r"""(?m)^\s*(?:import|export)\b[^'";]*?\bfrom\s*["']([^"']+)["']|^\s*import\s*["']([^"']+)["']""")
CSS_IMPORT_RE = re.compile(r"""@import\s+(?:url\(\s*)?["']?([^"')\s;]+)""")


class Refs(html.parser.HTMLParser):
	"""Collects what a page loads at start-up: style sheets, scripts, and the cover's still."""

	def __init__(self):
		super().__init__()
		self.styles = []
		self.scripts = []
		self.stills = []

	def handle_starttag(self, tag, attrs):
		a = dict(attrs)
		if tag == "link" and "stylesheet" in (a.get("rel") or "").split() and a.get("href"):
			self.styles.append(a["href"])
		elif tag == "script" and a.get("src"):
			self.scripts.append(a["src"])
		elif tag == "img" and "qp-still" in (a.get("class") or "").split() and a.get("src"):
			self.stills.append(a["src"])


def local(base_file, ref, root=ROOT):
	"""The file a reference names, or None for an outside or data reference."""
	ref = ref.strip()
	if not ref or re.match(r"(?i)^([a-z][a-z0-9+.-]*:|//)", ref):
		return None
	path = urllib.parse.unquote(urllib.parse.urlsplit(ref).path)
	if not path:
		return None
	if path.startswith("/"):
		return os.path.normpath(os.path.join(root, path.lstrip("/")))
	return os.path.normpath(os.path.join(os.path.dirname(base_file), path))


def read(path):
	with open(path, "r", encoding="utf-8", errors="replace") as f:
		return f.read()


def follow(page_file, root=ROOT):
	"""Returns (files, still, problems): files maps each followed path to its size in bytes (the page itself included)."""
	problems = []
	files = {}
	still = []
	refs = Refs()
	refs.feed(read(page_file))
	files[page_file] = os.path.getsize(page_file)
	queue = []
	for ref in refs.styles + refs.scripts:
		queue.append((page_file, ref))
	for ref in refs.stills:
		target = local(page_file, ref, root)
		if target is not None:
			still.append(target)
	while queue:
		origin, ref = queue.pop(0)
		target = local(origin, ref, root)
		if target is None:
			continue
		if not os.path.isfile(target):
			problems.append(f"{os.path.relpath(origin, root)} names {ref}, which is not a file")
			continue
		if target in files:
			continue
		files[target] = os.path.getsize(target)
		name = os.path.relpath(target, root)
		if target.lower().endswith(FORBIDDEN_SUFFIXES):
			problems.append(f"{name} is a web font; the pages use none")
		elif FORBIDDEN_NAMES.search(name):
			problems.append(f"{name} looks like a framework or an icon font; the pages use none")
		if target.endswith((".js", ".mjs")):
			for match in IMPORT_RE.finditer(read(target)):
				queue.append((target, match.group(1) or match.group(2)))
		elif target.endswith(".css"):
			text = read(target)
			if "@font-face" in text:
				problems.append(f"{name} declares a web font; the pages use none")
			for match in CSS_IMPORT_RE.finditer(text):
				queue.append((target, match.group(1)))
	return files, still, problems


def check(root=ROOT, budgets=None, pages=None):
	"""Returns (lines, problems) for each page; `lines` is the report."""
	budgets = budgets or BUDGETS
	pages = pages or PAGES
	lines = []
	problems = []

	def over(label, size, key):
		limit = budgets[key] * KB
		lines.append(f"  {label}: {size:,} B of {limit:,} B ({size / KB:.2f} of {budgets[key]} KB)")
		if size > limit:
			problems.append(f"{label} is {size:,} B, over its {budgets[key]} KB budget ({limit:,} B)")

	for name, (rel, page_key, total_key) in pages.items():
		page_file = os.path.join(root, rel)
		lines.append(f"{name} ({rel})")
		files, still, found = follow(page_file, root)
		problems.extend(f"{name}: {p}" for p in found)
		over(f"{name} page", files[page_file], page_key)
		for rel_shell, key in SHELL.items():
			shell_file = os.path.join(root, rel_shell)
			if shell_file in files:
				over(f"{name} {rel_shell}", files[shell_file], key)
			else:
				problems.append(f"{name}: {rel_shell} is not loaded")
		over(f"{name} total before Start ({len(files)} files)", sum(files.values()), total_key)
		if not still:
			problems.append(f"{name}: no cover still (img.qp-still) found")
		for picture in still:
			if os.path.isfile(picture):
				over(f"{name} still {os.path.relpath(picture, root)}", os.path.getsize(picture), "still")
			else:
				problems.append(f"{name}: the still {os.path.relpath(picture, root)} is not a file")
		if "--list" in sys.argv:
			for path, size in sorted(files.items(), key=lambda item: -item[1]):
				lines.append(f"    {size:>8,}  {os.path.relpath(path, root)}")
	return lines, problems


def main():
	lines, problems = check()
	print("\n".join(lines))
	if problems:
		print()
		for problem in problems:
			print(f"check-page-weight: {problem}", file=sys.stderr)
		return 1
	print("check-page-weight: the pages are within their budgets")
	return 0


if __name__ == "__main__":
	sys.exit(main())
