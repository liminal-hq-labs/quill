// The doors between Windows-1252 and the UTF-8 the documents hold (CORE-103): widening, narrowing in place, and the first character of a
// run, over every byte and over text cut at every point.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_text::cp1252;
use quill_text::utf8::{first_1252, narrow_in_place, seq_len, widen_1252};

#[test]
fn every_byte_widens_to_its_character_and_narrows_back() {
	for b in 0..=255u8 {
		let mut out = [0u8; 3];
		let wide = widen_1252(&[b], &mut out).to_vec();
		assert_eq!(
			std::str::from_utf8(&wide).unwrap(),
			cp1252::to_char(b).to_string(),
			"byte {b:#04x}"
		);
		assert!(wide.len() <= 3);
		assert_eq!(first_1252(&wide), (b, wide.len()), "byte {b:#04x}");
		let mut buf = wide.clone();
		let n = buf.len();
		assert_eq!(narrow_in_place(&mut buf, n), (1, n));
		assert_eq!(buf[0], b);
	}
}

#[test]
fn a_character_windows_1252_lacks_narrows_to_a_question_mark_whole() {
	for text in ["漢", "😀", "π", "ж"] {
		let mut buf = text.as_bytes().to_vec();
		let n = buf.len();
		assert_eq!(first_1252(&buf), (b'?', n), "{text}");
		assert_eq!(narrow_in_place(&mut buf, n), (1, n), "{text}");
		assert_eq!(buf[0], b'?');
	}
}

#[test]
fn a_character_cut_at_the_end_is_left_for_the_next_call() {
	let text = "a€é".as_bytes().to_vec();
	for cut in 0..=text.len() {
		let mut buf = text.clone();
		let (written, used) = narrow_in_place(&mut buf, cut);
		let whole = "a€é"
			.char_indices()
			.map(|(i, c)| i + c.len_utf8())
			.rfind(|end| *end <= cut)
			.unwrap_or(0);
		assert_eq!(used, whole, "cut at {cut}");
		assert_eq!(written, "a€é"[..whole].chars().count(), "cut at {cut}");
	}
}

#[test]
fn a_damaged_run_never_reads_past_what_it_was_given() {
	assert_eq!(first_1252(&[]), (b'?', 0));
	assert_eq!(first_1252(&[0xC3]), (b'?', 2));
	assert_eq!(first_1252(&[0x80]), (b'?', 1));
	assert_eq!(first_1252(&[0xE2, 0x82]), (b'?', 3));
	assert_eq!(seq_len(0x41), 1);
	assert_eq!(seq_len(0xC3), 2);
	assert_eq!(seq_len(0xE2), 3);
	assert_eq!(seq_len(0xF0), 4);
}

proptest! {
	#[test]
	fn any_run_of_bytes_round_trips_through_utf8(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
		let mut wide = vec![0u8; bytes.len() * 3];
		let out = widen_1252(&bytes, &mut wide).to_vec();
		prop_assert!(std::str::from_utf8(&out).is_ok());
		let mut back = out.clone();
		let n = back.len();
		let (written, used) = narrow_in_place(&mut back, n);
		prop_assert_eq!((written, used), (bytes.len(), n));
		prop_assert_eq!(&back[..written], &bytes[..]);
	}
}
