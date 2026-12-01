// Text positions that sit on a character boundary, and the checked reading and editing API over them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A [`Pos`] is a byte offset into a story that is known to start a character. Only this crate makes one from a number
//! ([`Text::check`] and [`Text::snap`]), so a caller that holds one never has to ask whether it splits a character.
//!
//! The text is UTF-8 (CORE-103): a character is one to four bytes and a position is a byte offset that starts one. Every entry
//! point still narrows to Windows-1252, so a story holds only characters that code page has until the doors open (WP-UNI-3 onward).
//! [`UTF8`] is the storage mode; the `_in` variants take it as a parameter so the tests can run the rules for Windows-1252 as well.

use core::ops::Range;

use quill_text::cp1252;

use crate::store::{ReadStore, Store};
use crate::text::Text;
use crate::{Error, Result};

/// True when a story holds UTF-8 rather than Windows-1252.
pub const UTF8: bool = true;

/// A byte offset into a story that starts a character (or is the story's end).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos(u32);

impl Pos {
	/// The offset in bytes, for the callers that have not moved to `Pos` yet.
	pub const fn raw(self) -> u32 {
		self.0
	}
}

/// True for a byte that continues a character rather than starting one.
const fn continues(b: u8, utf8: bool) -> bool {
	utf8 && b & 0xC0 == 0x80
}

/// The characters of a range, with the position each starts at.
pub struct Chars<'a, S: ReadStore + ?Sized, const PC: usize, const BC: usize, const UC: usize> {
	text: &'a Text<PC, BC, UC>,
	s: &'a S,
	at: u32,
	end: u32,
	utf8: bool,
}

impl<S: ReadStore + ?Sized, const PC: usize, const BC: usize, const UC: usize> Iterator
	for Chars<'_, S, PC, BC, UC>
{
	type Item = (Pos, char);

	fn next(&mut self) -> Option<(Pos, char)> {
		if self.at >= self.end {
			return None;
		}
		let at = Pos(self.at);
		let c = self.text.char_in(self.s, at, self.utf8)?;
		self.at += if self.utf8 { c.len_utf8() as u32 } else { 1 };
		Some((at, c))
	}
}

impl<const PC: usize, const BC: usize, const UC: usize> Text<PC, BC, UC> {
	/// The first position.
	pub const fn start(&self) -> Pos {
		Pos(0)
	}

	/// The position after the last character.
	pub const fn end(&self) -> Pos {
		Pos(self.len())
	}

	/// `raw` as a position, when it starts a character or is the end.
	pub fn check<S: ReadStore + ?Sized>(&self, s: &S, raw: u32) -> Option<Pos> {
		self.check_in(s, raw, UTF8)
	}

	/// `raw` as a position, rounded down to the start of the character it falls in and up to the end when it is past it.
	pub fn snap<S: ReadStore + ?Sized>(&self, s: &S, raw: u32) -> Pos {
		self.snap_in(s, raw, UTF8)
	}

	/// The start of the character after the one at `pos`, or `None` at the end.
	pub fn next<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<Pos> {
		self.next_in(s, pos, UTF8)
	}

	/// The start of the character before `pos`, or `None` at the start.
	pub fn prev<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<Pos> {
		self.prev_in(s, pos, UTF8)
	}

	/// The character at `pos`; `None` at the end. An inline object reads as U+0001.
	pub fn char_at<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<char> {
		self.char_in(s, pos, UTF8)
	}

	/// The character at the byte offset `raw`, for the callers that keep offsets as numbers (the caret, a line's start, a stored range):
	/// the character `raw` falls in, `None` at or past the end. It is [`Text::snap`] then [`Text::char_at`], so it never reads half a character.
	#[inline(never)]
	pub fn char_at_raw<S: ReadStore + ?Sized>(&self, s: &S, raw: u32) -> Option<char> {
		self.char_at(s, self.snap(s, raw))
	}

