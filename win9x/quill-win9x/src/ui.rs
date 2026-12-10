// The window's behaviour: scrolling, the pointer in the page and on the toolbars, hints and tooltips, the print preview's bar, the
// recent-file menu and the settings file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use alloc::vec::Vec;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicI32, Ordering};

use quill_app::{Command, Grain};
use quill_chrome::zoom_field::{
	field_for, reset_glyph, reset_live, zoom_hint, zoom_step, zoom_tip, ZoomLayout, ZoomMetrics, ZoomPart, RESET_GLYPH,
};

use crate::chrome;
use crate::gdi;
use crate::sys::*;
use crate::view::{self, dev, log, DESK_PAD, LINE_STEP};
use crate::{client_size, shell, Shell};

/// Height of the bar of buttons that replaces the toolbars while the print preview shows.
pub const PV_BAR: i32 = 30;
/// Control ids of the preview's buttons.
pub const ID_PV_PRINT: usize = 401;
pub const ID_PV_NEXT: usize = 402;
pub const ID_PV_PREV: usize = 403;
pub const ID_PV_PAGES: usize = 404;
pub const ID_PV_ZOOM: usize = 405;
pub const ID_PV_CLOSE: usize = 406;
/// Menu ids of the recent files.
pub const ID_RECENT: usize = 600;
/// Timers: the pointer poll while a hint shows, and the scrolling while a selection is dragged past the edge.
pub const TIMER_HINT: usize = 2;
pub const TIMER_DRAG: usize = 3;
/// The idle timer of Check Spelling as You Type.
pub const TIMER_SPELL: usize = 4;
/// The caret's blink timer.
pub const TIMER_BLINK: usize = 5;
/// How long the keyboard and the mouse stay quiet before spelling is checked, and the wait between the small batches after it, in
/// milliseconds (the system clock ticks every 55).
const SPELL_QUIET: u32 = 300;
const SPELL_STEP: u32 = 55;
/// The words checked in one batch, and how many batches go by before the lines they marked are painted.
const SPELL_WORDS: u32 = 6;
const SPELL_BATCHES: u8 = 4;

const WS_CHILD: u32 = 0x4000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const BS_PUSHBUTTON: u32 = 0;
const WM_SETFONT: u32 = 0x0030;
const WM_SETTEXT: u32 = 0x000C;

/// A click in progress: when and where the last one was, and how many in a row, for double and triple clicks.
#[derive(Copy, Clone)]
pub struct Click {
	pub time: u32,
	pub x: i32,
	pub y: i32,
	pub count: u8,
}

/// A selection being dragged: the range the first click selected, and by what the drag grows it.
#[derive(Copy, Clone)]
pub struct SelDrag {
	pub start: (u32, u32),
	pub grain: Grain,
	/// The last pointer position, for the timer that scrolls while the pointer is outside the page.
	pub last: (i32, i32),
}

/// Which toolbar part the pointer is over, for the status line and the lit button.
#[derive(Copy, Clone, PartialEq)]
pub enum Hover {
	None,
	Button(usize),
	Combo(usize),
	Preview(usize),
	/// A part of the zoom control on the status bar.
	Zoom(ZoomPart),
}

/// The page area: under the toolbars and the ruler (or the preview's bar), above the status line.
pub unsafe fn page_area(hwnd: Handle, sh: &Shell) -> Rect {
	let (w, h) = client_size(hwnd);
	let status = sh.status_h;
	let (vw, hh) = bar_sizes();
	let top = crate::chrome_height(sh);
	Rect {
		left: 0,
		top,
		right: w - if sh.vbar_on { vw } else { 0 },
		bottom: (h - status - codes_height(sh, h) - if sh.hbar_on { hh } else { 0 }).max(top),
	}
}

/// The height of the Reveal Codes pane under the page, its separator included, in a client area `h` high: the app's own split of the
/// text rows that fit between the toolbars and the status line, in the cells of the OEM font the pane is drawn in (W9X-95). Zero while
/// the pane is hidden, in the preview and in the text view, and when the window is too small to hold both.
pub unsafe fn codes_height(sh: &Shell, h: i32) -> i32 {
	if sh.grid || sh.preview.is_some() || !sh.app.codes_shown() || sh.ch <= 0 {
		return 0;
	}
	let room = h - sh.status_h - crate::chrome_height(sh);
	match sh.app.codes_split((room / sh.ch).max(0) as usize) {
		Some((_, pane)) => (pane as i32 + 1) * sh.ch,
		None => 0,
	}
}

/// Where the Reveal Codes pane is, separator first, and how many rows of codes it has under it, or `None` while it is not on screen.
pub unsafe fn codes_rect(hwnd: Handle, sh: &Shell) -> Option<(Rect, usize)> {
	let (w, h) = client_size(hwnd);
	let pane_h = codes_height(sh, h);
	if pane_h == 0 {
		return None;
	}
	let bottom = h - sh.status_h;
	Some((
		Rect {
			left: 0,
			top: bottom - pane_h,
			right: w,
			bottom,
		},
		(pane_h / sh.ch) as usize - 1,
	))
}

/// The number of text rows to tell the app when `page_rows` lines of the page are visible: the whole area's rows, from which the app's own
/// split gives the page back its `page_rows`. Without the pane, the page's rows themselves.
pub fn codes_total_rows(sh: &Shell, page_rows: usize) -> usize {
	if !sh.app.codes_shown() {
		return page_rows;
	}
	(page_rows + 3..page_rows + 80)
		.find(|total| sh.app.codes_split(*total).is_some_and(|(page, _)| page == page_rows))
		.unwrap_or(page_rows)
}

/// The width of a vertical scroll bar and the height of a horizontal one.
fn bar_sizes() -> (i32, i32) {
	// SM_CXVSCROLL and SM_CYHSCROLL.
	unsafe { (GetSystemMetrics(2).max(8), GetSystemMetrics(3).max(8)) }
}

/// Makes the two scroll bars as child windows, hidden: they belong to the page area and nowhere else, so they are controls placed in
/// it and not the window's own bars, which would run the whole height of the window beside the toolbars.
pub unsafe fn create_bars(hwnd: Handle, instance: Handle) -> (Handle, Handle) {
	let make = |style: u32| {
		CreateWindowExA(
			0,
			b"SCROLLBAR\0".as_ptr(),
			null(),
			WS_CHILD | style,
			0,
			0,
			10,
			10,
			hwnd,
			null_mut(),
			instance,
			null(),
		)
	};
	// SBS_HORZ is 0 and SBS_VERT 1.
	(make(1), make(0))
}

/// Puts the scroll bars along the right and bottom edges of the page area, and shows the ones that are needed. A bar that is where it
/// was and shows what it showed is left alone.
unsafe fn place_bars(hwnd: Handle, sh: &mut Shell) {
	let area = page_area(hwnd, sh);
	let (vw, hh) = bar_sizes();
	let v = (area.right, area.top, vw, area.bottom - area.top, sh.vbar_on);
	if sh.bar_placed[0] != Some(v) {
		MoveWindow(sh.vbar, v.0, v.1, v.2, v.3, 1);
		ShowWindow(sh.vbar, if v.4 { 5 } else { 0 });
		sh.bar_placed[0] = Some(v);
	}
	let h = (area.left, area.bottom, area.right - area.left, hh, sh.hbar_on);
	if sh.bar_placed[1] != Some(h) {
		MoveWindow(sh.hbar, h.0, h.1, h.2, h.3, 1);
		ShowWindow(sh.hbar, if h.4 { 5 } else { 0 });
		sh.bar_placed[1] = Some(h);
	}
}

/// How many sheets of paper the body takes, as the last paint or scroll update found it.
fn pages(sh: &Shell) -> u32 {
	sh.pages.max(1)
}

/// The zoom now in percent, for a window `client_w` wide.
pub fn pct(sh: &Shell, client_w: i32) -> i32 {
	view::zoom_pct(&sh.app, client_w)
}

/// Where a scroll bar was put: its left, top, width and height, and whether it shows.
pub type Placed = (i32, i32, i32, i32, bool);

/// What a scroll bar is to show: its range, the thumb's size and place, and the number the three are divided by to fit 16 bits.
#[derive(Copy, Clone)]
pub struct BarInfo {
	max: i32,
	page: i32,
	pos: i32,
	k: i32,
}

/// Keeps both scroll bars and both scroll positions inside what the window and the document allow.
pub unsafe fn update_scroll(hwnd: Handle, sh: &mut Shell) {
	if let Some(bars) = settle_scroll(hwnd, sh) {
		apply_scroll(hwnd, sh, &bars);
	}
}

/// Tells the scroll bars what `settle_scroll` found: the horizontal bar's and the vertical one's.
unsafe fn apply_scroll(hwnd: Handle, sh: &mut Shell, bars: &[BarInfo; 2]) {
	place_bars(hwnd, sh);
	set_bar(sh, 1, bars[0]);
	set_bar(sh, 0, bars[1]);
}

