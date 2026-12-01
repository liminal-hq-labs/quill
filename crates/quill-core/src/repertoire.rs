// What a build draws for a character: itself, a composed letter, nothing, or a placeholder (CORE-213, CORE-214, CORE-226, CORE-227).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A story holds UTF-8 (CORE-103) and every build draws only part of Unicode. [`show`] says, for one character at a
//! build's [`Level`], what to draw; [`step`] does the same for the first cluster of a run of UTF-8 bytes, so a base letter and
//! its combining mark that make a Windows-1252 letter are drawn as that letter ([`Show::Composed`], CORE-214) and an emoji
//! sequence is drawn as one box ([`Show::Placeholder`], CORE-227). The layout and every painter go through these two, so what
//! is measured is what is drawn.
//!
//! The tables are asked through [`ReadStore::uni`], so a build that keeps them in a resource (Windows 3.x) links none of them.
//! ASCII never asks: it is one byte, one cluster, and its break class is a `match`.

use quill_text::breaks::Brk;
use quill_text::cluster::{self, Class};
use quill_text::unitab::Query;
use quill_text::{cp1252, utf8::seq_len};

use crate::store::ReadStore;

/// How a build draws a character.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Show {
	/// The Windows-1252 byte, whatever the build: a text cell turns it into CP437 as it always did (`quill_grid::cell`). ASCII is
	/// always itself, control characters included (the layout and the painters give them their meaning first).
	Byte(u8),
	/// The font draws this code point (GTK and WinUI, `Level::Unicode`).
	Glyph(char),
	/// A base letter and a combining mark drawn as one Windows-1252 letter: the byte is as [`Show::Byte`]'s.
	Composed(u8),
	/// A format character: no ink and no advance.
	Invisible,
	/// A box (or, in a text cell, the shaded block unless CP437 has the character: `quill_grid::cell`) labelled with this code point.
	Placeholder(char),
}

/// What a build can draw (the first draft's L0, L1 and L3; code pages and shaping are later).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Level {
	/// The DOS text screen and the terminal: CP437, one cell a cluster.
	Cells437,
	/// Windows 3.x, Windows 95 and DOS graphics: Windows-1252.
	Ansi1252,
	/// GTK and WinUI: every code point a font has (the fonts say which).
	Unicode,
}

/// Script flag: a script drawn as placeholders in v1 (it needs shaping or bidirectional reordering).
const SHAPING: u32 = 1;
/// Script flag: a format character that draws nothing.
const INVISIBLE: u32 = 2;

/// One thing a painter draws: what to show, the bytes of text it covers, and how it breaks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Item {
	/// How to draw it.
	pub show: Show,
	/// The bytes of the story it covers: a character, or a composed pair, or an emoji sequence.
	pub len: u8,
	/// The line-break class of its first character.
	pub brk: Brk,
	/// It is a combining mark, a joiner or a variation selector: it belongs to the cluster before it, so a line does not break here.
	pub joined: bool,
}

/// An [`Item`] in one number, which the layout's loops pass in registers (a struct with a `Show` in it makes them keep it in memory, and
/// every character pays for that): bits 0 to 2 say what to draw (0 a byte, 1 a glyph, 2 a composed letter, 3 nothing, 4 a box), bits 8 to
/// 39 are its byte or code point, 40 to 47 its length, 48 to 55 its break class and bit 56 whether it joins the one before.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Packed(u64);

#[allow(clippy::len_without_is_empty)]
impl Packed {
	/// An ASCII character of break class `brk`.
	#[inline(always)]
	pub const fn ascii(b: u8, brk: Brk) -> Packed {
		Packed((b as u64) << 8 | 1 << 40 | (brk as u64) << 48)
	}

	/// `item` packed.
	pub fn of(item: Item) -> Packed {
		let (tag, payload) = match item.show {
			Show::Byte(b) => (0, u64::from(b)),
			Show::Glyph(c) => (1, u64::from(u32::from(c))),
			Show::Composed(b) => (2, u64::from(b)),
			Show::Invisible => (3, 0),
			Show::Placeholder(c) => (4, u64::from(u32::from(c))),
		};
		Packed(
			tag | payload << 8
				| u64::from(item.len) << 40
				| (item.brk as u64) << 48
				| u64::from(item.joined) << 56,
		)
	}

	/// The bytes of the story it covers.
	#[inline(always)]
	pub const fn len(self) -> usize {
		(self.0 >> 40 & 0xFF) as usize
	}

	/// The Windows-1252 byte it is drawn as (the byte itself or the composed letter) as a number below 256, or 256 when it is no byte.
	#[inline(always)]
	pub const fn byte(self) -> u16 {
		let tag = self.0 & 7;
		if tag == 0 || tag == 2 {
			(self.0 >> 8 & 0xFF) as u16
		} else {
			0x100
		}
	}

	/// Its break class, as the number of its [`Brk`].
	#[inline(always)]
	pub const fn brk(self) -> u8 {
		(self.0 >> 48 & 0xFF) as u8
	}

	/// Whether it joins the item before it.
	#[inline(always)]
	pub const fn joined(self) -> bool {
		self.0 >> 56 != 0
	}

