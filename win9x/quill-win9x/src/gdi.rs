// The GDI page: the Measure that asks Windows for font metrics, and the painter that draws the laid-out document with real fonts.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use core::mem::MaybeUninit;
use core::ptr::null_mut;

use quill_app::{line_label, App, ListCounters};
use quill_core::doc::{cflag, CFmt, Doc, StoryKind};
use quill_core::layout::{font_ref, to_units, FontMetrics, FontRef, Measure, GLYPHS};
use quill_core::placeholder::Boxed;
use quill_core::repertoire::{Level, Show};
use quill_heap::HeapStore;

use crate::sys::*;
use alloc::vec::Vec;

/// The measure: the screen at 96 dots per inch, or (for the golden-frame tests) the DOS text grid.
#[derive(Copy, Clone)]
pub struct GdiMeasure {
	/// A screen device context to ask.
	pub dc: Handle,
	/// Measure like the DOS text screen instead (one column per character, 10 by 6 units per inch).
	pub grid: bool,
	/// Dots per inch of the device (96 for the screen, the printer's for printing).
	pub dpi: u16,
}

static mut FONTS: [(Option<(FontRef, u8, u16, u16)>, Handle); 12] = [(None, null_mut()); 12];
static mut NEXT_FONT: usize = 0;

/// What the screen's device context said about a font, so that asking is once per font and not once per layout: the widths of
/// characters 32 to 255 and the metrics. Layout builds its own font cache for every query, and each of its misses is two calls into GDI
/// (`GetCharWidthA` of 224 characters and `GetTextMetricsA`), which on a 486 is most of what a key costs. The screen's fonts do not
/// change while Quill runs, so the screen's measure (96 dots per inch, never the printer's) keeps them.
#[derive(Copy, Clone)]
struct Measured {
	font: FontRef,
	widths: [u16; GLYPHS],
	metrics: FontMetrics,
}

static mut MEASURED: [Option<Measured>; 16] = [None; 16];
static mut NEXT_MEASURED: usize = 0;

/// The widths of characters 32 to 255 in a font made at a zoom, kept like `MEASURED`: once per font and zoom.
static mut ZOOMED: [Option<(FontRef, u16, [u16; GLYPHS])>; 16] = [None; 16];
static mut NEXT_ZOOMED: usize = 0;

/// The widths the zoomed font gives characters 32 to 255, asked of `mdc` (a device context with no mapping set).
fn zoomed_widths(mdc: Handle, fr: &FontRef, pct: i32) -> [u16; GLYPHS] {
	let pct = pct.clamp(1, 1000) as u16;
	// SAFETY: single-threaded; the cache is only touched here and the DC is the caller's.
	unsafe {
		let cache = &mut *core::ptr::addr_of_mut!(ZOOMED);
		if let Some((_, _, w)) = cache.iter().flatten().find(|(f, z, _)| f == fr && *z == pct) {
			return *w;
		}
		let mut got = [0i32; GLYPHS];
		let old = SelectObject(mdc, font_handle_zoomed(fr, 0, 96, pct));
		GetCharWidthA(mdc, 32, 255, got.as_mut_ptr());
		SelectObject(mdc, old);
		let mut out = [0u16; GLYPHS];
		for (o, v) in out.iter_mut().zip(got.iter()) {
			*o = (*v).clamp(0, 4000) as u16;
		}
		let at = NEXT_ZOOMED % cache.len();
		NEXT_ZOOMED += 1;
		if let Some(slot) = cache.get_mut(at) {
			*slot = Some((*fr, pct, out));
		}
		out
	}
}

/// The cached entry for `font` on the screen, made by `ask` when there is none.
fn screen_font(font: &FontRef, ask: impl FnOnce() -> Measured) -> Measured {
	// SAFETY: single-threaded; the cache is only touched here, and an entry is replaced only when the ring comes round to it.
	unsafe {
		let cache = &mut *core::ptr::addr_of_mut!(MEASURED);
		if let Some(m) = cache.iter().flatten().find(|m| m.font == *font) {
			return *m;
		}
		let made = ask();
		let at = NEXT_MEASURED % cache.len();
		NEXT_MEASURED += 1;
		if let Some(slot) = cache.get_mut(at) {
			*slot = Some(made);
		}
		made
	}
}

/// The GDI font for `fr` with the extra `cflag` bits for underline and strikeout, cached in a small ring.
pub fn font_handle(fr: &FontRef, extra: u8) -> Handle {
	font_handle_at(fr, extra, 96)
}

/// The same at `dpi` dots per inch.
pub fn font_handle_at(fr: &FontRef, extra: u8, dpi: u16) -> Handle {
	font_handle_zoomed(fr, extra, dpi, 100)
}

/// The same made at the height the screen shows it at `pct` percent: the font is realised at the zoomed size, so its glyphs and its
/// widths are the system's own for that size and the painter fits them to the layout.
pub fn font_handle_zoomed(fr: &FontRef, extra: u8, dpi: u16, pct: u16) -> Handle {
	// SAFETY: single-threaded; the cache is only touched here.
	unsafe {
		let cache = &mut *core::ptr::addr_of_mut!(FONTS);
		for (k, h) in cache.iter() {
			if let Some((f, e, d, z)) = k {
				if f == fr && *e == extra && *d == dpi && *z == pct {
					return *h;
				}
			}
		}
		let mut face = [0u8; 32];
		for (d, s) in face.iter_mut().zip(fr.face.iter().take(usize::from(fr.face_len))) {
			*d = *s;
		}
		let height = -((i32::from(fr.size) * i32::from(dpi) * i32::from(pct) + 7200) / 14400).max(if pct == 100 { 0 } else { 2 });
		let weight = if fr.flags & cflag::BOLD != 0 { FW_BOLD } else { FW_NORMAL };
		let italic = u32::from(fr.flags & cflag::ITALIC != 0);
		let pitch_family = match fr.family {
			1 => 0x10 | 2,
			2 => 0x20 | 2,
			3 => 0x30 | 1,
			_ => 0,
		};
		let h = CreateFontA(
			height,
			0,
			0,
			0,
			weight,
			italic,
			u32::from(extra & 1),
			u32::from(extra & 2 != 0),
			0,
			0,
			0,
			0,
			pitch_family,
			face.as_ptr(),
		);
		let slot = NEXT_FONT % cache.len();
		NEXT_FONT += 1;
		if let Some((old, handle)) = cache.get_mut(slot) {
			if old.is_some() && !handle.is_null() {
				DeleteObject(*handle);
			}
			*old = Some((*fr, extra, dpi, pct));
			*handle = h;
		}
		h
	}
}

impl Measure for GdiMeasure {
	fn resolution(&self) -> (u16, u16) {
		if self.grid {
			(10, 6)
		} else {
			(self.dpi, self.dpi)
		}
	}

	fn metrics(&mut self, font: &FontRef) -> FontMetrics {
		if self.grid {
			return FontMetrics {
				ascent: 1,
				descent: 0,
				leading: 0,
			};
		}
		if self.dpi == 96 {
			return screen_font(font, || self.measure_font(font)).metrics;
		}
		self.ask_metrics(font)
	}

