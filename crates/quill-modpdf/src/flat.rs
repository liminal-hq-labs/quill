// The module's calls: a session over one document, and each operation as a function of a flat address.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A [`Session`] and the functions that turn the structs of [`quill_modabi`]'s PDF kind into calls on `quill-pdf`.
//!
//! A flat address is the address of caller memory as a number: a 32-bit value on Windows 95, where the module and the program share one
//! address space, and a pointer cast to `usize` in a host test. Every function is `unsafe` for that reason alone: the address must be
//! null (then refused) or point at memory the caller owns for the length of the call.

use alloc::vec::Vec;
use core::mem::{align_of, size_of};
use core::slice;

use crate::addr::from_flat;
use quill_modabi::{
	Chunk, PdfFinish, PdfImage, PdfOpen, PdfPage, PdfRect, PdfRun, Status, PDF_FONT_COUNT,
	PDF_HAS_DATE, QS_BUSY, QS_CORRUPT, QS_MORE, QS_OK,
};
use quill_pdf::{Font, Info, Page, Pdf, Picture, Rgb, Run, FONT_COUNT};

/// The longest block of caller memory a call will read, a guard against a length that cannot be real (1 GiB).
const MAX_BLOCK: u32 = 1 << 30;

/// One document: the pages added so far, the page being drawn, and the finished file with how much of it `read` has given out.
pub struct Session {
	pdf: Option<Pdf>,
	page: Option<Page>,
	file: Option<Vec<u8>>,
	sent: usize,
}

impl Session {
	/// A session with no document.
	pub const fn new() -> Session {
		Session {
			pdf: None,
			page: None,
			file: None,
			sent: 0,
		}
	}

	/// Whether a document is open (begun and not closed).
	pub fn is_open(&self) -> bool {
		self.pdf.is_some() || self.file.is_some()
	}
}

impl Default for Session {
	fn default() -> Session {
		Session::new()
	}
}

/// A copy of the struct of type `T` at `addr`, or `QS_CORRUPT` when the address is null or misaligned or the struct's own leading
/// `u16` size is below `size_of::<T>()`. Only those two bytes are read before the check.
///
/// # Safety
/// A non-null, aligned `addr` must be readable for its leading `u16` and, when that says so, for `size_of::<T>()` bytes.
unsafe fn read<T: Copy>(addr: usize) -> Result<T, Status> {
	if addr == 0 || !addr.is_multiple_of(align_of::<T>()) {
		return Err(QS_CORRUPT);
	}
	let declared = core::ptr::read(addr as *const u16);
	if usize::from(declared) < size_of::<T>() {
		return Err(QS_CORRUPT);
	}
	Ok(core::ptr::read(addr as *const T))
}

/// The bytes a [`Chunk`] names. An empty chunk is the empty slice, whatever its address; a non-empty one needs an address.
///
/// # Safety
/// A non-empty chunk must be readable for its length.
unsafe fn bytes<'a>(chunk: Chunk) -> Result<&'a [u8], Status> {
	if chunk.len == 0 {
		return Ok(&[]);
	}
	if chunk.addr == 0 || chunk.len > MAX_BLOCK {
		return Err(QS_CORRUPT);
	}
	Ok(slice::from_raw_parts(
		from_flat(chunk.addr) as *const u8,
		chunk.len as usize,
	))
}

/// `count` aligned `i32`s at `addr`.
///
/// # Safety
/// The address must be readable for `count` words.
unsafe fn words<'a>(addr: u32, count: u32) -> Result<&'a [i32], Status> {
	if count == 0 {
		return Ok(&[]);
	}
	if addr == 0 || !from_flat(addr).is_multiple_of(align_of::<i32>()) || count > MAX_BLOCK / 4 {
		return Err(QS_CORRUPT);
	}
	Ok(slice::from_raw_parts(
		from_flat(addr) as *const i32,
		count as usize,
	))
}

fn colour(packed: u32) -> Rgb {
	Rgb((packed >> 16) as u8, (packed >> 8) as u8, packed as u8)
}

/// `open(open)`: starts a document. `QS_BUSY` while one is open.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn open(session: &mut Session, addr: usize) -> Status {
	let call = match read::<PdfOpen>(addr) {
		Ok(call) => call,
		Err(status) => return status,
	};
	if session.is_open() {
		return QS_BUSY;
	}
	let (title, created) = match (bytes(call.title), bytes(call.created)) {
		(Ok(title), Ok(created)) => (title, created),
		_ => return QS_CORRUPT,
	};
	session.pdf = Some(Pdf::new(&Info {
		title,
		created: (call.flags & PDF_HAS_DATE != 0).then_some(created),
	}));
	session.page = None;
	QS_OK
}

/// `page(page)`: ends the page being drawn, if any, and starts the next.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn page(session: &mut Session, addr: usize) -> Status {
	let call = match read::<PdfPage>(addr) {
		Ok(call) => call,
		Err(status) => return status,
	};
	if session.pdf.is_none() {
		return QS_CORRUPT;
	}
	end_page(session);
	session.page = Some(Page::new(call.width, call.height, call.dpi));
	QS_OK
}

