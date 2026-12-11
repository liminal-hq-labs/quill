#!/usr/bin/env python3
"""Tests for scripts/fetch-web-data.sh: `none` fetches and writes nothing, a pinned tar is held to its size and SHA-256, a tar with a path outside
web-manifest.json and data/ (or a link) is refused before anything is written, a good tar is unpacked into the page's folder and passes stage-web --check,
and a corrupt part is refused. The tar is a local file (--local); no network.

(c) Copyright 2026 Liminal HQ, Scott Morris
SPDX-License-Identifier: Apache-2.0 OR MIT

Run: python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_fetch_web_data.py'
"""
import hashlib
import importlib.util
import io
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TRY = os.path.normpath(os.path.join(HERE, ".."))
ROOT = os.path.normpath(os.path.join(TRY, "..", ".."))
SCRIPT = os.path.join(ROOT, "scripts", "fetch-web-data.sh")


def load(name):
	spec = importlib.util.spec_from_file_location(name.replace("-", "_"), os.path.join(TRY, "tools", name + ".py"))
	module = importlib.util.module_from_spec(spec)
	spec.loader.exec_module(module)
	return module


stage_web = load("stage-web")


def write(path, data):
	os.makedirs(os.path.dirname(path), exist_ok=True)
	with open(path, "wb") as f:
		f.write(data)


def sha256_file(path):
	with open(path, "rb") as f:
		return hashlib.sha256(f.read()).hexdigest()


