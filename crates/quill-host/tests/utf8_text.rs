// The story holds UTF-8 (CORE-103) while every door still narrows to Windows-1252: editing, Find and Replace, spelling, the file formats
// and layout over text with two- and three-byte characters, checked against what the same keys give one byte a character.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::{App, Command, FindAction, Key};
use quill_core::doc::{Doc, StoryKind};
use quill_core::layout::{FontMetrics, FontRef, Measure, GLYPHS};
use quill_core::repertoire::Show;
use quill_formats::io::SliceSource;
use quill_host::docs::VecSink;
use quill_host::script::MemFiles;
use quill_host::HostStore;

fn setup() -> (App, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	(app, s, MemFiles::default())
}

fn type_chars(app: &mut App, s: &mut HostStore, f: &mut MemFiles, text: &str) {
	for c in text.chars() {
		match c {
			'\n' => app.key(s, f, Key::Enter),
			c => app.key(s, f, Key::Char(c)),
		}
	}
}

/// The story as text, the last paragraph mark left out.
fn text(app: &App, s: &HostStore) -> String {
	let t = &app.doc().body;
	let end = t.snap(s, t.len().saturating_sub(1));
	t.chars(s, t.start()..end).map(|(_, c)| c).collect()
}

/// Every offset the caret takes while it walks right from the start, and the story's bytes.
fn stops(app: &mut App, s: &mut HostStore, f: &mut MemFiles) -> Vec<u32> {
	app.key(s, f, Key::CtrlHome);
	let mut out = vec![app.caret()];
	loop {
		let before = app.caret();
		app.key(s, f, Key::Right);
		if app.caret() == before {
			return out;
		}
		out.push(app.caret());
	}
}

const WORDS: &str = "café “quoted” €5 naïve";

#[test]
fn typed_characters_are_stored_as_utf8_and_the_caret_moves_by_character() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, WORDS);
	assert_eq!(text(&app, &s), WORDS);
	// The story holds the UTF-8 of what was typed, and a paragraph mark.
	assert_eq!(app.doc().body.len() as usize, WORDS.len() + 1);
	assert_eq!(app.caret() as usize, WORDS.len());
	let at = stops(&mut app, &mut s, &mut f);
	let want: Vec<u32> = WORDS
		.char_indices()
		.map(|(i, _)| i as u32)
		.chain([WORDS.len() as u32])
		.collect();
	assert_eq!(
		at, want,
		"Right visits every character start and nothing else"
	);
	// Left walks the same way back.
	let mut back = vec![app.caret()];
	loop {
		let before = app.caret();
		app.key(&mut s, &mut f, Key::Left);
		if app.caret() == before {
			break;
		}
		back.push(app.caret());
	}
	back.reverse();
	assert_eq!(back, want);
}

#[test]
fn backspace_delete_and_overtype_take_one_character() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "a€é“b");
	app.key(&mut s, &mut f, Key::Left);
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(text(&app, &s), "a€éb", "the three-byte quote went");
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(text(&app, &s), "a€b");
	app.key(&mut s, &mut f, Key::Left);
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), "ab", "Delete took the euro sign");
	assert_eq!(app.caret(), 1);
	// Overtype replaces the character after the caret, whatever its length.
	app.key(&mut s, &mut f, Key::Left);
	type_chars(&mut app, &mut s, &mut f, "é");
	app.key(&mut s, &mut f, Key::Left);
	app.key(&mut s, &mut f, Key::Insert);
	type_chars(&mut app, &mut s, &mut f, "€");
	assert_eq!(
		text(&app, &s),
		"€ab",
		"the two-byte é was overtyped by three bytes"
	);
	app.key(&mut s, &mut f, Key::Left);
	type_chars(&mut app, &mut s, &mut f, "x");
	assert_eq!(
		text(&app, &s),
		"xab",
		"the three-byte € was overtyped by one byte"
	);
	// Undo gives the characters back whole.
	app.key(&mut s, &mut f, Key::Insert);
	app.command(&mut s, &mut f, Command::Undo);
	assert!(text(&app, &s).is_char_boundary(0));
	assert!(std::str::from_utf8(&collect(&app, &s)).is_ok());
}