/// `text(run)`: shows a run on the page.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn text(session: &mut Session, addr: usize) -> Status {
	let call = match read::<PdfRun>(addr) {
		Ok(call) => call,
		Err(status) => return status,
	};
	let (text, advances) = match (bytes(call.text), words(call.advances, call.text.len)) {
		(Ok(text), Ok(advances)) => (text, advances),
		_ => return QS_CORRUPT,
	};
	if call.font >= PDF_FONT_COUNT {
		return QS_CORRUPT;
	}
	let Some(page) = session.page.as_mut() else {
		return QS_CORRUPT;
	};
	page.text(&Run {
		font: Font::from_index(usize::from(call.font)),
		size_half: call.size_half,
		colour: colour(call.colour),
		x: call.x,
		baseline: call.baseline,
		text,
		advances,
	});
	QS_OK
}

/// `rect(rect)`: fills a rectangle.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn rect(session: &mut Session, addr: usize) -> Status {
	let call = match read::<PdfRect>(addr) {
		Ok(call) => call,
		Err(status) => return status,
	};
	let Some(page) = session.page.as_mut() else {
		return QS_CORRUPT;
	};
	page.rect(colour(call.colour), call.x, call.y, call.w, call.h);
	QS_OK
}

/// `image(image)`: places a picture; `QS_CORRUPT` and nothing drawn when its pixels are not the size it says.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn image(session: &mut Session, addr: usize) -> Status {
	let call = match read::<PdfImage>(addr) {
		Ok(call) => call,
		Err(status) => return status,
	};
	let rgb = match bytes(call.rgb) {
		Ok(rgb) => rgb,
		Err(status) => return status,
	};
	let Some(page) = session.page.as_mut() else {
		return QS_CORRUPT;
	};
	let drawn = page.image(&Picture {
		x: call.x,
		y: call.y,
		w: call.w,
		h: call.h,
		px_w: call.px_w,
		px_h: call.px_h,
		rgb,
	});
	if drawn {
		QS_OK
	} else {
		QS_CORRUPT
	}
}

fn end_page(session: &mut Session) {
	if let (Some(page), Some(pdf)) = (session.page.take(), session.pdf.as_mut()) {
		pdf.add_page(page);
	}
}

/// `end_page()`: ends the page, compressing it. Harmless with no page open.
pub fn end(session: &mut Session) -> Status {
	end_page(session);
	QS_OK
}

/// `finish(finish)`: ends the document, keeps the file and says how long it is.
///
/// # Safety
/// See the module's note on addresses.
pub unsafe fn finish(session: &mut Session, addr: usize) -> Status {
	// The answer is written through a pointer, so the same checks as a read, on the same leading size.
	if addr == 0
		|| !addr.is_multiple_of(align_of::<PdfFinish>())
		|| usize::from(core::ptr::read(addr as *const u16)) < size_of::<PdfFinish>()
	{
		return QS_CORRUPT;
	}
	end_page(session);
	let Some(pdf) = session.pdf.take() else {
		return QS_CORRUPT;
	};
	let file = pdf.finish();
	let answer = &mut *(addr as *mut PdfFinish);
	answer.len = file.len() as u32;
	session.file = Some(file);
	session.sent = 0;
	QS_OK
}

/// `read(chunk, written)`: copies the next bytes of the finished file into the caller's block and stores the count at `written`.
/// `QS_MORE` while bytes remain after this call, `QS_OK` once the last has been given.
///
/// # Safety
/// See the module's note on addresses. `written` must be a writable, aligned `u32`.
pub unsafe fn read_file(session: &mut Session, chunk_addr: usize, written_addr: usize) -> Status {
	let chunk = match read_plain::<Chunk>(chunk_addr) {
		Some(chunk) => chunk,
		None => return QS_CORRUPT,
	};
	if written_addr == 0 || !written_addr.is_multiple_of(align_of::<u32>()) {
		return QS_CORRUPT;
	}
	let Some(file) = session.file.as_ref() else {
		return QS_CORRUPT;
	};
	if chunk.len > 0 && (chunk.addr == 0 || chunk.len > MAX_BLOCK) {
		return QS_CORRUPT;
	}
	let remaining = file.len().saturating_sub(session.sent);
	let take = remaining.min(chunk.len as usize);
	if take > 0 {
		let from = file.get(session.sent..session.sent + take).unwrap_or(&[]);
		core::ptr::copy_nonoverlapping(from.as_ptr(), from_flat(chunk.addr) as *mut u8, from.len());
	}
	session.sent += take;
	core::ptr::write(written_addr as *mut u32, take as u32);
	if session.sent >= file.len() {
		QS_OK
	} else {
		QS_MORE
	}
}

/// A struct with no size field: only null and alignment are checked.
unsafe fn read_plain<T: Copy>(addr: usize) -> Option<T> {
	if addr == 0 || !addr.is_multiple_of(align_of::<T>()) {
		None
	} else {
		Some(core::ptr::read(addr as *const T))
	}
}

/// `close()`: forgets the document, the page and the file. Safe at any time.
pub fn close(session: &mut Session) -> Status {
	*session = Session::new();
	QS_OK
}

const _: () = assert!(PDF_FONT_COUNT as usize == FONT_COUNT);
