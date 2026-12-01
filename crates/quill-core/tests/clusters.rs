// The cluster rule (CORE-212) and what a build draws for a character (CORE-213, CORE-214, CORE-227), on UTF-8 text.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_core::placeholder::Boxed;
use quill_core::pos::Pos;
use quill_core::repertoire::{ascii_brk, latin1_brk, show, step, Level, Show};
use quill_core::store::ReadStore;
use quill_core::text::Text;
use quill_host::HostStore;
use quill_text::breaks::{self, Brk};

type T = Text<128, 128, 512>;

fn story(s: &mut HostStore, text: &str) -> T {
	let mut t = T::with_chunk_bytes(16);
	t.insert_utf8_for_tests(s, t.start(), text, 1).unwrap();
	t
}

/// The clusters of `text` as strings, by the story's own rule.
fn clusters(text: &str) -> Vec<String> {
	let mut s = HostStore::new();
	let t = story(&mut s, text);
	let mut out = Vec::new();
	let mut at = t.start();
	while let Some(next) = t.next_cluster(&s, at) {
		out.push(text[at.raw() as usize..next.raw() as usize].to_string());
		at = next;
	}
	out
}

fn pool() -> Vec<char> {
	vec![
		'a',
		'e',
		'é',
		'я',
		'漢',
		'1',
		'#',
		' ',
		'\r',
		'\u{0301}',
		'\u{0308}',
		'\u{200D}',
		'\u{FE0F}',
		'\u{20E3}',
		'\u{1F3FD}',
		'😀',
		'👨',
		'👩',
		'👧',
		'🇨',
		'🇦',
		'🇫',
		'🇷',
		'\u{E0067}',
		'\u{200B}',
		'\u{00A0}',
	]
}

#[test]
fn the_cluster_rule_agrees_with_every_in_scope_line_of_the_ucd_test_file() {
	let file = std::fs::read_to_string(
		std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../quill-text/tests/ucd/GraphemeBreakTest.txt"),
	)
	.unwrap();
	let mut checked = 0;
	for line in file
		.lines()
		.filter(|l| !l.starts_with('#') && !l.trim().is_empty())
	{
		let mut text = String::new();
		let mut want = Vec::new();
		let mut piece = String::new();
		for word in line.split_whitespace() {
			match word {
				"÷" | "×" => {
					if word == "÷" && !piece.is_empty() {
						want.push(std::mem::take(&mut piece));
					}
				}
				hex => {
					let c = char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap();
					text.push(c);
					piece.push(c);
				}
			}
		}
		if !piece.is_empty() {
			want.push(piece);
		}
		assert_eq!(clusters(&text), want, "{line}");
		checked += 1;
	}
	assert!(checked > 150, "{checked} lines");
}

#[test]
fn a_letter_with_its_marks_is_one_cluster_and_the_pieces_of_an_emoji_sequence_are_one() {
	assert_eq!(clusters("e\u{301}x"), ["e\u{301}", "x"]);
	assert_eq!(clusters("e\u{301}\u{323}"), ["e\u{301}\u{323}"]);
	let family = "👨\u{200D}👩\u{200D}👧";
	assert_eq!(clusters(&format!("a{family}b")), ["a", family, "b"]);
	assert_eq!(clusters("🇨🇦🇫🇷"), ["🇨🇦", "🇫🇷"]);
	assert_eq!(clusters("🇨🇦🇫"), ["🇨🇦", "🇫"]);
	assert_eq!(clusters("👍🏽!"), ["👍🏽", "!"]);
	assert_eq!(clusters("1\u{FE0F}\u{20E3}2"), ["1\u{FE0F}\u{20E3}", "2"]);
	// The paragraph mark is its own character, and a mark after it starts a cluster of its own.
	assert_eq!(clusters("e\r\u{301}"), ["e", "\r", "\u{301}"]);
}

