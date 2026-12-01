// quill-modpic: the picture module's logic. A session over the bytes of one picture file, in chunks the caller holds, that hands out
// rows at the size the picture is shown.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The logic behind `QUILLPIC.DMD` (and, later, the Windows packagings), written against what the module interface gives it
//! (docs/plans/modules.md section 4): slices of file bytes and a block of rows to write, never an address. A platform's glue turns
//! the addresses of `quill-modabi` into slices and calls this crate; the host tests call it directly.
//!
//! **Rows by slices.** [`Session::rows`] writes the next rows of the picture scaled to the shown size, `MORE` until the last. A
//! PNG decoder is a loop that pushes each row to a callback, so a session that is asked for rows in slices decodes the file again
//! from its start for every call and keeps only the rows that call asked for. A caller that wants speed asks for every row in one
//! call, which decodes once (the DOS shell does). The rows are in the order the scaler makes them, top first, as `quill-image` gives
//! them; the caller turns them into the order its bitmap wants.
//!
//! **Working memory.** The inflater's window is the caller's block (`window`); the decoder's row buffers are locals, on the caller's
//! stack as they are in a program with the decoder linked in (docs/plans/modules.md CORE-91: the DOS packaging leaves them there; the
//! Windows 3.x packaging moves them into a work block).

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

use quill_formats::io::Source;
use quill_image::png;
use quill_image::scale::{Scaler, MAX_OUT};
use quill_image::ImageError;
use quill_modabi::{Status, QS_CORRUPT, QS_MORE, QS_OK, QS_TOO_LARGE, QS_UNSUPPORTED};

pub use quill_inflate::WINDOW;

/// The module's calls over flat addresses (DOS and Windows 95, where a pointer is 32 bits).
#[cfg(target_pointer_width = "32")]
pub mod flat;

/// The picture container id of PNG, as `quill-picture` (and the document's picture table) number it. Kind 0 is BMP, which is never
/// decoded here.
pub const KIND_PNG: u16 = 1;

/// The most chunks a picture's bytes may come in.
pub const MAX_CHUNKS: usize = 8;

/// What a picture is, as the header says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
	pub width: u32,
	pub height: u32,
}

/// A [`Source`] over a list of byte slices, read in order.
struct Chunks<'a> {
	parts: [&'a [u8]; MAX_CHUNKS],
	count: usize,
	part: usize,
}

impl Source for Chunks<'_> {
	fn read(&mut self, out: &mut [u8]) -> usize {
		let mut done = 0;
		while done < out.len() && self.part < self.count {
			let Some(part) = self.parts.get_mut(self.part) else {
				break;
			};
			let n = part.len().min(out.len() - done);
			let (head, rest) = part.split_at(n);
			if let Some(target) = out.get_mut(done..done + n) {
				target.copy_from_slice(head);
			}
			*part = rest;
			done += n;
			if part.is_empty() {
				self.part += 1;
			}
		}
		done
	}
}

fn status_of(error: ImageError) -> Status {
	match error {
		ImageError::BadFile => QS_CORRUPT,
		ImageError::Unsupported => QS_UNSUPPORTED,
		ImageError::TooLarge => QS_TOO_LARGE,
	}
}

/// An open picture: its bytes, its header, and how many of its shown rows have been handed out.
pub struct Session<'a> {
	parts: [&'a [u8]; MAX_CHUNKS],
	count: usize,
	header: Header,
	next: u32,
}

