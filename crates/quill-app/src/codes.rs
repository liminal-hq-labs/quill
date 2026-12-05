// Reveal Codes: the editor's side. The state, the slot, stepping by token, typing between codes and the pane's flow model.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `quill_core::codes` derives the codes from the document and knows no strings. This file is what every build has of the editor's
//! side: whether the pane is shown and how tall it is, the split of the rows, and the state the slot is kept in. The rest (the **slot**,
//! Left and Right stepping one token at a time, text typed at a slot taking the format the codes before it make, the labels and the flow
//! model that cuts a story into the pane's rows) is `codes_text`, which only a build that draws the pane compiles (feature
//! `codes-text`); the others take the stubs at the end of this file, so no label text and no derivation is linked into them.
//!
//! The pane has no scroll position (CORE-188): each paint starts a few lines above the caret's line and skips the rows the caret does
//! not need, so the caret's row is the pane's middle row, or as low as the start of the document allows.

use quill_core::layout::{Measure, GLYPHS};
use quill_core::store::ReadStore;
#[cfg(not(feature = "codes-text"))]
use quill_core::store::Store;
use quill_grid::COLS;

use crate::App;

/// Where a build's shell finds the words of the labels when they are not in the program (Windows 3.x): the text of word `id` into `out`,
/// and its length (W16-101).
pub type Words = fn(u8, &mut [u8]) -> usize;

/// How the pane measures its tokens: in the text screen's cells (a token is as wide as its label), or in the pixels of an interface font whose
/// widths the shell hands over, with a code drawn as a chip that needs room for its frame (DOS-92).
#[derive(Copy, Clone)]
pub struct CodesMetric<'a> {
	/// The width of a row, in the same units.
	pub cap: usize,
	adv: Option<&'a [u16; GLYPHS]>,
}

/// The room a chip takes beyond its label, in pixels: three each side and a gap of two between chips.
pub const CHIP_PAD: usize = 8;

impl<'a> CodesMetric<'a> {
	/// 80 cells of one unit each.
	pub const CELLS: CodesMetric<'static> = CodesMetric {
		cap: COLS,
		adv: None,
	};

	/// Cells of one unit each, `cap` to a row: a window narrower or wider than the text screen's 80 columns.
	pub const fn cells(cap: usize) -> CodesMetric<'static> {
		CodesMetric { cap, adv: None }
	}

	/// `cap` pixels, the glyphs `adv` wide from 0x20 on.
	pub fn pixels(cap: usize, adv: &'a [u16; GLYPHS]) -> Self {
		CodesMetric {
			cap,
			adv: Some(adv),
		}
	}

	/// The width of a label.
	pub fn width(&self, text: &[u8], chip: bool) -> usize {
		let Some(adv) = self.adv else {
			return text.len();
		};
		let glyphs: usize = text
			.iter()
			.map(|b| {
				cp437_to_ansi(*b)
					.checked_sub(0x20)
					.and_then(|i| adv.get(usize::from(i)))
					.map_or(0, |w| usize::from(*w))
			})
			.sum();
		glyphs + if chip { CHIP_PAD } else { 0 }
	}
}

/// A cell of the pane's CP437 labels as the Windows-1252 byte the interface font draws, `?` for what it has no letter for.
pub fn cp437_to_ansi(b: u8) -> u8 {
	if b < 0x80 {
		b
	} else {
		u8::try_from(quill_grid::cp437(b) as u32).unwrap_or(b'?')
	}
}

/// The smallest pane, as a percentage of the text rows.
pub const SIZE_MIN: u8 = 15;
/// The largest pane.
pub const SIZE_MAX: u8 = 70;
/// The pane's height when `QUILL.INI` says nothing.
pub const SIZE_DEFAULT: u8 = 30;
/// The fewest rows the pane has.
const PANE_MIN: usize = 2;
/// The fewest rows the page keeps.
const PAGE_MIN: usize = 3;

/// What the editor remembers about the pane: about 12 bytes in `App`.
#[derive(Copy, Clone)]
#[cfg_attr(not(feature = "codes-text"), allow(dead_code))]
pub(crate) struct State {
	/// The pane is on screen.
	pub shown: bool,
	/// The shell draws the pane (`App::set_codes_pane`); without it the command does nothing and the menu item is greyed.
	pub supported: bool,
	/// The pane's height as a percentage of the text rows, 15 to 70.
	pub size: u8,
	/// The slot the caret was last put at, valid while the caret and the story's revision are what they were.
	pub slot: u8,
	pub slot_at: u32,
	pub slot_rev: u32,
	/// The shell's own source of the labels' words; the program's table when it has none.
	pub words: Option<Words>,
}

