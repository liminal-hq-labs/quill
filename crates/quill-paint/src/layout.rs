// Where the screen's parts are: the bars, the ruler, the page and the scroll bars, from the View menu's choices.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Pure arithmetic over `quill_chrome::view`'s sizes. A pointer asks the same [`Layout`] the painter draws with, so a click lands on
//! what is on the screen.

use quill_app::App;
use quill_chrome::view::{hscroll_max_at, rows, scroll_layout, RULER_H};
use quill_core::layout::Measure;

use crate::shell::{MENU_H, SCREEN_H, SCREEN_W, STATUS_H};
use crate::Rect;

/// The width of the vertical scroll bar and the height of the horizontal one.
pub const BAR: i32 = 16;

/// The height of the splitter between the page and the Reveal Codes pane.
pub const SPLIT_H: i32 = 4;
/// The height of a row of the pane.
pub const CODES_ROW: i32 = 16;

/// The Reveal Codes pane and its splitter, under the page and its horizontal scroll bar (DOS-92).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CodesArea {
	/// The bar a drag of which resizes the pane.
	pub split: Rect,
	/// The pane, `rows` rows of 16 pixels, as wide as the screen.
	pub pane: Rect,
	/// The rows of the pane.
	pub rows: usize,
	/// The rows of the area the page and the pane share (the pane's size is a percentage of these).
	pub total: usize,
}

/// The parts of the screen. A part that the View menu hides is `None`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Layout {
	/// The menu bar.
	pub menu: Rect,
	/// The standard toolbar row.
	pub tool: Option<Rect>,
	/// The formatting bar row.
	pub format: Option<Rect>,
	/// The ruler.
	pub ruler: Option<Rect>,
	/// The page area, where the sheet is drawn and clicks reach the text.
	pub page: Rect,
	/// The vertical scroll bar.
	pub vbar: Rect,
	/// The horizontal scroll bar, when the page is wider than the window.
	pub hbar: Option<Rect>,
	/// The square where the two scroll bars meet.
	pub corner: Option<Rect>,
	/// The status bar.
	pub status: Option<Rect>,
	/// The Reveal Codes pane, while it is shown and the screen has room for it.
	pub codes: Option<CodesArea>,
}

fn rect((l, t, w, h): (i32, i32, i32, i32)) -> Rect {
	Rect::new(l, t, l + w, t + h)
}

impl Layout {
	/// The layout for what the app shows.
	pub fn of<M: Measure + Clone>(app: &App<M>) -> Self {
		let (h0, h1) = rows(app);
		let mut y = MENU_H;
		let tool = (h0 > 0).then(|| Rect::new(0, y, SCREEN_W, y + h0));
		y += h0;
		let format = (h1 > 0).then(|| Rect::new(0, y, SCREEN_W, y + h1));
		y += h1;
		let ruler = app
			.show_ruler()
			.then(|| Rect::new(0, y, SCREEN_W, y + RULER_H));
		if ruler.is_some() {
			y += RULER_H;
		}
		let status_h = if app.show_status() { STATUS_H } else { 0 };
		let show_h = hscroll_max_at(app, SCREEN_W - BAR, crate::shell::pct(app)) > 0;
		// The pane takes its rows of the room under the ruler (the split is the app's, as on the text screen) and the page keeps the
		// rest, less the splitter; the scroll bars and the page are laid out in what is left above it.
		let total = ((SCREEN_H - status_h - y) / CODES_ROW).max(0) as usize;
		let split = app.codes_shown().then(|| app.codes_split(total)).flatten();
		let below = split.map_or(0, |(_, rows)| SPLIT_H + rows as i32 * CODES_ROW);
		let sl = scroll_layout(SCREEN_W, SCREEN_H - below, y, status_h, BAR, BAR, show_h);
		let codes = split.map(|(_, rows)| {
			let top = SCREEN_H - status_h - below;
			CodesArea {
				split: Rect::new(0, top, SCREEN_W, top + SPLIT_H),
				pane: Rect::new(0, top + SPLIT_H, SCREEN_W, SCREEN_H - status_h),
				rows,
				total,
			}
		});
		Layout {
			menu: Rect::new(0, 0, SCREEN_W, MENU_H),
			tool,
			format,
			ruler,
			page: Rect::new(0, y, sl.page_w, sl.page_bottom),
			vbar: rect(sl.vbar),
			hbar: sl.hbar.map(rect),
			corner: sl.corner.map(rect),
			status: (status_h > 0).then(|| Rect::new(0, SCREEN_H - status_h, SCREEN_W, SCREEN_H)),
			codes,
		}
	}
}