/// Works out which scroll bars show, and keeps both scroll positions (and the preview's) inside what the window and the document
/// allow, without touching a window. Returns what the bars are to show, or None when there are none (the text grid).
pub unsafe fn settle_scroll(hwnd: Handle, sh: &mut Shell) -> Option<[BarInfo; 2]> {
	if sh.grid {
		return None;
	}
	// Which bars show decides the page area and the page area decides which bars show: settle it in two passes.
	let preview = sh.preview;
	sh.vbar_on = preview.is_none_or(|pv| pv.actual);
	sh.hbar_on = false;
	for _ in 0..2 {
		let area = page_area(hwnd, sh);
		let (aw, ah) = (area.right - area.left, area.bottom - area.top);
		let (hmax, vmax) = match preview {
			Some(pv) => {
				let (_, pwd, phd) = gdi::preview_scale(&sh.app, aw, ah, pv.two, pv.actual);
				let n = if pv.two { 2 } else { 1 };
				if pv.actual {
					((16 + n * pwd + (n - 1) * 16 + 16 - aw).max(0), (phd + 32 - ah).max(0))
				} else {
					(0, 0)
				}
			}
			None => (view::hscroll_max(&sh.app, aw), 1),
		};
		sh.hbar_on = hmax > 0;
		if preview.is_some() {
			sh.vbar_on = preview.is_some_and(|pv| pv.actual) && vmax > 0;
		}
	}
	let area = page_area(hwnd, sh);
	let (aw, ah) = (area.right - area.left, area.bottom - area.top);
	if let Some(mut pv) = sh.preview {
		let (_, pwd, phd) = gdi::preview_scale(&sh.app, aw, ah, pv.two, pv.actual);
		let n = if pv.two { 2 } else { 1 };
		let (cw, chh) = (16 + n * pwd + (n - 1) * 16 + 16, phd + 32);
		let (hmax, vmax) = if pv.actual {
			((cw - aw).max(0), (chh - ah).max(0))
		} else {
			(0, 0)
		};
		pv.hscroll = pv.hscroll.clamp(0, hmax);
		pv.vscroll = pv.vscroll.clamp(0, vmax);
		sh.preview = Some(pv);
		return Some([
			BarInfo {
				max: hmax,
				page: aw,
				pos: pv.hscroll,
				k: 1,
			},
			BarInfo {
				max: vmax,
				page: ah,
				pos: pv.vscroll,
				k: 1,
			},
		]);
	}
	sh.pages = gdi::body_pages(&sh.app, &sh.store);
	let p = pct(sh, aw);
	let view_h = log(ah, p);
	let vmax = view::vscroll_max(&sh.app, sh.pages, view_h);
	sh.vpos = sh.vpos.clamp(0, vmax);
	let hmax = view::hscroll_max(&sh.app, aw);
	sh.hscroll = sh.hscroll.clamp(0, hmax);
	let k = view::bar_scale(vmax + view_h);
	Some([
		BarInfo {
			max: hmax,
			page: aw,
			pos: sh.hscroll,
			k: 1,
		},
		BarInfo {
			max: vmax,
			page: view_h,
			pos: sh.vpos,
			k,
		},
	])
}

/// Sets a scroll bar (0 the vertical one, 1 the horizontal one) for positions 0 to `max` with a thumb of `page`, everything divided by `k`
/// to fit 16 bits. A bar that already shows it is left alone.
unsafe fn set_bar(sh: &mut Shell, which: usize, b: BarInfo) {
	let info = ScrollInfo {
		size: core::mem::size_of::<ScrollInfo>() as u32,
		mask: SIF_ALL,
		min: 0,
		max: (b.max + b.page) / b.k - 1,
		page: (b.page / b.k).max(1) as u32,
		pos: b.pos / b.k,
		track_pos: 0,
	};
	let shown = (info.max, info.page, info.pos);
	if sh.bar_info[which] == Some(shown) {
		return;
	}
	sh.bar_info[which] = Some(shown);
	// SB_CTL: the bar is a control of its own.
	SetScrollInfo(if which == 0 { sh.vbar } else { sh.hbar }, 2, &info, 1);
}

/// The window changed size: lays the page, the ruler, the preview's bar and the scroll bars out again.
pub unsafe fn relayout(hwnd: Handle, sh: &mut Shell) {
	status_layout(hwnd, sh);
	preview_layout(hwnd, sh);
	update_scroll(hwnd, sh);
	tips_rebuild(hwnd, sh);
	spell_arm(hwnd, sh);
	InvalidateRect(hwnd, null(), 0);
}

/// Scrolls the page down to `pos` page units and paints it again when that moved it.
pub unsafe fn scroll_v(hwnd: Handle, sh: &mut Shell, pos: i32) {
	if let Some(mut pv) = sh.preview {
		pv.vscroll = pos;
		sh.preview = Some(pv);
		update_scroll(hwnd, sh);
		InvalidateRect(hwnd, null(), 0);
		return;
	}
	let before = sh.vpos;
	sh.vpos = pos;
	update_scroll(hwnd, sh);
	if sh.vpos != before {
		crate::invalidate_page(hwnd, sh);
		spell_arm(hwnd, sh);
	}
}

/// Scrolls the page sideways to `pos` pixels.
pub unsafe fn scroll_h(hwnd: Handle, sh: &mut Shell, pos: i32) {
	if let Some(mut pv) = sh.preview {
		pv.hscroll = pos;
		sh.preview = Some(pv);
		update_scroll(hwnd, sh);
		InvalidateRect(hwnd, null(), 0);
		return;
	}
	let before = sh.hscroll;
	sh.hscroll = pos;
	update_scroll(hwnd, sh);
	if sh.hscroll != before {
		crate::invalidate_ruler(hwnd, sh);
		crate::invalidate_page(hwnd, sh);
	}
}

/// What one scroll bar message means as a new position. `now` is where it is, `page` how much a page of it is, `thumb` what the
/// thumb says (already multiplied back by the bar's scale).
fn bar_target(code: usize, now: i32, line: i32, page: i32, thumb: i32, max: i32) -> Option<i32> {
	Some(match code {
		SB_LINEUP => now - line,
		SB_LINEDOWN => now + line,
		SB_PAGEUP => now - page,
		SB_PAGEDOWN => now + page,
		SB_THUMBTRACK | SB_THUMBPOSITION => thumb,
		SB_TOP => 0,
		SB_BOTTOM => max,
		_ => return None,
	})
}

/// A `WM_VSCROLL`: `code` is what the user did and `thumb` is where the box is.
pub unsafe fn vscroll_by(hwnd: Handle, sh: &mut Shell, code: usize, thumb: i32) {
	// The bar moved its own thumb, so what it shows is no longer what it was last told.
	sh.bar_info = [None; 2];
	let area = page_area(hwnd, sh);
	let (aw, ah) = (area.right - area.left, area.bottom - area.top);
	if let Some(pv) = sh.preview {
		let line = LINE_STEP;
		if let Some(to) = bar_target(code, pv.vscroll, line, ah - line, thumb, i32::MAX / 2) {
			scroll_v(hwnd, sh, to);
		}
		return;
	}
	let p = pct(sh, aw);
	let view_h = log(ah, p);
	let vmax = view::vscroll_max(&sh.app, pages(sh), view_h);
	let k = view::bar_scale(vmax + view_h);
	let line = log(LINE_STEP * 3, p);
	if let Some(to) = bar_target(code, sh.vpos, line, view_h - line, thumb * k, vmax) {
		scroll_v(hwnd, sh, to);
	}
}

/// A `WM_HSCROLL`.
pub unsafe fn hscroll_by(hwnd: Handle, sh: &mut Shell, code: usize, thumb: i32) {
	sh.bar_info = [None; 2];
	let area = page_area(hwnd, sh);
	let w = area.right - area.left;
	let now = match sh.preview {
		Some(pv) => pv.hscroll,
		None => sh.hscroll,
	};
	if let Some(to) = bar_target(code, now, LINE_STEP, w - LINE_STEP, thumb, i32::MAX / 2) {
		scroll_h(hwnd, sh, to);
	}
}

/// The mouse wheel turned `delta` (120 to the notch, positive away from the user): three lines a notch, or the pages of the preview.
pub unsafe fn wheel(hwnd: Handle, sh: &mut Shell, delta: i32) {
	if sh.preview.is_some() {
		if let Some(pv) = sh.preview {
			if pv.actual {
				scroll_v(hwnd, sh, pv.vscroll - delta * 3 * LINE_STEP / 120);
			} else {
				preview_step(hwnd, sh, if delta > 0 { -1 } else { 1 });
			}
		}
		return;
	}
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let step = log(delta * 3 * LINE_STEP / 120, p);
	let to = sh.vpos - step;
	scroll_v(hwnd, sh, to);
}

/// Ctrl and the wheel: one zoom step a notch (the buttons' step, `zoom_step`), keeping the point of the page under the pointer where it
/// was. (`screen_x`, `screen_y`) is the pointer in screen pixels. Does nothing in the print preview, where the wheel turns pages.
pub unsafe fn wheel_zoom(hwnd: Handle, sh: &mut Shell, delta: i32, screen_x: i32, screen_y: i32) {
	if sh.grid || sh.preview.is_some() || delta == 0 {
		return;
	}
	let area = page_area(hwnd, sh);
	let aw = area.right - area.left;
	let before = pct(sh, aw);
	let mut origin = Point { x: 0, y: 0 };
	ClientToScreen(hwnd, &mut origin);
	let (x, y) = (screen_x - origin.x, screen_y - origin.y);
	let (page_x, page_y) = to_page(hwnd, sh, x, y);
	let Some(Command::Zoom(z)) = zoom_step(before, delta > 0) else {
		return;
	};
	sh.app.set_zoom(z);
	let after = pct(sh, aw);
	sh.vpos = page_y + DESK_PAD - log(y - area.top, after);
	sh.hscroll = view::PAGE_PAD + dev(page_x, after) - x;
	crate::sync_chrome(hwnd, sh);
	ini_save(sh);
	update_scroll(hwnd, sh);
	crate::invalidate_page(hwnd, sh);
}

/// Scrolls so the caret is in view, with a little room above and below it, and sideways when the page is wider than the window.
pub unsafe fn ensure_visible(hwnd: Handle, sh: &mut Shell) {
	ensure_visible_with(hwnd, sh, true);
}

/// `ensure_visible`; with `apply` false the scroll bars are not told (the caller does it once, with `update_scroll`).
pub unsafe fn ensure_visible_with(hwnd: Handle, sh: &mut Shell, apply: bool) {
	if sh.grid || sh.preview.is_some() || !sh.app.editing() {
		return;
	}
	let area = page_area(hwnd, sh);
	let (aw, ah) = (area.right - area.left, area.bottom - area.top);
	let p = pct(sh, aw);
	let view_h = log(ah, p);
	let stride = view::stride(&sh.app);
	let Some((x, top, h)) = sh.app.point_of(&sh.store, sh.app.caret(), stride) else {
		return;
	};
	let margin = (view_h / 4).min(48);
	let (t, b) = (top + DESK_PAD, top + DESK_PAD + h);
	let mut to = sh.vpos;
	if t - to < margin {
		to = t - margin;
	} else if b - to > view_h - margin {
		to = b - view_h + margin;
	}
	let mut hs = sh.hscroll;
	if view::hscroll_max(&sh.app, aw) > 0 {
		let at = view::PAGE_PAD + dev(x, p);
		let slack = 32.min(aw / 4);
		if at - hs < slack {
			hs = at - slack;
		} else if at - hs > aw - slack {
			hs = at - (aw - slack);
		}
	}
	let (before_v, before_h) = (sh.vpos, sh.hscroll);
	sh.vpos = to;
	sh.hscroll = hs;
	if apply {
		update_scroll(hwnd, sh);
	} else {
		settle_scroll(hwnd, sh);
	}
	if (before_v, before_h) != (sh.vpos, sh.hscroll) {
		// The ruler follows the sideways scroll only.
		if before_h != sh.hscroll {
			crate::invalidate_ruler(hwnd, sh);
		}
		crate::invalidate_page(hwnd, sh);
	}
}