#[test]
fn cluster_at_holds_the_character_it_is_given_and_backspace_takes_a_code_point_or_a_whole_sequence()
{
	let mut s = HostStore::new();
	let text = "ae\u{301}\u{323}👨\u{200D}👩b🇨🇦1\u{FE0F}\u{20E3}";
	let t = story(&mut s, text);
	let at = |i: usize| t.snap(&s, i as u32);
	let e = text.find('e').unwrap();
	assert_eq!(t.cluster_at(&s, at(e)), at(e)..at(e + 5));
	// Inside a cluster (after the mark) it is the same cluster.
	assert_eq!(t.cluster_at(&s, at(e + 3)), at(e)..at(e + 5));
	assert_eq!(t.cluster_at(&s, t.end()), t.end()..t.end());
	// Backspace after the marks removes the last mark only; after an emoji sequence, a flag or a keycap, all of it.
	assert_eq!(t.backspace_start(&s, at(e + 5)), Some(at(e + 3)));
	let family = text.find('👨').unwrap();
	let after_family = family + "👨\u{200D}👩".len();
	assert_eq!(t.backspace_start(&s, at(after_family)), Some(at(family)));
	let flag = text.find('🇨').unwrap();
	assert_eq!(t.backspace_start(&s, at(flag + 8)), Some(at(flag)));
	let keycap = text.find('1').unwrap();
	assert_eq!(t.backspace_start(&s, t.end()), Some(at(keycap)));
	assert_eq!(t.backspace_start(&s, t.start()), None);
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(400))]

	// Going forward by cluster and back by cluster visits the same boundaries, none of them inside a code point, and the clusters tile the text.
	#[test]
	fn next_and_prev_cluster_are_inverse_and_boundaries_are_code_points(chars in prop::collection::vec(prop::sample::select(pool()), 0..30)) {
		let text: String = chars.into_iter().collect();
		let mut s = HostStore::new();
		let t = story(&mut s, &text);
		let mut forward = vec![t.start()];
		while let Some(n) = t.next_cluster(&s, *forward.last().unwrap()) {
			prop_assert!(n > *forward.last().unwrap());
			forward.push(n);
		}
		prop_assert_eq!(*forward.last().unwrap(), t.end());
		let mut back = vec![t.end()];
		while let Some(p) = t.prev_cluster(&s, *back.last().unwrap()) {
			back.push(p);
		}
		back.reverse();
		prop_assert_eq!(&forward, &back);
		for p in &forward {
			prop_assert!(text.is_char_boundary(p.raw() as usize));
		}
		let n: u32 = t.clusters_in(&s, t.start()..t.end());
		prop_assert_eq!(n as usize, forward.len() - 1);
		// cluster_at of every character is the cluster that holds it.
		for (i, _) in text.char_indices() {
			let r = t.cluster_at(&s, t.snap(&s, i as u32));
			prop_assert!(r.start.raw() as usize <= i && i < r.end.raw() as usize);
			prop_assert!(forward.contains(&r.start) && forward.contains(&r.end));
		}
	}
}

#[test]
fn what_a_build_draws_for_a_character() {
	let s = HostStore::new();
	let on = |level, c| show(&s, level, c);
	// What Windows-1252 has is itself, a soft hyphen and a no-break space too, on every level but the one with glyphs.
	assert_eq!(on(Level::Ansi1252, 'é'), Show::Byte(0xE9));
	assert_eq!(on(Level::Cells437, '€'), Show::Byte(0x80));
	assert_eq!(on(Level::Ansi1252, '\u{AD}'), Show::Byte(0xAD));
	assert_eq!(on(Level::Ansi1252, 'a'), Show::Byte(b'a'));
	// Anything else is a box, and a format character is nothing.
	for c in ['Ж', '漢', 'א', 'ا', 'ह', 'ก', '😀', '→', 'π'] {
		assert_eq!(on(Level::Ansi1252, c), Show::Placeholder(c), "{c}");
		assert_eq!(on(Level::Cells437, c), Show::Placeholder(c), "{c}");
	}
	for c in [
		'\u{200B}',
		'\u{200D}',
		'\u{200E}',
		'\u{FE0F}',
		'\u{FEFF}',
		'\u{2060}',
		'\u{E0067}',
	] {
		assert_eq!(on(Level::Ansi1252, c), Show::Invisible, "{c:?}");
	}
	// A mark is a box of its own on a device with pixels and joins the cell before it in a text cell.
	assert_eq!(on(Level::Ansi1252, '\u{301}'), Show::Placeholder('\u{301}'));
	assert_eq!(on(Level::Cells437, '\u{301}'), Show::Invisible);
	assert_eq!(on(Level::Unicode, 'Ж'), Show::Glyph('Ж'));
	assert_eq!(on(Level::Unicode, 'א'), Show::Placeholder('א'));
}

