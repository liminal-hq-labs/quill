// What a file's encoding says: the number an open file keeps for its format, the code page a plain text file is read in, and the
// sentences that report a read or a save that did not keep everything.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The formats are 0 `.QLD`, 1 RTF, then the plain text encodings from 2: the build's own code page, UTF-8, UTF-16 little and big
//! endian, and UTF-8 with its byte order mark. A file saved again keeps the encoding it was read in (CORE-221).

use quill_core::layout::Measure;
use quill_core::store::{words, ReadStore};
use quill_formats::text::Encoding;

use crate::App;

/// Plain text in the build's own code page.
pub(crate) const TEXT: u8 = 2;

/// The code page a plain text file is read in when it is not UTF-8, and `Text Files` writes: CP437 on DOS, Windows-1252 elsewhere.
pub(crate) const fn page() -> Encoding {
	if cfg!(feature = "dos-text") {
		Encoding::Dos
	} else {
		Encoding::Windows
	}
}

/// The format number of a text encoding.
pub(crate) fn number(enc: Encoding) -> u8 {
	match enc {
		Encoding::Windows | Encoding::Dos => TEXT,
		Encoding::Utf8 => 3,
		Encoding::Utf16Le => 4,
		Encoding::Utf16Be => 5,
		Encoding::Utf8Bom => 6,
	}
}

/// The encoding a text format number writes; `plain` is what `Text Files` writes.
pub(crate) fn encoding(fmt: u8, plain: Encoding) -> Encoding {
	match fmt {
		3 => Encoding::Utf8,
		4 => Encoding::Utf16Le,
		5 => Encoding::Utf16Be,
		6 => Encoding::Utf8Bom,
		_ => plain,
	}
}

/// What reading a file left to say.
#[derive(Copy, Clone, Default)]
pub(crate) struct Read {
	/// A `.QLD` story's `UNIC` chunk could not be used.
	pub(crate) damaged: bool,
	/// A text file that is not UTF-8 was read in the code page.
	pub(crate) not_utf8: bool,
}

impl<M: Measure + Clone> App<M> {
	/// Puts the words with the ids `ids` one after another on the status line, after `number` when it is given.
	fn say_words<S: ReadStore + ?Sized>(&mut self, s: &S, number: Option<u32>, ids: &[u8]) {
		self.msg.clear();
		let mut text = [0u8; 56];
		if let Some(n) = number {
			self.msg.push_dec(n);
		}
		for &id in ids {
			let k = s.uni_text(id, &mut text);
			self.msg.push(text.get(..k).unwrap_or(&[]));
		}
	}

	/// Says what opening a file did not keep, when it did not keep something.
	pub(crate) fn note_read<S: ReadStore + ?Sized>(&mut self, s: &S, r: Read) {
		if r.damaged {
			self.say_words(s, None, &[words::UNIC_DAMAGED]);
		} else if r.not_utf8 {
			let name = if page() == Encoding::Dos {
				words::IN_DOS
			} else {
				words::IN_WINDOWS
			};
			self.say_words(s, None, &[words::NOT_UTF8, name]);
		}
	}

	/// Sets the encoding `Text Files` writes (a build's default plain text type: DOS text on DOS, Windows text on Windows, UTF-8 on GTK).
	pub fn set_plain_text(&mut self, enc: Encoding) {
		self.plain = enc;
	}

	/// Says how many characters a save to a single-byte text type wrote as `?`.
	pub(crate) fn note_lost<S: ReadStore + ?Sized>(&mut self, s: &S, lost: u32, enc: Encoding) {
		if lost == 0 {
			return;
		}
		let (one, name, end) = if lost == 1 {
			(words::LOST_ONE, words::TYPE_WINDOWS, words::WRITTEN_ONE)
		} else {
			(words::LOST_MANY, words::TYPE_WINDOWS, words::WRITTEN_MANY)
		};
		let name = if enc == Encoding::Dos {
			words::TYPE_DOS
		} else {
			name
		};
		self.say_words(s, Some(lost), &[one, name, end]);
	}

	/// True when the document was read as UTF-8 text, or last saved as it: Save As then starts on the UTF-8 type.
	pub fn is_utf8_text(&self) -> bool {
		matches!(self.fmt, 3 | 6)
	}

	/// The Save As type the shell's dialog returned, as its 1-based filter index: the next `save_as` writes that type's format. A shell
	/// that cannot tell which type was chosen never calls this, and the format follows the name's extension.
	pub fn remember_save_type(&mut self, filter_index: u32) {
		self.save_type = crate::savename::format_for_filter(filter_index);
	}
}
