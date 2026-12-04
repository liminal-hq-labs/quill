// QUILLPIC.DLL: the PNG decoder of QUILL32.EXE. The program hands over the bytes of a picture; this module hands back its rows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Win32 module of kind `KIND_PIC` (W9X-130, CORE-98). `QuillModuleStart` fills a [`PicTableV1`] whose entries are the functions of
//! `quill_modpic::flat` over one session held in this module's own statics, the same glue `QUILLPIC.DMD` uses on DOS. The module has no
//! allocator: the inflater's window and the decoder's row buffers are its own `.bss` and the stack.

#![no_std]

use quill_modabi::*;
use quill_modpic::flat::{self, State};
use quill_w32rt::dll::struct_at;

quill_w32rt::runtime!(dll);
quill_w32rt::dll_entry!();

/// This build's id: the one the build gives it in `QUILL_BUILD_ID`.
const BUILD: u32 = quill_w32rt::build_id!();

static mut STATE: State = State::new();
static mut TABLE: PicTableV1 = PicTableV1 {
	size: 0,
	info: None,
	open: None,
	rows: None,
	close: None,
};

/// The one session. The module is called only from the program's window thread, one picture at a time.
fn state() -> &'static mut State {
	// SAFETY: one thread calls the module, and no call re-enters it (the row function of the caller does not call back).
	unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}

unsafe extern "C" fn info(at: u32) -> Status {
	// The caller sets `size` before the call, so a short struct is refused before anything is written to it.
	let out = match struct_at::<ModInfo>(at) {
		Ok(out) => out,
		Err(status) => return status,
	};
	*out = flat::mod_info(BUILD);
	QS_OK
}

unsafe extern "C" fn open(_owner: u32, kind: u16, chunks: u32, answer: u32) -> Status {
	state().open(kind, chunks, answer)
}

unsafe extern "C" fn rows(at: u32) -> Status {
	state().rows(at)
}

unsafe extern "C" fn close() -> Status {
	state().close();
	QS_OK
}

/// `QuillModuleInfo(*ModInfo) -> Status`.
///
/// # Safety
/// `at` is null, or the flat address of a `ModInfo` the caller owns, whose leading `size` says how long it is.
#[no_mangle]
pub unsafe extern "C" fn QuillModuleInfo(at: u32) -> Status {
	info(at)
}

/// `QuillModuleStart(*ModStart) -> Status`: checks the host from this side, then fills the picture table.
///
/// # Safety
/// `at` is null, or the flat address of a `ModStart` the caller owns, whose leading `size` says how long it is.
#[no_mangle]
pub unsafe extern "C" fn QuillModuleStart(at: u32) -> Status {
	let start = match struct_at::<ModStart>(at) {
		Ok(start) => start,
		Err(status) => return status,
	};
	if let Err(status) = check_start(start, KIND_PIC, BUILD, quill_w32rt::policy_for(BUILD)) {
		return status;
	}
	let table = &mut *core::ptr::addr_of_mut!(TABLE);
	*table = PicTableV1 {
		size: core::mem::size_of::<PicTableV1>() as u32,
		info: Some(info),
		open: Some(open),
		rows: Some(rows),
		close: Some(close),
	};
	start.table = table as *mut PicTableV1 as usize as u32;
	start.table_len = table.size;
	QS_OK
}
