// The seam between the walk over a document and the PDF writer behind it (ARCH-42).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Where `quill-pdfdoc`'s pages go. The walk over a laid-out document says what to draw (text runs, rectangles, pictures as rows)
//! through a [`Writer`]; [`Static`] writes them with `quill-pdf` linked into the program, as the GTK client and the host tests do,
//! and the Windows 95 shell's own `Writer` hands them to `QUILLPDF.DLL` (W9X-136). Every implementation produces the same file for the
//! same calls.

use alloc::vec::Vec;

use quill_pdf::{Info, Page, Pdf, Picture, Rgb, Run};

/// One document being written: a begin, pages (a page, what is drawn on it, the end of the page), and a finish that gives the file.
///
/// The calls come in this order: `begin` once; then for each page `begin_page`, any number of `text`, `rect` and `image`, `end_page`;
/// then `finish`. An implementation that fails remembers it and answers `None` from `finish`; the walk does not stop for it.
pub trait Writer {
	/// Starts the document. False when it cannot be started (the walk then draws nothing it needs to keep).
	fn begin(&mut self, info: &Info<'_>) -> bool;
	/// Starts a page `width` by `height` device units at `dpi` units to the inch.
	fn begin_page(&mut self, width: i32, height: i32, dpi: u16);
	/// Shows a run of text.
	fn text(&mut self, run: &Run<'_>);
	/// Fills the rectangle with its top left at (`x`, `y`).
	fn rect(&mut self, colour: Rgb, x: i32, y: i32, w: i32, h: i32);
	/// Places a picture of 24-bit rows. False when the writer drew nothing.
	fn image(&mut self, pic: &Picture<'_>) -> bool;
	/// Ends the page.
	fn end_page(&mut self);
	/// Ends the document and gives the file, or `None` when the writer failed at any step.
	fn finish(&mut self) -> Option<Vec<u8>>;
}

/// `quill-pdf` linked into the program: the writer every shell had before the PDF module existed.
#[derive(Default)]
pub struct Static {
	pdf: Option<Pdf>,
	page: Option<Page>,
}

impl Static {
	/// A writer with no document open.
	pub fn new() -> Static {
		Static::default()
	}
}

impl Writer for Static {
	fn begin(&mut self, info: &Info<'_>) -> bool {
		self.pdf = Some(Pdf::new(info));
		self.page = None;
		true
	}

	fn begin_page(&mut self, width: i32, height: i32, dpi: u16) {
		self.end_page();
		self.page = Some(Page::new(width, height, dpi));
	}

	fn text(&mut self, run: &Run<'_>) {
		if let Some(page) = self.page.as_mut() {
			page.text(run);
		}
	}

	fn rect(&mut self, colour: Rgb, x: i32, y: i32, w: i32, h: i32) {
		if let Some(page) = self.page.as_mut() {
			page.rect(colour, x, y, w, h);
		}
	}

	fn image(&mut self, pic: &Picture<'_>) -> bool {
		self.page.as_mut().is_some_and(|page| page.image(pic))
	}

	fn end_page(&mut self) {
		if let (Some(page), Some(pdf)) = (self.page.take(), self.pdf.as_mut()) {
			pdf.add_page(page);
		}
	}

	fn finish(&mut self) -> Option<Vec<u8>> {
		self.end_page();
		self.pdf.take().map(Pdf::finish)
	}
}