/// Page, in page units, the pixel (`x`, `y`) of the window is over, measured from the first sheet's top left corner: the layout's own
/// space, where the core's hit-testing works.
pub unsafe fn to_page(hwnd: Handle, sh: &Shell, x: i32, y: i32) -> (i32, i32) {
	let area = page_area(hwnd, sh);
	let aw = area.right - area.left;
	let p = pct(sh, aw);
	let x0 = view::page_x0(aw, dev(view::paper(&sh.app).0, p), sh.hscroll);
	(log(x - x0, p), log(y - area.top, p) + sh.vpos - DESK_PAD)
}

/// The stock pointer to show over the page at the pixel (`x`, `y`) of the window: a sizing arrow while a handle is held, or over a
/// handle of the selected picture; the I-beam over the rest of the page; none outside it.
pub unsafe fn page_cursor(hwnd: Handle, sh: &Shell, x: i32, y: i32) -> Option<usize> {
	use quill_app::picture_geom::{SizeAxis, HANDLE, SLOP};
	let axis = if let Some(d) = sh.pic_drag {
		Some(d.handle().axis())
	} else if in_page(hwnd, sh, x, y) {
		let area = page_area(hwnd, sh);
		let p = pct(sh, area.right - area.left);
		let (px, py) = to_page(hwnd, sh, x, y);
		let size = (log(HANDLE, p).max(1), log(SLOP, p));
		sh.app.picture_handle_axis(&sh.store, (px, py, view::stride(&sh.app)), size)
	} else {
		return None;
	};
	Some(match axis {
		Some(SizeAxis::Horizontal) => IDC_SIZEWE,
		Some(SizeAxis::Vertical) => IDC_SIZENS,
		Some(SizeAxis::DiagonalDown) => IDC_SIZENWSE,
		Some(SizeAxis::DiagonalUp) => IDC_SIZENESW,
		None => IDC_IBEAM,
	})
}

/// True when the pixel is over the page area.
pub unsafe fn in_page(hwnd: Handle, sh: &Shell, x: i32, y: i32) -> bool {
	let a = page_area(hwnd, sh);
	x >= a.left && x < a.right && y >= a.top && y < a.bottom
}

/// Moves the vertical scroll, and the caret by the same distance, as Page Up and Page Down do: the caret keeps its place in the
/// window. At the end of the text the view still moves a screenful, so the pages and the desk below the last line can be reached.
pub unsafe fn page_key(hwnd: Handle, sh: &mut Shell, down: bool, extend: bool) {
	let area = page_area(hwnd, sh);
	let (aw, ah) = (area.right - area.left, area.bottom - area.top);
	let p = pct(sh, aw);
	let view_h = log(ah, p);
	let stride = view::stride(&sh.app);
	let y0 = sh.app.point_of(&sh.store, sh.app.caret(), stride).map_or(0, |(_, t, _)| t);
	sh.app.set_rows(codes_total_rows(sh, ((view_h / 16).max(2)) as usize));
	sh.app.move_page(&sh.store, down, extend);
	let y1 = sh.app.point_of(&sh.store, sh.app.caret(), stride).map_or(0, |(_, t, _)| t);
	let screen = (view_h - 32).max(16);
	let moved = y1 - y0;
	// The view goes with the caret by as much as it moved; when the caret could not move (it was already at an end), by a screenful.
	let by = if moved == 0 {
		if down {
			screen
		} else {
			-screen
		}
	} else {
		moved
	};
	sh.vpos += by;
	update_scroll(hwnd, sh);
	ensure_visible(hwnd, sh);
	InvalidateRect(hwnd, null(), 0);
}

// ---- Check Spelling as You Type ---------------------------------------------------------------------------------------------------

/// Starts the wait for a quiet moment: every key, click, scroll and command calls it, so the idle work begins only when they stop.
pub unsafe fn spell_arm(hwnd: Handle, sh: &mut Shell) {
	sh.spell_view = true;
	if sh.app.spell_live() && sh.preview.is_none() && !sh.grid {
		SetTimer(hwnd, TIMER_SPELL, SPELL_QUIET, null());
	} else {
		KillTimer(hwnd, TIMER_SPELL);
	}
}

/// The first position of the first line on the screen and the position after the last one.
pub unsafe fn visible_span(hwnd: Handle, sh: &Shell) -> (u32, u32) {
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let view_h = log(area.bottom - area.top, p);
	let stride = view::stride(&sh.app);
	let (margin_t, mut lo, mut hi) = (quill_core::layout::to_units(sh.app.doc().page.margin_t, 96), u32::MAX, 0);
	let first_page = (sh.vpos.max(0) / stride.max(1)) as u32 + 1;
	sh.app.for_each_line_from_page(&sh.store, first_page, |_, l| {
		let y_top = view::rel((l.page as i32 - 1) * stride + margin_t + l.y, sh.vpos);
		if y_top > view_h {
			return false;
		}
		if y_top + l.ascent + l.descent >= 0 {
			lo = lo.min(l.start);
			hi = hi.max(l.start + l.len + 1);
		}
		true
	});
	if lo > hi {
		(0, 0)
	} else {
		(lo, hi)
	}
}

/// Where the caret is in the client area, as the pixel at its foot, for a menu that opens from the keyboard.
pub unsafe fn caret_point(hwnd: Handle, sh: &Shell) -> Option<(i32, i32)> {
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let (x, top, h) = sh.app.point_of(&sh.store, sh.app.caret(), view::stride(&sh.app))?;
	let x0 = area.left + view::page_x0(area.right - area.left, dev(view::paper(&sh.app).0, p), sh.hscroll);
	Some((x0 + dev(x, p), area.top + dev(view::rel(top + h, sh.vpos), p)))
}

/// The caret's blink: on at the system's rate (`GetCaretBlinkTime`), as the system's own caret does.
pub struct Blink {
	/// Whether the caret may blink at all: off in a scripted run, with `QUILL_NO_BLINK` set, or with `[Quill] Blink=0`.
	pub allowed: bool,
	/// The caret's phase: true while it shows. It is always true when the caret does not blink.
	pub on: bool,
	/// Whether the window has the keyboard focus; the system shows no caret in a window that has not.
	pub focused: bool,
	/// The blink period in milliseconds, or zero for a steady caret.
	pub ms: u32,
}

impl Blink {
	pub const fn new(allowed: bool) -> Self {
		Blink {
			allowed,
			on: true,
			focused: true,
			ms: 0,
		}
	}

	/// Whether the page draws the caret now.
	pub const fn shows(&self) -> bool {
		self.on && self.focused
	}
}

/// True when the environment has `name` set to anything.
pub unsafe fn env_set(name: &[u8]) -> bool {
	let mut buf = [0u8; 4];
	GetEnvironmentVariableA(name.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) != 0
}

