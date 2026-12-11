#!/usr/bin/env python3
"""Tests for remix/fetch-base.sh and remix/build-with-remix.sh: the pinned disc is held to its size and SHA-256 and kept by its sum, a wrong one is refused and
not kept, the real pins are well formed and agree with remix.toml, a dry run prints every step and writes nothing, bad pins and a work folder inside the
repository are refused, and a full run with a stand-in Remix Builder fills the remix folder and passes the fork commit, the notices folder and both commits.
No network.

(c) Copyright 2026 Liminal HQ, Scott Morris
SPDX-License-Identifier: Apache-2.0 OR MIT

Run: python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_remix_build.py'
"""
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TRY = os.path.normpath(os.path.join(HERE, ".."))
ROOT = os.path.normpath(os.path.join(TRY, "..", ".."))
REMIX = os.path.join(TRY, "remix")
FETCH = os.path.join(REMIX, "fetch-base.sh")
BUILD = os.path.join(REMIX, "build-with-remix.sh")
COMMIT_Q = "1234567890abcdef1234567890abcdef12345678"
COMMIT_B = "abcdef1234567890abcdef1234567890abcdef12"
COMMIT_F = "dcc463e07b417d1a75d60676a3ade9f49f5c541e"


def read_pin(path):
	values = {}
	with open(path, encoding="utf-8") as f:
		for line in f:
			if line.strip() and not line.startswith("#") and "=" in line:
				key, _, value = line.rstrip("\n").partition("=")
				values[key] = value
	return values


def text(path):
	with open(path, encoding="utf-8") as f:
		return f.read()


def blob(path):
	with open(path, "rb") as f:
		return f.read()


def run(args, **kw):
	env = dict(os.environ)
	env.update(kw.pop("env", {}))
	return subprocess.run(args, capture_output=True, text=True, env=env, **kw)


class Pins(unittest.TestCase):
	def test_base_pin_is_complete_and_agrees_with_remix_toml(self):
		pin = read_pin(os.path.join(REMIX, "base.pin"))
		self.assertRegex(pin["BASE_COMMIT"], r"^[0-9a-f]{40}$")
		self.assertEqual(pin["BASE_COMMIT"], COMMIT_F)
		self.assertRegex(pin["BASE_SHA256"], r"^[0-9a-f]{64}$")
		self.assertTrue(pin["BASE_URL"].startswith("https://github.com/liminal-hq-labs/afterglow-for-reactos/releases/download/" + pin["BASE_TAG"] + "/"))
		self.assertTrue(pin["BASE_URL"].endswith("/" + pin["BASE_ASSET"]))
		self.assertEqual(int(pin["BASE_SIZE"]), 434110464)
		with open(os.path.join(REMIX, "remix.toml"), encoding="utf-8") as f:
			toml = f.read()
		self.assertIn('iso_sha256 = "%s"' % pin["BASE_SHA256"], toml)

	def test_remix_builder_pin_has_a_tag_line_and_a_commit(self):
		with open(os.path.join(REMIX, "remix-builder.pin"), encoding="utf-8") as f:
			lines = [x.strip() for x in f if x.strip() and not x.startswith("#")]
		self.assertEqual(len(lines), 2)
		self.assertRegex(lines[1], r"^[0-9a-f]{40}$")


