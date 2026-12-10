#!/usr/bin/env python3
"""Tests for the data workflow (.github/workflows/reactos-remix.yml) and the scripts it runs: the workflow is dispatch-only with a `publish` boolean that defaults to
false, every action is pinned by SHA, only the publish job can write and it needs the build job, no secret but the run's token is read, and no input reaches a shell;
remix/publish-release.sh (run against a stand-in `gh`) refuses an existing release or tag, creates a pre-release that is not the latest from files that match their
sums, and never replaces anything; remix/report.py holds the state check to `failures: []` and writes the summary and notes. No network.

(c) Copyright 2026 Liminal HQ, Scott Morris
SPDX-License-Identifier: Apache-2.0 OR MIT

Run: python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_reactos_remix_ci.py'
"""
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TRY = os.path.normpath(os.path.join(HERE, ".."))
ROOT = os.path.normpath(os.path.join(TRY, "..", ".."))
REMIX = os.path.join(TRY, "remix")
PUBLISH = os.path.join(REMIX, "publish-release.sh")
REPORT = os.path.join(REMIX, "report.py")
WORKFLOW = os.path.join(ROOT, ".github", "workflows", "reactos-remix.yml")
TAG = "try-reactos-data-0.1.0-alpha.1"
REPO = "liminal-hq-labs/quill"
SHA = "1234567890abcdef1234567890abcdef12345678"


def text(path):
	with open(path, encoding="utf-8") as f:
		return f.read()


def jobs(workflow):
	"""The workflow's jobs as {name: block}, split at the two-space-indented keys under `jobs:`."""
	body = workflow.split("\njobs:\n", 1)[1]
	parts = re.split(r"(?m)^  ([a-z][a-z0-9_-]*):\n", body)
	return {parts[i]: parts[i + 1] for i in range(1, len(parts), 2)}