	/// How to draw it.
	pub fn show(self) -> Show {
		let payload = (self.0 >> 8 & 0xFFFF_FFFF) as u32;
		let wide = char::from_u32(payload).unwrap_or('\u{FFFD}');
		match self.0 & 7 {
			0 => Show::Byte(payload as u8),
			1 => Show::Glyph(wide),
			2 => Show::Composed(payload as u8),
			3 => Show::Invisible,
			_ => Show::Placeholder(wide),
		}
	}
}

/// The line-break class of an ASCII character: the same table `quill-text` has, as a `match` so the common case reads none.
/// A tab is not a break (a tab stop is its own segment).
#[inline(always)]
pub fn ascii_brk(b: u8) -> Brk {
	// Letters, nearly every character of a line, first.
	if b.wrapping_sub(b'a') < 26 {
		return Brk::Other;
	}
	match b {
		b' ' => Brk::Space,
		b'-' | b'|' => Brk::After,
		b'(' | b'[' | b'{' => Brk::Open,
		b'!' | b')' | b',' | b'.' | b':' | b';' | b'?' | b']' | b'}' => Brk::Close,
		_ => Brk::Other,
	}
}

/// The line-break class of a character that Windows-1252 has above ASCII, by its byte there (the Latin-1 letters are the same number; the
/// en and em dash are 0x96 and 0x97, and the two low quotes 0x82 and 0x84 open).
#[inline(always)]
pub fn latin1_brk(b: u8) -> Brk {
	match b {
		0xA0 => Brk::Glue,
		0xAD | 0x96 | 0x97 => Brk::After,
		0xA1 | 0xBF | 0x82 | 0x84 => Brk::Open,
		_ => Brk::Other,
	}
}

/// The cluster class of `c`.
pub fn class<S: ReadStore + ?Sized>(s: &S, c: char) -> Class {
	let n = u32::from(c);
	if n < 0x80 {
		return if n < 0x20 || n == 0x7F {
			Class::Control
		} else {
			Class::Other
		};
	}
	Class::from_u8(s.uni(Query::Cluster(c)) as u8)
}

/// The line-break class of `c`.
pub fn brk<S: ReadStore + ?Sized>(s: &S, c: char) -> Brk {
	let n = u32::from(c);
	if n < 0x80 {
		return ascii_brk(n as u8);
	}
	Brk::from_u8(s.uni(Query::Brk(c)) as u8)
}

/// The script flags of `c` (0 for ASCII): bit 0 draws as placeholders, bit 1 draws nothing.
fn flags<S: ReadStore + ?Sized>(s: &S, c: char) -> u32 {
	if u32::from(c) < 0x80 {
		0
	} else {
		s.uni(Query::Script(c))
	}
}

/// The number of the Unicode block of `c` (0 for any block without a name here), for the status line.
pub fn block<S: ReadStore + ?Sized>(s: &S, c: char) -> u8 {
	s.uni(Query::Block(c)) as u8
}

/// True when a build at `level` draws `c` as a box: it has no glyph for it and it does not draw nothing.
pub fn is_placeholder<S: ReadStore + ?Sized>(s: &S, level: Level, c: char) -> bool {
	matches!(show(s, level, c), Show::Placeholder(_))
}

/// How a build at `level` draws `c` on its own.
pub fn show<S: ReadStore + ?Sized>(s: &S, level: Level, c: char) -> Show {
	let n = u32::from(c);
	if n < 0x80 {
		return Show::Byte(n as u8);
	}
	// What Windows-1252 has is drawn as it always was, a soft hyphen and a no-break space included.
	if let Some(b) = cp1252::from_char(c) {
		return if level == Level::Unicode {
			Show::Glyph(c)
		} else {
			Show::Byte(b)
		};
	}
	let f = flags(s, c);
	if f & INVISIBLE != 0 {
		return Show::Invisible;
	}
	if f & SHAPING != 0 {
		return Show::Placeholder(c);
	}
	match level {
		// One cell a cluster: a mark joins the cell before it and shows nothing of its own.
		Level::Cells437 if matches!(class(s, c), Class::Extend | Class::Zwj) => Show::Invisible,
		Level::Cells437 | Level::Ansi1252 => Show::Placeholder(c),
		Level::Unicode => Show::Glyph(c),
	}
}

/// The character at the start of `bytes` and its length, or `None` when it is empty or starts a character it does not hold whole. A story
/// is valid UTF-8 (every way in takes a `&str`), so only the lengths are checked, not the overlong forms a damaged file could hold.
pub fn decode(bytes: &[u8]) -> Option<(char, usize)> {
	let lead = u32::from(*bytes.first()?);
	if lead < 0x80 {
		return char::from_u32(lead).map(|c| (c, 1));
	}
	let n = seq_len(lead as u8);
	if n == 1 {
		return None;
	}
	let mut value = lead & (0x7F >> n);
	for i in 1..n {
		let next = u32::from(*bytes.get(i)?);
		if next & 0xC0 != 0x80 {
			return None;
		}
		value = (value << 6) | (next & 0x3F);
	}
	char::from_u32(value).map(|c| (c, n))
}

