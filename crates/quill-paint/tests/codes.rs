// Reveal Codes on the graphics screen: the layout, the clicks and the splitter, played through `Gfx` against the geometry the painter draws with.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use quill_app::mouse::{Ctx, Ev};
use quill_app::{CodesLook, CodesMetric, Command, Key};
use quill_core::layout::{Measure, GLYPHS};
use quill_host::script::MemFiles;
use quill_host::HostStore;
use quill_paint::layout::{Layout, CODES_ROW, SPLIT_H};
use quill_paint::pointer::Gfx;
use quill_paint::shell::{self, SCREEN_H};
use quill_paint::ui::ui_font;
use quill_strike::StrikeMeasure;

struct Rig {
	app: TApp,
	s: HostStore,
	f: MemFiles,
	g: Gfx,
	adv: [u16; GLYPHS],
	tick: u32,
}

impl Rig {
	fn shown() -> Rig {
		let (mut app, s, f) = open_doc("letter.rtf");
		app.set_codes_pane(true);
		let mut m = StrikeMeasure::new(strikes());
		let mut adv = [0u16; GLYPHS];
		m.widths(&ui_font(), &mut adv);
		let mut rig = Rig {
			app,
			s,
			f,
			g: Gfx::new(&mut m),
			adv,
			tick: 0,
		};
		shell::sync_view(&mut rig.app, &rig.s);
		rig.app
			.command(&mut rig.s, &mut rig.f, Command::RevealCodes);
		shell::sync_view(&mut rig.app, &rig.s);
		rig
	}

	fn ev(&mut self, ev: Ev) {
		self.tick += 1;
		let ctx = Ctx {
			shift: false,
			tick: self.tick * 100,
		};
		self.g
			.handle(&mut self.app, &mut self.s, &mut self.f, ev, ctx);
	}

	fn click(&mut self, x: i32, y: i32) {
		self.ev(Ev::Move { x, y });
		self.ev(Ev::Down { x, y });
		self.ev(Ev::Up { x, y });
	}

	fn drag(&mut self, a: (i32, i32), b: (i32, i32)) {
		self.ev(Ev::Move { x: a.0, y: a.1 });
		self.ev(Ev::Down { x: a.0, y: a.1 });
		self.ev(Ev::Move { x: b.0, y: b.1 });
		self.ev(Ev::Up { x: b.0, y: b.1 });
	}

	fn metric(&self, width: i32) -> CodesMetric<'_> {
		CodesMetric::pixels(width as usize, &self.adv)
	}
}

#[test]
fn the_page_the_splitter_and_the_pane_tile_the_area_under_the_ruler() {
	let rig = Rig::shown();
	let lay = Layout::of(&rig.app);
	let area = lay.codes.expect("the pane is shown");
	let status = lay.status.unwrap();
	assert_eq!(
		area.pane.bottom, status.top,
		"the pane ends at the status line"
	);
	assert_eq!(area.pane.height(), area.rows as i32 * CODES_ROW);
	assert_eq!(area.split.height(), SPLIT_H);
	assert_eq!(area.split.bottom, area.pane.top);
	// The page and its horizontal bar fill what is above the splitter, and the vertical bar spans the page only.
	let above = lay.hbar.map_or(lay.page.bottom, |b| b.bottom);
	assert_eq!(above, area.split.top);
	assert_eq!(lay.vbar.top + lay.vbar.height(), lay.page.bottom);
	// The pane is the app's split of the rows between the ruler and the status line.
	let total = ((SCREEN_H - status.height() - lay.ruler.unwrap().bottom) / CODES_ROW) as usize;
	assert_eq!(area.total, total);
	assert_eq!(
		rig.app.codes_split(total).map(|(_, rows)| rows),
		Some(area.rows)
	);
}