	/// A cell of the self-check's text screen holds any character (`/PLAY` lays out as the text screen does); a window's fonts answer the
	/// 224 only, and the rest take a placeholder's width.
	fn advance(&mut self, _font: &FontRef, _ch: char) -> Option<u16> {
		self.grid.then_some(1)
	}

	fn level(&self) -> Level {
		if self.grid {
			Level::Cells437
		} else {
			Level::Ansi1252
		}
	}

	fn widths(&mut self, font: &FontRef, out: &mut [u16; GLYPHS]) {
		if self.grid {
			out.fill(1);
			return;
		}
		if self.dpi == 96 {
			*out = screen_font(font, || self.measure_font(font)).widths;
			return;
		}
		self.ask_widths(font, out);
	}
}

impl GdiMeasure {
	fn measure_font(&self, font: &FontRef) -> Measured {
		let mut widths = [0u16; GLYPHS];
		self.ask_widths(font, &mut widths);
		Measured {
			font: *font,
			widths,
			metrics: self.ask_metrics(font),
		}
	}

	fn ask_metrics(&self, font: &FontRef) -> FontMetrics {
		let mut tm = MaybeUninit::<TextMetricA>::zeroed();
		// SAFETY: the DC is the screen's; the font handle is ours; the structure is the size GDI expects.
		unsafe {
			let old = SelectObject(self.dc, font_handle_at(font, 0, self.dpi));
			GetTextMetricsA(self.dc, tm.as_mut_ptr());
			SelectObject(self.dc, old);
			let tm = tm.assume_init();
			FontMetrics {
				ascent: tm.ascent,
				descent: tm.descent,
				leading: tm.external_leading,
			}
		}
	}

	fn ask_widths(&self, font: &FontRef, out: &mut [u16; GLYPHS]) {
		let mut w = [0i32; GLYPHS];
		// SAFETY: `w` holds the 224 widths for characters 32 to 255.
		unsafe {
			let old = SelectObject(self.dc, font_handle_at(font, 0, self.dpi));
			GetCharWidthA(self.dc, 32, 255, w.as_mut_ptr());
			SelectObject(self.dc, old);
		}
		for (o, v) in out.iter_mut().zip(w.iter()) {
			*o = (*v).clamp(0, 4000) as u16;
		}
	}
}

fn colour_of(app: &App<GdiMeasure>, s: &HeapStore, cf: &CFmt) -> u32 {
	if cf.colour == 0 {
		return 0;
	}
	app.doc()
		.colours
		.get(s, u16::from(cf.colour))
		.map_or(0, |c| u32::from(c.r) | (u32::from(c.g) << 8) | (u32::from(c.b) << 16))
}

/// How many pictures the cache holds.
const PIC_SLOTS: usize = 3;

/// The bits of the pictures in the cache, one slot each: 24-bit rows, bottom row first, each padded to four bytes.
struct PicBits {
	bits: [Vec<u8>; PIC_SLOTS],
}

impl quill_picture::Slots for PicBits {
	fn release(&mut self, slot: usize) {
		if let Some(b) = self.bits.get_mut(slot) {
			*b = Vec::new();
		}
	}
}

/// The pictures drawn lately, so scrolling does not decode them again: `quill_picture::Cache` keeps the keys and the order, and
/// the slots it names hold the bits.
pub struct PicCache {
	keys: quill_picture::Cache<PIC_SLOTS>,
	slots: PicBits,
	window: Option<alloc::boxed::Box<[u8; quill_picture::WINDOW]>>,
}

impl PicCache {
	pub const fn new() -> Self {
		PicCache {
			keys: quill_picture::Cache::new(),
			slots: PicBits {
				bits: [Vec::new(), Vec::new(), Vec::new()],
			},
			window: None,
		}
	}

	fn get(&mut self, app: &App<GdiMeasure>, s: &HeapStore, idx: u16, w: i32, h: i32) -> &[u8] {
		let key = quill_picture::Key {
			idx,
			fp: quill_picture::fingerprint(app.doc(), s, idx),
			w,
			h,
		};
		let window = &mut self.window;
		let slot = self.keys.get(&mut self.slots, key, |slots, slot| {
			let stride = ((w as usize * 3) + 3) & !3;
			// Short of memory, or a picture that does not decode: no bits, and the page shows a grey box in its place.
			let mut bits: Vec<u8> = Vec::new();
			if bits.try_reserve_exact(stride * h as usize).is_ok() {
				bits.resize(stride * h as usize, 0xC0);
				let window = window.get_or_insert_with(|| alloc::boxed::Box::new([0u8; quill_picture::WINDOW]));
				let done = quill_picture::render(app.doc(), s, idx, w as usize, h as u32, window, |row, rgb| {
					let at = row as usize * stride;
					if let Some(dst) = bits.get_mut(at..at + w as usize * 3) {
						for (d, p) in dst.chunks_exact_mut(3).zip(rgb.chunks_exact(3)) {
							d[0] = p[2];
							d[1] = p[1];
							d[2] = p[0];
						}
					}
				});
				if done.is_err() {
					bits.clear();
				}
			}
			if let Some(dst) = slots.bits.get_mut(slot) {
				*dst = bits;
			}
		});
		self.slots.bits.get(slot).map_or(&[], |b| b.as_slice())
	}
}

/// Draws a picture with its top left at (`x`, `y`).
///
/// # Safety
/// `dc` must be a valid device context.
unsafe fn draw_picture(
	dc: Handle,
	cache: &mut PicCache,
	app: &App<GdiMeasure>,
	s: &HeapStore,
	idx: u16,
	x: i32,
	y: i32,
	w: i32,
	h: i32,
) {
	let w = w.clamp(1, quill_image::scale::MAX_OUT as i32);
	let bits = cache.get(app, s, idx, w, h);
	if bits.is_empty() {
		let area = Rect {
			left: x,
			top: y,
			right: x + w,
			bottom: y + h,
		};
		let b = CreateSolidBrush(crate::scheme::face());
		FillRect(dc, &area, b);
		DeleteObject(b);
		return;
	}
	let info = BitmapInfoHeader {
		size: 40,
		width: w,
		height: h,
		planes: 1,
		bit_count: 24,
		compression: 0,
		size_image: 0,
		x_pels: 0,
		y_pels: 0,
		clr_used: 0,
		clr_important: 0,
	};
	// Stretched, so a zoomed view (a mapping mode that scales page units to pixels) draws the picture at the size it is shown.
	StretchDIBits(dc, x, y, w, h, 0, 0, w, h, bits.as_ptr(), &info, 0, SRCCOPY);
}