/// The first item of `bytes`, a run of UTF-8 that starts on a character. It reads what follows the first character to see whether a
/// mark composes with it or an emoji sequence goes on, so `bytes` should hold at least the rest of the cluster (32 bytes do).
/// Bytes that are not UTF-8 give a `?`, so a damaged story still lays out.
pub fn step<S: ReadStore + ?Sized>(s: &S, level: Level, bytes: &[u8]) -> Item {
	let Some((c, n)) = decode(bytes) else {
		return Item {
			show: Show::Byte(b'?'),
			len: 1,
			brk: Brk::Other,
			joined: false,
		};
	};
	let shown = show(s, level, c);
	// A character Windows-1252 has is no mark and starts no emoji sequence (the signs `©` and `®` aside, and a mark or a format character
	// after it could still join it): when nothing of that kind follows, its break class is a few comparisons and no table is read.
	if let (Show::Byte(b), true) = (shown, n > 1) {
		let after = decode(bytes.get(n..).unwrap_or(&[])).map_or(0, |(next, _)| u32::from(next));
		if after < 0x300 {
			return Item {
				show: shown,
				len: n as u8,
				brk: latin1_brk(b),
				joined: false,
			};
		}
	}
	let first = class(s, c);
	let mut item = Item {
		show: shown,
		len: n as u8,
		brk: brk(s, c),
		joined: matches!(first, Class::Extend | Class::Zwj),
	};
	let rest = bytes.get(n..).unwrap_or(&[]);
	let Some((second, n2)) = decode(rest).filter(|(next, _)| u32::from(*next) >= 0x80) else {
		return item;
	};
	let odd = first == Class::Regional;
	if matches!(first, Class::Pictographic | Class::Regional)
		&& cluster::joins_class(first, class(s, second), odd)
	{
		// An emoji sequence (a ZWJ family, a skin tone, a flag, a presentation selector) is one box labelled with its first code point.
		item.show = Show::Placeholder(c);
		item.len = whole(s, bytes, n, first, odd);
		return item;
	}
	// A digit, `#` or `*` with U+FE0F and U+20E3 is a keycap.
	if u32::from(c) < 0x80 && second == '\u{FE0F}' {
		if let Some(('\u{20E3}', n3)) = decode(rest.get(n2..).unwrap_or(&[])) {
			item.show = Show::Placeholder(c);
			item.len = (n + n2 + n3) as u8;
			return item;
		}
	}
	if let Some(letter) = char::from_u32(s.uni(Query::Compose(c, second))).filter(|l| *l != '\0') {
		let more = decode(rest.get(n2..).unwrap_or(&[]))
			.is_some_and(|(next, _)| cluster::joins_class(Class::Extend, class(s, next), false));
		if let (Some(b), false) = (cp1252::from_char(letter), more) {
			item.show = Show::Composed(b);
			item.len = (n + n2) as u8;
		}
	}
	item
}

/// How many bytes of `bytes` the cluster that starts with the emoji base of class `first` (of `n` bytes) takes.
fn whole<S: ReadStore + ?Sized>(s: &S, bytes: &[u8], n: usize, first: Class, odd: bool) -> u8 {
	let (mut at, mut prev, mut odd) = (n, first, odd);
	while let Some((next, len)) = bytes.get(at..).and_then(decode) {
		let k = class(s, next);
		if !cluster::joins_class(prev, k, odd) || at + len > usize::from(u8::MAX) {
			break;
		}
		odd = k == Class::Regional && !odd;
		prev = k;
		at += len;
	}
	at as u8
}

impl<const PC: usize, const BC: usize, const UC: usize> crate::text::Text<PC, BC, UC> {
	/// How many characters of the story a build at `level` draws as a box: what the open message counts. `own_glyph` says that the build
	/// has a glyph of its own for a character the layout calls a placeholder (CP437's Greek in a text cell). ASCII is skipped a block at a
	/// time, so a document of plain text costs one pass over its bytes.
	pub fn count_placeholders<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		level: Level,
		own_glyph: impl Fn(char) -> bool,
	) -> u32 {
		let (mut at, mut count) = (0u32, 0u32);
		let mut buf = [0u8; 96];
		while at < self.len() {
			let n = self.read(s, at, &mut buf);
			if n == 0 {
				break;
			}
			// Stop before a character the block cuts.
			let mut end = n;
			if at + (n as u32) < self.len() {
				for back in 1..=3usize.min(n) {
					let Some(&b) = buf.get(n - back) else { break };
					if b & 0xC0 != 0x80 {
						if (n - back) + seq_len(b) > n {
							end = n - back;
						}
						break;
					}
				}
			}
			if end == 0 {
				end = n;
			}
			let mut i = 0;
			while i < end {
				let b = buf.get(i).copied().unwrap_or(0);
				if b < 0x80 {
					i += 1;
					continue;
				}
				match buf.get(i..end).and_then(decode) {
					Some((c, len)) => {
						count += u32::from(is_placeholder(s, level, c) && !own_glyph(c));
						i += len;
					}
					None => i += 1,
				}
			}
			at += end as u32;
		}
		count
	}
}
