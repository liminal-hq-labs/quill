// The Windows 3.1 page: the Measure that asks GDI for font metrics, and the painter that draws the laid-out document with real fonts.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The same drawing as the Win32 build's `gdi.rs`, with the Win16 calls: every handle is a 16-bit word, rectangles and points are
// 16-bit, and fonts come from `CreateFontIndirect` with a 50-byte LOGFONT. Bitmaps are drawn by `picture.rs`; a picture it does not
// draw (PNG) shows as a grey box the size it prints.
use quill_app::picture_geom::{Frame, HANDLE, handles};
use quill_app::{App, ListCounters, line_label};
use quill_chrome::view::{self, PageGeom};
use quill_core::doc::{CFmt, StoryKind, cflag};
use quill_core::layout::{FontMetrics, FontRef, GLYPHS, Line, Measure, font_ref};
use quill_core::placeholder::Boxed;
use quill_core::repertoire::{Level, Show};
use w16::*;

use crate::store::FarStore;

/// The measure: the screen at 96 dots per inch, or (for the golden-frame runs, `/PLAY`) the DOS text grid.
#[derive(Copy, Clone)]
pub struct Gdi16 {
	/// A memory device context compatible with the screen, kept for the life of the program, to ask for metrics.
	pub dc: u32,
	/// Measure like the DOS text screen instead (one column per character, 10 by 6 units per inch).
	pub grid: bool,
}

pub type QApp = App<Gdi16>;

/// A rectangle as Windows 3.1 lays it out.
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Rect16 {
	pub left: i16,
	pub top: i16,
	pub right: i16,
	pub bottom: i16,
}

impl Rect16 {
	pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
		Rect16 {
			left: clamp16(left),
			top: clamp16(top),
			right: clamp16(right),
			bottom: clamp16(bottom),
		}
	}
}

/// A coordinate as a 16-bit value, kept inside what GDI takes.
pub fn clamp16(v: i32) -> i16 {
	v.clamp(-16000, 16000) as i16
}

/// A near pointer as the 32-bit value the import stubs take.
pub fn np<T>(p: *const T) -> u32 {
	p as u32
}

/// A near pointer as a far pointer into the data segment, for calls that take an `l` (and SendMessage's lParam).
pub fn fp<T>(p: *const T) -> u32 {
	far(data_selector(), p as u32)
}

/// Reads a WIN.INI string. `section`, `key` and `default` are `cs!` literals; `key` of `None` lists every key in the section, each
/// followed by a NUL. GetProfileString's key is an `l` slot (a far pointer, so that 0 can mean NULL), which is why the key is made
/// far here and the rest stay near. Returns the number of bytes written, not counting the final NUL.
#[inline(never)]
pub fn profile_string(section: u32, key: Option<u32>, default: u32, buf: &mut [u8]) -> usize {
	let key = key.map_or(0, |k| far(data_selector(), k));
	let room = buf.len().saturating_sub(1) as u32;
	unsafe { GetProfileString(section, key, default, np(buf.as_mut_ptr()), room) as usize }
}

pub const TRANSPARENT: u32 = 1;
pub const OPAQUE: u32 = 2;
pub const TA_BASELINE: u32 = 24;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const FACE: u32 = 0x00C0_C0C0;
pub const WHITE: u32 = 0x00FF_FFFF;
pub const SHADOW: u32 = 0x0080_8080;
pub const BLACK: u32 = 0;
pub const SELECTED_BG: u32 = 0x0080_0000;

/// The brushes of the five colours the chrome and the page are drawn in (black, white, the desk's grey, the face grey and the
/// selection), made on first use and kept for the life of the program: a fill is one `FillRect` where it was a brush made, used and
/// deleted. Any other colour (a document's colour, the toolbar's colour swatch) still makes its own.
static mut BRUSHES: [u16; 5] = [0; 5];

fn brush_slot(colour: u32) -> Option<usize> {
	match colour {
		BLACK => Some(0),
		WHITE => Some(1),
		SHADOW => Some(2),
		FACE => Some(3),
		SELECTED_BG => Some(4),
		_ => None,
	}
}

/// Fills a rectangle with one solid colour.
pub fn fill(dc: u32, x: i32, y: i32, w: i32, h: i32, colour: u32) {
	if w <= 0 || h <= 0 {
		return;
	}
	let r = Rect16::new(x, y, x + w, y + h);
	#[cfg(feature = "bench")]
	crate::bench::filled(w, h);
	unsafe {
		if let Some(i) = brush_slot(colour) {
			let kept = &mut (*core::ptr::addr_of_mut!(BRUSHES))[i];
			if *kept == 0 {
				*kept = CreateSolidBrush(colour) as u16;
			}
			FillRect(dc, np(&r), u32::from(*kept));
			return;
		}
		let b = CreateSolidBrush(colour);
		FillRect(dc, np(&r), b);
		DeleteObject(b);
	}
}

/// Fills the part of a rectangle that is inside `clip` (nothing when none is).
fn fill_in(dc: u32, clip: &Rect16, x: i32, y: i32, w: i32, h: i32, colour: u32) {
	let (x0, y0) = (x.max(i32::from(clip.left)), y.max(i32::from(clip.top)));
	let (x1, y1) = (
		(x + w).min(i32::from(clip.right)),
		(y + h).min(i32::from(clip.bottom)),
	);
	fill(dc, x0, y0, x1 - x0, y1 - y0, colour);
}

/// The 50-byte LOGFONT of Windows 3.1.
#[repr(C)]
struct LogFont {
	height: i16,
	width: i16,
	escapement: i16,
	orientation: i16,
	weight: i16,
	italic: u8,
	underline: u8,
	strike: u8,
	charset: u8,
	out_precision: u8,
	clip_precision: u8,
	quality: u8,
	pitch_family: u8,
	face: [u8; 32],
}

/// Makes a font: `height` in pixels (negative for the character height), the face, bold, italic, underline and strikeout, and the
/// pitch and family byte.
pub fn make_font(
	height: i32,
	face: &[u8],
	bold: bool,
	italic: bool,
	extra: u8,
	pitch_family: u8,
) -> u32 {
	let mut lf = LogFont {
		height: clamp16(height),
		width: 0,
		escapement: 0,
		orientation: 0,
		weight: if bold { 700 } else { 400 },
		italic: u8::from(italic),
		underline: extra & 1,
		strike: u8::from(extra & 2 != 0),
		charset: 0,
		out_precision: 0,
		clip_precision: 0,
		quality: 0,
		pitch_family,
		face: [0; 32],
	};
	for (d, s) in lf.face.iter_mut().zip(face.iter().take(31)) {
		*d = *s;
	}
	unsafe { CreateFontIndirect(np(&lf)) }
}

/// The fonts made lately, keyed by the font, the underline and strikeout bits and the zoom: a small ring, so a page of a few faces makes
/// each once.
static mut FONTS: [(Option<(FontRef, u8, u8)>, u32); 10] = [(None, 0); 10];
static mut NEXT_FONT: usize = 0;

