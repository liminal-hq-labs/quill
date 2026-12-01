// Where a line may break: a UAX #14 subset (CORE-215).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Seven classes folded from `LineBreak.txt`, and one rule over a pair of them. A line may break after a space, after
//! U+200B, after a hyphen or dash, and before and after a CJK ideograph, kana or Hangul syllable, except before closing
//! punctuation and after opening punctuation; never at a no-break space, before a space, inside a cluster (the caller
//! checks that with [`cluster`](crate::cluster)) or in the middle of a run of letters.
//!
//! Where it differs from UAX #14, and why: a break after closing punctuation, a break between numbers and the quotes,
//! the rule that opening punctuation keeps a space after it with it, and a break before a word joiner after a space are
//! all left out; they matter to scripts and typesetting the v1 build does not do. `LineBreakTest.txt` is checked on the
//! lines made only of the classes the rule answers exactly (see `tests/ucd/LineBreakTest.txt`).

use crate::unitab::{lookup, pack as r, Seq};

/// A character's part in line breaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Brk {
	/// Anything else: a letter, a digit, a symbol. Joins its neighbours.
	Other = 0,
	/// A space (SP) or U+200B (ZW): no break before it, a break after the run of them.
	Space = 1,
	/// A hyphen or dash (HY, BA, B2): no break before it, a break after it.
	After = 2,
	/// An ideograph, kana or Hangul syllable (ID, CJ, H2, H3, JL, JV, JT): a break before and after.
	Ideo = 3,
	/// Closing punctuation (CL, CP, NS, EX, IS): no break before it.
	Close = 4,
	/// Opening punctuation (OP): no break after it.
	Open = 5,
	/// A no-break space or a joiner (GL, WJ, ZWJ): no break either side, except after a space or a hyphen.
	Glue = 6,
}

impl Brk {
	/// The class with this number (a `Query::Brk` answer); `Other` for any other number.
	pub fn from_u8(value: u8) -> Brk {
		const ALL: [Brk; 7] = [
			Brk::Other,
			Brk::Space,
			Brk::After,
			Brk::Ideo,
			Brk::Close,
			Brk::Open,
			Brk::Glue,
		];
		ALL.get(usize::from(value)).copied().unwrap_or(Brk::Other)
	}
}

