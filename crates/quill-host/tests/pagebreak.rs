// Insert > Page Break and Ctrl+Enter: the paragraph splits at the caret and its second part starts a page.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_app::{App, Command, Key};
use quill_host::script::MemFiles;
use quill_host::HostStore;

const BREAK: u16 = 2;
const BULLET: u16 = 1;

fn setup() -> (App, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	(app, s, MemFiles::default())
}

fn type_text(app: &mut App, s: &mut HostStore, f: &mut MemFiles, text: &str) {
	for b in text.bytes() {
		match b {
			b'\n' => app.key(s, f, Key::Enter),
			_ => app.key(s, f, Key::ansi(b)),
		}
	}
}

/// The text of each paragraph and its flags.
fn paragraphs(app: &App, s: &HostStore) -> Vec<(String, u16)> {
	let body = &app.doc().body;
	let mut bytes = vec![0u8; body.len() as usize];
	let n = body.read(s, 0, &mut bytes);
	let mut out = Vec::new();
	let mut cur = String::new();
	for (i, b) in bytes[..n].iter().enumerate() {
		if *b == 0x0D {
			let flags = body
				.pfmt_at(s, i as u32)
				.and_then(|ix| app.doc().pfmts.get(s, ix))
				.map_or(0, |p| p.flags);
			out.push((std::mem::take(&mut cur), flags));
		} else {
			cur.push(char::from(*b));
		}
	}
	out
}

fn breaks(app: &App, s: &HostStore) -> usize {
	paragraphs(app, s)
		.iter()
		.filter(|p| p.1 & BREAK != 0)
		.count()
}

/// "one", "two" and "three", one to a paragraph, the caret at `caret` of the whole text (from 0).
fn three(caret: u32) -> (App, HostStore, MemFiles) {
	let (mut app, mut s, mut f) = setup();
	type_text(&mut app, &mut s, &mut f, "one\ntwo\nthree");
	app.place_caret(&s, caret, false);
	(app, s, f)
}

#[test]
fn in_the_middle_it_splits_and_the_second_part_starts_a_page() {
	let (mut app, mut s, mut f) = three(5); // "t|wo"
	assert_eq!(app.page_total(&s), 1);
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(
		paragraphs(&app, &s),
		vec![
			("one".into(), 0),
			("t".into(), 0),
			("wo".into(), BREAK),
			("three".into(), 0)
		]
	);
	assert_eq!(app.page_total(&s), 2);
	// The caret is at the start of the new page.
	assert_eq!(app.status_position(&s).0, 2);
	assert_eq!(app.caret(), 6);
}

#[test]
fn at_the_end_it_leaves_an_empty_paragraph_on_the_new_page() {
	let (mut app, mut s, mut f) = three(7); // "two|"
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(
		paragraphs(&app, &s),
		vec![
			("one".into(), 0),
			("two".into(), 0),
			("".into(), BREAK),
			("three".into(), 0)
		]
	);
	assert_eq!(app.status_position(&s).0, 2);
}

#[test]
fn at_the_start_of_a_paragraph_it_sets_the_flag_there_and_splits_nothing() {
	let (mut app, mut s, mut f) = three(4); // "|two"
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(
		paragraphs(&app, &s),
		vec![
			("one".into(), 0),
			("two".into(), BREAK),
			("three".into(), 0)
		]
	);
	assert_eq!(app.caret(), 4);
}

#[test]
fn again_at_the_start_adds_an_empty_page_and_the_caret_stays_on_the_paragraph() {
	let (mut app, mut s, mut f) = three(4);
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(app.page_total(&s), 2);
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(
		paragraphs(&app, &s),
		vec![
			("one".into(), 0),
			("".into(), BREAK),
			("two".into(), BREAK),
			("three".into(), 0)
		]
	);
	assert_eq!(app.page_total(&s), 3);
	assert_eq!(app.caret(), 5);
	assert_eq!(app.status_position(&s).0, 3);
	// A third time adds one more.
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(app.page_total(&s), 4);
}

