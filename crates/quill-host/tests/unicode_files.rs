// Unicode in files (WP-UNI-4): any sequence of characters survives `.QLD`, RTF, UTF-8 and UTF-16 text, a single-byte save loses exactly
// what its code page lacks and counts it, formats stay on their characters when `UNIC` is read, and damaged input never panics.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_core::doc::{cflag, CFmt, Doc};
use quill_formats::io::SliceSource;
use quill_formats::text::Encoding;
use quill_formats::{qld, rtf, text};
use quill_host::docs::VecSink;
use quill_host::HostStore;
use quill_text::{cp1252, cp437};

/// A character of any script: ASCII, Latin-1, the characters Windows-1252 has above 0x7F, any other in the plane, and an astral one.
fn any_char() -> impl Strategy<Value = char> {
	prop_oneof![
		4 => prop::char::range(' ', '~'),
		2 => prop::char::range('\u{A0}', '\u{FF}'),
		1 => prop::sample::select(vec!['€', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', 'Ž', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', 'ž', 'Ÿ']),
		3 => prop::char::range('\u{100}', '\u{D7FF}'),
		1 => prop::char::range('\u{E000}', '\u{FEFE}'),
		1 => prop::char::range('\u{FF00}', '\u{FFFD}'),
		1 => prop::char::range('\u{10000}', '\u{10FFFF}'),
		1 => Just('\t'),
	]
}

/// Paragraphs of such characters, each ending with a paragraph mark, and a run of bold over some of the characters.
fn doc_text() -> impl Strategy<Value = (Vec<String>, Vec<(usize, usize)>)> {
	(
		prop::collection::vec(
			prop::collection::vec(any_char(), 0..30)
				.prop_map(|c| c.into_iter().collect::<String>()),
			1..4,
		),
		prop::collection::vec((0usize..100, 1usize..20), 0..4),
	)
}

fn make(paragraphs: &[String], bold: &[(usize, usize)]) -> (HostStore, Doc, String) {
	let mut s = HostStore::new();
	let mut d = Doc::new();
	d.init(&mut s).unwrap();
	let mut whole = String::new();
	for p in paragraphs {
		whole.push_str(p);
		whole.push('\r');
	}
	d.body.clear(&mut s);
	let start = d.body.start();
	d.body
		.insert_utf8_for_tests(&mut s, start, &whole, 0)
		.unwrap();
	let bold_fmt = d
		.cfmts
		.intern(
			&mut s,
			CFmt {
				font: 0,
				size: 24,
				colour: 0,
				vpos: 0,
				flags: cflag::BOLD,
			},
		)
		.unwrap();
	let offsets: Vec<u32> = whole
		.char_indices()
		.map(|(i, _)| i as u32)
		.chain([whole.len() as u32])
		.collect();
	for &(from, len) in bold {
		let n = offsets.len() - 1;
		let (a, b) = ((from % n).min(n), ((from % n) + len).min(n));
		if b > a {
			d.body
				.set_cfmt(&mut s, offsets[a], offsets[b] - offsets[a], bold_fmt, 0)
				.unwrap();
		}
	}
	(s, d, whole)
}

fn text_of(s: &HostStore, d: &Doc) -> String {
	let mut b = vec![0u8; d.body.len() as usize];
	let got = d.body.read(s, 0, &mut b);
	b.truncate(got);
	String::from_utf8(b).unwrap()
}

/// The character format of each character.
fn formats_of(s: &HostStore, d: &Doc) -> Vec<u16> {
	let whole = text_of(s, d);
	whole
		.char_indices()
		.map(|(i, _)| d.body.cfmt_at(s, i as u32).unwrap())
		.collect()
}

