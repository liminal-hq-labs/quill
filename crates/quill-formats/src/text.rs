// Plain text: any character, held as UTF-8 in the document, with CRLF, LF or CR ending a paragraph.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A text file is read by its byte order mark (UTF-8, UTF-16 little or big endian), then by the C4 rule: a file that is valid UTF-8 is
//! UTF-8, and any other file is the build's code page (Windows-1252, or CP437 on DOS), which loses nothing either way (CORE-221). A file
//! is written in the encoding the person chose, and a single-byte encoding writes `?` for what it lacks and counts it.

use quill_core::doc::Doc;
use quill_core::store::{DynRead, ReadStore, Store};
use quill_core::text::{Patch, MAX_TEXT};
use quill_text::cp1252;
use quill_text::utf8::seq_len;

use crate::io::{Sink, Source};
use crate::{FormatError, Result};

/// How a plain text file's bytes stand for characters.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Encoding {
	/// One byte a character, in Windows-1252.
	Windows,
	/// One byte a character, in CP437 (needs the `cp437` feature, which only the DOS build turns on; without it this is `Windows`).
	Dos,
	/// UTF-8 with no byte order mark.
	Utf8,
	/// UTF-8 after the byte order mark `EF BB BF`.
	Utf8Bom,
	/// UTF-16, little endian, after the byte order mark `FF FE`.
	Utf16Le,
	/// UTF-16, big endian, after the byte order mark `FE FF`.
	Utf16Be,
}

impl Encoding {
	/// True for the two encodings that keep one byte a character.
	pub const fn single_byte(self) -> bool {
		matches!(self, Encoding::Windows | Encoding::Dos)
	}
}

/// What reading a text file found out.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Report {
	/// The encoding the file was in, which saving it again keeps.
	pub encoding: Encoding,
	/// The file has bytes above 0x7F that are not valid UTF-8, so it was read in the code page.
	pub invalid_utf8: bool,
	/// The characters that could not be read (a lone UTF-16 surrogate, a bad byte inside a file that starts with a UTF-8 byte order
	/// mark), each kept as U+FFFD.
	pub replaced: u32,
}

/// The character of a code page byte.
fn page_char(page: Encoding, b: u8) -> char {
	if b < 0x80 {
		return char::from(b);
	}
	#[cfg(feature = "cp437")]
	if page == Encoding::Dos {
		return quill_text::cp437::to_char(b);
	}
	let _ = page;
	cp1252::to_char(b)
}

/// The code page byte of a character, or `None` when it has none.
fn page_byte(page: Encoding, c: char) -> Option<u8> {
	if c.is_ascii() {
		return Some(c as u8);
	}
	#[cfg(feature = "cp437")]
	if page == Encoding::Dos {
		return quill_text::cp437::from_unicode(c);
	}
	let _ = page;
	cp1252::from_char(c)
}

const OUT: usize = 512;

/// A reader's way into the story: characters in, paragraph rules applied, UTF-8 out in blocks.
struct Load<'a, S: Store + ?Sized> {
	doc: &'a mut Doc,
	s: &'a mut S,
	out: [u8; OUT],
	o: usize,
	prev_cr: bool,
	last_mark: bool,
	replaced: u32,
}