/// Where the caret is in the client area, as the pixels it covers, a little wider than its two page units, or `None` when no caret shows.
unsafe fn caret_rect(hwnd: Handle, sh: &Shell) -> Option<Rect> {
	if sh.grid || sh.preview.is_some() || !sh.app.editing() {
		return None;
	}
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let (x, top, h) = sh.app.point_of(&sh.store, sh.app.caret(), view::stride(&sh.app))?;
	let x0 = area.left + view::page_x0(area.right - area.left, dev(view::paper(&sh.app).0, p), sh.hscroll);
	let (cx, y0, y1) = (
		x0 + dev(x, p),
		area.top + dev(view::rel(top, sh.vpos), p),
		area.top + dev(view::rel(top + h, sh.vpos), p),
	);
	let r = Rect {
		left: (cx - 2).max(area.left),
		top: (y0 - 1).max(area.top),
		right: (cx + 3).min(area.right),
		bottom: (y1 + 1).min(area.bottom),
	};
	(r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Asks for the caret's own rectangle to be painted again, and nothing else.
pub unsafe fn invalidate_caret(hwnd: Handle, sh: &Shell) {
	if let Some(r) = caret_rect(hwnd, sh) {
		InvalidateRect(hwnd, &r, 0);
	}
}

/// Makes the caret solid and starts its blink over, as any key, click or edit does to the system's caret. Reads the system's blink time
/// each time, so a change in Control Panel is followed by the next key.
pub unsafe fn blink_restart(hwnd: Handle, sh: &mut Shell) {
	KillTimer(hwnd, TIMER_BLINK);
	let was_off = !sh.blink.on;
	sh.blink.on = true;
	let t = if sh.blink.allowed && sh.blink.focused {
		GetCaretBlinkTime()
	} else {
		0
	};
	// Zero and INFINITE (all ones) both mean a steady caret.
	sh.blink.ms = if t == u32::MAX { 0 } else { t };
	if sh.blink.ms > 0 {
		SetTimer(hwnd, TIMER_BLINK, sh.blink.ms, null());
	}
	if was_off {
		invalidate_caret(hwnd, sh);
	}
}

/// The blink timer fired: shows or hides the caret. It stops itself when there is nothing to blink: the window has lost the focus, a
/// dialog or menu of the app's own is open, or a view without a caret is showing.
pub unsafe fn blink_tick(hwnd: Handle, sh: &mut Shell) {
	if !sh.blink.focused || sh.blink.ms == 0 || sh.grid || sh.preview.is_some() || !sh.app.editing() {
		KillTimer(hwnd, TIMER_BLINK);
		sh.blink.on = true;
		return;
	}
	sh.blink.on = !sh.blink.on;
	invalidate_caret(hwnd, sh);
}

/// The window gained or lost the keyboard focus: the caret shows (and blinks) only with it.
pub unsafe fn blink_focus(hwnd: Handle, sh: &mut Shell, focused: bool) {
	if sh.blink.focused != focused {
		invalidate_caret(hwnd, sh);
	}
	sh.blink.focused = focused;
	blink_restart(hwnd, sh);
	if !focused {
		KillTimer(hwnd, TIMER_BLINK);
	}
}

/// Asks for the lines that hold the positions `lo` to `hi` to be painted again, and for nothing else.
pub unsafe fn invalidate_range(hwnd: Handle, sh: &Shell, lo: u32, hi: u32) {
	if sh.grid || sh.preview.is_some() {
		return;
	}
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let stride = view::stride(&sh.app);
	let margin_t = quill_core::layout::to_units(sh.app.doc().page.margin_t, 96);
	let (mut top, mut bottom) = (i32::MAX, i32::MIN);
	sh.app.for_each_line_from_pos(&sh.store, lo, |_, l| {
		if l.start > hi {
			return false;
		}
		if l.start + l.len + 1 > lo {
			let y = view::rel((l.page as i32 - 1) * stride + margin_t + l.y, sh.vpos);
			top = top.min(y);
			bottom = bottom.max(y + l.ascent + l.descent);
		}
		true
	});
	if top > bottom {
		return;
	}
	// A line's wave is a few pixels under its text, so the rectangle is a little taller than the line.
	let r = Rect {
		left: area.left,
		top: (area.top + dev(top, p) - 1).max(area.top),
		right: area.right,
		bottom: (area.top + dev(bottom, p) + 3).min(area.bottom),
	};
	if r.bottom > r.top {
		InvalidateRect(hwnd, &r, 0);
	}
}

/// The timer fired: the keyboard has been quiet. Checks a few words, paints again only the lines whose marks changed, and asks for the
/// next batch while there is more to do.
pub unsafe fn spell_tick(hwnd: Handle, sh: &mut Shell) {
	if !sh.app.spell_live() || sh.preview.is_some() || sh.grid || !sh.app.editing() {
		KillTimer(hwnd, TIMER_SPELL);
		return;
	}
	if core::mem::take(&mut sh.spell_view) {
		let (lo, hi) = visible_span(hwnd, sh);
		sh.app.spell_set_view(lo, hi);
		#[cfg(feature = "bench")]
		if crate::bench::B_T0 == 0 {
			crate::bench::B_WORDS = crate::bench::count_words(sh, lo, hi);
		}
	}
	#[cfg(feature = "bench")]
	let t_load = crate::bench::qpc();
	if !sh.app.spell_live_ready(&mut sh.store, &mut sh.files) {
		KillTimer(hwnd, TIMER_SPELL);
		return;
	}
	#[cfg(feature = "bench")]
	{
		use crate::bench::*;
		if B_LOAD == 0 {
			B_LOAD = qpc() - t_load;
		}
		if B_T0 == 0 {
			B_T0 = qpc();
		}
	}
	#[cfg(feature = "bench")]
	let t_idle = crate::bench::qpc();
	let more = sh.app.spell_idle(&mut sh.store, SPELL_WORDS);
	#[cfg(feature = "bench")]
	{
		use crate::bench::*;
		let spent = qpc() - t_idle;
		B_CPU += spent;
		B_MAXTICK = B_MAXTICK.max(spent);
		B_TICKS += 1;
		if !more {
			B_SCANS.push((B_WORDS, qpc() - B_T0, B_TICKS, B_CPU, B_MAXTICK));
			B_T0 = 0;
			B_TICKS = 0;
			B_CPU = 0;
			B_MAXTICK = 0;
			write_log(sh);
		}
	}
	// Painting costs far more than checking, so the lines whose marks changed are painted once for a few batches, and at the end.
	if let Some((lo, hi)) = sh.app.spell_take_changed() {
		let (a, b) = sh.spell_chg;
		sh.spell_chg = if a >= b { (lo, hi) } else { (a.min(lo), b.max(hi)) };
	}
	sh.spell_since += 1;
	if (!more || sh.spell_since >= SPELL_BATCHES) && sh.spell_chg.0 < sh.spell_chg.1 {
		let (lo, hi) = core::mem::take(&mut sh.spell_chg);
		invalidate_range(hwnd, sh, lo, hi);
		sh.spell_since = 0;
	}
	if more {
		SetTimer(hwnd, TIMER_SPELL, SPELL_STEP, null());
	} else {
		KillTimer(hwnd, TIMER_SPELL);
	}
}

// ---- the pointer in the page -------------------------------------------------------------------------------------------------------

/// The page position under a pointer at (`x`, `y`).
pub unsafe fn pos_under(hwnd: Handle, sh: &Shell, x: i32, y: i32) -> u32 {
	let (px, py) = to_page(hwnd, sh, x, y);
	sh.app.pos_at_point(&sh.store, px, py, view::stride(&sh.app))
}

/// True when (`x`, `y`) is in the white space left of the text, where a click selects a line.
unsafe fn in_left_margin(hwnd: Handle, sh: &Shell, x: i32, y: i32) -> bool {
	let (px, _) = to_page(hwnd, sh, x, y);
	let margin = quill_core::layout::to_units(sh.app.doc().page.margin_l, 96);
	px < margin - 4 && px >= -dev(view::PAGE_PAD, 100)
}

/// A press of the left button in the page: places the caret, extends the selection, or starts a selection by word, line or paragraph.
pub unsafe fn page_down(hwnd: Handle, sh: &mut Shell, x: i32, y: i32) {
	if !sh.app.editing() {
		return;
	}
	blink_restart(hwnd, sh);
	let shift = GetKeyState(VK_SHIFT) < 0;
	let now = GetTickCount();
	let near = |c: &Click| (c.x - x).abs() <= 4 && (c.y - y).abs() <= 4;
	let count = match sh.click {
		Some(c) if now.wrapping_sub(c.time) <= GetDoubleClickTime() && near(&c) => c.count.min(2) + 1,
		_ => 1,
	};
	sh.click = Some(Click { time: now, x, y, count });
	if picture_down(hwnd, sh, x, y, shift) {
		return;
	}
	let margin = in_left_margin(hwnd, sh, x, y);
	let pos = pos_under(hwnd, sh, x, y);
	let grain = match (margin, count) {
		(true, 1) => Grain::Line,
		(true, _) => Grain::Paragraph,
		(false, 1) => Grain::Char,
		(false, 2) => Grain::Word,
		(false, _) => Grain::Paragraph,
	};
	let start = if grain == Grain::Char {
		(pos, pos)
	} else {
		sh.app.grain_range(&sh.store, pos, grain)
	};
	if grain == Grain::Char {
		sh.app.place_caret(&sh.store, pos, shift);
	} else {
		sh.app.select_range(&sh.store, start.0, start.1);
	}
	sh.sel = Some(SelDrag {
		start: if grain == Grain::Char && shift {
			sh.app.selection().unwrap_or(start)
		} else {
			start
		},
		grain,
		last: (x, y),
	});
	SetCapture(hwnd);
	SetTimer(hwnd, TIMER_DRAG, 50, null());
	ensure_visible(hwnd, sh);
	InvalidateRect(hwnd, null(), 0);
}

/// A press on a picture: a handle of the selected one is taken (the drag sizes the picture), or the picture becomes the selection.
/// True when the press was used.
unsafe fn picture_down(hwnd: Handle, sh: &mut Shell, x: i32, y: i32, shift: bool) -> bool {
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	let (px, py) = to_page(hwnd, sh, x, y);
	let at = (px, py, view::stride(&sh.app));
	let size = (
		log(quill_app::picture_geom::HANDLE, p).max(1),
		log(quill_app::picture_geom::SLOP, p),
	);
	match sh.app.press_picture(&sh.store, at, size, shift) {
		quill_app::picture_geom::PicPress::Miss => false,
		quill_app::picture_geom::PicPress::Selected => {
			InvalidateRect(hwnd, null(), 0);
			status_update(hwnd, sh);
			true
		}
		quill_app::picture_geom::PicPress::Handle(d) => {
			sh.pic_drag = Some(d);
			SetCapture(hwnd);
			true
		}
	}
}

/// The pointer moved with a picture's handle held: the picture takes the size the handle's new place gives.
pub unsafe fn picture_drag(hwnd: Handle, sh: &mut Shell, x: i32, y: i32) {
	let Some(mut d) = sh.pic_drag else {
		return;
	};
	let (px, py) = to_page(hwnd, sh, x, y);
	d.moved(&mut sh.app, &mut sh.store, px, py, GetKeyState(VK_SHIFT) < 0);
	sh.pic_drag = Some(d);
	crate::retitle(hwnd, sh);
	update_scroll(hwnd, sh);
	InvalidateRect(hwnd, null(), 0);
	status_update(hwnd, sh);
}

/// The button went up with a handle held: the drag is one undo step.
pub unsafe fn picture_up(hwnd: Handle, sh: &mut Shell) {
	if let Some(d) = sh.pic_drag.take() {
		d.release(&mut sh.app);
		ReleaseCapture();
		crate::story_changed(sh);
		update_scroll(hwnd, sh);
		InvalidateRect(hwnd, null(), 0);
		status_update(hwnd, sh);
	}
}

/// The pointer moved with the button down in the page: grows the selection to the character under it, and scrolls when it is past the
/// top or bottom of the page area.
pub unsafe fn page_drag(hwnd: Handle, sh: &mut Shell, x: i32, y: i32) {
	let Some(mut d) = sh.sel else {
		return;
	};
	d.last = (x, y);
	sh.sel = Some(d);
	let area = page_area(hwnd, sh);
	let p = pct(sh, area.right - area.left);
	if y < area.top {
		sh.vpos -= log(((area.top - y) / 2).max(4), p);
	} else if y >= area.bottom {
		sh.vpos += log(((y - area.bottom) / 2).max(4), p);
	}
	update_scroll(hwnd, sh);
	let pos = pos_under(hwnd, sh, x, y.clamp(area.top, area.bottom - 1));
	sh.app.drag_select(&sh.store, d.start, pos, d.grain);
	InvalidateRect(hwnd, null(), 0);
}

/// The button went up: the selection is what it is.
pub unsafe fn page_up(hwnd: Handle, sh: &mut Shell) {
	if sh.sel.take().is_some() {
		KillTimer(hwnd, TIMER_DRAG);
		ReleaseCapture();
	}
}

// ---- hints and tooltips ------------------------------------------------------------------------------------------------------------

/// The sentence for a part of the window under the pointer.
fn hint_text(sh: &Shell, h: Hover) -> &'static str {
	match h {
		Hover::None => "",
		Hover::Button(i) => match chrome::layout().buttons.get(i).map(|b| b.act) {
			Some(chrome::Act::Cmd(c)) => quill_app::command_hint(c),
			Some(chrome::Act::Colour) => "Choose a colour for the selected text",
			_ => "Check the spelling of the document",
		},
		Hover::Combo(0) => "Choose a paragraph style",
		Hover::Combo(1) => "Choose a font",
		Hover::Combo(_) => "Choose a size for the text",
		Hover::Preview(i) => {
			let _ = sh;
			match i {
				0 => "Print the document",
				1 => "Show the next page",
				2 => "Show the previous page",
				3 => "Show one page or two pages at a time",
				4 => "Switch between the whole page and its actual size",
				_ => "Close print preview and go back to the document",
			}
		}
		Hover::Zoom(part) => zoom_hint(part),
	}
}

/// What a toolbar button or a drop-down box is called in its tooltip.
fn tip_text(sh: &Shell, id: usize, is_window: bool) -> Vec<u8> {
	if is_window {
		let h = id as Handle;
		if let Some(cb) = &sh.combos {
			if h == cb.style {
				return b"Style".to_vec();
			}
			if h == cb.face {
				return b"Font".to_vec();
			}
			if h == cb.size {
				return b"Font Size".to_vec();
			}
		}
		let names: [&[u8]; 6] = [
			b"Print",
			b"Next Page",
			b"Previous Page",
			b"One Page or Two Pages",
			b"Zoom",
			b"Close",
		];
		return sh
			.pv_btns
			.iter()
			.position(|b| *b == h)
			.and_then(|i| names.get(i))
			.map_or_else(Vec::new, |n| n.to_vec());
	}
	match chrome::layout().buttons.get(id).map(|b| b.act) {
		Some(chrome::Act::Cmd(c)) => quill_app::command_tip(c).as_bytes().to_vec(),
		Some(chrome::Act::Colour) => b"Font Colour".to_vec(),
		_ => b"Spelling".to_vec(),
	}
}

/// Answers a tooltip's request for text (`WM_NOTIFY`).
pub unsafe fn notify(sh: &Shell, lparam: isize) -> bool {
	crate::tips::answer(lparam, |id, w| tip_text(sh, id, w))
}

/// The tooltip tools of the zoom control's parts: a tool's id is `ZOOM_TIP_ID` plus its place in `ZOOM_PARTS`.
const ZOOM_TIP_ID: usize = 900;
const ZOOM_PARTS: [ZoomPart; 4] = [ZoomPart::Minus, ZoomPart::Field, ZoomPart::Plus, ZoomPart::Reset];

/// The zoom parts' tooltips are asked of the status bar, which owns their tools (`WM_NOTIFY` reaches the tool's window).
unsafe fn notify_status(lparam: isize) -> bool {
	crate::tips::answer(lparam, |id, _| {
		id.checked_sub(ZOOM_TIP_ID)
			.and_then(|i| ZOOM_PARTS.get(i))
			.map_or_else(Vec::new, |p| zoom_tip(*p).as_bytes().to_vec())
	})
}

/// Gives the tooltip control a tool for each button that shows now: the toolbar's painted buttons, the drop-down boxes, or the
/// preview's push buttons.
pub unsafe fn tips_rebuild(hwnd: Handle, sh: &mut Shell) {
	let Some(mut tips) = sh.tips.take() else {
		return;
	};
	tips.clear(hwnd);
	if sh.preview.is_some() {
		for b in sh.pv_btns {
			tips.add_window(hwnd, b);
		}
	} else if !sh.grid {
		let n = chrome::layout().buttons.len();
		for i in 0..n {
			if let Some((r, b)) = chrome::button_rect(&sh.app, i) {
				let shown = if b.row == 0 {
					sh.app.show_toolbar()
				} else {
					sh.app.show_format_bar()
				};
				if shown {
					tips.add_rect(hwnd, i, r);
				}
			}
		}
		if sh.app.show_format_bar() {
			if let Some(cb) = &sh.combos {
				for h in [cb.style, cb.face, cb.size] {
					tips.add_window(hwnd, h);
				}
			}
		}
		// The zoom control's four parts, in the status bar's own client area.
		if sh.app.show_status() && !sh.sb.is_null() && zoom_box_rect(sh).right > zoom_box_rect(sh).left {
			let mut bar = Rect {
				left: 0,
				top: 0,
				right: 0,
				bottom: 0,
			};
			GetClientRect(sh.sb, &mut bar);
			let layout = ZoomLayout::new(bar.right, zoom_metrics());
			for (i, part) in ZOOM_PARTS.iter().enumerate() {
				let (left, right) = match part {
					ZoomPart::Minus => layout.minus,
					ZoomPart::Field => layout.field,
					ZoomPart::Plus => layout.plus,
					ZoomPart::Reset => layout.reset,
				};
				let r = Rect {
					left,
					top: bar.top,
					right,
					bottom: bar.bottom,
				};
				tips.add_rect_in(sh.sb, ZOOM_TIP_ID + i, r);
			}
		}
	}
	sh.tips = Some(tips);
}

/// Shows (or, with `Hover::None`, takes away) the hint for what the pointer is over, on the status line, and keeps a timer going to
/// notice the pointer leaving the window.
pub unsafe fn set_hover(hwnd: Handle, sh: &mut Shell, h: Hover) {
	let changed_button = match (sh.hover, h) {
		(Hover::Button(a), Hover::Button(b)) => a != b,
		(Hover::Button(_), _) | (_, Hover::Button(_)) => true,
		_ => false,
	};
	if sh.hover == h {
		return;
	}
	sh.hover = h;
	if h == Hover::None {
		KillTimer(hwnd, TIMER_HINT);
		if sh.hint_on {
			sh.app.set_message("");
			sh.hint_on = false;
		}
	} else {
		SetTimer(hwnd, TIMER_HINT, 120, null());
		sh.app.set_message(hint_text(sh, h));
		sh.hint_on = true;
	}
	if changed_button {
		invalidate_toolbar(hwnd, sh);
	}
	status_update(hwnd, sh);
}

unsafe fn invalidate_toolbar(hwnd: Handle, sh: &Shell) {
	let (w, _) = client_size(hwnd);
	let (h0, h1) = chrome::rows(&sh.app);
	let r = Rect {
		left: 0,
		top: 0,
		right: w,
		bottom: h0 + h1,
	};
	InvalidateRect(hwnd, &r, 0);
}

/// Works out what the pointer at client position (`x`, `y`) is over, among the toolbar's buttons.
pub unsafe fn hover_at(sh: &Shell, x: i32, y: i32) -> Hover {
	if sh.preview.is_some() {
		return Hover::None;
	}
	match chrome::button_index(&sh.app, x, y) {
		Some((i, _)) => Hover::Button(i),
		None => Hover::None,
	}
}

/// The polling timer: clears the hint when the pointer has left the window or the buttons it was over.
pub unsafe fn poll_hover(hwnd: Handle, sh: &mut Shell) {
	let mut p = Point { x: 0, y: 0 };
	GetCursorPos(&mut p);
	let mut origin = Point { x: 0, y: 0 };
	ClientToScreen(hwnd, &mut origin);
	let (x, y) = (p.x - origin.x, p.y - origin.y);
	let (w, h) = client_size(hwnd);
	let inside = x >= 0 && y >= 0 && x < w && y < h;
	match sh.hover {
		Hover::Button(_) => {
			let now = if inside { hover_at(sh, x, y) } else { Hover::None };
			if now != sh.hover {
				set_hover(hwnd, sh, now);
			}
		}
		Hover::Combo(_) | Hover::Preview(_) => {
			if !inside {
				set_hover(hwnd, sh, Hover::None);
			}
		}
		Hover::Zoom(part) => {
			// The bar's own client area: over the same part still, or the hint goes.
			let mut origin = Point { x: 0, y: 0 };
			ClientToScreen(sh.sb, &mut origin);
			let at = Point {
				x: p.x - origin.x,
				y: p.y - origin.y,
			};
			if !inside || zoom_part_at(sh, at) != Some(part) {
				set_hover(hwnd, sh, Hover::None);
			}
		}
		Hover::None => {
			KillTimer(hwnd, TIMER_HINT);
		}
	}
}

/// A child window under the pointer, as `WM_SETCURSOR` reports it: the hover it stands for.
pub fn hover_of_child(sh: &Shell, child: Handle) -> Hover {
	if let Some(cb) = &sh.combos {
		if sh.preview.is_none() {
			if child == cb.style {
				return Hover::Combo(0);
			}
			if child == cb.face {
				return Hover::Combo(1);
			}
			if child == cb.size {
				return Hover::Combo(2);
			}
		}
	}
	match sh.pv_btns.iter().position(|b| *b == child) {
		Some(i) if sh.preview.is_some() => Hover::Preview(i),
		_ => Hover::None,
	}
}

// ---- the print preview ---------------------------------------------------------------------------------------------------------------

/// Makes the preview's push buttons, hidden, as children of the window.
pub unsafe fn create_preview_buttons(hwnd: Handle, instance: Handle) -> [Handle; 6] {
	let font = GetStockObject(17);
	let mut out = [null_mut(); 6];
	let labels: [&[u8]; 6] = [
		b"&Print\0",
		b"&Next Page\0",
		b"Pre&vious Page\0",
		b"&Two Pages\0",
		b"&Zoom\0",
		b"&Close\0",
	];
	for (i, label) in labels.iter().enumerate() {
		let h = CreateWindowExA(
			0,
			b"BUTTON\0".as_ptr(),
			label.as_ptr(),
			WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON,
			0,
			0,
			10,
			10,
			hwnd,
			(ID_PV_PRINT + i) as Handle,
			instance,
			null(),
		);
		SendMessageA(h, WM_SETFONT, font as usize, 0);
		if let Some(slot) = out.get_mut(i) {
			*slot = h;
		}
	}
	out
}

/// Puts the preview's buttons in their bar (or hides them when the preview is not showing), and the toolbars' drop-down boxes away
/// while it is.
pub unsafe fn preview_layout(_hwnd: Handle, sh: &mut Shell) {
	let showing = sh.preview.is_some();
	let widths = [60, 84, 100, 92, 64, 64];
	let mut x = 6;
	for (h, w) in sh.pv_btns.iter().zip(widths) {
		if showing {
			MoveWindow(*h, x, 3, w, 24, 1);
		}
		ShowWindow(*h, if showing { 5 } else { 0 });
		x += w + 4;
	}
	if let Some(cb) = &sh.combos {
		cb.show(&sh.app, showing);
	}
	if let Some(pv) = sh.preview {
		let label: &[u8] = if pv.two { b"One &Page\0" } else { b"&Two Pages\0" };
		SendMessageA(sh.pv_btns[3], WM_SETTEXT, 0, label.as_ptr() as isize);
		let zoom: &[u8] = if pv.actual { b"Whole &Page\0" } else { b"&Zoom\0" };
		SendMessageA(sh.pv_btns[4], WM_SETTEXT, 0, zoom.as_ptr() as isize);
	}
}

/// Opens the print preview at page `first`, leaving the page's own scroll position untouched for when it closes.
pub unsafe fn preview_open(hwnd: Handle, sh: &mut Shell, first: u32, two: bool) {
	sh.preview = Some(gdi::PreviewView {
		first,
		two,
		actual: false,
		hscroll: 0,
		vscroll: 0,
	});
	set_hover(hwnd, sh, Hover::None);
	preview_layout(hwnd, sh);
	update_scroll(hwnd, sh);
	tips_rebuild(hwnd, sh);
	SetFocus(hwnd);
	InvalidateRect(hwnd, null(), 0);
}

/// Closes the preview and puts the window as it was: the page at the scroll position it had, centred or not as before.
pub unsafe fn preview_close(hwnd: Handle, sh: &mut Shell) {
	sh.preview = None;
	set_hover(hwnd, sh, Hover::None);
	preview_layout(hwnd, sh);
	update_scroll(hwnd, sh);
	tips_rebuild(hwnd, sh);
	SetFocus(hwnd);
	InvalidateRect(hwnd, null(), 0);
}

/// Shows the page `step` pages on (or back, when negative) from the first one shown.
pub unsafe fn preview_step(hwnd: Handle, sh: &mut Shell, dir: i32) {
	let Some(mut pv) = sh.preview else {
		return;
	};
	let (_, _, total) = gdi::preview_pages(&sh.app, &sh.store, sh.screen_dc);
	let step = if pv.two { 2 } else { 1 };
	let next = (pv.first as i32 + dir * step).clamp(1, total as i32) as u32;
	pv.first = next;
	pv.vscroll = 0;
	sh.preview = Some(pv);
	update_scroll(hwnd, sh);
	InvalidateRect(hwnd, null(), 0);
}

/// A click on one of the preview's buttons.
pub unsafe fn preview_command(hwnd: Handle, sh: &mut Shell, id: usize) {
	let Some(mut pv) = sh.preview else {
		return;
	};
	match id {
		ID_PV_PRINT => {
			refresh_clock(sh);
			if !crate::print_job(hwnd, sh, true, None) {
				sh.app.set_message("Quill could not print.");
			}
		}
		ID_PV_NEXT => preview_step(hwnd, sh, 1),
		ID_PV_PREV => preview_step(hwnd, sh, -1),
		ID_PV_PAGES => {
			pv.two = !pv.two;
			sh.preview = Some(pv);
			preview_layout(hwnd, sh);
		}
		ID_PV_ZOOM => {
			pv.actual = !pv.actual;
			pv.hscroll = 0;
			pv.vscroll = 0;
			sh.preview = Some(pv);
			preview_layout(hwnd, sh);
		}
		ID_PV_CLOSE => {
			preview_close(hwnd, sh);
			return;
		}
		_ => {}
	}
	update_scroll(hwnd, sh);
	SetFocus(hwnd);
	InvalidateRect(hwnd, null(), 0);
}

// ---- the recent files in the menu ----------------------------------------------------------------------------------------------------

/// Rewrites the recent files in the File menu: numbered items between the Print group and Exit, each with a mnemonic digit and a path
/// shortened to fit, set off by rules.
pub unsafe fn sync_recent_menu(hwnd: Handle, sh: &mut Shell) {
	let menu = GetMenu(hwnd);
	if menu.is_null() {
		return;
	}
	let file = GetSubMenu(menu, 0);
	if file.is_null() {
		return;
	}
	// Take the old ones away, and the rule that closed them.
	for i in 0..quill_app::recent::RECENT_MAX {
		DeleteMenu(file, (ID_RECENT + i) as u32, MF_BYCOMMAND);
	}
	let count = GetMenuItemCount(file);
	if sh.recent_rule && count > 1 {
		DeleteMenu(file, (count - 2) as u32, MF_BYPOSITION);
	}
	sh.recent_rule = false;
	let mut pos = (GetMenuItemCount(file) - 1).max(0) as u32;
	let mut any = false;
	let names: Vec<Vec<u8>> = sh.app.recent_files().map(<[u8]>::to_vec).collect();
	for (i, name) in names.iter().enumerate() {
		let mut short = [0u8; 48];
		let n = quill_app::recent::shorten_path(name, 40, &mut short);
		let mut text = alloc::format!("&{} ", i + 1).into_bytes();
		for b in short.get(..n).unwrap_or(&[]) {
			text.push(*b);
			if *b == b'&' {
				text.push(b'&');
			}
		}
		text.push(0);
		InsertMenuA(file, pos, MF_BYPOSITION | MF_STRING, ID_RECENT + i, text.as_ptr());
		pos += 1;
		any = true;
	}
	if any {
		InsertMenuA(file, pos, MF_BYPOSITION | MF_SEPARATOR, 0, null());
		sh.recent_rule = true;
	}
}

/// The status line hint for the menu item `id`, or an empty one: the sentence for the command behind it.
pub fn menu_hint(_sh: &Shell, id: usize) -> &'static str {
	if (ID_RECENT..ID_RECENT + quill_app::recent::RECENT_MAX).contains(&id) {
		return quill_app::command_hint(Command::Recent(0));
	}
	// The pop-up on a misspelt word.
	match id {
		700..=704 => return "Replace the word with this suggestion",
		705 => return "Leave this word alone for the rest of the session",
		706 => return "Add this word to the user dictionary",
		crate::pdf::ID_PRINT_PDF => {
			let why = crate::modules::pdf_state();
			return if why == quill_modabi::QS_OK {
				"Write the document to a PDF file"
			} else {
				crate::modules::pdf_unavailable(why)
			};
		}
		_ => {}
	}
	u16::try_from(id)
		.ok()
		.and_then(quill_app::command_for_id)
		.map_or("", quill_app::command_hint)
}

