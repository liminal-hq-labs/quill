#!/usr/bin/env python3
# Tests for size-gate.py: the free-space and NE readers, the budget judgement and the budgets file itself.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I installer/tools/test_size_gate.py
import importlib.util
import os
import struct
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("size_gate", os.path.join(HERE, "size-gate.py"))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

BUDGETS = gate.load_budgets()


def fake_ne(data_length, heap, stack):
	"""A header-only NE program with one segment (the data segment)."""
	ne = 0x40
	header = bytearray(0x100)
	struct.pack_into("<I", header, 0x3C, ne)
	header[ne : ne + 2] = b"NE"
	struct.pack_into("<H", header, ne + 0x0E, 1)
	struct.pack_into("<HH", header, ne + 0x10, heap, stack)
	struct.pack_into("<H", header, ne + 0x1C, 1)
	struct.pack_into("<H", header, ne + 0x22, 0x40)
	struct.pack_into("<HHHH", header, ne + 0x40, 0, data_length, 0, data_length)
	return bytes(header)


class Readers(unittest.TestCase):
	def test_free_bytes_with_spaces(self):
		self.assertEqual(gate.parse_free(" Volume in drive : is QUILL DOS\n424 448 bytes free\n"), 424448)
		self.assertEqual(gate.parse_free("   0 files   1 457 664 bytes\n     65 536 bytes free\n"), 65536)

	def test_no_free_line(self):
		with self.assertRaises(ValueError):
			gate.parse_free("nothing here")

	def test_data_segment_free(self):
		self.assertEqual(gate.win16_data_free(fake_ne(29836, 4096, 29696)), 1908)
		self.assertEqual(gate.win16_data_free(fake_ne(0, 0, 0)), 0x10000)

	def test_not_an_ne_program(self):
		with self.assertRaises(ValueError):
			gate.win16_data_free(bytes(0x100))

	def test_program_bytes(self):
		packed = {"QUILLDOS.EXE": 100, "QUILLPIC.DMD": 20, "EN_CA.DIC": 999}
		self.assertEqual(gate.program_bytes(packed, "QUILLDOS.EXE", []), 100)
		self.assertEqual(gate.program_bytes(packed, "QUILLDOS.EXE", ["QUILLPIC.DMD"]), 120)


	def test_program_bytes_counts_the_dlls_of_a_windows_disk(self):
		packed = {"QUILL32.EXE": 300, "QUILLPIC.DLL": 20, "QUILLPDF.DLL": 30, "QUILL.HLP": 999}
		self.assertEqual(gate.program_bytes(packed, "QUILL32.EXE", [name for name in packed if gate.is_module(name)]), 350)

	def test_module_keys(self):
		self.assertEqual(gate.module_key("dos-x86", "QUILLPIC.DMD"), "QUILLPIC.DMD")
		self.assertEqual(gate.module_key("windows-x86", "QUILLPIC.DLL"), "windows-x86/QUILLPIC.DLL")
		self.assertEqual(gate.module_key("win16-x86", "QUILLPIC.DLL"), "win16-x86/QUILLPIC.DLL")
		self.assertTrue(gate.is_module("quillpic.dll") and gate.is_module("QUILLPIC.DMD"))
		self.assertFalse(gate.is_module("QUILL32.EXE"))