class FetchWebData(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		self.site = os.path.join(self.tmp, "site")
		os.makedirs(self.site)
		# A real staged build, as pack-web.sh would tar it: web-manifest.json and data/.
		dist = os.path.join(self.tmp, "dist")
		write(os.path.join(dist, "parts", "0-8388608.img.zst"), b"part-bytes")
		write(os.path.join(dist, "parts", "8388608-16777216.img.zst"), b"zero")
		write(os.path.join(dist, "parts", "manifest.json"), b'{"size": 16777216, "chunk": 8388608, "sha256": "' + b"ab" * 32 + b'"}')
		write(os.path.join(dist, "state.l22.bin.zst"), b"state-bytes")
		self.staged = os.path.join(self.tmp, "staged")
		os.makedirs(os.path.join(self.staged, "data"))
		v86 = os.path.join(self.tmp, "v86")
		write(os.path.join(v86, "libv86.mjs"), b"js")
		write(os.path.join(v86, "v86.wasm"), b"wasm")
		stage_web.stage(dist, self.staged, v86)
		self.tar = os.path.join(self.tmp, "data.tar")
		with tarfile.open(self.tar, "w") as t:
			t.add(os.path.join(self.staged, "web-manifest.json"), "web-manifest.json")
			t.add(os.path.join(self.staged, "data"), "data")

	def pin(self, entry):
		path = os.path.join(self.tmp, "web-data.pin")
		with open(path, "w") as f:
			f.write("# a comment\n\n" + entry + "\n")
		return path

	def pin_for(self, tar):
		return self.pin("https://example.invalid/data.tar " + sha256_file(tar) + " " + str(os.path.getsize(tar)))

	def run_script(self, *args):
		return subprocess.run(["bash", SCRIPT, "--site", self.site, *args], capture_output=True, text=True)

	def test_none_writes_nothing_and_says_so(self):
		r = self.run_script("--pin", self.pin("none"))
		self.assertEqual(r.returncode, 0, r.stderr)
		self.assertIn("no data pinned", r.stdout)
		self.assertEqual(os.listdir(self.site), [])

	def test_a_pinned_tar_is_unpacked_and_checked(self):
		r = self.run_script("--pin", self.pin_for(self.tar), "--local", self.tar)
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		self.assertTrue(os.path.isfile(os.path.join(self.site, "web-manifest.json")))
		self.assertTrue(os.path.isdir(os.path.join(self.site, "data")))
		self.assertIn("matches web-manifest.json", r.stdout)

	def test_an_unpinned_local_tar_is_taken_and_its_sum_is_printed(self):
		r = self.run_script("--pin", self.pin("none"), "--local", self.tar)
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		self.assertIn(sha256_file(self.tar), r.stdout)
		self.assertTrue(os.path.isfile(os.path.join(self.site, "web-manifest.json")))

	def test_a_wrong_sum_is_refused_and_nothing_is_written(self):
		bad = self.pin("https://example.invalid/data.tar " + "0" * 64 + " " + str(os.path.getsize(self.tar)))
		r = self.run_script("--pin", bad, "--local", self.tar)
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("SHA-256", r.stderr)
		self.assertEqual(os.listdir(self.site), [])

	def test_a_wrong_size_is_refused(self):
		bad = self.pin("https://example.invalid/data.tar " + sha256_file(self.tar) + " 12345")
		r = self.run_script("--pin", bad, "--local", self.tar)
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("bytes", r.stderr)
		self.assertEqual(os.listdir(self.site), [])

	def test_a_malformed_pin_is_refused(self):
		for entry in ("http://example.invalid/data.tar " + "0" * 64 + " 1", "https://example.invalid/data.tar short 1", "https://example.invalid/data.tar " + "0" * 64 + " x", "https://example.invalid/data.tar"):
			r = self.run_script("--pin", self.pin(entry), "--local", self.tar)
			self.assertNotEqual(r.returncode, 0, entry)
			self.assertEqual(os.listdir(self.site), [], entry)

	def test_a_path_outside_the_page_data_is_refused(self):
		for member in ("evil.txt", "data/../evil.txt", "/etc/evil", "scripts/x.sh"):
			tar = os.path.join(self.tmp, "bad.tar")
			with tarfile.open(tar, "w") as t:
				t.add(os.path.join(self.staged, "web-manifest.json"), "web-manifest.json")
				info = tarfile.TarInfo(member)
				info.size = 1
				t.addfile(info, io.BytesIO(b"x"))
			r = self.run_script("--pin", self.pin_for(tar), "--local", tar)
			self.assertNotEqual(r.returncode, 0, member)
			self.assertEqual(os.listdir(self.site), [], member)

	def test_a_link_is_refused(self):
		tar = os.path.join(self.tmp, "link.tar")
		with tarfile.open(tar, "w") as t:
			t.add(os.path.join(self.staged, "web-manifest.json"), "web-manifest.json")
			info = tarfile.TarInfo("data/link")
			info.type = tarfile.SYMTYPE
			info.linkname = "/etc/passwd"
			t.addfile(info)
		r = self.run_script("--pin", self.pin_for(tar), "--local", tar)
		self.assertNotEqual(r.returncode, 0)
		self.assertEqual(os.listdir(self.site), [])

	def test_a_changed_part_fails_the_stage_check(self):
		parts = os.path.join(self.staged, "data", [n for n in sorted(os.listdir(os.path.join(self.staged, "data"))) if n.startswith("parts-")][0])
		part = [n for n in sorted(os.listdir(parts)) if n.endswith(".zst")][0]
		with open(os.path.join(parts, part), "ab") as f:
			f.write(b"x")
		tar = os.path.join(self.tmp, "corrupt.tar")
		with tarfile.open(tar, "w") as t:
			t.add(os.path.join(self.staged, "web-manifest.json"), "web-manifest.json")
			t.add(os.path.join(self.staged, "data"), "data")
		r = self.run_script("--pin", self.pin_for(tar), "--local", tar)
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("web-manifest.json", r.stderr)

	def test_what_was_there_before_is_replaced_whole(self):
		write(os.path.join(self.site, "data", "parts-old", "x"), b"old")
		r = self.run_script("--pin", self.pin_for(self.tar), "--local", self.tar)
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		self.assertFalse(os.path.exists(os.path.join(self.site, "data", "parts-old")))


if __name__ == "__main__":
	unittest.main()