class Workflow(unittest.TestCase):
	def setUp(self):
		self.text = text(WORKFLOW)
		self.jobs = jobs(self.text)

	def test_it_is_dispatch_only_with_a_publish_input_that_defaults_to_false(self):
		on = self.text.split("\non:\n", 1)[1].split("\npermissions:", 1)[0]
		self.assertEqual(re.findall(r"(?m)^  ([a-z_]+):", on), ["workflow_dispatch"])
		inputs = on.split("inputs:\n", 1)[1]
		self.assertEqual(re.findall(r"(?m)^      ([a-z_]+):\n", inputs), ["publish"])
		self.assertIn("type: boolean", inputs)
		self.assertIn("default: false", inputs)

	def test_every_action_is_pinned_by_sha(self):
		uses = re.findall(r"(?m)^\s+(?:- )?uses: (\S+)", self.text)
		self.assertGreaterEqual(len(uses), 6)
		for use in uses:
			self.assertRegex(use, r"^[\w.-]+/[\w./-]+@[0-9a-f]{40}$", use)

	def test_the_default_permission_is_read_and_only_publish_can_write(self):
		top = self.text.split("\njobs:\n", 1)[0]
		self.assertIn("permissions:\n  contents: read\n", top)
		self.assertNotIn("write", "\n".join(line for line in top.splitlines() if not line.startswith("#")))
		self.assertEqual(sorted(self.jobs), ["image", "publish", "quill"])
		for name, block in self.jobs.items():
			if name == "publish":
				self.assertIn("    permissions:\n      contents: write\n", block)
			else:
				self.assertNotIn("contents: write", block, name)
		code = "\n".join(line for line in self.text.splitlines() if not line.lstrip().startswith("#"))
		self.assertEqual(code.count("contents: write"), 1)

	def test_publish_needs_the_build_and_runs_only_when_asked_on_a_branch(self):
		block = self.jobs["publish"]
		self.assertIn("    needs: image\n", block)
		match = re.search(r"(?m)^    if: (.+)$", block)
		self.assertIsNotNone(match)
		self.assertIn("inputs.publish", match.group(1))
		self.assertIn("refs/heads/", match.group(1))
		self.assertNotIn("always()", match.group(1))

	def test_no_secret_but_the_runs_token_and_no_input_reaches_a_shell(self):
		self.assertNotIn("secrets.", self.text)
		self.assertEqual(set(re.findall(r"\$\{\{\s*(github\.token|github\.sha)\s*\}\}", self.text)), {"github.token", "github.sha"})
		# Inputs appear in `if:` lines and in `env:` values, never inside a `run:` line or a block.
		for line in self.text.splitlines():
			if "inputs." in line:
				self.assertTrue(re.match(r"^\s+(if:|PUBLISH:|publish:)", line) or line.lstrip().startswith("#"), line)
		for run in re.findall(r"(?ms)^\s+run: \|?\n?(.*?)(?=^\s+- name:|\Z)", self.text):
			self.assertNotIn("inputs.", run)

	def test_the_release_is_a_pre_release_made_only_by_the_script_that_never_replaces(self):
		self.assertEqual(self.text.count("gh release"), 0, "the workflow calls gh only through publish-release.sh")
		script = text(PUBLISH)
		self.assertIn("--prerelease --latest=false", script)
		for banned in ("--clobber", "release edit", "release delete", "release upload", "--force", "git push", "git tag"):
			self.assertNotIn(banned, script)
		self.assertIn("TAG: try-reactos-data-0.1.0-alpha.1", self.text)
		self.assertIn('tag="try-reactos-data-0.1.0-alpha.1"', text(os.path.join(REMIX, "pack-web.sh")))

	def test_the_build_has_the_steps_the_plan_names_in_order(self):
		image = self.jobs["image"]
		order = ["apt-get install", "Enable KVM", "actions/cache@", "build-with-remix.sh", "build-state.sh", "check-state.sh", "state-result", "check-win16.sh",
				"fetch-v86.sh", 'stage-web.py "$DIST"', "stage-web.py --check", "pack-web.sh", "upload-artifact@"]
		at = -1
		for needle in order:
			found = image.find(needle, at + 1)
			self.assertGreater(found, at, needle)
			at = found
		self.assertIn("timeout-minutes: 300", image)
		self.assertIn("WORK: /mnt/qrx/w", self.text)
		self.assertLess(len("/mnt/qrx/w/e/images"), 40)
		self.assertIn("compression-level: 0", image)
		self.assertIn("retention-days: 7", image)
		self.assertIn("key: reactos-remix-base-${{ steps.disc.outputs.sum }}", image)

	def test_the_run_scripts_exist_and_the_workflow_names_only_files_that_do(self):
		for path in re.findall(r"(site/try-reactos/[\w./-]+\.(?:sh|py|ts))", self.text):
			self.assertTrue(os.path.isfile(os.path.join(ROOT, path)), path)


class FakeGh(unittest.TestCase):
	"""A stand-in `gh` on the path: it logs what it was asked and answers from environment variables."""

	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		self.bin = os.path.join(self.tmp, "bin")
		os.makedirs(self.bin)
		self.log = os.path.join(self.tmp, "gh.log")
		gh = os.path.join(self.bin, "gh")
		with open(gh, "w", encoding="utf-8") as f:
			f.write(r'''#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
case "$1 $2" in
"release list") printf '%s' "${FAKE_RELEASES:-}" ;;
"release create")
	n=0
	for a in "$@"; do case "$a" in */files/*) [ -f "$a" ] && n=$((n + 1)) ;; esac; done
	echo "$n" > "$FAKE_LOG.count"
	[ -z "${FAKE_CREATE_FAIL:-}" ] ;;
"release view") cat "$FAKE_LOG.count" ;;
"api repos/"*)
	if [ -n "${FAKE_TAG_EXISTS:-}" ]; then echo '{"ref":"refs/tags/x"}'; exit 0; fi
	if [ -n "${FAKE_API_FAIL:-}" ]; then echo "gh: Bad Gateway (HTTP 502)" >&2; exit 1; fi
	echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;
*) echo "unexpected gh call: $*" >&2; exit 9 ;;
esac
''')
		os.chmod(gh, os.stat(gh).st_mode | stat.S_IXUSR)
		self.dir = os.path.join(self.tmp, "release")
		files = os.path.join(self.dir, "files")
		os.makedirs(files)
		self.name = "try-reactos-data-abcdef123456.tar"
		blob = b"the data tar"
		self.sum = hashlib.sha256(blob).hexdigest()
		self.write("files/" + self.name, blob)
		for other in ("SOURCE.txt", "CREDITS.txt", "REMIX-CHANGES.txt", "LICENSES.tar", "licences.md"):
			self.write("files/" + other, other.encode())
		sums = "".join("%s  %s\n" % (hashlib.sha256(self.read(os.path.join(files, n))).hexdigest(), n) for n in sorted(os.listdir(files)))
		self.write("files/SHA256SUMS", sums.encode())
		self.write("files/pin-line.txt", ("https://github.com/%s/releases/download/%s/%s %s %d\n" % (REPO, TAG, self.name, self.sum, len(blob))).encode())
		self.write("release-notes.md", b"notes\n")

	@staticmethod
	def read(path):
		with open(path, "rb") as f:
			return f.read()

	def write(self, rel, data):
		path = os.path.join(self.dir, rel)
		os.makedirs(os.path.dirname(path), exist_ok=True)
		with open(path, "wb") as f:
			f.write(data)

	def publish(self, *extra, env=None, tag=TAG):
		e = dict(os.environ)
		e.update({"PATH": self.bin + os.pathsep + os.environ["PATH"], "FAKE_LOG": self.log})
		e.update(env or {})
		args = ["bash", PUBLISH, "--dir", self.dir, "--tag", tag, "--repo", REPO, "--target", SHA, *extra]
		return subprocess.run(args, capture_output=True, text=True, env=e)

	def calls(self):
		return text(self.log).splitlines() if os.path.exists(self.log) else []