/// Draws a picture on the printer: decoded again at up to 1,024 pixels across in bands of 48 rows, each stretched to its place,
/// so the whole picture is never in memory at once.
///
/// # Safety
/// `dc` must be a valid device context.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_picture_banded(
	dc: Handle,
	cache: &mut PicCache,
	doc: &Doc,
	s: &HeapStore,
	idx: u16,
	x: i32,
	y: i32,
	w: i32,
	h: i32,
) {
	const BAND: i32 = 48;
	let rw = w.clamp(1, quill_image::scale::MAX_OUT as i32);
	let rh = ((i64::from(h) * i64::from(rw)) / i64::from(w.max(1))).max(1) as i32;
	let stride = ((rw as usize * 3) + 3) & !3;
	let mut band: Vec<u8> = Vec::new();
	if band.try_reserve_exact(stride * BAND as usize).is_err() {
		return;
	}
	band.resize(stride * BAND as usize, 0xFF);
	let window = cache
		.window
		.get_or_insert_with(|| alloc::boxed::Box::new([0u8; quill_picture::WINDOW]));
	let mut t0 = 0;
	while t0 < rh {
		let t1 = (t0 + BAND).min(rh);
		let rows = (t1 - t0) as u32;
		band.fill(0xFF);
		// DIB row 0 is the bottom of the picture, so this band holds DIB rows rh - t1 up to rh - t0.
		let low = (rh - t1) as u32;
		let _ = quill_picture::render(doc, s, idx, rw as usize, rh as u32, window, |row, rgb| {
			if row >= low && row < low + rows {
				let at = (row - low) as usize * stride;
				if let Some(dst) = band.get_mut(at..at + rw as usize * 3) {
					for (d, p) in dst.chunks_exact_mut(3).zip(rgb.chunks_exact(3)) {
						d[0] = p[2];
						d[1] = p[1];
						d[2] = p[0];
					}
				}
			}
		});
		let info = BitmapInfoHeader {
			size: 40,
			width: rw,
			height: rows as i32,
			planes: 1,
			bit_count: 24,
			compression: 0,
			size_image: 0,
			x_pels: 0,
			y_pels: 0,
			clr_used: 0,
			clr_important: 0,
		};
		let (dy0, dy1) = (
			y + (i64::from(t0) * i64::from(h) / i64::from(rh)) as i32,
			y + (i64::from(t1) * i64::from(h) / i64::from(rh)) as i32,
		);
		StretchDIBits(
			dc,
			x,
			dy0,
			w,
			(dy1 - dy0).max(1),
			0,
			0,
			rw,
			rows as i32,
			band.as_ptr(),
			&info,
			0,
			0x00CC_0020,
		);
		t0 = t1;
	}
}

/// What drawing a line needs to know about the document and the device.
struct LineCtx<'a> {
	doc: &'a Doc,
	s: &'a HeapStore,
	app: &'a App<GdiMeasure>,
	kind: StoryKind,
	/// Dots per inch of the device the line is drawn on.
	dpi: u16,
	/// The selection to highlight, if any.
	sel: Option<(u32, u32)>,
	/// A device context to ask for character widths (the screen's, or the printer's).
	mdc: Handle,
	/// The page the line is on, and the number of pages when fields should show their values.
	page: u32,
	fields: Option<u32>,
	/// The zoom in percent when the line is drawn in device pixels (the zoomed page and the zoomed preview, no mapping mode), or 0 when
	/// it is drawn in the units of the device context (100 % and the printer).
	zoom: i32,
	/// Where the first sheet's corner is in device pixels, for a zoomed line.
	ox: i32,
	oy: i32,
	/// The half-period of the wavy underline of misspelt words in page units, or 0 when the page shows none (the printer, a header
	/// or footer, and the screen with Check Spelling as You Type off).
	wave: i32,
}

/// How pictures reach the device: from a cache of renderings (the screen) or in bands (the printer).
enum Pics<'a> {
	Cache(&'a mut PicCache),
	Banded(&'a mut PicCache),
}

/// Asks the device context about the font selected in it, once. ReactOS 0.4.16 draws the first text after `SelectObject` of a font, at any
/// zoom including 100 %, in a smaller font of another face (a thin monospace one), and the words overlap, until something has asked the context
/// about its font: a text-metrics query makes it realise the font that is selected. Wine and Windows do not need the question, and it costs
/// one call after each selection.
///
/// # Safety
/// `dc` must be a valid device context.
unsafe fn settle_font(dc: Handle) {
	let mut tm = MaybeUninit::<TextMetricA>::zeroed();
	GetTextMetricsA(dc, tm.as_mut_ptr());
}

/// How far a zoomed word may end from where the layout ends it, in pixels (W9X-150).
const ZOOM_SLACK: i32 = 1;

/// Draws one run of one format on a zoomed page, in device pixels: a word at a time, each word starting where the layout starts it and
/// ending where the layout ends it (give or take `ZOOM_SLACK`), with the gaps inside it taken from the zoomed font's own widths and the difference spread over
/// them (`quill_core::fit`). A space is never sent, so a justified line's spaces are the layout's, unless the run is underlined or
/// struck out, when the space goes out alone so the line is not broken. `at` is the run's left edge, the line's top and its baseline
/// in page units from the first sheet's corner; `text` and `adv` are the run's characters and the layout's advance of each.
///
/// # Safety
/// `dc` must be a valid device context with the zoomed font selected and no mapping mode.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_zoomed_run(
	dc: Handle,
	cx: &LineCtx<'_>,
	fr: &FontRef,
	extra: u8,
	at: (i32, i32, i32),
	l: &quill_core::layout::Line,
	text: &[u8],
	adv: &[i32],
	selected: bool,
	colour: u32,
) {
	use crate::view::dev;
	let (x_page, y_top, base_page) = at;
	let z = cx.zoom;
	let widths = zoomed_widths(cx.mdc, fr, z);
	let total: i32 = adv.iter().take(text.len()).sum();
	if selected {
		let r = Rect {
			left: cx.ox + dev(x_page, z),
			top: cx.oy + dev(y_top, z),
			right: cx.ox + dev(x_page + total, z),
			bottom: cx.oy + dev(y_top + l.ascent + l.descent, z),
		};
		let b = CreateSolidBrush(crate::scheme::select());
		FillRect(dc, &r, b);
		DeleteObject(b);
		SetTextColor(dc, crate::scheme::select_text());
	} else {
		SetTextColor(dc, colour);
	}
	SetBkMode(dc, TRANSPARENT);
	let base = cx.oy + dev(base_page, z);
	let mut i = 0;
	let mut lx = x_page;
	while i < text.len() {
		let space = text.get(i) == Some(&b' ');
		let mut j = i;
		let mut span = 0;
		while j < text.len() && (text.get(j) == Some(&b' ')) == space {
			span += adv.get(j).copied().unwrap_or(0);
			j += 1;
			if space {
				break;
			}
		}
		let (x, end) = (cx.ox + dev(lx, z), cx.ox + dev(lx + span, z));
		if !space || extra != 0 {
			let mut dx = [0i32; 200];
			let n = (j - i).min(dx.len());
			for (d, c) in dx.iter_mut().zip(text.iter().skip(i)).take(n) {
				*d = i32::from(widths.get(usize::from(c.saturating_sub(32))).copied().unwrap_or(0));
			}
			let word = dx.get_mut(..n).unwrap_or(&mut []);
			// The font's own advances and the layout's differ by a few pixels over a word, and every pixel put into the letters shows as a
			// cramped pair or a gap. So the word is allowed to end up to `ZOOM_SLACK` pixels from where the layout ends it (the space after it
			// takes the difference), and the rest is shared between the letters in proportion to their widths. Only where the font's space is
			// at least three pixels, so that the gap after the word keeps two.
			let natural: i32 = word.iter().sum();
			let slack = if widths.first().copied().unwrap_or(0) >= 3 { ZOOM_SLACK } else { 0 };
			let off = (end - x - natural).clamp(-slack, slack);
			quill_core::fit::fit_advances_weighted(word, end - x - off);
			ExtTextOutA(dc, x, base, 0, core::ptr::null(), text.as_ptr().add(i), n as u32, dx.as_ptr());
		}
		lx += span;
		i = j;
	}
}

