#!/usr/bin/env python3
# Tests for scripts/release-plan.py and scripts/check-version.py: tag shapes, notes, version agreement and the dry-run leniency.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Run as `python3 -I scripts/test_release_plan.py` (standard library only)."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name: str):
	spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
	module = importlib.util.module_from_spec(spec)
	spec.loader.exec_module(module)
	return module


release_plan = load("release-plan")
check_version = load("check-version")

ROOT_TOML = '[workspace]\nmembers = ["crates/a"]\n\n[workspace.package]\nversion = "{v}"\n'
CRATE_TOML = '[package]\nname = "a"\nversion = "{v}"\n'
INHERIT_TOML = '[package]\nname = "b"\nversion.workspace = true\n'
LOCK = '[[package]]\nname = "a"\nversion = "{v}"\n\n[[package]]\nname = "serde"\nversion = "1.0.0"\nsource = "registry+https://x"\n'
RESOURCE = '{{ "version": {{ "file": [{a}, {b}, {c}, 1] }} }}'


def make(root: Path, version="0.1.0", crate="0.1.0", lock="0.1.0", resource=(0, 1, 0), notes=("0.1.0.md",)):
	"""A small repository: a workspace, two crates, a lock file, the Windows resource and the named notes files."""
	files = {
		"Cargo.toml": ROOT_TOML.format(v=version),
		"crates/a/Cargo.toml": CRATE_TOML.format(v=crate),
		"crates/b/Cargo.toml": INHERIT_TOML,
		"Cargo.lock": LOCK.format(v=lock),
		"win9x/resources/quill.json": RESOURCE.format(a=resource[0], b=resource[1], c=resource[2]),
		# Vendored and build output are skipped.
		"target/x/Cargo.toml": CRATE_TOML.format(v="9.9.9"),
	}
	for name in notes:
		files[f"docs/releases/{name}"] = "Notes.\n"
	for name, text in files.items():
		path = root / name
		path.parent.mkdir(parents=True, exist_ok=True)
		path.write_text(text, encoding="utf-8")


class Case(unittest.TestCase):
	def setUp(self):
		self.temp = tempfile.TemporaryDirectory()
		self.root = Path(self.temp.name)
		self.addCleanup(self.temp.cleanup)


class TagShape(Case):
	def test_accepts_release_and_candidate(self):
		self.assertEqual(release_plan.parse("v0.1.0"), ("0.1.0", False))
		self.assertEqual(release_plan.parse("v10.20.30-rc.4"), ("10.20.30", True))

	def test_refuses_everything_else(self):
		for bad in ["0.1.0", "v0.1", "v0.1.0.0", "v01.0.0", "v0.1.0-rc.0", "v0.1.0-rc.01", "v0.1.0-rc", "v0.1.0-beta.1", "v0.1.0+build",
				"v0.1.0-rc.1\nx", " v0.1.0", "v0.1.0 ", "refs/tags/v0.1.0", ""]:
			with self.subTest(bad=bad), self.assertRaises(release_plan.PlanError):
				release_plan.parse(bad)

	def test_a_bad_shape_is_refused_even_in_a_dry_run(self):
		with self.assertRaises(release_plan.PlanError):
			release_plan.plan("v0.1", self.root, dry_run=True)


class Plan(Case):
	def test_final_release(self):
		make(self.root)
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0", self.root))
		self.assertEqual(lines["tag"], "v0.1.0")
		self.assertEqual(lines["prerelease"], "false")
		self.assertEqual(lines["notes"], "docs/releases/0.1.0.md")
		self.assertEqual(lines["problems"], "")

	def test_candidate_prefers_its_own_notes_then_the_finals(self):
		make(self.root, notes=("0.1.0.md", "0.1.0-rc.1.md"))
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0-rc.1", self.root))
		self.assertEqual(lines["notes"], "docs/releases/0.1.0-rc.1.md")
		self.assertEqual(lines["prerelease"], "true")
		self.assertEqual(lines["final_version"], "0.1.0")
		(self.root / "docs/releases/0.1.0-rc.1.md").unlink()
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0-rc.1", self.root))
		self.assertEqual(lines["notes"], "docs/releases/0.1.0.md")

	def test_a_final_release_does_not_borrow_a_candidates_notes(self):
		make(self.root, notes=("0.1.0-rc.1.md",))
		with self.assertRaisesRegex(release_plan.PlanError, "notes are missing"):
			release_plan.plan("v0.1.0", self.root)

	def test_empty_notes_are_missing(self):
		make(self.root)
		(self.root / "docs/releases/0.1.0.md").write_text("", encoding="utf-8")
		with self.assertRaisesRegex(release_plan.PlanError, "notes are missing"):
			release_plan.plan("v0.1.0", self.root)

	def test_version_mismatch_is_refused(self):
		make(self.root, version="0.0.0", crate="0.0.0", lock="0.0.0", resource=(0, 0, 0))
		with self.assertRaisesRegex(release_plan.PlanError, "names 0.1.0, but the workspace version is 0.0.0"):
			release_plan.plan("v0.1.0", self.root)

	def test_dry_run_reports_problems_and_still_plans(self):
		make(self.root, version="0.0.0", crate="0.0.0", lock="0.0.0", resource=(0, 0, 0), notes=())
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0-rc.1", self.root, dry_run=True))
		self.assertEqual(lines["notes"], "")
		self.assertIn("notes are missing", lines["problems"])
		self.assertIn("workspace version is 0.0.0", lines["problems"])
		self.assertEqual(lines["prerelease"], "true")

	def test_output_lines_are_single_lines(self):
		make(self.root)
		for line in release_plan.plan("v0.1.0", self.root):
			self.assertNotIn("\n", line)