fn collect(app: &App, s: &HostStore) -> Vec<u8> {
	let mut b = vec![0u8; app.doc().body.len() as usize];
	let n = app.doc().body.read(s, 0, &mut b);
	b.truncate(n);
	b
}

#[test]
fn selecting_and_deleting_across_accents() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "éé €€ ab");
	app.key(&mut s, &mut f, Key::CtrlHome);
	let (lo, hi) = app.word_range(&s, 0);
	assert_eq!(
		(lo, hi),
		(0, 5),
		"the double click takes the word and the space after it"
	);
	app.select_range(&s, lo, hi);
	assert_eq!(app.selection(), Some((0, 5)));
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), "€€ ab");
	let (lo, hi) = app.word_range(&s, 3);
	assert_eq!(
		(lo, hi),
		(0, 7),
		"a word of three-byte characters is one word"
	);
}

#[test]
fn the_column_counts_characters_not_bytes() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "€€€");
	assert_eq!(app.caret(), 9);
	assert_eq!(app.caret_column(&s), 4);
}

#[test]
fn find_and_replace_match_accents_and_replace_with_longer_or_shorter_text() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "café au lait, café noir, cafe");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(app.find_text(
		&mut s,
		"café".as_bytes_1252(),
		b"",
		false,
		false,
		FindAction::Next
	));
	assert_eq!(
		app.selection(),
		Some((0, 5)),
		"the match is five bytes of four characters"
	);
	assert!(app.find_text(
		&mut s,
		"café".as_bytes_1252(),
		b"",
		false,
		false,
		FindAction::Next
	));
	assert_eq!(app.selection(), Some((15, 20)));
	// Replace All, with the euro sign (three bytes) in the replacement.
	assert!(app.find_text(
		&mut s,
		"café".as_bytes_1252(),
		"€".as_bytes_1252(),
		false,
		false,
		FindAction::ReplaceAll
	));
	assert_eq!(text(&app, &s), "€ au lait, € noir, cafe");
	// The same, one at a time, with Replace.
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(text(&app, &s), "café au lait, café noir, cafe");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(app.find_text(
		&mut s,
		"café".as_bytes_1252(),
		b"x",
		false,
		false,
		FindAction::Next
	));
	assert!(app.find_text(
		&mut s,
		"café".as_bytes_1252(),
		b"x",
		false,
		false,
		FindAction::Replace
	));
	assert_eq!(text(&app, &s), "x au lait, café noir, cafe");
	assert_eq!(
		app.selection(),
		Some((11, 16)),
		"Replace moved on to the next match"
	);
	// The word rule looks at whole characters: an accented letter is not an ASCII one, as when it was one byte.
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(app.find_text(&mut s, b"caf", b"", false, true, FindAction::Next));
	assert_eq!(app.selection(), Some((11, 14)));
	// Undo of a Replace All is one step and leaves valid text.
	app.find_text(
		&mut s,
		b"a",
		"ée".as_bytes_1252(),
		false,
		false,
		FindAction::ReplaceAll,
	);
	assert!(std::str::from_utf8(&collect(&app, &s)).is_ok());
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(text(&app, &s), "x au lait, café noir, cafe");
}

trait As1252 {
	fn as_bytes_1252(&self) -> &'static [u8];
}

impl As1252 for &str {
	/// The Windows-1252 bytes of a short test string, leaked so the helper can hand out a `&'static`.
	fn as_bytes_1252(&self) -> &'static [u8] {
		let bytes: Vec<u8> = self
			.chars()
			.map(|c| quill_text::cp1252::from_char(c).unwrap())
			.collect();
		Box::leak(bytes.into_boxed_slice())
	}
}

