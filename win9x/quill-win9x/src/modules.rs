// The optional modules of QUILL32.EXE: finding, loading, remembering and freeing QUILLPDF.DLL (W9X-131, W9X-136, INS-26).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `QUILLPDF.DLL` sits beside the program as the one file of the `pdf32` component. Nothing loads it until Print to PDF (or `/PDF OUT`)
//! asks for it; whether the file is there at all is checked when the menu is built, so the item can be greyed without loading anything.
//!
//! The loader (`quill_w32rt::module`) answers with a status. Wrong build and damaged answers (`QS_VERSION`, `QS_CORRUPT`) are
//! remembered for the session, since the file will not change under a running program; a missing file or too little memory is tried
//! again at the next command that needs the module. The module is freed before the process ends.

#[cfg(feature = "module-log")]
use core::fmt::Write;
use core::mem::size_of;
use core::ptr::{null, null_mut};

use quill_modabi::{PdfTableV1, Status, KIND_PDF, QS_CORRUPT, QS_MISSING, QS_NOMEMORY, QS_OK, QS_UNSUPPORTED, QS_VERSION};
use quill_modpdf::host::{Ops, Remote};
use quill_w32rt::module::{self, Loaded};

use crate::sys::*;

/// This build's id, as the program and every module are given it by `win9x/build.sh`.
const BUILD: u32 = quill_w32rt::build_id!();

/// The file name of the PDF module, with its zero.
const PDF_FILE: &[u8] = b"QUILLPDF.DLL\0";

/// What the program knows of the PDF module.
enum Pdf {
	/// Not asked for yet, or asked for and not found: the next command that needs it looks again.
	Untried,
	/// Loaded, checked and started; its table, copied out.
	Ready(Loaded, PdfTableV1),
	/// Refused for good this session: another build, another interface, or a table that is not whole.
	Refused(Status),
}

static mut PDF: Pdf = Pdf::Untried;

#[allow(static_mut_refs)]
fn pdf() -> &'static mut Pdf {
	// SAFETY: the shell is one thread, and no call into the module calls back into the shell.
	unsafe { &mut PDF }
}

/// Whether `QUILLPDF.DLL` is beside the program (the file only: nothing is loaded). False when the `pdf32` component is not installed.
pub fn pdf_file_present() -> bool {
	let mut path = [0u8; module::MAX_PATH];
	if module::beside(&PDF_FILE[..PDF_FILE.len() - 1], &mut path).is_none() {
		return false;
	}
	// SAFETY: `path` is zero-terminated.
	let h = unsafe {
		CreateFileA(
			path.as_ptr(),
			GENERIC_READ,
			FILE_SHARE_READ,
			null(),
			OPEN_EXISTING,
			0,
			null_mut(),
		)
	};
	if h == INVALID_HANDLE_VALUE {
		return false;
	}
	// SAFETY: the handle is ours.
	unsafe { CloseHandle(h) };
	true
}

/// What the person is told when Print to PDF cannot run, for the status `why` a load or an earlier check gave.
pub fn pdf_unavailable(why: Status) -> &'static str {
	match why {
		QS_MISSING => "Print to PDF is not installed. Run Setup to add it.",
		QS_NOMEMORY => "Print to PDF could not load QUILLPDF.DLL: not enough memory.",
		_ => "Print to PDF needs QUILLPDF.DLL from this build of Quill. Run Setup to repair Quill.",
	}
}

/// Why the PDF module cannot be used now, or `QS_OK`: the status of a refusal remembered this session, `QS_MISSING` when the file is
/// not there, else `QS_OK`. Loads nothing.
pub fn pdf_state() -> Status {
	match pdf() {
		Pdf::Refused(why) => *why,
		Pdf::Ready(..) => QS_OK,
		Pdf::Untried => {
			if pdf_file_present() {
				QS_OK
			} else {
				QS_MISSING
			}
		}
	}
}

/// The table of the PDF module, loading it first when this is the first use. Err is the status to show.
pub fn pdf_table() -> Result<PdfTableV1, Status> {
	match pdf() {
		Pdf::Ready(_, table) => return Ok(*table),
		Pdf::Refused(why) => return Err(*why),
		Pdf::Untried => {}
	}
	let result = module::load(KIND_PDF, BUILD);
	log(b"QUILLPDF.DLL", &result);
	let loaded = match result {
		Ok(loaded) => loaded,
		Err(failure) => {
			if matches!(failure.status, QS_VERSION | QS_CORRUPT | QS_UNSUPPORTED) {
				*pdf() = Pdf::Refused(failure.status);
			}
			return Err(failure.status);
		}
	};
	// The table must hold every entry this version of the program calls.
	let whole = loaded.table_len as usize >= size_of::<PdfTableV1>();
	// SAFETY: the module left `table_len` bytes at `table`, which the check above says cover a whole table.
	let table = if whole {
		unsafe { core::ptr::read(loaded.table as usize as *const PdfTableV1) }
	} else {
		PdfTableV1::default()
	};
	let complete = whole
		&& table.open.is_some()
		&& table.page.is_some()
		&& table.text.is_some()
		&& table.rect.is_some()
		&& table.image.is_some()
		&& table.end_page.is_some()
		&& table.finish.is_some()
		&& table.read.is_some()
		&& table.close.is_some();
	if !complete {
		module::free(loaded);
		*pdf() = Pdf::Refused(QS_VERSION);
		return Err(QS_VERSION);
	}
	*pdf() = Pdf::Ready(loaded, table);
	Ok(table)
}