class PreviousTag(Case):
	def test_candidate_to_candidate(self):
		self.assertEqual(release_plan.previous_tag("v0.1.0-rc.2", ["v0.1.0-rc.1", "v0.1.0-rc.2"]), "v0.1.0-rc.1")

	def test_final_follows_the_latest_candidate(self):
		tags = ["v0.1.0-rc.1", "v0.1.0-rc.10", "v0.1.0-rc.2"]
		self.assertEqual(release_plan.previous_tag("v0.1.0", tags), "v0.1.0-rc.10")

	def test_next_candidate_follows_the_last_final(self):
		tags = ["v0.1.0-rc.1", "v0.1.0", "v0.1.1"]
		self.assertEqual(release_plan.previous_tag("v0.2.0-rc.1", tags), "v0.1.1")
		self.assertEqual(release_plan.previous_tag("v0.1.1", tags + ["v0.2.0"]), "v0.1.0")

	def test_the_first_release_has_none(self):
		self.assertEqual(release_plan.previous_tag("v0.1.0-rc.1", []), "")
		self.assertEqual(release_plan.previous_tag("v0.1.0-rc.1", ["v0.1.0-rc.1", "v0.1.0-rc.2", "v0.1.0"]), "")

	def test_other_tags_are_ignored_and_order_is_numeric(self):
		self.assertEqual(release_plan.previous_tag("v0.10.0", ["v0.9.0", "v0.2.0", "latest", "v0.9.0-beta.1", "nightly-1"]), "v0.9.0")

	def test_the_plan_prints_it(self):
		make(self.root)
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0", self.root, tags=["v0.1.0-rc.1"]))
		self.assertEqual(lines["previous_tag"], "v0.1.0-rc.1")
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0", self.root, tags=[]))
		self.assertEqual(lines["previous_tag"], "")


class ChangelogHeading(Case):
	def write(self, text):
		make(self.root)
		(self.root / "docs/releases/0.1.0.md").write_text(text, encoding="utf-8")

	def test_a_changelog_heading_is_refused(self):
		for heading in ["## Changelog", "# changelog", "### Changelog ###", "   ## CHANGELOG"]:
			with self.subTest(heading=heading):
				self.write(f"Notes.\n\n{heading}\n\n- x\n")
				with self.assertRaisesRegex(release_plan.PlanError, "Changelog heading"):
					release_plan.plan("v0.1.0", self.root, tags=[])

	def test_a_dry_run_reports_it(self):
		self.write("## Changelog\n")
		lines = dict(line.split("=", 1) for line in release_plan.plan("v0.1.0", self.root, dry_run=True, tags=[]))
		self.assertIn("Changelog heading", lines["problems"])

	def test_the_word_elsewhere_is_fine(self):
		self.write("## What changed\n\nSee the changelog below.\n\n## Changelog entries are generated\n")
		release_plan.plan("v0.1.0", self.root, tags=[])


class Versions(Case):
	def test_agreeing_repository_is_clean(self):
		make(self.root)
		self.assertEqual(check_version.problems(self.root), [])

	def test_each_place_is_checked(self):
		for field, kwargs in [("crates/a/Cargo.toml", {"crate": "0.2.0"}), ("Cargo.lock (a)", {"lock": "0.2.0"}),
				("win9x/resources/quill.json", {"resource": (0, 2, 0)})]:
			with self.subTest(field=field):
				root = self.root / field.split(" ")[0].replace("/", "_")
				root.mkdir()
				make(root, **kwargs)
				found = check_version.problems(root)
				self.assertEqual(len(found), 1, found)
				self.assertTrue(found[0].startswith(field), found)

	def test_registry_packages_in_the_lock_are_ignored(self):
		make(self.root)
		self.assertEqual(check_version.problems(self.root), [])

	def test_the_resource_build_number_is_not_the_version(self):
		make(self.root)
		self.assertEqual(check_version.problems(self.root), [])  # the fixture's fourth number is 1

	def test_tag_must_name_the_version_and_candidates_carry_the_final_one(self):
		make(self.root)
		self.assertEqual(check_version.problems(self.root, "v0.1.0"), [])
		self.assertEqual(check_version.problems(self.root, "v0.1.0-rc.2"), [])
		self.assertEqual(len(check_version.problems(self.root, "v0.2.0")), 1)
		self.assertEqual(len(check_version.problems(self.root, "0.1.0")), 1)

	def test_this_repository_agrees_with_itself(self):
		self.assertEqual(check_version.problems(HERE.parent), [])


if __name__ == "__main__":
	unittest.main()