impl<'a> Session<'a> {
	/// Opens the picture of container `kind` whose file is `parts` in order, and reads its header. Only PNG is a kind here
	/// (`QS_UNSUPPORTED` for another); a damaged header is `QS_CORRUPT`, and more than [`MAX_CHUNKS`] parts `QS_TOO_LARGE`.
	pub fn open(kind: u16, parts: &[&'a [u8]]) -> Result<Session<'a>, Status> {
		if kind != KIND_PNG {
			return Err(QS_UNSUPPORTED);
		}
		if parts.len() > MAX_CHUNKS {
			return Err(QS_TOO_LARGE);
		}
		let mut held: [&'a [u8]; MAX_CHUNKS] = [&[]; MAX_CHUNKS];
		for (slot, part) in held.iter_mut().zip(parts) {
			*slot = part;
		}
		let session = Session {
			parts: held,
			count: parts.len(),
			header: Header {
				width: 0,
				height: 0,
			},
			next: 0,
		};
		let (width, height) = png::read_size(&mut session.source()).map_err(status_of)?;
		Ok(Session {
			header: Header { width, height },
			..session
		})
	}

	fn source(&self) -> Chunks<'a> {
		Chunks {
			parts: self.parts,
			count: self.count,
			part: 0,
		}
	}

	/// The picture's size in pixels.
	pub fn header(&self) -> Header {
		self.header
	}

	/// How many rows of the shown size have been handed out.
	pub fn next_row(&self) -> u32 {
		self.next
	}

	/// Decodes the whole picture once and calls `sink(k, row)` for each of its `shown_height` rows, scaled to `shown_width`, `k` counting
	/// from 0 at the top (red, green, blue for each pixel). This is the shape a program that draws a row as it arrives wants (the DOS shell,
	/// which has no room for the whole picture); [`Session::rows`] is for a caller that holds the rows. Needs no row buffer from the caller.
	/// The sink is a trait object so the decoder is instantiated once, in every caller (a module's size is its decoder's).
	pub fn stream(
		&self,
		window: &mut [u8; WINDOW],
		shown_width: usize,
		shown_height: u32,
		sink: &mut dyn FnMut(u32, &[u8]),
	) -> Result<(), Status> {
		if shown_width == 0 || shown_width > MAX_OUT || shown_height == 0 {
			return Err(QS_TOO_LARGE);
		}
		let mut scaler = Scaler::new(self.header.height, shown_width, shown_height);
		png::decode_rows(&mut self.source(), window, |_, rgb| {
			scaler.push(rgb, |k, row| {
				sink(k, row.get(..shown_width * 3).unwrap_or(&[]))
			});
		})
		.map(|_| ())
		.map_err(status_of)
	}

	/// Writes up to `max` of the next rows of the picture, scaled to `shown_width` by `shown_height`, into `dst`: row `i` of this call
	/// starts `i * stride` bytes into `dst` and holds `shown_width` pixels of red, green, blue. Answers how many rows it wrote and whether
	/// that was the last of them: `Ok((n, true))` once the picture's every row has been handed out, `Ok((n, false))` for more.
	/// A picture that stops early or is damaged answers the status `quill-image`'s error maps to; rows already written stay.
	pub fn rows(
		&mut self,
		window: &mut [u8; WINDOW],
		dst: &mut [u8],
		stride: usize,
		shown_width: usize,
		shown_height: u32,
		max: u32,
	) -> Result<(u32, bool), Status> {
		if shown_width == 0
			|| shown_width > MAX_OUT
			|| shown_height == 0
			|| stride < shown_width * 3
		{
			return Err(QS_TOO_LARGE);
		}
		let (first, end) = (self.next, self.next.saturating_add(max).min(shown_height));
		if first >= shown_height {
			return Ok((0, true));
		}
		let mut written = 0u32;
		let mut missing = false;
		// One decode serves both shapes, so a module carries the decoder once: the rows this call asked for are kept, the rest skipped.
		let result = self.stream(window, shown_width, shown_height, &mut |k, row| {
			if k >= first && k < end {
				let at = (k - first) as usize * stride;
				match dst.get_mut(at..at + shown_width * 3) {
					Some(out) => {
						out.copy_from_slice(row);
						written = written.max(k - first + 1);
					}
					None => missing = true,
				}
			}
		});
		if missing {
			return Err(QS_TOO_LARGE);
		}
		// Rows a picture that stops early never made are not written; a picture that ends short of the shown height is damaged.
		self.next = first + written;
		match result {
			Ok(()) if self.next >= shown_height => Ok((written, true)),
			Ok(()) if self.next >= end => Ok((written, false)),
			Ok(()) => Err(QS_CORRUPT),
			Err(status) => Err(status),
		}
	}
}

/// The status a call answers: `QS_OK` for the last rows, `QS_MORE` for more.
pub const fn status_for(done: bool) -> Status {
	if done {
		QS_OK
	} else {
		QS_MORE
	}
}