class Publish(FakeGh):
	def test_a_free_tag_makes_a_pre_release_that_is_not_the_latest(self):
		r = self.publish()
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		create = [c for c in self.calls() if c.startswith("release create")]
		self.assertEqual(len(create), 1)
		line = create[0]
		for flag in ("--prerelease", "--latest=false", "--repo " + REPO, "--target " + SHA, "--notes-file " + self.dir + "/release-notes.md", TAG):
			self.assertIn(flag, line)
		self.assertNotIn("pin-line.txt", line)
		self.assertNotIn("--draft", line)
		self.assertIn(self.dir + "/files/" + self.name, line)
		self.assertIn(self.dir + "/files/SHA256SUMS", line)
		self.assertIn(self.sum, r.stdout)

	def test_an_existing_release_stops_it_before_anything_is_made(self):
		r = self.publish(env={"FAKE_RELEASES": "v0.1.0\n%s\n" % TAG})
		self.assertEqual(r.returncode, 1)
		self.assertIn("already exists", r.stderr)
		self.assertEqual([c for c in self.calls() if c.startswith("release create")], [])

	def test_an_existing_tag_stops_it(self):
		r = self.publish(env={"FAKE_TAG_EXISTS": "1"})
		self.assertEqual(r.returncode, 1)
		self.assertIn("tag", r.stderr)
		self.assertEqual([c for c in self.calls() if c.startswith("release create")], [])

	def test_a_lookup_that_fails_for_another_reason_stops_it(self):
		r = self.publish(env={"FAKE_API_FAIL": "1"})
		self.assertEqual(r.returncode, 1)
		self.assertIn("could not tell", r.stderr)
		self.assertEqual([c for c in self.calls() if c.startswith("release create")], [])

	def test_check_only_looks_and_creates_nothing(self):
		r = self.publish("--check-only")
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertEqual([c for c in self.calls() if c.startswith("release create")], [])
		self.assertEqual(self.publish("--check-only", env={"FAKE_TAG_EXISTS": "1"}).returncode, 1)

	def test_files_that_do_not_match_their_sums_are_refused(self):
		self.write("files/SOURCE.txt", b"changed")
		r = self.publish()
		self.assertEqual(r.returncode, 1)
		self.assertIn("SHA256SUMS", r.stderr)
		self.assertEqual([c for c in self.calls() if c.startswith("release create")], [])

	def test_a_pin_line_for_another_release_is_refused(self):
		self.write("files/pin-line.txt", ("https://github.com/%s/releases/download/other/%s %s 12\n" % (REPO, self.name, self.sum)).encode())
		r = self.publish()
		self.assertEqual(r.returncode, 1)
		self.assertIn("pin line", r.stderr)

	def test_a_tag_that_release_yml_would_act_on_is_refused(self):
		self.assertEqual(self.publish(tag="v0.1.0").returncode, 2)
		self.assertEqual(self.publish(tag="try-reactos-data-").returncode, 2)

	def test_a_failed_create_fails_the_script(self):
		r = self.publish(env={"FAKE_CREATE_FAIL": "1"})
		self.assertNotEqual(r.returncode, 0)