/// The font handle already held for `fr`, `extra` and `pct`, if any.
fn font_cached(fr: &FontRef, extra: u8, pct: u8) -> Option<u32> {
	unsafe {
		(*core::ptr::addr_of!(FONTS)).iter().find_map(|(k, h)| {
			k.filter(|(f, e, z)| f == fr && *e == extra && *z == pct)
				.map(|_| *h)
		})
	}
}

/// The GDI font for `fr` at 96 dots per inch with the extra underline (1) and strikeout (2) bits: what the layout measures.
pub fn font_handle(fr: &FontRef, extra: u8) -> u32 {
	font_handle_at(fr, extra, 100)
}

/// The same drawn at `pct` percent of that size (the zoomed page's fonts). The layout never uses one: widths come from the 100 percent
/// font, and a zoomed page puts each character where the layout says.
pub fn font_handle_at(fr: &FontRef, extra: u8, pct: u8) -> u32 {
	if let Some(h) = font_cached(fr, extra, pct) {
		return h;
	}
	unsafe {
		let cache = &mut *core::ptr::addr_of_mut!(FONTS);
		let mut cell = (i32::from(fr.size) * 96 * i32::from(pct) + 7200) / 14400;
		// At 50 percent and below the system's hinted glyphs are wider than the layout's, so a word has to be squeezed until its
		// letters run into each other; a font one pixel smaller keeps them apart.
		if pct <= 50 && cell >= 6 {
			cell -= 1;
		}
		let height = -cell.max(2);
		let pitch_family = match fr.family {
			1 => 0x10 | 2,
			2 => 0x20 | 2,
			3 => 0x30 | 1,
			_ => 0,
		};
		let face = fr.face.get(..usize::from(fr.face_len)).unwrap_or(&[]);
		let h = make_font(
			height,
			face,
			fr.flags & cflag::BOLD != 0,
			fr.flags & cflag::ITALIC != 0,
			extra,
			pitch_family,
		);
		let slot = NEXT_FONT % cache.len();
		NEXT_FONT += 1;
		if let Some((old, handle)) = cache.get_mut(slot) {
			if old.is_some() && *handle != 0 {
				DeleteObject(*handle);
			}
			*old = Some((*fr, extra, pct));
			*handle = h;
		}
		h
	}
}

/// The widths and metrics of the screen's fonts, in a block of far memory of eight entries (the plan's 4 KB): one `GetCharWidth` and one
/// `GetTextMetrics` per font for the life of the program, where every layout walk and every drawn line used to ask again. The only near
/// data is the block's far pointer (0 until the first use, `u32::MAX` when Windows would not give the block) and the entry to replace
/// next. Only the screen measure uses it: the printer's DC measures a printer's fonts and keeps asking.
static mut MEASURES: u32 = 0;
static mut MEASURE_NEXT: u8 = 0;
const MEASURE_SLOTS: u32 = 8;
const MEASURE_STRIDE: u32 = 512;
/// An entry: the font's 37 key bytes, a flags byte (1 widths are set, 2 metrics are set), the three metrics as words, the 224 widths.
const KEY_LEN: usize = 37;
const FLAGS_AT: u32 = 37;
const METRICS_AT: u32 = 38;
const WIDTHS_AT: u32 = 64;

fn key_bytes(f: &FontRef) -> [u8; KEY_LEN] {
	let mut k = [0u8; KEY_LEN];
	k[..31].copy_from_slice(&f.face);
	k[31] = f.face_len;
	k[32] = f.family;
	k[33..35].copy_from_slice(&f.size.to_le_bytes());
	k[35..37].copy_from_slice(&f.flags.to_le_bytes());
	k
}

/// The far block, made on first use; `None` when Windows would not give it.
fn measures() -> Option<u32> {
	unsafe {
		if MEASURES == 0 {
			MEASURES = u32::MAX;
			if let Some(b) = crate::far::FarBlock::alloc(MEASURE_SLOTS * MEASURE_STRIDE, true) {
				MEASURES = b.ptr_at(0);
				// Held for the life of the program, so the block is never freed.
				core::mem::forget(b);
			}
		}
		(MEASURES != u32::MAX).then_some(MEASURES)
	}
}

/// The far address of the entry for `font`, made (and given the oldest slot) when it is not there yet.
fn measure_entry(base: u32, font: &FontRef) -> u32 {
	let key = key_bytes(font);
	let at = |i: u32| base + i * MEASURE_STRIDE;
	let mut got = [0u8; KEY_LEN + 1];
	for i in 0..MEASURE_SLOTS {
		unsafe { far_read(at(i), got.as_mut_ptr(), KEY_LEN + 1) };
		if got[KEY_LEN] != 0 && got[..KEY_LEN] == key {
			return at(i);
		}
	}
	let e = unsafe {
		let n = MEASURE_NEXT;
		MEASURE_NEXT = (n + 1) % MEASURE_SLOTS as u8;
		at(u32::from(n))
	};
	got[..KEY_LEN].copy_from_slice(&key);
	got[KEY_LEN] = 0;
	unsafe { far_write(e, got.as_ptr(), KEY_LEN + 1) };
	e
}

/// Sets bit `bit` of the entry's flags.
fn measure_flag(e: u32, bit: u8) {
	let mut f = 0u8;
	unsafe {
		far_read(e + FLAGS_AT, &mut f, 1);
		f |= bit;
		far_write(e + FLAGS_AT, &f, 1);
	}
}

/// The advance of the leader character `ch` in `fr`: from the screen widths kept in far memory when they are there, else asked of
/// `dc` (the same device, so the same widths). At least 1.
fn leader_width(fr: &FontRef, dc: u32, ch: u8) -> i32 {
	if let Some(base) = measures() {
		let e = measure_entry(base, fr);
		let mut f = 0u8;
		unsafe { far_read(e + FLAGS_AT, &mut f, 1) };
		if f & 1 != 0 {
			let mut w = [0u8; 2];
			unsafe { far_read(e + WIDTHS_AT + u32::from(ch - 32) * 2, w.as_mut_ptr(), 2) };
			return i32::from(u16::from_le_bytes(w)).max(1);
		}
	}
	let mut cw = [0i16; 1];
	unsafe { GetCharWidth(dc, u32::from(ch), u32::from(ch), np(cw.as_mut_ptr())) };
	i32::from(cw[0]).max(1)
}

