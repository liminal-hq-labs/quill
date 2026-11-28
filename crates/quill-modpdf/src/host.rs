// The program's side of the PDF module: a Writer that turns each call into the module's structs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`Remote`] is a [`quill_pdfdoc::Writer`] over [`Ops`]: each call of the walk becomes one of `quill-modabi`'s PDF structs and one
//! call of the module, and the finished file is read back in pieces into the program's own memory. The program decides what an `Ops`
//! is: on Windows 95 the entries of the module's table, in a test the [`crate::flat`] functions on a session.

use alloc::vec::Vec;
use core::mem::size_of;

use crate::addr::to_flat;
use quill_modabi::{
	Chunk, PdfFinish, PdfImage, PdfOpen, PdfPage, PdfRect, PdfRun, Status, PDF_HAS_DATE,
	QS_CORRUPT, QS_MORE, QS_OK,
};
use quill_pdfdoc::{Info, Picture, Rgb, Run, Writer};

/// The module's operations, each taking the flat address of the struct the caller built (or two addresses for `read`).
pub trait Ops {
	/// `open`.
	fn open(&mut self, addr: usize) -> Status;
	/// `page`.
	fn page(&mut self, addr: usize) -> Status;
	/// `text`.
	fn text(&mut self, addr: usize) -> Status;
	/// `rect`.
	fn rect(&mut self, addr: usize) -> Status;
	/// `image`.
	fn image(&mut self, addr: usize) -> Status;
	/// `end_page`.
	fn end_page(&mut self) -> Status;
	/// `finish`.
	fn finish(&mut self, addr: usize) -> Status;
	/// `read`: the chunk to fill and where to store how many bytes were put in it.
	fn read(&mut self, chunk: usize, written: usize) -> Status;
	/// `close`.
	fn close(&mut self) -> Status;
}

/// A writer that drives a module through `ops`. The first call that fails is remembered ([`Remote::status`]); the walk goes on, the
/// module is not called again, and `finish` answers `None`.
pub struct Remote<O: Ops> {
	ops: O,
	failed: Option<Status>,
}

impl<O: Ops> Remote<O> {
	/// A writer over `ops`.
	pub fn new(ops: O) -> Remote<O> {
		Remote { ops, failed: None }
	}

	/// The status of the first call that failed, or `QS_OK`.
	pub fn status(&self) -> Status {
		self.failed.unwrap_or(QS_OK)
	}

	/// The operations, to take back what they hold.
	pub fn into_ops(self) -> O {
		self.ops
	}

	fn check(&mut self, status: Status) -> bool {
		if status != QS_OK && self.failed.is_none() {
			self.failed = Some(status);
		}
		status == QS_OK
	}
}

fn address<T>(value: &T) -> usize {
	value as *const T as usize
}

/// The address of a struct the module writes to.
fn address_mut<T>(value: &mut T) -> usize {
	value as *mut T as usize
}

fn chunk_of(data: &[u8]) -> Chunk {
	Chunk {
		addr: to_flat(data.as_ptr()),
		len: data.len() as u32,
	}
}

fn packed(colour: Rgb) -> u32 {
	(u32::from(colour.0) << 16) | (u32::from(colour.1) << 8) | u32::from(colour.2)
}

impl<O: Ops> Writer for Remote<O> {
	fn begin(&mut self, info: &Info<'_>) -> bool {
		// A session a failed earlier export left open is ended first.
		self.ops.close();
		self.failed = None;
		let call = PdfOpen {
			size: size_of::<PdfOpen>() as u16,
			flags: if info.created.is_some() {
				PDF_HAS_DATE
			} else {
				0
			},
			title: chunk_of(info.title),
			created: chunk_of(info.created.unwrap_or(&[])),
		};
		let status = self.ops.open(address(&call));
		self.check(status)
	}