class Report(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		self.site = os.path.join(self.tmp, "site")
		self.pack = os.path.join(self.tmp, "pack")
		self.dist = os.path.join(self.tmp, "dist")
		for d in (self.site, self.pack, self.dist):
			os.makedirs(d)
		manifest = {"built": "2026-12-09T14:50:29Z", "quill": "q" * 40, "remixBuilder": "b" * 40, "base": {"fork": "7525c2f428d2d0e009a1f59771522c667f47695f", "iso": "i" * 64},
					"partsSha256": "p" * 64, "stateSha256": "s" * 64, "stateBytes": 12345678}
		with open(os.path.join(self.site, "web-manifest.json"), "w", encoding="utf-8") as f:
			json.dump(manifest, f)
		with open(os.path.join(self.pack, "pin-line.txt"), "w", encoding="utf-8") as f:
			f.write("https://github.com/%s/releases/download/%s/try-reactos-data-abcdef123456.tar %s 53000000\n" % (REPO, TAG, "t" * 64))
		with open(os.path.join(self.dist, "build-manifest.json"), "w", encoding="utf-8") as f:
			json.dump({"timings_seconds": {"image_install": 1200}}, f)

	def report(self, *args):
		return subprocess.run(["python3", "-I", REPORT, *args], capture_output=True, text=True)

	def log(self, body):
		path = os.path.join(self.tmp, "check.log")
		with open(path, "w", encoding="utf-8") as f:
			f.write(body)
		return path

	def test_a_clean_state_check_passes(self):
		path = self.log('== restore and look\n{"desktopMs": 10, "failures": []}\n== disk-touching session\n{"touched": 3}\n')
		self.assertEqual(self.report("state-result", path).returncode, 0)

	def test_a_failure_or_no_result_fails(self):
		self.assertEqual(self.report("state-result", self.log('{"failures": ["no Quill window"]}\n')).returncode, 1)
		self.assertEqual(self.report("state-result", self.log("nothing useful\n")).returncode, 1)
		# every result counts: the later one, and the earlier one (check-state.ts, then check-spelling.ts)
		self.assertEqual(self.report("state-result", self.log('{"failures": []}\n{"failures": ["late"]}\n')).returncode, 1)
		self.assertEqual(self.report("state-result", self.log('{"failures": ["early"]}\n{"build": "32", "failures": []}\n')).returncode, 1)
		self.assertEqual(self.report("state-result", self.log('{"failures": []}\n{"build": "32", "failures": []}\n{"build": "16", "failures": []}\n')).returncode, 0)

	def test_the_summary_prints_the_pin_line_and_the_facts(self):
		r = self.report("summary", "--site", self.site, "--dist", self.dist, "--pack", self.pack, "--kvm", "yes", "--elapsed", "3725", "--ref", "refs/heads/main", "--win16", "failure")
		self.assertEqual(r.returncode, 0, r.stderr)
		for needle in ("https://github.com/%s/releases/download/%s/try-reactos-data-abcdef123456.tar %s 53000000" % (REPO, TAG, "t" * 64), "KVM | yes", "62 min 5 s",
					"image_install", "q" * 40, "b" * 40, "failure", "nothing was released"):
			self.assertIn(needle, r.stdout)

	def test_the_notes_say_what_the_plan_requires(self):
		r = self.report("notes", "--site", self.site, "--pack", self.pack, "--repo", REPO)
		self.assertEqual(r.returncode, 0, r.stderr)
		for needle in ("**unofficial**", "ReactOS 0.4.16", "Afterglow for ReactOS 0.1.0 alpha 1", "7525c2f", "Pre-release and experimental", "virtual machines",
					"v86 emulator", "three years", "https://github.com/%s/issues" % REPO, "q" * 40, "b" * 40, "i" * 64, "p" * 64, "s" * 64):
			self.assertIn(needle, r.stdout)


if __name__ == "__main__":
	unittest.main()
