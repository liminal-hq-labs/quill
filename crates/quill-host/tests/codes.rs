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

// The pointer in the pane (DOS-93).

use quill_app::mouse::{Ctx, Pointer, TextCells};
use quill_app::{CodesLook, CodesMetric};
use quill_core::layout::GLYPHS;

/// "one **two** three" on three paragraphs, so the pane has codes, characters and paragraph ends.
fn pane_doc() -> (App, HostStore, MemFiles) {
	let (mut app, mut s, mut f) = one_two_three();
	app.key(&mut s, &mut f, Key::End);
	app.key(&mut s, &mut f, Key::Enter);
	type_text(&mut app, &mut s, &mut f, "four");
	app.place_caret(&s, 0, false);
	app.key(&mut s, &mut f, Key::AltF(3));
	(app, s, f)
}

/// The tokens of the pane, in order: their spot, row, column and width.
fn placed(
	app: &App,
	s: &HostStore,
	rows: usize,
	metric: CodesMetric<'_>,
) -> Vec<(u32, u8, usize, usize, usize, bool)> {
	let mut out = Vec::new();
	app.codes_pane_in(s, rows, metric, |p| {
		if p.look != CodesLook::Wrap {
			out.push((p.at, p.slot, p.row, p.col, p.w, p.hard));
		}
	});
	out
}

fn check_hits(app: &App, s: &HostStore, rows: usize, metric: CodesMetric<'_>) {
	let tokens = placed(app, s, rows, metric);
	assert!(tokens.len() > 8);
	for (i, &(at, slot, row, col, w, hard)) in tokens.iter().enumerate() {
		// The left half puts the caret before the token.
		assert_eq!(
			app.codes_hit(s, rows, metric, col, row),
			Some((at, slot)),
			"left of token {i}"
		);
		let last_cell = col + w - 1;
		if hard {
			// A paragraph end has no right half: the caret stays before it.
			assert_eq!(
				app.codes_hit(s, rows, metric, last_cell, row),
				Some((at, slot)),
				"right of hard token {i}"
			);
		} else if let Some(&(nat, nslot, nrow, ..)) = tokens.get(i + 1) {
			// The right half puts it before the next token, which is the spot after this one.
			if nrow == row && w > 1 {
				assert_eq!(
					app.codes_hit(s, rows, metric, last_cell, row),
					Some((nat, nslot)),
					"right of token {i}"
				);
			}
		}
	}
}

#[test]
fn a_click_in_the_pane_lands_before_or_after_the_token_under_it() {
	let (app, s, _) = pane_doc();
	check_hits(&app, &s, 7, CodesMetric::CELLS);
	// In pixels, with glyphs of a plain pitch, a chip has its frame and gap in its width.
	let adv = [7u16; GLYPHS];
	check_hits(&app, &s, 7, CodesMetric::pixels(640, &adv));
}

#[test]
fn a_point_past_the_end_of_a_row_is_before_its_paragraph_end_and_the_last_row_takes_the_last_token()
{
	let (app, s, _) = pane_doc();
	let rows = placed(&app, &s, 7, CodesMetric::CELLS);
	let (first_end, ..) = rows.iter().find(|t| t.5).map(|t| (t.0, t.1)).unwrap();
	assert_eq!(
		app.codes_hit(&s, 7, CodesMetric::CELLS, 79, 0).map(|h| h.0),
		Some(first_end)
	);
	let last = rows.last().unwrap();
	assert_eq!(
		app.codes_hit(&s, 7, CodesMetric::CELLS, 79, 6),
		Some((last.0, last.1))
	);
}