impl State {
	pub(crate) const fn new() -> State {
		State {
			shown: false,
			supported: false,
			size: SIZE_DEFAULT,
			slot: 0,
			slot_at: 0,
			slot_rev: 0,
			words: None,
		}
	}
}

impl<M: Measure + Clone> App<M> {
	/// True while the pane is on screen.
	pub fn codes_shown(&self) -> bool {
		self.codes.shown && self.codes.supported
	}

	/// A shell that draws the pane says so, which turns the menu item and the keys on; one that does not leaves the item greyed.
	pub fn set_codes_pane(&mut self, on: bool) {
		// A build compiled without `codes-text` has no pane to draw, whatever its shell says.
		self.codes.supported = on && cfg!(feature = "codes-text");
		if !on {
			self.codes.shown = false;
		}
	}

	/// Gives the labels their words from the shell, in place of the program's table (which the Windows 3.x build leaves out).
	pub fn set_codes_words(&mut self, words: Words) {
		self.codes.words = Some(words);
	}

	/// The pane's height as a percentage of the page area (15 to 70).
	pub fn codes_size(&self) -> u8 {
		self.codes.size
	}

	/// Sets the pane's height as a percentage of the page area, which `QUILL.INI` keeps.
	pub fn set_codes_size(&mut self, percent: u8) {
		self.codes.size = percent.clamp(SIZE_MIN, SIZE_MAX);
	}

	/// The rows the page and the pane take of `total` text rows when the pane is shown: the pane is `CodesSize` percent, at least two
	/// rows, the separator takes one and the page keeps at least three. `None` when there is no room for both.
	pub fn codes_split(&self, total: usize) -> Option<(usize, usize)> {
		let pane = (total * usize::from(self.codes.size) + 50) / 100;
		let pane = pane.max(PANE_MIN);
		let page = total.checked_sub(pane + 1)?;
		(page >= PAGE_MIN).then_some((page, pane))
	}

	/// A drag of the separator that leaves `pane` rows to the pane in an area of `total` rows: the pane keeps at least two rows and the
	/// page three, and `CodesSize` becomes the percentage that gives the pane that many (rounded up, so the split comes back to it).
	pub fn codes_resize(&mut self, total: usize, pane: i32) {
		let most = total.saturating_sub(PAGE_MIN + 1).max(PANE_MIN);
		let pane = usize::try_from(pane).unwrap_or(0).clamp(PANE_MIN, most);
		let percent = (pane * 100).div_ceil(total.max(1));
		self.set_codes_size(percent.min(usize::from(SIZE_MAX)) as u8);
	}

	/// Brings the caret back into a page the pane has made shorter.
	pub(crate) fn keep_caret_in_view<S: ReadStore + ?Sized>(&mut self, s: &S) {
		self.scroll(s);
	}

	/// The rows of the page and of the pane in a screen of `total` text rows: all of them and none while the pane is hidden.
	pub(crate) fn codes_rows(&self, total: usize) -> (usize, usize) {
		if !self.codes_shown() {
			return (total, 0);
		}
		self.codes_split(total).unwrap_or((total, 0))
	}

	/// View > Reveal Codes.
	pub(crate) fn codes_toggle(&mut self) {
		if !self.codes.supported {
			return;
		}
		if self.codes.shown {
			self.codes.shown = false;
		} else if self.codes_split(self.rows).is_some() {
			self.codes.shown = true;
		} else {
			self.msg.set("The window is too small to reveal codes.");
		}
	}
}

#[cfg(not(feature = "codes-text"))]
impl<M: Measure + Clone> App<M> {
	/// Without the pane's code there is nothing to step over: the keys move the caret as they always did.
	pub(crate) fn codes_step<S: ReadStore + ?Sized>(&mut self, _: &S, _: bool) -> bool {
		false
	}

	pub(crate) fn codes_typing<S: Store + ?Sized>(&mut self, _: &mut S) {}

	/// Nor is there a pane to press in.
	pub fn codes_press<S: ReadStore + ?Sized>(
		&mut self,
		_: &S,
		_: usize,
		_: CodesMetric,
		_: (usize, usize),
		_: bool,
	) -> Option<u32> {
		None
	}

	pub fn codes_drag<S: ReadStore + ?Sized>(
		&mut self,
		_: &S,
		_: usize,
		_: CodesMetric,
		_: (usize, usize),
		_: u32,
	) {
	}

	pub(crate) fn codes_delete<S: Store + ?Sized>(&mut self, _: &mut S, _: bool) -> bool {
		false
	}
}