fn lacking_1252(whole: &str) -> usize {
	whole
		.chars()
		.filter(|&c| !c.is_ascii() && cp1252::from_char(c).is_none())
		.count()
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(96))]

	#[test]
	fn a_qld_keeps_every_character_and_its_format((paras, bold) in doc_text()) {
		let (s, d, whole) = make(&paras, &bold);
		let mut out = VecSink(Vec::new());
		qld::write(&d, &s, &mut out).unwrap();
		let version_minor = u16::from_le_bytes([out.0[22], out.0[23]]);
		prop_assert_eq!(version_minor, u16::from(lacking_1252(&whole) > 0), "1.1 only when a character needs it");
		let mut s2 = HostStore::new();
		let mut d2 = Doc::new();
		let report = qld::read_report(&mut d2, &mut s2, &mut SliceSource::new(&out.0)).unwrap();
		prop_assert!(!report.damaged);
		prop_assert_eq!(text_of(&s2, &d2), whole);
		prop_assert_eq!(formats_of(&s2, &d2), formats_of(&s, &d));
		// And what was read writes the same bytes.
		let mut again = VecSink(Vec::new());
		qld::write(&d2, &s2, &mut again).unwrap();
		prop_assert_eq!(again.0, out.0);
	}

	#[test]
	fn rtf_keeps_every_character((paras, bold) in doc_text()) {
		let (s, d, whole) = make(&paras, &bold);
		let mut out = VecSink(Vec::new());
		rtf::write(&d, &s, &mut out).unwrap();
		prop_assert!(out.0.iter().all(|&b| b < 0x80), "the file is ASCII");
		let mut s2 = HostStore::new();
		let mut d2 = Doc::new();
		let refused = rtf::read_counted(&mut d2, &mut s2, &mut SliceSource::new(&out.0)).unwrap();
		prop_assert_eq!(refused.count, 0);
		prop_assert_eq!(text_of(&s2, &d2), whole);
	}

	#[test]
	fn text_keeps_every_character_in_utf8_and_utf16((paras, bold) in doc_text()) {
		let (s, d, whole) = make(&paras, &bold);
		for enc in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be] {
			let mut out = VecSink(Vec::new());
			let lost = text::write_as(&d, &s, &mut out, enc).unwrap();
			prop_assert_eq!(lost, 0);
			let mut s2 = HostStore::new();
			let mut d2 = Doc::new();
			let report = text::read_file(&mut d2, &mut s2, &mut SliceSource::new(&out.0), Encoding::Windows).unwrap();
			prop_assert_eq!(text_of(&s2, &d2), whole.clone(), "{:?}", enc);
			prop_assert!(!report.invalid_utf8);
			if enc != Encoding::Utf8 {
				prop_assert_eq!(report.encoding, enc);
			}
		}
	}

	#[test]
	fn a_single_byte_save_loses_what_it_lacks_and_says_how_many((paras, bold) in doc_text()) {
		let (s, d, whole) = make(&paras, &bold);
		let mut out = VecSink(Vec::new());
		let lost = text::write_as(&d, &s, &mut out, Encoding::Windows).unwrap() as usize;
		prop_assert_eq!(lost, lacking_1252(&whole));
		let mut out437 = VecSink(Vec::new());
		let lost437 = text::write_as(&d, &s, &mut out437, Encoding::Dos).unwrap() as usize;
		let want437 = whole
			.chars()
			.filter(|&c| !c.is_ascii() && cp437::from_unicode(c).is_none())
			.count();
		prop_assert_eq!(lost437, want437);
		// One byte a character, a paragraph mark as CR LF.
		let chars = whole.chars().count();
		let marks = whole.matches('\r').count();
		prop_assert_eq!(out.0.len(), chars + marks);
	}

	#[test]
	fn a_damaged_qld_is_refused_or_read_and_never_panics(
		(paras, bold) in doc_text(),
		cuts in prop::collection::vec((any::<usize>(), any::<u8>()), 1..6),
	) {
		let (s, d, _) = make(&paras, &bold);
		let mut out = VecSink(Vec::new());
		qld::write(&d, &s, &mut out).unwrap();
		let mut bytes = out.0;
		for (at, v) in cuts {
			let i = at % bytes.len();
			bytes[i] = v;
		}
		let mut s2 = HostStore::new();
		let mut d2 = Doc::new();
		if qld::read_report(&mut d2, &mut s2, &mut SliceSource::new(&bytes)).is_ok() {
			// Whatever came of it, the story is valid UTF-8 that ends with a paragraph mark.
			let whole = text_of(&s2, &d2);
			prop_assert!(whole.ends_with('\r'));
		}
	}

	#[test]
	fn any_bytes_read_as_a_text_file_without_panicking(bytes in prop::collection::vec(any::<u8>(), 0..2000)) {
		let mut s = HostStore::new();
		let mut d = Doc::new();
		text::read_file(&mut d, &mut s, &mut SliceSource::new(&bytes), Encoding::Dos).unwrap();
		let whole = text_of(&s, &d);
		prop_assert!(whole.ends_with('\r'));
	}
}

