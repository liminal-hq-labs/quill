// The picture module's calls over flat addresses: the glue QUILLPIC.DMD (DOS) and QUILLPIC.DLL (Windows 95 and later) share.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Each entry of a `PicTableV1` takes `u32` addresses of the caller's structs (`quill-modabi`); here they become slices and structs and
//! reach [`Session`]. On DOS and Windows 95 a module address is the pointer itself, so this file exists only where a pointer is 32 bits.
//! A module holds one [`State`] in its own statics: one picture at a time (`open` answers `QS_BUSY` while one is open), one thread, never
//! an interrupt handler (docs/plans/modules.md CORE-98).

use core::mem::size_of;
use core::slice;

use quill_modabi::*;

use crate::{status_for, Session, MAX_CHUNKS, WINDOW};

/// The longest side a picture may have (`quill_image::MAX_SIDE`), as the module's `ModInfo` says it.
pub const LIMIT: u32 = 4096;

/// What a module answers to `info`: this ABI, the picture kind, its own build id.
pub const fn mod_info(build_id: u32) -> ModInfo {
	ModInfo {
		size: size_of::<ModInfo>() as u16,
		abi_major: ABI_MAJOR,
		abi_minor: ABI_MINOR,
		kind: KIND_PIC,
		build_id,
		arena: 0,
		limit: LIMIT,
	}
}

/// The one open picture and the inflater's window.
pub struct State {
	session: Option<Session<'static>>,
	window: [u8; WINDOW],
}

impl Default for State {
	fn default() -> Self {
		State::new()
	}
}

impl State {
	/// No picture open.
	pub const fn new() -> State {
		State {
			session: None,
			window: [0; WINDOW],
		}
	}

	/// `open(owner, kind, chunks, open)`: starts a session over the chunks at `chunks` and answers the header into the `PicOpen` at `open`.
	///
	/// # Safety
	/// `chunks` is a `ChunkList` and `count` chunks at its `chunks` address, each naming readable bytes that stay valid until `close`;
	/// `open` is a writable `PicOpen`; both stay valid for the call (the bytes for the session).
	pub unsafe fn open(&mut self, kind: u16, chunks: u32, open: u32) -> Status {
		if chunks == 0 || open == 0 {
			return QS_CORRUPT;
		}
		if self.session.is_some() {
			return QS_BUSY;
		}
		// SAFETY: as documented on this function.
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
		match Session::open(kind, parts.get(..list.count as usize).unwrap_or(&[])) {
			Err(status) => status,
			Ok(session) => {
				let header = session.header();
				self.session = Some(session);
				// SAFETY: as documented on this function.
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

	/// `rows(block)`: decodes into the `PicRows` at `block`: every row to the row function of `dst` when `stride` is 0 (ABI minor 1),
	/// else up to `rows` rows into `dst`, `stride` bytes apart.
	///
	/// # Safety
	/// `block` is a writable `PicRows`; `dst` is a function of the caller's (stride 0) or `rows` rows of `stride` bytes (the last needs
	/// only the shown width); all valid for the call.
	pub unsafe fn rows(&mut self, block: u32) -> Status {
		if block == 0 {
			return QS_CORRUPT;
		}
		let Some(session) = self.session.as_mut() else {
			return QS_CORRUPT;
		};
		// SAFETY: as documented on this function.
		unsafe {
			let call = &mut *(block as usize as *mut PicRows);
			let (count, stride, width) = (
				call.rows as usize,
				call.stride as usize,
				call.shown_width as usize,
			);
			if stride == 0 {
				// A sink: `dst` is a function of the caller's that takes each row as it is made (see `PicRows`), and every row is made in
				// this one call.
				if call.dst == 0 || width == 0 || call.shown_height == 0 {
					return QS_CORRUPT;
				}
				let sink: extern "C" fn(u32, u32, u32) =
					core::mem::transmute::<usize, extern "C" fn(u32, u32, u32)>(call.dst as usize);
				return match session.stream(
					&mut self.window,
					width,
					call.shown_height as u32,
					&mut |row, rgb| sink(row, rgb.as_ptr() as usize as u32, rgb.len() as u32),
				) {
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
			match session.rows(
				&mut self.window,
				dst,
				stride,
				width,
				call.shown_height as u32,
				count as u32,
			) {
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

	/// `close()`: forgets the open picture. Safe with none open.
	pub fn close(&mut self) {
		self.session = None;
	}
}