	fn begin_page(&mut self, width: i32, height: i32, dpi: u16) {
		if self.failed.is_some() {
			return;
		}
		let call = PdfPage {
			size: size_of::<PdfPage>() as u16,
			dpi,
			width,
			height,
		};
		let status = self.ops.page(address(&call));
		self.check(status);
	}

	fn text(&mut self, run: &Run<'_>) {
		if self.failed.is_some() || run.text.is_empty() {
			return;
		}
		// The module reads one advance for each byte; a run with fewer gets zeros, as `quill-pdf` reads a missing one.
		let padded: Vec<i32>;
		let advances: &[i32] = if run.advances.len() >= run.text.len() {
			run.advances
		} else {
			let mut all = run.advances.to_vec();
			all.resize(run.text.len(), 0);
			padded = all;
			&padded
		};
		let call = PdfRun {
			size: size_of::<PdfRun>() as u16,
			font: run.font.index() as u16,
			size_half: run.size_half,
			pad: 0,
			colour: packed(run.colour),
			x: run.x,
			baseline: run.baseline,
			text: chunk_of(run.text),
			advances: to_flat(advances.as_ptr().cast()),
		};
		let status = self.ops.text(address(&call));
		self.check(status);
	}

	fn rect(&mut self, colour: Rgb, x: i32, y: i32, w: i32, h: i32) {
		if self.failed.is_some() {
			return;
		}
		let call = PdfRect {
			size: size_of::<PdfRect>() as u16,
			pad: 0,
			colour: packed(colour),
			x,
			y,
			w,
			h,
		};
		let status = self.ops.rect(address(&call));
		self.check(status);
	}

	fn image(&mut self, pic: &Picture<'_>) -> bool {
		if self.failed.is_some() {
			return false;
		}
		let call = PdfImage {
			size: size_of::<PdfImage>() as u16,
			pad: 0,
			x: pic.x,
			y: pic.y,
			w: pic.w,
			h: pic.h,
			px_w: pic.px_w,
			px_h: pic.px_h,
			rgb: chunk_of(pic.rgb),
		};
		let status = self.ops.image(address(&call));
		// Pixels that are not the size they say draw nothing, as in `quill-pdf`; it does not fail the document.
		if status == QS_CORRUPT {
			return false;
		}
		self.check(status)
	}

	fn end_page(&mut self) {
		if self.failed.is_some() {
			return;
		}
		let status = self.ops.end_page();
		self.check(status);
	}

	fn finish(&mut self) -> Option<Vec<u8>> {
		let file = self.read_file();
		// The session is closed whatever happened, so the next export starts clean and the module frees the file.
		self.ops.close();
		file
	}
}

impl<O: Ops> Remote<O> {
	fn read_file(&mut self) -> Option<Vec<u8>> {
		if self.failed.is_some() {
			return None;
		}
		let mut done = PdfFinish {
			size: size_of::<PdfFinish>() as u16,
			pad: 0,
			len: 0,
		};
		let status = self.ops.finish(address_mut(&mut done));
		if !self.check(status) {
			return None;
		}
		let len = done.len as usize;
		let mut file: Vec<u8> = Vec::new();
		if file.try_reserve_exact(len).is_err() {
			self.failed = Some(quill_modabi::QS_NOMEMORY);
			return None;
		}
		file.resize(len, 0);
		let mut at = 0;
		// One call can give the whole file; the loop is for a module that gives less, and ends when it gives nothing.
		loop {
			let rest = file.get_mut(at..)?;
			let chunk = Chunk {
				addr: to_flat(rest.as_mut_ptr()),
				len: rest.len() as u32,
			};
			let mut written = 0u32;
			let status = self.ops.read(address(&chunk), address_mut(&mut written));
			if status != QS_OK && status != QS_MORE {
				self.check(status);
				return None;
			}
			at += written as usize;
			if status == QS_OK {
				break;
			}
			if written == 0 || at > len {
				self.failed = Some(QS_CORRUPT);
				return None;
			}
		}
		(at == len).then_some(file)
	}
}