#[test]
fn the_empty_page_is_one_undo_step_and_redo_puts_it_back() {
	let (mut app, mut s, mut f) = three(4);
	app.command(&mut s, &mut f, Command::PageBreak);
	let one_break = paragraphs(&app, &s);
	app.command(&mut s, &mut f, Command::PageBreak);
	let blank = paragraphs(&app, &s);
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(paragraphs(&app, &s), one_break);
	assert_eq!(app.page_total(&s), 2);
	app.command(&mut s, &mut f, Command::Redo);
	assert_eq!(paragraphs(&app, &s), blank);
	assert_eq!(app.page_total(&s), 3);
}

#[test]
fn the_empty_page_survives_rtf_and_qld() {
	let (mut app, mut s, mut f) = three(4);
	app.command(&mut s, &mut f, Command::PageBreak);
	app.command(&mut s, &mut f, Command::PageBreak);
	let want = paragraphs(&app, &s);
	for name in ["OUT.RTF", "OUT.QLD"] {
		assert!(app.save_as(&mut s, &mut f, name.as_bytes()));
		let (mut again, mut s2, mut f2) = setup();
		f2.files.insert(name.into(), f.files[name].clone());
		again.open(&mut s2, &mut f2, name.as_bytes()).unwrap();
		assert_eq!(paragraphs(&again, &s2), want, "{name}");
		assert_eq!(again.page_total(&s2), 3, "{name}");
	}
}

#[test]
fn the_empty_page_is_not_added_in_a_header() {
	let (mut app, mut s, mut f) = three(4);
	app.command(&mut s, &mut f, Command::PageBreak);
	app.command(&mut s, &mut f, Command::View(1));
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(paragraphs(&app, &s), vec![("".into(), 0)]);
	app.command(&mut s, &mut f, Command::View(0));
	assert_eq!(breaks(&app, &s), 1);
}

#[test]
fn the_start_of_the_document_takes_the_flag_on_the_first_paragraph() {
	let (mut app, mut s, mut f) = three(0);
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(paragraphs(&app, &s)[0], ("one".into(), BREAK));
	// A break before the first paragraph starts no page of its own.
	assert_eq!(app.page_total(&s), 1);
}

#[test]
fn one_undo_takes_a_split_back_and_one_redo_puts_it_again() {
	let (mut app, mut s, mut f) = three(5);
	let before = paragraphs(&app, &s);
	app.command(&mut s, &mut f, Command::PageBreak);
	let after = paragraphs(&app, &s);
	assert_ne!(before, after);
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(paragraphs(&app, &s), before);
	assert_eq!(app.page_total(&s), 1);
	app.command(&mut s, &mut f, Command::Redo);
	assert_eq!(paragraphs(&app, &s), after);
	assert_eq!(app.page_total(&s), 2);
}

#[test]
fn one_undo_takes_a_flag_at_the_start_back() {
	let (mut app, mut s, mut f) = three(4);
	let before = paragraphs(&app, &s);
	app.command(&mut s, &mut f, Command::PageBreak);
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(paragraphs(&app, &s), before);
	app.command(&mut s, &mut f, Command::Redo);
	assert_eq!(breaks(&app, &s), 1);
}

#[test]
fn a_selection_is_replaced_by_the_break() {
	let (mut app, mut s, mut f) = three(1);
	app.place_caret(&s, 1, false);
	app.place_caret(&s, 6, true); // "ne\ntw" selected
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(
		paragraphs(&app, &s),
		vec![("o".into(), 0), ("o".into(), BREAK), ("three".into(), 0)]
	);
	app.command(&mut s, &mut f, Command::Undo);
	assert_eq!(paragraphs(&app, &s).len(), 3);
	assert_eq!(paragraphs(&app, &s)[0].0, "one");
}