impl<S: Store + ?Sized> Load<'_, S> {
	fn flush(&mut self) -> Result<()> {
		if self.o > 0 {
			let n = self.o;
			self.o = 0;
			self.doc
				.body
				.append_original(self.s, self.out.get(..n).unwrap_or(&[]), 0, 0)?;
		}
		Ok(())
	}

	fn len(&self) -> u32 {
		self.doc.body.len() + self.o as u32
	}

	/// One character of the file: CR LF, LF, CR and form feed end a paragraph, and control characters other than the tab are dropped.
	fn char(&mut self, c: char) -> Result<()> {
		let u = u32::from(c);
		let c = match u {
			0x0A if self.prev_cr => {
				self.prev_cr = false;
				return Ok(());
			}
			0x0A | 0x0C | 0x0D => '\r',
			0x09 | 0x20.. => c,
			_ => {
				self.prev_cr = false;
				return Ok(());
			}
		};
		self.prev_cr = u == 0x0D;
		let mut b = [0u8; 4];
		let e = c.encode_utf8(&mut b).as_bytes();
		if self.len() + e.len() as u32 > MAX_TEXT {
			return Err(FormatError::TooLarge);
		}
		if self.o + e.len() > OUT {
			self.flush()?;
		}
		if let Some(d) = self.out.get_mut(self.o..self.o + e.len()) {
			d.copy_from_slice(e);
			self.o += e.len();
		}
		self.last_mark = c == '\r';
		Ok(())
	}

	/// A character that could not be read.
	fn lost(&mut self) -> Result<()> {
		self.replaced = self.replaced.saturating_add(1);
		self.char('\u{FFFD}')
	}

	/// The file turned out not to be UTF-8, so the characters read so far (valid UTF-8, each byte of it a character of the code page
	/// that the file means) are read again: every character above 0x7F becomes the characters of its bytes.
	fn reread_as(&mut self, page: Encoding) -> Result<()> {
		self.flush()?;
		let total = self.doc.body.len();
		let mut pos = 0u32;
		Ok(self.doc.body.patch_chars(self.s, |s, t| {
			let mut buf = [0u8; 64];
			while pos < total {
				let n = t.read(s, pos, &mut buf);
				let Some(j) = buf.iter().take(n).position(|b| *b >= 0x80) else {
					if n == 0 {
						return None;
					}
					pos += n as u32;
					continue;
				};
				let len = seq_len(buf.get(j).copied().unwrap_or(0));
				if j + len > n && pos + (n as u32) < total {
					pos += j as u32;
					continue;
				}
				let mut new = [0u8; 12];
				let mut m = 0;
				for k in 0..len {
					let c = page_char(page, buf.get(j + k).copied().unwrap_or(b'?'));
					m += c.encode_utf8(new.get_mut(m..).unwrap_or(&mut [])).len();
				}
				let at = pos + j as u32;
				pos = at + len as u32;
				return Some(Patch {
					at,
					old_len: len as u8,
					new_len: m as u8,
					new,
				});
			}
			None
		})?)
	}
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Mode {
	/// Not yet known: the first block decides.
	Start,
	/// Valid UTF-8 so far; the first byte that is not turns the file into the code page.
	Try,
	/// UTF-8 after a byte order mark: a bad byte is U+FFFD.
	Sure,
	Page,
	Utf16(bool),
}

/// Reads plain text into `doc` (replacing it), one byte a character in Windows-1252, as a clipboard's text is: no byte order mark or
/// UTF-8 is looked for. CRLF, LF and CR each end a paragraph; a form feed becomes a paragraph break; other control characters except the
/// tab are dropped. The text always ends with a paragraph mark.
pub fn read<S: Store + ?Sized, R: Source>(doc: &mut Doc, s: &mut S, r: &mut R) -> Result<()> {
	load(doc, s, r, None).map(|_| ())
}

/// Reads a text file: by its byte order mark, else as UTF-8 when it is valid UTF-8, else in `page` (`Encoding::Windows` or
/// `Encoding::Dos`). The rest is as [`read`].
pub fn read_file<S: Store + ?Sized, R: Source>(
	doc: &mut Doc,
	s: &mut S,
	r: &mut R,
	page: Encoding,
) -> Result<Report> {
	load(doc, s, r, Some(page))
}

