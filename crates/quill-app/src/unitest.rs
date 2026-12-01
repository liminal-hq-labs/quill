// The test entry points that let a character outside Windows-1252 into a document (feature `unicode-test`).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Until WP-UNI-4 to WP-UNI-7 open the doors (CORE-210) nothing a person does can put such a character in a story, so the placeholder
//! goldens and the host tests build their documents here: `App::insert_utf8_for_tests`, and, in a program built with this feature, a
//! file named `*.TXT` opens as UTF-8 text without narrowing. No shipped program is built with the feature.

use quill_core::doc::Doc;
use quill_core::store::Store;
use quill_formats::io::Source;
use quill_formats::FormatError;

use crate::{label, App};
use quill_core::layout::Measure;

/// The most a test document takes: the sampler is under a kilobyte. The buffer is on the stack, which DOS has little of while it draws.
const LIMIT: usize = 4 * 1024;

/// Reads `r` as UTF-8 text into `doc`: a newline is a paragraph mark and a document ends with one. A file that is not UTF-8 is refused.
pub(crate) fn read_utf8<S: Store + ?Sized, R: Source + ?Sized>(
	doc: &mut Doc,
	s: &mut S,
	r: &mut R,
) -> Result<(), FormatError> {
	doc.init(s).map_err(|_| FormatError::NoMemory)?;
	doc.body.clear(s);
	let mut buf = [0u8; LIMIT];
	let mut n = 0;
	loop {
		let got = r.read_in(
			&quill_core::store::DynRead(&*s),
			buf.get_mut(n..).unwrap_or(&mut []),
		);
		n += got;
		if got == 0 || n == buf.len() {
			break;
		}
	}
	// A newline is a paragraph mark: in place, dropping the line feed of a CR LF.
	let mut o = 0;
	let mut prev_cr = false;
	for i in 0..n {
		let b = buf.get(i).copied().unwrap_or(0);
		let c = match b {
			0x0A if prev_cr => {
				prev_cr = false;
				continue;
			}
			0x0A => 0x0D,
			b => b,
		};
		prev_cr = b == 0x0D;
		if let Some(slot) = buf.get_mut(o) {
			*slot = c;
			o += 1;
		}
	}
	let text = buf.get(..o).unwrap_or(&[]);
	if core::str::from_utf8(text).is_err() {
		return Err(FormatError::BadFile);
	}
	doc.body
		.append_original(s, text, 0, 0)
		.map_err(|_| FormatError::NoMemory)?;
	if text.last() != Some(&0x0D) {
		doc.body
			.append_original(s, b"\r", 0, 0)
			.map_err(|_| FormatError::NoMemory)?;
	}
	doc.body.forget_history(s);
	Ok(())
}

impl<M: Measure + Clone> App<M> {
	/// Types `text` at the caret, whatever its characters (`\n` is a paragraph mark), as the test documents of the placeholder and cluster
	/// tests need: no key can type a character outside Windows-1252 yet (CORE-210).
	#[doc(hidden)]
	pub fn insert_utf8_for_tests<S: Store + ?Sized>(&mut self, s: &mut S, text: &str) {
		for ch in text.chars() {
			let c = if ch == '\n' { '\r' } else { ch };
			let at = self.doc.body.snap(s, self.caret);
			let mut one = [0u8; 4];
			let bytes = c.encode_utf8(&mut one);
			if self
				.doc
				.body
				.insert_utf8_for_tests(s, at, bytes, label::TYPING)
				.is_ok()
			{
				self.spell_note_edit(s, self.caret, 0, c.len_utf8() as u32);
				self.caret += c.len_utf8() as u32;
				self.modified = true;
			}
		}
		self.end_typing();
	}
}

/// 300 bytes of nothing, so that the DOS program built with this feature does not end its text section at 456,192 bytes, a size at which
/// the graphics screen stops after its first frame (found while building the placeholder goldens, not diagnosed: the sizes 455,680 and
/// 456,704 run). It is in a test-only module and is never in a shipped program, and only on the 32-bit x86 targets, so a host benchmark
/// does not move with it (a few hundred bytes of data shift the hot loops by several percent).
#[cfg(target_arch = "x86")]
#[used]
static LAYOUT_PAD: [u8; 300] = [0x55; 300];
