// Property tests: `Pos` and the checked reading and editing API against a `String` model on UTF-8 text, which the buffers hold from U2
// (CORE-103), and the Windows-1252 doors: what narrows into the buffers and what narrows out of them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_core::text::Text;
use quill_host::HostStore;

type T = Text<128, 128, 512>;

fn contents(t: &T, s: &HostStore) -> Vec<u8> {
	let mut out = vec![0u8; t.len() as usize];
	let n = t.read(s, 0, &mut out);
	out.truncate(n);
	out
}

fn text_strategy() -> impl Strategy<Value = String> {
	prop::collection::vec(
		prop_oneof![
			Just('a'),
			Just('\r'),
			Just('é'),
			Just('€'),
			Just('я'),
			Just('漢'),
			Just('😀'),
			any::<char>().prop_filter("not a control", |c| !c.is_control()),
		],
		0..40,
	)
	.prop_map(|v| v.into_iter().collect())
}

/// The model's boundary at or below `raw`.
fn floor(model: &str, raw: usize) -> usize {
	let mut at = raw.min(model.len());
	while !model.is_char_boundary(at) {
		at -= 1;
	}
	at
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(300))]

	// check, snap, next, prev, char_at and chars agree with `str` at every offset of multi-byte text.
	#[test]
	fn the_checked_api_agrees_with_str_on_utf8(model in text_strategy()) {
		let mut s = HostStore::new();
		let mut t = T::with_chunk_bytes(16);
		t.insert_utf8_for_tests(&mut s, t.start(), &model, 1).unwrap();
		prop_assert_eq!(contents(&t, &s), model.as_bytes().to_vec());
		for raw in 0..=model.len() + 2 {
			let checked = t.check_in(&s, raw as u32, true);
			prop_assert_eq!(checked.is_some(), raw <= model.len() && model.is_char_boundary(raw), "check {}", raw);
			prop_assert_eq!(t.snap_in(&s, raw as u32, true).raw() as usize, floor(&model, raw), "snap {}", raw);
		}
		let mut at = t.start();
		let mut walked = Vec::new();
		while let Some(n) = t.next_in(&s, at, true) {
			prop_assert!(model.is_char_boundary(n.raw() as usize));
			walked.push((at.raw() as usize, t.char_in(&s, at, true).unwrap()));
			at = n;
		}
		prop_assert_eq!(at, t.end());
		let want: Vec<(usize, char)> = model.char_indices().collect();
		prop_assert_eq!(&walked, &want);
		let mut back = t.end();
		let mut starts = Vec::new();
		while let Some(p) = t.prev_in(&s, back, true) {
			starts.push(p.raw() as usize);
			back = p;
		}
		starts.reverse();
		prop_assert_eq!(starts, want.iter().map(|(i, _)| *i).collect::<Vec<_>>());
		let all: Vec<(usize, char)> = t.chars_in(&s, t.start()..t.end(), true).map(|(p, c)| (p.raw() as usize, c)).collect();
		prop_assert_eq!(all, want);
	}

	// Inserting and deleting between boundaries never leaves a position inside a character, and Undo gives the text back.
	#[test]
	fn edits_between_boundaries_keep_every_position_on_a_boundary(
		model in text_strategy(),
		piece in text_strategy(),
		a in any::<u16>(),
		b in any::<u16>(),
	) {
		let mut s = HostStore::new();
		let mut t = T::with_chunk_bytes(16);
		t.insert_utf8_for_tests(&mut s, t.start(), &model, 1).unwrap();
		let mut want = model.clone();
		let at = t.snap_in(&s, u32::from(a) % (model.len() as u32 + 1), true);
		t.insert_utf8_for_tests(&mut s, at, &piece, 2).unwrap();
		want.insert_str(at.raw() as usize, &piece);
		prop_assert_eq!(contents(&t, &s), want.as_bytes().to_vec());
		let lo = t.snap_in(&s, u32::from(a) % (want.len() as u32 + 1), true);
		let hi = t.snap_in(&s, u32::from(b) % (want.len() as u32 + 1), true).max(lo);
		t.delete_range(&mut s, lo..hi, 3).unwrap();
		want.replace_range(lo.raw() as usize..hi.raw() as usize, "");
		prop_assert_eq!(contents(&t, &s), want.as_bytes().to_vec());
		for raw in 0..=want.len() {
			prop_assert_eq!(t.check_in(&s, raw as u32, true).is_some(), want.is_char_boundary(raw));
		}
		// A delete of nothing makes no step; the insert of nothing neither.
		let steps = usize::from(hi > lo) + usize::from(!piece.is_empty());
		for _ in 0..steps {
			prop_assert!(t.undo(&mut s).unwrap());
		}
		prop_assert_eq!(contents(&t, &s), model.as_bytes().to_vec());
	}

	// Every piece boundary and every format run sits on a character boundary after edits, redo and a format change, and the text
	// equals the model after each step.
	#[test]
	fn pieces_and_formats_stay_on_boundaries(
		model in text_strategy(),
		piece in text_strategy(),
		a in any::<u16>(),
		b in any::<u16>(),
	) {
		let mut s = HostStore::new();
		let mut t = T::with_chunk_bytes(16);
		t.insert_utf8_for_tests(&mut s, t.start(), &model, 1).unwrap();
		let at = t.snap(&s, u32::from(a) % (model.len() as u32 + 1));
		t.insert_utf8_for_tests(&mut s, at, &piece, 2).unwrap();
		let mut want = model.clone();
		want.insert_str(at.raw() as usize, &piece);
		let lo = t.snap(&s, u32::from(a) % (want.len() as u32 + 1));
		let hi = t.snap(&s, u32::from(b) % (want.len() as u32 + 1)).max(lo);
		t.set_cfmt_range(&mut s, lo..hi, 0, 3).unwrap();
		let mut starts = Vec::new();
		t.for_each_run(&s, 0, t.len(), |p, run| {
			starts.push((p, run.len));
		});
		for (p, len) in starts {
			prop_assert!(want.is_char_boundary(p as usize));
			prop_assert!(want.is_char_boundary((p + len) as usize));
		}
		while t.can_undo() {
			t.undo(&mut s).unwrap();
		}
		prop_assert_eq!(contents(&t, &s), Vec::<u8>::new());
		while t.can_redo() {
			t.redo(&mut s).unwrap();
		}
		prop_assert_eq!(contents(&t, &s), want.as_bytes().to_vec());
		prop_assert_eq!(t.chars_between(&s, 0, t.len()) as usize, want.chars().count());
	}

	// The doors still narrow to Windows-1252: `insert_str` takes the characters that code page holds and refuses the rest, and a
	// story reads back out as the same bytes whatever they were.
	#[test]
	fn the_doors_narrow_to_windows_1252(bytes in prop::collection::vec(any::<u8>(), 0..60), at in any::<u8>()) {
		let mut s = HostStore::new();
		let mut t = T::with_chunk_bytes(16);
		t.append_original_1252(&mut s, &bytes, 0, 0).unwrap();
		let mut all = Vec::new();
		let mut pos = 0u32;
		let mut chunk = [0u8; 16];
		while pos < t.len() {
			let (w, c) = t.read_1252(&s, pos, &mut chunk);
			prop_assert!(c > 0);
			all.extend_from_slice(&chunk[..w]);
			pos += c;
		}
		prop_assert_eq!(&all, &bytes);
		let got: Vec<(u32, char)> = t.chars(&s, t.start()..t.end()).map(|(p, c)| (p.raw(), c)).collect();
		prop_assert_eq!(got.len(), bytes.len());
		for (i, (_, c)) in got.iter().enumerate() {
			prop_assert_eq!(*c, quill_text::cp1252::to_char(bytes[i]));
		}
		let p = t.snap(&s, u32::from(at));
		let before = t.len();
		t.insert_str(&mut s, p, "é€", 0, 0, 1).unwrap();
		prop_assert_eq!(t.len(), before + 5);
		let q = t.snap(&s, u32::from(at));
		prop_assert!(t.insert_str(&mut s, q, "漢", 0, 0, 1).is_err());
		prop_assert_eq!(t.len(), before + 5);
	}
}

