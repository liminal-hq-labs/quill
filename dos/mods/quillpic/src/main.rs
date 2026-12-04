// QUILLPIC.DMD: PNG decoding for Quill for DOS. The glue between the module interface (`quill-modabi`: `u32` addresses, a table of
// `extern "C"` entries) and the logic (`quill-modpic`: slices in, rows out). Every address the program passes is a near offset from the
// base CS and DS share (docs/plans/modules.md section 4.2), so a pointer is the address itself.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
#![no_std]
#![no_main]

extern crate desk_guest; // the panic handler

use core::cell::UnsafeCell;
use core::mem::size_of;

use quill_modabi::*;
use quill_modpic::flat::{self, State};

/// The build the module says it is from: `QUILL_BUILD_ID` (decimal) when `build-mods.sh` sets it, a fixed number otherwise.
const BUILD: u32 = parse(option_env!("QUILL_BUILD_ID"));

const fn parse(text: Option<&str>) -> u32 {
	match text {
		None => 0x1A2B_3C4D,
		Some(text) => {
			let bytes = text.as_bytes();
			let mut value: u32 = 0;
			let mut i = 0;
			while i < bytes.len() {
				value = value.wrapping_mul(10).wrapping_add((bytes[i] - b'0') as u32);
				i += 1;
			}
			value
		}
	}
}

/// The one open picture and the inflater's window. A module has one session at a time (`open` answers `QS_BUSY` while one is open) and
/// runs only on the program's one thread, outside interrupts, so nothing here is shared.
struct Cell(UnsafeCell<State>);

// SAFETY: one thread, never an interrupt handler (docs/plans/modules.md section 5.5), and the program calls one entry at a time.
unsafe impl Sync for Cell {}

static STATE: Cell = Cell(UnsafeCell::new(State::new()));

fn state() -> &'static mut State {
	// SAFETY: see `Cell`.
	unsafe { &mut *STATE.0.get() }
}

unsafe extern "C" fn info(out: u32) -> Status {
	if out == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `ModInfo`-sized block at `out` for the length of the call.
	unsafe { (out as usize as *mut ModInfo).write(flat::mod_info(BUILD)) };
	QS_OK
}

// The calls over flat addresses are `quill_modpic::flat`, which `QUILLPIC.DLL` on Windows 95 uses too (CORE-98).
unsafe extern "C" fn open(_owner: u32, kind: u16, chunks: u32, open: u32) -> Status {
	// SAFETY: the program passes a `ChunkList` and a `PicOpen` that stay valid as `State::open` documents.
	unsafe { state().open(kind, chunks, open) }
}

unsafe extern "C" fn rows(block: u32) -> Status {
	// SAFETY: the program passes a `PicRows` and the memory it names for the length of the call.
	unsafe { state().rows(block) }
}

unsafe extern "C" fn close() -> Status {
	state().close();
	QS_OK
}

static TABLE: PicTableV1 = PicTableV1 {
	size: size_of::<PicTableV1>() as u32,
	info: Some(info),
	open: Some(open),
	rows: Some(rows),
	close: Some(close),
};

/// The program's block in, the table out. A program of another major or kind is refused; one of another build is accepted, because a
/// release build checks the build itself on the `info` this module answers.
///
/// # Safety
///
/// `start` is a writable `ModStart` of `size` bytes, as the loader passes it.
#[no_mangle]
pub unsafe extern "C" fn app_start(_app: u32, start: *mut ModStart, size: u32) -> i32 {
	if start.is_null() || (size as usize) < size_of::<ModStart>() {
		return QS_CORRUPT as i32;
	}
	// SAFETY: as documented above.
	let start = unsafe { &mut *start };
	if let Err(status) = check_start(start, KIND_PIC, BUILD, Policy::Development) {
		return status as i32;
	}
	start.table = &TABLE as *const PicTableV1 as usize as u32;
	start.table_len = size_of::<PicTableV1>() as u32;
	0
}

#[no_mangle]
pub extern "C" fn app_stop(_app: u32) {
	state().close();
}
