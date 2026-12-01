// The Unicode test document set (WP-UNI-2, CORE-225): every document in `tests/docs/unicode/` read through today's readers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Each document has an `.expect` (its code points as the format defines them) and a `.today` (what the readers give, which since
//! WP-UNI-4 is the same, with a count of the characters that cannot be read). Every document must read as its `.expect`, write in every
//! encoding of its kind and read again unchanged, and the files whose `UNIC` chunk is damaged must say so and show `?`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use quill_core::doc::Doc;
use quill_formats::io::{Sink, SliceSource};
use quill_formats::text::Encoding;
use quill_formats::{qld, rtf, text};
use quill_host::HostStore;
use quill_text::{cp1252, cp437};

fn dir() -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/docs/unicode")
}

type Entry = BTreeMap<String, String>;

/// The entries of `manifest.toml`. The file is generated and flat: `[[doc]]` tables of `key = "string"` and `key = number` lines.
fn manifest() -> Vec<Entry> {
	let src = std::fs::read_to_string(dir().join("manifest.toml")).unwrap();
	let mut out: Vec<Entry> = Vec::new();
	for line in src.lines() {
		let line = line.trim();
		if line == "[[doc]]" {
			out.push(Entry::new());
		} else if line.is_empty() || line.starts_with('#') {
			continue;
		} else {
			let (k, v) = line.split_once(" = ").unwrap();
			let v = match v.strip_prefix('"') {
				Some(s) => s
					.strip_suffix('"')
					.unwrap()
					.replace("\\\\", "\u{0}")
					.replace("\\\"", "\"")
					.replace('\u{0}', "\\"),
				None => v.to_string(),
			};
			out.last_mut().unwrap().insert(k.to_string(), v);
		}
	}
	out
}

fn number(e: &Entry, key: &str) -> usize {
	e[key].parse().unwrap()
}

