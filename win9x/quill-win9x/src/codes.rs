// The Reveal Codes pane under the page: the separator and the rows of codes, drawn in GDI in the system colours.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The pane's model is the app's (`App::codes_pane`): tokens placed in rows and columns of cells, the labels in CP437. This file draws
//! them with the fixed OEM font the text view uses, so a cell is a character and the labels need no conversion (W9X-95). Codes are
//! chips on the button face with a raised bevel, characters are plain text on the window colour, the token after the caret is in the
//! selection colours and the tokens of a selection are on a lighter tint of them, all from the system scheme, so the pane follows a
//! change of scheme like the toolbars. The page's area above it is the app's split of the rows (`ui::codes_height`).

use alloc::vec::Vec;
use core::ptr::null;

use quill_app::{App, CodesLook};
use quill_heap::HeapStore;

use crate::gdi::{self, GdiMeasure};
use crate::scheme;
use crate::sys::*;

/// The separator's left text.
const TITLE: &[u8] = b" Reveal Codes ";

/// Draws the separator across the top of `r` and `rows` rows of codes under it, in cells `cw` by `ch` pixels.
///
/// # Safety
/// `dc` is a device context with the OEM fixed font selected.
pub unsafe fn paint(dc: Handle, r: &Rect, rows: usize, app: &App<GdiMeasure>, store: &HeapStore, cw: i32, ch: i32) {
	let (face, shadow, hilight) = (scheme::face(), scheme::shadow(), scheme::hilight());
	// The separator: a raised band, the title at its left and the long name of the token after the caret at its right.
	gdi::fill(dc, r.left, r.top, r.right, r.top + ch, face);
	gdi::fill(dc, r.left, r.top, r.right, r.top + 1, hilight);
	gdi::fill(dc, r.left, r.top + ch - 1, r.right, r.top + ch, shadow);
	SetBkMode(dc, TRANSPARENT);
	SetTextColor(dc, scheme::text());
	text(dc, r.left + cw, r.top, TITLE, ch);
	let name = app.codes_name(store);
	let name = name.bytes();
	if !name.is_empty() {
		let x = (r.right - (name.len() as i32 + 2) * cw).max(r.left + (TITLE.len() as i32 + 3) * cw);
		text(dc, x, r.top, name, ch);
	}
	// The rows: the window colour, then each token where the model put it.
	let body = r.top + ch;
	gdi::fill(dc, r.left, body, r.right, r.bottom, scheme::window());
	let (window_text, select, select_text) = (scheme::window_text(), scheme::select(), scheme::select_text());
	let tint = scheme::mix(select, scheme::window());
	app.codes_pane(store, rows, |p| {
		let x = r.left + p.col as i32 * cw;
		let y = body + p.row as i32 * ch;
		let cell = Rect {
			left: x,
			top: y,
			right: x + p.text.len() as i32 * cw,
			bottom: y + ch,
		};
		let (back, fore) = if p.caret {
			(Some(select), select_text)
		} else if p.selected {
			(Some(tint), window_text)
		} else {
			match p.look {
				CodesLook::Code => (Some(face), scheme::text()),
				CodesLook::Char => (None, window_text),
				CodesLook::Wrap => (None, shadow),
			}
		};
		if let Some(back) = back {
			gdi::fill(dc, cell.left, cell.top, cell.right, cell.bottom, back);
		}
		// A code that is not under the caret stands on the face with a raised edge: bright above and to the left, dark below and to the right.
		if p.look == CodesLook::Code && !p.caret && !p.selected {
			gdi::fill(dc, cell.left, cell.top, cell.right, cell.top + 1, hilight);
			gdi::fill(dc, cell.left, cell.top, cell.left + 1, cell.bottom, hilight);
			gdi::fill(dc, cell.left, cell.bottom - 1, cell.right, cell.bottom, shadow);
			gdi::fill(dc, cell.right - 1, cell.top, cell.right, cell.bottom, shadow);
		}
		SetTextColor(dc, fore);
		text(dc, x, y, p.text, ch);
	});
}

/// Draws cells of text with the current colours, over what is there.
unsafe fn text(dc: Handle, x: i32, y: i32, cells: &[u8], _ch: i32) {
	ExtTextOutA(dc, x, y, 0, null(), cells.as_ptr(), cells.len() as u32, null());
}

/// The long name of the token after the caret in the Windows code page, for the status bar's first pane: the app's cells are CP437, and
/// the letters outside ASCII are mapped through their Unicode value when Windows-1252 has the same one.
pub fn status_text(cells: &[u8]) -> Vec<u8> {
	cells
		.iter()
		.map(|&b| {
			if b < 0x80 {
				b
			} else {
				u8::try_from(quill_grid::cp437(b) as u32).unwrap_or(b'?')
			}
		})
		.collect()
}
