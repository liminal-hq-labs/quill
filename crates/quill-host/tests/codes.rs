// Reveal Codes on the text screen: the toggle, the split, stepping by token, typing at a slot, the setting and the painted pane.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::{draw, App, Command, Key, Scheme};
use quill_core::codes::{for_each_token, Token};
use quill_core::doc::cflag;
use quill_grid::Grid;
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
		app.key(s, f, Key::ansi(b));
	}
}

/// "one **two** three": the middle word bold, the caret at the start.
fn one_two_three() -> (App, HostStore, MemFiles) {
	let (mut app, mut s, mut f) = setup();
	type_text(&mut app, &mut s, &mut f, "one ");
	app.key(&mut s, &mut f, Key::Ctrl(b'b'));
	type_text(&mut app, &mut s, &mut f, "two");
	app.key(&mut s, &mut f, Key::Ctrl(b'b'));
	type_text(&mut app, &mut s, &mut f, " three");
	app.place_caret(&s, 0, false);
	(app, s, f)
}

fn flags_at(app: &App, s: &HostStore, pos: u32) -> u16 {
	let body = &app.doc().body;
	body.cfmt_at(s, pos)
		.and_then(|i| app.doc().cfmts.get(s, i))
		.map_or(0, |c| c.flags)
}

fn token_count(app: &App, s: &HostStore) -> usize {
	let body = &app.doc().body;
	let mut n = 0;
	for_each_token(
		app.doc(),
		body,
		s,
		body.start(),
		body.end(),
		|_| None,
		|_: Token| n += 1,
	);
	n
}

#[test]
fn a_shell_without_the_pane_leaves_it_alone() {
	let mut s = HostStore::new();
	let mut f = MemFiles::default();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	assert!(app.menu_mark(&s, Command::RevealCodes).disabled);
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.key(&mut s, &mut f, Key::AltF(3));
	assert!(!app.codes_shown());
	app.set_codes_pane(true);
	assert!(!app.menu_mark(&s, Command::RevealCodes).disabled);
}

#[test]
fn alt_f3_f11_and_the_command_toggle_the_pane() {
	let (mut app, mut s, mut f) = setup();
	assert!(!app.codes_shown(), "the pane starts hidden");
	assert!(!app.menu_mark(&s, Command::RevealCodes).checked);
	app.key(&mut s, &mut f, Key::AltF(3));
	assert!(app.codes_shown());
	assert!(app.menu_mark(&s, Command::RevealCodes).checked);
	app.key(&mut s, &mut f, Key::F(11));
	assert!(!app.codes_shown());
	app.command(&mut s, &mut f, Command::RevealCodes);
	assert!(app.codes_shown());
	app.key(&mut s, &mut f, Key::AltF(1));
	assert!(app.codes_shown(), "the other Alt function keys do nothing");
	app.set_codes_pane(false);
	assert!(!app.codes_shown());
}

#[test]
fn the_split_follows_the_size_and_keeps_the_page_three_rows() {
	let (mut app, _, _) = setup();
	// 30 percent of 23 rows is 7; the separator takes one and the page keeps 15.
	assert_eq!(app.codes_split(23), Some((15, 7)));
	assert_eq!(app.codes_split(48), Some((33, 14)));
	app.set_codes_size(70);
	assert_eq!(app.codes_split(23), Some((6, 16)));
	app.set_codes_size(5);
	assert_eq!(app.codes_size(), 15, "the size is at least 15 percent");
	app.set_codes_size(99);
	assert_eq!(app.codes_size(), 70);
	// No room for the page's three rows: nothing to split.
	assert_eq!(app.codes_split(5), None);
}

#[test]
fn the_page_scrolls_in_its_shorter_area() {
	let (mut app, mut s, mut f) = setup();
	assert_eq!(app.page_rows(), 23);
	app.command(&mut s, &mut f, Command::RevealCodes);
	assert_eq!(app.page_rows(), 15);
	// Thirty lines: the caret at the end keeps its row inside the page's 15.
	for _ in 0..30 {
		app.key(&mut s, &mut f, Key::Enter);
	}
	let mut g = Grid::<25>::new(0);
	draw(&app, &s, &mut g);
	let sep = (0..25)
		.find(|y| g.get(0, *y).is_some_and(|c| c.ch == 0xCD))
		.expect("the separator");
	assert_eq!(sep, 16);
	let cursor = draw(&app, &s, &mut g);
	let dump: Vec<String> = (0..25).map(|y| row(&g, y)).collect();
	let cursor = cursor.unwrap_or_else(|| panic!("no cursor on\n{}", dump.join("\n")));
	assert!(
		cursor.1 <= 15,
		"the caret's row {} is above the pane",
		cursor.1
	);
	app.command(&mut s, &mut f, Command::RevealCodes);
	assert_eq!(app.page_rows(), 23);
}