#[test]
fn qld_round_trips_with_the_file_counting_characters() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "café “quoted”\nnaïve €5");
	// Bold from the 'é' to the closing quote.
	app.select_range(&s, 3, 17);
	app.command(&mut s, &mut f, Command::Bold);
	let mut out = VecSink(Vec::new());
	quill_formats::qld::write(app.doc(), &s, &mut out).unwrap();
	let file = out.0;
	// The file holds one byte a character: the STHD count and the TEXT chunk are in Windows-1252.
	let text_at = file.windows(4).position(|w| w == b"TEXT").unwrap();
	let size = u32::from_le_bytes(file[text_at + 4..text_at + 8].try_into().unwrap()) as usize;
	let want: Vec<u8> = "café “quoted”\rnaïve €5\r"
		.chars()
		.map(|c| quill_text::cp1252::from_char(c).unwrap())
		.collect();
	assert_eq!(size, want.len());
	assert_eq!(&file[text_at + 8..text_at + 8 + size], &want[..]);
	// Reading it back gives the same story, the same runs, and the same file again.
	let mut s2 = HostStore::new();
	let mut d = Doc::new();
	quill_formats::qld::read(&mut d, &mut s2, &mut SliceSource::new(&file)).unwrap();
	let mut again = VecSink(Vec::new());
	quill_formats::qld::write(&d, &s2, &mut again).unwrap();
	assert_eq!(again.0, file);
	assert_eq!(d.body.len(), app.doc().body.len());
	// The character formats sit on the same characters, whatever the runs are called.
	let look = |t: &quill_core::doc::StoryText, st: &HostStore| {
		t.chars(st, t.start()..t.end())
			.map(|(p, _)| (p.raw(), t.cfmt_at(st, p.raw())))
			.collect::<Vec<_>>()
	};
	assert_eq!(look(&d.body, &s2).len(), look(&app.doc().body, &s).len());
	let bold = |t: &quill_core::doc::StoryText, st: &HostStore, doc: &Doc| {
		look(t, st)
			.iter()
			.map(|(_, c)| c.and_then(|c| doc.cfmts.get(st, c)).map_or(0, |c| c.flags))
			.collect::<Vec<_>>()
	};
	assert_eq!(bold(&d.body, &s2, &d), bold(&app.doc().body, &s, app.doc()));
}

#[test]
fn rtf_and_text_files_round_trip_through_utf8_storage() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "café “quoted” €5\nnaïve");
	let mut rtf = VecSink(Vec::new());
	quill_formats::rtf::write(app.doc(), &s, &mut rtf).unwrap();
	let mut s2 = HostStore::new();
	let mut d = Doc::new();
	quill_formats::rtf::read(&mut d, &mut s2, &mut SliceSource::new(&rtf.0)).unwrap();
	assert_eq!(d.body.len(), app.doc().body.len());
	let mut back = VecSink(Vec::new());
	quill_formats::rtf::write(&d, &s2, &mut back).unwrap();
	assert_eq!(back.0, rtf.0);
	// Plain text is written in Windows-1252, one byte a character, and read back to the same story.
	let mut txt = VecSink(Vec::new());
	quill_formats::text::write(app.doc(), &s, &mut txt).unwrap();
	let want: Vec<u8> = "café “quoted” €5\r\nnaïve\r\n"
		.chars()
		.map(|c| quill_text::cp1252::from_char(c).unwrap())
		.collect();
	assert_eq!(txt.0, want);
	let mut s3 = HostStore::new();
	let mut d3 = Doc::new();
	quill_formats::text::read(&mut d3, &mut s3, &mut SliceSource::new(&txt.0)).unwrap();
	assert_eq!(d3.body.len(), app.doc().body.len());
	assert_eq!(d3.story(StoryKind::Body).len(), d3.body.len());
}

/// Every character the same width, so documents of different characters lay out alike.
#[derive(Clone, Copy)]
struct Mono;

impl Measure for Mono {
	fn resolution(&self) -> (u16, u16) {
		(96, 96)
	}
	fn metrics(&mut self, _: &FontRef) -> FontMetrics {
		FontMetrics {
			ascent: 12,
			descent: 3,
			leading: 0,
		}
	}
	fn widths(&mut self, _: &FontRef, out: &mut [u16; GLYPHS]) {
		out.fill(8);
	}
}

