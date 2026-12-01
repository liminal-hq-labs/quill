// Grapheme clusters: which characters join the one before (CORE-212).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A cluster is a base character followed by any number of combining marks, variation selectors, emoji modifiers and
//! tags, a ZWJ with the pictographic after it, or a pair of regional indicators. This is UAX #29's extended grapheme
//! cluster without the rules for Hangul jamo, Prepend characters and Indic conjuncts, which only the later scripts need.
//! The table is generated from `GraphemeBreakProperty.txt` and `emoji-data.txt`.
//!
//! [`joins`] takes two neighbours, so it cannot look behind a ZWJ: a ZWJ joins any pictographic after it, where UAX #29
//! needs a pictographic before the ZWJ too. A caller walking a string keeps a count of the regional indicators it has
//! seen in a row and passes whether that count is odd.

use crate::unitab::{lookup, pack as r, Seq};

/// What a character does to the cluster around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
	/// Anything else: it starts a cluster.
	Other = 0,
	/// A combining mark (Mn and Me, and a spacing mark of a script drawn in v1), a variation selector, an emoji modifier,
	/// a tag character or U+200C: it joins the character before.
	Extend = 1,
	/// U+200D ZERO WIDTH JOINER.
	Zwj = 2,
	/// A regional indicator, U+1F1E6 to U+1F1FF.
	Regional = 3,
	/// Extended_Pictographic, an emoji or a symbol that has one.
	Pictographic = 4,
	/// CR, LF and the control and format characters: never joined, and nothing joins to them.
	Control = 5,
}

impl Class {
	/// The class with this number (an [`unitab::Query::Cluster`] answer); [`Class::Other`] for any other number.
	pub fn from_u8(value: u8) -> Class {
		const ALL: [Class; 6] = [
			Class::Other,
			Class::Extend,
			Class::Zwj,
			Class::Regional,
			Class::Pictographic,
			Class::Control,
		];
		ALL.get(usize::from(value)).copied().unwrap_or(Class::Other)
	}
}