/// Draws one laid-out line whose top is at `y_top` and whose left margin is at `tx`.
///
/// # Safety
/// `dc` must be a valid device context.
unsafe fn draw_line(
	dc: Handle,
	cx: &LineCtx<'_>,
	pics: &mut Pics<'_>,
	l: &quill_core::layout::Line,
	label: Option<([u8; 16], usize, usize)>,
	tx: i32,
	y_top: i32,
) {
	span!(PLine);
	#[cfg(feature = "bench")]
	crate::bench::line();
	let (doc, s, app, sel, dpi) = (cx.doc, cx.s, cx.app, cx.sel, cx.dpi);
	let text = doc.story(cx.kind);
	let z = cx.zoom;
	let fhandle = |fr: &FontRef, extra: u8| {
		if z != 0 {
			font_handle_zoomed(fr, extra, dpi, z as u16)
		} else {
			font_handle_at(fr, extra, dpi)
		}
	};
	// A page-unit position (relative to the first sheet's corner) as the coordinate the line is drawn at. A zoomed line is drawn in
	// device pixels, each position rounded down alone, so edges that meet in the layout meet on the screen.
	let px = |v: i32| if z != 0 { cx.ox + crate::view::dev(v, z) } else { v };
	let py = |v: i32| if z != 0 { cx.oy + crate::view::dev(v, z) } else { v };
	let base = y_top + l.ascent;
	if let Some((mut lab, n, first)) = label {
		if lab.first() == Some(&0x07) {
			lab[0] = 0x95;
		}
		let cf = text.cfmt_at(s, l.start).unwrap_or(0);
		let (fr, _, cfmt) = font_ref(doc, s, cf);
		let old = SelectObject(dc, fhandle(&fr, 0));
		settle_font(dc);
		SetBkMode(dc, TRANSPARENT);
		SetTextColor(dc, colour_of(app, s, &cfmt));
		TextOutA(dc, px(tx + first as i32), py(base), lab.as_ptr(), n as i32);
		SelectObject(dc, old);
	}
	// Runs of one format and selection state, split at tabs and objects.
	let mut run = [0u8; 200];
	// The layout's advance of each character of the run, which the drawing follows: a zoomed font is hinted to whole pixels and its own
	// widths drift from the layout's, and each advance given to the system is rounded alone, so a run drawn in one call ends away from
	// where the caret and the clicks think.
	let mut adv = [0i32; 200];
	let mut n = 0usize;
	let mut run_x = 0;
	let mut run_cf = 0u16;
	let mut run_sel = false;
	let flush = |n: &mut usize, run: &[u8; 200], adv: &[i32; 200], x: i32, cf: u16, selected: bool| {
		if *n == 0 {
			return;
		}
		span!(PText);
		let (fr, vpos, cfmt) = font_ref(doc, s, cf);
		let extra = u8::from(cfmt.flags & cflag::UNDERLINE != 0) | (u8::from(cfmt.flags & cflag::STRIKE != 0) << 1);
		let old = SelectObject(dc, fhandle(&fr, extra));
		settle_font(dc);
		let shift = match vpos {
			1 => -(l.ascent / 3),
			2 => l.ascent / 4,
			_ => 0,
		};
		if z != 0 {
			draw_zoomed_run(
				dc,
				cx,
				&fr,
				extra,
				(tx + x, y_top, base + shift),
				l,
				run.get(..*n).unwrap_or(&[]),
				adv,
				selected,
				colour_of(app, s, &cfmt),
			);
			SelectObject(dc, old);
			*n = 0;
			return;
		}
		if selected {
			SetBkMode(dc, OPAQUE);
			SetBkColor(dc, crate::scheme::select());
			SetTextColor(dc, crate::scheme::select_text());
		} else {
			SetBkMode(dc, TRANSPARENT);
			SetTextColor(dc, colour_of(app, s, &cfmt));
		}
		ExtTextOutA(
			dc,
			tx + x,
			base + shift,
			0,
			core::ptr::null(),
			run.as_ptr(),
			*n as u32,
			adv.as_ptr(),
		);
		SelectObject(dc, old);
		*n = 0;
	};
	let mut m = GdiMeasure {
		dc: cx.mdc,
		grid: false,
		dpi,
	};
	// The misspelt words in this line, and where the layout put the first and last of their characters.
	let mut marks = [(0u32, 0u32, i32::MAX, i32::MIN); 8];
	let mut nmarks = 0;
	if cx.wave > 0 {
		for (st, en) in app.spell_marks(s, l.start, l.start + l.len).take(marks.len()) {
			if let Some(m) = marks.get_mut(nmarks) {
				*m = (st, en, i32::MAX, i32::MIN);
				nmarks += 1;
			}
		}
	}
	quill_core::layout::walk_line(doc, s, &mut m, cx.kind, l, |p, show, x, w, leader, cf| {
		for m in marks.iter_mut().take(nmarks) {
			if p >= m.0 && p < m.1 {
				m.2 = m.2.min(x);
				m.3 = m.3.max(x + w);
			}
		}
		let selected = sel.is_some_and(|(lo, hi)| p >= lo && p < hi);
		// A character the system's font has no glyph for goes out as a box with its code point (W9X-125): the run before it first.
		let c = match show {
			Show::Byte(b) | Show::Composed(b) => b,
			Show::Invisible => return,
			Show::Glyph(ch) | Show::Placeholder(ch) => {
				flush(&mut n, &run, &adv, run_x, run_cf, run_sel);
				let (_, _, cfmt) = font_ref(doc, s, cf);
				let (left, right) = (px(tx + x), px(tx + x + w));
				let (top, bottom) = (py(y_top), py(y_top + l.ascent + l.descent));
				let (ink, paper) = if selected {
					(crate::scheme::select_text(), crate::scheme::select())
				} else {
					(colour_of(app, s, &cfmt), 0x00FF_FFFF)
				};
				if selected {
					fill(dc, left, top, right, bottom, paper);
				}
				draw_box(dc, &Boxed::new(ch, left, top, right - left, bottom - top), ink, paper);
				return;
			}
		};
		if c == 0x01 {
			flush(&mut n, &run, &adv, run_x, run_cf, run_sel);
			if let Some((pw, ph)) = quill_core::layout::picture_size(doc, s, text, p, dpi, dpi) {
				let idx = text.object_at(s, p).map_or(0, |v| v & 0xFFFF) as u16;
				// The picture's rectangle in the device's units: edges rounded alone when zoomed, so it fills the layout's box.
				let (left, top) = (px(tx + x), py(base - ph));
				let (dw, dh) = (px(tx + x + pw) - left, py(base) - top);
				match pics {
					Pics::Cache(cache) => draw_picture(dc, cache, app, s, idx, left, top, dw, dh),
					Pics::Banded(cache) => draw_picture_banded(dc, cache, doc, s, idx, left, top, dw, dh),
				}
				if matches!(pics, Pics::Cache(_)) && selected {
					let r = quill_app::picture_geom::Frame {
						left,
						top,
						right: left + dw,
						bottom: top + dh,
					};
					picture_marks(dc, &r, sel.is_some_and(|(lo, hi)| hi > lo + 1));
				}
				return;
			}
			if let Some(kind) = text.object_at(s, p).map(|v| v >> 16).filter(|k| (1..=5).contains(k)) {
				// A field shows its value where it will print (the body), and its name where it is edited (a header or footer).
				let mut buf = [0u8; 32];
				let n = match cx.fields {
					// The screen reads the clock when it draws the field; a printed page has the date and time it was started with.
					Some(_) if matches!(pics, Pics::Cache(_)) && (kind == 3 || kind == 5) => {
						crate::ui::clock_text(kind, &mut buf)
					}
					Some(total) => app.field_text(kind, cx.page, total, &mut buf),
					None => {
						let name: &[u8] = match kind {
							1 => b"[Page]",
							2 => b"[Pages]",
							3 => b"[Date]",
							5 => b"[Time]",
							_ => b"[File]",
						};
						buf.get_mut(..name.len()).unwrap_or(&mut []).copy_from_slice(name);
						name.len()
					}
				};
				if n > 0 {
					let (fr, _, cfmt) = font_ref(doc, s, cf);
					let old = SelectObject(dc, fhandle(&fr, 0));
					settle_font(dc);
					if selected {
						SetBkMode(dc, OPAQUE);
						SetBkColor(dc, crate::scheme::select());
						SetTextColor(dc, crate::scheme::select_text());
					} else {
						SetBkMode(dc, TRANSPARENT);
						SetTextColor(dc, colour_of(app, s, &cfmt));
					}
					TextOutA(dc, px(tx + x), py(base), buf.as_ptr(), n as i32);
					SelectObject(dc, old);
				}
				return;
			}
		}
		if c == 0x09 || c == 0x01 {
			flush(&mut n, &run, &adv, run_x, run_cf, run_sel);
			if c == 0x09 && w > 0 {
				let (fr, _, cfmt) = font_ref(doc, s, cf);
				let old = SelectObject(dc, fhandle(&fr, 0));
				settle_font(dc);
				let ch = [match leader {
					1 => b'.',
					2 => b'-',
					3 => b'_',
					_ => b' ',
				}];
				if selected {
					SetBkMode(dc, OPAQUE);
					SetBkColor(dc, crate::scheme::select());
				} else {
					SetBkMode(dc, TRANSPARENT);
				}
				SetTextColor(dc, colour_of(app, s, &cfmt));
				// The tab's span in the device's units: its own pixels when zoomed.
				let (left, right) = (px(tx + x), px(tx + x + w));
				if leader != 0 {
					let mut dx = 0;
					let mut cw = [0i32; 1];
					GetCharWidthA(dc, u32::from(ch[0]), u32::from(ch[0]), cw.as_mut_ptr());
					let step = cw[0].max(1);
					while dx + step <= right - left {
						TextOutA(dc, left + dx, py(base), ch.as_ptr(), 1);
						dx += step;
					}
				} else if selected {
					let r = Rect {
						left,
						top: py(y_top),
						right,
						bottom: py(y_top + l.ascent + l.descent),
					};
					let b = CreateSolidBrush(crate::scheme::select());
					FillRect(dc, &r, b);
					DeleteObject(b);
				}
				SelectObject(dc, old);
			}
			return;
		}
		if n > 0 && (cf != run_cf || selected != run_sel || n == run.len()) {
			flush(&mut n, &run, &adv, run_x, run_cf, run_sel);
		}
		if n == 0 {
			run_x = x;
			run_cf = cf;
			run_sel = selected;
		}
		if let Some(slot) = run.get_mut(n) {
			*slot = c;
			if let Some(a) = adv.get_mut(n) {
				*a = w;
			}
			n += 1;
		}
	});
	flush(&mut n, &run, &adv, run_x, run_cf, run_sel);
	// The wave goes in after the text, from the layout's own positions, so it is under the glyphs the caret and the clicks agree with.
	span!(PWave);
	for m in marks.iter().take(nmarks) {
		if m.3 > m.2 {
			let unit = if z != 0 {
				crate::view::dev(cx.wave, z).max(1)
			} else {
				cx.wave
			};
			let room = if z != 0 {
				crate::view::dev(l.descent, z) - 1
			} else {
				l.descent - 1
			};
			wavy_underline(dc, px(tx + m.2), px(tx + m.3), py(base) + 1, unit, room.max(1));
		}
	}
}

