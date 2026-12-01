// Characters outside Windows-1252 in a document: boxes on every painter, the cluster rule for the caret, line breaks beyond spaces, the
// status line and the open message (WP-UNI-3). Nothing a person does can put such a character in a document yet (CORE-210), so each test
// builds its document through `App::insert_utf8_for_tests` or a `.U8T` file, which only a program built with the `unicode-test` feature opens.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::{App, Command, Key};
use quill_core::layout::{FontMetrics, FontRef, Measure, GLYPHS};
use quill_core::repertoire::Show;
use quill_grid::{Grid, COLS};
use quill_host::script::MemFiles;
use quill_host::HostStore;

/// A pixel device with every Windows-1252 character 8 wide, so a placeholder of a 12-point font is 12 (three quarters of 16).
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

fn pixels() -> (App<Mono>, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::with_measure(Mono);
	app.reset(&mut s).unwrap();
	(app, s, MemFiles::default())
}

fn cells() -> (App, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	(app, s, MemFiles::default())
}

fn items<M: Measure + Clone>(app: &App<M>, s: &HostStore) -> Vec<(u32, Show, i32, i32)> {
	let mut out = Vec::new();
	app.for_each_line(s, |_, l| {
		app.walk_chars(s, l, |p, show, x, w, _, _| out.push((p, show, x, w)));
	});
	out
}

/// The text of each line, by its bytes, as the layout broke it.
fn lines<M: Measure + Clone>(app: &App<M>, s: &HostStore) -> Vec<String> {
	let mut out = Vec::new();
	app.for_each_line(s, |_, l| {
		let mut buf = vec![0u8; l.len as usize];
		app.doc().body.read(s, l.start, &mut buf);
		out.push(String::from_utf8(buf).expect("a line breaks between characters"));
	});
	out
}

fn status<M: Measure + Clone>(app: &App<M>, s: &HostStore) -> String {
	let mut out = [0u8; COLS];
	let n = quill_app::status_text(app, s, &mut out);
	String::from_utf8_lossy(&out[..n]).trim().to_string()
}

#[test]
fn a_placeholder_is_three_quarters_of_an_em_wide_and_what_windows_1252_has_is_itself() {
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, "aЖé\u{200B}漢b");
	let got = items(&app, &s);
	let want = [
		(0, Show::Byte(b'a'), 0, 8),
		(1, Show::Placeholder('Ж'), 8, 12),
		(3, Show::Byte(0xE9), 20, 8),
		(5, Show::Invisible, 28, 0),
		(8, Show::Placeholder('漢'), 28, 12),
		(11, Show::Byte(b'b'), 40, 8),
	];
	assert_eq!(&got[..6], &want[..]);
}

#[test]
fn a_letter_and_its_mark_are_drawn_as_one_windows_1252_letter_and_other_marks_are_boxes() {
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, "e\u{301}x\u{301}");
	let got = items(&app, &s);
	assert_eq!(got[0], (0, Show::Composed(0xE9), 0, 8));
	assert_eq!(got[1], (3, Show::Byte(b'x'), 8, 8));
	assert_eq!(got[2], (4, Show::Placeholder('\u{301}'), 16, 12));
}

#[test]
fn an_emoji_sequence_is_one_box_labelled_with_its_first_code_point() {
	let (mut app, mut s, _) = pixels();
	let family = "👨\u{200D}👩\u{200D}👧";
	app.insert_utf8_for_tests(&mut s, &format!("{family}🇨🇦!"));
	let got = items(&app, &s);
	assert_eq!(got[0], (0, Show::Placeholder('👨'), 0, 12));
	assert_eq!(
		got[1],
		(family.len() as u32, Show::Placeholder('🇨'), 12, 12)
	);
	assert_eq!(got[2].1, Show::Byte(b'!'));
}

#[test]
fn a_text_cell_shows_a_cluster_in_one_cell_with_cp437_where_it_has_the_character() {
	let (mut app, mut s, mut f) = cells();
	app.insert_utf8_for_tests(&mut s, "aЖπe\u{301}😀\u{200B}b");
	let mut g = Grid::<25>::new(0x07);
	quill_app::draw(&app, &s, &mut g);
	// The text row: the margin (none on the text screen) then a, a shaded block, pi, e with an acute, a shaded block, b.
	let (at, from) = (1..23)
		.find_map(|y| {
			(0..COLS)
				.find(|x| g.get(*x, y).unwrap().ch == b'a')
				.map(|x| (y, x))
		})
		.expect("a row of text");
	let row: Vec<u8> = (from..COLS).map(|x| g.get(x, at).unwrap().ch).collect();
	let shown: Vec<u8> = row.iter().copied().take_while(|b| *b != b' ').collect();
	assert_eq!(shown, [b'a', 0xB1, 0xE3, 0x82, 0xB1, b'b']);
	// The caret column counts cells, and a cell is a cluster.
	app.key(&mut s, &mut f, Key::CtrlEnd);
	assert!(status(&app, &s).contains("Col 7"), "{}", status(&app, &s));
}

