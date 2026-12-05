// Reveal Codes on the graphics screen: the splitter and the pane of chips under the page.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The pane is a white strip of rows 16 pixels high, the whole width of the screen, under a 4-pixel splitter (DOS-92). The app's flow model
//! (`App::codes_pane_in`) places the tokens along each row in the interface font's own widths: a character is drawn as it is, a code as a
//! chip, a button-face rectangle in a dark grey frame with its label in black, a soft return in grey, a token of the selection in white on
//! the selection's navy. The caret is a steady 2-pixel bar in the gap before the token it stands in front of, so the token after it is the
//! one Delete removes. The page's own caret is the one that blinks.

use quill_app::{cp437_to_ansi, App, CodesLook, CodesMetric};
use quill_core::layout::{Measure, GLYPHS};
use quill_core::store::ReadStore;

use crate::layout::{CodesArea, CODES_ROW};
use crate::ui::{outline, Ui, FACE, INK, LIGHT, SELECT, SHADOW};
use crate::{Rect, Rgb, Surface};

/// The pane's background.
const PAPER: Rgb = Rgb::WHITE;

/// The widths of the interface font's glyphs from 0x20, as the painter and the pointer both measure the pane.
pub fn widths<Sf: Surface + ?Sized>(sf: &mut Sf, font: Sf::Font) -> [u16; GLYPHS] {
	let mut adv = [0u16; GLYPHS];
	for (i, w) in adv.iter_mut().enumerate() {
		*w = sf.advance(font, (0x20 + i) as u8) as u16;
	}
	adv
}

/// Draws the splitter and the pane.
pub fn draw<Sf: Surface + ?Sized, M: Measure + Clone, S: ReadStore + ?Sized>(
	sf: &mut Sf,
	ui: &Ui<Sf::Font>,
	app: &App<M>,
	s: &S,
	area: &CodesArea,
) {
	let r = area.split;
	// The splitter: a raised bar in the button face.
	sf.fill_rect(r, FACE);
	sf.hline(r.left, r.right, r.top, LIGHT);
	sf.hline(r.left, r.right, r.bottom - 1, SHADOW);
	let pane = area.pane;
	sf.fill_rect(pane, PAPER);
	sf.clip(Some(pane));
	let adv = widths(sf, ui.font);
	let metric = CodesMetric::pixels(pane.width() as usize, &adv);
	let dy = (CODES_ROW - ui.height) / 2;
	app.codes_pane_in(s, area.rows, metric, |p| {
		let x = pane.left + p.col as i32;
		let y = pane.top + p.row as i32 * CODES_ROW;
		let chip = p.look == CodesLook::Code;
		// A chip's face is the token less the gap that parts it from the next; its label sits three pixels in.
		let face = Rect::new(x, y + 1, x + p.w as i32 - 2, y + CODES_ROW - 1);
		let (ink, ground) = if p.selected {
			(LIGHT, Some(SELECT))
		} else {
			match p.look {
				CodesLook::Code => (INK, None),
				CodesLook::Char => (INK, None),
				CodesLook::Wrap => (SHADOW, None),
			}
		};
		if chip {
			sf.fill_rect(face, ground.unwrap_or(FACE));
			if !p.selected {
				outline(sf, face, SHADOW);
			}
		} else if let Some(g) = ground {
			sf.fill_rect(Rect::new(x, y, x + p.w as i32, y + CODES_ROW), g);
		}
		let mut text = [0u8; 48];
		let n = p.text.len().min(text.len());
		for (d, b) in text.iter_mut().zip(p.text) {
			*d = cp437_to_ansi(*b);
		}
		if let Some(t) = text.get(..n) {
			ui.text(sf, x + if chip { 3 } else { 0 }, y + dy, t, ink);
		}
		if p.caret {
			let bar = (x - 2).max(pane.left);
			sf.fill_rect(Rect::new(bar, y, bar + 2, y + CODES_ROW), INK);
		}
	});
	sf.clip(None);
}