// BEGIN GENERATED RANGES (scripts/gen-unicode.py)
/// Start of each run of code points with one line-break class, and the class (`Brk`).
#[rustfmt::skip]
pub(crate) const RANGES: [u32; 360] = [
	r(0x0000, 0), r(0x0009, 2), r(0x000A, 0), r(0x0020, 1), r(0x0021, 4),
	r(0x0022, 0), r(0x0028, 5), r(0x0029, 4), r(0x002A, 0), r(0x002C, 4),
	r(0x002D, 2), r(0x002E, 4), r(0x002F, 0), r(0x003A, 4), r(0x003C, 0),
	r(0x003F, 4), r(0x0040, 0), r(0x005B, 5), r(0x005C, 0), r(0x005D, 4),
	r(0x005E, 0), r(0x007B, 5), r(0x007C, 2), r(0x007D, 4), r(0x007E, 0),
	r(0x00A0, 6), r(0x00A1, 5), r(0x00A2, 0), r(0x00AD, 2), r(0x00AE, 0),
	r(0x00BF, 5), r(0x00C0, 0), r(0x034F, 6), r(0x0350, 0), r(0x035C, 6),
	r(0x0363, 0), r(0x037E, 4), r(0x037F, 0), r(0x0589, 4), r(0x058A, 2),
	r(0x058B, 0), r(0x060C, 4), r(0x060D, 0), r(0x061B, 4), r(0x061C, 0),
	r(0x061F, 4), r(0x0620, 0), r(0x0964, 2), r(0x0966, 0), r(0x1100, 3),
	r(0x1200, 0), r(0x16EB, 2), r(0x16EE, 0), r(0x1735, 2), r(0x1737, 0),
	r(0x1802, 4), r(0x1804, 0), r(0x1805, 2), r(0x1806, 0), r(0x1DCD, 6),
	r(0x1DCE, 0), r(0x1DFC, 6), r(0x1DFD, 0), r(0x2000, 2), r(0x2007, 6),
	r(0x2008, 2), r(0x200B, 1), r(0x200C, 0), r(0x200D, 6), r(0x200E, 0),
	r(0x2010, 2), r(0x2011, 6), r(0x2012, 2), r(0x2015, 0), r(0x201A, 5),
	r(0x201B, 0), r(0x201E, 5), r(0x201F, 0), r(0x2027, 2), r(0x2028, 0),
	r(0x202F, 6), r(0x2030, 0), r(0x203C, 4), r(0x203E, 0), r(0x2044, 4),
	r(0x2045, 5), r(0x2046, 4), r(0x204A, 0), r(0x2056, 2), r(0x2057, 0),
	r(0x2058, 2), r(0x205C, 0), r(0x205D, 2), r(0x2060, 6), r(0x2061, 0),
	r(0x207D, 5), r(0x207E, 4), r(0x207F, 0), r(0x208D, 5), r(0x208E, 4),
	r(0x208F, 0), r(0x2E0E, 2), r(0x2E16, 0), r(0x2E17, 2), r(0x2E18, 5),
	r(0x2E19, 2), r(0x2E1A, 0), r(0x2E22, 5), r(0x2E23, 4), r(0x2E24, 5),
	r(0x2E25, 4), r(0x2E26, 5), r(0x2E27, 4), r(0x2E28, 5), r(0x2E29, 4),
	r(0x2E2A, 2), r(0x2E2E, 4), r(0x2E2F, 0), r(0x2E30, 2), r(0x2E32, 0),
	r(0x2E33, 2), r(0x2E35, 0), r(0x2E3A, 2), r(0x2E3F, 0), r(0x2E40, 2),
	r(0x2E42, 5), r(0x2E43, 2), r(0x2E4B, 0), r(0x2E4C, 2), r(0x2E4D, 0),
	r(0x2E4E, 2), r(0x2E50, 0), r(0x2E53, 4), r(0x2E55, 5), r(0x2E56, 4),
	r(0x2E57, 5), r(0x2E58, 4), r(0x2E59, 5), r(0x2E5A, 4), r(0x2E5B, 5),
	r(0x2E5C, 4), r(0x2E5D, 2), r(0x2E5E, 0), r(0x2E80, 3), r(0x2E9A, 0),
	r(0x2E9B, 3), r(0x2EF4, 0), r(0x2F00, 3), r(0x2FD6, 0), r(0x2FF0, 3),
	r(0x3000, 2), r(0x3001, 4), r(0x3003, 3), r(0x3005, 4), r(0x3006, 3),
	r(0x3008, 5), r(0x3009, 4), r(0x300A, 5), r(0x300B, 4), r(0x300C, 5),
	r(0x300D, 4), r(0x300E, 5), r(0x300F, 4), r(0x3010, 5), r(0x3011, 4),
	r(0x3012, 3), r(0x3014, 5), r(0x3015, 4), r(0x3016, 5), r(0x3017, 4),
	r(0x3018, 5), r(0x3019, 4), r(0x301A, 5), r(0x301B, 4), r(0x301D, 5),
	r(0x301E, 4), r(0x3020, 3), r(0x302A, 0), r(0x3030, 3), r(0x3035, 0),
	r(0x3036, 3), r(0x303B, 4), r(0x303D, 3), r(0x3040, 0), r(0x3041, 3),
	r(0x3097, 0), r(0x309B, 4), r(0x309F, 3), r(0x30A0, 4), r(0x30A1, 3),
	r(0x30FB, 4), r(0x30FC, 3), r(0x30FD, 4), r(0x30FF, 3), r(0x3100, 0),
	r(0x3105, 3), r(0x3130, 0), r(0x3131, 3), r(0x318F, 0), r(0x3190, 3),
	r(0x31E6, 0), r(0x31EF, 3), r(0x321F, 0), r(0x3220, 3), r(0x3248, 0),
	r(0x3250, 3), r(0x4DC0, 0), r(0x4E00, 3), r(0xA000, 0), r(0xA92E, 2),
	r(0xA92F, 0), r(0xA960, 3), r(0xA97D, 0), r(0xA9CF, 2), r(0xA9D0, 0),
	r(0xAC00, 3), r(0xD7A4, 0), r(0xD7B0, 3), r(0xD7C7, 0), r(0xD7CB, 3),
	r(0xD7FC, 0), r(0xF900, 3), r(0xFA6E, 0), r(0xFA70, 3), r(0xFADA, 0),
	r(0xFD3E, 4), r(0xFD3F, 5), r(0xFD40, 0), r(0xFE10, 4), r(0xFE17, 5),
	r(0xFE18, 4), r(0xFE19, 0), r(0xFE20, 6), r(0xFE21, 0), r(0xFE22, 6),
	r(0xFE23, 0), r(0xFE24, 6), r(0xFE25, 0), r(0xFE26, 6), r(0xFE28, 0),
	r(0xFE29, 6), r(0xFE2A, 0), r(0xFE2B, 6), r(0xFE2C, 0), r(0xFE2D, 6),
	r(0xFE2F, 0), r(0xFE30, 3), r(0xFE35, 5), r(0xFE36, 4), r(0xFE37, 5),
	r(0xFE38, 4), r(0xFE39, 5), r(0xFE3A, 4), r(0xFE3B, 5), r(0xFE3C, 4),
	r(0xFE3D, 5), r(0xFE3E, 4), r(0xFE3F, 5), r(0xFE40, 4), r(0xFE41, 5),
	r(0xFE42, 4), r(0xFE43, 5), r(0xFE44, 4), r(0xFE45, 3), r(0xFE47, 5),
	r(0xFE48, 4), r(0xFE49, 3), r(0xFE50, 4), r(0xFE51, 3), r(0xFE52, 4),
	r(0xFE53, 0), r(0xFE54, 4), r(0xFE58, 3), r(0xFE59, 5), r(0xFE5A, 4),
	r(0xFE5B, 5), r(0xFE5C, 4), r(0xFE5D, 5), r(0xFE5E, 4), r(0xFE5F, 3),
	r(0xFE67, 0), r(0xFE68, 3), r(0xFE69, 0), r(0xFE6B, 3), r(0xFE6C, 0),
	r(0xFEFF, 6), r(0xFF00, 0), r(0xFF01, 4), r(0xFF02, 3), r(0xFF04, 0),
	r(0xFF06, 3), r(0xFF08, 5), r(0xFF09, 4), r(0xFF0A, 3), r(0xFF0C, 4),
	r(0xFF0D, 3), r(0xFF0E, 4), r(0xFF0F, 3), r(0xFF1A, 4), r(0xFF1C, 3),
	r(0xFF1F, 4), r(0xFF20, 3), r(0xFF3B, 5), r(0xFF3C, 3), r(0xFF3D, 4),
	r(0xFF3E, 3), r(0xFF5B, 5), r(0xFF5C, 3), r(0xFF5D, 4), r(0xFF5E, 3),
	r(0xFF5F, 5), r(0xFF60, 4), r(0xFF62, 5), r(0xFF63, 4), r(0xFF66, 3),
	r(0xFF9E, 4), r(0xFFA0, 3), r(0xFFBF, 0), r(0xFFC2, 3), r(0xFFC8, 0),
	r(0xFFCA, 3), r(0xFFD0, 0), r(0xFFD2, 3), r(0xFFD8, 0), r(0xFFDA, 3),
	r(0xFFDD, 0), r(0xFFE2, 3), r(0xFFE5, 0), r(0x10100, 2), r(0x10103, 0),
	r(0x16FE2, 4), r(0x16FE4, 0), r(0x1B000, 3), r(0x1B123, 0), r(0x1B132, 3),
	r(0x1B133, 0), r(0x1B150, 3), r(0x1B153, 0), r(0x1B155, 3), r(0x1B156, 0),
	r(0x1B164, 3), r(0x1B168, 0), r(0x20000, 3), r(0x2A6E0, 0), r(0x2A700, 3),
	r(0x2B73A, 0), r(0x2B740, 3), r(0x2B81E, 0), r(0x2B820, 3), r(0x2CEA2, 0),
	r(0x2CEB0, 3), r(0x2EBE1, 0), r(0x2EBF0, 3), r(0x2EE5E, 0), r(0x2F800, 3),
	r(0x2FA1E, 0), r(0x30000, 3), r(0x3134B, 0), r(0x31350, 3), r(0x323B0, 0),
];
// END GENERATED RANGES