// ---- the settings file ---------------------------------------------------------------------------------------------------------------

const INI: &[u8] = b"QUILL.INI\0";

fn z(text: &[u8]) -> Vec<u8> {
	let mut v = text.to_vec();
	v.push(0);
	v
}

/// `QUILL.INI` in the Windows directory, read and written one key at a time through the profile calls, so the other sections the Win16
/// build keeps there stay as they are.
struct WinIni;

impl quill_app::Profile for WinIni {
	fn get(&mut self, section: &[u8], key: &[u8], out: &mut [u8]) -> usize {
		let room = out.len().min(260);
		// SAFETY: the names are NUL-terminated copies and `out` holds `room` bytes.
		unsafe {
			GetPrivateProfileStringA(
				z(section).as_ptr(),
				z(key).as_ptr(),
				b"\0".as_ptr(),
				out.as_mut_ptr(),
				room as u32,
				INI.as_ptr(),
			) as usize
		}
	}

	fn set(&mut self, section: &[u8], key: &[u8], value: Option<&[u8]>) {
		let value = value.map(z);
		// SAFETY: the names and the value are NUL-terminated copies; a null value deletes the key.
		unsafe {
			WritePrivateProfileStringA(
				z(section).as_ptr(),
				z(key).as_ptr(),
				value.as_ref().map_or(null(), |v| v.as_ptr()),
				INI.as_ptr(),
			);
		}
	}
}

