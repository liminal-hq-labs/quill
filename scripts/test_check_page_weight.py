#!/usr/bin/env python3
# Tests for scripts/check-page-weight.py: what it follows, how it counts and what it refuses.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Run as `python3 -I scripts/test_check_page_weight.py` (standard library only)."""

import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-page-weight.py"
spec = importlib.util.spec_from_file_location("check_page_weight", SCRIPT)
cpw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cpw)

PAGE = """<!doctype html><html><head>
<link rel="icon" href="../img/icon.svg">
<link rel="stylesheet" href="../css/a.css?v=1">
<script src="../js/a.js?v=1" defer></script>
<script src="p.js" type="module"></script>
</head><body><img class="qp-still" src="../img/still.jpg" alt=""></body></html>"""
BUDGETS = {"shell css": 1, "shell js": 1, "page": 2, "total": 4, "still": 1}
PAGES = {"one": ("one/index.html", "page", "total")}


def make(root, files):
	for name, content in files.items():
		path = Path(root) / name
		path.parent.mkdir(parents=True, exist_ok=True)
		path.write_bytes(content if isinstance(content, bytes) else content.encode())


class Weight(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.root = self.tmp.name
		self.addCleanup(self.tmp.cleanup)
		cpw.SHELL = {"css/a.css": "shell css", "js/a.js": "shell js"}
		make(
			self.root,
			{
				"one/index.html": PAGE,
				"css/a.css": "a{}",
				"js/a.js": "x",
				"one/p.js": 'import { f } from "./q.js?v=3";\nimport "./r.js";\nexport * from "./s.js";\nconst d = () => import("./late.js");\n',
				"one/q.js": "q",
				"one/r.js": "r",
				"one/s.js": "s",
				"one/late.js": "L" * 5000,
				"img/still.jpg": b"j" * 500,
				"img/icon.svg": "i" * 5000,
			},
		)

	def run_check(self, budgets=BUDGETS):
		return cpw.check(self.root, budgets, PAGES)

	def test_follows_links_scripts_and_static_imports_only(self):
		files, still, problems = cpw.follow(os.path.join(self.root, "one/index.html"), self.root)
		names = sorted(os.path.relpath(p, self.root) for p in files)
		self.assertEqual(names, ["css/a.css", "js/a.js", "one/index.html", "one/p.js", "one/q.js", "one/r.js", "one/s.js"])
		self.assertEqual([os.path.relpath(p, self.root) for p in still], ["img/still.jpg"])
		self.assertEqual(problems, [])

	def test_within_budget_passes(self):
		lines, problems = self.run_check()
		self.assertEqual(problems, [])
		self.assertTrue(any("total before Start (7 files)" in line for line in lines))

	def test_a_kilobyte_is_1024_bytes(self):
		make(self.root, {"js/a.js": "x" * 1024})
		self.assertEqual(self.run_check()[1], [])
		make(self.root, {"js/a.js": "x" * 1025})
		problems = self.run_check()[1]
		self.assertTrue(any("js/a.js is 1,025 B, over its 1 KB budget" in p for p in problems), problems)

	def test_total_over_budget_fails(self):
		make(self.root, {"one/q.js": "q" * 4000})
		problems = self.run_check()[1]
		self.assertTrue(any("total before Start" in p and "over its 4 KB" in p for p in problems), problems)

	def test_a_dynamic_import_is_not_counted(self):
		make(self.root, {"one/late.js": "L" * 100000})
		self.assertEqual(self.run_check()[1], [])

	def test_the_still_has_its_own_budget(self):
		make(self.root, {"img/still.jpg": b"j" * 1100})
		problems = self.run_check()[1]
		self.assertTrue(any("still" in p and "over its 1 KB" in p for p in problems), problems)

	def test_a_missing_file_fails(self):
		make(self.root, {"one/p.js": 'import "./gone.js";\n'})
		problems = self.run_check()[1]
		self.assertTrue(any("gone.js" in p and "not a file" in p for p in problems), problems)

	def test_a_web_font_fails(self):
		make(self.root, {"css/a.css": '@font-face{src:url(x.woff2)}'})
		problems = self.run_check()[1]
		self.assertTrue(any("declares a web font" in p for p in problems), problems)

	def test_a_framework_by_name_fails(self):
		make(self.root, {"one/p.js": 'import "./vendor/react.js";\n', "one/vendor/react.js": "r"})
		problems = self.run_check()[1]
		self.assertTrue(any("framework" in p for p in problems), problems)

	def test_css_import_is_followed(self):
		make(self.root, {"css/a.css": '@import url("b.css");', "css/b.css": "b" * 4000})
		problems = self.run_check()[1]
		self.assertTrue(any("total before Start" in p for p in problems), problems)

	def test_a_missing_still_fails(self):
		make(self.root, {"one/index.html": PAGE.replace(' class="qp-still"', "")})
		problems = self.run_check()[1]
		self.assertTrue(any("no cover still" in p for p in problems), problems)

	def test_the_real_pages_pass(self):
		cpw.SHELL = {"css/player.css": "shell css", "js/player.js": "shell js"}
		self.assertEqual(cpw.check()[1], [])


if __name__ == "__main__":
	unittest.main()