pub(crate) fn brk_in(table: Seq<'_>, cp: u32) -> Brk {
	Brk::from_u8(lookup(table, cp))
}

/// The line-break class of `c`.
pub fn brk(c: char) -> Brk {
	brk_in(Seq::Words(&RANGES), u32::from(c))
}

/// Whether a line may break between a character of class `before` and one of class `after`. Out of line, so each program holds one copy
/// of its jump table (Windows 3.x keeps tables in the data segment).
#[inline(never)]
pub fn break_between(before: Brk, after: Brk) -> bool {
	match (before, after) {
		// Nothing breaks before a space or closing punctuation.
		(_, Brk::Space | Brk::Close) => false,
		// A hyphen or dash stays with what it follows, after a space aside.
		(_, Brk::After) => before == Brk::Space,
		// A no-break space or joiner stays put, after a space or a hyphen aside.
		(_, Brk::Glue) => matches!(before, Brk::Space | Brk::After),
		(Brk::Glue | Brk::Open, _) => false,
		(Brk::Space | Brk::After, _) => true,
		_ => before == Brk::Ideo || after == Brk::Ideo,
	}
}

/// Whether a line may break between `before` and `after`, two neighbouring characters.
pub fn can_break(before: char, after: char) -> bool {
	break_between(brk(before), brk(after))
}
