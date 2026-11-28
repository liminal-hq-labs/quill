// QUILLPDF.DLL: the PDF writer of Print to PDF. The program walks the document and says what to draw; this module writes the file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Win32 module of kind `KIND_PDF` (W9X-136). `QuillModuleStart` fills a [`PdfTableV1`] whose entries are the functions of
//! `quill_modpdf::flat` over one session held in this module's own statics. The module has an allocator of its own over the process heap
//! (W9X-133): the file it builds never leaves it except by copy through `read`, so nothing it allocates is freed by the program.

#![no_std]

extern crate alloc;

use quill_modabi::*;
use quill_modpdf::flat::{self, Session};
use quill_w32rt::dll::struct_at;

quill_w32rt::runtime!(dll, heap);
quill_w32rt::dll_entry!();

/// This build's id: the one the build gives it in `QUILL_BUILD_ID`.
const BUILD: u32 = quill_w32rt::build_id!();

static mut SESSION: Session = Session::new();
static mut TABLE: PdfTableV1 = PdfTableV1 {
	size: 0,
	info: None,
	open: None,
	page: None,
	text: None,
	rect: None,
	image: None,
	end_page: None,
	finish: None,
	read: None,
	close: None,
};

/// The one session. The module is called only from the program's window thread, one document at a time (W9X-133).
fn session() -> &'static mut Session {
	// SAFETY: one thread calls the module, and no call re-enters it.
	unsafe { &mut *core::ptr::addr_of_mut!(SESSION) }
}

unsafe extern "C" fn info(at: u32) -> Status {
	// The caller sets `size` before the call, so a short struct is refused before anything is written to it.
	let out = match struct_at::<ModInfo>(at) {
		Ok(out) => out,
		Err(status) => return status,
	};
	*out = ModInfo {
		size: core::mem::size_of::<ModInfo>() as u16,
		abi_major: ABI_MAJOR,
		abi_minor: ABI_MINOR,
		kind: KIND_PDF,
		build_id: BUILD,
		arena: 0,
		limit: 0,
	};
	QS_OK
}

unsafe extern "C" fn open(at: u32) -> Status {
	flat::open(session(), at as usize)
}

unsafe extern "C" fn page(at: u32) -> Status {
	flat::page(session(), at as usize)
}

unsafe extern "C" fn text(at: u32) -> Status {
	flat::text(session(), at as usize)
}

unsafe extern "C" fn rect(at: u32) -> Status {
	flat::rect(session(), at as usize)
}

unsafe extern "C" fn image(at: u32) -> Status {
	flat::image(session(), at as usize)
}

unsafe extern "C" fn end_page() -> Status {
	flat::end(session())
}

unsafe extern "C" fn finish(at: u32) -> Status {
	flat::finish(session(), at as usize)
}

unsafe extern "C" fn read(chunk: u32, written: u32) -> Status {
	flat::read_file(session(), chunk as usize, written as usize)
}

unsafe extern "C" fn close() -> Status {
	flat::close(session())
}

/// `QuillModuleInfo(*ModInfo) -> Status`.
///
/// # Safety
/// `at` is null, or the flat address of a `ModInfo` the caller owns, whose leading `size` says how long it is.
#[no_mangle]
pub unsafe extern "C" fn QuillModuleInfo(at: u32) -> Status {
	info(at)
}

/// `QuillModuleStart(*ModStart) -> Status`: checks the host from this side, then fills the PDF table.
///
/// # Safety
/// `at` is null, or the flat address of a `ModStart` the caller owns, whose leading `size` says how long it is.
#[no_mangle]
pub unsafe extern "C" fn QuillModuleStart(at: u32) -> Status {
	let start = match struct_at::<ModStart>(at) {
		Ok(start) => start,
		Err(status) => return status,
	};
	if let Err(status) = check_start(start, KIND_PDF, BUILD, quill_w32rt::policy_for(BUILD)) {
		return status;
	}
	let table = &mut *core::ptr::addr_of_mut!(TABLE);
	*table = PdfTableV1 {
		size: core::mem::size_of::<PdfTableV1>() as u32,
		info: Some(info),
		open: Some(open),
		page: Some(page),
		text: Some(text),
		rect: Some(rect),
		image: Some(image),
		end_page: Some(end_page),
		finish: Some(finish),
		read: Some(read),
		close: Some(close),
	};
	start.table = table as *mut PdfTableV1 as usize as u32;
	start.table_len = table.size;
	QS_OK
}