#[inline(never)]
fn load<S: Store + ?Sized>(
	doc: &mut Doc,
	s: &mut S,
	r: &mut dyn Source,
	detect: Option<Encoding>,
) -> Result<Report> {
	doc.init(s)?;
	doc.body.clear(s);
	let page = detect.unwrap_or(Encoding::Windows);
	let mut ld = Load {
		doc,
		s,
		out: [0; OUT],
		o: 0,
		prev_cr: false,
		last_mark: true,
		replaced: 0,
	};
	let mut buf = [0u8; 516];
	let mut have = 0usize;
	let mut mode = Mode::Start;
	let mut enc = page;
	let mut invalid = false;
	let mut high = false;
	let mut hi = 0u16;
	loop {
		let n = {
			let room = buf.get_mut(have..have + 512).unwrap_or(&mut []);
			r.read_in(&DynRead(&*ld.s), room)
		};
		let eof = n < 512;
		let total = have + n;
		let mut i = 0usize;
		if mode == Mode::Start {
			let at = |k: usize| buf.get(k).copied();
			mode = if detect.is_none() {
				Mode::Page
			} else if (at(0), at(1), at(2)) == (Some(0xEF), Some(0xBB), Some(0xBF)) {
				i = 3;
				enc = Encoding::Utf8Bom;
				Mode::Sure
			} else if (at(0), at(1)) == (Some(0xFF), Some(0xFE)) {
				i = 2;
				enc = Encoding::Utf16Le;
				Mode::Utf16(true)
			} else if (at(0), at(1)) == (Some(0xFE), Some(0xFF)) {
				i = 2;
				enc = Encoding::Utf16Be;
				Mode::Utf16(false)
			} else {
				Mode::Try
			};
		}
		while i < total {
			let b = buf.get(i).copied().unwrap_or(0);
			if let Mode::Utf16(le) = mode {
				let (Some(&a), Some(&b2)) = (buf.get(i), buf.get(i + 1)) else {
					break;
				};
				if i + 2 > total {
					break;
				}
				let pair = [a, b2];
				let u = if le {
					u16::from_le_bytes(pair)
				} else {
					u16::from_be_bytes(pair)
				};
				i += 2;
				if hi != 0 && !(0xDC00..0xE000).contains(&u) {
					hi = 0;
					ld.lost()?;
				}
				match u {
					0xD800..=0xDBFF => hi = u,
					0xDC00..=0xDFFF if hi != 0 => {
						let c =
							0x1_0000 + ((u32::from(hi) - 0xD800) << 10) + (u32::from(u) - 0xDC00);
						hi = 0;
						ld.char(char::from_u32(c).unwrap_or('\u{FFFD}'))?;
					}
					0xDC00..=0xDFFF => ld.lost()?,
					_ => ld.char(char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}'))?,
				}
				continue;
			}
			if mode == Mode::Page || b < 0x80 {
				ld.char(page_char(page, b))?;
				i += 1;
				continue;
			}
			high = true;
			let len = seq_len(b);
			if i + len > total && !eof && len > 1 {
				break;
			}
			let c = buf
				.get(i..i + len)
				.filter(|_| len > 1)
				.and_then(|p| core::str::from_utf8(p).ok())
				.and_then(|t| t.chars().next());
			match c {
				Some(c) => {
					ld.char(c)?;
					i += len;
				}
				None if mode == Mode::Sure => {
					ld.lost()?;
					i += 1;
				}
				None => {
					// Not UTF-8 after all: what was read is read again as the code page, and so is the rest.
					invalid = true;
					mode = Mode::Page;
					ld.reread_as(page)?;
				}
			}
		}
		if eof {
			if hi != 0 || (matches!(mode, Mode::Utf16(_)) && i < total) {
				ld.lost()?;
			}
			break;
		}
		buf.copy_within(i..total, 0);
		have = total - i;
	}
	ld.flush()?;
	if !ld.last_mark || ld.doc.body.is_empty() {
		ld.doc.body.append_original(ld.s, b"\r", 0, 0)?;
	}
	ld.doc.body.forget_history(ld.s);
	if mode == Mode::Try && high {
		enc = Encoding::Utf8;
	}
	Ok(Report {
		encoding: enc,
		invalid_utf8: invalid,
		replaced: ld.replaced,
	})
}

/// How many bytes of a written file are held before they go to the sink.
const WRITE_OUT: usize = 512;

struct Put<'a> {
	k: &'a mut dyn Sink,
	out: [u8; WRITE_OUT],
	o: usize,
	enc: Encoding,
	lost: u32,
	ok: bool,
}