#[test]
fn hiding_the_pane_gives_the_page_its_rows_back() {
	let mut rig = Rig::shown();
	let shown = Layout::of(&rig.app).page.bottom;
	rig.app.key(&mut rig.s, &mut rig.f, Key::AltF(3));
	shell::sync_view(&mut rig.app, &rig.s);
	let lay = Layout::of(&rig.app);
	assert!(lay.codes.is_none());
	assert!(lay.page.bottom > shown);
	assert_eq!(
		lay.hbar.map_or(lay.page.bottom, |b| b.bottom),
		lay.status.unwrap().top
	);
}

#[test]
fn a_click_on_either_half_of_every_token_puts_the_caret_before_or_after_it() {
	let first = Rig::shown();
	let area = Layout::of(&first.app).codes.unwrap();
	let mut tokens = Vec::new();
	first
		.app
		.codes_pane_in(&first.s, area.rows, first.metric(area.pane.width()), |p| {
			if p.look != CodesLook::Wrap {
				tokens.push((p.at, p.slot, p.row, p.col, p.w, p.hard));
			}
		});
	assert!(tokens.len() > 40);
	for (i, &(at, slot, row, col, w, hard)) in tokens.iter().enumerate() {
		let y = area.pane.top + row as i32 * CODES_ROW + CODES_ROW / 2;
		// A press near the left edge of the token.
		let mut rig = Rig::shown();
		rig.click(col as i32 + 1, y);
		assert_eq!(rig.app.codes_caret(&rig.s), (at, slot), "left of token {i}");
		assert!(rig.app.selection().is_none());
		// And near its right edge: before the next token on the row, or before a paragraph end that ends it.
		if w > 3 || hard {
			let mut rig = Rig::shown();
			rig.click(col as i32 + w as i32 - 2, y);
			let want = match (hard, tokens.get(i + 1)) {
				(true, _) | (_, None) => (at, slot),
				(false, Some(n)) => (n.0, n.1),
			};
			assert_eq!(rig.app.codes_caret(&rig.s), want, "right of token {i}");
		}
	}
}

#[test]
fn a_click_in_the_pane_follows_the_caret_and_the_page_shows_it() {
	let mut rig = Rig::shown();
	let area = Layout::of(&rig.app).codes.unwrap();
	let before = rig.app.caret();
	// Row 3 of the pane, a few pixels in: a caret somewhere else in the letter.
	rig.click(150, area.pane.top + 3 * CODES_ROW + 4);
	assert_ne!(rig.app.caret(), before);
	assert!(rig.app.codes_caret(&rig.s).1 <= 32);
}

#[test]
fn dragging_the_splitter_resizes_the_pane_in_whole_rows_and_the_page_follows() {
	let mut rig = Rig::shown();
	let before = Layout::of(&rig.app).codes.unwrap();
	let mid = before.split.top + SPLIT_H / 2;
	rig.drag((100, mid), (100, mid - 3 * CODES_ROW));
	let after = Layout::of(&rig.app).codes.unwrap();
	assert_eq!((before.rows, before.total, after.rows), (7, 22, 10));
	assert_eq!(after.pane.height(), after.rows as i32 * CODES_ROW);
	assert!(rig.app.codes_size() > 30);
	// The view's height follows, so the caret stays on the page: the app's rows are the page's.
	let page = Layout::of(&rig.app).page;
	let rows = (quill_chrome::view::log(page.height(), shell::pct(&rig.app)) / 16).max(1) as usize;
	assert_eq!(rig.app.page_rows(), rows);
	// Down again, past the foot: the pane keeps at least its 15 percent.
	let mid = after.split.top + SPLIT_H / 2;
	rig.drag((100, mid), (100, 470));
	assert_eq!(rig.app.codes_size(), 15);
	assert!(Layout::of(&rig.app).codes.unwrap().rows >= 2);
}

#[test]
fn a_press_that_misses_the_pane_and_the_splitter_is_the_pages() {
	let mut rig = Rig::shown();
	let area = Layout::of(&rig.app).codes.unwrap();
	let size = rig.app.codes_size();
	rig.click(200, area.split.top - 20);
	assert_eq!(rig.app.codes_size(), size);
	assert!(rig.app.codes_shown());
}