impl Measure for Gdi16 {
	fn resolution(&self) -> (u16, u16) {
		if self.grid {
			(10, 6)
		} else {
			(view::DPI, view::DPI)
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
		#[cfg(feature = "bench")]
		crate::bench::add(crate::bench::METRICS, 1);
		let cached = self.dc == app_measure_dc();
		let entry = if cached { measures() } else { None }.map(|base| measure_entry(base, font));
		let mut m = [0i16; 3];
		if let Some(e) = entry {
			let mut f = 0u8;
			unsafe { far_read(e + FLAGS_AT, &mut f, 1) };
			if f & 2 != 0 {
				unsafe { far_read(e + METRICS_AT, m.as_mut_ptr().cast::<u8>(), 6) };
				return FontMetrics {
					ascent: i32::from(m[0]),
					descent: i32::from(m[1]),
					leading: i32::from(m[2]),
				};
			}
		}
		let mut tm = [0u8; 32];
		unsafe {
			let old = SelectObject(self.dc, font_handle(font, 0));
			GetTextMetrics(self.dc, np(tm.as_mut_ptr()));
			SelectObject(self.dc, old);
		}
		let word = |at: usize| i16::from_le_bytes([tm[at], tm[at + 1]]);
		m = [word(2), word(4), word(8)];
		if let Some(e) = entry {
			unsafe { far_write(e + METRICS_AT, m.as_ptr().cast::<u8>(), 6) };
			measure_flag(e, 2);
		}
		FontMetrics {
			ascent: i32::from(m[0]),
			descent: i32::from(m[1]),
			leading: i32::from(m[2]),
		}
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
		#[cfg(feature = "bench")]
		crate::bench::add(crate::bench::CACHES, 1);
		let cached = self.dc == app_measure_dc();
		let entry = if cached { measures() } else { None }.map(|base| measure_entry(base, font));
		if let Some(e) = entry {
			let mut f = 0u8;
			unsafe { far_read(e + FLAGS_AT, &mut f, 1) };
			if f & 1 != 0 {
				unsafe { far_read(e + WIDTHS_AT, out.as_mut_ptr().cast::<u8>(), GLYPHS * 2) };
				return;
			}
		}
		let mut w = [0i16; GLYPHS];
		unsafe {
			let old = SelectObject(self.dc, font_handle(font, 0));
			GetCharWidth(self.dc, 32, 255, np(w.as_mut_ptr()));
			SelectObject(self.dc, old);
		}
		for (o, v) in out.iter_mut().zip(w.iter()) {
			*o = (*v).clamp(0, 4000) as u16;
		}
		if let Some(e) = entry {
			unsafe { far_write(e + WIDTHS_AT, out.as_ptr().cast::<u8>(), GLYPHS * 2) };
			measure_flag(e, 1);
		}
	}
}

/// What a page paint has told the device context about text, so a run changes only what differs from the one before it (a run used
/// to select its font, set the background mode and the colour, draw, and select the old font back: five calls). The font that was in
/// the context first is selected back once, by `done`, and before a font is made that could take the ring's place of one still
/// selected.
pub struct TextState {
	/// The zoom the fonts are made for, in percent.
	pct: u8,
	old: u32,
	font: u32,
	mode: u32,
	colour: u32,
	back: u32,
}

/// A value no font handle, mode or colour has.
const UNSET: u32 = u32::MAX;

impl TextState {
	pub const fn new(pct: u8) -> Self {
		TextState {
			pct,
			old: 0,
			font: UNSET,
			mode: UNSET,
			colour: UNSET,
			back: UNSET,
		}
	}

	/// Selects the font for `fr` and `extra`.
	fn font(&mut self, dc: u32, fr: &FontRef, extra: u8) {
		let h = match font_cached(fr, extra, self.pct) {
			Some(h) => h,
			None => {
				// A new font may take the place of the one selected, which must not be deleted while it is.
				self.done(dc);
				font_handle_at(fr, extra, self.pct)
			}
		};
		if h != self.font {
			let old = unsafe { SelectObject(dc, h) };
			if self.old == 0 {
				self.old = old;
			}
			self.font = h;
		}
	}

	fn mode(&mut self, dc: u32, mode: u32) {
		if mode != self.mode {
			self.mode = mode;
			unsafe { SetBkMode(dc, mode) };
		}
	}

	fn colour(&mut self, dc: u32, colour: u32) {
		if colour != self.colour {
			self.colour = colour;
			unsafe { SetTextColor(dc, colour) };
		}
	}

	fn back(&mut self, dc: u32, colour: u32) {
		if colour != self.back {
			self.back = colour;
			unsafe { SetBkColor(dc, colour) };
		}
	}

	/// Puts the font the context had back.
	pub fn done(&mut self, dc: u32) {
		if self.old != 0 {
			unsafe { SelectObject(dc, self.old) };
			self.old = 0;
		}
		self.font = UNSET;
	}
}

fn colour_of(app: &QApp, s: &FarStore, cf: &CFmt) -> u32 {
	if cf.colour == 0 {
		return 0;
	}
	app.doc()
		.colours
		.get(s, u16::from(cf.colour))
		.map_or(0, |c| {
			u32::from(c.r) | (u32::from(c.g) << 8) | (u32::from(c.b) << 16)
		})
}

/// The page view's scale: page units (pixels at 96 dots per inch, which is what the layout is in) to the device pixels the window
/// shows them in. At 100 percent every position is its own page unit, so the page is drawn as it always was.
#[derive(Copy, Clone)]
pub struct Zoom(pub i32);

impl Zoom {
	/// A position or a length in page units as device pixels.
	fn d(self, v: i32) -> i32 {
		view::dev(v, self.0)
	}

	/// Whether the page is drawn at its own size.
	fn one(self) -> bool {
		self.0 == 100
	}
}

/// Where one laid-out line is on the screen: the device x of the text column's left edge, the device y of the page area's top and the
/// line's top below it in page units (so every position of the line comes from the same two roundings).
#[derive(Copy, Clone)]
struct At {
	tx: i32,
	top: i32,
	y_rel: i32,
	/// The story the line is of, and whether it is drawn plain: no selection, no misspelling marks (the print preview's).
	kind: StoryKind,
	plain: bool,
}

impl At {
	/// The device x of layout x `x`.
	fn x(&self, z: Zoom, x: i32) -> i32 {
		self.tx + z.d(x)
	}