/// Reads the settings `QUILL.INI` in the Windows directory holds (the SPEC's settings file) into the editor.
pub unsafe fn ini_load(sh: &mut Shell) {
	// `Blink=0` keeps the caret steady; anything else, or no key, follows the system's blink time. The shell reads it itself: it is
	// not one of the editor's settings and is never written back.
	let mut b = [0u8; 8];
	let n = quill_app::Profile::get(&mut WinIni, b"Quill", b"Blink", &mut b);
	sh.blink.allowed = n == 0 || b[0] != b'0';
	sh.app.load_settings_from(&mut WinIni);
}

/// Writes the editor's settings to `QUILL.INI`, one key at a time, so the other sections the Win16 build keeps there stay as they are.
pub unsafe fn ini_save(sh: &Shell) {
	sh.app.save_settings_to(&mut WinIni);
}

/// The text a Date field (3) or a Time field (5) shows on the screen: the system's clock as it is now, read when the field is drawn
/// and for no other paint. Returns how many bytes of `out` it filled.
pub unsafe fn clock_text(kind: u32, out: &mut [u8; 32]) -> usize {
	let mut buf = [0u8; 64];
	// LOCALE_USER_DEFAULT, then DATE_SHORTDATE or TIME_NOSECONDS.
	let n = if kind == 3 {
		GetDateFormatA(0x0400, 1, null(), null(), buf.as_mut_ptr(), 64)
	} else {
		GetTimeFormatA(0x0400, 2, null(), null(), buf.as_mut_ptr(), 64)
	};
	let n = (n.max(1) as usize - 1).min(out.len());
	out.get_mut(..n)
		.unwrap_or(&mut [])
		.copy_from_slice(buf.get(..n).unwrap_or(&[]));
	n
}

