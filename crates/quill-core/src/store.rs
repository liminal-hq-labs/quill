// The Store trait: chunks of at most 32 KB that the core copies values in and out of.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/// The largest chunk a store hands out. A chunk never crosses a 64 KB selector boundary on Win16.
pub const MAX_CHUNK: usize = 32768;

/// A handle to one chunk.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkId(pub u16);

/// The sentences the editor says about characters its build cannot show: the ids of [`ReadStore::uni_text`] from 128 up.
pub mod words {
	/// The rest of the status line's sentence, after the code point and the block's name.
	pub const TAIL: u8 = 128;
	/// The start of the message a document that has boxes opens with, up to the number.
	pub const OPENED: u8 = 129;
	/// The rest of that message for one character.
	pub const ONE: u8 = 130;
	/// The rest of that message for more than one.
	pub const MANY: u8 = 131;
	/// The start of the message a text file that is not valid UTF-8 opens with, up to the name of the code page it was read in.
	pub const NOT_UTF8: u8 = 132;
	/// That name on a Windows build, and the end of the sentence.
	pub const IN_WINDOWS: u8 = 133;
	/// That name on the DOS build, and the end of the sentence.
	pub const IN_DOS: u8 = 134;
	/// The message a `.QLD` file opens with when its `UNIC` chunk is damaged.
	pub const UNIC_DAMAGED: u8 = 135;
	/// After the number of characters a save lost, for one, up to the name of the text type.
	pub const LOST_ONE: u8 = 136;
	/// The same for more than one.
	pub const LOST_MANY: u8 = 137;
	/// The name of the text type, Windows text.
	pub const TYPE_WINDOWS: u8 = 138;
	/// The name of the text type, DOS text.
	pub const TYPE_DOS: u8 = 139;
	/// The end of the sentence for one character.
	pub const WRITTEN_ONE: u8 = 140;
	/// The end of the sentence for more than one.
	pub const WRITTEN_MANY: u8 = 141;
	/// The name of the Save As type `Text (UTF-8) (*.txt)`, which the Windows 3.x dialog builds its filter with.
	pub const UTF8_TYPE: u8 = 142;
	pub(super) const UTF8_TYPE_TEXT: &str = "Text (UTF-8) (*.txt)";
	pub(super) const NOT_UTF8_TEXT: &str = "This file is not valid UTF-8 and was read as ";
	pub(super) const IN_WINDOWS_TEXT: &str = "Windows-1252 text.";
	pub(super) const IN_DOS_TEXT: &str = "DOS text.";
	pub(super) const UNIC_DAMAGED_TEXT: &str =
		"Some characters in this document could not be read and show as ?.";
	pub(super) const LOST_ONE_TEXT: &str = " character could not be saved as ";
	pub(super) const LOST_MANY_TEXT: &str = " characters could not be saved as ";
	pub(super) const TYPE_WINDOWS_TEXT: &str = "Windows text";
	pub(super) const TYPE_DOS_TEXT: &str = "DOS text";
	pub(super) const WRITTEN_ONE_TEXT: &str = " and was written as ?.";
	pub(super) const WRITTEN_MANY_TEXT: &str = " and were written as ?.";
	pub(super) const TAIL_TEXT: &str = ": this character cannot be shown here. It is kept.";
	pub(super) const OPENED_TEXT: &str = "This document has ";
	pub(super) const ONE_TEXT: &str = " character that cannot be shown here. It is kept.";
	pub(super) const MANY_TEXT: &str = " characters that cannot be shown here. They are kept.";
}

/// The reading half of a store: copying bytes out of a chunk. Everything that only looks at a document takes this.
pub trait ReadStore {
	/// Copies bytes out of a chunk. Bytes past the chunk read as zero.
	fn read(&self, id: ChunkId, offset: u16, out: &mut [u8]);

	/// The Unicode character for `byte` of a Windows code page, for the RTF reader (CORE-61). The default is `quill-text`'s
	/// table; a build that cannot keep the tables in its data segment (Win16) serves them from a resource instead.
	fn to_unicode(&self, cp: quill_text::codepage::CodePage, byte: u8) -> char {
		quill_text::codepage::to_unicode(cp, byte)
	}

	/// The answer to a question about a character's cluster, line-break class, composition, script or block (CORE-213). The default
	/// is `quill-text`'s built-in tables; a build that cannot keep the tables in its data segment (Win16) reads them from a resource
	/// instead (`UNITAB.BIN`, W16-116), and must not call the default.
	fn uni(&self, q: quill_text::unitab::Query) -> u32 {
		quill_text::unitab::answer_builtin(q)
	}