	/// The device y of the point `v` page units below the line's top.
	fn y(&self, z: Zoom, v: i32) -> i32 {
		self.top + z.d(self.y_rel + v)
	}
}

/// The selected picture's frame and eight handles in black when it is the whole selection, or a navy border two pixels wide inside its
/// edge when it is part of a larger one. `r` is where the picture is drawn, in device pixels: the frame is one pixel and a handle seven
/// whatever the zoom (`quill_app::picture_geom` takes both in the units it is given).
fn picture_marks(dc: u32, r: &Frame, lone: bool) {
	let edges = |q: &Frame, colour: u32| {
		let (w, h) = (q.right - q.left, q.bottom - q.top);
		fill(dc, q.left, q.top, w, 1, colour);
		fill(dc, q.left, q.bottom - 1, w, 1, colour);
		fill(dc, q.left, q.top, 1, h, colour);
		fill(dc, q.right - 1, q.top, 1, h, colour);
	};
	if !lone {
		edges(r, SELECTED_BG);
		edges(&r.grow(-1), SELECTED_BG);
		return;
	}
	edges(&r.grow(1), BLACK);
	for b in handles(r, HANDLE) {
		fill(dc, b.left, b.top, b.right - b.left, b.bottom - b.top, BLACK);
	}
}

/// How far a zoomed word may end from where the layout ends it, in pixels (W16-122).
const ZOOM_SLACK: i32 = 1;

/// Draws the zoomed word `count` bytes at `text` so that it starts at `x` and ends `target` pixels on, whatever its scaled font's
/// advances come to: the font's own whole-pixel advances (`GetCharWidth`) are fitted to the target with `quill_core::fit` (CORE-140),
/// and the word goes out in one `ExtTextOut`. A word that already measures the target goes out as it is. With `gap` set (a space
/// follows the word and the layout puts it) the word may end up to `ZOOM_SLACK` pixel short of the target, where the gap takes the
/// difference (it is never let run past the target into the gap, which closed it at 75 and 125 percent), and the rest is shared between the letters by width (`fit_advances_weighted`, W16-122, as the Win32 painter's W9X-150);
/// the slack is used only where the font's space is three pixels or more, so the gap keeps two.
#[inline(never)]
unsafe fn fitted_out(
	dc: u32,
	x: u32,
	y: u32,
	text: *const u8,
	count: usize,
	target: i32,
	gap: bool,
) {
	unsafe {
		let natural = (GetTextExtent(dc, np(text), count as u32) & 0xFFFF) as i32;
		if natural == target || count == 0 || target <= 0 {
			TextOut(dc, x, y, np(text), count as u32);
			return;
		}
		let mut adv = [0i32; 160];
		let mut dx = [0i16; 160];
		let count = count.min(adv.len());
		for (i, a) in adv.iter_mut().enumerate().take(count) {
			let mut w = [0i16; 1];
			let ch = u32::from(*text.add(i));
			GetCharWidth(dc, ch, ch, np(w.as_mut_ptr()));
			*a = i32::from(w[0]);
		}
		let mut slack = 0;
		if gap {
			let mut w = [0i16; 1];
			GetCharWidth(dc, 32, 32, np(w.as_mut_ptr()));
			if w[0] >= 3 {
				slack = ZOOM_SLACK;
			}
		}
		if let Some(word) = adv.get_mut(..count) {
			let sum: i32 = word.iter().sum();
			let off = (target - sum).clamp(0, slack);
			quill_core::fit::fit_advances_weighted(word, target - off);
		}
		for (d, a) in dx.iter_mut().zip(adv.iter()).take(count) {
			*d = (*a).clamp(0, 32000) as i16;
		}
		ExtTextOut(dc, x, y, 0, 0, np(text), count as u32, np(dx.as_ptr()));
	}
}

/// Draws one laid-out line, the text at its layout positions: at 100 percent in runs of one format, and zoomed a word at a time, each
/// at the position the layout gave its first character, because the system rounds each advance of a scaled font alone and the error
/// would build up along a line (decision D102 for Windows 95; here the font is made at the zoomed size and no mapping mode is set).
fn draw_line(
	dc: u32,
	app: &QApp,
	s: &FarStore,
	l: &Line,
	label: Option<([u8; 16], usize, usize)>,
	at: At,
	z: Zoom,
	pages: u32,
	ts: &mut TextState,
) {
	let doc = app.doc();
	let text = doc.story(at.kind);
	let sel = if at.plain { None } else { app.selection() };
	let line_h = l.ascent + l.descent;
	let base = at.y(z, l.ascent);
	let (box_top, box_h) = (at.y(z, 0), (at.y(z, line_h) - at.y(z, 0)).max(1));
	#[cfg(feature = "bench")]
	crate::bench::add(crate::bench::LINES, 1);
	unsafe {
		if let Some((mut lab, n, first)) = label {
			if lab.first() == Some(&0x07) {
				lab[0] = 0x95;
			}
			let cf = text.cfmt_at(s, l.start).unwrap_or(0);
			let (fr, _, cfmt) = font_ref(doc, s, cf);
			ts.font(dc, &fr, 0);
			ts.mode(dc, TRANSPARENT);
			ts.colour(dc, colour_of(app, s, &cfmt));
			TextOut(
				dc,
				at.x(z, first as i32) as u32,
				base as u32,
				np(lab.as_ptr()),
				n as u32,
			);
		}
	}
	// Runs of one format and selection state, split at tabs and objects.
	let mut run = [0u8; 160];
	let mut n = 0usize;
	let mut run_x = 0;
	let mut run_cf = 0u16;
	let mut run_sel = false;
	// Where the layout ends the run's last character that is not a space, and its last character of all (a zoomed word is fitted to
	// the first, so the space after it stays the layout's).
	let mut run_end_text = 0;
	let mut run_end_all = 0;
	let flush = |n: &mut usize,
	             run: &[u8; 160],
	             x: i32,
	             ends: (i32, i32),
	             cf: u16,
	             selected: bool,
	             ts: &mut TextState| {
		if *n == 0 {
			return;
		}
		let (fr, vpos, cfmt) = font_ref(doc, s, cf);
		let extra = u8::from(cfmt.flags & cflag::UNDERLINE != 0)
			| (u8::from(cfmt.flags & cflag::STRIKE != 0) << 1);
		let shift = match vpos {
			1 => -(l.ascent / 3),
			2 => l.ascent / 4,
			_ => 0,
		};
		crate::store::sample();
		#[cfg(feature = "bench")]
		crate::bench::add(crate::bench::RUNS, 1);
		#[cfg(feature = "bench")]
		crate::bench::add(crate::bench::CHARS, *n as u32);
		unsafe {
			ts.font(dc, &fr, extra);
			if selected {
				// A zoomed character's cell is filled by its caller, so the characters of a selection touch.
				ts.mode(dc, if z.one() { OPAQUE } else { TRANSPARENT });
				ts.back(dc, SELECTED_BG);
				ts.colour(dc, WHITE);
			} else {
				ts.mode(dc, TRANSPARENT);
				ts.colour(dc, colour_of(app, s, &cfmt));
			}
			let (px, py) = (at.x(z, x) as u32, at.y(z, l.ascent + shift) as u32);
			if z.one() {
				TextOut(dc, px, py, np(run.as_ptr()), *n as u32);
			} else {
				// A zoomed word is fitted to the layout (W16-120), without the space the layout puts after it unless the run
				// is underlined or struck out, when the space is part of the line.
				let keep_space = extra != 0;
				let mut count = *n;
				while !keep_space && count > 1 && run.get(count - 1) == Some(&b' ') {
					count -= 1;
				}
				let mut target = at.x(z, if keep_space { ends.1 } else { ends.0 }) - at.x(z, x);
				// At 50 percent and below a hinted glyph is wider than the layout's and the space is two pixels: a word
				// followed by a space gives up one pixel of its width to the gap, so the next word never touches it.
				if z.0 <= 50 && count > 1 && count < *n && !keep_space {
					target -= 1;
				}
				fitted_out(
					dc,
					px,
					py,
					run.as_ptr(),
					count,
					target,
					z.0 > 50 && count < *n && !keep_space,
				);
			}
		}
		*n = 0;
	};
	let mut m = Gdi16 {
		dc: app_measure_dc(),
		grid: false,
	};
	// The misspelt words of this line (Check Spelling as You Type) and where the layout put the first and last of their characters.
	let mut marks = [(0u32, 0u32, i32::MAX, i32::MIN); 4];
	let mut marked = 0;
	if app.spell_live() && !at.plain {
		for (st, en) in app
			.spell_marks(s, l.start, l.start + l.len)
			.take(marks.len())
		{
			if let Some(m) = marks.get_mut(marked) {
				*m = (st, en, i32::MAX, i32::MIN);
				marked += 1;
			}
		}
	}
	quill_core::layout::walk_line(doc, s, &mut m, at.kind, l, |p, show, x, w, leader, cf| {
		for m in marks.iter_mut().take(marked) {
			if p >= m.0 && p < m.1 {
				m.2 = m.2.min(x);
				m.3 = m.3.max(x + w);
			}
		}
		let selected = sel.is_some_and(|(lo, hi)| p >= lo && p < hi);
		// A character the system's font has no glyph for goes out as a box with its code point (W16-115): the run before it first.
		let c = match show {
			Show::Byte(b) | Show::Composed(b) => b,
			Show::Invisible => return,
			Show::Glyph(ch) | Show::Placeholder(ch) => {
				flush(
					&mut n,
					&run,
					run_x,
					(run_end_text, run_end_all),
					run_cf,
					run_sel,
					ts,
				);
				let (_, _, cfmt) = font_ref(doc, s, cf);
				let (x0, x1) = (at.x(z, x), at.x(z, x + w));
				let ink = if selected {
					WHITE
				} else {
					colour_of(app, s, &cfmt)
				};
				let paper = if selected { SELECTED_BG } else { WHITE };
				if selected {
					fill(dc, x0, box_top, x1 - x0, box_h, paper);
				}
				draw_box(dc, &Boxed::new(ch, x0, box_top, x1 - x0, box_h), ink, paper);
				return;
			}
		};
		if c == 0x01 {
			flush(
				&mut n,
				&run,
				run_x,
				(run_end_text, run_end_all),
				run_cf,
				run_sel,
				ts,
			);
			if let Some((pw, ph)) = quill_core::layout::picture_size(doc, s, text, p, 96, 96) {
				let idx = text.object_at(s, p).map_or(0, |v| v & 0xFFFF) as u16;
				// The picture, or a grey box with a dark edge the size it prints when it is not drawn (see `picture.rs`).
				let (px0, py0) = (at.x(z, x), at.y(z, l.ascent - ph));
				let (pw, ph) = (at.x(z, x + pw) - px0, base - py0);
				if !crate::picture::draw(dc, doc, s, idx, px0, py0, pw, ph) {
					fill(dc, px0, py0, pw, ph, SHADOW);
					fill(dc, px0 + 1, py0 + 1, pw - 2, ph - 2, FACE);
				}
				if selected {
					let r = Frame {
						left: px0,
						top: py0,
						right: px0 + pw,
						bottom: py0 + ph,
					};
					picture_marks(dc, &r, sel.is_some_and(|(lo, hi)| hi == lo + 1));
				}
			} else if let Some(v) = text.object_at(s, p) {
				// A field shows its value: the page it is on, the page count, the date or the file name.
				let mut buf = [0u8; 32];
				// The date and the time are read as they are now, for this paint and no other.
				let n = match v >> 16 {
					k @ (3 | 5) => crate::clock_text(k, &mut buf),
					k => app.field_text(k, l.page, pages, &mut buf),
				};
				let (fr, _, cfmt) = font_ref(doc, s, cf);
				ts.font(dc, &fr, 0);
				ts.mode(dc, TRANSPARENT);
				ts.colour(dc, colour_of(app, s, &cfmt));
				unsafe {
					TextOut(
						dc,
						at.x(z, x) as u32,
						base as u32,
						np(buf.as_ptr()),
						n as u32,
					)
				};
			}
			return;
		}
		if c == 0x09 {
			flush(
				&mut n,
				&run,
				run_x,
				(run_end_text, run_end_all),
				run_cf,
				run_sel,
				ts,
			);
			if w > 0 {
				let (fr, _, cfmt) = font_ref(doc, s, cf);
				ts.font(dc, &fr, 0);
				unsafe {
					if selected {
						fill(
							dc,
							at.x(z, x),
							box_top,
							at.x(z, x + w) - at.x(z, x),
							box_h,
							SELECTED_BG,
						);
					}
					if leader != 0 {
						let ch = [match leader {
							1 => b'.',
							2 => b'-',
							_ => b'_',
						}];
						let step = leader_width(&fr, dc, ch[0]);
						ts.mode(dc, TRANSPARENT);
						ts.colour(
							dc,
							if selected {
								WHITE
							} else {
								colour_of(app, s, &cfmt)
							},
						);
						if z.one() {
							// The leader's characters go out in strings of up to 64, each as far from the last as the characters
							// advance, where each one used to be a `TextOut` of its own.
							let mut dots = [ch[0]; 64];
							let mut dx = 0;
							while dx + step <= w {
								let k = (((w - dx) / step) as usize).min(dots.len());
								TextOut(
									dc,
									at.x(z, x + dx) as u32,
									base as u32,
									np(dots.as_mut_ptr()),
									k as u32,
								);
								dx += step * k as i32;
							}
						} else {
							// A zoomed leader goes out eight dots at a time, each group where the layout puts its first dot.
							let mut dots = [ch[0]; 8];
							let mut dx = 0;
							while dx + step <= w {
								let k = (((w - dx) / step) as usize).min(dots.len());
								TextOut(
									dc,
									at.x(z, x + dx) as u32,
									base as u32,
									np(dots.as_mut_ptr()),
									k as u32,
								);
								dx += step * k as i32;
							}
						}
					}
				}
			}
			return;
		}
		if !z.one() && selected {
			// A zoomed selection fills each cell, so the cells touch whatever the scaled font's advances round to.
			fill(
				dc,
				at.x(z, x),
				box_top,
				at.x(z, x + w) - at.x(z, x),
				box_h,
				SELECTED_BG,
			);
		}
		// A zoomed word is a run of its own, placed where the layout puts its first character, so the scaled font's rounding of
		// each advance never carries further than the end of the word.
		let word_ends = !z.one() && n > 0 && run.get(n - 1) == Some(&b' ');
		if n > 0 && (cf != run_cf || selected != run_sel || n == run.len() || word_ends) {
			flush(
				&mut n,
				&run,
				run_x,
				(run_end_text, run_end_all),
				run_cf,
				run_sel,
				ts,
			);
		}
		if n == 0 {
			run_x = x;
			run_cf = cf;
			run_sel = selected;
		}
		if let Some(slot) = run.get_mut(n) {
			*slot = c;
			n += 1;
			run_end_all = x + w;
			if c != b' ' {
				run_end_text = x + w;
			}
		}
	});
	flush(
		&mut n,
		&run,
		run_x,
		(run_end_text, run_end_all),
		run_cf,
		run_sel,
		ts,
	);
	// The wave goes in after the text, from the layout's own positions, under the glyphs the caret and the clicks agree with.
	let room = (at.y(z, line_h) - base - 1).clamp(1, 3);
	for m in marks.iter().take(marked) {
		if m.2 < m.3 {
			wavy_underline(dc, at.x(z, m.2), at.x(z, m.3), base + 1, room);
		}
	}
}

/// The colour halfway between two (`0x00BBGGRR`) colours.
fn half(ink: u32, paper: u32) -> u32 {
	let mid = |shift: u32| (((ink >> shift & 0xFF) + (paper >> shift & 0xFF)) / 2) << shift;
	mid(0) | mid(8) | mid(16)
}

/// Draws a placeholder's box: its frame at half intensity and the digits of its code point in `ink` (CORE-213).
#[inline(never)]
fn draw_box(dc: u32, b: &Boxed, ink: u32, paper: u32) {
	let [left, top, right, bottom] = b.outer;
	let frame = half(ink, paper);
	let (w, h) = (right - left, bottom - top);
	fill(dc, left, top, w, 1, frame);
	fill(dc, left, bottom - 1, w, 1, frame);
	fill(dc, left, top, 1, h, frame);
	fill(dc, right - 1, top, 1, h, frame);
	b.digit_rects(|x0, y0, x1, y1| fill(dc, x0, y0, x1 - x0, y1 - y0, ink));
}

/// A red zig-zag two pixels a step from `x0` to `x1` at `y`, `depth` pixels deep.
#[inline(never)]
fn wavy_underline(dc: u32, x0: i32, x1: i32, y: i32, depth: i32) {
	unsafe {
		let pen = CreatePen(0, 1, 0x0000_00FF);
		let old = SelectObject(dc, pen);
		let mut x = x0;
		let mut low = false;
		MoveTo(dc, x as u32, y as u32);
		while x < x1 {
			x = (x + 2).min(x1);
			low = !low;
			LineTo(dc, x as u32, (y + if low { depth } else { 0 }) as u32);
		}
		SelectObject(dc, old);
		DeleteObject(pen);
	}
}

/// The first and last position of the lines in the window, for the scanner to check: `area` and `pct` are what `paint_page` takes.
#[inline(never)]
pub fn visible_span(area: Rect16, pct: i32, app: &QApp, s: &FarStore) -> (u32, u32) {
	let z = Zoom(pct);
	let g = PageGeom::of(app, s);
	let (top, bottom) = (i32::from(area.top), i32::from(area.bottom));
	let first = app.top_line();
	let (mut lo, mut hi) = (u32::MAX, 0);
	app.for_each_line_from(s, first, |i, l| {
		if i < first {
			return true;
		}
		if top + z.d(g.line_y(l, 0)) > bottom {
			return false;
		}
		lo = lo.min(l.start);
		hi = hi.max(l.start + l.len);
		true
	});
	if lo < hi { (lo, hi) } else { (0, 0) }
}

/// The rectangle of the lines that hold the positions `lo` to `hi`, a little taller for the wave under them, or `None` when no line
/// is in the window.
#[inline(never)]
pub fn range_rect(
	area: Rect16,
	pct: i32,
	app: &QApp,
	s: &FarStore,
	lo: u32,
	hi: u32,
) -> Option<Rect16> {
	let z = Zoom(pct);
	let g = PageGeom::of(app, s);
	let (mut top, mut bottom) = (i32::MAX, i32::MIN);
	app.for_each_line_from_pos(s, lo, |_, l| {
		if l.start > hi {
			return false;
		}
		if l.start + l.len + 1 > lo {
			let y = i32::from(area.top) + z.d(g.line_y(l, 0));
			top = top.min(y);
			bottom = bottom.max(y + z.d(l.ascent + l.descent));
		}
		true
	});
	if top > bottom {
		return None;
	}
	let r = Rect16::new(
		i32::from(area.left),
		(top - 1).max(i32::from(area.top)),
		i32::from(area.right),
		(bottom + 4).min(i32::from(area.bottom)),
	);
	(r.bottom > r.top).then_some(r)
}

/// The memory DC the editor measures with.
fn app_measure_dc() -> u32 {
	unsafe { crate::MEASURE_DC }
}

/// How far past its box a line's drawing may reach (an italic overhang, a picture's edge).
const LINE_MARGIN: i32 = 4;

/// The most lines one paint draws: what a 768-pixel-high screen of 10-point text holds.
const MAX_SHOWN: usize = 48;

const NO_LINE: Line = Line {
	para: 0,
	line: 0,
	start: 0,
	len: 0,
	x: 0,
	indent: 0,
	width: 0,
	ascent: 0,
	descent: 0,
	page: 0,
	y: 0,
};

/// A line that shows, with its list label, collected before any is drawn so the layout's font cache is gone from the stack by then.
#[derive(Copy, Clone)]
struct Shown {
	line: Line,
	label: Option<([u8; 16], usize, usize)>,
}

/// Paints the page view into `area` (the client area under the toolbars and ruler, above the status bar), scrolled `hscroll` pixels
/// sideways and drawn at `pct` percent, and returns how many lines fit. Only `damage` is drawn: a fill is cut to it and a line it does
/// not reach is not drawn (the clip region would discard the pixels anyway, but every call would still be made).
///
/// The layout and the scroll position are in page units, and everything here is turned into device pixels as it is drawn, so no
/// coordinate is ever measured from the top of the document: only from the first line shown, which keeps 16-bit GDI in range at 200
/// percent (a letter sheet is 2,112 pixels tall there). `caret` is the caret's blink phase: false while it is off.
pub fn paint_page(
	dc: u32,
	area: Rect16,
	damage: Rect16,
	hscroll: i32,
	pct: i32,
	app: &QApp,
	s: &FarStore,
	caret: bool,
) -> usize {
	let (left, top, right, bottom) = (
		i32::from(area.left),
		i32::from(area.top),
		i32::from(area.right),
		i32::from(area.bottom),
	);
	let z = Zoom(pct);
	let page = &app.doc().page;
	let page_w = z.d(view::page_width(app));
	let margin_l = z.d(quill_core::layout::to_units(page.margin_l, view::DPI));
	let x0 = left + view::page_x0(right - left, page_w, hscroll);
	let g = PageGeom::of(app, s);
	unsafe {
		let saved = SaveDC(dc);
		IntersectClipRect(dc, left as u32, top as u32, right as u32, bottom as u32);
		let d = &damage;
		fill_in(dc, d, left, top, right - left, bottom - top, SHADOW);
		// Only the document's own sheets: a zoomed-out window has desk below the last one, not another sheet.
		let pages = app.page_total(s).max(1) as i32;
		let mut p = 0;
		while p < pages {
			let y = top + z.d(g.page_y(p, 0));
			let page_h = top + z.d(g.page_y(p, 0) + g.page_h) - y;
			if y > bottom {
				break;
			}
			if y + page_h > top {
				fill_in(dc, d, x0, y, page_w, page_h, WHITE);
				// A thin shadow on the right and below, as a sheet on the desk.
				fill_in(dc, d, x0 + page_w, y + 3, 2, page_h, BLACK);
				fill_in(dc, d, x0 + 3, y + page_h, page_w, 2, BLACK);
			}
			p += 1;
		}
		let tx = x0 + margin_l;
		let first = app.top_line();
		let pages = pages as u32;
		let mut line_h = 16;
		let mut fitted = 0usize;
		// The lines that show are drawn a screenful of records at a time, each collected before any is drawn so the layout's font cache
		// is gone from the stack by then. A zoomed-out window shows more lines than a record holds, so the walk starts again after the
		// last one drawn (the list numbers count from the start of the walk, so each pass counts them again).
		let mut from = first;
		let mut more = true;
		// The foot of the line drawn before, in device pixels: where a manual page break's mark goes.
		let mut foot = i32::MIN;
		// The marks of the manual page breaks that show, drawn after the lines (they change the text state the lines share).
		let mut marks = [i32::MIN; 8];
		let mut marked = 0usize;
		while more {
			let mut shown = [Shown {
				line: NO_LINE,
				label: None,
			}; MAX_SHOWN];
			let mut count = 0usize;
			let mut counters: ListCounters = [[0; 9]; 4];
			more = false;
			app.for_each_line_from(s, from, |i, l| {
				let label = line_label(app, s, l, &mut counters, view::DPI);
				// A manual page break's mark goes under the line before the one that starts the page, which may itself be below the window.
				let above = foot;
				foot = top + z.d(g.line_y(l, 0) + l.ascent + l.descent);
				if i < from {
					return true;
				}
				if above != i32::MIN && app.is_manual_break(s, l) {
					if let Some(slot) = marks.get_mut(marked) {
						*slot = above + 3;
						marked += 1;
					}
				}
				let y = top + z.d(g.line_y(l, 0));
				if i == first {
					line_h = (z.d(l.ascent + l.descent)).max(8);
				}
				if y > bottom {
					// Below the window: no later line is shown either.
					return false;
				}
				if count == MAX_SHOWN {
					more = true;
					return false;
				}
				if let Some(slot) = shown.get_mut(count) {
					*slot = Shown { line: *l, label };
					count += 1;
				}
				true
			});
			fitted += count;
			from += count as u32;
			SetTextAlign(dc, TA_BASELINE);
			let mut ts = TextState::new(pct as u8);
			for sh in shown.iter().take(count) {
				let y_rel = g.line_y(&sh.line, 0);
				let (y, y_end) = (
					top + z.d(y_rel),
					top + z.d(y_rel + sh.line.ascent + sh.line.descent),
				);
				// A line is drawn when its box, with a margin for what hangs outside it, reaches the damage.
				if y_end + LINE_MARGIN <= i32::from(damage.top)
					|| y - LINE_MARGIN >= i32::from(damage.bottom)
				{
					continue;
				}
				let at = At {
					tx,
					top,
					y_rel,
					kind: StoryKind::Body,
					plain: false,
				};
				draw_line(dc, app, s, &sh.line, sh.label, at, z, pages, &mut ts);
			}
			// The text alignment goes back with the `RestoreDC` below.
			ts.done(dc);
		}
		for y in marks.iter().take(marked) {
			page_break_marker(dc, d, (tx, z.d(app_text_w(app))), *y);
		}
		// The caret: a two-pixel bar the height of its line.
		if caret {
			if let Some((x, y, h)) = caret_bar(app, s, &g, z, tx, top) {
				fill_in(dc, d, x, y, 2, h, BLACK);
			}
		}
		RestoreDC(dc, saved);
		// How many lines of the first one's height the window holds: what Page Up and Page Down move by.
		(((bottom - top) / line_h.max(1)) as usize)
			.max(fitted.min(1))
			.max(1)
	}
}

/// The text's width in pixels at 100 percent.
fn app_text_w(app: &QApp) -> i32 {
	quill_core::layout::to_units(app.doc().page.text_w(), view::DPI)
}

/// The string resource of the page break mark's words (`resources.json`; the data segment has no room for them as a string).
const STR_PAGE_BREAK: u32 = 39;
/// The grey of the mark's dots and words.
const MARK: u32 = 0x0080_8080;
const TA_CENTER: u32 = 6;

/// The mark of a manual page break in the editing view: a dotted line across the text's width (`left`, `width`), a little below the
/// last line of the page before it (at `y`), with the words `Page break` in its middle on an opaque background that cuts the dots.
#[inline(never)]
fn page_break_marker(dc: u32, damage: &Rect16, (left, width): (i32, i32), y: i32) {
	if y + 8 <= i32::from(damage.top) || y - 8 >= i32::from(damage.bottom) {
		return;
	}
	let mut words = [0u8; 16];
	unsafe {
		let n = LoadString(
			w16::HINST,
			STR_PAGE_BREAK,
			np(words.as_mut_ptr()),
			words.len() as u32,
		) as usize;
		let pen = CreatePen(2, 1, MARK);
		let old_pen = SelectObject(dc, pen);
		MoveTo(dc, left as u32, y as u32);
		LineTo(dc, (left + width) as u32, y as u32);
		SelectObject(dc, old_pen);
		DeleteObject(pen);
		let old_font = SelectObject(dc, crate::chrome::chrome().ui_font);
		let old_mode = SetBkMode(dc, OPAQUE);
		let old_align = SetTextAlign(dc, TA_CENTER);
		let old_colour = SetTextColor(dc, MARK);
		TextOut(
			dc,
			(left + width / 2) as u32,
			(y - crate::chrome::chrome().ui_h / 2) as u32,
			np(words.as_ptr()),
			n as u32,
		);
		SetTextColor(dc, old_colour);
		SetTextAlign(dc, old_align);
		SetBkMode(dc, old_mode as u32);
		SelectObject(dc, old_font);
	}
}

/// The most lines of a header or a footer the preview draws.
const STORY_LINES: usize = 6;

/// Draws the header or the footer `kind` of sheet `p` (of `pages`), the sheet's top left corner at (`x0`, `y0`) in device pixels and
/// drawn at `z`: the story is laid out on its own and its lines are placed `dist` from the paper's top (a header) or bottom (a footer),
/// every line given the sheet's page number for its fields.
#[inline(never)]
fn sheet_story(
	dc: u32,
	app: &QApp,
	s: &FarStore,
	kind: StoryKind,
	(y0, tx): (i32, i32),
	z: Zoom,
	(p, pages): (u32, u32),
	ts: &mut TextState,
) {
	let doc = app.doc();
	if doc.story(kind).is_empty() {
		return;
	}
	let page = &doc.page;
	let footer = matches!(kind, StoryKind::Footer | StoryKind::FirstFooter);
	let dist = if footer {
		page.footer_dist
	} else {
		page.header_dist
	};
	let mut lines = [NO_LINE; STORY_LINES];
	let mut n = 0usize;
	let mut m = Gdi16 {
		dc: app_measure_dc(),
		grid: false,
	};
	quill_core::layout::layout_story(doc, s, &mut m, kind, |l| {
		if l.page == 1 {
			if let Some(slot) = lines.get_mut(n) {
				*slot = *l;
				n += 1;
			}
		}
	});
	let height = lines
		.get(..n)
		.and_then(<[Line]>::last)
		.map_or(0, |l| l.y + l.ascent + l.descent);
	let from = quill_core::layout::to_units(dist, view::DPI);
	let top = if footer {
		quill_core::layout::to_units(page.paper_h, view::DPI) - from - height
	} else {
		from
	};
	for l in lines.iter_mut().take(n) {
		l.page = p;
		let at = At {
			tx,
			top: y0,
			y_rel: top + l.y,
			kind,
			plain: true,
		};
		draw_line(dc, app, s, l, None, at, z, pages, ts);
	}
}

/// Paints sheet `p` (from 1, of `pages`) of the print preview with its top left corner at (`x0`, `y0`) in device pixels, drawn at `pct`
/// percent: the header, the footer and the body, as they print, with the white sheet and its shadow under them. Text goes out a word at
/// a time through `draw_line`, in fonts made at the zoomed size (W16-15), and no selection, caret or misspelling mark is drawn. Only
/// `damage` is painted.
pub fn paint_sheet(
	dc: u32,
	(x0, y0): (i32, i32),
	damage: Rect16,
	pct: i32,
	app: &QApp,
	s: &FarStore,
	p: u32,
	pages: u32,
) {
	let z = Zoom(pct);
	let page = &app.doc().page;
	let (pw, ph) = (
		z.d(view::page_width(app)),
		z.d(quill_core::layout::to_units(page.paper_h, view::DPI)),
	);
	let tx = x0 + z.d(quill_core::layout::to_units(page.margin_l, view::DPI));
	let margin_t = quill_core::layout::to_units(page.margin_t, view::DPI);
	let first = p == 1 && page.flags & 1 != 0;
	fill_in(dc, &damage, x0, y0, pw, ph, WHITE);
	fill_in(dc, &damage, x0 + pw, y0 + 3, 2, ph, BLACK);
	fill_in(dc, &damage, x0 + 3, y0 + ph, pw, 2, BLACK);
	unsafe {
		let saved = SaveDC(dc);
		IntersectClipRect(
			dc,
			x0.max(0) as u32,
			y0.max(0) as u32,
			(x0 + pw).max(0) as u32,
			(y0 + ph).max(0) as u32,
		);
		SetTextAlign(dc, TA_BASELINE);
		let mut ts = TextState::new(pct as u8);
		for (kind, alt) in [
			(StoryKind::Header, StoryKind::FirstHeader),
			(StoryKind::Footer, StoryKind::FirstFooter),
		] {
			let kind = if first { alt } else { kind };
			sheet_story(dc, app, s, kind, (y0, tx), z, (p, pages), &mut ts);
		}
		ts.done(dc);
		// The body's lines of this sheet, a screenful of records at a time as in `paint_page`.
		let mut from = 0u32;
		let mut more = true;
		while more {
			let mut shown = [Shown {
				line: NO_LINE,
				label: None,
			}; MAX_SHOWN];
			let mut count = 0usize;
			let mut next = from;
			let mut counters: ListCounters = [[0; 9]; 4];
			more = false;
			app.for_each_line_from(s, from, |i, l| {
				let label = line_label(app, s, l, &mut counters, view::DPI);
				if i < from || l.page < p {
					return true;
				}
				if l.page > p {
					return false;
				}
				if count == MAX_SHOWN {
					more = true;
					return false;
				}
				if let Some(slot) = shown.get_mut(count) {
					*slot = Shown { line: *l, label };
					count += 1;
					next = i + 1;
				}
				true
			});
			from = next;
			let mut ts = TextState::new(pct as u8);
			for sh in shown.iter().take(count) {
				let at = At {
					tx,
					top: y0,
					y_rel: margin_t + sh.line.y,
					kind: StoryKind::Body,
					plain: true,
				};
				draw_line(dc, app, s, &sh.line, sh.label, at, z, pages, &mut ts);
			}
			ts.done(dc);
		}
		RestoreDC(dc, saved);
	}
}

/// Where the caret's bar is in the window: its left edge, its top and its height in pixels, or `None` when no caret shows. `tx` is the
/// text's left edge and `top` the page area's top.
fn caret_bar(
	app: &QApp,
	s: &FarStore,
	g: &PageGeom,
	z: Zoom,
	tx: i32,
	top: i32,
) -> Option<(i32, i32, i32)> {
	if !app.editing() {
		return None;
	}
	let (idx, l, x) = app.caret_xy(s)?;
	if idx < app.top_line() {
		return None;
	}
	let y_rel = g.line_y(&l, 0);
	let y = top + z.d(y_rel);
	let h = top + z.d(y_rel + l.ascent + l.descent) - y;
	Some((tx + z.d(x), y, h.max(1)))
}

/// The rectangle the caret covers (a little wider than its two pixels), for the blink to ask for and nothing else. `area`, `hscroll`
/// and `pct` are what `paint_page` was given.
pub fn caret_rect(
	area: Rect16,
	hscroll: i32,
	pct: i32,
	app: &QApp,
	s: &FarStore,
) -> Option<Rect16> {
	let (left, top, right) = (
		i32::from(area.left),
		i32::from(area.top),
		i32::from(area.right),
	);
	let z = Zoom(pct);
	let page = &app.doc().page;
	let x0 = left + view::page_x0(right - left, z.d(view::page_width(app)), hscroll);
	let tx = x0 + z.d(quill_core::layout::to_units(page.margin_l, view::DPI));
	let g = PageGeom::of(app, s);
	let (x, y, h) = caret_bar(app, s, &g, z, tx, top)?;
	let r = Rect16::new(
		(x - 1).max(left),
		(y - 1).max(top),
		(x + 3).min(right),
		(y + h + 1).min(i32::from(area.bottom)),
	);
	(r.right > r.left && r.bottom > r.top).then_some(r)
}

/// The page's left margin in the window and the line under (`x`, `y`), for a click in a page area whose top is `area_top` and which is
/// drawn at `pct` percent: the line's index and how far `x` is from the text's left edge, in page units (the layout's own, which the
/// editor places the caret with at every zoom).
pub fn hit(
	app: &QApp,
	s: &FarStore,
	area: Rect16,
	hscroll: i32,
	pct: i32,
	x: i32,
	y: i32,
) -> Option<(u32, i32)> {
	let (left, _) = view::text_extent_at(app, i32::from(area.right - area.left), hscroll, pct);
	let line = app.line_at_y(s, 0, view::log(y - i32::from(area.top), pct))?;
	Some((line, view::log(x - i32::from(area.left) - left, pct)))
}