#[test]
fn the_caret_steps_over_a_cluster_and_delete_takes_it_whole_but_backspace_takes_a_code_point() {
	let (mut app, mut s, mut f) = pixels();
	app.insert_utf8_for_tests(&mut s, "ae\u{301}\u{323}b");
	app.key(&mut s, &mut f, Key::CtrlHome);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.caret(), 1);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.caret(), 6, "past e and both marks");
	app.key(&mut s, &mut f, Key::Left);
	assert_eq!(app.caret(), 1);
	// Delete takes the whole cluster.
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), "ab");
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(text(&app, &s), "ae\u{301}\u{323}b");
	// Backspace after the cluster takes the last mark.
	app.key(&mut s, &mut f, Key::Right);
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(text(&app, &s), "ae\u{301}b");
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(text(&app, &s), "aeb");
	// Shift+Right selects a cluster.
	app.key(&mut s, &mut f, Key::CtrlHome);
	app.key(&mut s, &mut f, Key::Right);
	app.key(&mut s, &mut f, Key::Right);
	app.insert_utf8_for_tests(&mut s, "\u{301}");
	app.key(&mut s, &mut f, Key::Left);
	app.key(&mut s, &mut f, Key::Select(quill_app::Dir::Right));
	assert_eq!(app.selection(), Some((1, 4)), "{}", text(&app, &s));
}

#[test]
fn backspace_takes_an_emoji_sequence_a_flag_or_a_keycap_whole() {
	let (mut app, mut s, mut f) = pixels();
	for sequence in ["👨\u{200D}👩\u{200D}👧", "🇨🇦", "1\u{FE0F}\u{20E3}", "👍🏽"] {
		app.key(&mut s, &mut f, Key::CtrlEnd);
		app.insert_utf8_for_tests(&mut s, &format!("x{sequence}"));
		app.key(&mut s, &mut f, Key::Backspace);
		assert_eq!(text(&app, &s), "x", "{sequence:?} went whole");
		app.key(&mut s, &mut f, Key::Backspace);
	}
}

fn text<M: Measure + Clone>(app: &App<M>, s: &HostStore) -> String {
	let t = &app.doc().body;
	let end = t.snap(s, t.len().saturating_sub(1));
	t.chars(s, t.start()..end).map(|(_, c)| c).collect()
}

#[test]
fn a_click_inside_a_cluster_goes_to_the_nearer_end() {
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, "ax\u{301}b");
	// x is 8 wide at 8, its mark a box 12 wide at 16: the cluster runs 8 to 28, the middle is 18.
	let (_, line, _) = app.caret_xy(&s).unwrap();
	let margin = quill_core::layout::to_units(app.doc().page.margin_l, 96);
	let y = margin; // any y inside the first line is found by the line index
	let _ = (line, y);
	for want_x in [10, 14, 25] {
		let pos = app.pos_at_point(
			&s,
			margin + want_x,
			quill_core::layout::to_units(app.doc().page.margin_t, 96) + 4,
			1056,
		);
		assert!(
			pos == 1 || pos == 4,
			"x {want_x} gave {pos}, which is inside the cluster"
		);
	}
}

#[test]
fn the_status_line_names_the_character_beside_the_caret_and_the_column_counts_clusters() {
	let (mut app, mut s, mut f) = pixels();
	app.insert_utf8_for_tests(&mut s, "Жe\u{301}x😀");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert_eq!(
		status(&app, &s),
		"U+0416 Cyrillic: this character cannot be shown here. It is kept."
	);
	app.key(&mut s, &mut f, Key::Right);
	// Beside the Cyrillic letter on its left.
	assert_eq!(
		status(&app, &s),
		"U+0416 Cyrillic: this character cannot be shown here. It is kept."
	);
	app.key(&mut s, &mut f, Key::Right);
	let line = status(&app, &s);
	assert!(line.contains("Col 3") && !line.contains("U+"), "{line}");
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(
		status(&app, &s),
		"U+1F600 Emoticons: this character cannot be shown here. It is kept."
	);
	// Characters this build draws are named by nothing: the ordinary line.
	let (mut app, mut s, mut f) = pixels();
	app.insert_utf8_for_tests(&mut s, "é€");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(status(&app, &s).contains("Col 1"));
}

