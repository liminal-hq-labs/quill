// Reading text as UTF-8 when it is valid and as Windows-1252 otherwise, and writing Windows-1252 text as UTF-8.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The C4 rule: a text file whose bytes are valid UTF-8 is read as UTF-8; any other file is Windows-1252. Text
//! that is only ASCII is both, and is read as Windows-1252. A document still takes only what Windows-1252 has, so a character
//! with no Windows-1252 form is refused: it becomes `?` and is counted, so the caller can tell the user.
//!
//! The rule cannot tell Windows-1252 text that happens to be valid UTF-8 (`Ã©`, bytes C3 A9) from UTF-8 (`é`).

use crate::cp1252;

/// The UTF-8 byte order mark. A file that starts with it, and is valid UTF-8, loses it on reading.
pub const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// How many characters had no Windows-1252 form and were replaced by `?`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refused {
	pub count: usize,
}

/// What [`decode_1252`] found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decoded {
	/// The input was valid UTF-8 and held a multi-byte character or a byte order mark. False for ASCII-only
	/// input and for Windows-1252 text.
	pub utf8: bool,
	/// The characters that could not be kept. Always zero for Windows-1252 text.
	pub refused: Refused,
}

/// Turns the bytes of a text file into Windows-1252 bytes, passed one at a time to `put`.
///
/// Valid UTF-8 is converted character by character; anything else is already Windows-1252 and passes through
/// unchanged. The output is never longer than the input.
pub fn decode_1252(src: &[u8], mut put: impl FnMut(u8)) -> Decoded {
	let Ok(text) = core::str::from_utf8(src) else {
		for &b in src {
			put(b);
		}
		return Decoded::default();
	};
	let body = text.strip_prefix('\u{FEFF}').unwrap_or(text);
	let mut out = Decoded {
		utf8: !text.is_ascii(),
		refused: Refused::default(),
	};
	for c in body.chars() {
		match cp1252::from_char(c) {
			Some(b) => put(b),
			None => {
				out.refused.count = out.refused.count.saturating_add(1);
				put(b'?');
			}
		}
	}
	out
}

/// Writes Windows-1252 bytes as UTF-8, passed one byte at a time to `put`. Every byte has a character, so
/// nothing is refused. No byte order mark is written.
pub fn encode_1252(src: &[u8], mut put: impl FnMut(u8)) {
	let mut buf = [0u8; 4];
	for &b in src {
		for &u in cp1252::to_char(b).encode_utf8(&mut buf).as_bytes() {
			put(u);
		}
	}
}

/// The length of the UTF-8 sequence that a lead byte starts; 1 for an ASCII byte and for a byte that cannot start one.
pub const fn seq_len(lead: u8) -> usize {
	match lead {
		0xC0..=0xDF => 2,
		0xE0..=0xEF => 3,
		0xF0..=0xF7 => 4,
		_ => 1,
	}
}

/// The Windows-1252 byte for the character that starts `bytes` (`?` when it has none or the bytes are not UTF-8), and how many bytes
/// the character takes. The documents hold UTF-8 and every builds still draws Windows-1252, so layout and the painters read this way.
#[inline(never)]
pub fn first_1252(bytes: &[u8]) -> (u8, usize) {
	let Some(&lead) = bytes.first() else {
		return (b'?', 0);
	};
	if lead < 0x80 {
		return (lead, 1);
	}
	let n = seq_len(lead);
	let c = bytes
		.get(..n)
		.and_then(|b| core::str::from_utf8(b).ok())
		.and_then(|t| t.chars().next());
	(c.and_then(cp1252::from_char).unwrap_or(b'?'), n)
}

/// Writes Windows-1252 `src` as UTF-8 at the start of `out`, which must hold three times as many bytes (a Windows-1252 byte is at most three bytes of UTF-8), and returns what it wrote.
pub fn widen_1252<'a>(src: &[u8], out: &'a mut [u8]) -> &'a [u8] {
	let mut n = 0usize;
	for &b in src {
		let mut one = [0u8; 4];
		let bytes = cp1252::to_char(b).encode_utf8(&mut one).as_bytes();
		let Some(dst) = out.get_mut(n..n + bytes.len()) else {
			break;
		};
		dst.copy_from_slice(bytes);
		n += bytes.len();
	}
	out.get(..n).unwrap_or(&[])
}

/// Turns the UTF-8 in `buf[..n]` into Windows-1252 in place and returns `(written, consumed)`. A character that has no Windows-1252
/// form becomes `?`. A character cut off at the end of `buf[..n]` is left for the next call: `consumed` stops before it.
pub fn narrow_in_place(buf: &mut [u8], n: usize) -> (usize, usize) {
	let (mut r, mut w) = (0usize, 0usize);
	while r < n {
		let Some(&b) = buf.get(r) else {
			break;
		};
		let (c, len) = if b < 0x80 {
			(b, 1)
		} else {
			let len = seq_len(b);
			if r + len > n {
				break;
			}
			first_1252(buf.get(r..).unwrap_or(&[]))
		};
		if let Some(slot) = buf.get_mut(w) {
			*slot = c;
		}
		w += 1;
		r += len;
	}
	(w, r)
}
