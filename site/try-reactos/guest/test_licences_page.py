#!/usr/bin/env python3
"""Tests for the ReactOS page's licences page: it names the fork's tag and commit that remix/base.pin names, links the source at that tag, carries
the written offer and the trademark line, and the remix's contact and base.pin agree with remix.toml (no network).

(c) Copyright 2026 Liminal HQ, Scott Morris
SPDX-License-Identifier: Apache-2.0 OR MIT

Run: python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_licences_page.py'
"""
import os
import re
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TRY = os.path.normpath(os.path.join(HERE, ".."))


def read(*parts):
	with open(os.path.join(TRY, *parts), encoding="utf-8") as f:
		return f.read()


def pin(name):
	values = {}
	for line in read("remix", name).splitlines():
		line = line.strip()
		if line and not line.startswith("#"):
			key, _, value = line.partition("=")
			values[key] = value
	return values


class LicencesPage(unittest.TestCase):
	def setUp(self):
		self.page = read("licences.html")
		self.base = pin("base.pin")

	def test_the_fork_commit_is_the_pinned_one(self):
		commit = self.base["BASE_COMMIT"]
		self.assertRegex(commit, r"^[0-9a-f]{40}$")
		self.assertIn("<code data-fork-commit>" + commit + "</code>", self.page)

	def test_the_fork_tag_is_the_pinned_one_and_its_source_is_linked(self):
		tag = self.base["BASE_TAG"]
		self.assertIn("<code data-fork-tag>" + tag + "</code>", self.page)
		self.assertIn("https://github.com/" + self.base["BASE_REPO"] + "/tree/" + tag, self.page)
		self.assertIn("https://github.com/" + self.base["BASE_REPO"] + "/releases/tag/" + tag, self.page)

	def test_the_pin_agrees_with_the_definition(self):
		toml = read("remix", "remix.toml")
		self.assertIn('iso_sha256 = "' + self.base["BASE_SHA256"] + '"', toml)
		self.assertTrue(self.base["BASE_URL"].endswith("/" + self.base["BASE_TAG"] + "/" + self.base["BASE_ASSET"]))

	def test_the_offer_goes_to_the_contact_in_the_definition(self):
		contact = re.search(r'^contact = "([^"]+)"', read("remix", "remix.toml"), re.M).group(1)
		self.assertIn('href="' + contact + '"', self.page)
		self.assertIn("three years", self.page)

	def test_the_wording_the_owner_asked_for(self):
		text = self.page.lower()
		for words in ("unofficial build", "based on reactos", "0.4.16", "afterglow for reactos 0.1.0 alpha 1", "pre-release and experimental", "virtual machines", "reactos&trade; is a trademark of the reactos project", "not made, endorsed or supported by the reactos project"):
			self.assertIn(words, text, words)

	def test_every_part_the_image_holds_is_listed(self):
		for part in ("ReactOS 0.4.16", "Afterglow for ReactOS", "WineVDM", "Ghostwriter", "SCOWL", "EN_CA.DIC", "v86 0.5.473", "SeaBIOS", "host link", "remix"):
			self.assertIn(part, self.page, part)

	def test_the_dictionary_and_its_notice_are_in_the_definition(self):
		toml = read("remix", "remix.toml")
		self.assertIn('{ source = "files/Quill/EN_CA.DIC", destination = "C:\\\\Quill\\\\EN_CA.DIC", component = "scowl" }', toml)
		self.assertIn('id = "scowl"', toml)
		self.assertIn('licence_files = ["licences/scowl/COPYRIGHT"]', toml)
		notice = read("remix", "licences", "scowl", "COPYRIGHT")
		self.assertEqual(notice, open(os.path.join(TRY, "..", "..", "dict", "scowl", "COPYRIGHT"), encoding="utf-8").read(), "the notice is SCOWL's own")
		self.assertIn("Kevin Atkinson", notice)
		self.assertIn("Kevin Atkinson", self.page)


if __name__ == "__main__":
	unittest.main()
