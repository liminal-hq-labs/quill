// Reveal Codes on the text screen: the separator and the pane's rows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The text pane sits between the page and the status line (DOS-90): a separator row of `═` in the menu bar's colours with the title at
//! its left and the long name of the token after the caret at its right, then the pane's rows. Codes are yellow on blue (bright in
//! mono), characters are drawn as the page draws plain text, a soft return is dim, the token after the caret is in reverse and a
//! selection is in its own attribute. Formats are shown by the codes, never by colour.

use quill_core::layout::Measure;
use quill_core::store::ReadStore;
use quill_grid::{attr, Grid, COLS};

use crate::codes_text::Look;
use crate::{App, Scheme};

/// Draws the separator at row `bar` and the pane in the `rows` rows under it.
pub(crate) fn draw<M: Measure + Clone, S: ReadStore + ?Sized, const ROWS: usize>(
	app: &App<M>,
	s: &S,
	g: &mut Grid<ROWS>,
	bar: usize,
	rows: usize,
) {
	let colour = app.scheme == Scheme::Colour;
	// Codes, characters, soft returns, the token after the caret, a selection.
	let (code, plain, wrap, caret, selected) = if colour {
		(0x1E, attr::TEXT, 0x18, 0x70, 0x30)
	} else {
		(0x0F, 0x07, 0x07, 0x70, 0x71)
	};
	g.fill(0, bar, COLS, 1, 0xCD, attr::CHROME);
	g.text(3, bar, b" Reveal Codes ", attr::CHROME);
	let name = app.codes_name(s);
	let name = name.bytes();
	if !name.is_empty() {
		let width = name.len() + 2;
		let at = COLS.saturating_sub(width + 2).max(17);
		g.put(at, bar, b' ', attr::CHROME);
		g.text(at + 1, bar, name, attr::CHROME);
		g.put(at + 1 + name.len(), bar, b' ', attr::CHROME);
	}
	app.codes_pane(s, rows, |p| {
		let base = match p.look {
			Look::Code => code,
			Look::Char => plain,
			Look::Wrap => wrap,
		};
		let a = if p.caret {
			caret
		} else if p.selected {
			selected
		} else {
			base
		};
		g.text(p.col, bar + 1 + p.row, p.text, a);
	});
}