#[test]
fn read_str_stops_at_a_whole_character_when_the_buffer_is_short() {
	let mut s = HostStore::new();
	let mut t = T::with_chunk_bytes(16);
	t.insert_utf8_for_tests(&mut s, t.start(), "a€b", 1)
		.unwrap();
	// Five bytes of UTF-8 in a buffer of four: the result is whole characters.
	let mut small = [0u8; 4];
	let got = t.read_str(&s, t.start()..t.end(), &mut small);
	assert!(got.len() <= 4);
	assert!(std::str::from_utf8(got.as_bytes()).is_ok());
}

#[test]
fn the_limit_counts_bytes_of_utf8() {
	use quill_core::text::MAX_TEXT;
	let mut s = HostStore::new();
	let mut t: Text<4096, 128, 512> = Text::new();
	// 524,287 two-byte characters are 1,048,574 bytes: one byte of room is left, enough for an ASCII letter and not for an accent.
	let text = "é".repeat((MAX_TEXT as usize - 1) / 2);
	t.load(&mut s, text.as_bytes(), 0, 0).unwrap();
	assert_eq!(t.len(), MAX_TEXT - 1);
	let end = t.end();
	assert!(t.insert_str(&mut s, end, "é", 0, 0, 1).is_err());
	assert_eq!(t.len(), MAX_TEXT - 1);
	t.insert_str(&mut s, end, "a", 0, 0, 1).unwrap();
	assert_eq!(t.len(), MAX_TEXT);
	let end = t.end();
	assert!(t.insert_str(&mut s, end, "a", 0, 0, 1).is_err());
}