/// Draws a red zig-zag from `x0` to `x1` with its top at `y`: points `unit` apart across and at most `unit` down (and `room` at the
/// most), joined with `LineTo`.
///
/// # Safety
/// `dc` must be a valid device context.
unsafe fn wavy_underline(dc: Handle, x0: i32, x1: i32, y: i32, unit: i32, room: i32) {
	let pen = CreatePen(0, 1, 0x0000_00FF);
	let old = SelectObject(dc, pen);
	let depth = unit.min(room).max(1);
	let mut x = x0;
	let mut low = false;
	MoveToEx(dc, x, y, null_mut());
	while x < x1 {
		x = (x + unit).min(x1);
		low = !low;
		LineTo(dc, x, y + if low { depth } else { 0 });
	}
	SelectObject(dc, old);
	DeleteObject(pen);
}

/// The number of sheets of paper the body takes on the screen.
pub fn body_pages(app: &App<GdiMeasure>, s: &HeapStore) -> u32 {
	app.page_total(s).max(1)
}

/// The selection's navy, as a COLORREF (0x00BBGGRR).
const NAVY: u32 = 0x0080_0000;

/// The selected picture's frame and eight handles in black, or, for a picture inside a larger selection, a navy border two pixels wide
/// inside its edge. `r` is the picture's rectangle in device pixels, so the frame is a pixel wide and a handle is
/// `quill_app::picture_geom::HANDLE` pixels whatever the zoom is.
unsafe fn picture_marks(dc: Handle, r: &quill_app::picture_geom::Frame, within: bool) {
	let px = 1;
	if within {
		for k in 0..2 {
			let q = r.grow(-k * px);
			fill(dc, q.left, q.top, q.right, q.top + px, NAVY);
			fill(dc, q.left, q.bottom - px, q.right, q.bottom, NAVY);
			fill(dc, q.left, q.top, q.left + px, q.bottom, NAVY);
			fill(dc, q.right - px, q.top, q.right, q.bottom, NAVY);
		}
		return;
	}
	let o = r.grow(px);
	fill(dc, o.left, o.top, o.right, o.top + px, 0);
	fill(dc, o.left, o.bottom - px, o.right, o.bottom, 0);
	fill(dc, o.left, o.top, o.left + px, o.bottom, 0);
	fill(dc, o.right - px, o.top, o.right, o.bottom, 0);
	let size = quill_app::picture_geom::HANDLE;
	for b in quill_app::picture_geom::handles(&r.grow(px - 1), size) {
		fill(dc, b.left, b.top, b.right, b.bottom, 0);
	}
}

