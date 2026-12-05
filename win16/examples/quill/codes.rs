// The Reveal Codes pane under the page: the separator and the rows of codes, drawn in GDI.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The pane's model is the app's (`App::codes_pane_in`): tokens placed in rows and columns of cells, the labels in CP437. The cells are the
//! OEM fixed font's, so a label needs no conversion, the rows wrap as the text screen's do and a click lands on the cell it was drawn in
//! (W16-100). The look is the graphics screen's: codes are chips (a button-face rectangle with a bevel), characters are black on white, a
//! selection is white on navy, and the caret is a steady 2-pixel bar before the token it stands in front of. The words come from string
//! resources, because the Windows 3.x data segment has no room for them as program data (W16-101); nothing here is data.

use quill_app::{CodesLook, CodesMetric};
use w16::*;

use crate::gdi::{self, FACE, SHADOW, WHITE};
use crate::{CELL, app, store};

/// The first string resource of the labels' words (`resources.json`): `quill_app::codes_words::id` counted from here.
const WORD_BASE: u32 = 300;
/// The pane's background and its text.
const PAPER: u32 = WHITE;
const INK: u32 = 0;

/// The word `id` of a label, from its string resource: the text into `out` and its length.
pub fn words(id: u8, out: &mut [u8]) -> usize {
	unsafe {
		LoadString(
			w16::HINST,
			WORD_BASE + u32::from(id),
			gdi::np(out.as_mut_ptr()),
			out.len() as u32,
		) as usize
	}
}

/// The rows of the page area's height `room` (client height less the toolbars, the ruler and the status bar) that the pane takes with its
/// separator, and the page's, from the app's own split: `None` while it is hidden, in the test mode or when the window is too small.
pub fn split(room: i32) -> Option<(usize, usize)> {
	let (_, ch) = unsafe { CELL };
	if !app().codes_shown() || ch == 0 {
		return None;
	}
	app().codes_split((room.max(0) as u32 / ch) as usize)
}

/// The height of the pane under the page, its separator included, in a client area `h` high.
pub fn height(room: i32) -> i32 {
	let (_, ch) = unsafe { CELL };
	split(room).map_or(0, |(_, pane)| (pane as i32 + 1) * ch as i32)
}

/// The number of rows to tell the app when `page` rows of the page show: the whole area's, from which its own split gives the page its
/// `page` back. Without the pane, the page's.
pub fn total_rows(page: usize) -> usize {
	if !app().codes_shown() {
		return page;
	}
	(page + 3..page + 80)
		.find(|total| {
			app()
				.codes_split(*total)
				.is_some_and(|(rows, _)| rows == page)
		})
		.unwrap_or(page)
}

/// Draws the separator across the top of the pane (`top` to `bottom`, `w` wide) and the `rows` rows of codes under it.
pub fn paint(dc: u32, (top, bottom, w): (i32, i32, i32), rows: usize) {
	let (cw, ch) = unsafe { CELL };
	let (cw, ch) = (cw as i32, ch as i32);
	let (app, s) = (app(), store());
	let cols = (w / cw).max(8) as usize;
	unsafe {
		SelectObject(dc, GetStockObject(10));
		SetBkMode(dc, gdi::TRANSPARENT);
		// The separator: a raised band, the title at its left and the long name of the token after the caret at its right.
		gdi::fill(dc, 0, top, w, ch, FACE);
		gdi::fill(dc, 0, top, w, 1, WHITE);
		gdi::fill(dc, 0, top + ch - 1, w, 1, SHADOW);
		SetTextColor(dc, INK);
		let mut title = [0u8; 16];
		let n = words(quill_app::codes_words::id::TITLE, &mut title);
		text(dc, cw, top, title.get(..n).unwrap_or(&[]));
		let name = app.codes_name(s);
		let name = name.bytes();
		let at = (cols as i32 - name.len() as i32 - 2).max(n as i32 + 3);
		text(dc, at * cw, top, name);
		gdi::fill(dc, 0, top + ch, w, bottom - top - ch, PAPER);
		let body = top + ch;
		app.codes_pane_in(s, rows, CodesMetric::cells(cols), |p| {
			let (x, y) = (p.col as i32 * cw, body + p.row as i32 * ch);
			let wide = p.w as i32 * cw;
			let ink = if p.selected {
				gdi::fill(dc, x, y, wide, ch, gdi::SELECTED_BG);
				WHITE
			} else if p.look == CodesLook::Code {
				// A chip: the button face with a bevel, light above and to the left and dark below and to the right.
				gdi::fill(dc, x, y, wide, ch, FACE);
				gdi::fill(dc, x, y, wide, 1, WHITE);
				gdi::fill(dc, x, y, 1, ch, WHITE);
				gdi::fill(dc, x, y + ch - 1, wide, 1, SHADOW);
				gdi::fill(dc, x + wide - 1, y, 1, ch, SHADOW);
				INK
			} else if p.look == CodesLook::Wrap {
				SHADOW
			} else {
				INK
			};
			SetTextColor(dc, ink);
			text(dc, x, y, p.text);
			if p.caret {
				gdi::fill(dc, x, y, 2, ch, INK);
			}
		});
	}
}

/// Draws cells of text over what is there, with the colour set.
unsafe fn text(dc: u32, x: i32, y: i32, cells: &[u8]) {
	if cells.is_empty() {
		return;
	}
	unsafe {
		TextOut(
			dc,
			x as u32,
			y as u32,
			cells.as_ptr() as u32,
			cells.len() as u32,
		);
	}
}

/// The rectangle's pieces for `Rect16`-taking callers: the pane's top and bottom in a client area `w` by `h`.
pub fn rect(w: i32, h: i32, room_top: i32, status: i32) -> Option<(i32, i32, i32, usize)> {
	let room = h - status - room_top;
	let (_, pane) = split(room)?;
	let ph = height(room);
	let bottom = h - status;
	Some((bottom - ph, bottom, w, pane))
}