impl Put<'_> {
	fn bytes(&mut self, d: &[u8]) {
		if self.o + d.len() > WRITE_OUT {
			self.flush();
		}
		if let Some(slot) = self.out.get_mut(self.o..self.o + d.len()) {
			slot.copy_from_slice(d);
			self.o += d.len();
		}
	}

	fn flush(&mut self) {
		if self.o > 0 {
			let n = self.o;
			self.o = 0;
			if self.ok && !self.k.write(self.out.get(..n).unwrap_or(&[])) {
				self.ok = false;
			}
		}
	}

	/// One character in the encoding of the file.
	fn char(&mut self, c: char) {
		match self.enc {
			Encoding::Utf8 | Encoding::Utf8Bom => {
				let mut b = [0u8; 4];
				self.bytes(c.encode_utf8(&mut b).as_bytes());
			}
			Encoding::Utf16Le | Encoding::Utf16Be => {
				let mut u = [0u16; 2];
				for unit in c.encode_utf16(&mut u) {
					let pair = if self.enc == Encoding::Utf16Le {
						unit.to_le_bytes()
					} else {
						unit.to_be_bytes()
					};
					self.bytes(&pair);
				}
			}
			page => {
				let b = page_byte(page, c).unwrap_or_else(|| {
					self.lost = self.lost.saturating_add(1);
					b'?'
				});
				self.bytes(&[b]);
			}
		}
	}
}

/// Writes the body as Windows-1252 text with CRLF after every paragraph and a form feed's place left to the page-break flag (not yet
/// written). Pictures and headers are left out; a character Windows-1252 lacks is written as `?` (use [`write_as`] to learn how many).
pub fn write<S: ReadStore + ?Sized, K: Sink>(doc: &Doc, s: &S, k: &mut K) -> Result<()> {
	write_as(doc, s, k, Encoding::Windows).map(|_| ())
}

/// Writes the body as `write` does, in `enc`, and returns how many characters the encoding lacked and wrote as `?` (always 0 for
/// UTF-8 and UTF-16). UTF-8 with a byte order mark and UTF-16 start with their mark.
pub fn write_as<S: ReadStore + ?Sized, K: Sink>(
	doc: &Doc,
	s: &S,
	k: &mut K,
	enc: Encoding,
) -> Result<u32> {
	// One writer for every store and sink type: the retro executables hold one copy of it, whoever calls (the file and the clipboard).
	write_dyn(doc, &DynRead(s), k, enc)
}

fn write_dyn(doc: &Doc, s: &dyn ReadStore, k: &mut dyn Sink, enc: Encoding) -> Result<u32> {
	let t = &doc.body;
	let mut p = Put {
		k,
		out: [0; WRITE_OUT],
		o: 0,
		enc,
		lost: 0,
		ok: true,
	};
	match enc {
		Encoding::Utf8Bom => p.bytes(&[0xEF, 0xBB, 0xBF]),
		Encoding::Utf16Le => p.bytes(&[0xFF, 0xFE]),
		Encoding::Utf16Be => p.bytes(&[0xFE, 0xFF]),
		_ => {}
	}
	let mut at = 0u32;
	let mut buf = [0u8; 256];
	while at < t.len() {
		let n = t.read(s, at, &mut buf);
		if n == 0 {
			break;
		}
		let mut i = 0usize;
		while i < n {
			let b = buf.get(i).copied().unwrap_or(0);
			let len = seq_len(b);
			if i + len > n && at + (n as u32) < t.len() {
				break;
			}
			let c = buf
				.get(i..i + len)
				.and_then(|p| core::str::from_utf8(p).ok())
				.and_then(|t| t.chars().next())
				.unwrap_or('?');
			i += len;
			match c {
				'\r' | '\u{B}' => {
					p.char('\r');
					p.char('\n');
				}
				'\u{1}' => {}
				c => p.char(c),
			}
		}
		if i == 0 {
			break;
		}
		at += i as u32;
	}
	p.flush();
	if p.ok {
		Ok(p.lost)
	} else {
		Err(FormatError::Write)
	}
}