	/// Writes the text numbered `id` into `out` and returns its length: the label of Unicode block `id` for an id below 128 (`Cyrillic`; `Other`
	/// for 0), and one of the sentences of [`words`] above. The default is the built-in text; Win16 loads each as a string resource, so the
	/// words are not data (W16-116).
	fn uni_text(&self, id: u8, out: &mut [u8]) -> usize {
		let text = match id {
			words::TAIL => words::TAIL_TEXT,
			words::OPENED => words::OPENED_TEXT,
			words::ONE => words::ONE_TEXT,
			words::MANY => words::MANY_TEXT,
			words::UTF8_TYPE => words::UTF8_TYPE_TEXT,
			words::NOT_UTF8 => words::NOT_UTF8_TEXT,
			words::IN_WINDOWS => words::IN_WINDOWS_TEXT,
			words::IN_DOS => words::IN_DOS_TEXT,
			words::UNIC_DAMAGED => words::UNIC_DAMAGED_TEXT,
			words::LOST_ONE => words::LOST_ONE_TEXT,
			words::LOST_MANY => words::LOST_MANY_TEXT,
			words::TYPE_WINDOWS => words::TYPE_WINDOWS_TEXT,
			words::TYPE_DOS => words::TYPE_DOS_TEXT,
			words::WRITTEN_ONE => words::WRITTEN_ONE_TEXT,
			words::WRITTEN_MANY => words::WRITTEN_MANY_TEXT,
			block => quill_text::blocks::name(quill_text::blocks::Block(block)),
		};
		let n = text.len().min(out.len());
		if let (Some(to), Some(from)) = (out.get_mut(..n), text.as_bytes().get(..n)) {
			to.copy_from_slice(from);
		}
		n
	}
}

/// Chunked document memory. The core never holds a reference into it: it copies.
pub trait Store: ReadStore {
	/// Allocates a chunk of at least `len` bytes (at most [`MAX_CHUNK`]). `None` when memory is short.
	fn alloc(&mut self, len: u16) -> Option<ChunkId>;
	/// Releases a chunk.
	fn free(&mut self, id: ChunkId);
	/// Copies bytes into a chunk. Bytes past the chunk are dropped.
	fn write(&mut self, id: ChunkId, offset: u16, data: &[u8]);
	/// Copies within or between chunks, with `memmove` semantics when the ranges overlap.
	fn copy(&mut self, from: (ChunkId, u16), to: (ChunkId, u16), len: u16);
}

/// A [`ReadStore`] seen through a trait object. A reader or writer that works on `&dyn ReadStore` is compiled once, whatever store
/// type a build uses, which keeps the executables of the retro builds small.
pub struct DynRead<'a, S: ReadStore + ?Sized>(pub &'a S);

impl<S: ReadStore + ?Sized> ReadStore for DynRead<'_, S> {
	fn read(&self, id: ChunkId, offset: u16, out: &mut [u8]) {
		self.0.read(id, offset, out);
	}

	fn to_unicode(&self, cp: quill_text::codepage::CodePage, byte: u8) -> char {
		self.0.to_unicode(cp, byte)
	}

	fn uni(&self, q: quill_text::unitab::Query) -> u32 {
		self.0.uni(q)
	}

	fn uni_text(&self, id: u8, out: &mut [u8]) -> usize {
		self.0.uni_text(id, out)
	}
}

/// A [`Store`] seen through a trait object, as [`DynRead`] is for reading.
pub struct DynStore<'a, S: Store + ?Sized>(pub &'a mut S);

impl<S: Store + ?Sized> ReadStore for DynStore<'_, S> {
	fn read(&self, id: ChunkId, offset: u16, out: &mut [u8]) {
		self.0.read(id, offset, out);
	}

	fn to_unicode(&self, cp: quill_text::codepage::CodePage, byte: u8) -> char {
		self.0.to_unicode(cp, byte)
	}

	fn uni(&self, q: quill_text::unitab::Query) -> u32 {
		self.0.uni(q)
	}

	fn uni_text(&self, id: u8, out: &mut [u8]) -> usize {
		self.0.uni_text(id, out)
	}
}

impl<S: Store + ?Sized> Store for DynStore<'_, S> {
	fn alloc(&mut self, len: u16) -> Option<ChunkId> {
		self.0.alloc(len)
	}

	fn free(&mut self, id: ChunkId) {
		self.0.free(id);
	}

	fn write(&mut self, id: ChunkId, offset: u16, data: &[u8]) {
		self.0.write(id, offset, data);
	}

	fn copy(&mut self, from: (ChunkId, u16), to: (ChunkId, u16), len: u16) {
		self.0.copy(from, to, len);
	}
}