#[test]
fn right_and_left_visit_every_token_once() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	let tokens = token_count(&app, &s);
	// The characters, the codes and the final mark's character, which the caret does not pass.
	assert!(tokens > "one two three".len() + 2);
	let mut seen = vec![app.codes_caret(&s)];
	for _ in 0..tokens + 5 {
		app.key(&mut s, &mut f, Key::Right);
		let at = app.codes_caret(&s);
		if seen.last() == Some(&at) {
			break;
		}
		seen.push(at);
	}
	assert_eq!(
		seen.len(),
		tokens,
		"every token is a stop, and the last mark's character is the end"
	);
	let mut back = vec![app.codes_caret(&s)];
	for _ in 0..tokens + 5 {
		app.key(&mut s, &mut f, Key::Left);
		let at = app.codes_caret(&s);
		if back.last() == Some(&at) {
			break;
		}
		back.push(at);
	}
	back.reverse();
	assert_eq!(back, seen, "Left retraces Right");
}

#[test]
fn with_the_pane_hidden_left_and_right_are_what_they_were() {
	let (mut app, mut s, mut f) = one_two_three();
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.caret(), 1);
	app.command(&mut s, &mut f, Command::RevealCodes);
	// "one " is four characters: the code stands before the "t" at 4.
	app.place_caret(&s, 4, false);
	assert_eq!(app.codes_caret(&s), (4, 0));
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.codes_caret(&s), (4, 1), "one step passes [Bold On]");
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.caret(), 5, "hidden, Right moves a character");
}

#[test]
fn text_typed_at_a_slot_takes_the_format_the_codes_before_it_make() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 4, false);
	// Before [Bold On] (slot 0): plain, as typing there always was.
	app.key(&mut s, &mut f, Key::ansi(b'a'));
	assert_eq!(flags_at(&app, &s, 4) & cflag::BOLD, 0);
	// Step over [Bold On]: bold.
	app.place_caret(&s, 5, false);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.codes_caret(&s), (5, 1));
	app.key(&mut s, &mut f, Key::ansi(b'b'));
	assert_ne!(
		flags_at(&app, &s, 5) & cflag::BOLD,
		0,
		"the letter after [Bold On] is bold"
	);
	assert_ne!(
		flags_at(&app, &s, 6) & cflag::BOLD,
		0,
		"and the 't' it pushed on stays bold"
	);
}

#[test]
fn a_slot_is_forgotten_when_the_document_changes() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 4, false);
	app.key(&mut s, &mut f, Key::Right);
	assert_eq!(app.codes_caret(&s).1, 1);
	// The caret is where it was, but the story is not.
	app.place_caret(&s, 0, false);
	app.key(&mut s, &mut f, Key::ansi(b'q'));
	app.place_caret(&s, 4, false);
	assert_eq!(app.codes_caret(&s), (4, 0), "the default slot comes back");
	// A paragraph's start defaults to the end of its cluster, where typing takes the format at the start.
	app.place_caret(&s, 0, false);
	let (at, slot) = app.codes_caret(&s);
	assert_eq!(at, 0);
	assert!(slot <= 1);
}

#[test]
fn the_size_is_a_setting_and_saved_only_when_it_is_not_the_default() {
	let (mut app, _, _) = setup();
	let mut seen = Vec::new();
	app.each_setting(|_, k, v| seen.push((k.to_vec(), v.to_vec())));
	assert!(!seen.iter().any(|(k, _)| k == b"CodesSize"));
	app.apply_setting(b"Quill", b"CodesSize", b"45");
	assert_eq!(app.codes_size(), 45);
	let mut seen = Vec::new();
	app.each_setting(|_, k, v| seen.push((k.to_vec(), v.to_vec())));
	assert!(seen.contains(&(b"CodesSize".to_vec(), b"45".to_vec())));
	app.apply_setting(b"Quill", b"CodesSize", b"3");
	assert_eq!(app.codes_size(), 15);
	app.apply_setting(b"Quill", b"CodesSize", b"abc");
	assert_eq!(
		app.codes_size(),
		15,
		"a value that is not a number is ignored"
	);
	assert!(!app.codes_shown(), "the pane itself starts hidden");
}