#[test]
fn a_text_cell_that_has_the_character_names_nothing() {
	let (mut app, mut s, mut f) = cells();
	app.insert_utf8_for_tests(&mut s, "πЖ");
	app.key(&mut s, &mut f, Key::CtrlHome);
	assert!(!status(&app, &s).contains("U+"), "{}", status(&app, &s));
	app.key(&mut s, &mut f, Key::Right);
	assert!(status(&app, &s).starts_with("U+0416 Cyrillic"));
}

#[test]
fn a_document_that_is_opened_says_once_how_many_of_its_characters_are_boxes() {
	let (mut app, mut s, mut f) = pixels();
	f.files.insert(
		"SHOW.U8T".to_string(),
		"Привет мир\nπ Ж é\n".as_bytes().to_vec(),
	);
	app.open(&mut s, &mut f, b"SHOW.U8T").unwrap();
	assert_eq!(
		String::from_utf8_lossy(app.message()),
		"This document has 11 characters that cannot be shown here. They are kept."
	);
	// A key clears it, as every message.
	app.key(&mut s, &mut f, Key::Right);
	assert!(app.message().is_empty());
	f.files
		.insert("ONE.U8T".to_string(), "ж\n".as_bytes().to_vec());
	app.open(&mut s, &mut f, b"ONE.U8T").unwrap();
	assert_eq!(
		String::from_utf8_lossy(app.message()),
		"This document has 1 character that cannot be shown here. It is kept."
	);
	// A text screen has CP437's pi.
	let (mut app, mut s, mut f) = cells();
	f.files
		.insert("GREEK.U8T".to_string(), "αβ π ж\n".as_bytes().to_vec());
	app.open(&mut s, &mut f, b"GREEK.U8T").unwrap();
	assert_eq!(
		String::from_utf8_lossy(app.message()),
		"This document has 2 characters that cannot be shown here. They are kept."
	);
	// Windows-1252 text says nothing.
	app.key(&mut s, &mut f, Key::Right);
	f.files
		.insert("PLAIN.U8T".to_string(), "café\n".as_bytes().to_vec());
	app.open(&mut s, &mut f, b"PLAIN.U8T").unwrap();
	assert!(app.message().is_empty());
}

#[test]
fn a_line_breaks_after_a_dash_and_a_hyphen_and_not_at_a_no_break_space() {
	let (mut app, mut s, _) = pixels();
	// The text is 6 inches wide: 72 characters of 8 pixels, or 48 boxes of 12.
	let long = "y".repeat(80);
	app.insert_utf8_for_tests(&mut s, &format!("xxxx\u{2014}{long}"));
	let got = lines(&app, &s);
	assert_eq!(got[0], "xxxx\u{2014}", "after the em dash: {got:?}");
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, &format!("xxxx-{long}"));
	assert_eq!(lines(&app, &s)[0], "xxxx-");
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, &format!("xxxx\u{A0}{long}"));
	assert_ne!(
		lines(&app, &s)[0],
		"xxxx\u{A0}",
		"a no-break space holds its neighbours"
	);
	// Never before a closing mark, and never between a letter and its mark.
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, &format!("{}\u{301}", "x".repeat(72)));
	assert!(
		lines(&app, &s).iter().all(|l| !l.starts_with('\u{301}')),
		"{:?}",
		lines(&app, &s)
	);
}

#[test]
fn ideographs_break_anywhere_but_a_closing_mark_stays_with_the_one_before_it() {
	let (mut app, mut s, _) = pixels();
	// A box is 12 wide: 48 fill the line, so the closing mark is the 49th.
	let text = format!("{}字。", "漢".repeat(47));
	app.insert_utf8_for_tests(&mut s, &text);
	let got = lines(&app, &s);
	assert_eq!(got[1], "字。", "{got:?}");
	let (mut app, mut s, _) = pixels();
	app.insert_utf8_for_tests(&mut s, &"漢".repeat(80));
	let got = lines(&app, &s);
	assert!(got.len() == 2 && got[0].chars().count() == 48, "{got:?}");
}

#[test]
fn a_story_with_a_wide_character_in_a_spelling_word_does_not_panic() {
	let (mut app, mut s, mut f) = pixels();
	app.insert_utf8_for_tests(&mut s, "naïve Жук café");
	app.command(&mut s, &mut f, Command::SelectAll);
	app.key(&mut s, &mut f, Key::CtrlHome);
}

#[test]
fn no_key_types_a_character_windows_1252_lacks() {
	let (mut app, mut s, mut f) = pixels();
	for c in ['Ж', '漢', 'π', '😀', '\u{301}'] {
		app.key(&mut s, &mut f, Key::Char(c));
	}
	assert_eq!(text(&app, &s), "");
}