#[test]
fn a_press_in_the_pane_moves_the_caret_with_its_slot_and_a_drag_selects() {
	let (mut app, mut s, mut f) = pane_doc();
	let rows = 7;
	let tokens = placed(&app, &s, rows, CodesMetric::CELLS);
	// The first code of "two": [Bold On].
	let (at, slot, row, col, ..) = *tokens.iter().find(|t| t.0 == 4 && t.1 == 0).unwrap();
	let mut ptr = Pointer::default();
	let target = TextCells { rows: 23 };
	let (page, _) = app.codes_split(23).unwrap();
	let y = page as i32 + 2 + row as i32;
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Down { x: col as i32, y },
		Ctx::default(),
	);
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Up { x: col as i32, y },
		Ctx::default(),
	);
	assert_eq!(app.codes_caret(&s), (at, slot));
	// Drag from there to the end of the row: the selection runs from the press to the token under the pointer.
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Down { x: col as i32, y },
		Ctx::default(),
	);
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Move { x: 70, y },
		Ctx::default(),
	);
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Up { x: 70, y },
		Ctx::default(),
	);
	let (lo, hi) = app.selection().expect("a drag in the pane selects");
	assert_eq!(lo, 4);
	assert!(hi > lo);
}

#[test]
fn dragging_the_separator_resizes_the_pane_and_the_page_clamps_to_its_rows() {
	let (mut app, mut s, mut f) = pane_doc();
	let target = TextCells { rows: 23 };
	let mut ptr = Pointer::default();
	let (page, pane) = app.codes_split(23).unwrap();
	assert_eq!((page, pane), (15, 7));
	let bar = page as i32 + 1;
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Down { x: 5, y: bar },
		Ctx::default(),
	);
	assert!(ptr.resizing_codes());
	// To row 12: the separator is there, so the page has 11 rows and the pane 11.
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Move { x: 5, y: 12 },
		Ctx::default(),
	);
	assert_eq!(app.codes_split(23), Some((11, 11)));
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Move { x: 5, y: 1 },
		Ctx::default(),
	);
	assert_eq!(
		app.codes_split(23),
		Some((6, 16)),
		"the pane is at most 70 percent"
	);
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Move { x: 5, y: 22 },
		Ctx::default(),
	);
	assert_eq!(
		app.codes_split(23),
		Some((19, 3)),
		"the pane is at least 15 percent"
	);
	ptr.handle(
		&mut app,
		&mut s,
		&mut f,
		&target,
		quill_app::mouse::Ev::Up { x: 5, y: 22 },
		Ctx::default(),
	);
	assert!(!ptr.dragging());
	// A drag past the foot of the page scrolls by the page's own rows, not the screen's: with the pane shown the edge is the page's.
	app.set_codes_size(30);
	use quill_app::mouse::PointerTarget;
	assert_eq!(
		PointerTarget::<quill_grid::GridMeasure>::edge(&target, &app, 16),
		1
	);
}

/// Windows 3.x loads the words of the labels from `win16/examples/quill/resources.json`, strings 300 on: the same text, in the same order,
/// as the table every other build has.
#[test]
fn the_win16_string_resources_hold_the_labels_words() {
	let text = std::fs::read_to_string(
		std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../win16/examples/quill/resources.json"),
	)
	.unwrap();
	for (i, word) in quill_app::codes_words::WORDS.iter().enumerate() {
		let line = format!("\"{}\": {:?}", 300 + i, word);
		assert!(
			text.contains(&line),
			"string {} should be {word:?}",
			300 + i
		);
	}
	assert!(
		!text.contains(&format!(
			"\"{}\"",
			300 + quill_app::codes_words::WORDS.len()
		)),
		"no string past the last word"
	);
}

#[test]
fn the_words_are_in_the_order_of_their_ids_and_none_is_longer_than_the_buffer() {
	use quill_app::codes_words::{id, LONGEST, WORDS};
	assert_eq!(WORDS.len(), usize::from(id::COUNT));
	assert_eq!(WORDS.iter().map(|w| w.len()).max(), Some(LONGEST));
	for (at, word) in [
		(id::BOLD, "Bold"),
		(id::SUB, "Subscript"),
		(id::ALIGNS + 3, "Justified"),
		(id::COLOURS, "Black"),
		(id::COLOURS + 15, "White"),
		(id::FIELDS, "[Page Number]"),
		(id::FIELDS + 4, "[Time]"),
		(id::TITLE, " Reveal Codes "),
		(id::PT, " pt"),
		(id::PARA_END, "Paragraph end"),
		(id::SRT, "[SRt]"),
	] {
		assert_eq!(WORDS.get(usize::from(at)), Some(&word));
	}
}