// BEGIN GENERATED RANGES (scripts/gen-unicode.py)
/// Start of each run of code points with one cluster class, and the class (`Class`).
#[rustfmt::skip]
pub(crate) const RANGES: [u32; 202] = [
	r(0x0000, 5), r(0x0020, 0), r(0x007F, 5), r(0x00A0, 0), r(0x00A9, 4),
	r(0x00AA, 0), r(0x00AD, 5), r(0x00AE, 4), r(0x00AF, 0), r(0x0300, 1),
	r(0x0370, 0), r(0x0483, 1), r(0x048A, 0), r(0x064B, 1), r(0x0656, 0),
	r(0x0670, 1), r(0x0671, 0), r(0x0951, 1), r(0x0955, 0), r(0x1AB0, 1),
	r(0x1ACF, 0), r(0x1CD0, 1), r(0x1CD3, 0), r(0x1CD4, 1), r(0x1CE1, 0),
	r(0x1CE2, 1), r(0x1CE9, 0), r(0x1CED, 1), r(0x1CEE, 0), r(0x1CF4, 1),
	r(0x1CF5, 0), r(0x1CF8, 1), r(0x1CFA, 0), r(0x1DC0, 1), r(0x1E00, 0),
	r(0x200B, 5), r(0x200C, 1), r(0x200D, 2), r(0x200E, 5), r(0x2010, 0),
	r(0x2028, 5), r(0x202F, 0), r(0x203C, 4), r(0x203D, 0), r(0x2049, 4),
	r(0x204A, 0), r(0x2060, 5), r(0x2065, 0), r(0x2066, 5), r(0x2070, 0),
	r(0x20D0, 1), r(0x20F1, 0), r(0x2122, 4), r(0x2123, 0), r(0x2139, 4),
	r(0x213A, 0), r(0x2190, 4), r(0x242A, 0), r(0x2440, 4), r(0x244B, 0),
	r(0x2460, 4), r(0x2800, 0), r(0x2900, 4), r(0x2B74, 0), r(0x2B76, 4),
	r(0x2B96, 0), r(0x2B97, 4), r(0x2C00, 0), r(0x2DE0, 1), r(0x2E00, 0),
	r(0x302A, 1), r(0x3030, 4), r(0x3031, 0), r(0x303D, 4), r(0x303E, 0),
	r(0x3099, 1), r(0x309B, 0), r(0x3297, 4), r(0x3298, 0), r(0x3299, 4),
	r(0x329A, 0), r(0xA66F, 1), r(0xA673, 0), r(0xA674, 1), r(0xA67E, 0),
	r(0xA69E, 1), r(0xA6A0, 0), r(0xFE00, 1), r(0xFE10, 0), r(0xFE20, 1),
	r(0xFE30, 0), r(0xFEFF, 5), r(0xFF00, 0), r(0xFF9E, 1), r(0xFFA0, 0),
	r(0xFFF9, 5), r(0xFFFC, 0), r(0x101FD, 1), r(0x101FE, 0), r(0x102E0, 1),
	r(0x102E1, 0), r(0x1133B, 1), r(0x1133C, 0), r(0x16FF0, 1), r(0x16FF2, 0),
	r(0x1BCA0, 5), r(0x1BCA4, 0), r(0x1CF00, 1), r(0x1CF2E, 0), r(0x1CF30, 1),
	r(0x1CF47, 0), r(0x1D165, 1), r(0x1D16A, 0), r(0x1D16D, 1), r(0x1D173, 5),
	r(0x1D17B, 1), r(0x1D183, 0), r(0x1D185, 1), r(0x1D18C, 0), r(0x1D1AA, 1),
	r(0x1D1AE, 0), r(0x1D242, 1), r(0x1D245, 0), r(0x1E08F, 1), r(0x1E090, 0),
	r(0x1F000, 4), r(0x1F02C, 0), r(0x1F030, 4), r(0x1F094, 0), r(0x1F0A0, 4),
	r(0x1F0AF, 0), r(0x1F0B1, 4), r(0x1F0C0, 0), r(0x1F0C1, 4), r(0x1F0D0, 0),
	r(0x1F0D1, 4), r(0x1F0F6, 0), r(0x1F100, 4), r(0x1F1AE, 0), r(0x1F1E6, 3),
	r(0x1F200, 4), r(0x1F203, 0), r(0x1F210, 4), r(0x1F23C, 0), r(0x1F240, 4),
	r(0x1F249, 0), r(0x1F250, 4), r(0x1F252, 0), r(0x1F260, 4), r(0x1F266, 0),
	r(0x1F300, 4), r(0x1F3FB, 1), r(0x1F400, 4), r(0x1F6D8, 0), r(0x1F6DC, 4),
	r(0x1F6ED, 0), r(0x1F6F0, 4), r(0x1F6FD, 0), r(0x1F700, 4), r(0x1F777, 0),
	r(0x1F77B, 4), r(0x1F7DA, 0), r(0x1F7E0, 4), r(0x1F7EC, 0), r(0x1F7F0, 4),
	r(0x1F7F1, 0), r(0x1F800, 4), r(0x1F80C, 0), r(0x1F810, 4), r(0x1F848, 0),
	r(0x1F850, 4), r(0x1F85A, 0), r(0x1F860, 4), r(0x1F888, 0), r(0x1F890, 4),
	r(0x1F8AE, 0), r(0x1F8B0, 4), r(0x1F8BC, 0), r(0x1F8C0, 4), r(0x1F8C2, 0),
	r(0x1F900, 4), r(0x1FA54, 0), r(0x1FA60, 4), r(0x1FA6E, 0), r(0x1FA70, 4),
	r(0x1FA7D, 0), r(0x1FA80, 4), r(0x1FA8A, 0), r(0x1FA8F, 4), r(0x1FAC7, 0),
	r(0x1FACE, 4), r(0x1FADD, 0), r(0x1FADF, 4), r(0x1FAEA, 0), r(0x1FAF0, 4),
	r(0x1FAF9, 0), r(0xE0001, 5), r(0xE0002, 0), r(0xE0020, 1), r(0xE0080, 0),
	r(0xE0100, 1), r(0xE01F0, 0),
];
// END GENERATED RANGES

pub(crate) fn class_in(table: Seq<'_>, cp: u32) -> Class {
	Class::from_u8(lookup(table, cp))
}

/// The cluster class of `c`.
pub fn class(c: char) -> Class {
	class_in(Seq::Words(&RANGES), u32::from(c))
}

/// Whether `c` joins the cluster before it on its own: a combining mark, a variation selector, an emoji modifier, a tag.
pub fn is_extend(c: char) -> bool {
	class(c) == Class::Extend
}

/// Whether `c` is a regional indicator.
pub fn is_regional(c: char) -> bool {
	class(c) == Class::Regional
}

/// Whether `c` is Extended_Pictographic.
pub fn is_pictographic(c: char) -> bool {
	class(c) == Class::Pictographic
}

/// Whether `next` is in the same cluster as `prev`, the character just before it. `regional_odd` is whether an odd
/// number of regional indicators come in a row up to and including `prev`: a flag is a pair, so a third starts a new one.
pub fn joins(prev: char, next: char, regional_odd: bool) -> bool {
	joins_class(class(prev), class(next), regional_odd)
}

/// [`joins`] for two characters' classes, which a build that keeps its tables in a resource looks up its own way.
#[inline(never)]
pub fn joins_class(before: Class, after: Class, regional_odd: bool) -> bool {
	if before == Class::Control || after == Class::Control {
		return false;
	}
	match (before, after) {
		(_, Class::Extend | Class::Zwj) => true,
		(Class::Zwj, Class::Pictographic) => true,
		(Class::Regional, Class::Regional) => regional_odd,
		_ => false,
	}
}