/// The text of screen row `y`.
fn row(g: &Grid<25>, y: usize) -> String {
	(0..80)
		.map(|x| g.get(x, y).map_or(' ', |c| c.ch as char))
		.collect()
}

#[test]
fn the_pane_shows_the_codes_with_the_token_after_the_caret_in_reverse() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 4, false);
	let mut g = Grid::<25>::new(0);
	draw(&app, &s, &mut g);
	let text: Vec<String> = (0..25).map(|y| row(&g, y)).collect();
	let pane = text
		.iter()
		.position(|r| r.contains("[Bold On]"))
		.expect("the pane's row");
	assert!(text[pane].contains("one [Bold On]two[Bold Off] three[HRt]"));
	// The separator names the token after the caret: [Bold On].
	let bar = text
		.iter()
		.position(|r| r.contains("Reveal Codes"))
		.unwrap();
	assert!(text[bar].contains("Bold on"), "{}", text[bar]);
	// The code is yellow on blue, and the token after the caret is in reverse.
	let col = text[pane].find("[Bold On]").unwrap();
	assert_eq!(g.get(col, pane).unwrap().attr, 0x70);
	let off = text[pane].find("[Bold Off]").unwrap();
	assert_eq!(g.get(off, pane).unwrap().attr, 0x1E);
	assert_eq!(g.get(0, pane).unwrap().attr, 0x17);
	// One Right: the caret is past [Bold On], so the "t" is in reverse.
	app.key(&mut s, &mut f, Key::Right);
	draw(&app, &s, &mut g);
	let text: Vec<String> = (0..25).map(|y| row(&g, y)).collect();
	let col = text[pane].find("two").unwrap();
	assert_eq!(g.get(col, pane).unwrap().attr, 0x70);
	let bar = text
		.iter()
		.position(|r| r.contains("Reveal Codes"))
		.unwrap();
	assert!(text[bar].contains("Text"));
}

#[test]
fn mono_uses_bright_and_reverse_only() {
	let (mut app, mut s, mut f) = one_two_three();
	app.set_scheme(Scheme::Mono);
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 4, false);
	let mut g = Grid::<25>::new(0);
	draw(&app, &s, &mut g);
	let text: Vec<String> = (0..25).map(|y| row(&g, y)).collect();
	let pane = text.iter().position(|r| r.contains("[Bold On]")).unwrap();
	let off = text[pane].find("[Bold Off]").unwrap();
	assert_eq!(g.get(off, pane).unwrap().attr, 0x0F);
	assert_eq!(g.get(0, pane).unwrap().attr, 0x07);
}

#[test]
fn a_selection_is_marked_in_the_pane() {
	let (mut app, mut s, mut f) = one_two_three();
	app.command(&mut s, &mut f, Command::RevealCodes);
	app.place_caret(&s, 2, false);
	app.place_caret(&s, 8, true);
	let mut g = Grid::<25>::new(0);
	draw(&app, &s, &mut g);
	let text: Vec<String> = (0..25).map(|y| row(&g, y)).collect();
	let pane = text.iter().position(|r| r.contains("[Bold On]")).unwrap();
	let at = |needle: &str| g.get(text[pane].find(needle).unwrap(), pane).unwrap().attr;
	assert_eq!(at("[Bold On]"), 0x30, "a cluster inside the selection");
	assert_eq!(at("[Bold Off]"), 0x30);
	assert_eq!(at("hree"), 0x17, "past its end");
}

#[test]
fn a_page_too_small_for_both_leaves_the_pane_hidden() {
	let (mut app, mut s, mut f) = setup();
	app.set_rows(5);
	app.command(&mut s, &mut f, Command::RevealCodes);
	assert!(!app.codes_shown());
	assert_eq!(
		app.message(),
		&b"The window is too small to reveal codes."[..]
	);
}

#[test]
fn the_view_menu_ends_with_reveal_codes() {
	let items = quill_app::menu_items(7);
	let last = items.last().unwrap();
	assert_eq!(last.command, Command::RevealCodes);
	assert_eq!(last.accel, "Alt+F3");
	assert!(last.rule);
	assert!(quill_app::command_id(Command::RevealCodes).is_some());
	assert!(!quill_app::command_hint(Command::RevealCodes).is_empty());
	assert_eq!(quill_app::command_tip(Command::RevealCodes), "Reveal Codes");
}