/// Gives the editor the date and the time as the system shows them, for the Date and Time fields of a printed page (the screen reads
/// the clock itself, see `clock_text`): the short date and the time without seconds in the user's own formats (`GetDateFormatA` and
/// `GetTimeFormatA` with no time given mean now).
pub unsafe fn refresh_clock(sh: &mut Shell) {
	// LOCALE_USER_DEFAULT, DATE_SHORTDATE and TIME_NOSECONDS.
	let mut buf = [0u8; 64];
	let n = GetDateFormatA(0x0400, 1, null(), null(), buf.as_mut_ptr(), 64);
	if n > 1 {
		if let Ok(t) = core::str::from_utf8(buf.get(..n as usize - 1).unwrap_or(&[])) {
			sh.app.set_print_date(t);
		}
	}
	let n = GetTimeFormatA(0x0400, 2, null(), null(), buf.as_mut_ptr(), 64);
	if n > 1 {
		if let Ok(t) = core::str::from_utf8(buf.get(..n as usize - 1).unwrap_or(&[])) {
			sh.app.set_print_time(t);
		}
	}
}

// ---- the status bar --------------------------------------------------------------------------------------------------------------

const SB_SETTEXTA: u32 = 0x0401;
const SB_SETPARTS: u32 = 0x0404;
const SB_GETRECT: u32 = 0x040A;
/// The last pane, after the five of text: the zoom control, one sunken pane drawn by the window (minus, the box and plus) that runs
/// to the bar's right edge, so the margin and the size grip, which the bar draws itself, sit inside its frame.
const ZOOM_PANE: usize = 5;
const PANE_COUNT: usize = 6;
/// How wide each part of the control is: the box fits `Page Width`, and the margin is as wide as the size grip, which the bar draws in
/// the corner (`quill_chrome::zoom_field::ZOOM_MARGIN` is the least a bar without one leaves).
const ZOOM_BUTTON: i32 = 20;
/// The Page Width button's width: a little wider than the signs' buttons, for its 11-pixel mark.
const ZOOM_RESET: i32 = 22;
/// The box's width until the text is measured: `Page Width` in the usual 8-point face, 6 pixels a side.
const ZOOM_FIELD_DEFAULT: i32 = 72;
/// The box's width, from the widest text it shows (`Page Width`) in the system's GUI font; 0 until `status_layout` measures it.
static ZOOM_FIELD: AtomicI32 = AtomicI32::new(0);

/// How wide each part of the control is: the box fits `Page Width` as the font measures it (`field_for`).
fn zoom_metrics() -> ZoomMetrics {
	let field = ZOOM_FIELD.load(Ordering::Relaxed);
	ZoomMetrics {
		button: ZOOM_BUTTON,
		field: if field > 0 { field } else { ZOOM_FIELD_DEFAULT },
		reset: ZOOM_RESET,
		margin: 16,
	}
}

/// Measures `Page Width` in `DEFAULT_GUI_FONT` once, and sizes the box from it.
unsafe fn measure_zoom_field(hwnd: Handle) {
	if ZOOM_FIELD.load(Ordering::Relaxed) != 0 {
		return;
	}
	let dc = GetDC(hwnd);
	if dc.is_null() {
		return;
	}
	let old = SelectObject(dc, GetStockObject(17));
	let mut width = 0;
	for ch in b"Page Width" {
		let mut one = [0i32; 1];
		GetCharWidthA(dc, u32::from(*ch), u32::from(*ch), one.as_mut_ptr());
		width += one[0];
	}
	SelectObject(dc, old);
	ReleaseDC(hwnd, dc);
	if width > 0 {
		ZOOM_FIELD.store(field_for(width), Ordering::Relaxed);
	}
}

/// The narrowest window that has room for the control beside the other panes: the Page Width button's width more than it was without.
const ZOOM_MIN_CLIENT_W: i32 = 600 + ZOOM_RESET;
/// `SBT_OWNERDRAW`: the window draws the pane's inside (`WM_DRAWITEM`).
const SBT_OWNERDRAW: usize = 0x1000;
const GWL_WNDPROC: i32 = -4;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_NOTIFY: u32 = 0x004E;
const WM_NOTIFYFORMAT: u32 = 0x0055;
const NF_QUERY: isize = 3;
const NFR_ANSI: isize = 1;
const TPM_BOTTOMALIGN: u32 = 0x20;
const TPM_RIGHTALIGN: u32 = 0x08;
const CCS_BOTTOM: u32 = 0x0003;
const SBARS_SIZEGRIP: u32 = 0x0100;

/// Makes the status bar: the common control of COMCTL32 4.00, with its size grip, along the bottom of the window.
pub unsafe fn create_status(hwnd: Handle, instance: Handle) -> Handle {
	InitCommonControls();
	CreateWindowExA(
		0,
		b"msctls_statusbar32\0".as_ptr(),
		null(),
		WS_CHILD | 0x1000_0000 | CCS_BOTTOM | SBARS_SIZEGRIP,
		0,
		0,
		0,
		0,
		hwnd,
		null_mut(),
		instance,
		null(),
	)
}

/// Shows or hides the status bar, puts it along the bottom, divides it into its panes for the window's width and notes its height, which
/// the page area leaves out.
pub unsafe fn status_layout(hwnd: Handle, sh: &mut Shell) {
	if sh.sb.is_null() {
		return;
	}
	if !sh.app.show_status() {
		ShowWindow(sh.sb, 0);
		sh.status_h = 0;
		return;
	}
	ShowWindow(sh.sb, 5);
	// The bar lines itself up along the bottom when its parent says the size changed.
	SendMessageA(sh.sb, 5, 0, 0);
	let mut r = Rect {
		left: 0,
		top: 0,
		right: 0,
		bottom: 0,
	};
	GetWindowRect(sh.sb, &mut r);
	sh.status_h = r.bottom - r.top;
	let (w, _) = client_size(hwnd);
	// Message or hint (the rest), the document, the position, the font and size, the state, and the zoom box at the right end, which a
	// narrow window leaves out (a pane of no width) before the others would crowd.
	measure_zoom_field(sh.sb);
	let layout = ZoomLayout::new(w, zoom_metrics());
	let wide = w >= ZOOM_MIN_CLIENT_W;
	let w = if wide { layout.left() } else { w };
	let state = 70;
	let font = 130;
	let pos = 105;
	let name = 105;
	let edges: [i32; PANE_COUNT] = [
		(w - state - font - pos - name).max(60),
		(w - state - font - pos).max(80),
		(w - state - font).max(100),
		(w - state).max(120),
		w.max(140),
		-1,
	];
	SendMessageA(sh.sb, SB_SETPARTS, PANE_COUNT, edges.as_ptr() as isize);
	sh.sb_text = Default::default();
	status_update(hwnd, sh);
	let _ = hwnd;
}

/// Replaces the status bar's window procedure with one that hears the left button go up over the zoom control. COMCTL32 4.00 sends its
/// parent no click notification, so the bar is subclassed.
pub unsafe fn status_hook(sh: &mut Shell) {
	if !sh.sb.is_null() && sh.sb_proc == 0 {
		sh.sb_proc = SetWindowLongA(sh.sb, GWL_WNDPROC, status_proc as *const () as usize as isize);
	}
}

unsafe extern "system" fn status_proc(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
	let Some(sh) = shell() else {
		return DefWindowProcA(hwnd, msg, wparam, lparam);
	};
	let previous = sh.sb_proc;
	// The tooltip control, which watches this bar for the zoom parts, asks the bar for its notification format and for each text.
	if msg == WM_NOTIFYFORMAT && lparam == NF_QUERY {
		return NFR_ANSI;
	}
	if msg == WM_NOTIFY && notify_status(lparam) {
		return 0;
	}
	let result = CallWindowProcA(previous, hwnd, msg, wparam, lparam);
	if msg == WM_MOUSEMOVE && sh.pressed.is_none() {
		// The hint for the zoom part under the pointer; the main window's poll takes it away when the pointer leaves.
		let at = Point {
			x: lparam as i16 as i32,
			y: (lparam >> 16) as i16 as i32,
		};
		let now = match zoom_part_at(sh, at) {
			Some(part) => Hover::Zoom(part),
			None => Hover::None,
		};
		if now != sh.hover && matches!(sh.hover, Hover::None | Hover::Zoom(_)) {
			set_hover(GetParent(hwnd), sh, now);
		}
	}
	if msg == WM_LBUTTONUP {
		let at = Point {
			x: lparam as i16 as i32,
			y: (lparam >> 16) as i16 as i32,
		};
		match zoom_part_at(sh, at) {
			Some(ZoomPart::Field) => zoom_popup(GetParent(hwnd), sh),
			Some(ZoomPart::Minus) => zoom_button(GetParent(hwnd), sh, false),
			Some(ZoomPart::Plus) => zoom_button(GetParent(hwnd), sh, true),
			Some(ZoomPart::Reset) => {
				if reset_live(sh.app.zoom()) {
					crate::run_command(GetParent(hwnd), quill_app::Command::Zoom(0));
				}
			}
			None => {}
		}
	}
	result
}

/// The zoom box's rectangle in the status bar's client area; empty when the window is too narrow for it.
unsafe fn zoom_box_rect(sh: &Shell) -> Rect {
	let mut r = Rect {
		left: 0,
		top: 0,
		right: 0,
		bottom: 0,
	};
	SendMessageA(sh.sb, SB_GETRECT, ZOOM_PANE, &mut r as *mut Rect as isize);
	r
}

/// Which part of the zoom control the point (in the status bar's client area) is on, which answers only while the page shows and the
/// window is wide enough to have the control.
unsafe fn zoom_part_at(sh: &Shell, at: Point) -> Option<ZoomPart> {
	if sh.preview.is_some() || sh.grid || sh.sb.is_null() {
		return None;
	}
	let r = zoom_box_rect(sh);
	if r.right <= r.left || at.y < r.top || at.y >= r.bottom {
		return None;
	}
	let mut bar = Rect {
		left: 0,
		top: 0,
		right: 0,
		bottom: 0,
	};
	GetClientRect(sh.sb, &mut bar);
	ZoomLayout::new(bar.right, zoom_metrics()).hit(at.x)
}

/// The minus or plus button was clicked: steps to the next level down or up, unless there is none that way (the button is greyed).
unsafe fn zoom_button(hwnd: Handle, sh: &mut Shell, up: bool) {
	let (w, _) = client_size(hwnd);
	if let Some(command) = zoom_step(view::zoom_pct(&sh.app, w), up) {
		crate::run_command(hwnd, command);
	}
}

