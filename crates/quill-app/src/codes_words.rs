// Reveal Codes: the words the labels are made of, as ids.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A label is built from words by id (`Label::w`), so a build chooses where the text of the words lives. The builds with the text screen
//! (feature `codes-grid`) read them from [`TEXT`], one packed table. Windows 3.x keeps `.rodata` in its data segment, which has no room
//! for them (W16-101): its shell registers a function with `App::set_codes_words` that loads each from a string resource, numbered
//! from the id as `resources.json` has them, and links none of this table.

/// The ids of the words, in the order of [`TEXT`].
pub mod id {
	pub const BOLD: u8 = 0;
	pub const ITALIC: u8 = 1;
	pub const UNDERLINE: u8 = 2;
	pub const STRIKE: u8 = 3;
	pub const SUPER: u8 = 4;
	pub const SUB: u8 = 5;
	pub const ON: u8 = 6;
	pub const OFF: u8 = 7;
	pub const FONT: u8 = 8;
	pub const SIZE: u8 = 9;
	pub const COLOUR: u8 = 10;
	pub const PAGE_BREAK: u8 = 11;
	pub const STYLE: u8 = 12;
	pub const ALIGN: u8 = 13;
	/// Left, centred, right and justified, in this order.
	pub const ALIGNS: u8 = 14;
	pub const SPACING: u8 = 18;
	pub const SINGLE: u8 = 19;
	pub const DOUBLE: u8 = 20;
	pub const LEFT_INDENT: u8 = 21;
	pub const RIGHT_INDENT: u8 = 22;
	pub const HANGING: u8 = 23;
	pub const FIRST_LINE: u8 = 24;
	pub const BEFORE: u8 = 25;
	pub const AFTER: u8 = 26;
	pub const TAB_SET: u8 = 27;
	pub const NUMBER: u8 = 28;
	pub const BULLET: u8 = 29;
	pub const LEVEL: u8 = 30;
	pub const RESTART: u8 = 31;
	pub const AUTOMATIC: u8 = 32;
	/// The sixteen VGA colours, black first.
	pub const COLOURS: u8 = 33;
	pub const PT: u8 = 49;
	pub const TAB: u8 = 50;
	pub const HRT: u8 = 51;
	pub const LINE_BREAK: u8 = 52;
	pub const HARD_SPACE: u8 = 53;
	pub const SOFT_HYPHEN: u8 = 54;
	pub const PICTURE: u8 = 55;
	pub const BY: u8 = 56;
	/// The page number, page count, date, file name and time fields, in this order.
	pub const FIELDS: u8 = 57;
	pub const SRT: u8 = 62;
	pub const TEXT_WORD: u8 = 63;
	pub const PARA_END: u8 = 64;
	/// The title of the pane's separator, with a space either side.
	pub const TITLE: u8 = 65;
	/// How many words there are.
	pub const COUNT: u8 = 66;
}

/// The words, in the order of [`id`].
#[cfg(feature = "codes-grid")]
pub const WORDS: [&str; id::COUNT as usize] = [
	"Bold",
	"Italic",
	"Underline",
	"Strikethrough",
	"Superscript",
	"Subscript",
	" On",
	" Off",
	"Font: ",
	"Size: ",
	"Colour: ",
	"Page Break",
	"Style: ",
	"Align: ",
	"Left",
	"Centred",
	"Right",
	"Justified",
	"Spacing: ",
	"Single",
	"Double",
	"Left Indent: ",
	"Right Indent: ",
	"Hanging: ",
	"First Line: ",
	"Space Before: ",
	"Space After: ",
	"Tab Set",
	"Number",
	"Bullet",
	": Level ",
	"Restart Numbering",
	"Automatic",
	"Black",
	"Blue",
	"Green",
	"Cyan",
	"Red",
	"Magenta",
	"Brown",
	"Grey",
	"Dark Grey",
	"Light Blue",
	"Light Green",
	"Light Cyan",
	"Light Red",
	"Light Magenta",
	"Yellow",
	"White",
	" pt",
	"[Tab]",
	"[HRt]",
	"[Line Break]",
	"[Hard Space]",
	"[Soft Hyphen]",
	"[Picture",
	" x ",
	"[Page Number]",
	"[Page Count]",
	"[Date]",
	"[File Name]",
	"[Time]",
	"[SRt]",
	"Text",
	"Paragraph end",
	" Reveal Codes ",
];

/// The longest word, in bytes.
pub const LONGEST: usize = 17;

/// Copies word `which` into `out` from the built-in table; the length, 0 for an id there is no word for.
#[cfg(feature = "codes-grid")]
pub(crate) fn builtin(which: u8, out: &mut [u8]) -> usize {
	let Some(w) = WORDS.get(usize::from(which)) else {
		return 0;
	};
	let n = w.len().min(out.len());
	for (o, b) in out.iter_mut().zip(w.bytes()) {
		*o = b;
	}
	n
}

/// A build without the table has no words of its own; its shell supplies them.
#[cfg(not(feature = "codes-grid"))]
pub(crate) fn builtin(_: u8, _: &mut [u8]) -> usize {
	0
}