#[test]
fn a_long_story_of_one_script_reads_back_and_stays_in_a_few_pieces() {
	// Forty thousand Cyrillic letters in words: one run a word, each replaced in place (the pieces merge when the formats are one).
	let word = "Привет ";
	let whole: String = word.repeat(6000) + "\r";
	let (s, d, _) = make(&[whole[..whole.len() - 1].to_string()], &[]);
	let mut out = VecSink(Vec::new());
	qld::write(&d, &s, &mut out).unwrap();
	let mut s2 = HostStore::new();
	let mut d2 = Doc::new();
	qld::read(&mut d2, &mut s2, &mut SliceSource::new(&out.0)).unwrap();
	assert_eq!(text_of(&s2, &d2), whole);
	assert!(
		d2.body.piece_count() < 20_000,
		"{} pieces",
		d2.body.piece_count()
	);
}

#[test]
fn a_one_point_oh_file_with_a_question_mark_of_its_own_keeps_it() {
	// A real `?` is a character Windows-1252 has: no `UNIC` run covers it.
	let (s, d, whole) = make(&["what? Привет?".to_string()], &[]);
	let mut out = VecSink(Vec::new());
	qld::write(&d, &s, &mut out).unwrap();
	let mut s2 = HostStore::new();
	let mut d2 = Doc::new();
	qld::read(&mut d2, &mut s2, &mut SliceSource::new(&out.0)).unwrap();
	assert_eq!(text_of(&s2, &d2), whole);
}

/// Every byte from 0x80 to 0xFF, read as text in each code page: a valid four-byte character first makes the reader try UTF-8, and a
/// byte that is not UTF-8 then sends it back over those four bytes as characters of the page, up to three bytes of UTF-8 each.
#[test]
fn every_high_byte_reads_as_its_character_in_each_code_page() {
	for page in [Encoding::Windows, Encoding::Dos] {
		let ch = |b: u8| -> char {
			if b < 0x80 {
				char::from(b)
			} else if page == Encoding::Dos {
				cp437::to_char(b)
			} else {
				cp1252::to_char(b)
			}
		};
		for b in 0x80..=0xFFu8 {
			for head in [&b""[..], "😀".as_bytes(), "é".as_bytes()] {
				let mut bytes = head.to_vec();
				bytes.extend_from_slice(&[b, 0xFF]);
				let mut s = HostStore::new();
				let mut d = Doc::new();
				text::read_file(&mut d, &mut s, &mut SliceSource::new(&bytes), page).unwrap();
				// `FE FF` is a UTF-16 byte order mark, and valid UTF-8 is UTF-8: neither is read in the page.
				if std::str::from_utf8(&bytes).is_ok() || bytes.starts_with(&[0xFE, 0xFF]) {
					continue;
				}
				let mut want: String = bytes.iter().map(|&x| ch(x)).collect();
				want.push('\r');
				assert_eq!(
					text_of(&s, &d),
					want,
					"byte {b:#04x} after {head:?} in {page:?}"
				);
			}
		}
	}
}

#[test]
fn the_smallest_failing_input_reads() {
	// A valid four-byte character, then a byte that makes the file not UTF-8: the four bytes become four characters of the code
	// page, nine bytes of UTF-8 in both (`ð Ÿ ˜ €`, and `≡ ƒ ÿ Ç`), which an eight-byte buffer could not hold.
	let bytes = [0xF0, 0x9F, 0x98, 0x80, 0xFF];
	for (page, want) in [
		(Encoding::Windows, "ðŸ˜€ÿ\r"),
		(Encoding::Dos, "≡ƒÿÇ\u{a0}\r"),
	] {
		let mut s = HostStore::new();
		let mut d = Doc::new();
		text::read_file(&mut d, &mut s, &mut SliceSource::new(&bytes), page).unwrap();
		assert_eq!(text_of(&s, &d), want, "{page:?}");
	}
}
