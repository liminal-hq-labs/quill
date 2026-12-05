// Deleting a code in the Reveal Codes pane: one `Delete Code` undo step that removes the formatting the code stands for and nothing else.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_app::{App, Command, Dir, Key};
use quill_core::codes::{for_each_token, Token};
use quill_core::doc::cflag;
use quill_host::script::MemFiles;
use quill_host::HostStore;

fn setup() -> (App, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	app.set_rows(23);
	app.set_codes_pane(true);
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

/// "one **two** three": the middle word bold, the caret at the start, the pane shown.
fn one_two_three() -> (App, HostStore, MemFiles) {
	let (mut app, mut s, mut f) = setup();
	type_text(&mut app, &mut s, &mut f, "one ");
	app.key(&mut s, &mut f, Key::Ctrl(b'b'));
	type_text(&mut app, &mut s, &mut f, "two");
	app.key(&mut s, &mut f, Key::Ctrl(b'b'));
	type_text(&mut app, &mut s, &mut f, " three");
	app.place_caret(&s, 0, false);
	app.command(&mut s, &mut f, Command::RevealCodes);
	(app, s, f)
}

fn flags_at(app: &App, s: &HostStore, pos: u32) -> u16 {
	let body = &app.doc().body;
	body.cfmt_at(s, pos)
		.and_then(|i| app.doc().cfmts.get(s, i))
		.map_or(0, |c| c.flags)
}

/// Every token of the body as a string: the codes and the characters, which is the document's formatting in full (the decode property).
fn tokens(app: &App, s: &HostStore) -> Vec<String> {
	let body = &app.doc().body;
	let mut out = Vec::new();
	for_each_token(
		app.doc(),
		body,
		s,
		body.start(),
		body.end(),
		|_| None,
		|t: Token| out.push(format!("{t:?}")),
	);
	out
}

fn text(app: &App, s: &HostStore) -> Vec<u8> {
	let body = &app.doc().body;
	let mut bytes = vec![0u8; body.len() as usize];
	let n = body.read(s, 0, &mut bytes);
	bytes.truncate(n);
	bytes
}

fn undo(app: &mut App, s: &mut HostStore, f: &mut MemFiles) {
	app.command(s, f, Command::Undo);
}

#[test]
fn delete_on_a_bold_on_code_takes_the_bold_off_in_one_undo_step() {
	let (mut app, mut s, mut f) = one_two_three();
	let before = tokens(&app, &s);
	// "one " is four characters: [Bold On] stands before the "t" at 4, and the caret's slot there is the code's.
	app.place_caret(&s, 4, false);
	assert_eq!(app.codes_caret(&s), (4, 0));
	assert!(flags_at(&app, &s, 4) & cflag::BOLD != 0);
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(flags_at(&app, &s, 4) & cflag::BOLD, 0, "the bold is gone");
	assert_eq!(flags_at(&app, &s, 6) & cflag::BOLD, 0, "all of the stretch");
	assert_eq!(text(&app, &s), b"one two three\r", "no character is lost");
	assert_eq!(app.caret(), 4, "the caret stays");
	assert!(tokens(&app, &s).len() < before.len(), "both codes go");
	undo(&mut app, &mut s, &mut f);
	assert_eq!(tokens(&app, &s), before, "one Undo gives it back");
	app.command(&mut s, &mut f, Command::Redo);
	assert_eq!(
		flags_at(&app, &s, 5) & cflag::BOLD,
		0,
		"Redo takes it off again"
	);
}

#[test]
fn backspace_after_a_code_deletes_that_code() {
	let (mut app, mut s, mut f) = one_two_three();
	app.place_caret(&s, 4, false);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.codes_caret(&s), (4, 1), "the caret is after [Bold On]");
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(flags_at(&app, &s, 5) & cflag::BOLD, 0);
	assert_eq!(text(&app, &s), b"one two three\r");
	assert_eq!(
		app.codes_caret(&s),
		(4, 0),
		"the caret is where the code was"
	);
}

#[test]
fn delete_on_a_bold_off_code_removes_the_same_pair() {
	let (mut app, mut s, mut f) = one_two_three();
	// "one two" is seven characters: [Bold Off] stands before the space at 7.
	app.place_caret(&s, 7, false);
	assert_eq!(app.codes_caret(&s), (7, 0));
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(flags_at(&app, &s, 5) & cflag::BOLD, 0);
	assert_eq!(text(&app, &s), b"one two three\r");
}

#[test]
fn a_character_is_deleted_as_it_always_was() {
	let (mut app, mut s, mut f) = one_two_three();
	// Past the code, the caret is before the "t": Delete takes the character.
	app.place_caret(&s, 4, false);
	app.key(&mut s, &mut f, Key::Right);
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), b"one wo three\r");
	assert!(flags_at(&app, &s, 4) & cflag::BOLD != 0, "the bold stays");
	// Backspace at slot 0 deletes the character before.
	app.place_caret(&s, 3, false);
	app.key(&mut s, &mut f, Key::Backspace);
	assert_eq!(text(&app, &s), b"on wo three\r");
}