/// Fills a device rectangle with a colour.
pub(crate) unsafe fn fill(dc: Handle, left: i32, top: i32, right: i32, bottom: i32, colour: u32) {
	let r = Rect {
		left,
		top,
		right,
		bottom,
	};
	let b = CreateSolidBrush(colour);
	FillRect(dc, &r, b);
	DeleteObject(b);
}

/// The colour halfway between two (`0x00BBGGRR`) colours.
fn half(ink: u32, paper: u32) -> u32 {
	let mid = |shift: u32| (((ink >> shift & 0xFF) + (paper >> shift & 0xFF)) / 2) << shift;
	mid(0) | mid(8) | mid(16)
}

/// Draws a placeholder's box: its frame at half intensity and the digits of its code point in `ink` (CORE-213).
unsafe fn draw_box(dc: Handle, b: &Boxed, ink: u32, paper: u32) {
	let [left, top, right, bottom] = b.outer;
	let frame = half(ink, paper);
	fill(dc, left, top, right, top + 1, frame);
	fill(dc, left, bottom - 1, right, bottom, frame);
	fill(dc, left, top, left + 1, bottom, frame);
	fill(dc, right - 1, top, right, bottom, frame);
	b.digit_rects(|x0, y0, x1, y1| fill(dc, x0, y0, x1, y1, ink));
}

/// Draws one sheet of paper in device pixels: a black edge, a shadow below and to the right, and the white page.
unsafe fn paper_sheet(dc: Handle, left: i32, top: i32, w: i32, h: i32) {
	fill(dc, left + 3, top + 3, left + w + 3, top + h + 3, 0x0040_4040);
	fill(dc, left - 1, top - 1, left + w + 1, top + h + 1, 0);
	fill(dc, left, top, left + w, top + h, 0x00FF_FFFF);
}

/// Paints the page view into the client rectangle `area`, scrolled `hscroll` pixels sideways and `vpos` page units down, at `pct`
/// percent. Only the lines that reach into `damage` (in the device's pixels) are drawn; the rest of the page is already in the picture. `mdc` is a device context with no mapping set, which character widths are asked of: under the zoom's mapping a font's widths
/// come back in scaled, hinted units and no longer agree with the layout. `caret` is the caret's on phase: false while it blinks off. Returns how many lines a screenful holds and how many sheets the document takes.
///
/// # Safety
/// `dc` must be a valid device context.
pub unsafe fn paint_page(
	dc: Handle,
	area: Rect,
	hscroll: i32,
	vpos: i32,
	pct: i32,
	damage: Rect,
	app: &App<GdiMeasure>,
	s: &HeapStore,
	mdc: Handle,
	cache: &mut PicCache,
	caret: bool,
) -> (usize, u32) {
	use crate::view::{dev, log, page_x0, paper, rel, stride};
	span!(PPage);
	// Nothing of the page may spill over the toolbar and ruler above it.
	let saved = SaveDC(dc);
	IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
	let page = &app.doc().page;
	let (page_w, page_h) = paper(app);
	let stride = stride(app);
	let margin_l = to_units(page.margin_l, 96);
	let margin_t = to_units(page.margin_t, 96);
	let client_w = area.right - area.left;
	let x0 = area.left + page_x0(client_w, dev(page_w, pct), hscroll);
	#[cfg(feature = "bench")]
	let fills = crate::bench::span(crate::bench::P::PFills);
	fill(dc, area.left, area.top, area.right, area.bottom, crate::scheme::desk());
	let pages = body_pages(app, s);
	let view_h = log(area.bottom - area.top, pct);
	for p in 0..pages as i32 {
		let top = rel(p * stride, vpos);
		if top > view_h + 4 {
			break;
		}
		if top + page_h + 4 < 0 {
			continue;
		}
		let (l, t) = (x0, area.top + dev(top, pct));
		paper_sheet(dc, l, t, dev(page_w, pct), dev(top + page_h, pct) - dev(top, pct));
	}
	#[cfg(feature = "bench")]
	drop(fills);

	// At 100 % text and the caret are drawn in page units, relative to the first sheet's corner. At any other zoom there is no mapping
	// mode: every position is worked out in device pixels from the page unit it has in the layout, and the font is made at the zoomed
	// height, so the system never has to scale a glyph (how it would is not the same on every system).
	let zoomed = pct != 100;
	SetMapMode(dc, 1);
	SetViewportOrgEx(dc, if zoomed { 0 } else { x0 }, if zoomed { 0 } else { area.top }, null_mut());
	let tx = margin_l;
	SetTextAlign(dc, TA_BASELINE);
	let sel = app.selection();
	let mut counters: ListCounters = [[0; 9]; 4];
	let doc = app.doc();
	let fields = (app.story_view() == 0).then_some(pages);
	let mut line_h = 16;
	let cum = |l: &quill_core::layout::Line| (l.page as i32 - 1) * stride + margin_t + l.y;
	// Only the lines from the first page on the screen to the bottom of the window are laid out.
	let first_page = (vpos.max(0) / stride.max(1)) as u32 + 1;
	// The foot of the line before (in page units), and where the manual page breaks that show put their marks.
	let mut foot: Option<i32> = None;
	let mut marks: Vec<i32> = Vec::new();
	app.for_each_line_from_page(s, first_page, |_, l| {
		let label = line_label(app, s, l, &mut counters, 96);
		let y_top = rel(cum(l), vpos);
		let h = (l.ascent + l.descent).max(1);
		if let Some(above) = foot.filter(|_| app.is_manual_break(s, l)) {
			marks.push(above);
		}
		foot = Some(y_top + h);
		if y_top > view_h + 4 {
			return false;
		}
		if y_top + h < -4 {
			return true;
		}
		line_h = h.max(8);
		// A line wholly outside the damaged rectangle is left as it is: its text, with its wave, is already in the picture, and drawing
		// it again would cost a character at a time for nothing.
		let (top_px, bottom_px) = (area.top + dev(y_top, pct), area.top + dev(y_top + h, pct));
		if bottom_px + 4 < damage.top || top_px - 4 > damage.bottom {
			return true;
		}
		draw_line(
			dc,
			&LineCtx {
				doc,
				s,
				app,
				kind: StoryKind::Body,
				dpi: 96,
				sel,
				mdc,
				page: l.page,
				fields,
				zoom: if zoomed { pct } else { 0 },
				ox: x0,
				oy: area.top,
				wave: if app.spell_live() { (200 / pct.max(1)).clamp(2, 8) } else { 0 },
			},
			&mut Pics::Cache(cache),
			l,
			label,
			tx,
			y_top,
		);
		true
	});

	// The marks of the manual page breaks, in device pixels over the sheets.
	if !marks.is_empty() {
		SetViewportOrgEx(dc, 0, 0, null_mut());
		for foot in marks {
			page_break_marker(
				dc,
				x0 + dev(tx, pct),
				dev(to_units(page.text_w(), 96), pct),
				area.top + dev(foot, pct) + 3,
			);
		}
		SetViewportOrgEx(dc, if zoomed { 0 } else { x0 }, if zoomed { 0 } else { area.top }, null_mut());
	}

	// The caret.
	span!(PCaret);
	if caret && app.editing() {
		if let Some((_, l, x)) = app.caret_xy(s) {
			let y = rel(cum(&l), vpos);
			let pen = CreatePen(0, 2, 0);
			let old = SelectObject(dc, pen);
			let (cx0, cy0, cy1) = if zoomed {
				(
					x0 + dev(tx + x, pct),
					area.top + dev(y, pct),
					area.top + dev(y + l.ascent + l.descent, pct),
				)
			} else {
				(tx + x, y, y + l.ascent + l.descent)
			};
			MoveToEx(dc, cx0, cy0, null_mut());
			LineTo(dc, cx0, cy1);
			SelectObject(dc, old);
			DeleteObject(pen);
		}
	}
	RestoreDC(dc, saved);
	((view_h / line_h.max(1)).max(1) as usize, pages)
}

