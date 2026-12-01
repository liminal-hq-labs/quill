// The placeholder box: where its lines and the digits of its code point go (CORE-213).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A character a build cannot draw is a box with its code point in hex in two rows of a 3 by 5 pixel digit font (`04` over `16` for
//! U+0416, `01F` over `600` for U+1F600), scaled by a whole number when the line is tall enough, and a plain box when it is not. This
//! module is only the geometry, in integers, so every painter (the page painter's `Surface`, Windows 3.x and Windows 95 `GDI`) draws the
//! same box from the same numbers; each supplies its own way to fill a rectangle.

/// The digits' glyphs, `0` to `F`: five rows of three bits, the top row in the high bits (`0b111_101_101_101_111` is a zero).
const DIGITS: [u16; 16] = [
	0b111_101_101_101_111,
	0b010_110_010_010_111,
	0b111_001_111_100_111,
	0b111_001_111_001_111,
	0b101_101_111_001_001,
	0b111_100_111_001_111,
	0b111_100_111_101_111,
	0b111_001_001_010_010,
	0b111_101_111_101_111,
	0b111_101_111_001_111,
	0b111_101_111_101_101,
	0b110_101_110_101_110,
	0b111_100_100_100_111,
	0b110_101_101_101_110,
	0b111_100_110_100_111,
	0b111_100_110_100_100,
];

/// The pixels a box needs at scale 1: the digits are 3 wide with a column between, 5 tall with a row between the two lines.
const ROWS: i32 = 11;

/// Where a placeholder's box and digits go.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Boxed {
	/// The outer edge: left, top, right, bottom (exclusive).
	pub outer: [i32; 4],
	/// The code point, as the six hex digits it is shown with (the first two are 0 below U+10000, and not drawn).
	digits: [u8; 6],
	/// Digits to a row: 2 for a code point below U+10000, 3 above.
	per_row: i32,
	/// The size of one pixel of a digit; 0 when the box is too small for digits and is drawn plain.
	pub scale: i32,
	/// Where the digits start, left and top.
	origin: (i32, i32),
}

impl Boxed {
	/// The box for `cp` in a cell `w` wide and a line `h` tall whose top left is `(x, y)`: it takes the cell but a pixel's gap on every
	/// side but the left, so two neighbours stay apart.
	pub fn new(cp: char, x: i32, y: i32, w: i32, h: i32) -> Boxed {
		let gap = i32::from(w > 3 && h > 4);
		let outer = [x, y + gap, x + (w - gap).max(1), y + (h - gap).max(1)];
		let value = u32::from(cp);
		let mut digits = [0u8; 6];
		for (i, slot) in digits.iter_mut().enumerate() {
			*slot = ((value >> (4 * (5 - i))) & 0xF) as u8;
		}
		let per_row = if value > 0xFFFF { 3 } else { 2 };
		let (inner_w, inner_h) = (outer[2] - outer[0] - 2, outer[3] - outer[1] - 2);
		let across = per_row * 4 - 1;
		let scale = (inner_h / ROWS).min(inner_w / across).max(0);
		let (dw, dh) = (across * scale, ROWS * scale);
		Boxed {
			outer,
			digits,
			per_row,
			scale,
			origin: (
				outer[0] + 1 + (inner_w - dw) / 2,
				outer[1] + 1 + (inner_h - dh) / 2,
			),
		}
	}

	/// Calls `fill(left, top, right, bottom)` for each lit pixel of the digits, a pixel being `scale` square.
	pub fn digit_rects(&self, mut fill: impl FnMut(i32, i32, i32, i32)) {
		let k = self.scale;
		let first = if self.per_row == 3 { 0 } else { 2 };
		for at in 0..self.per_row * 2 {
			let (line, slot) = (at / self.per_row, at % self.per_row);
			let digit = self.digits.get((first + at) as usize).copied().unwrap_or(0);
			let glyph = DIGITS.get(usize::from(digit)).copied().unwrap_or(0);
			for bit in 0..15 {
				if k > 0 && glyph >> (14 - bit) & 1 != 0 {
					let x = self.origin.0 + (slot * 4 + bit % 3) * k;
					let y = self.origin.1 + (line * 6 + bit / 3) * k;
					fill(x, y, x + k, y + k);
				}
			}
		}
	}
}