#[test]
fn with_the_pane_hidden_delete_is_what_it_was() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 4, false);
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), b"one wo three\r");
}

#[test]
fn a_selection_is_deleted_as_text_with_the_pane_shown() {
	let (mut app, mut s, mut f) = one_two_three();
	app.place_caret(&s, 4, false);
	for _ in 0..3 {
		app.key(&mut s, &mut f, Key::Select(Dir::Right));
	}
	app.key(&mut s, &mut f, Key::Delete);
	assert_eq!(text(&app, &s), b"one  three\r");
}

#[test]
fn a_paragraph_code_and_a_page_break_are_deleted() {
	let (mut app, mut s, mut f) = setup();
	app.command(&mut s, &mut f, Command::RevealCodes);
	type_text(&mut app, &mut s, &mut f, "plain\ncentred");
	app.command(&mut s, &mut f, Command::Align(1));
	app.command(&mut s, &mut f, Command::PageBreak);
	let before = tokens(&app, &s);
	// Walk to the first code of the last paragraph and delete codes until none are left in it.
	app.place_caret(&s, 6, false);
	// The caret starts after the cluster at a paragraph's start; step back to its first code.
	for _ in 0..8 {
		if app.codes_caret(&s).1 > 0 {
			app.key(&mut s, &mut f, Key::Left);
		}
	}
	assert_eq!(app.codes_caret(&s), (6, 0));
	let count = before.len();
	app.key(&mut s, &mut f, Key::Delete);
	assert!(tokens(&app, &s).len() < count, "a code went");
	undo(&mut app, &mut s, &mut f);
	assert_eq!(tokens(&app, &s), before);
}

/// The keys that build a document: letters, a paragraph, the formats, a selection to put them on.
fn build(app: &mut App, s: &mut HostStore, f: &mut MemFiles, op: u8) {
	match op % 16 {
		0 => app.key(s, f, Key::ansi(b'a')),
		1 => app.key(s, f, Key::ansi(b'b')),
		2 => app.key(s, f, Key::ansi(b' ')),
		3 => app.key(s, f, Key::Enter),
		4 => app.command(s, f, Command::Bold),
		5 => app.command(s, f, Command::Italic),
		6 => app.command(s, f, Command::Underline),
		7 => app.command(s, f, Command::Align(1)),
		8 => app.command(s, f, Command::Align(2)),
		9 => app.command(s, f, Command::Bullets),
		10 => app.command(s, f, Command::Spacing(2)),
		11 => app.command(s, f, Command::PageBreak),
		12 => app.key(s, f, Key::Left),
		13 => app.key(s, f, Key::Select(Dir::Left)),
		14 => app.command(s, f, Command::Super),
		_ => app.command(s, f, Command::Strike),
	}
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(10_000))]

	/// Deleting any code, with Delete or with Backspace, loses no character, removes at least that code, and one Undo gives every token
	/// back; Redo repeats the deletion.
	#[test]
	fn deleting_a_code_undoes_in_one_step_and_keeps_the_text(
		ops in proptest::collection::vec(any::<u8>(), 1..40),
		walk in 0usize..60,
		backward in any::<bool>(),
	) {
		let (mut app, mut s, mut f) = setup();
		for op in &ops {
			build(&mut app, &mut s, &mut f, *op);
		}
		app.place_caret(&s, 0, false);
		app.command(&mut s, &mut f, Command::RevealCodes);
		prop_assume!(app.codes_shown());
		for _ in 0..walk {
			app.key(&mut s, &mut f, Key::Right);
		}
		let before = tokens(&app, &s);
		let bytes = text(&app, &s);
		let at = app.codes_caret(&s);
		// The token Delete names is a code when the slot is inside the cluster; Backspace names the one before the slot.
		let named = if backward { at.1.checked_sub(1) } else { Some(at.1) };
		let in_cluster = named.is_some_and(|slot| {
			quill_core::codes::token_at(app.doc(), &app.doc().body, &s, app.doc().body.snap(&s, at.0), slot, None)
				.is_some_and(|t| matches!(t, Token::Code { .. }))
		});
		let key = if backward { Key::Backspace } else { Key::Delete };
		app.key(&mut s, &mut f, key);
		let after = tokens(&app, &s);
		if in_cluster {
			prop_assert!(after != before, "deleting a code changes the document");
			prop_assert_eq!(text(&app, &s), bytes.clone(), "no character is lost");
		}
		if text(&app, &s) == bytes {
			// Nothing but formatting changed. The token count may rise: a paragraph that loses its list's indents makes the next
			// one's show.
			if after != before {
				prop_assert_eq!(app.codes_caret(&s).0, at.0, "the caret stays at its position");
				undo(&mut app, &mut s, &mut f);
				prop_assert_eq!(&tokens(&app, &s), &before, "one Undo restores every token");
				app.command(&mut s, &mut f, Command::Redo);
				prop_assert_eq!(&tokens(&app, &s), &after, "Redo repeats it");
			}
		}
	}
}