/// Draws the zoom control for `WM_DRAWITEM`, inside its one sunken pane: a minus sign, the zoom, a plus sign and the Page Width mark, with a thin etched
/// line between them, as a flat part of the bar. A sign with no level to step to (`zoom_step`) is embossed grey. `data` is what
/// `status_update` gave the pane: bit 0 minus is live, bit 1 plus is live, bit 2 Page Width is live (the zoom is not Page Width), and the
/// zoom (0 for Page Width) from bit 8.
pub unsafe fn draw_zoom_control(item: &DrawItem) {
	let dc = item.dc;
	let r = item.rect;
	let mut bar = Rect {
		left: 0,
		top: 0,
		right: 0,
		bottom: 0,
	};
	GetClientRect(item.window, &mut bar);
	let layout = ZoomLayout::new(bar.right, zoom_metrics());
	let (minus, field, plus, reset) = (layout.minus, layout.field, layout.plus, layout.reset);
	let mid_y = (r.top + r.bottom) / 2;
	let shadow = GetSysColor(COLOR_BTNSHADOW);
	let highlight = GetSysColor(COLOR_BTNHIGHLIGHT);
	let rect_fill = |left: i32, top: i32, right: i32, bottom: i32, colour: u32| {
		SetBkColor(dc, colour);
		let rect = Rect {
			left,
			top,
			right,
			bottom,
		};
		ExtTextOutA(dc, left, top, ETO_OPAQUE, &rect, null(), 0, null());
	};
	let sign = |range: (i32, i32), plus_sign: bool, live: bool| {
		let mid_x = (range.0 + range.1) / 2;
		let mut draw = |colour: u32, d: i32| {
			rect_fill(mid_x - 4 + d, mid_y - 1 + d, mid_x + 4 + d, mid_y + 1 + d, colour);
			if plus_sign {
				rect_fill(mid_x - 1 + d, mid_y - 4 + d, mid_x + 1 + d, mid_y + 4 + d, colour);
			}
		};
		if live {
			draw(GetSysColor(COLOR_BTNTEXT), 0);
		} else {
			draw(highlight, 1);
			draw(shadow, 0);
		}
	};
	sign(minus, false, item.data & 1 != 0);
	sign(plus, true, item.data & 2 != 0);
	// Page Width's mark: two bars with a double-headed arrow between them, embossed grey at Page Width.
	{
		let (cx, cy) = ((reset.0 + reset.1) / 2, mid_y);
		let mut mark = |colour: u32, d: i32| {
			let (left, top) = (cx - RESET_GLYPH.0 / 2 + d, cy - RESET_GLYPH.1 / 2 + d);
			reset_glyph(|x, y, w, h| rect_fill(left + x, top + y, left + x + w, top + y + h, colour));
		};
		if item.data & 4 != 0 {
			mark(GetSysColor(COLOR_BTNTEXT), 0);
		} else {
			mark(highlight, 1);
			mark(shadow, 0);
		}
	}
	// The etched lines between the parts.
	for x in [field.0, plus.0, reset.0] {
		rect_fill(x, r.top + 1, x + 1, r.bottom - 1, shadow);
		rect_fill(x + 1, r.top + 1, x + 2, r.bottom - 1, highlight);
	}
	let mut text = [0u8; quill_chrome::zoom_field::ZOOM_TEXT_MAX];
	let n = quill_chrome::zoom_field::zoom_text((item.data >> 8) as u16, &mut text);
	let font = SelectObject(dc, GetStockObject(17));
	let old_mode = SetBkMode(dc, 1);
	let old_colour = SetTextColor(dc, GetSysColor(COLOR_BTNTEXT));
	let mut tm: TextMetricA = core::mem::zeroed();
	GetTextMetricsA(dc, &mut tm);
	TextOutA(dc, field.0 + 6, mid_y - tm.height / 2, text.as_ptr(), n as i32);
	SetTextColor(dc, old_colour);
	SetBkMode(dc, old_mode);
	SelectObject(dc, font);
}

/// Opens the list of zoom levels above the zoom box, the current one ticked, and runs the one chosen as View > Zoom does.
unsafe fn zoom_popup(hwnd: Handle, sh: &mut Shell) {
	let menu = CreatePopupMenu();
	if menu.is_null() {
		return;
	}
	let current = sh.app.zoom_field_current();
	for (i, level) in quill_chrome::zoom_field::ZOOM_LEVELS.iter().enumerate() {
		let mut text = [0u8; quill_chrome::zoom_field::ZOOM_TEXT_MAX];
		let n = quill_chrome::zoom_field::zoom_text(*level, &mut text);
		// The accelerator letters View > Zoom uses: P for Page Width, the first digit of 200, 150 and 75, the second of 100.
		let mark = match level {
			0 | 200 | 150 | 75 | 50 => Some(0),
			100 => Some(1),
			_ => None,
		};
		let mut item = Vec::with_capacity(n + 2);
		for (k, b) in text.iter().take(n).enumerate() {
			if mark == Some(k) {
				item.push(b'&');
			}
			item.push(*b);
		}
		item.push(0);
		let ticked = if current == Some(i) { MF_CHECKED } else { 0 };
		AppendMenuA(menu, MF_STRING | ticked, ZOOM_MENU_ID + i, item.as_ptr());
	}
	let r = zoom_box_rect(sh);
	let mut at = Point { x: r.right, y: r.top };
	ClientToScreen(sh.sb, &mut at);
	let id = TrackPopupMenu(
		menu,
		crate::TPM_RETURNCMD | crate::TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
		at.x,
		at.y,
		0,
		hwnd,
		null(),
	) as usize;
	DestroyMenu(menu);
	sh.app.set_message("");
	sh.hint_on = false;
	if let Some(command) = id.checked_sub(ZOOM_MENU_ID).and_then(quill_chrome::zoom_field::zoom_command) {
		crate::run_command(hwnd, command);
	} else {
		status_update(hwnd, sh);
	}
}

/// The first command number of the zoom list.
const ZOOM_MENU_ID: usize = 800;

/// Puts the current words in the panes, touching only the ones whose text changed, so nothing flickers.
pub unsafe fn status_update(_hwnd: Handle, sh: &mut Shell) {
	if sh.sb.is_null() || !sh.app.show_status() {
		return;
	}
	let name: Vec<u8> = if sh.app.name().is_empty() {
		b"(Untitled)".to_vec()
	} else {
		sh.app.name().to_vec()
	};
	let mut text: [Vec<u8>; PANE_COUNT] = Default::default();
	text[0] = sh.app.message().to_vec();
	if text[0].is_empty() {
		// A selected picture says what it is, with the multiplication sign of the ANSI code page.
		let mut pic = [0u8; 80];
		let n = sh.app.picture_status(&sh.store, 0xD7, &mut pic);
		text[0] = pic.get(..n).unwrap_or(&[]).to_vec();
	}
	if text[0].is_empty() {
		// Beside a character the program draws as a box, the first pane names it (CORE-213).
		let mut sentence = [0u8; 80];
		let n = sh.app.box_sentence(&sh.store, &mut sentence);
		text[0] = sentence.get(..n).unwrap_or(&[]).to_vec();
	}
	if text[0].is_empty() && sh.app.codes_shown() {
		// With the pane under the page, the first pane names the token after the caret (W9X-95).
		text[0] = crate::codes::status_text(sh.app.codes_name(&sh.store).bytes());
	}
	text[1] = name;
	if sh.preview.is_some() {
		if text[0].is_empty() {
			text[0] = b"Esc closes the preview".to_vec();
		}
		let first = sh.preview.map_or(1, |p| p.first);
		text[2] = alloc::format!("Page {} of {}", first, sh.pv_pages.max(1)).into_bytes();
	} else {
		let (pg, ln, col) = sh.app.status_position(&sh.store);
		let tag: &[u8] = match sh.app.story_view() {
			1 => b"[Header] ",
			2 => b"[Footer] ",
			3 => b"[First header] ",
			4 => b"[First footer] ",
			_ => b"",
		};
		let mut n = tag.to_vec();
		n.extend_from_slice(&text[1]);
		text[1] = n;
		text[2] = alloc::format!("Pg {pg} Ln {ln} Col {col}").into_bytes();
		let cs = sh.app.char_state(&sh.store);
		let mut f = cs.face.get(..usize::from(cs.face_len)).unwrap_or(&[]).to_vec();
		f.extend_from_slice(alloc::format!(" {}", cs.size / 2).as_bytes());
		if cs.size % 2 == 1 {
			f.extend_from_slice(b".5");
		}
		text[3] = f;
		let mut st = Vec::new();
		if sh.app.overtype() {
			st.extend_from_slice(b"OVR ");
		}
		if sh.app.modified() {
			st.extend_from_slice(b"Modified");
		}
		text[4] = st;
		// The control's data, for `draw_zoom_control`: whether each button has a level, and the zoom.
		let (w, _) = client_size(_hwnd);
		let shown = view::zoom_pct(&sh.app, w);
		let live = u8::from(zoom_step(shown, false).is_some())
			| (u8::from(zoom_step(shown, true).is_some()) << 1)
			| (u8::from(reset_live(sh.app.zoom())) << 2);
		let [low, high] = sh.app.zoom().to_le_bytes();
		text[ZOOM_PANE] = alloc::vec![live, low, high];
	}
	for (i, t) in text.iter().enumerate() {
		if sh.sb_text.get(i) == Some(t) {
			continue;
		}
		let mut z = t.clone();
		z.push(0);
		if i == ZOOM_PANE && !t.is_empty() {
			// Drawn by `draw_zoom_control`; the item data is the buttons' state and the zoom.
			let data = usize::from(t[0]) | (usize::from(t[1]) << 8) | (usize::from(t[2]) << 16);
			SendMessageA(sh.sb, SB_SETTEXTA, i | SBT_OWNERDRAW, data as isize);
		} else {
			SendMessageA(sh.sb, SB_SETTEXTA, i, z.as_ptr() as isize);
			if t.is_empty() {
				// A pane that goes blank is painted again with its background, so the words it had are not left behind.
				InvalidateRect(sh.sb, null(), 1);
			}
		}
		if let Some(slot) = sh.sb_text.get_mut(i) {
			*slot = t.clone();
		}
	}
}

/// Used to reach the shell from a callback.
pub fn with_shell(f: impl FnOnce(&mut Shell)) {
	if let Some(sh) = shell() {
		f(sh);
	}
}
