#!/usr/bin/env python3
"""Tests for remix/pack-web.sh: the tar holds exactly web-manifest.json and the files the manifest names, the same input gives the same tar and name, SHA256SUMS
verifies, licences.md states the build from the manifest and the written offer, the pin line names the tar so scripts/fetch-web-data.sh accepts it, and a missing
notice or a folder that is not empty is refused. No network.

(c) Copyright 2026 Liminal HQ, Scott Morris
SPDX-License-Identifier: Apache-2.0 OR MIT

Run: python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_pack_web.py'
"""
import importlib.util
import json
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TRY = os.path.normpath(os.path.join(HERE, ".."))
ROOT = os.path.normpath(os.path.join(TRY, "..", ".."))
PACK = os.path.join(TRY, "remix", "pack-web.sh")
FETCH = os.path.join(ROOT, "scripts", "fetch-web-data.sh")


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


class PackWeb(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.mkdtemp()
		self.addCleanup(shutil.rmtree, self.tmp, True)
		dist = os.path.join(self.tmp, "dist")
		write(os.path.join(dist, "parts", "0-8388608.img.zst"), b"part-bytes")
		write(os.path.join(dist, "parts", "8388608-16777216.img.zst"), b"zero")
		write(os.path.join(dist, "parts", "manifest.json"), b'{"size": 16777216, "chunk": 8388608, "sha256": "' + b"ab" * 32 + b'"}')
		write(os.path.join(dist, "state.l22.bin.zst"), b"state-bytes")
		pinned = {"extra": {"quill_commit": "q" * 40, "remix_builder_commit": "b" * 40}, "base": {"fork_commit": "f" * 40, "iso_sha256": "i" * 64}}
		write(os.path.join(dist, "build-manifest.json"), json.dumps({"built": "2026-12-09T14:50:29Z", "pinned": pinned}).encode())
		self.site = os.path.join(self.tmp, "site")
		os.makedirs(os.path.join(self.site, "data"))
		v86 = os.path.join(self.tmp, "v86")
		write(os.path.join(v86, "libv86.mjs"), b"js")
		write(os.path.join(v86, "v86.wasm"), b"wasm")
		self.manifest = stage_web.stage(dist, self.site, v86)
		self.notices = os.path.join(self.tmp, "notices")
		write(os.path.join(self.notices, "SOURCE.txt"), b"ReactOS: https://example.invalid/reactos\n")
		write(os.path.join(self.notices, "CREDITS.txt"), b"credits\n")
		write(os.path.join(self.notices, "REMIX-CHANGES.txt"), b"changes\n")
		write(os.path.join(self.notices, "LICENSES", "COPYING"), b"GPL\n")
		self.out = os.path.join(self.tmp, "out")

	def pack(self, out=None, **kw):
		args = ["bash", PACK, "--site", self.site, "--notices", kw.get("notices", self.notices), "--out", out or self.out]
		return subprocess.run(args, capture_output=True, text=True)

	def tarball(self, out=None):
		names = [n for n in os.listdir(out or self.out) if n.startswith("try-reactos-data-") and n.endswith(".tar")]
		self.assertEqual(len(names), 1, names)
		return os.path.join(out or self.out, names[0])

	def test_the_tar_holds_the_manifest_and_what_it_names(self):
		r = self.pack()
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		with tarfile.open(self.tarball()) as t:
			files = sorted(m.name for m in t.getmembers() if m.isfile())
		on_disk = []
		for base, _dirs, names in os.walk(os.path.join(self.site, "data")):
			on_disk += [os.path.relpath(os.path.join(base, n), self.site) for n in names]
		self.assertEqual(files, sorted(on_disk + ["web-manifest.json"]))
		self.assertIn(self.manifest["state"], files)

	def test_the_same_input_gives_the_same_tar_and_name(self):
		self.pack()
		first = self.tarball()
		second_out = os.path.join(self.tmp, "again")
		self.assertEqual(self.pack(second_out).returncode, 0)
		self.assertEqual(os.path.basename(self.tarball(second_out)), os.path.basename(first))
		with open(first, "rb") as a, open(self.tarball(second_out), "rb") as b:
			self.assertEqual(a.read(), b.read())

	def test_the_sums_verify_and_cover_every_asset(self):
		self.pack()
		r = subprocess.run(["sha256sum", "--check", "--strict", "--quiet", "SHA256SUMS"], cwd=self.out, capture_output=True, text=True)
		self.assertEqual(r.returncode, 0, r.stderr)
		with open(os.path.join(self.out, "SHA256SUMS")) as f:
			listed = sorted(line.split()[1] for line in f)
		assets = sorted(n for n in os.listdir(self.out) if n not in ("SHA256SUMS", "pin-line.txt"))
		self.assertEqual(listed, assets)

	def test_the_notes_state_the_build_and_the_offer(self):
		self.pack()
		with open(os.path.join(self.out, "licences.md")) as f:
			notes = f.read()
		for words in ("unofficial", "Pre-release and experimental", "virtual machines", "ReactOS 0.4.16", "Afterglow for ReactOS 0.1.0 alpha 2", "not made, endorsed or supported by the ReactOS Project", "three years", "https://github.com/liminal-hq-labs/quill/issues", "q" * 40, "b" * 40, "f" * 40, "i" * 64, "ab" * 32):
			self.assertIn(words, notes, words)
		with open(os.path.join(self.out, "SOURCE.txt"), "rb") as f:
			self.assertEqual(f.read(), b"ReactOS: https://example.invalid/reactos\n")

	def test_the_pin_line_is_what_the_fetch_accepts(self):
		self.pack()
		with open(os.path.join(self.out, "pin-line.txt")) as f:
			line = f.read().strip()
		url, sha, size = line.split()
		self.assertEqual(url, "https://github.com/liminal-hq-labs/quill/releases/download/try-reactos-data-0.1.0-alpha.2/" + os.path.basename(self.tarball()))
		pin = os.path.join(self.tmp, "web-data.pin")
		with open(pin, "w") as f:
			f.write(line + "\n")
		site = os.path.join(self.tmp, "served")
		os.makedirs(site)
		r = subprocess.run(["bash", FETCH, "--site", site, "--pin", pin, "--local", self.tarball()], capture_output=True, text=True)
		self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
		self.assertEqual(int(size), os.path.getsize(self.tarball()))

	def test_a_missing_notice_is_refused_and_nothing_is_written(self):
		os.remove(os.path.join(self.notices, "SOURCE.txt"))
		r = self.pack()
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("SOURCE.txt", r.stderr)
		self.assertFalse(os.path.exists(self.out))

	def test_a_folder_that_is_not_empty_is_refused(self):
		write(os.path.join(self.out, "old.txt"), b"x")
		r = self.pack()
		self.assertNotEqual(r.returncode, 0)
		self.assertIn("not empty", r.stderr)

	def test_staged_data_that_does_not_match_is_refused(self):
		parts = os.path.join(self.site, self.manifest["parts"], "0-8388608.img.zst")
		with open(parts, "ab") as f:
			f.write(b"x")
		r = self.pack()
		self.assertNotEqual(r.returncode, 0)
		self.assertFalse(os.path.exists(self.out))


if __name__ == "__main__":
	unittest.main()