#[test]
fn inside_a_list_the_second_item_starts_the_page_and_stays_a_bullet() {
	let (mut app, mut s, mut f) = setup();
	type_text(&mut app, &mut s, &mut f, "item");
	app.command(&mut s, &mut f, Command::Bullets);
	app.place_caret(&s, 2, false);
	app.command(&mut s, &mut f, Command::PageBreak);
	let p = paragraphs(&app, &s);
	assert_eq!(p[0], ("it".into(), BULLET));
	assert_eq!(p[1], ("em".into(), BULLET | BREAK));
	assert_eq!(app.page_total(&s), 2);
}

#[test]
fn ctrl_enter_is_the_command() {
	let (mut app, mut s, mut f) = three(5);
	app.key(&mut s, &mut f, Key::CtrlEnter);
	assert_eq!(breaks(&app, &s), 1);
	assert_eq!(app.page_total(&s), 2);
}

#[test]
fn enter_after_a_break_adds_no_second_one() {
	let (mut app, mut s, mut f) = three(5);
	app.command(&mut s, &mut f, Command::PageBreak);
	app.key(&mut s, &mut f, Key::Enter);
	assert_eq!(breaks(&app, &s), 1);
}

#[test]
fn the_break_is_not_inserted_in_a_header() {
	let (mut app, mut s, mut f) = three(5);
	app.command(&mut s, &mut f, Command::View(1));
	type_text(&mut app, &mut s, &mut f, "head");
	app.command(&mut s, &mut f, Command::PageBreak);
	assert_eq!(paragraphs(&app, &s), vec![("head".into(), 0)]);
}

#[test]
fn rtf_keeps_the_break_through_a_save_and_an_open() {
	let (mut app, mut s, mut f) = three(5);
	app.command(&mut s, &mut f, Command::PageBreak);
	let want = paragraphs(&app, &s);
	assert!(app.save_as(&mut s, &mut f, b"OUT.RTF"));
	let text = String::from_utf8_lossy(&f.files["OUT.RTF"]).into_owned();
	assert!(text.contains("\\pagebb"), "{text}");
	let (mut again, mut s2, mut f2) = setup();
	f2.files
		.insert("OUT.RTF".into(), f.files["OUT.RTF"].clone());
	again.open(&mut s2, &mut f2, b"OUT.RTF").unwrap();
	assert_eq!(paragraphs(&again, &s2), want);
	assert_eq!(again.page_total(&s2), 2);
}

#[test]
fn the_qld_file_keeps_the_break() {
	let (mut app, mut s, mut f) = three(5);
	app.command(&mut s, &mut f, Command::PageBreak);
	let want = paragraphs(&app, &s);
	assert!(app.save_as(&mut s, &mut f, b"OUT.QLD"));
	let (mut again, mut s2, mut f2) = setup();
	f2.files
		.insert("OUT.QLD".into(), f.files["OUT.QLD"].clone());
	again.open(&mut s2, &mut f2, b"OUT.QLD").unwrap();
	assert_eq!(paragraphs(&again, &s2), want);
}

#[test]
fn the_page_break_item_is_first_in_insert_with_its_key() {
	let items = quill_app::menu_items(2);
	assert_eq!(items[0].command, Command::PageBreak);
	assert_eq!(items[0].label, "Page &Break");
	assert_eq!(items[0].accel, "Ctrl+Enter");
	assert_eq!(quill_app::mnemonic(items[0].label), Some(b'b'));
	assert!(!quill_app::command_tip(Command::PageBreak).is_empty());
	assert!(!quill_app::command_hint(Command::PageBreak).is_empty());
	let id = quill_app::command_id(Command::PageBreak).unwrap();
	assert_eq!(quill_app::command_for_id(id), Some(Command::PageBreak));
}

proptest! {
	#[test]
	fn a_break_then_undo_is_a_round_trip(at in 0u32..14) {
		let (mut app, mut s, mut f) = three(at);
		let before = paragraphs(&app, &s);
		app.command(&mut s, &mut f, Command::PageBreak);
		prop_assert!(breaks(&app, &s) <= 1);
		app.command(&mut s, &mut f, Command::Undo);
		prop_assert_eq!(paragraphs(&app, &s), before);
	}
}