/// The mark of a manual page break in the editing view: a dotted line across the text's width (`left`, `width`), a little below the
/// last line of the page before it (at `y`), with the words `Page break` in its middle on an opaque background that cuts the dots.
/// Device pixels.
///
/// # Safety
/// `dc` must be a valid device context.
unsafe fn page_break_marker(dc: Handle, left: i32, width: i32, y: i32) {
	const GREY: u32 = 0x0080_8080;
	const DOTTED: i32 = 2;
	const DEFAULT_GUI_FONT: i32 = 17;
	const TA_CENTER: u32 = 6;
	let words = b" Page break ";
	let pen = CreatePen(DOTTED, 1, GREY);
	let old_pen = SelectObject(dc, pen);
	let old_mode = SetBkMode(dc, OPAQUE);
	MoveToEx(dc, left, y, null_mut());
	LineTo(dc, left + width, y);
	SelectObject(dc, old_pen);
	DeleteObject(pen);
	let old_font = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
	let old_align = SetTextAlign(dc, TA_CENTER);
	let old_colour = SetTextColor(dc, GREY);
	TextOutA(dc, left + width / 2, y - 7, words.as_ptr(), words.len() as i32);
	SetTextColor(dc, old_colour);
	SetTextAlign(dc, old_align);
	SelectObject(dc, old_font);
	SetBkMode(dc, old_mode);
}

/// The laid-out body of a document for one device, and where on that device the page's top left corner is.
struct PageLayout<'a> {
	lines: &'a [quill_core::layout::Line],
	labels: &'a [Option<([u8; 16], usize, usize)>],
	pages: u32,
	dpi: u16,
	/// The unprintable margin to subtract (the printer's physical offset).
	offx: i32,
	offy: i32,
	/// A device context to ask for widths.
	mdc: Handle,
	/// The zoom in percent when the sheet is drawn in device pixels (the zoomed preview), or 0 for the units of the device context
	/// (actual size and the printer).
	zoom: i32,
}

/// Draws page `p`: the header, the footer and the body lines of the page, with the paper's top left at (`ox`, `oy`): in the units of `dc`
/// when `pl.zoom` is 0, or in device pixels when the sheet is zoomed, where every position is worked out in pixels from its page unit.
///
/// # Safety
/// `dc` must be a valid device context.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_page(
	dc: Handle,
	app: &App<GdiMeasure>,
	s: &HeapStore,
	pl: &mut PageLayout<'_>,
	p: u32,
	ox: i32,
	oy: i32,
	cache: &mut PicCache,
) {
	let doc = app.doc();
	let (dpi, pages) = (pl.dpi, pl.pages);
	let setup = doc.page;
	let u = |tw: i32| to_units(tw, dpi);
	let paper_h = u(setup.paper_h);
	let (unit_ox, unit_oy) = if pl.zoom != 0 { (0, 0) } else { (ox, oy) };
	let tx = unit_ox + u(setup.margin_l) - pl.offx;
	let first = p == 1 && setup.flags & 1 != 0;
	let mut m = GdiMeasure {
		dc: pl.mdc,
		grid: false,
		dpi,
	};
	for (kind, from_bottom, dist) in [
		(
			if first { StoryKind::FirstHeader } else { StoryKind::Header },
			false,
			setup.header_dist,
		),
		(
			if first { StoryKind::FirstFooter } else { StoryKind::Footer },
			true,
			setup.footer_dist,
		),
	] {
		if doc.story(kind).is_empty() {
			continue;
		}
		let mut hl: Vec<quill_core::layout::Line> = Vec::new();
		quill_core::layout::layout_story(doc, s, &mut m, kind, |l| {
			if l.page == 1 {
				hl.push(*l);
			}
		});
		let height = hl.last().map_or(0, |l| l.y + l.ascent + l.descent);
		let top = if from_bottom { paper_h - u(dist) - height } else { u(dist) };
		let mut c: ListCounters = [[0; 9]; 4];
		for l in &hl {
			let cx = LineCtx {
				doc,
				s,
				app,
				kind,
				dpi,
				sel: None,
				mdc: pl.mdc,
				page: p,
				fields: Some(pages),
				zoom: pl.zoom,
				ox,
				oy,
				wave: 0,
			};
			let label = line_label(app, s, l, &mut c, dpi);
			draw_line(dc, &cx, &mut Pics::Banded(cache), l, label, tx, unit_oy + top + l.y - pl.offy);
		}
	}
	for (l, label) in pl.lines.iter().zip(pl.labels.iter()) {
		if l.page != p {
			continue;
		}
		let cx = LineCtx {
			doc,
			s,
			app,
			kind: StoryKind::Body,
			dpi,
			sel: None,
			mdc: pl.mdc,
			page: p,
			fields: Some(pages),
			zoom: pl.zoom,
			ox,
			oy,
			wave: 0,
		};
		draw_line(
			dc,
			&cx,
			&mut Pics::Banded(cache),
			l,
			*label,
			tx,
			unit_oy + u(setup.margin_t) + l.y - pl.offy,
		);
	}
}