	/// The characters in `range`, each with its position.
	pub fn chars<'a, S: ReadStore + ?Sized>(
		&'a self,
		s: &'a S,
		range: Range<Pos>,
	) -> Chars<'a, S, PC, BC, UC> {
		self.chars_in(s, range, UTF8)
	}

	/// True when the story ends with a paragraph mark.
	pub fn ends_with_mark<S: ReadStore + ?Sized>(&self, s: &S) -> bool {
		// A paragraph mark is one byte, 0x0D, in Windows-1252 and in UTF-8, so no decoding (and no code page table) is needed.
		self.prev(s, self.end())
			.is_some_and(|p| self.read_byte(s, p.0) == Some(0x0D))
	}

	/// Writes the characters of `range` into `out` as UTF-8 and returns them as text, cut back to a whole character when `out` is short.
	pub fn read_str<'b, S: ReadStore + ?Sized>(
		&self,
		s: &S,
		range: Range<Pos>,
		out: &'b mut [u8],
	) -> &'b str {
		let mut n = 0usize;
		for (_, c) in self.chars(s, range) {
			let mut one = [0u8; 4];
			let bytes = c.encode_utf8(&mut one).as_bytes();
			let Some(dst) = out.get_mut(n..n + bytes.len()) else {
				break;
			};
			dst.copy_from_slice(bytes);
			n += bytes.len();
		}
		out.get(..n)
			.and_then(|done| core::str::from_utf8(done).ok())
			.unwrap_or("")
	}

	/// Inserts `text` at `pos`. Every character must be one Windows-1252 holds (the doors are still shut, CORE-103); otherwise
	/// `Err(Range)` or `Err(TooLarge)` and nothing changes.
	pub fn insert_str<S: Store + ?Sized>(
		&mut self,
		s: &mut S,
		pos: Pos,
		text: &str,
		cfmt: u16,
		pfmt: u16,
		label: u8,
	) -> Result<()> {
		if !text.chars().all(|c| cp1252::from_char(c).is_some()) {
			return Err(Error::Range);
		}
		self.insert(s, pos.0, text.as_bytes(), cfmt, pfmt, label)
	}

	/// Inserts UTF-8 `text` as it is, whatever the story's mode: how the tests put multi-byte characters in before the buffers hold UTF-8.
	#[doc(hidden)]
	pub fn insert_utf8_for_tests<S: Store + ?Sized>(
		&mut self,
		s: &mut S,
		pos: Pos,
		text: &str,
		label: u8,
	) -> Result<()> {
		self.insert(s, pos.0, text.as_bytes(), 0, 0, label)
	}

	/// Deletes the characters in `range`.
	pub fn delete_range<S: Store + ?Sized>(
		&mut self,
		s: &mut S,
		range: Range<Pos>,
		label: u8,
	) -> Result<()> {
		self.delete(
			s,
			range.start.0,
			range.end.0.saturating_sub(range.start.0),
			label,
		)
	}

	/// Sets the character format of the characters in `range`.
	pub fn set_cfmt_range<S: Store + ?Sized>(
		&mut self,
		s: &mut S,
		range: Range<Pos>,
		cfmt: u16,
		label: u8,
	) -> Result<()> {
		self.set_cfmt(
			s,
			range.start.0,
			range.end.0.saturating_sub(range.start.0),
			cfmt,
			label,
		)
	}

	/// Sets the paragraph format of the characters in `range`.
	pub fn set_pfmt_range<S: Store + ?Sized>(
		&mut self,
		s: &mut S,
		range: Range<Pos>,
		pfmt: u16,
		label: u8,
	) -> Result<()> {
		self.set_pfmt(
			s,
			range.start.0,
			range.end.0.saturating_sub(range.start.0),
			pfmt,
			label,
		)
	}

	// The same rules with the mode as a parameter: the public ones pass `UTF8`, the tests pass `true`.

	/// [`Text::check`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	pub fn check_in<S: ReadStore + ?Sized>(&self, s: &S, raw: u32, utf8: bool) -> Option<Pos> {
		if raw > self.len() {
			return None;
		}
		match self.read_byte(s, raw) {
			Some(b) if continues(b, utf8) => None,
			_ => Some(Pos(raw)),
		}
	}

	/// [`Text::snap`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	pub fn snap_in<S: ReadStore + ?Sized>(&self, s: &S, raw: u32, utf8: bool) -> Pos {
		let mut at = raw.min(self.len());
		while at > 0 && self.read_byte(s, at).is_some_and(|b| continues(b, utf8)) {
			at -= 1;
		}
		Pos(at)
	}

	/// [`Text::next`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	pub fn next_in<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos, utf8: bool) -> Option<Pos> {
		let len = self.len();
		if pos.0 >= len {
			return None;
		}
		let mut at = pos.0 + 1;
		while at < len && self.read_byte(s, at).is_some_and(|b| continues(b, utf8)) {
			at += 1;
		}
		Some(Pos(at))
	}

	/// [`Text::prev`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	pub fn prev_in<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos, utf8: bool) -> Option<Pos> {
		if pos.0 == 0 {
			return None;
		}
		Some(self.snap_in(s, pos.0 - 1, utf8))
	}

	/// [`Text::char_at`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	#[inline(never)]
	pub fn char_in<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos, utf8: bool) -> Option<char> {
		let first = self.read_byte(s, pos.0)?;
		if !utf8 {
			return Some(cp1252::to_char(first));
		}
		let want = match first {
			0x00..=0x7F => return Some(char::from(first)),
			0xC0..=0xDF => 2,
			0xE0..=0xEF => 3,
			0xF0..=0xF7 => 4,
			_ => return Some('\u{FFFD}'),
		};
		let mut buf = [0u8; 4];
		let got = self.read(s, pos.0, &mut buf);
		Some(
			buf.get(..want.min(got))
				.and_then(|b| core::str::from_utf8(b).ok())
				.and_then(|t| t.chars().next())
				.unwrap_or('\u{FFFD}'),
		)
	}

	/// [`Text::chars`] for a story holding UTF-8 when `utf8`.
	#[doc(hidden)]
	pub fn chars_in<'a, S: ReadStore + ?Sized>(
		&'a self,
		s: &'a S,
		range: Range<Pos>,
		utf8: bool,
	) -> Chars<'a, S, PC, BC, UC> {
		Chars {
			text: self,
			s,
			at: range.start.0,
			end: range.end.0.min(self.len()),
			utf8,
		}
	}
}