#[test]
fn a_base_and_a_mark_that_make_a_windows_1252_letter_are_drawn_as_it_and_an_emoji_sequence_as_one_box(
) {
	let s = HostStore::new();
	let item = |text: &str| step(&s, Level::Ansi1252, text.as_bytes());
	let e = item("e\u{301}x");
	assert_eq!((e.show, e.len), (Show::Composed(0xE9), 3));
	// Two marks, or a base that has no such letter: the base on its own, and the mark is the next item.
	assert_eq!(item("e\u{301}\u{323}").show, Show::Byte(b'e'));
	assert_eq!(item("x\u{301}").show, Show::Byte(b'x'));
	assert_eq!(item("x\u{301}").len, 1);
	let m = item("\u{301}x");
	assert!(m.joined && m.show == Show::Placeholder('\u{301}'));
	let family = "👨\u{200D}👩\u{200D}👧x";
	let f = item(family);
	assert_eq!(
		(f.show, usize::from(f.len)),
		(Show::Placeholder('👨'), family.len() - 1)
	);
	let flag = item("🇨🇦🇫🇷");
	assert_eq!((flag.show, flag.len), (Show::Placeholder('🇨'), 8));
	let keycap = item("#\u{FE0F}\u{20E3}");
	assert_eq!((keycap.show, keycap.len), (Show::Placeholder('#'), 7));
	assert_eq!(item("😀x").show, Show::Placeholder('😀'));
	assert_eq!(item("😀x").len, 4);
	// A story that is not UTF-8 still lays out: a `?` a byte.
	assert_eq!(step(&s, Level::Ansi1252, &[0xE9]).show, Show::Byte(b'?'));
}

#[test]
fn the_break_class_of_ascii_is_the_table_s() {
	for b in 0x20u8..0x7F {
		assert_eq!(
			ascii_brk(b),
			breaks::brk(char::from(b)),
			"{:?}",
			char::from(b)
		);
	}
}

#[test]
fn the_digits_of_a_box_are_the_code_point_in_two_rows() {
	// U+0416 at 24 pixels a line: a box of 3 by 5 digits at scale 2, "04" over "16".
	let b = Boxed::new('\u{0416}', 0, 0, 20, 24);
	assert!(b.scale >= 1, "{b:?}");
	let mut rects = 0;
	b.digit_rects(|x0, y0, x1, y1| {
		assert!(x0 < x1 && y0 < y1);
		assert!(
			x0 > b.outer[0] && x1 < b.outer[2] && y0 > b.outer[1] && y1 < b.outer[3],
			"inside the frame"
		);
		rects += 1;
	});
	assert!(rects > 8);
	// Too small for digits: a plain box.
	let small = Boxed::new('\u{0416}', 0, 0, 7, 10);
	assert_eq!(small.scale, 0);
	let mut none = 0;
	small.digit_rects(|_, _, _, _| none += 1);
	assert_eq!(none, 0);
	// An astral code point has three digits to a row and needs more room.
	let astral = Boxed::new('\u{1F600}', 0, 0, 12, 14);
	assert_eq!(astral.scale, 0);
	assert!(Boxed::new('\u{1F600}', 0, 0, 30, 24).scale >= 1);
}

#[test]
fn a_story_that_ends_in_a_mark_with_no_base_has_a_cluster_of_it() {
	let mut s = HostStore::new();
	let t = story(&mut s, "\u{301}");
	assert_eq!(t.next_cluster(&s, t.start()), Some(t.end()));
	assert_eq!(t.prev_cluster(&s, t.end()), Some(Pos::default()));
	let _ = s.uni(quill_text::unitab::Query::Brk('a'));
	let _ = Brk::Other;
}

#[test]
fn the_break_class_of_every_character_windows_1252_has_above_ascii_is_the_table_s() {
	for b in 0x80u8..=0xFF {
		let c = quill_text::cp1252::to_char(b);
		if quill_text::cp1252::from_char(c) == Some(b)
			&& u32::from(c) >= 0x80
			&& !(0x80..0xA0).contains(&u32::from(c))
		{
			assert_eq!(latin1_brk(b), breaks::brk(c), "{b:#04x} {c:?}");
		}
	}
}