class Staging(unittest.TestCase):
	def stage(self, files):
		folder = tempfile.TemporaryDirectory()
		self.addCleanup(folder.cleanup)
		root = folder.name
		for path, size in files.items():
			os.makedirs(os.path.join(root, os.path.dirname(path)), exist_ok=True)
			with open(os.path.join(root, path), "wb") as handle:
				handle.write(bytes(size))
		return root

	def test_each_target_reads_its_own_extension(self):
		root = self.stage(
			{
				"dos-x86/QUILLPIC.DMD": 10,
				"dos-x86/QUILLPIC.DLL": 11,
				"win16-x86/QUILLPIC.DLL": 12,
				"win16-x86/QUILLPIC.DMD": 13,
				"windows-x86/QUILLPIC.DLL": 14,
				"windows-x86/QUILLPDF.DLL": 15,
				"windows-x86/QUILL32.EXE": 16,
				"common/QUILLPIC.DLL": 17,
			}
		)
		self.assertEqual(
			gate.staged_modules(root),
			{"QUILLPIC.DMD": 10, "win16-x86/QUILLPIC.DLL": 12, "windows-x86/QUILLPIC.DLL": 14, "windows-x86/QUILLPDF.DLL": 15},
		)

	def test_a_target_with_no_folder_or_no_module(self):
		self.assertEqual(gate.staged_modules(self.stage({})), {})
		self.assertEqual(gate.staged_modules(self.stage({"windows-x86/QUILL32.EXE": 1})), {})

	def test_two_builds_keep_their_own_row(self):
		root = self.stage({"win16-x86/QUILLPIC.DLL": 60000, "windows-x86/QUILLPIC.DLL": 30000})
		failures = gate.judge(BUDGETS, {"modules": gate.staged_modules(root)})
		self.assertEqual(len(failures), 1)
		self.assertIn("windows-x86/QUILLPIC.DLL is 30,000 bytes, 5,424 over", failures[0])


class Judging(unittest.TestCase):
	def facts(self, **over):
		base = {
			"executable": {"QUILLDOS": 466944},
			"win16_data_free": 1908,
			"modules": {},
			"free": {"dos": 424448, "w31": 342016, "w95": 434176},
		}
		base.update(over)
		return base

	def test_today_passes(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts()), [])

	def test_exe_over_budget(self):
		failures = gate.judge(BUDGETS, self.facts(executable={"QUILLDOS": 466945}))
		self.assertEqual(len(failures), 1)
		self.assertIn("1 over", failures[0].replace(",", ""))

	def test_exe_at_budget_passes(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(executable={"QUILLDOS": 466944})), [])

	def test_exe_past_stop(self):
		failures = gate.judge(BUDGETS, self.facts(executable={"QUILLDOS": 491521}))
		self.assertTrue(any("stop" in f for f in failures))

	def test_data_segment_floor(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(win16_data_free=1024)), [])
		self.assertEqual(len(gate.judge(BUDGETS, self.facts(win16_data_free=1023))), 1)

	def test_dos_floppy_floor(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(free={"dos": 131072})), [])
		failures = gate.judge(BUDGETS, self.facts(free={"dos": 131071}))
		self.assertEqual(len(failures), 1)
		self.assertIn("QUILL-DOS.IMG", failures[0])

	def test_module_budget_and_missing_row(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(modules={"QUILLPIC.DMD": 16384})), [])
		self.assertEqual(len(gate.judge(BUDGETS, self.facts(modules={"QUILLPIC.DMD": 16385}))), 1)
		failures = gate.judge(BUDGETS, self.facts(modules={"MYSTERY.DMD": 1}))
		self.assertIn("no [module", failures[0])

	def test_font_budget_and_missing_row(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(fonts={"QUILL.FNT": 786432})), [])
		self.assertEqual(len(gate.judge(BUDGETS, self.facts(fonts={"QUILL.FNT": 786433}))), 1)
		failures = gate.judge(BUDGETS, self.facts(fonts={"MYSTERY.FNT": 1}))
		self.assertEqual(len(failures), 1)
		self.assertIn("no [font.\"MYSTERY.FNT\"] budget", failures[0])

	def test_staged_fonts_read_the_dos_folder_only(self):
		root = tempfile.mkdtemp()
		os.makedirs(os.path.join(root, "dos-x86"))
		for name, size in (("dos-x86/QUILL.FNT", 7), ("dos-x86/QUILLDOS.EXE", 9)):
			with open(os.path.join(root, name), "wb") as handle:
				handle.write(bytes(size))
		self.assertEqual(gate.staged_fonts(root), {"QUILL.FNT": 7})
		self.assertEqual(gate.staged_fonts(os.path.join(root, "nowhere")), {})

	def test_dll_budgets_by_target(self):
		for name, budget in [
			("windows-x86/QUILLPIC.DLL", 24576),
			("windows-x86/QUILLPDF.DLL", 32768),
			("windows-x86/QUILLDLG.DLL", 49152),
			("win16-x86/QUILLPIC.DLL", 65536),
		]:
			self.assertEqual(gate.judge(BUDGETS, self.facts(modules={name: budget})), [], name)
			failures = gate.judge(BUDGETS, self.facts(modules={name: budget + 1}))
			self.assertEqual(len(failures), 1, name)
			self.assertIn(f"{name} is", failures[0])

	def test_unlisted_dlls_are_refused(self):
		for name in ["windows-x86/MYSTERY.DLL", "win16-x86/QUILLPDF.DLL", "QUILLPIC.DLL"]:
			failures = gate.judge(BUDGETS, self.facts(modules={name: 1}))
			self.assertEqual(len(failures), 1, name)
			self.assertIn("no [module", failures[0])

	def test_quill32_budget_and_stop(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(executable={"QUILL32": 456704})), [])
		self.assertEqual(gate.judge(BUDGETS, self.facts(executable={"QUILL32": 499712})), [])
		failures = gate.judge(BUDGETS, self.facts(executable={"QUILL32": 499713}))
		self.assertEqual(len(failures), 1)
		self.assertIn("QUILL32.EXE is 499,713 bytes, 1 over", failures[0])
		self.assertTrue(any("stop" in f for f in gate.judge(BUDGETS, self.facts(executable={"QUILL32": 524289}))))

	def test_w95_floppy_floor(self):
		self.assertEqual(gate.judge(BUDGETS, self.facts(free={"w95": 65536})), [])
		self.assertEqual(len(gate.judge(BUDGETS, self.facts(free={"w95": 65535}))), 1)

	def test_unmeasured_is_not_checked(self):
		self.assertEqual(gate.judge(BUDGETS, {}), [])


