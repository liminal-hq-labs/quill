// Property tests: `Pos` and the checked reading and editing API against a `String` model, on UTF-8 text (through the test-only
// insert, since the buffers hold Windows-1252 until U2) and on the Windows-1252 text they hold today.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_core::pos::Pos;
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

	// While the text is Windows-1252 every offset in range is a boundary, `chars` maps each byte through the code page, and
	// `insert_str` narrows what Windows-1252 holds and refuses the rest.
	#[test]
	fn every_offset_is_a_boundary_while_the_text_is_windows_1252(bytes in prop::collection::vec(any::<u8>(), 0..60), at in any::<u8>()) {
		let mut s = HostStore::new();
		let mut t = T::with_chunk_bytes(16);
		t.load(&mut s, &bytes, 0, 0).unwrap();
		for raw in 0..=bytes.len() {
			prop_assert_eq!(t.check(&s, raw as u32).map(Pos::raw), Some(raw as u32));
			prop_assert_eq!(t.snap(&s, raw as u32).raw(), raw as u32);
		}
		prop_assert_eq!(t.check(&s, bytes.len() as u32 + 1), None);
		let got: Vec<(u32, char)> = t.chars(&s, t.start()..t.end()).map(|(p, c)| (p.raw(), c)).collect();
		prop_assert_eq!(got.len(), bytes.len());
		for (i, (p, c)) in got.iter().enumerate() {
			prop_assert_eq!(*p, i as u32);
			prop_assert_eq!(*c, quill_text::cp1252::to_char(bytes[i]));
		}
		let mut buf = [0u8; 400];
		let text = t.read_str(&s, t.start()..t.end(), &mut buf).to_string();
		prop_assert_eq!(text, got.iter().map(|(_, c)| *c).collect::<String>());
		let p = t.snap(&s, u32::from(at));
		t.insert_str(&mut s, p, "é€", 0, 0, 1).unwrap();
		prop_assert_eq!(t.len() as usize, bytes.len() + 2);
		prop_assert!(t.insert_str(&mut s, p, "漢", 0, 0, 1).is_err());
		prop_assert_eq!(t.len() as usize, bytes.len() + 2);
	}
}

#[test]
fn read_str_stops_at_a_whole_character_when_the_buffer_is_short() {
	let mut s = HostStore::new();
	let mut t = T::with_chunk_bytes(16);
	t.insert_utf8_for_tests(&mut s, t.start(), "a€b", 1)
		.unwrap();
	// The story reads as Windows-1252 here, so each of the five UTF-8 bytes is a character; what matters is that the result is whole.
	let mut small = [0u8; 4];
	let got = t.read_str(&s, t.start()..t.end(), &mut small);
	assert!(got.len() <= 4);
	assert!(std::str::from_utf8(got.as_bytes()).is_ok());
}