fn read_file(name: &str) -> Vec<u8> {
	std::fs::read(dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The code points of an `.expect` or `.today` file, `U+XXXX` a line. `.today` files start with `refused=N`.
fn code_points(name: &str) -> (Vec<u32>, Option<usize>) {
	let text = String::from_utf8(read_file(name)).unwrap();
	let mut refused = None;
	let mut out = Vec::new();
	for line in text.lines() {
		if let Some(n) = line.strip_prefix("refused=") {
			refused = Some(n.parse().unwrap());
		} else {
			out.push(u32::from_str_radix(line.strip_prefix("U+").unwrap(), 16).unwrap());
		}
	}
	(out, refused)
}

struct VecSink(Vec<u8>);

impl Sink for VecSink {
	fn write(&mut self, data: &[u8]) -> bool {
		self.0.extend_from_slice(data);
		true
	}
}

/// The body of a document as code points: its UTF-8 characters, and a paragraph mark stays U+000D.
fn body(s: &HostStore, d: &Doc) -> Vec<u32> {
	let mut bytes = vec![0u8; d.body.len() as usize];
	let got = d.body.read(s, 0, &mut bytes);
	bytes.truncate(got);
	std::str::from_utf8(&bytes)
		.expect("a story holds valid UTF-8")
		.chars()
		.map(u32::from)
		.collect()
}

/// What a reader says about a document besides its text.
#[derive(Default)]
struct Said {
	/// Characters the reader counted as unreadable.
	refused: usize,
	/// A `.QLD` whose `UNIC` chunk was ignored.
	damaged: bool,
}

/// The code page a text file is read in when it is not UTF-8: CP437 for the one document made for the DOS reader.
fn page_of(name: &str) -> Encoding {
	if name == "cp437.txt" {
		Encoding::Dos
	} else {
		Encoding::Windows
	}
}

/// What the reader for `kind` makes of `bytes`.
fn read_doc(kind: &str, name: &str, bytes: &[u8]) -> (HostStore, Doc, Said) {
	let mut s = HostStore::new();
	let mut d = Doc::new();
	let mut said = Said::default();
	let mut src = SliceSource::new(bytes);
	match kind {
		"rtf" => said.refused = rtf::read_counted(&mut d, &mut s, &mut src).unwrap().count,
		"text" => {
			text::read_file(&mut d, &mut s, &mut src, page_of(name)).unwrap();
		}
		"qld" => {
			let r = qld::read_report(&mut d, &mut s, &mut src).unwrap();
			said.damaged = r.damaged;
			said.refused = r.replaced as usize;
		}
		other => panic!("unknown kind {other}"),
	}
	(s, d, said)
}

/// The document written as its own kind: text as UTF-8, which keeps every character.
fn write_back(kind: &str, s: &HostStore, d: &Doc) -> Vec<u8> {
	let mut out = VecSink(Vec::new());
	match kind {
		"rtf" => rtf::write(d, s, &mut out).unwrap(),
		"text" => {
			text::write_as(d, s, &mut out, Encoding::Utf8).unwrap();
		}
		"qld" => qld::write(d, s, &mut out).unwrap(),
		other => panic!("unknown kind {other}"),
	}
	out.0
}

fn files_listed(entries: &[Entry]) -> Vec<String> {
	entries.iter().map(|e| e["file"].clone()).collect()
}

#[test]
fn the_manifest_lists_every_document_and_every_document_has_its_files() {
	let entries = manifest();
	let listed = files_listed(&entries);
	assert!(listed.len() >= 40, "found {} documents", listed.len());
	let mut on_disk: Vec<String> = std::fs::read_dir(dir())
		.unwrap()
		.map(|e| e.unwrap().file_name().into_string().unwrap())
		.filter(|n| n != "manifest.toml" && n != "README.md")
		.filter(|n| {
			!["expect", "today", "clusters", "breaks"]
				.iter()
				.any(|x| n.ends_with(&format!(".{x}")))
		})
		.collect();
	on_disk.sort();
	let mut want = listed.clone();
	want.sort();
	assert_eq!(
		on_disk, want,
		"a document is not in manifest.toml, or one in it is missing"
	);
	for f in &listed {
		for x in ["expect", "today", "clusters", "breaks"] {
			assert!(
				dir().join(format!("{f}.{x}")).exists(),
				"{f}.{x} is missing"
			);
		}
	}
}

#[test]
fn the_reference_files_agree_with_the_manifest_and_with_each_other() {
	for e in manifest() {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		assert_eq!(expect.len(), number(&e, "scalars"), "{f}: scalars");
		assert_eq!(
			expect.iter().filter(|&&c| c == 0x0D).count(),
			number(&e, "paragraphs"),
			"{f}: paragraphs"
		);
		assert_eq!(
			expect.last(),
			Some(&0x0D),
			"{f}: a document ends with a paragraph mark"
		);
		assert!(
			expect.iter().all(|&c| char::from_u32(c).is_some()),
			"{f}: every code point is a scalar value"
		);
		// Clusters: a line of lengths a paragraph, which add up to the paragraph's length.
		let clusters = String::from_utf8(read_file(&format!("{f}.clusters"))).unwrap();
		let paras: Vec<&[u32]> = expect.split_inclusive(|&c| c == 0x0D).collect();
		assert_eq!(
			clusters.lines().count(),
			paras.len(),
			"{f}: clusters per paragraph"
		);
		let mut total = 0;
		for (line, para) in clusters.lines().zip(&paras) {
			let lens: Vec<usize> = line.split(' ').map(|n| n.parse().unwrap()).collect();
			assert_eq!(
				lens.iter().sum::<usize>(),
				para.len(),
				"{f}: cluster lengths of a paragraph"
			);
			assert_eq!(
				lens.last(),
				Some(&1),
				"{f}: the paragraph mark is a cluster of its own"
			);
			total += lens.len();
		}
		assert_eq!(total, number(&e, "clusters"), "{f}: clusters");
		// Breaks: increasing offsets inside the paragraph, none before its mark.
		let breaks = String::from_utf8(read_file(&format!("{f}.breaks"))).unwrap();
		assert_eq!(
			breaks.lines().count(),
			paras.len(),
			"{f}: breaks per paragraph"
		);
		for (line, para) in breaks.lines().zip(&paras) {
			let at: Vec<usize> = line
				.split(' ')
				.filter(|s| !s.is_empty())
				.map(|n| n.parse().unwrap())
				.collect();
			assert!(
				at.windows(2).all(|w| w[0] < w[1]),
				"{f}: break offsets increase"
			);
			assert!(
				at.iter().all(|&o| o > 0 && o < para.len()),
				"{f}: a break is inside the paragraph, before its mark"
			);
		}
		// What each build shows: the counts cover every cluster that is not a paragraph mark or a tab.
		let structural = expect.iter().filter(|&&c| c == 0x0D || c == 0x09).count();
		for build in ["dos_text", "dos_gfx", "win16", "win32", "tty", "gtk"] {
			let sum: usize = e[build]
				.split(' ')
				.map(|kv| kv.split_once('=').unwrap().1.parse::<usize>().unwrap())
				.sum();
			assert_eq!(sum, number(&e, "clusters") - structural, "{f}: {build}");
		}
		// The two expectations a build's counts cannot disagree on: the retro builds show the same.
		assert_eq!(e["win16"], e["win32"], "{f}");
		assert_eq!(e["win16"], e["dos_gfx"], "{f}");
	}
}

/// The text a text file holds, decoded by the standard library and the rules of CORE-221, as a check on the generated `.expect`.
fn decode_text(bytes: &[u8], encoding: &str) -> Vec<u32> {
	let chars: Vec<char> = match encoding {
		"utf-8-bom" => String::from_utf8(bytes[3..].to_vec())
			.unwrap()
			.chars()
			.collect(),
		"utf-8" => String::from_utf8(bytes.to_vec()).unwrap().chars().collect(),
		"utf-16le-bom" | "utf-16be-bom" => {
			let le = encoding == "utf-16le-bom";
			let units: Vec<u16> = bytes[2..]
				.chunks(2)
				.map(|p| {
					if le {
						u16::from_le_bytes([p[0], p[1]])
					} else {
						u16::from_be_bytes([p[0], p[1]])
					}
				})
				.collect();
			char::decode_utf16(units).map(|r| r.unwrap()).collect()
		}
		"windows-1252" | "invalid-utf8" => {
			assert!(
				String::from_utf8(bytes.to_vec()).is_err(),
				"the C4 rule reads this file as the code page only when it is not UTF-8"
			);
			bytes.iter().map(|&b| cp1252::to_char(b)).collect()
		}
		"cp437" => bytes
			.iter()
			.map(|&b| {
				if b < 0x20 {
					char::from(b)
				} else {
					cp437::to_char(b)
				}
			})
			.collect(),
		other => panic!("unknown text encoding {other}"),
	};
	let mut out = Vec::new();
	let mut prev_cr = false;
	for c in chars {
		let cp = u32::from(c);
		if cp == 0x0A && prev_cr {
			prev_cr = false;
			continue;
		}
		prev_cr = cp == 0x0D;
		match cp {
			0x0A | 0x0C | 0x0D => out.push(0x0D),
			0x09 | 0x20.. => out.push(cp),
			_ => {}
		}
	}
	if out.last() != Some(&0x0D) {
		out.push(0x0D);
	}
	out
}

#[test]
fn a_text_file_decodes_to_its_expect_by_the_standard_library() {
	let mut seen = 0;
	for e in manifest().iter().filter(|e| e["kind"] == "text") {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		assert_eq!(decode_text(&read_file(f), &e["encoding"]), expect, "{f}");
		seen += 1;
	}
	assert!(seen >= 25, "found {seen} text files");
}

#[test]
fn every_document_reads_as_its_expect() {
	let mut checked = 0;
	for e in manifest() {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		let (today, want_refused) = code_points(&format!("{f}.today"));
		assert_eq!(today, expect, "{f}: the readers give the expect");
		let (s, d, said) = read_doc(&e["kind"], f, &read_file(f));
		assert_eq!(body(&s, &d), expect, "{f}");
		let refused = number(&e, "refused");
		assert_eq!(
			want_refused,
			Some(refused),
			"{f}: refused in the .today file"
		);
		if e["kind"] == "qld" {
			// A `.QLD` counts the bytes of a run that were not UTF-8; the rest of the manifest counts what RTF cannot read.
			let unic = e.get("unic").map_or("", |u| u.as_str());
			assert_eq!(said.damaged, unic == "damaged", "{f}: damaged");
			assert_eq!(said.refused, usize::from(unic == "replaced"), "{f}");
		} else {
			assert_eq!(said.refused, refused, "{f}: characters refused");
		}
		checked += 1;
	}
	assert!(checked >= 45, "found {checked} documents");
}

#[test]
fn every_document_survives_a_save_in_its_own_format() {
	for e in manifest() {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		let (s, d, _) = read_doc(&e["kind"], f, &read_file(f));
		let saved = write_back(&e["kind"], &s, &d);
		let (s2, d2, said) = read_doc(&e["kind"], f, &saved);
		assert_eq!(body(&s2, &d2), expect, "{f}: after a save");
		assert!(!said.damaged, "{f}: a save is never damaged");
	}
}

#[test]
fn every_text_document_is_the_same_in_every_unicode_encoding() {
	for e in manifest().iter().filter(|e| e["kind"] == "text") {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		let (s, d, _) = read_doc("text", f, &read_file(f));
		for enc in [
			Encoding::Utf8,
			Encoding::Utf8Bom,
			Encoding::Utf16Le,
			Encoding::Utf16Be,
		] {
			let mut out = VecSink(Vec::new());
			let lost = text::write_as(&d, &s, &mut out, enc).unwrap();
			assert_eq!(lost, 0, "{f}: {enc:?} keeps every character");
			let (s2, d2, _) = read_doc("text", f, &out.0);
			assert_eq!(body(&s2, &d2), expect, "{f}: as {enc:?}");
		}
	}
}

/// How many characters of `expect` the code page has no byte for (a paragraph mark is written as CR LF, so it is never lost).
fn lacking(expect: &[u32], page: Encoding) -> u32 {
	expect
		.iter()
		.filter(|&&c| {
			let c = char::from_u32(c).unwrap();
			match c {
				'\r' | '\t' => false,
				c if c.is_ascii() => false,
				c => match page {
					Encoding::Dos => cp437::from_unicode(c).is_none(),
					_ => cp1252::from_char(c).is_none(),
				},
			}
		})
		.count() as u32
}

#[test]
fn a_single_byte_save_loses_exactly_what_the_code_page_lacks_and_counts_it() {
	for e in manifest().iter().filter(|e| e["kind"] == "text") {
		let f = &e["file"];
		let (expect, _) = code_points(&format!("{f}.expect"));
		let (s, d, _) = read_doc("text", f, &read_file(f));
		for page in [Encoding::Windows, Encoding::Dos] {
			let mut out = VecSink(Vec::new());
			let lost = text::write_as(&d, &s, &mut out, page).unwrap();
			// An object is not in these documents; U+FFFC and the other invisible characters are characters like any.
			assert_eq!(lost, lacking(&expect, page), "{f}: lost in {page:?}");
			let (s2, d2, _) = read_doc("text", f, &out.0);
			let back = body(&s2, &d2);
			assert_eq!(back.len(), expect.len(), "{f}: one byte a character");
			assert_eq!(
				back.iter().filter(|&&c| c == u32::from('?')).count() as u32,
				expect.iter().filter(|&&c| c == u32::from('?')).count() as u32 + lost,
				"{f}: a lost character is a ? in {page:?}"
			);
		}
	}
}

#[test]
fn a_one_point_oh_file_stays_one_point_oh_on_save() {
	let bytes = read_file("latin-1-0.qld");
	let (s, d, _) = read_doc("qld", "latin-1-0.qld", &bytes);
	assert_eq!(
		write_back("qld", &s, &d),
		bytes,
		"latin-1-0.qld is what the writer makes of it"
	);
}

#[test]
fn a_one_point_one_file_is_what_the_writer_makes_of_it() {
	// The generator's own writer and this crate's agree on the bytes of a file with `UNIC`, so neither can drift from the layout.
	for f in ["mixed-1-1.qld", "sampler.qld", "skip-unic-1-1.qld"] {
		let bytes = read_file(f);
		let (s, d, said) = read_doc("qld", f, &bytes);
		assert!(!said.damaged, "{f}");
		assert_eq!(write_back("qld", &s, &d), bytes, "{f}");
	}
}

#[test]
fn a_damaged_unic_leaves_the_file_as_a_one_point_oh_reader_sees_it() {
	let mut seen = 0;
	for e in manifest()
		.iter()
		.filter(|e| e["kind"] == "qld" && e.get("unic").is_some_and(|u| u == "damaged"))
	{
		let f = &e["file"];
		let bytes = read_file(f);
		let (s, d, said) = read_doc("qld", f, &bytes);
		assert!(said.damaged, "{f}");
		// The story is `TEXT` alone: no character beyond Windows-1252 is left, whatever part of the chunk was read first.
		assert!(
			body(&s, &d)
				.iter()
				.all(|&c| cp1252::from_char(char::from_u32(c).unwrap()).is_some() || c == 0x0D),
			"{f}"
		);
		// And a save writes a 1.0 file, which is what a reader that knew nothing of `UNIC` would have written.
		let saved = write_back("qld", &s, &d);
		assert_eq!(
			u16::from_le_bytes([saved[22], saved[23]]),
			0,
			"{f}: no UNIC to write, so 1.0"
		);
		seen += 1;
	}
	assert!(seen >= 5, "found {seen} damaged files");
}

#[test]
fn a_story_with_a_character_beyond_windows_1252_saves_as_one_point_one() {
	let (s, d, _) = read_doc("qld", "mixed-1-1.qld", &read_file("mixed-1-1.qld"));
	let saved = write_back("qld", &s, &d);
	// HEAD's version is at byte 20 of the file: major, then minor.
	assert_eq!(u16::from_le_bytes([saved[20], saved[21]]), 1);
	assert_eq!(u16::from_le_bytes([saved[22], saved[23]]), 1);
	let (s, d, _) = read_doc("qld", "latin-1-0.qld", &read_file("latin-1-0.qld"));
	let saved = write_back("qld", &s, &d);
	assert_eq!(u16::from_le_bytes([saved[22], saved[23]]), 0);
}