/// Frees the modules the program loaded. Called before the process ends, so that `DLL_PROCESS_DETACH` runs in a sane process.
pub fn free_all() {
	if let Pdf::Ready(loaded, _) = core::mem::replace(pdf(), Pdf::Untried) {
		module::free(loaded);
	}
}

/// The PDF module's table as the operations a `Remote` writer calls: each entry takes the flat address of a struct.
pub struct TableOps(PdfTableV1);

impl TableOps {
	/// The operations of the PDF module, loading it on first use.
	pub fn pdf() -> Result<TableOps, Status> {
		pdf_table().map(TableOps)
	}
}

impl Ops for TableOps {
	fn open(&mut self, addr: usize) -> Status {
		// SAFETY: the table's entries were checked present, and take the address of a struct the caller keeps for the call.
		self.0.open.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn page(&mut self, addr: usize) -> Status {
		// SAFETY: as above.
		self.0.page.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn text(&mut self, addr: usize) -> Status {
		// SAFETY: as above.
		self.0.text.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn rect(&mut self, addr: usize) -> Status {
		// SAFETY: as above.
		self.0.rect.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn image(&mut self, addr: usize) -> Status {
		// SAFETY: as above.
		self.0.image.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn end_page(&mut self) -> Status {
		// SAFETY: as above.
		self.0.end_page.map_or(QS_CORRUPT, |f| unsafe { f() })
	}
	fn finish(&mut self, addr: usize) -> Status {
		// SAFETY: as above.
		self.0.finish.map_or(QS_CORRUPT, |f| unsafe { f(addr as u32) })
	}
	fn read(&mut self, chunk: usize, written: usize) -> Status {
		// SAFETY: as above.
		self.0.read.map_or(QS_CORRUPT, |f| unsafe { f(chunk as u32, written as u32) })
	}
	fn close(&mut self) -> Status {
		// SAFETY: as above.
		self.0.close.map_or(QS_CORRUPT, |f| unsafe { f() })
	}
}

// ---- the log ------------------------------------------------------------------------------------------------------------------

/// Nothing: the product does not write `QUILL.LOG` (the `module-log` feature, off, costs 2 KB of `QUILL32.EXE`).
#[cfg(not(feature = "module-log"))]
fn log(_name: &[u8], _result: &Result<Loaded, module::Failure>) {}

/// With `[Debug] Trace=1` in `QUILL.INI`, appends one line to `QUILL.LOG` in the Windows folder, beside the settings file: the module,
/// where it loaded, the status and both build ids, so that a fault address can be read against the module's `.MAP` (W9X-131). Built with
/// the `module-log` feature.
#[cfg(feature = "module-log")]
fn log(name: &[u8], result: &Result<Loaded, module::Failure>) {
	// SAFETY: every buffer is as long as the call is told; the strings end in a zero.
	unsafe {
		let mut flag = [0u8; 8];
		let n = GetPrivateProfileStringA(
			b"Debug\0".as_ptr(),
			b"Trace\0".as_ptr(),
			b"\0".as_ptr(),
			flag.as_mut_ptr(),
			8,
			b"QUILL.INI\0".as_ptr(),
		);
		if n == 0 || flag[0] != b'1' {
			return;
		}
		let mut path = [0u8; 280];
		let dir = GetWindowsDirectoryA(path.as_mut_ptr(), 260) as usize;
		if dir == 0 || dir > 260 {
			return;
		}
		let tail = b"\\QUILL.LOG\0";
		let at = if path.get(dir - 1) == Some(&b'\\') { dir - 1 } else { dir };
		let Some(slot) = path.get_mut(at..at + tail.len()) else {
			return;
		};
		slot.copy_from_slice(tail);
		let shown = core::str::from_utf8(name.strip_suffix(b"\0").unwrap_or(name)).unwrap_or("?");
		let mut line = module::log_line(shown, result, BUILD);
		let _ = write!(line, "\r\n");
		// FILE_SHARE_READ, OPEN_ALWAYS, then the end of the file.
		let h = CreateFileA(path.as_ptr(), GENERIC_WRITE, FILE_SHARE_READ, null(), 4, 0, null_mut());
		if h == INVALID_HANDLE_VALUE {
			return;
		}
		SetFilePointer(h, 0, null_mut(), 2);
		let mut put = 0u32;
		WriteFile(
			h,
			line.as_bytes().as_ptr(),
			line.as_bytes().len() as u32,
			&mut put,
			null_mut(),
		);
		CloseHandle(h);
	}
}
