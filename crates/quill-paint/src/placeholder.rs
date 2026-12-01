// Drawing the box of a character the surface has no glyph for (CORE-213).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The box is a one pixel frame in the text colour at half intensity (halfway to the paper), with the code point's hex digits inside
//! it in the text colour, from [`quill_core::placeholder::Boxed`], which says where each goes.

use quill_core::placeholder::Boxed;

use crate::{Rect, Rgb, Surface};

/// The colour halfway between `ink` and `paper`.
fn half(ink: Rgb, paper: Rgb) -> Rgb {
	let mid = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
	Rgb(
		mid(ink.0, paper.0),
		mid(ink.1, paper.1),
		mid(ink.2, paper.2),
	)
}

/// Draws `b`: its frame, then its digits when it is tall enough for them.
pub fn draw<Sf: Surface>(sf: &mut Sf, b: &Boxed, ink: Rgb, paper: Rgb) {
	let [left, top, right, bottom] = b.outer;
	let frame = half(ink, paper);
	sf.hline(left, right, top, frame);
	sf.hline(left, right, bottom - 1, frame);
	sf.vline(left, top, bottom, frame);
	sf.vline(right - 1, top, bottom, frame);
	b.digit_rects(|x0, y0, x1, y1| sf.fill_rect(Rect::new(x0, y0, x1, y1), ink));
}