#[test]
fn layout_counts_a_character_once_whatever_its_bytes() {
	// "é" is two bytes and "€" three, and each is one glyph of Windows-1252 to layout and the painters; with every glyph the same width
	// the two documents have the same lines, which the dump (it counts characters) shows before the bar.
	let dump = |text: &str| {
		let (mut app, mut s, mut f) = setup();
		type_chars(&mut app, &mut s, &mut f, text);
		quill_host::render::text_dump(app.doc(), &s, &mut Mono, "t", StoryKind::Body)
	};
	let words = |w: &str| vec![w; 40].join(" ");
	let plain = dump(&format!("{}\nee", words("eee")));
	let mixed = dump(&format!("{}\néé", words("é€é")));
	let heads = |d: &str| {
		d.lines()
			.map(|l| l.split(" | ").next().unwrap_or("").to_string())
			.collect::<Vec<_>>()
	};
	assert_eq!(heads(&plain), heads(&mixed));
	assert!(plain.lines().count() > 4, "the text wraps");
}

#[test]
fn walking_a_line_hands_the_painters_one_byte_of_windows_1252_a_character() {
	let (mut app, mut s, mut f) = setup();
	type_chars(&mut app, &mut s, &mut f, "a€é“b");
	let (_, line, _) = app.caret_xy(&s).unwrap();
	let mut seen = Vec::new();
	app.walk_chars(&s, &line, |p, c, _, _, _, _| seen.push((p, c)));
	assert_eq!(
		seen,
		[
			(0, Show::Byte(b'a')),
			(1, Show::Byte(0x80)),
			(4, Show::Byte(0xE9)),
			(6, Show::Byte(0x93)),
			(9, Show::Byte(b'b'))
		]
	);
}

const DICT: &[u8] = include_bytes!("../../../tests/docs/en_ca.dic");

fn spelling_setup() -> (App, HostStore, MemFiles) {
	let (mut app, mut s, mut f) = setup();
	f.files.insert("EN_CA.DIC".to_string(), DICT.to_vec());
	app.set_spell_live_default(true);
	app.reset(&mut s).unwrap();
	let _ = &mut f;
	(app, s, f)
}

fn settle(app: &mut App, s: &mut HostStore, f: &mut MemFiles) {
	let len = app.doc().body.len();
	app.spell_set_view(0, len);
	assert!(app.spell_live_ready(s, f));
	for _ in 0..10_000 {
		if !app.spell_idle(s, 4) {
			return;
		}
	}
	panic!("the scanner never finished");
}

#[test]
fn spelling_marks_whole_accented_words_and_replaces_with_accents() {
	let (mut app, mut s, mut f) = spelling_setup();
	type_chars(&mut app, &mut s, &mut f, "The qüick fox ");
	settle(&mut app, &mut s, &mut f);
	let marks: Vec<(u32, u32)> = app.spell_marks(&s, 0, u32::MAX).collect();
	assert_eq!(
		marks,
		vec![(4, 10)],
		"the mark is six bytes of five characters"
	);
	let t = &app.doc().body;
	assert!(marks
		.iter()
		.all(|(lo, hi)| t.check(&s, *lo).is_some() && t.check(&s, *hi).is_some()));
	let mut word = [0u8; 32];
	let n = app.spell_word_at(&s, 5, &mut word);
	assert_eq!(&word[..n], b"q\xFCick", "the word is read as Windows-1252");
	// A replacement with an accent and the euro sign is stored as UTF-8 and the mark and the caret follow.
	assert!(app.spell_replace_at(&mut s, 5, b"qu\xE9\x80"));
	assert_eq!(text(&app, &s), "The qué€ fox ");
	assert_eq!(app.caret() as usize, "The qué€ fox ".len());
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(text(&app, &s), "The qüick fox ");
	settle(&mut app, &mut s, &mut f);
	assert_eq!(
		app.spell_marks(&s, 0, u32::MAX).collect::<Vec<_>>(),
		vec![(4, 10)]
	);
}

#[test]
fn the_spelling_check_walks_accented_words_and_changes_them() {
	let (mut app, mut s, mut f) = spelling_setup();
	type_chars(&mut app, &mut s, &mut f, "A qüick qüick fox");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(app.spell_begin(&mut s, &mut f));
	assert_eq!(app.selection(), Some((2, 8)));
	assert_eq!(app.spell_word(), b"q\xFCick");
	// Change All replaces both and finds nothing more.
	assert!(!app.spell_change(&mut s, b"quick", true));
	assert_eq!(text(&app, &s), "A quick quick fox");
}