class BudgetsFile(unittest.TestCase):
	def test_figures_the_plan_names(self):
		self.assertEqual(BUDGETS["executable"]["QUILLDOS"]["budget"], 466944)
		self.assertEqual(BUDGETS["executable"]["QUILLDOS"]["stop"], 491520)
		self.assertEqual(BUDGETS["win16"]["data_segment"]["min_free"], 1024)
		self.assertEqual(BUDGETS["disk"]["dos"]["min_free"], 131072)
		self.assertEqual(BUDGETS["module"]["QUILLPIC.DMD"]["budget"], 16384)
		self.assertEqual(BUDGETS["module"]["QUILLDLG.DMD"]["budget"], 69632)

	def test_windows_95_rows(self):
		quill32 = BUDGETS["executable"]["QUILL32"]
		self.assertEqual(quill32["file"], "windows-x86/QUILL32.EXE")
		self.assertEqual(quill32["budget"] % 4096, 0)
		self.assertEqual(quill32["stop"], 524288)
		self.assertLess(quill32["budget"], quill32["stop"])

	def test_every_module_row_is_keyed_for_its_target(self):
		for key in BUDGETS["module"]:
			if key.upper().endswith(".DMD"):
				self.assertNotIn("/", key)
			else:
				target, name = key.split("/")
				self.assertEqual(gate.MODULE_EXTENSION[target], ".DLL")
				self.assertTrue(name.endswith(".DLL") and name == name.upper())

	def test_every_disk_is_complete(self):
		for row in BUDGETS["disk"].values():
			self.assertEqual(set(row), {"image", "target", "program", "min_free"})
			self.assertIn(row["target"], gate.PACK_TARGET)
			self.assertLess(row["min_free"], BUDGETS["floppy"]["capacity"])

	def test_lookup(self):
		self.assertEqual(gate.lookup(BUDGETS, "disk.dos.min_free"), 131072)
		self.assertEqual(gate.lookup(BUDGETS, 'module."QUILLPIC.DMD".budget'), 16384)
		self.assertEqual(gate.lookup(BUDGETS, 'module."windows-x86/QUILLPDF.DLL".budget'), 32768)


if __name__ == "__main__":
	unittest.main()
