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
use core::slice;

use quill_modabi::*;
use quill_modpic::{status_for, Session, MAX_CHUNKS, WINDOW};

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
struct State {
	session: Option<Session<'static>>,
	window: [u8; WINDOW],
}

struct Cell(UnsafeCell<State>);

// SAFETY: one thread, never an interrupt handler (docs/plans/modules.md section 5.5), and the program calls one entry at a time.
unsafe impl Sync for Cell {}

static STATE: Cell = Cell(UnsafeCell::new(State {
	session: None,
	window: [0; WINDOW],
}));

fn state() -> &'static mut State {
	// SAFETY: see `Cell`.
	unsafe { &mut *STATE.0.get() }
}

unsafe extern "C" fn info(out: u32) -> Status {
	if out == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `ModInfo`-sized block at `out` for the length of the call.
	unsafe {
		(out as usize as *mut ModInfo).write(ModInfo {
			size: size_of::<ModInfo>() as u16,
			abi_major: ABI_MAJOR,
			abi_minor: ABI_MINOR,
			kind: KIND_PIC,
			build_id: BUILD,
			arena: 0,
			limit: 4096, // the longest side a picture may have (`quill_image::MAX_SIDE`)
		})
	};
	QS_OK
}

unsafe extern "C" fn open(_owner: u32, kind: u16, chunks: u32, open: u32) -> Status {
	if chunks == 0 || open == 0 {
		return QS_CORRUPT;
	}
	let state = state();
	if state.session.is_some() {
		return QS_BUSY;
	}
	// SAFETY: the program gives a `ChunkList` at `chunks` and `count` chunks at its `chunks` address, each naming readable bytes that
	// stay valid until `close`.
	let (list, parts) = unsafe {
		let list = *(chunks as usize as *const ChunkList);
		if list.count as usize > MAX_CHUNKS {
			return QS_TOO_LARGE;
		}
		let mut parts: [&'static [u8]; MAX_CHUNKS] = [&[]; MAX_CHUNKS];
		for (i, part) in parts.iter_mut().enumerate().take(list.count as usize) {
			let chunk = *((list.chunks as usize as *const Chunk).add(i));
			*part = slice::from_raw_parts(chunk.addr as usize as *const u8, chunk.len as usize);
		}
		(list, parts)
	};
	match Session::open(kind, &parts[..list.count as usize]) {
		Err(status) => status,
		Ok(session) => {
			let header = session.header();
			state.session = Some(session);
			// SAFETY: the program gives a `PicOpen` at `open` for the length of the call.
			unsafe {
				let out = &mut *(open as usize as *mut PicOpen);
				out.width = header.width;
				out.height = header.height;
				out.orientation = 1;
				out.depth = 24;
			}
			QS_OK
		}
	}
}

unsafe extern "C" fn rows(block: u32) -> Status {
	if block == 0 {
		return QS_CORRUPT;
	}
	let state = state();
	let Some(session) = state.session.as_mut() else {
		return QS_CORRUPT;
	};
	// SAFETY: the program gives a `PicRows` at `block`, and `rows` rows of `stride` bytes at `dst` (the last needs only the shown width),
	// for the length of the call.
	unsafe {
		let call = &mut *(block as usize as *mut PicRows);
		let (count, stride, width) = (call.rows as usize, call.stride as usize, call.shown_width as usize);
		if stride == 0 {
			// A sink: `dst` is a function of the program's that takes each row as it is made (see `PicRows`), and every row is made in
			// this one call.
			if call.dst == 0 || width == 0 || call.shown_height == 0 {
				return QS_CORRUPT;
			}
			let sink: extern "C" fn(u32, u32, u32) =
				core::mem::transmute::<usize, extern "C" fn(u32, u32, u32)>(call.dst as usize);
			return match session.stream(&mut state.window, width, call.shown_height as u32, &mut |row, rgb| {
				sink(row, rgb.as_ptr() as usize as u32, rgb.len() as u32)
			}) {
				Ok(()) => {
					call.rows = call.shown_height;
					call.done = 1;
					QS_OK
				}
				Err(status) => {
					call.rows = 0;
					call.done = 0;
					status
				}
			};
		}
		if count == 0 || width == 0 || stride < width * 3 {
			return QS_CORRUPT;
		}
		let len = (count - 1) * stride + width * 3;
		let dst = slice::from_raw_parts_mut(call.dst as usize as *mut u8, len);
		match session.rows(&mut state.window, dst, stride, width, call.shown_height as u32, count as u32) {
			Ok((written, done)) => {
				call.rows = written as u16;
				call.done = done as u16;
				status_for(done)
			}
			Err(status) => {
				call.rows = 0;
				call.done = 0;
				status
			}
		}
	}
}

unsafe extern "C" fn close() -> Status {
	state().session = None;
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
	state().session = None;
}