class Fetch(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		self.disc = os.path.join(self.tmp, "disc.iso")
		with open(self.disc, "wb") as f:
			f.write(b"a pretend disc" * 100)
		self.sum = hashlib.sha256(blob(self.disc)).hexdigest()
		self.work = os.path.join(self.tmp, "work")
		self.pin = os.path.join(self.tmp, "base.pin")
		self.write_pin()

	def write_pin(self, url=None, size=None, sum_=None):
		with open(self.pin, "w", encoding="utf-8") as f:
			f.write("# test pin\nBASE_COMMIT=%s\nBASE_URL=%s\nBASE_SIZE=%s\nBASE_SHA256=%s\n" % (
				COMMIT_F, url or "file://" + self.disc, size if size is not None else os.path.getsize(self.disc), sum_ or self.sum))

	def fetch(self, *extra, allow_file=True):
		env = {"FETCH_BASE_ALLOW_FILE": "1"} if allow_file else {}
		return run(["bash", FETCH, "--work", self.work, "--pin", self.pin, *extra], env=env)

	def kept(self):
		return os.path.join(self.work, "base", self.sum + ".iso")

	def test_good_disc_is_kept_by_its_sum_and_its_path_is_printed(self):
		r = self.fetch()
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertEqual(r.stdout.strip().splitlines()[-1], self.kept())
		self.assertEqual(blob(self.kept()), blob(self.disc))
		self.assertEqual(os.listdir(os.path.join(self.work, "base")), [self.sum + ".iso"])

	def test_kept_disc_is_used_without_the_network(self):
		self.assertEqual(self.fetch().returncode, 0)
		os.remove(self.disc)
		r = self.fetch()
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertIn("checked again", r.stderr)

	def test_kept_disc_that_changed_is_fetched_again(self):
		self.assertEqual(self.fetch().returncode, 0)
		with open(self.kept(), "ab") as f:
			f.write(b"x")
		r = self.fetch()
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertEqual(hashlib.sha256(blob(self.kept())).hexdigest(), self.sum)

	def test_wrong_sum_is_refused_and_nothing_is_kept(self):
		self.write_pin(sum_="0" * 64)
		r = self.fetch()
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("SHA-256", r.stderr)
		self.assertEqual(os.listdir(os.path.join(self.work, "base")), [])

	def test_wrong_size_is_refused_and_nothing_is_kept(self):
		self.write_pin(size=os.path.getsize(self.disc) + 1)
		r = self.fetch()
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("bytes", r.stderr)
		self.assertEqual(os.listdir(os.path.join(self.work, "base")), [])

	def test_failed_download_is_refused(self):
		self.write_pin(url="file://" + os.path.join(self.tmp, "missing.iso"))
		r = self.fetch()
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("download failed", r.stderr)

	def test_only_https_is_fetched(self):
		r = self.fetch(allow_file=False)
		self.assertEqual(r.returncode, 2)
		self.assertIn("https", r.stderr)
		self.write_pin(url="http://example.invalid/disc.iso")
		self.assertEqual(self.fetch().returncode, 2)

	def test_a_malformed_pin_is_refused(self):
		self.write_pin(sum_="ABC")
		self.assertEqual(self.fetch().returncode, 2)
		self.write_pin(size="big")
		self.assertEqual(self.fetch().returncode, 2)

	def test_work_inside_the_repository_is_refused(self):
		r = run(["bash", FETCH, "--work", os.path.join(ROOT, "scratch"), "--pin", self.pin], env={"FETCH_BASE_ALLOW_FILE": "1"})
		self.assertEqual(r.returncode, 2)
		self.assertIn("outside the repository", r.stderr)


class Build(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		self.work = os.path.join(self.tmp, "work")
		self.out = os.path.join(self.tmp, "dist")
		self.env = {"QUILL_COMMIT": COMMIT_Q}

	def build(self, *args, env=None):
		e = dict(self.env)
		e.update(env or {})
		return run(["bash", BUILD, "--work", self.work, "--out", self.out, *args], env=e)

	def test_dry_run_lists_every_step_and_writes_nothing(self):
		before = os.path.exists(os.path.join(REMIX, "files"))
		r = self.build("--dry-run")
		self.assertEqual(r.returncode, 0, r.stderr)
		pin = read_pin(os.path.join(REMIX, "base.pin"))
		for text in ("pins:", "fetch-base.sh", pin["BASE_SHA256"], "fetch ", "check-v86-host-link.sh", "check-vendored-saver.sh", "fill ",
					"fetch-afterglow.sh", "quillify.py --dither 1", ".remix/owned", "--fork-commit " + pin["BASE_COMMIT"], "--notices " + self.out + "/notices",
					"--extra quill_commit=" + COMMIT_Q, "--extra remix_builder_commit="):
			self.assertIn(text, r.stderr)
		self.assertEqual(os.path.exists(os.path.join(REMIX, "files")), before)
		self.assertFalse(os.path.exists(self.work))
		self.assertFalse(os.path.exists(self.out))

	def test_keep_image_is_passed_on(self):
		r = self.build("--dry-run", "--keep-image")
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertIn("--keep-image --extra quill_commit=", r.stderr)

	def test_a_remix_builder_pin_without_a_commit_is_refused(self):
		pin = os.path.join(self.tmp, "rb.pin")
		with open(pin, "w", encoding="utf-8") as f:
			f.write("# no commit\nnone\n")
		r = self.build("--dry-run", "--rb-pin", pin)
		self.assertEqual(r.returncode, 1)
		self.assertIn("40-digit commit", r.stderr)

	def test_a_short_commit_in_the_pin_is_refused(self):
		pin = os.path.join(self.tmp, "rb.pin")
		with open(pin, "w", encoding="utf-8") as f:
			f.write("none\nabc1234\n")
		self.assertEqual(self.build("--dry-run", "--rb-pin", pin).returncode, 1)

	def test_work_or_out_inside_the_repository_is_refused(self):
		r = run(["bash", BUILD, "--dry-run", "--work", os.path.join(ROOT, "scratch")], env=self.env)
		self.assertEqual(r.returncode, 2)
		r = run(["bash", BUILD, "--dry-run", "--work", self.work, "--out", os.path.join(ROOT, "dist")], env=self.env)
		self.assertEqual(r.returncode, 2)

	def test_unknown_argument_and_both_program_sources_are_refused(self):
		self.assertEqual(self.build("--nope").returncode, 2)
		self.assertEqual(self.build("--build-quill", "--quill-dir", self.tmp).returncode, 2)

	@unittest.skipUnless(shutil.which("rsvg-convert") and shutil.which("magick"), "needs rsvg-convert and ImageMagick 7")
	def test_full_run_with_a_stand_in_builder(self):
		# A disc and a pin that name it; the folder to fill is a copy of remix.toml, so the repository is not written.
		disc = os.path.join(self.tmp, "disc.iso")
		with open(disc, "wb") as f:
			f.write(b"disc")
		pin = os.path.join(self.tmp, "base.pin")
		with open(pin, "w", encoding="utf-8") as f:
			f.write("BASE_COMMIT=%s\nBASE_SHA256=%s\n" % (COMMIT_F, hashlib.sha256(b"disc").hexdigest()))
		rb_pin = os.path.join(self.tmp, "rb.pin")
		with open(rb_pin, "w", encoding="utf-8") as f:
			f.write("none\n%s\n" % COMMIT_B)
		rb = os.path.join(self.tmp, "rb")
		os.makedirs(os.path.join(rb, "scripts"))
		remix = os.path.join(self.tmp, "remix")
		os.makedirs(remix)
		shutil.copy(os.path.join(REMIX, "remix.toml"), remix)
		programs = os.path.join(self.tmp, "programs")
		os.makedirs(programs)
		for name in ("QUILL.EXE", "QUILL32.EXE", "QUILLPIC.DLL", "QUILLPDF.DLL", "EN_CA.DIC"):
			with open(os.path.join(programs, name), "wb") as f:
				f.write(name.encode())
		svg = os.path.join(self.tmp, "wall.svg")
		with open(svg, "w", encoding="utf-8") as f:
			f.write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 3840 2160" width="3840" height="2160">'
					'<rect width="3840" height="2160" fill="#102030"/><circle cx="2880" cy="1846" r="104" fill="#e7ad27"/></svg>')
		# The stand-in builder writes the arguments it was given into the output folder.
		with open(os.path.join(rb, "scripts", "build-v86.sh"), "w", encoding="utf-8") as f:
			f.write('#!/usr/bin/env bash\nset -eu\nargs="$*"\nout=\nnot=\nwhile [ $# -gt 0 ]; do case $1 in --out) out=$2;; --notices) not=$2;; esac; shift; done\n'
					'mkdir -p "$out" "$not"; printf "%s\\n" "$args" > "$out/args.txt"\n')
		r = self.build("--iso", disc, "--remix", remix, "--remix-builder", rb, "--base-pin", pin, "--rb-pin", rb_pin, "--quill-dir", programs,
						"--allow-stale-quill", "--afterglow-svg", svg)
		self.assertEqual(r.returncode, 0, r.stderr)
		with open(os.path.join(self.out, "args.txt"), encoding="utf-8") as f:
			args = f.read()
		self.assertIn("--fork-commit " + COMMIT_F, args)
		self.assertIn("--notices " + self.out + "/notices", args)
		self.assertIn("--extra quill_commit=" + COMMIT_Q, args)
		self.assertIn("--extra remix_builder_commit=" + COMMIT_B, args)
		filled = os.path.join(self.work, "remix")
		self.assertIn("--remix " + filled, args)
		self.assertIn("--work " + self.work + "/e ", args)
		self.assertIn('iso_path = "%s"' % disc, text(os.path.join(filled, "remix.toml")))
		self.assertEqual(text(os.path.join(filled, "remix.toml")).replace('iso_path = "%s"\n' % disc, ""), text(os.path.join(remix, "remix.toml")))
		self.assertEqual(os.listdir(remix), ["remix.toml"], "the folder the build copies is not written")
		remix = filled
		self.assertNotIn("--keep-image", args)
		self.assertTrue(os.path.isfile(os.path.join(remix, ".remix", "owned")))
		names = sorted(os.listdir(os.path.join(remix, "files", "Quill")))
		self.assertEqual(names, sorted([
			"QUILL.EXE", "QUILL32.EXE", "QUILLPIC.DLL", "QUILLPDF.DLL", "HOSTLINK.EXE", "HLAUDIO.DLL", "HLSYS.DLL", "HLPOWER.DLL", "HLLOG.DLL", "HLTIME.DLL",
			"HLTRAY.EXE", "DEMO.QLD", "DEMO.RTF", "DEMO16.QLD", "DEMO16.RTF", "QUILL.HLP", "QUILLDESK.ICO", "QUILL31DESK.ICO", "EN_CA.DIC", "QUILL.INI"]))
		# The dictionary is the one the programs folder holds, and QUILL.INI turns as-you-type spelling on, with the CR LF line ends Windows reads.
		self.assertEqual(blob(os.path.join(remix, "files", "Quill", "EN_CA.DIC")), b"EN_CA.DIC")
		self.assertEqual(blob(os.path.join(remix, "files", "Quill", "QUILL.INI")), b"[Quill]\r\nAsYouType=1\r\n")

		scr = os.path.join(remix, "files", "system32", "AGQUILL.SCR")
		self.assertEqual(blob(scr), blob(os.path.join(TRY, "vendor", "afterglow-savers", "AGQUILL.SCR")))
		self.assertTrue(os.path.getsize(os.path.join(remix, "wallpapers", "quill-afterglow.bmp")) > 1000000)
		# Every file remix.toml names under files/ and wallpapers/ is there.
		toml = text(os.path.join(remix, "remix.toml"))
		for source in re.findall(r'source = "((?:files|wallpapers)/[^"]+)"', toml):
			self.assertTrue(os.path.isfile(os.path.join(remix, source)), source)

	def test_a_programs_folder_without_the_dictionary_is_refused(self):
		programs = os.path.join(self.tmp, "programs")
		os.makedirs(programs)
		for name in ("QUILL.EXE", "QUILL32.EXE", "QUILLPIC.DLL", "QUILLPDF.DLL"):
			with open(os.path.join(programs, name), "wb") as f:
				f.write(name.encode())
		disc = os.path.join(self.tmp, "disc.iso")
		with open(disc, "wb") as f:
			f.write(b"disc")
		pin = os.path.join(self.tmp, "base.pin")
		with open(pin, "w", encoding="utf-8") as f:
			f.write("BASE_COMMIT=%s\nBASE_SHA256=%s\n" % (COMMIT_F, hashlib.sha256(b"disc").hexdigest()))
		rb = os.path.join(self.tmp, "rb")
		os.makedirs(os.path.join(rb, "scripts"))
		with open(os.path.join(rb, "scripts", "build-v86.sh"), "w", encoding="utf-8") as f:
			f.write("#!/usr/bin/env bash\n")
		r = self.build("--iso", disc, "--remix-builder", rb, "--base-pin", pin, "--quill-dir", programs, "--allow-stale-quill")
		self.assertEqual(r.returncode, 1)
		self.assertIn("EN_CA.DIC is missing", r.stderr)

	def test_a_disc_that_is_not_the_pinned_one_is_refused(self):
		disc = os.path.join(self.tmp, "other.iso")
		with open(disc, "wb") as f:
			f.write(b"another")
		r = self.build("--iso", disc, "--quill-dir", self.tmp)
		self.assertEqual(r.returncode, 1)
		self.assertIn("not the pinned disc", r.stderr)


if __name__ == "__main__":
	unittest.main()