/// The number of pages and the laid-out body at 96 dpi, for the preview.
pub fn preview_pages(
	app: &App<GdiMeasure>,
	s: &HeapStore,
	dc: Handle,
) -> (Vec<quill_core::layout::Line>, Vec<Option<([u8; 16], usize, usize)>>, u32) {
	let mut m = GdiMeasure {
		dc,
		grid: false,
		dpi: 96,
	};
	let mut lines: Vec<quill_core::layout::Line> = Vec::new();
	quill_core::layout::layout_story(app.doc(), s, &mut m, StoryKind::Body, |l| lines.push(*l));
	let mut counters: ListCounters = [[0; 9]; 4];
	let labels = lines.iter().map(|l| line_label(app, s, l, &mut counters, 96)).collect();
	let pages = lines.iter().map(|l| l.page).max().unwrap_or(1);
	(lines, labels, pages)
}

/// How the print preview is showing: the first page, one or two across, fitted to the window or at actual size, and the scroll
/// positions that matter at actual size.
#[derive(Copy, Clone)]
pub struct PreviewView {
	pub first: u32,
	pub two: bool,
	pub actual: bool,
	pub hscroll: i32,
	pub vscroll: i32,
}

/// What painting the preview worked out: the page count, and the size of everything it shows in pixels (for the scroll bars).
#[derive(Copy, Clone)]
pub struct PreviewSize {
	pub pages: u32,
	pub w: i32,
	pub h: i32,
}

/// The percentage the preview draws at for an area `aw` by `ah` pixels, and the size in pixels of the sheets at that scale.
pub fn preview_scale(app: &App<GdiMeasure>, aw: i32, ah: i32, two: bool, actual: bool) -> (i32, i32, i32) {
	let setup = app.doc().page;
	let (pw, ph) = (to_units(setup.paper_w, 96), to_units(setup.paper_h, 96));
	let n = if two { 2 } else { 1 };
	let pct = if actual {
		100
	} else {
		((aw - 16 * (n + 1)) * 100 / (pw * n))
			.min((ah - 32) * 100 / ph)
			.clamp(10, 200)
	};
	(pct, pw * pct / 100, ph * pct / 100)
}

/// Paints the print preview into `area`: one sheet, or two side by side, from `v.first`.
///
/// # Safety
/// `dc` must be a valid device context.
pub unsafe fn paint_preview(
	dc: Handle,
	area: Rect,
	app: &App<GdiMeasure>,
	s: &HeapStore,
	mdc: Handle,
	v: &PreviewView,
	cache: &mut PicCache,
) -> PreviewSize {
	let saved = SaveDC(dc);
	IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
	fill(dc, area.left, area.top, area.right, area.bottom, crate::scheme::desk());
	let (lines, labels, pages) = preview_pages(app, s, mdc);
	let n = if v.two { 2 } else { 1 };
	let (aw, ah) = (area.right - area.left, area.bottom - area.top);
	let (pct, pwd, phd) = preview_scale(app, aw, ah, v.two, v.actual);
	let content_w = 16 + n * pwd + (n - 1) * 16 + 16;
	let content_h = phd + 32;
	let first = v.first.clamp(1, pages);
	let left = if content_w <= aw {
		area.left + (aw - content_w) / 2 + 16
	} else {
		area.left + 16 - v.hscroll
	};
	let top = if content_h <= ah {
		area.top + (ah - phd) / 2
	} else {
		area.top + 16 - v.vscroll
	};
	let mut pl = PageLayout {
		lines: &lines,
		labels: &labels,
		pages,
		dpi: 96,
		offx: 0,
		offy: 0,
		mdc,
		zoom: if pct == 100 { 0 } else { pct },
	};
	for k in 0..n {
		let p = first + k as u32;
		if p > pages {
			break;
		}
		let l = left + k * (pwd + 16);
		paper_sheet(dc, l, top, pwd, phd);
		// The sheet's text, with the paper's corner at (`l`, `top`): in device pixels at any scale but actual size.
		SetTextAlign(dc, TA_BASELINE);
		draw_page(dc, app, s, &mut pl, p, l, top, cache);
	}
	RestoreDC(dc, saved);
	PreviewSize {
		pages,
		w: content_w,
		h: content_h,
	}
}

/// Prints pages `from` to `to` (1-based, inclusive) of the document on the printer `pdc`, laid out for that printer. `output` names a
/// file the job goes to instead of the printer's port. Returns false when the job could not start.
///
/// # Safety
/// `pdc` must be a printer device context.
pub unsafe fn print_document(
	pdc: Handle,
	app: &App<GdiMeasure>,
	s: &HeapStore,
	title: &[u8],
	output: Option<&[u8]>,
	from: u32,
	to: u32,
) -> bool {
	const LOGPIXELSX: i32 = 88;
	const LOGPIXELSY: i32 = 90;
	const PHYSICALOFFSETX: i32 = 112;
	const PHYSICALOFFSETY: i32 = 113;
	let doc = app.doc();
	let dpi = GetDeviceCaps(pdc, LOGPIXELSY)
		.max(GetDeviceCaps(pdc, LOGPIXELSX))
		.clamp(72, 1200) as u16;
	let (offx, offy) = (GetDeviceCaps(pdc, PHYSICALOFFSETX), GetDeviceCaps(pdc, PHYSICALOFFSETY));
	let mut m = GdiMeasure {
		dc: pdc,
		grid: false,
		dpi,
	};
	let mut lines: Vec<quill_core::layout::Line> = Vec::new();
	quill_core::layout::layout_story(doc, s, &mut m, StoryKind::Body, |l| lines.push(*l));
	let pages = lines.iter().map(|l| l.page).max().unwrap_or(1);
	// List labels count through the whole document, so they are worked out once, in order.
	let mut counters: ListCounters = [[0; 9]; 4];
	let labels: Vec<Option<([u8; 16], usize, usize)>> = lines.iter().map(|l| line_label(app, s, l, &mut counters, dpi)).collect();
	let mut name = title.to_vec();
	name.push(0);
	let mut out = output.map(<[u8]>::to_vec);
	if let Some(o) = out.as_mut() {
		o.push(0);
	}
	let info = DocInfoA {
		size: 20,
		doc_name: name.as_ptr(),
		output: out.as_ref().map_or(core::ptr::null(), |o| o.as_ptr()),
		datatype: core::ptr::null(),
		kind: 0,
	};
	if StartDocA(pdc, &info) <= 0 {
		return false;
	}
	let mut cache = PicCache::new();
	SetTextAlign(pdc, TA_BASELINE);
	let mut layout = PageLayout {
		lines: &lines,
		labels: &labels,
		pages,
		dpi,
		offx,
		offy,
		mdc: pdc,
		zoom: 0,
	};
	for p in from.max(1)..=to.min(pages) {
		StartPage(pdc);
		draw_page(pdc, app, s, &mut layout, p, 0, 0, &mut cache);
		EndPage(pdc);
	}
	EndDoc(pdc);
	true
}

/// The number of pages of the body at the printer's resolution `dpi`.
pub fn page_count(app: &App<GdiMeasure>, s: &HeapStore, dc: Handle, dpi: u16) -> u32 {
	let mut m = GdiMeasure { dc, grid: false, dpi };
	quill_core::layout::layout_story(app.doc(), s, &mut m, StoryKind::Body, |_| {}).max(1)
}
