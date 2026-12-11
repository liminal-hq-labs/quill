// Quill for Windows 3.x: the editor in a Windows 3.1 window, with a menu bar, two toolbar rows, a ruler, the page drawn with GDI
// fonts, a status bar and scroll bars.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// `QUILL.EXE [FILE]` opens a file. `/PLAY KEYS.TXT /DUMP OUT.TXT` plays a key script and writes every screen, as the other builds do,
// and ends Windows when it is done; that test mode lays the document out for the DOS text grid and shows it in the OEM font, so its
// frames can be compared with the host's goldens. With `/PLAY` names are looked for beside the program. The code is split over
// several segments (see `segments.json`); the document is in global memory (`store.rs`).
#![no_std]
#![no_main]

mod bench;
mod chrome;
mod codes;
mod diag;
mod dialogs;
mod far;
mod gdi;
mod picture;
mod preview;
mod store;
mod tips;

use core::mem::MaybeUninit;
use gdi::{Gdi16, QApp, Rect16, np};
use quill_app::accel::{self, Accel};
use quill_app::cmdline;
use quill_app::recovery::Why;
use quill_app::{Command, Dir, Files, Key, SaveMode, Scheme};
use quill_chrome::view::{self, Act, Hit};
use quill_chrome::zoom_field::{ZoomPart, reset_live, zoom_step};
use quill_formats::io::{Sink, Source};
use quill_grid::Grid;
use store::FarStore;
use w16::*;

#[cfg(not(feature = "diag"))]
export_proc!(QuillWndProc, wnd_proc);
#[cfg(feature = "diag")]
export_proc!(QuillWndProc, wnd_proc_checked);

const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_WININICHANGE: u32 = 0x001A;
const WM_MENUSELECT: u32 = 0x011F;
const WM_SIZE: u32 = 0x0005;
const WM_CLOSE: u32 = 0x0010;
const WM_QUERYENDSESSION: u32 = 0x0011;
const WM_ENDSESSION: u32 = 0x0016;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_CHAR: u32 = 0x0102;
const WM_TIMER: u32 = 0x0113;
/// The timer that `/EXIT` sets; timer 1 steps a `/PLAY` script and `tips::TIMER` polls the pointer. Each needs an id of its own: when
/// `/EXIT` and the tooltips shared one, the first tooltip tick closed the window a moment after it opened (W16-3).
const EXIT_TIMER: u32 = 3;
/// The caret's blink timer (W16-17).
const BLINK_TIMER: u32 = 4;
const _: () = assert!(EXIT_TIMER != 1 && EXIT_TIMER != tips::TIMER && tips::TIMER != 1);
const _: () = assert!(BLINK_TIMER > EXIT_TIMER && BLINK_TIMER != tips::TIMER);
/// The Check Spelling as You Type timer (W16-21): armed 300 ms after a key, a click, a scroll or a command, then every 55 ms while the
/// scan has words left.
const SPELL_TIMER: u32 = 5;
const _: () = assert!(SPELL_TIMER > BLINK_TIMER && SPELL_TIMER != tips::TIMER);
/// Words checked in a tick, and the ids of the pop-up menu on a misspelt word: up to five suggestions, Ignore All, Add to Dictionary.
const SPELL_WORDS: u32 = 4;
const ID_SPELL: u32 = 900;
const ID_SPELL_IGNORE: u32 = 905;
const ID_SPELL_ADD: u32 = 906;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_CTLCOLOR: u32 = 0x0019;
const WM_INITMENU: u32 = 0x0116;
const WM_HSCROLL: u32 = 0x0114;
const WM_VSCROLL: u32 = 0x0115;
const WM_SETCURSOR: u32 = 0x0020;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const CW_USEDEFAULT: u32 = 0x8000;
const OEM_FIXED_FONT: u32 = 10;
const MF_STRING: u32 = 0;
const MF_SEPARATOR: u32 = 0x0800;
const MF_POPUP: u32 = 0x10;
const MK_SHIFT: u32 = 4;
const SB_CTL: u32 = 2;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const SBS_VERT: u32 = 1;
const VGA: [u32; 16] = [
	0x000000, 0xAA0000, 0x00AA00, 0xAAAA00, 0x0000AA, 0xAA00AA, 0x0055AA, 0xAAAAAA, 0x555555,
	0xFF5555, 0x55FF55, 0xFFFF55, 0x5555FF, 0xFF55FF, 0x55FFFF, 0xFFFFFF,
];

/// The client area Quill asks for when the screen has room: the 8.5 inch page at 96 dots per inch with a little desk either side,
/// and about 600 pixels of toolbars, ruler and page. A 640 by 480 or 800 by 600 screen opens the window maximised instead (D91).
const PREFERRED_W: i32 = 860;
const PREFERRED_H: i32 = 600;

static mut STORE: FarStore = FarStore::new();
static mut APP: MaybeUninit<QApp> = MaybeUninit::uninit();
static mut CELL: (u32, u32) = (8, 16);
/// The program's own directory, ending in a backslash, when names should be looked for there.
static mut HERE: [u8; 100] = [0; 100];
static mut HERE_LEN: usize = 0;
static mut USE_HERE: bool = false;
/// A memory device context compatible with the screen: the editor measures text with it, for the life of the program.
pub static mut MEASURE_DC: u32 = 0;

/// The off-screen bitmap covers the whole client area, a band of rows that is painted band by band, or could not be made (the window
/// is painted directly, inside the damaged rectangle only).
const BACK_FULL: u8 = 0;
const BACK_BAND: u8 = 1;
const BACK_NONE: u8 = 2;
/// The rows of the band bitmap, and the smallest band tried.
const BAND_ROWS: i32 = 64;

/// What the window keeps between messages.
struct Shell {
	/// The test mode: the DOS text grid in the OEM font, for the golden frames.
	grid: bool,
	hinst: u32,
	/// The off-screen picture every paint draws into before one copy to the window, and its size.
	back_dc: u32,
	back_bmp: u32,
	back_old: u32,
	/// The bitmap's width, which is the client width, and its height: the client height, or a band of rows when the whole window did not fit.
	back_w: i32,
	back_h: i32,
	/// The client height the bitmap was last asked for, so a failed attempt is retried only after the window changes size.
	back_ch: i16,
	/// How the bitmap is now (`BACK_FULL`, `BACK_BAND` or `BACK_NONE`) and the worst it has been, for STACK.LOG.
	back_state: u8,
	back_worst: u8,
	/// What the caption and the scroll bars were last given, so a key that changes none of it calls nothing that repaints a bar or the
	/// title (the caption's hash; the client size and the bar's visibility; the ranges and positions, 0xFFFF until first set).
	title_hash: u16,
	sb_cw: i16,
	sb_ch: i16,
	sb_h: u8,
	sb_range: [u16; 2],
	sb_pos: [u16; 2],
	/// How far the page is scrolled sideways, in pixels; zero unless the window is narrower than the page.
	hscroll: i32,
	/// The kind of tab stop a click on the ruler makes: 0 left, 1 centre, 2 right, 3 decimal.
	ruler_kind: u8,
	drag: Option<view::Drag>,
	/// A handle of the selected picture is held: the drag that sizes it.
	pic_drag: Option<quill_app::picture_geom::HandleDrag>,
	/// The left button went down in the text and is still down.
	selecting: bool,
	/// The left button went down on this part of the zoom control.
	zoom_down: Option<ZoomPart>,
	/// The page's scroll bars, child windows in the page area, and whether the horizontal one shows.
	vbar: u32,
	hbar: u32,
	hbar_on: bool,
	/// The caret's blink: whether it may blink at all (not in a scripted run or with `[Quill] Blink=0`), its phase, whether the window
	/// has the keyboard focus, and the period in milliseconds (zero for a steady caret).
	blink_ok: bool,
	blink_on: bool,
	blink_focus: bool,
	blink_ms: u16,
	/// The first position of the misspelt word the pop-up menu is open on, and whether the scanner must be told what is on the screen
	/// before its next tick.
	spell_at: u32,
	spell_fresh: bool,
	/// The print preview (`preview.rs`): its flags (open, two sheets, actual size), the first sheet shown and, at actual size, how far
	/// the sheets are scrolled sideways and down.
	pv_flags: u8,
	pv_page: u16,
	pv_hs: i16,
	pv_vs: i16,
}

static mut SH: Shell = Shell {
	grid: false,
	hinst: 0,
	back_dc: 0,
	back_bmp: 0,
	back_old: 0,
	back_w: 0,
	back_h: 0,
	back_ch: 0,
	back_state: BACK_FULL,
	back_worst: BACK_FULL,
	title_hash: 0,
	sb_cw: -1,
	sb_ch: -1,
	sb_h: 0,
	sb_range: [0xFFFF; 2],
	sb_pos: [0xFFFF; 2],
	hscroll: 0,
	ruler_kind: 0,
	drag: None,
	pic_drag: None,
	selecting: false,
	zoom_down: None,
	vbar: 0,
	hbar: 0,
	hbar_on: false,
	blink_ok: false,
	blink_on: true,
	blink_focus: true,
	blink_ms: 0,
	spell_at: 0,
	spell_fresh: true,
	pv_flags: 0,
	pv_page: 1,
	pv_hs: 0,
	pv_vs: 0,
};

fn app() -> &'static mut QApp {
	unsafe { (*core::ptr::addr_of_mut!(APP)).assume_init_mut() }
}

fn store() -> &'static mut FarStore {
	unsafe { &mut *core::ptr::addr_of_mut!(STORE) }
}

fn sh() -> &'static mut Shell {
	unsafe { &mut *core::ptr::addr_of_mut!(SH) }
}

// ---- files ---------------------------------------------------------------------------------------------------------------------

struct Win16Files;
struct FileSource(u32);
struct FileSink(u32);

/// `name` with the program's directory in front when that is on, and a zero at the end.
fn c_name(name: &[u8], out: &mut [u8; 128]) -> usize {
	let mut n = 0;
	let here = unsafe { &*core::ptr::addr_of!(HERE) };
	let hl = unsafe { HERE_LEN };
	if unsafe { USE_HERE } && hl > 0 && !name.iter().any(|b| *b == b'\\' || *b == b':') {
		for b in &here[..hl] {
			out[n] = *b;
			n += 1;
		}
	}
	for b in name {
		if n + 1 >= out.len() {
			break;
		}
		out[n] = *b;
		n += 1;
	}
	out[n] = 0;
	n
}

impl Source for FileSource {
	fn read(&mut self, out: &mut [u8]) -> usize {
		let n = out.len().min(0x7FFF);
		let got = unsafe {
			_lread(
				self.0,
				far(data_selector(), out.as_mut_ptr() as u32),
				n as u32,
			)
		};
		if got == 0xFFFF { 0 } else { got as usize }
	}
}

impl Drop for FileSource {
	fn drop(&mut self) {
		unsafe { _lclose(self.0) };
	}
}

impl Sink for FileSink {
	fn write(&mut self, data: &[u8]) -> bool {
		let mut at = 0;
		while at < data.len() {
			let n = (data.len() - at).min(0x7000);
			let put = unsafe { _lwrite(self.0, data[at..].as_ptr() as u32, n as u32) };
			if put as usize != n {
				return false;
			}
			at += n;
		}
		true
	}
}

impl Files for Win16Files {
	type R = FileSource;
	type W = FileSink;

	fn open(&mut self, name: &[u8]) -> Option<FileSource> {
		let mut buf = [0u8; 128];
		c_name(name, &mut buf);
		let mut h = unsafe { _lopen(buf.as_ptr() as u32, 0) };
		// A data file named without a folder (the dictionaries, the user dictionary) is also looked for beside the program, as on Win32:
		// the Open and Save As dialogs move the current folder, and the dictionary stays where the program is.
		if h == HFILE_ERROR && unsafe { !USE_HERE && HERE_LEN > 0 } {
			unsafe { USE_HERE = true };
			c_name(name, &mut buf);
			h = unsafe { _lopen(buf.as_ptr() as u32, 0) };
			unsafe { USE_HERE = false };
		}
		(h != HFILE_ERROR).then_some(FileSource(h))
	}

	fn create(&mut self, name: &[u8]) -> Option<FileSink> {
		let mut buf = [0u8; 128];
		c_name(name, &mut buf);
		let h = unsafe { _lcreat(buf.as_ptr() as u32, 0) };
		(h != HFILE_ERROR).then_some(FileSink(h))
	}

	fn close(&mut self, w: FileSink) -> bool {
		// DOS commits the buffers, then closes: a full floppy shows itself in either.
		unsafe { dos_commit(w.0) == 0 && _lclose(w.0) != HFILE_ERROR }
	}

	fn save_mode(&self) -> SaveMode {
		SaveMode::TempRename
	}

	fn remove(&mut self, name: &[u8]) -> bool {
		let mut buf = [0u8; 128];
		c_name(name, &mut buf);
		dos_delete(buf.as_ptr()) == 0
	}

	// DOS refuses a name that is taken, so a replace falls to `remove` and then `rename` (the provided `replace`).
	fn rename(&mut self, from: &[u8], to: &[u8]) -> bool {
		let (mut a, mut b) = ([0u8; 128], [0u8; 128]);
		c_name(from, &mut a);
		c_name(to, &mut b);
		dos_rename(a.as_ptr(), b.as_ptr()) == 0
	}

	fn len(&mut self, name: &[u8]) -> Option<u32> {
		let mut buf = [0u8; 128];
		c_name(name, &mut buf);
		let h = unsafe { _lopen(buf.as_ptr() as u32, 0) };
		if h == HFILE_ERROR {
			return None;
		}
		let n = unsafe { _llseek(h, 0, 2) };
		unsafe { _lclose(h) };
		(n != u32::MAX).then_some(n)
	}

	// The status-line words of recovery are string resources: the data segment has no room for them.
	fn string(&mut self, id: u8, out: &mut [u8]) -> usize {
		unsafe {
			LoadString(
				w16::HINST,
				u32::from(id),
				np(out.as_mut_ptr()),
				out.len() as u32,
			) as usize
		}
	}

	// Where a recovery copy goes when it has no place beside its document: `RECOVER\` beside the program, then the program's own folder.
	fn recovery_dir(&mut self, n: u8, out: &mut [u8]) -> usize {
		let here = unsafe { &*core::ptr::addr_of!(HERE) };
		let hl = unsafe { HERE_LEN }.min(here.len());
		let extra: &[u8] = if n == 0 { b"RECOVER\\" } else { b"" };
		if n > 1 || hl == 0 || hl + extra.len() > out.len() {
			return 0;
		}
		out[..hl].copy_from_slice(&here[..hl]);
		out[hl..hl + extra.len()].copy_from_slice(extra);
		hl + extra.len()
	}
}

// ---- the screen ----------------------------------------------------------------------------------------------------------------

/// Paints the test mode's text grid, cell by cell, in the OEM font.
fn paint_grid(dc: u32) {
	unsafe {
		SelectObject(dc, GetStockObject(OEM_FIXED_FONT));
		let mut g = Grid::<25>::new(0);
		quill_app::draw(app(), store(), &mut g);
		let (cw, ch) = CELL;
		for y in 0..25usize {
			let mut x = 0usize;
			while x < 80 {
				let a = g.get(x, y).map_or(0x07, |c| c.attr);
				let mut run = [0u8; 80];
				let mut k = 0;
				while x + k < 80 {
					let Some(c) = g.get(x + k, y) else {
						break;
					};
					if c.attr != a {
						break;
					}
					run[k] = if c.ch == 0 { b' ' } else { c.ch };
					k += 1;
				}
				SetTextColor(dc, VGA[usize::from(a & 15)]);
				SetBkColor(dc, VGA[usize::from(a >> 4)]);
				TextOut(
					dc,
					x as u32 * cw,
					y as u32 * ch,
					run.as_ptr() as u32,
					k as u32,
				);
				x += k;
			}
		}
	}
}

fn client_size(hwnd: u32) -> (i32, i32) {
	let mut r = Rect16::default();
	unsafe { GetClientRect(hwnd, np(&mut r)) };
	(i32::from(r.right), i32::from(r.bottom))
}

/// The rectangle the page shows in: under the toolbars and the ruler, above the status bar.
fn page_area(hwnd: u32) -> Rect16 {
	let (w, h) = client_size(hwnd);
	let l = layout(w, h, sh().hbar_on);
	Rect16::new(0, view::chrome_height(app()), l.page_w, l.page_bottom)
}

/// The width of the vertical bar and the height of the horizontal one, asked of Windows once: every key lays the bars out several
/// times, and the system's metrics do not change while the program runs.
fn bar_size() -> (i32, i32) {
	static mut BARS: (u16, u16) = (0, 0);
	unsafe {
		if BARS.0 == 0 {
			BARS = (GetSystemMetrics(2) as u16, GetSystemMetrics(3) as u16);
		}
		(i32::from(BARS.0), i32::from(BARS.1))
	}
}

/// Where the scroll bars and the page go in a window `w` by `h`.
fn layout(w: i32, h: i32, show_h: bool) -> view::ScrollLayout {
	let status = if app().show_status() {
		chrome::status_h()
	} else {
		0
	};
	let (bw, bh) = bar_size();
	let top = view::chrome_height(app());
	// The Reveal Codes pane takes its rows off the foot of the page area, the horizontal bar above it.
	let below = codes::height(h - status - top);
	view::scroll_layout(w, h - below, top, status, bw, bh, show_h)
}

/// The width the page lays out in: the window less the vertical scroll bar.
fn page_w(hwnd: u32) -> i32 {
	let (w, h) = client_size(hwnd);
	layout(w, h, false).page_w
}

/// The zoom the page is drawn at now, in percent, for a page area `w` wide: Page Width depends on the window. The test mode's text grid
/// has none.
fn zoom_now(w: i32) -> i32 {
	if sh().grid {
		100
	} else {
		view::zoom_pct(app(), w)
	}
}

/// Makes (or remakes, after the window changed size) the off-screen bitmap: the whole client area if the system will give it, else a
/// band of rows across the window (the paint then goes band by band), else nothing. A failure is not tried again until the window
/// changes size. True when the bitmap is new, covers the whole window and holds nothing yet.
fn ensure_back(wdc: u32, w: i32, h: i32) -> bool {
	let sh = sh();
	if sh.back_w == w
		&& i32::from(sh.back_ch) == h
		&& (sh.back_dc != 0 || sh.back_state == BACK_NONE)
	{
		return false;
	}
	unsafe {
		if sh.back_dc != 0 {
			SelectObject(sh.back_dc, sh.back_old);
			DeleteObject(sh.back_bmp);
			DeleteDC(sh.back_dc);
			sh.back_dc = 0;
		}
		sh.back_w = w;
		sh.back_ch = h as i16;
		sh.back_state = BACK_NONE;
		let dc = CreateCompatibleDC(wdc);
		if dc != 0 {
			let tries = [h.max(1), BAND_ROWS, BAND_ROWS / 4];
			for (i, bh) in tries.iter().copied().enumerate() {
				if i > 0 && bh >= h {
					continue;
				}
				let bmp = CreateCompatibleBitmap(wdc, w.max(1) as u32, bh as u32);
				if bmp == 0 {
					continue;
				}
				let old = SelectObject(dc, bmp);
				if old == 0 {
					DeleteObject(bmp);
					continue;
				}
				sh.back_old = old;
				sh.back_dc = dc;
				sh.back_bmp = bmp;
				sh.back_h = bh;
				sh.back_state = if i == 0 { BACK_FULL } else { BACK_BAND };
				break;
			}
			if sh.back_dc == 0 {
				DeleteDC(dc);
			}
		}
		sh.back_worst = sh.back_worst.max(sh.back_state);
	}
	sh.back_state == BACK_FULL
}

/// Handles WM_PAINT: draws the damaged part of the window off screen, then copies it to the window with one `BitBlt`, so the steps
/// of the drawing (the grey desk, the white page, the bevels, then the text) are never on the screen.
fn paint(hwnd: u32) {
	unsafe {
		let mut ps = core::mem::zeroed::<PaintStruct>();
		let wdc = BeginPaint(hwnd, np(&mut ps));
		if sh().grid {
			paint_grid(wdc);
			EndPaint(hwnd, np(&ps));
			return;
		}
		let (w, h) = client_size(hwnd);
		let r = ps.rect;
		let mut damage = Rect16::new(
			i32::from(r[0]),
			i32::from(r[1]),
			i32::from(r[2]),
			i32::from(r[3]),
		);
		if ensure_back(wdc, w, h) {
			damage = Rect16::new(0, 0, w, h);
		}
		let (back, bh) = (sh().back_dc, sh().back_h);
		if back == 0 {
			#[cfg(feature = "bench")]
			bench::painted(&damage);
			paint_into(wdc, damage, w, h);
		} else {
			// One pass for a whole-window bitmap; a band bitmap is moved down the damage a band at a time.
			let (mut y, end) = (i32::from(damage.top), i32::from(damage.bottom));
			while y < end {
				let y1 = if bh >= h { end } else { (y + bh).min(end) };
				let band = Rect16::new(i32::from(damage.left), y, i32::from(damage.right), y1);
				if bh < h {
					SetViewportOrg(back, 0, (-y) as u32);
				}
				#[cfg(feature = "bench")]
				bench::painted(&band);
				paint_into(back, band, w, h);
				#[cfg(feature = "bench")]
				bench::blitted(i32::from(band.right - band.left), y1 - y);
				BitBlt(
					wdc,
					band.left as u32,
					y as u32,
					(band.right - band.left) as u32,
					(y1 - y) as u32,
					back,
					band.left as u32,
					y as u32,
					gdi::SRCCOPY,
				);
				y = y1;
			}
			if bh < h {
				SetViewportOrg(back, 0, 0);
			}
		}
		EndPaint(hwnd, np(&ps));
	}
}

/// Draws the window into `dc`, limited to `damage`: the toolbar rows, the ruler, the page and the status bar.
fn paint_into(dc: u32, damage: Rect16, w: i32, h: i32) {
	let (app, s) = (app(), store());
	let (h0, h1) = view::rows(app);
	let tb = h0 + h1;
	let rl = if app.show_ruler() { view::RULER_H } else { 0 };
	let status = if app.show_status() {
		chrome::status_h()
	} else {
		0
	};
	let (dt, db) = (i32::from(damage.top), i32::from(damage.bottom));
	unsafe {
		let saved = SaveDC(dc);
		IntersectClipRect(
			dc,
			damage.left as u32,
			damage.top as u32,
			damage.right as u32,
			damage.bottom as u32,
		);
		if preview::is_open() {
			preview::paint(dc, damage, w, h);
			RestoreDC(dc, saved);
			return;
		}
		if tb > 0 && dt < tb {
			#[cfg(feature = "bench")]
			bench::add(bench::TOOLBAR, 1);
			chrome::paint_toolbar(dc, w, app, s);
		}
		let lay = layout(w, h, sh().hbar_on);
		if rl > 0 && dt < tb + rl && db > tb {
			let pct = zoom_now(lay.page_w);
			let (left, tw) = view::text_extent_at(app, lay.page_w, sh().hscroll, pct);
			let st = sh()
				.drag
				.map_or_else(|| view::RulerState::of(app, s), |d| d.state);
			#[cfg(feature = "bench")]
			bench::add(bench::RULER, 1);
			chrome::paint_ruler(dc, tb, w, left, tw, &st, sh().ruler_kind, pct);
		}
		let area = Rect16::new(0, tb + rl, lay.page_w, lay.page_bottom);
		if db > tb + rl && dt < lay.page_bottom {
			let pct = zoom_now(lay.page_w);
			let rows = gdi::paint_page(dc, area, damage, sh().hscroll, pct, app, s, blink_shows());
			app.set_rows(codes::total_rows(rows));
			app.set_view_height(view::log(lay.page_bottom - tb - rl, pct));
		}
		if let Some((ptop, pbottom, pw, prows)) = codes::rect(w, h, tb + rl, status) {
			if db > ptop && dt < pbottom {
				codes::paint(dc, (ptop, pbottom, pw), prows);
			}
		}
		// The page area ends where the bars are; the bars are windows of their own, and the corner box between them is drawn here.
		if let Some((cx, cy, cw, ch)) = lay.corner {
			gdi::fill(dc, cx, cy, cw, ch, gdi::FACE);
		}
		if status > 0 && db > h - status {
			#[cfg(feature = "bench")]
			bench::add(bench::STATUS, 1);
			let mut t = [0u8; 96];
			let hint = tips::hint(&mut t);
			let n = if hint == 0 {
				quill_app::status_text(app, s, &mut t)
			} else {
				hint
			};
			let mut zoom = [0u8; quill_chrome::zoom_field::ZOOM_TEXT_MAX];
			let zn = app.zoom_field_text(&mut zoom);
			chrome::paint_status(
				dc,
				h - status,
				w,
				t.get(..n).unwrap_or(&[]),
				zoom.get(..zn).unwrap_or(&[]),
				zoom_now(lay.page_w),
				app.zoom(),
			);
		}
		RestoreDC(dc, saved);
	}
	chrome::sync_combos(app, s);
}

/// Whether the page draws the caret now. A steady caret is always drawn; a blinking one only in its on phase and while the window has
/// the focus, as the system's does.
fn blink_shows() -> bool {
	let sh = sh();
	!sh.blink_ok || (sh.blink_on && sh.blink_focus)
}

/// Asks for the caret's own rectangle to be painted again, and nothing else.
fn invalidate_caret(hwnd: u32) {
	if sh().grid || preview::is_open() {
		return;
	}
	let (w, h) = client_size(hwnd);
	let lay = layout(w, h, sh().hbar_on);
	let (h0, h1) = view::rows(app());
	let top = h0 + h1 + if app().show_ruler() { view::RULER_H } else { 0 };
	let area = Rect16::new(0, top, lay.page_w, lay.page_bottom);
	let pct = zoom_now(lay.page_w);
	if let Some(r) = gdi::caret_rect(area, sh().hscroll, pct, app(), store()) {
		#[cfg(feature = "bench")]
		bench::inv(&r);
		unsafe { InvalidateRect(hwnd, gdi::fp(&r), 0) };
	}
}

/// Makes the caret solid and starts its blink over, as any key, click or command does to the system's caret. It reads the system's
/// blink time each time, so a change in Control Panel is followed by the next key. A steady caret calls nothing.
fn blink_restart(hwnd: u32) {
	let sh = sh();
	if !sh.blink_ok {
		return;
	}
	unsafe { KillTimer(hwnd, BLINK_TIMER) };
	let was_off = !sh.blink_on;
	sh.blink_on = true;
	// Zero and 0xFFFF (the system's "never") both mean a steady caret.
	let ms = if sh.blink_focus {
		unsafe { GetCaretBlinkTime() as u16 }
	} else {
		0
	};
	sh.blink_ms = if ms == 0xFFFF { 0 } else { ms };
	if sh.blink_ms > 0 {
		unsafe { SetTimer(hwnd, BLINK_TIMER, u32::from(sh.blink_ms), 0) };
	}
	if was_off {
		invalidate_caret(hwnd);
	}
}

/// The blink timer fired: shows or hides the caret. It stops itself when there is nothing to blink.
fn blink_tick(hwnd: u32) {
	let sh = sh();
	if !sh.blink_focus || sh.blink_ms == 0 || sh.grid || !app().editing() {
		unsafe { KillTimer(hwnd, BLINK_TIMER) };
		sh.blink_on = true;
		return;
	}
	sh.blink_on = !sh.blink_on;
	invalidate_caret(hwnd);
}

/// The window gained or lost the keyboard focus: the caret shows, and blinks, only with it.
fn blink_focus(hwnd: u32, focused: bool) {
	let sh = sh();
	if !sh.blink_ok {
		return;
	}
	if sh.blink_focus != focused {
		invalidate_caret(hwnd);
	}
	sh.blink_focus = focused;
	blink_restart(hwnd);
	if !focused {
		unsafe { KillTimer(hwnd, BLINK_TIMER) };
	}
}

/// A menu opened: the caret goes solid and stays so until the menu closes.
fn blink_menu_open(hwnd: u32) {
	if sh().blink_ok {
		unsafe { KillTimer(hwnd, BLINK_TIMER) };
		if !sh().blink_on {
			sh().blink_on = true;
			invalidate_caret(hwnd);
		}
	}
}

/// Asks for the page and the status bar to be painted again, and nothing above them.
fn invalidate_page(hwnd: u32) {
	let (w, h) = client_size(hwnd);
	invalidate_page_in(hwnd, w, h);
}

/// `invalidate_page` for a window whose client area is already known to be `w` by `h`.
fn invalidate_page_in(hwnd: u32, w: i32, h: i32) {
	let r = Rect16::new(0, view::chrome_height(app()), w, h);
	#[cfg(feature = "bench")]
	bench::inv(&r);
	unsafe { InvalidateRect(hwnd, gdi::fp(&r), 0) };
}

/// Asks for the status bar alone to be painted again.
fn invalidate_status(hwnd: u32) {
	if !app().show_status() {
		return;
	}
	let (w, h) = client_size(hwnd);
	let r = Rect16::new(0, h - chrome::status_h(), w, h);
	#[cfg(feature = "bench")]
	bench::inv(&r);
	unsafe { InvalidateRect(hwnd, gdi::fp(&r), 0) };
}

/// Asks for the ruler alone to be painted again.
fn invalidate_ruler(hwnd: u32) {
	if !app().show_ruler() {
		return;
	}
	let (w, _) = client_size(hwnd);
	let top = view::chrome_height(app()) - view::RULER_H;
	let r = Rect16::new(0, top, w, top + view::RULER_H);
	#[cfg(feature = "bench")]
	bench::inv(&r);
	unsafe { InvalidateRect(hwnd, gdi::fp(&r), 0) };
}

fn invalidate_all(hwnd: u32) {
	#[cfg(feature = "bench")]
	bench::inv_all();
	unsafe { InvalidateRect(hwnd, 0, 0) };
}

/// Sets both scroll bars from the document and the window: the vertical one in lines, the sideways one in pixels (hidden when the
/// page fits).
fn update_scroll(hwnd: u32) {
	if sh().grid {
		return;
	}
	let (cw, ch) = client_size(hwnd);
	update_scroll_in(hwnd, cw, ch);
}

/// `update_scroll` for a window whose client area is already known to be `cw` by `ch`.
fn update_scroll_in(hwnd: u32, cw: i32, ch: i32) {
	if sh().grid || preview::is_open() {
		return;
	}
	let (app, s) = (app(), store());
	let pct = zoom_now(layout(cw, ch, false).page_w);
	let hmax = view::hscroll_max_at(app, layout(cw, ch, false).page_w, pct).min(32000);
	let sh = sh();
	sh.hscroll = sh.hscroll.clamp(0, hmax);
	let show_h = hmax > 0;
	let changed = show_h != sh.hbar_on;
	sh.hbar_on = show_h;
	let l = layout(cw, ch, show_h);
	// The vertical bar counts page units (a page with one line still scrolls), shrunk to fit a 16-bit range.
	app.set_view_height(view::log(l.page_bottom - view::chrome_height(app), pct));
	let vmax = app.vscroll_max(s);
	let k = vscroll_k(vmax);
	let (lines, vpos) = (vmax / k, app.vscroll_pos(s) / k);
	unsafe {
		// The bars move and show only when the client area or the horizontal bar's visibility changed.
		if cw as i16 != sh.sb_cw || ch as i16 != sh.sb_ch || u8::from(show_h) != sh.sb_h {
			sh.sb_cw = cw as i16;
			sh.sb_ch = ch as i16;
			sh.sb_h = u8::from(show_h);
			let (x, y, w, h) = l.vbar;
			MoveWindow(sh.vbar, x as u32, y as u32, w as u32, h.max(0) as u32, 1);
			if let Some((x, y, w, h)) = l.hbar {
				MoveWindow(sh.hbar, x as u32, y as u32, w as u32, h as u32, 1);
			}
			ShowWindow(sh.hbar, u32::from(show_h));
		}
		let range = [lines as u16, hmax as u16];
		let pos = [vpos.min(lines) as u16, sh.hscroll as u16];
		for (i, bar) in [sh.vbar, sh.hbar].into_iter().enumerate() {
			let moved_range = range[i] != sh.sb_range[i];
			if moved_range {
				sh.sb_range[i] = range[i];
				SetScrollRange(bar, SB_CTL, 0, u32::from(range[i]), 0);
			}
			if moved_range || pos[i] != sh.sb_pos[i] {
				sh.sb_pos[i] = pos[i];
				SetScrollPos(bar, SB_CTL, u32::from(pos[i]), 1);
			}
		}
	}
	if changed {
		invalidate_all(hwnd);
	}
}

/// Scrolls sideways, when the window is narrower than the page, until the caret is in view.
fn follow_caret(hwnd: u32, cw: i32, ch: i32) {
	let (app, s) = (app(), store());
	let w = layout(cw, ch, false).page_w;
	let pct = zoom_now(w);
	if sh().grid || !app.editing() || view::hscroll_max_at(app, w, pct) == 0 {
		return;
	}
	if let Some((_, _, x)) = app.caret_xy(s) {
		let margin = quill_core::layout::to_units(app.doc().page.margin_l, view::DPI);
		let at = view::PAGE_PAD + view::dev(margin + x, pct);
		let slack = 32.min(w / 4);
		let sh = sh();
		if at - sh.hscroll < slack {
			sh.hscroll = at - slack;
		} else if at - sh.hscroll > w - slack {
			sh.hscroll = at - (w - slack);
		}
		update_scroll_in(hwnd, cw, ch);
	}
}

/// Ticks the View menu's toolbar, ruler and status bar items and the zoom now chosen, and shows or hides the boxes with the formatting row.
fn sync_chrome(hwnd: u32) {
	chrome::show_combos(app());
	unsafe {
		let menu = GetMenu(hwnd);
		if menu != 0 {
			for (id, c) in quill_app::numbered() {
				let on = match c {
					Command::Chrome(bit) => app().chrome_on(bit),
					Command::Zoom(z) => app().zoom() == z,
					Command::SpellAsYouType => app().spell_live(),
					Command::RevealCodes => app().codes_shown(),
					_ => continue,
				};
				CheckMenuItem(menu, u32::from(id), if on { 8 } else { 0 });
			}
		}
	}
}

/// The title bar: `Quill - NAME.EXT`, or `(Untitled)`.
fn retitle(hwnd: u32) {
	let mut t = [0u8; 80];
	let head = b"Quill - ";
	t[..head.len()].copy_from_slice(head);
	let mut n = head.len();
	let name = app().name();
	let shown: &[u8] = if name.is_empty() { b"(Untitled)" } else { name };
	for b in shown.iter().take(t.len() - n - 1) {
		t[n] = *b;
		n += 1;
	}
	t[n] = 0;
	// The caption is repainted by every `SetWindowText`, even for the same text, so it is set only when it changed.
	let mut hash = 0x811Cu16;
	for b in t.iter().take(n) {
		hash = (hash ^ u16::from(*b)).wrapping_mul(0x0193);
	}
	hash |= 1;
	if hash != sh().title_hash {
		sh().title_hash = hash;
		unsafe { SetWindowText(hwnd, np(t.as_ptr())) };
	}
}

/// After a key or a command: dialogs the editor asked for, help, the title, the scroll bars, and a repaint of what changed.
fn after_edit(hwnd: u32, before: u32) {
	if sh().grid {
		after(hwnd);
		return;
	}
	handle_dialogs(hwnd);
	if app().take_help() {
		open_help(hwnd);
	}
	retitle(hwnd);
	let scrolled = sh().hscroll;
	// A key does not change the window's size: it is asked for once.
	let (cw, ch) = client_size(hwnd);
	update_scroll_in(hwnd, cw, ch);
	follow_caret(hwnd, cw, ch);
	if before != view::signature(app(), store()) || scrolled != sh().hscroll {
		invalidate_all(hwnd);
	} else {
		invalidate_page_in(hwnd, cw, ch);
	}
	if app().quit() {
		unsafe { DestroyWindow(hwnd) };
	}
}

/// A key from a message: `held` when the system says the key was already down, which only the keys that repeat act on.
fn press_held(hwnd: u32, k: Key, held: bool) {
	if held && !app().key_repeats(k) {
		return;
	}
	press(hwnd, k);
}

fn press(hwnd: u32, k: Key) {
	blink_restart(hwnd);
	let before = view::signature(app(), store());
	app().key(store(), &mut Win16Files, k);
	after_edit(hwnd, before);
	spell_arm(hwnd);
}

/// Runs a command from the menu or the toolbar.
/// Tells the editor today's date, written in the short date format of WIN.INI's `[intl]` section (`sShortDate`), for the Date field.
/// The text of a Date field (3) or a Time field (5) as WIN.INI's `[intl]` section and the DOS clock say it now: `sShortDate`; or
/// `iTime` (1 for the 24-hour clock), `sTime`, `s1159` and `s2359`. Everything is on the stack, so the data segment does not grow
/// (the defaults are empty strings, and `datefmt` reads an empty setting as its default). Returns how many bytes of `out` it wrote.
#[inline(never)]
pub fn clock_text(kind: u32, out: &mut [u8; 32]) -> usize {
	let mut fmt = [0u8; 24];
	let get = |key: u32, buf: &mut [u8; 24]| -> usize {
		gdi::profile_string(cs!("intl"), Some(key), cs!(""), buf).min(23)
	};
	if kind == 3 {
		let (y, m, d) = w16::dos_date();
		let n = get(cs!("sShortDate"), &mut fmt);
		return quill_app::datefmt::format(
			fmt.get(..n).unwrap_or(&[]),
			u32::from(y),
			u32::from(m),
			u32::from(d),
			out,
		);
	}
	let (h, m) = w16::dos_time();
	let n = get(cs!("iTime"), &mut fmt);
	let h24 = fmt.first() == Some(&b'1') && n > 0;
	let mut sep = [0u8; 24];
	let mut am = [0u8; 24];
	let mut pm = [0u8; 24];
	let (ns, na, np_) = (
		get(cs!("sTime"), &mut sep),
		get(cs!("s1159"), &mut am),
		get(cs!("s2359"), &mut pm),
	);
	quill_app::datefmt::format_time(
		u32::from(h),
		u32::from(m),
		h24,
		sep.get(..ns).unwrap_or(&[]),
		am.get(..na).unwrap_or(&[]),
		pm.get(..np_).unwrap_or(&[]),
		out,
	)
}

/// Gives the editor today's date and the time, for the fields it prints and shows (the window draws a field from `clock_text`).
#[inline(never)]
pub fn set_clock() {
	let mut buf = [0u8; 32];
	for kind in [3u32, 5] {
		let n = clock_text(kind, &mut buf);
		if let Ok(text) = core::str::from_utf8(buf.get(..n).unwrap_or(&[])) {
			if kind == 3 {
				app().set_print_date(text);
			} else {
				app().set_print_time(text);
			}
		}
	}
}

/// After a zoom change (W16-80, CORE-141): brings the scroll position back inside the range the new zoom has, and when the whole of
/// the caret's sheet fits in the page area shows that sheet from its top (CORE-233) instead of wherever the old
/// zoom left it. A sheet that does not fit keeps its place, held between 0 and the new range.
#[inline(never)]
fn fit_view_to_page(hwnd: u32) {
	if sh().grid {
		return;
	}
	// The view's height is the new zoom's only once the bars have been laid out for it.
	update_scroll(hwnd);
	let (app, s) = (app(), store());
	let keep = app.vscroll_pos(s);
	let mut want = keep;
	if let Some((_, line, _)) = app.caret_xy(s) {
		let g = view::PageGeom::of(app, s);
		// What shows of a sheet when its top is `PAGE_TOP` below the area's top: the gap, the sheet and its shadow.
		let shows = view::PAGE_TOP + g.page_h + view::SHEET_SHADOW;
		if shows <= app.vscroll_view() {
			// The scroll position's zero is the top of the first sheet.
			want = (i32::from(line.page as i16) - 1) * (g.page_h + view::PAGE_GAP);
		}
	}
	app.set_vscroll_pos(s, want);
	update_scroll(hwnd);
}

fn run_command(hwnd: u32, c: Command) {
	blink_restart(hwnd);
	if c == Command::Preview {
		preview::open(hwnd);
		return;
	}
	// Printing is asked about over the preview; anything else leaves it first.
	if !matches!(c, Command::Print | Command::PrintSetup) {
		preview::close(hwnd);
	}
	if matches!(c, Command::Field(3 | 5)) {
		set_clock();
	}
	let before = view::signature(app(), store());
	if matches!(c, Command::ZoomIn | Command::ZoomOut) {
		// The same step the buttons take, from the zoom shown now (which for Page Width depends on the window).
		app().set_shown_zoom(zoom_now(page_w(hwnd)));
	}
	if c == Command::PrintSetup {
		// The common dialog's setup page: the printer and the paper.
		dialogs::print_dialog(hwnd, true);
	} else {
		app().command(store(), &mut Win16Files, c);
	}
	if matches!(
		c,
		Command::Chrome(_)
			| Command::Zoom(_)
			| Command::ZoomIn
			| Command::ZoomOut
			| Command::SpellAsYouType
			| Command::RevealCodes
	) {
		// The bars are moved only when the window or the horizontal bar changed: a pane that came or went changes the page's height too.
		sh().sb_cw = -1;
		if matches!(c, Command::Zoom(_) | Command::ZoomIn | Command::ZoomOut) {
			fit_view_to_page(hwnd);
		}
		sync_chrome(hwnd);
		invalidate_all(hwnd);
	}
	after_edit(hwnd, before);
	spell_arm(hwnd);
}

// ---- Check Spelling as You Type (W16-21) -----------------------------------------------------------------------------------------

/// A key, a click, a scroll or a command was handled: the scan starts again after 300 ms of quiet. Nothing is armed while the setting
/// is off, so a build that never turns it on pays one comparison.
#[inline(never)]
fn spell_arm(hwnd: u32) {
	if !app().spell_live() || sh().grid || preview::is_open() || !app().editing() {
		return;
	}
	sh().spell_fresh = true;
	unsafe { SetTimer(hwnd, SPELL_TIMER, 300, 0) };
}

/// The timer fired: tells the scanner which lines show, checks a few words, paints again the lines whose marks changed, and asks for
/// the next batch while there is more to do.
#[inline(never)]
fn spell_tick(hwnd: u32) {
	if !app().spell_live() || sh().grid || !app().editing() {
		unsafe { KillTimer(hwnd, SPELL_TIMER) };
		return;
	}
	let area = page_area(hwnd);
	let pct = zoom_now(page_w(hwnd));
	if core::mem::take(&mut sh().spell_fresh) {
		let (lo, hi) = gdi::visible_span(area, pct, app(), store());
		app().spell_set_view(lo, hi);
	}
	if !app().spell_live_ready(store(), &mut Win16Files) {
		unsafe { KillTimer(hwnd, SPELL_TIMER) };
		return;
	}
	let more = app().spell_idle(store(), SPELL_WORDS);
	if let Some((lo, hi)) = app().spell_take_changed() {
		if let Some(r) = gdi::range_rect(area, pct, app(), store(), lo, hi) {
			unsafe { InvalidateRect(hwnd, gdi::fp(&r), 0) };
		}
	}
	unsafe {
		if more {
			SetTimer(hwnd, SPELL_TIMER, 55, 0);
		} else {
			KillTimer(hwnd, SPELL_TIMER);
		}
	}
}

/// The right button went down at (`x`, `y`), or Shift+F10 was pressed (`at` is `None`: the caret's place): over a misspelt word a
/// pop-up menu of up to five suggestions, Ignore All and Add to Dictionary. Windows 3.1 has no `TPM_RETURNCMD` and no
/// `WM_CONTEXTMENU`, so the choice comes back as a `WM_COMMAND` with an id from `ID_SPELL`, and `spell_choose` carries it out.
#[inline(never)]
fn spell_menu(hwnd: u32, at: Option<(i32, i32)>) {
	if sh().grid || preview::is_open() || !app().spell_live() || !app().editing() {
		return;
	}
	let (app, s) = (app(), store());
	let (pos, x, y) = match at {
		Some((x, y)) => {
			if y < view::chrome_height(app) || y >= i32::from(page_area(hwnd).bottom) {
				return;
			}
			let (px, py, stride) = to_page(hwnd, x, y);
			(app.pos_at_point(s, px, py, stride), x, y)
		}
		None => {
			let area = page_area(hwnd);
			let Some(r) = gdi::caret_rect(area, sh().hscroll, zoom_now(page_w(hwnd)), app, s)
			else {
				return;
			};
			(app.caret(), i32::from(r.left), i32::from(r.bottom))
		}
	};
	let Some((lo, _)) = app.spell_mark_at(s, pos) else {
		return;
	};
	sh().spell_at = lo;
	let sg = app.spell_suggestions_at(s, lo);
	unsafe {
		let menu = CreatePopupMenu();
		for i in 0..sg.len().min(5) {
			let Some(c) = sg.get(i) else { continue };
			let mut text = [0u8; 40];
			let n = usize::from(c.len).min(text.len() - 1);
			text[..n].copy_from_slice(c.text.get(..n).unwrap_or(&[]));
			AppendMenu(menu, MF_STRING, ID_SPELL + i as u32, np(text.as_ptr()));
		}
		if sg.is_empty() {
			AppendMenu(menu, MF_STRING | 1, 0, cs!("(No suggestions)"));
		}
		AppendMenu(menu, MF_SEPARATOR, 0, 0);
		AppendMenu(menu, MF_STRING, ID_SPELL_IGNORE, cs!("Ignore All"));
		AppendMenu(menu, MF_STRING, ID_SPELL_ADD, cs!("Add to Dictionary"));
		let mut p = [x as i16, y as i16];
		ClientToScreen(hwnd, np(p.as_mut_ptr()));
		// TPM_RIGHTBUTTON. The menu is modal; the id of the item comes to the window as a WM_COMMAND.
		TrackPopupMenu(menu, 2, p[0] as u16 as u32, p[1] as u16 as u32, 0, hwnd, 0);
		DestroyMenu(menu);
	}
}

/// The pop-up menu's choice: replaces the word with the suggestion, or ignores or adds it. The word is found again from the position the
/// menu was opened on, so no suggestion text is kept between the menu and its answer.
#[inline(never)]
fn spell_choose(hwnd: u32, id: u32) {
	let (app, s, lo) = (app(), store(), sh().spell_at);
	let done = match id {
		ID_SPELL_IGNORE => app.spell_ignore_at(s, lo),
		ID_SPELL_ADD => app.spell_add_at(s, &mut Win16Files, lo),
		_ => {
			let sg = app.spell_suggestions_at(s, lo);
			sg.get((id - ID_SPELL) as usize).is_some_and(|c| {
				let with = c.text.get(..usize::from(c.len)).unwrap_or(&[]);
				app.spell_replace_at(s, lo, with)
			})
		}
	};
	if done {
		let before = view::signature(app, s);
		after_edit(hwnd, before);
		invalidate_all(hwnd);
		spell_arm(hwnd);
	}
}

/// Writes a recovery copy of the document when it has unsaved work: beside the original, or in the central folder for a document with
/// no name (`recovery_dir`).
#[inline(never)]
pub(crate) fn write_recovery() {
	app().save_recovery(store(), &mut Win16Files, Why::EndOfSession);
}

/// Shows the dialogs the editor asked for (`dialogs.rs`).
fn handle_dialogs(hwnd: u32) {
	dialogs::handle(hwnd);
}

/// "Save the changes to NAME before ...?" for the unsaved-changes question.
fn confirm_text(c: Command, out: &mut [u8; 120]) -> usize {
	let name = app().name();
	let shown: &[u8] = if name.is_empty() { b"(Untitled)" } else { name };
	let what: &[u8] = match c {
		Command::Exit => b" before Quill closes?",
		Command::Open => b" before another document opens?",
		_ => b" before a new document starts?",
	};
	let mut n = 0;
	for part in [&b"Save the changes to "[..], shown, what] {
		for b in part {
			if n + 1 < out.len() {
				out[n] = *b;
				n += 1;
			}
		}
	}
	n
}

/// Opens QUILL.HLP (beside the program, from GetModuleFileName) in WinHelp at its contents.
fn open_help(hwnd: u32) {
	const HELP_CONTENTS: u32 = 3;
	let mut path = [0u8; 120];
	unsafe {
		let here = &*core::ptr::addr_of!(HERE);
		let n = HERE_LEN.min(here.len());
		path[..n].copy_from_slice(&here[..n]);
		let name = b"QUILL.HLP\0";
		if n + name.len() <= path.len() {
			path[n..n + name.len()].copy_from_slice(name);
			WinHelp(hwnd, path.as_ptr() as u32, HELP_CONTENTS, 0);
		}
	}
}

/// After a key in the test mode: help, a repaint of everything, and the end of the program when the editor is done.
fn after(hwnd: u32) {
	unsafe {
		if app().take_help() {
			open_help(hwnd);
		}
		#[cfg(feature = "bench")]
		bench::inv_all();
		InvalidateRect(hwnd, 0, 0);
		if app().quit() {
			DestroyWindow(hwnd);
		}
	}
}

fn map_vk(vk: u32, shift: bool, ctrl: bool) -> Option<Key> {
	let dir = |d: Dir, plain: Key| if shift { Key::Select(d) } else { plain };
	Some(match vk {
		0x25 => dir(Dir::Left, Key::Left),
		0x27 => dir(Dir::Right, Key::Right),
		0x26 => dir(Dir::Up, Key::Up),
		0x28 => dir(Dir::Down, Key::Down),
		0x24 if ctrl => Key::CtrlHome,
		0x23 if ctrl => Key::CtrlEnd,
		0x24 => dir(Dir::Home, Key::Home),
		0x23 => dir(Dir::End, Key::End),
		0x21 => dir(Dir::PageUp, Key::PageUp),
		0x22 => dir(Dir::PageDown, Key::PageDown),
		0x2E => Key::Delete,
		0x2D => Key::Insert,
		0x70..=0x7B => Key::F((vk - 0x6F) as u8),
		_ => return None,
	})
}

// ---- the mouse and the scroll bars ---------------------------------------------------------------------------------------------

fn mouse_down(hwnd: u32, x: i32, y: i32, shift: bool) {
	if sh().grid || preview::is_open() {
		return;
	}
	blink_restart(hwnd);
	spell_arm(hwnd);
	let (app, s) = (app(), store());
	if let Some(part) = zoom_part_at(hwnd, x, y) {
		sh().zoom_down = Some(part);
		unsafe { SetCapture(hwnd) };
		return;
	}
	let (h0, h1) = view::rows(app);
	if y < h0 + h1 {
		if let Some((b, top)) = view::button_at(app, x, y) {
			match b.act {
				Act::Cmd(c) => run_command(hwnd, c),
				Act::Colour => chrome::colour_menu(hwnd, b.x, top + view::TB_H),
			}
		}
		return;
	}
	let chrome_h = view::chrome_height(app);
	if app.show_ruler() && y < chrome_h {
		let w = page_w(hwnd);
		let pct = zoom_now(w);
		let (left, tw) = view::text_extent_at(app, w, sh().hscroll, pct);
		let st = view::RulerState::of(app, s);
		let before = view::signature(app, s);
		match view::ruler_hit_at(x, y, h0 + h1, (left, tw), &st, 22, pct) {
			Some(Hit::Kind) => sh().ruler_kind = (sh().ruler_kind + 1) % 4,
			Some(Hit::Scale(t)) => app.add_tab(s, view::snap(t), sh().ruler_kind),
			Some(hit) => {
				sh().drag = Some(view::Drag {
					hit,
					state: st,
					start: st,
				});
				unsafe { SetCapture(hwnd) };
			}
			None => {}
		}
		invalidate_ruler(hwnd);
		if before != view::signature(app, s) {
			invalidate_all(hwnd);
		}
		return;
	}
	let area = page_area(hwnd);
	if y >= i32::from(area.bottom) {
		return;
	}
	if picture_down(hwnd, x, y, shift) {
		return;
	}
	if let Some((line, tx)) = gdi::hit(app, s, area, sh().hscroll, zoom_now(page_w(hwnd)), x, y) {
		let before = view::signature(app, s);
		app.click(s, line, tx, shift);
		sh().selecting = true;
		unsafe { SetCapture(hwnd) };
		if before != view::signature(app, s) {
			invalidate_all(hwnd);
		} else {
			invalidate_page(hwnd);
		}
	}
}

/// The point of the page the window's (`x`, `y`) is over, in the layout's own space where the core's hit tests work: page units from
/// the first sheet's top left corner, with the distance from one sheet's top to the next.
fn to_page(hwnd: u32, x: i32, y: i32) -> (i32, i32, i32) {
	let (app, s) = (app(), store());
	let area = page_area(hwnd);
	let aw = i32::from(area.right - area.left);
	let pct = zoom_now(page_w(hwnd));
	let x0 = view::page_x0(aw, view::dev(view::page_width(app), pct), sh().hscroll);
	let g = view::PageGeom::of(app, s);
	(
		view::log(x - i32::from(area.left) - x0, pct),
		view::log(y - i32::from(area.top), pct) + g.top - view::PAGE_TOP,
		g.page_h + view::PAGE_GAP,
	)
}

/// The stock sizing pointer for the window's pixel (`x`, `y`): the arrow of the handle held, or of the selected picture's handle under the
/// pointer. None everywhere else, where the class pointer stands.
fn size_cursor(hwnd: u32, x: i32, y: i32) -> Option<u32> {
	use quill_app::picture_geom::{HANDLE, SLOP, SizeAxis};
	let axis = if let Some(d) = sh().pic_drag {
		d.handle().axis()
	} else {
		if sh().grid || preview::is_open() {
			return None;
		}
		let area = page_area(hwnd);
		if x < i32::from(area.left)
			|| x >= i32::from(area.right)
			|| y < i32::from(area.top)
			|| y >= i32::from(area.bottom)
		{
			return None;
		}
		let pct = zoom_now(page_w(hwnd));
		let (px, py, stride) = to_page(hwnd, x, y);
		let size = (view::log(HANDLE, pct).max(1), view::log(SLOP, pct));
		app().picture_handle_axis(store(), (px, py, stride), size)?
	};
	Some(match axis {
		SizeAxis::Horizontal => 32644,
		SizeAxis::Vertical => 32645,
		SizeAxis::DiagonalDown => 32642,
		SizeAxis::DiagonalUp => 32643,
	})
}

/// A press on a picture: a handle of the selected one is taken (the drag sizes the picture), or the picture becomes the selection. The
/// handle and its slop are a few screen pixels whatever the zoom, so they are turned into page units. True when the press was used.
fn picture_down(hwnd: u32, x: i32, y: i32, shift: bool) -> bool {
	use quill_app::picture_geom::{HANDLE, PicPress, SLOP};
	let (app, s) = (app(), store());
	let pct = zoom_now(page_w(hwnd));
	let (px, py, stride) = to_page(hwnd, x, y);
	let size = (view::log(HANDLE, pct).max(1), view::log(SLOP, pct));
	match app.press_picture(s, (px, py, stride), size, shift) {
		PicPress::Miss => false,
		PicPress::Selected => {
			sh().selecting = false;
			invalidate_page(hwnd);
			invalidate_status(hwnd);
			true
		}
		PicPress::Handle(d) => {
			sh().pic_drag = Some(d);
			unsafe { SetCapture(hwnd) };
			true
		}
	}
}

/// The pointer moved with a handle held: the picture takes the size the handle's new place gives.
fn picture_drag(hwnd: u32, mut d: quill_app::picture_geom::HandleDrag, x: i32, y: i32) {
	let (app, s) = (app(), store());
	let (px, py, _) = to_page(hwnd, x, y);
	let shift = unsafe { GetKeyState(0x10) } & 0x8000 != 0;
	d.moved(app, s, px, py, shift);
	sh().pic_drag = Some(d);
	retitle(hwnd);
	update_scroll(hwnd);
	invalidate_page(hwnd);
	invalidate_status(hwnd);
}

fn mouse_move(hwnd: u32, x: i32, y: i32) {
	if preview::is_open() {
		return;
	}
	let (app, s) = (app(), store());
	if let Some(d) = sh().pic_drag {
		picture_drag(hwnd, d, x, y);
		return;
	}
	if let Some(mut d) = sh().drag {
		let w = page_w(hwnd);
		let pct = zoom_now(w);
		let (left, tw) = view::text_extent_at(app, w, sh().hscroll, pct);
		view::drag_to_at(&mut d, x, left, tw, pct);
		sh().drag = Some(d);
		invalidate_ruler(hwnd);
		return;
	}
	if !sh().selecting {
		return;
	}
	// Dragging past the top or the bottom of the page scrolls 16 pixels at a time.
	let area = page_area(hwnd);
	let pct = zoom_now(page_w(hwnd));
	let (top, bottom) = (i32::from(area.top), i32::from(area.bottom));
	if y < top {
		app.vscroll_by(s, -view::log(LINE_PX, pct));
	} else if y >= bottom {
		app.vscroll_by(s, view::log(LINE_PX, pct));
	}
	let y = y.clamp(top, bottom - 1);
	if let Some((line, tx)) = gdi::hit(app, s, area, sh().hscroll, pct, x, y) {
		app.drag_select_line(s, line, tx);
		update_scroll(hwnd);
		invalidate_page(hwnd);
	}
}

/// Which part of the zoom control, if any, the point (`x`, `y`) in the client area is on.
pub(crate) fn zoom_part_at(hwnd: u32, x: i32, y: i32) -> Option<ZoomPart> {
	if !app().show_status() || sh().grid {
		return None;
	}
	let (w, h) = client_size(hwnd);
	if y < h - chrome::status_h() || y >= h {
		return None;
	}
	chrome::zoom_layout(w)?.hit(x)
}

/// The left button went up: when it went down on a part of the zoom control and is still over it, the box opens the list of levels
/// above it and a button steps to the next level down or up.
fn mouse_up(hwnd: u32, x: i32, y: i32) {
	if preview::is_open() {
		return;
	}
	let (app, s) = (app(), store());
	if let Some(down) = sh().zoom_down.take() {
		unsafe { ReleaseCapture() };
		if zoom_part_at(hwnd, x, y) == Some(down) {
			let (w, h) = client_size(hwnd);
			match down {
				ZoomPart::Field => {
					let right = chrome::zoom_layout(w).map_or(w, |l| l.field.1);
					chrome::zoom_menu(
						hwnd,
						right,
						h - chrome::status_h(),
						app.zoom_field_current(),
					);
				}
				ZoomPart::Minus | ZoomPart::Plus => {
					let shown = zoom_now(page_w(hwnd));
					if let Some(c) = zoom_step(shown, down == ZoomPart::Plus) {
						run_command(hwnd, c);
					}
				}
				// Page Width, unless it is already (the button is greyed).
				ZoomPart::Reset => {
					if reset_live(app.zoom()) {
						run_command(hwnd, Command::Zoom(0));
					}
				}
			}
		}
		return;
	}
	sh().selecting = false;
	unsafe { ReleaseCapture() };
	// A handle let go: whatever the drag changed is one undo step.
	if let Some(d) = sh().pic_drag.take() {
		d.release(app);
		update_scroll(hwnd);
		invalidate_all(hwnd);
		return;
	}
	let Some(mut d) = sh().drag.take() else {
		return;
	};
	let w = page_w(hwnd);
	let pct = zoom_now(w);
	let (left, tw) = view::text_extent_at(app, w, sh().hscroll, pct);
	view::drag_to_at(&mut d, x, left, tw, pct);
	if matches!(d.hit, Hit::First | Hit::Left | Hit::Both | Hit::Right) {
		app.set_indents(s, d.state.left, d.state.first - d.state.left, d.state.right);
	}
	invalidate_all(hwnd);
}

/// How many pixels of the page one step of the vertical bar stands for: the largest whole number that brings the range under 30,000
/// (a Windows 3 bar holds 16 bits).
fn vscroll_k(vmax: i32) -> i32 {
	vmax / 30000 + 1
}

/// What an arrow of the vertical bar moves, in pixels.
const LINE_PX: i32 = view::SCROLL_LINE;

/// A scroll bar message: `code` is what the user did and `thumb` where the box is.
fn scroll_bar(hwnd: u32, vertical: bool, code: u32, thumb: u32) {
	spell_arm(hwnd);
	let (app, s) = (app(), store());
	if vertical {
		// The bar stands on page units: an arrow moves 16 pixels of the screen and a page is the window less two arrows' worth.
		let area = page_area(hwnd);
		let pct = zoom_now(page_w(hwnd));
		let line = view::log(LINE_PX, pct);
		let page = (view::log(i32::from(area.bottom - area.top), pct) - 2 * line).max(line);
		let (now, vmax) = (app.vscroll_pos(s), app.vscroll_max(s));
		let to = match code {
			0 => now - line,
			1 => now + line,
			2 => now - page,
			3 => now + page,
			4 | 5 => (thumb as i32).saturating_mul(vscroll_k(vmax)),
			6 => 0,
			7 => vmax,
			_ => return,
		};
		app.set_vscroll_pos(s, to);
		update_scroll(hwnd);
		invalidate_page(hwnd);
	} else {
		let w = page_w(hwnd);
		let now = sh().hscroll;
		let to = match code {
			0 => now - 16,
			1 => now + 16,
			2 => now - w,
			3 => now + w,
			4 | 5 => thumb as i32,
			6 => 0,
			7 => i32::MAX / 2,
			_ => return,
		};
		sh().hscroll = to;
		update_scroll(hwnd);
		if sh().hscroll != now {
			invalidate_ruler(hwnd);
			invalidate_page(hwnd);
		}
	}
}

/// A face, size or style was chosen in one of the boxes.
fn combo_changed(hwnd: u32, id: u32) {
	let (app, s) = (app(), store());
	if id == chrome::ID_STYLE {
		if let Some(at) = chrome::chosen_index(id) {
			app.apply_style(s, at);
		}
	} else {
		let mut buf = [0u8; 40];
		if let Some(n) = chrome::choice(id, &mut buf) {
			let text = buf.get(..n).unwrap_or(&[]);
			if id == chrome::ID_FACE {
				app.set_face(s, text, view::family_of(text));
			} else {
				let pts = text.iter().fold(0u16, |v, b| {
					if b.is_ascii_digit() {
						v.saturating_mul(10).saturating_add(u16::from(b - b'0'))
					} else {
						v
					}
				});
				if pts > 0 {
					app.set_size(s, pts * 2);
				}
			}
		}
	}
	unsafe { SetFocus(hwnd) };
	invalidate_all(hwnd);
}

// ---- the script ----------------------------------------------------------------------------------------------------------------

/// The script text lives in a block of global memory, read a word at a time, so the data segment keeps its room for the stack.
struct Play {
	text: u32,
	len: usize,
	at: usize,
	frames: u32,
	out: u32,
	/// The far address of the 512-byte staging buffer for the screen dump (after the script, in the same block of global memory).
	stage: u32,
	staged: usize,
}

/// The staging buffer's size, and where it starts in the script's block.
const STAGE: usize = 512;
const SCRIPT_MAX: usize = 16384;

static mut PLAY: Option<Play> = None;

impl Play {
	fn put(&mut self, data: &[u8]) {
		let mut rest = data;
		while !rest.is_empty() {
			if self.staged == STAGE {
				self.flush();
			}
			let n = rest.len().min(STAGE - self.staged);
			let (now, later) = rest.split_at(n);
			unsafe { far_write(self.stage + self.staged as u32, now.as_ptr(), n) };
			self.staged += n;
			rest = later;
		}
	}

	fn flush(&mut self) {
		if self.staged > 0 {
			unsafe { _lwrite_far(self.out, self.stage, self.staged as u32) };
			self.staged = 0;
		}
	}

	fn snapshot(&mut self) {
		let mut g = Grid::<25>::new(0);
		quill_app::draw(app(), store(), &mut g);
		self.frames += 1;
		let n = self.frames;
		g.dump_bytes(n, &mut |piece| self.put(piece));
	}

	fn byte(&self, at: usize) -> u8 {
		if at >= self.len {
			return 0;
		}
		far_byte(self.text, at as u32)
	}

	/// The next word of the script (comments and blanks skipped) in `w`, and its length; 0 at the end.
	fn word(&mut self, w: &mut [u8; 24]) -> usize {
		loop {
			let b = self.byte(self.at);
			if self.at >= self.len {
				return 0;
			}
			if b == b'#' {
				while self.at < self.len && self.byte(self.at) != b'\n' {
					self.at += 1;
				}
			} else if b <= b' ' {
				self.at += 1;
			} else {
				break;
			}
		}
		let mut n = 0;
		while self.at < self.len {
			let b = self.byte(self.at);
			if b <= b' ' {
				break;
			}
			if n < w.len() {
				w[n] = b;
				n += 1;
			}
			self.at += 1;
		}
		n
	}
}

static mut CRUMBS_MADE: bool = false;

/// A breadcrumb for debugging: the text, and the segment registers, stack pointer, flags and the high half of ESP, appended to
/// CRUMBS.LOG with the file closed again at once (an unflushed file is lost when the task faults).
fn crumb(what: &[u8]) {
	unsafe {
		let mut buf = [0u8; 128];
		c_name(b"CRUMBS.LOG", &mut buf);
		let h = if CRUMBS_MADE {
			let h = _lopen(buf.as_ptr() as u32, 1);
			if h != HFILE_ERROR {
				_llseek(h, 0, 2);
			}
			h
		} else {
			CRUMBS_MADE = true;
			_lcreat(buf.as_ptr() as u32, 0)
		};
		if h == HFILE_ERROR {
			return;
		}
		let (es, ds, ss, sp): (u16, u16, u16, u16);
		core::arch::asm!("mov {0:x}, es", "mov {1:x}, ds", "mov {2:x}, ss", "mov {3:x}, sp", out(reg) es, out(reg) ds, out(reg) ss, out(reg) sp, options(nomem, nostack));
		let fl: u16;
		core::arch::asm!("pushf", "pop {0:x}", out(reg) fl, options(nomem));
		let esp_hi: u16;
		core::arch::asm!("mov {0:e}, esp", "shr {0:e}, 16", out(reg) esp_hi, options(nomem, nostack));
		let mut line = [0u8; 64];
		let mut n = 0;
		for b in what {
			line[n] = *b;
			n += 1;
		}
		for v in [es, ds, ss, sp, fl, esp_hi] {
			line[n] = b' ';
			n += 1;
			for i in (0..4).rev() {
				let d = ((v >> (i * 4)) & 15) as u8;
				line[n] = if d < 10 { b'0' + d } else { b'A' + d - 10 };
				n += 1;
			}
		}
		line[n] = b'\n';
		n += 1;
		_lwrite(h, line.as_ptr() as u32, n as u32);
		_lclose(h);
	}
}

fn sp() -> u32 {
	let v: u16;
	unsafe { core::arch::asm!("mov {0:x}, sp", out(reg) v, options(nomem, nostack)) };
	u32::from(v)
}

fn trace(pl: &mut Play, what: &[u8], v: u32) {
	let mut line = [0u8; 40];
	let mut n = 0;
	for b in what {
		line[n] = *b;
		n += 1;
	}
	for i in (0..4).rev() {
		let d = ((v >> (i * 4)) & 15) as u8;
		line[n] = if d < 10 { b'0' + d } else { b'A' + d - 10 };
		n += 1;
	}
	line[n] = b'\n';
	n += 1;
	unsafe { _lwrite(pl.out, line.as_ptr() as u32, n as u32) };
}

fn play(hwnd: u32) {
	let Some(pl) = (unsafe { (*core::ptr::addr_of_mut!(PLAY)).as_mut() }) else {
		return;
	};
	unsafe { KillTimer(hwnd, 1) };
	if pl.frames == 0 {
		pl.snapshot();
	}
	let mut w = [0u8; 24];
	loop {
		let n = pl.word(&mut w);
		if n == 0 {
			break;
		}
		let word = &w[..n];
		if word[0] == b'@' {
			// `@open` and `@copy` take a name: the first was handled before the run, and neither is a key.
			if word == b"@open" || word == b"@copy" {
				pl.word(&mut w);
			}
			continue;
		}
		let Some(k) = core::str::from_utf8(word)
			.ok()
			.and_then(quill_app::script::parse_token)
		else {
			continue;
		};
		app().key(store(), &mut Win16Files, k);
		pl.snapshot();
		if app().quit() {
			break;
		}
	}
	save_settings();
	write_stack_log();
	pl.put(b"=== end ===\n");
	pl.flush();
	unsafe { _lclose(pl.out) };
	unsafe { PLAY = None };
	after(hwnd);
	unsafe { DestroyWindow(hwnd) };
}

/// Writes STACK.LOG: how much of the stack the run used and how much it had.
fn write_stack_log() {
	let (top, low) = unsafe { (store::TOP_SP, store::MIN_SP) };
	let used = u32::from(top.saturating_sub(low));
	let log = w16::log();
	let margin = u32::from(low.saturating_sub(store::stack_floor()));
	log.s("stack used ")
		.dec(used)
		.s(" of ")
		.dec(STACK_SIZE)
		.s(" margin ")
		.dec(margin)
		.s(" top ")
		.hex(u32::from(top), 4)
		.s(" low ")
		.hex(u32::from(low), 4);
	// How often the 32-bit stack alias followed the data segment to a new place, and the two stack selectors.
	let (ss16, ss32) = w16::stack_selectors();
	log.s(" moves ")
		.dec(w16::stack_moves())
		.s(" ss ")
		.hex(ss16, 4)
		.s("/")
		.hex(ss32, 4)
		.nl();
	let sh = sh();
	log.s("back ")
		.s(match sh.back_worst {
			BACK_FULL => "full ",
			BACK_BAND => "band ",
			_ => "none ",
		})
		.dec(sh.back_w as u32)
		.s("x")
		.dec(sh.back_h as u32)
		.nl();
	let mut buf = [0u8; 128];
	c_name(b"STACK.LOG", &mut buf);
	write_file(buf.as_ptr(), log.bytes());
}

/// Reads the script `name` into a block of global memory. Applies `@mono`, and returns the block, its length and the file `@open` names.
#[inline(never)]
fn load_script(name: &[u8]) -> Option<(u32, usize, [u8; 32], usize)> {
	let mut src = Win16Files.open(name)?;
	let h = unsafe { GlobalAlloc(0x0042, (SCRIPT_MAX + STAGE) as u32) } as u16;
	if h == 0 {
		return None;
	}
	let far_ptr = unsafe { GlobalLock(u32::from(h)) };
	let mut len = 0usize;
	let mut buf = [0u8; 256];
	loop {
		let got = src.read(&mut buf);
		if got == 0 || len + got > SCRIPT_MAX {
			break;
		}
		unsafe { far_write(far_ptr + len as u32, buf.as_ptr(), got) };
		len += got;
	}
	// A pass over the words for the directives.
	let mut pl = Play {
		text: far_ptr,
		len,
		at: 0,
		frames: 0,
		out: 0,
		stage: far_ptr + SCRIPT_MAX as u32,
		staged: 0,
	};
	let mut opened = ([0u8; 32], 0usize);
	let mut w = [0u8; 24];
	loop {
		let n = pl.word(&mut w);
		if n == 0 {
			break;
		}
		if &w[..n] == b"@mono" {
			app().set_scheme(Scheme::Mono);
		} else if &w[..n] == b"@open" {
			let m = pl.word(&mut w);
			opened.0[..m].copy_from_slice(&w[..m]);
			opened.1 = m;
		}
	}
	Some((far_ptr, len, opened.0, opened.1))
}

// ---- the window ----------------------------------------------------------------------------------------------------------------

fn lo16(v: u32) -> i32 {
	i32::from(v as u16 as i16)
}

fn hi16(v: u32) -> i32 {
	i32::from((v >> 16) as u16 as i16)
}

/// The window procedure of a diagnostics build: `wnd_proc` between two checks of the picture slots and the stack alias.
#[cfg(feature = "diag")]
extern "C" fn wnd_proc_checked(hwnd: u32, msg: u32, wparam: u32, lparam: u32) -> u32 {
	diag::check(msg);
	let r = wnd_proc(hwnd, msg, wparam, lparam);
	diag::check(0x1_0000 | msg);
	r
}

extern "C" fn wnd_proc(hwnd: u32, msg: u32, wparam: u32, lparam: u32) -> u32 {
	unsafe {
		match msg {
			WM_PAINT => {
				paint(hwnd);
				0
			}
			// Every pixel of the client area is painted from the off-screen picture, so the system never erases it first.
			WM_ERASEBKGND => 1,
			WM_KEYDOWN => {
				tips::dismiss();
				if preview::is_open() {
					preview::key(hwnd, wparam);
					return 0;
				}
				// Bit 30 of lParam is set when the key was already down: the system's auto-repeat of a held key.
				let held = lparam & 0x4000_0000 != 0;
				let ctrl = GetKeyState(0x11) & 0x8000 != 0;
				// Shift changes what only Ctrl shortcuts, the cursor keys (Home to Down), Insert and Delete mean, so a character
				// key does not ask for it.
				let shifts = ctrl || matches!(wparam, 0x21..=0x28 | 0x2D | 0x2E);
				let shift = shifts && GetKeyState(0x10) & 0x8000 != 0;
				if let Some(k) = map_vk(wparam, shift, ctrl) {
					press_held(hwnd, k, held);
				} else if let Some(a) = accel::from_vk(wparam as u16, ctrl, shift, false) {
					// A shortcut is taken from the key and the shift state, not from the character Ctrl makes of it (Ctrl+I is
					// Tab's code and Ctrl+H Backspace's); the character message that follows is dropped.
					match a {
						Accel::Key(k) => press_held(hwnd, k, held),
						Accel::Command(c) if !held || c.repeats() => run_command(hwnd, c),
						Accel::Command(_) => {}
					}
				}
				0
			}
			// Alt with a key: Alt+Backspace is Undo; the rest is the system's (the menus).
			WM_SYSKEYDOWN => {
				let shift = GetKeyState(0x10) & 0x8000 != 0;
				// Shift+F10: the pop-up menu of a misspelt word at the caret, where a mouse would have the right button.
				if wparam == 0x79 && shift && app().spell_live() {
					spell_menu(hwnd, None);
					return 0;
				}
				let ctrl = GetKeyState(0x11) & 0x8000 != 0;
				match accel::from_vk(wparam as u16, ctrl, shift, true) {
					Some(Accel::Command(c)) => {
						tips::dismiss();
						if lparam & 0x4000_0000 == 0 || c.repeats() {
							run_command(hwnd, c);
						}
						0
					}
					_ => DefWindowProc(hwnd, msg, wparam, lparam),
				}
			}
			WM_CHAR => {
				tips::dismiss();
				if preview::is_open() {
					return 0;
				}
				let c = wparam as u8;
				// The shortcuts were taken from the key-down message; the control characters Ctrl makes are not text.
				let ctrl = GetKeyState(0x11) & 0x8000 != 0;
				if ctrl && accel::is_ctrl_character(c) {
					return 0;
				}
				let k = match c {
					0x0D => Some(Key::Enter),
					0x08 => Some(Key::Backspace),
					0x09 if GetKeyState(0x10) & 0x8000 != 0 => Some(Key::BackTab),
					0x09 => Some(Key::Tab),
					0x1B => Some(Key::Esc),
					1..=26 => Some(Key::Ctrl(c + 0x60)),
					0x20..=0xFF => Some(Key::ansi(c)),
					_ => None,
				};
				if let Some(k) = k {
					press_held(hwnd, k, lparam & 0x4000_0000 != 0);
				}
				0
			}
			WM_TIMER => {
				if wparam == EXIT_TIMER {
					KillTimer(hwnd, EXIT_TIMER);
					DestroyWindow(hwnd);
				} else if wparam == BLINK_TIMER {
					blink_tick(hwnd);
				} else if wparam == SPELL_TIMER {
					spell_tick(hwnd);
				} else if wparam == tips::TIMER {
					if !preview::is_open() && tips::tick(hwnd, app()) {
						invalidate_status(hwnd);
					}
				} else {
					#[cfg(feature = "bench")]
					if bench::run(hwnd) {
						return 0;
					}
					play(hwnd);
				}
				0
			}
			#[cfg(feature = "bench")]
			bench::KEY_MSG => {
				if let Some(k) = bench::take_key() {
					press(hwnd, k);
				}
				0
			}
			// A control asks its parent for colours: the tooltip's popup is the only one that is not the system's.
			WM_CTLCOLOR if tips::is_tip(lparam & 0xFFFF) => {
				SetBkColor(wparam, tips::TIP_BACK);
				SetTextColor(wparam, 0);
				tips::tip_brush()
			}
			WM_INITMENU => {
				blink_menu_open(hwnd);
				tips::dismiss();
				DefWindowProc(hwnd, msg, wparam, lparam)
			}
			WM_SIZE => {
				// SIZE_MINIMIZED: the class icon stands in for the window.
				if wparam != 1 {
					update_scroll(hwnd);
					invalidate_all(hwnd);
				}
				0
			}
			WM_VSCROLL | WM_HSCROLL => {
				// The control moved its own thumb, so what the bars were last given may no longer be what they show.
				sh().sb_pos = [0xFFFF; 2];
				scroll_bar(hwnd, msg == WM_VSCROLL, wparam & 0xFFFF, lparam & 0xFFFF);
				// The bars are controls that take the focus when clicked; the keys belong to the page.
				if wparam & 0xFFFF != 4 {
					SetFocus(hwnd);
				}
				0
			}
			WM_LBUTTONDOWN => {
				tips::dismiss();
				mouse_down(hwnd, lo16(lparam), hi16(lparam), wparam & MK_SHIFT != 0);
				0
			}
			WM_RBUTTONDOWN => {
				tips::dismiss();
				spell_menu(hwnd, Some((lo16(lparam), hi16(lparam))));
				0
			}
			// The pointer over a handle of the selected picture, or holding one, is the sizing arrow for it; elsewhere the class pointer.
			WM_SETCURSOR if wparam == hwnd && lo16(lparam) == 1 => {
				let mut pt = [0u16; 2];
				let cursor = unsafe {
					GetCursorPos(np(pt.as_mut_ptr()));
					ScreenToClient(hwnd, np(pt.as_mut_ptr()));
					size_cursor(hwnd, i32::from(pt[0] as i16), i32::from(pt[1] as i16))
				};
				match cursor {
					Some(id) => {
						unsafe { SetCursor(LoadCursor(0, far(0, int_resource(id)))) };
						1
					}
					None => unsafe { DefWindowProc(hwnd, msg, wparam, lparam) },
				}
			}
			WM_MOUSEMOVE => {
				mouse_move(hwnd, lo16(lparam), hi16(lparam));
				0
			}
			WM_LBUTTONUP => {
				mouse_up(hwnd, lo16(lparam), hi16(lparam));
				0
			}
			WM_COMMAND => {
				// Windows 3.1: wParam is the item or control id; a control puts its notification in the high word of lParam.
				let id = wparam & 0xFFFF;
				if lparam != 0 {
					// CBN_SELCHANGE, or a push button's BN_CLICKED (the print preview's)
					if lparam >> 16 == 1 {
						combo_changed(hwnd, id);
					} else if lparam >> 16 == 0 {
						preview::button(hwnd, id);
					}
				} else if (chrome::ID_COLOUR..=chrome::ID_COLOUR + 16).contains(&id) {
					let rgb = (id > chrome::ID_COLOUR)
						.then(|| {
							view::COLOURS
								.get((id - chrome::ID_COLOUR - 1) as usize)
								.map(|c| c.1)
						})
						.flatten();
					app().set_colour(store(), rgb);
					invalidate_all(hwnd);
				} else if let Some(c) = id
					.checked_sub(chrome::ID_ZOOM)
					.and_then(|i| quill_chrome::zoom_field::zoom_command(i as usize))
				{
					run_command(hwnd, c);
				} else if (ID_SPELL..=ID_SPELL_ADD).contains(&id) {
					spell_choose(hwnd, id);
				} else if let Some(c) = u16::try_from(id).ok().and_then(quill_app::command_for_id) {
					if sh().grid {
						app().command(store(), &mut Win16Files, c);
						after(hwnd);
					} else {
						run_command(hwnd, c);
					}
				}
				0
			}
			WM_CLOSE => {
				// The close box asks like File > Exit, so unsaved changes are asked about.
				if sh().grid {
					DestroyWindow(hwnd);
				} else {
					run_command(hwnd, Command::Exit);
				}
				0
			}
			WM_QUERYENDSESSION => {
				// Windows is about to end the session: a modified document asks like File > Exit, and a cancel stops it.
				u32::from(sh().grid || dialogs::end_session_query(hwnd)) as _
			}
			WM_ENDSESSION => {
				// The session is ending for real: no more questions, only a copy of the unsaved text beside the program.
				if wparam & 0xFFFF != 0 && !sh().grid {
					write_recovery();
				}
				0
			}
			WM_DESTROY => {
				PostQuitMessage(0);
				0
			}
			_ => blink_message(hwnd, msg, wparam, lparam),
		}
	}
}

/// The messages that move the caret's blink, kept out of `wnd_proc`'s `match` so its jump table does not grow into the data segment
/// (W16-17); anything else is the system's.
#[inline(never)]
fn blink_message(hwnd: u32, msg: u32, wparam: u32, lparam: u32) -> u32 {
	match msg {
		// The caret shows, and blinks, only while the window has the keyboard focus.
		WM_SETFOCUS | WM_KILLFOCUS => {
			blink_focus(hwnd, msg == WM_SETFOCUS);
			0
		}
		// Control Panel changed the caret's blink time (or anything else in WIN.INI): read it again.
		WM_WININICHANGE => {
			blink_restart(hwnd);
			0
		}
		// The menu closed without a choice (the flags are all ones and there is no menu): the caret blinks again.
		WM_MENUSELECT => {
			if lparam == 0xFFFF {
				blink_restart(hwnd);
			}
			unsafe { DefWindowProc(hwnd, msg, wparam, lparam) }
		}
		_ => unsafe { DefWindowProc(hwnd, msg, wparam, lparam) },
	}
}

/// Adds one entry to a menu: a rule above it when the tree says so, then its text with the `&` before its mnemonic and the accelerator
/// after a tab, or a submenu of its own entries.
fn add_item(pop: u32, it: &quill_app::Item, next: &mut u16) {
	unsafe {
		if it.rule {
			AppendMenu(pop, MF_SEPARATOR, 0, 0);
		}
		let mut text = [0u8; 64];
		let mut n = 0;
		for c in it.label.chars() {
			text[n] = c as u32 as u8;
			n += 1;
		}
		if !it.accel.is_empty() {
			text[n] = b'\t';
			n += 1;
			for c in it.accel.chars() {
				text[n] = c as u32 as u8;
				n += 1;
			}
		}
		if !it.sub.is_empty() {
			let sub = CreateMenu();
			for child in it.sub {
				add_item(sub, child, next);
			}
			AppendMenu(pop, MF_POPUP, sub, text.as_ptr() as u32);
			return;
		}
		AppendMenu(pop, MF_STRING, u32::from(*next), text.as_ptr() as u32);
		*next += 1;
	}
}

/// The menu bar, built from the same tree the DOS and Windows 95 menus come from: the titles and items carry their mnemonics as `&`,
/// and a rule goes where the tree has one.
#[inline(never)]
fn build_menu() -> u32 {
	unsafe {
		let bar = CreateMenu();
		let mut next = quill_app::COMMAND_BASE;
		for m in 0..quill_app::MENU_COUNT {
			let items = quill_app::menu_items(m);
			if items.is_empty() {
				continue;
			}
			let pop = CreateMenu();
			for it in items {
				add_item(pop, it, &mut next);
			}
			let mut title = [0u8; 24];
			let t = quill_app::menu_title(m);
			title[..t.len()].copy_from_slice(t);
			AppendMenu(bar, MF_POPUP, pop, title.as_ptr() as u32);
		}
		bar
	}
}

/// Builds the editor into its static, laid out for `measure`. Apart from `w16_main`, so that `App::with_measure()`'s 11 KB temporary is
/// gone from the stack before the message loop runs (it was live for the whole run, and with it the stack ran past its bottom into
/// the program's statics).
#[inline(never)]
fn init_app(measure: Gdi16) {
	unsafe {
		let a = &mut *core::ptr::addr_of_mut!(APP);
		a.write(QApp::with_measure(measure));
		let _ = app().reset(store());
	}
}

/// Settings and the file named on the command line, each in a function of its own: the editor's `open` and the settings code keep
/// buffers in their frames, and inlined into `w16_main` (whose frame lasts for the whole run) they would take that much stack.
#[inline(never)]
fn load_settings() {
	app().load_settings(&mut Win16Files);
}

#[inline(never)]
fn save_settings() {
	app().save_settings(&mut Win16Files);
}

#[inline(never)]
fn open_file(name: &[u8]) {
	set_clock();
	if let Err(e) = app().open(store(), &mut Win16Files, name) {
		unsafe { picture::OPEN_FAILED = Some(e) };
	} else if unsafe { store::REFUSALS } > 0 {
		// The reader drops a picture it cannot hold and goes on; say so.
		app().set_message("Picture too large for the memory available");
	}
}

/// The stack and local heap sizes `build.sh` gives the packer (it reads these two lines). The stack, the shadow return stack, the data
/// and the heap must fit one 64 KB segment, and a play-back reports how much of the stack it used (`STACK.LOG`): running past the
/// bottom overwrites the program's statics, which showed up as four zero bytes in the screen dump.
const STACK_SIZE: u32 = 0x7400;
const HEAP_SIZE: u32 = 0x1000;

/// Where the window goes and how big it is: the preferred size, centred, or maximised when the screen is smaller (Windows 3.1 has no
/// taskbar, so the work area is the screen). Returns x, y, width, height and whether to maximise.
fn placement(gridview: bool, cw: u32, ch: u32) -> (u32, u32, u32, u32, bool) {
	unsafe {
		let sm = |i: u32| GetSystemMetrics(i) as u16 as i16 as i32;
		let (frame_x, frame_y, caption, menu) = (sm(32), sm(33), sm(4), sm(15));
		if gridview {
			let w = 80 * cw as i32 + 2 * frame_x;
			let h = 25 * ch as i32 + 2 * frame_y + caption + menu + 1;
			return (CW_USEDEFAULT, 0, w as u32, h as u32, false);
		}
		let (vbar, hbar) = (sm(2), sm(3));
		let w = PREFERRED_W + 2 * frame_x + vbar;
		let h = PREFERRED_H + chrome::status_h() + 2 * frame_y + caption + menu + hbar;
		let (sw, shh) = (sm(0).max(640), sm(1).max(480));
		if w > sw || h > shh {
			return (0, 0, sw as u32, shh as u32, true);
		}
		(
			((sw - w) / 2) as u32,
			((shh - h) / 2) as u32,
			w as u32,
			h as u32,
			false,
		)
	}
}

#[unsafe(no_mangle)]
pub extern "C" fn w16_main(hinst: u32, hprev: u32, show: u32) -> u32 {
	store::note_top();
	// The command line: `[FILE] [/PLAY KEYS] [/DUMP OUT] [/MONO] [/FAULT]`.
	let mut cmd = [0u8; 128];
	let mut n = command_line(&mut cmd);
	// The program's own directory.
	unsafe {
		let p = &mut *core::ptr::addr_of_mut!(HERE);
		let len = GetModuleFileName(hinst, p.as_mut_ptr() as u32, 96) as usize;
		let mut end = len;
		while end > 0 && p[end - 1] != b'\\' {
			end -= 1;
		}
		HERE_LEN = end;
	}
	// Windows 3.1's `run=` line takes no arguments, so a test harness leaves them in QUILL.CMD beside the program.
	if n == 0 {
		unsafe { USE_HERE = true };
		if let Some(mut f) = Win16Files.open(b"QUILL.CMD") {
			n = f.read(&mut cmd[..127]);
			while n > 0 && cmd[n - 1] <= b' ' {
				n -= 1;
			}
		}
		unsafe { USE_HERE = false };
	}
	// Each name is a range of `cmd`, so a long path costs no more than two numbers.
	let mut play_file: Option<(usize, usize)> = None;
	let mut dump_file: Option<(usize, usize)> = None;
	let mut open: Option<(usize, usize)> = None;
	let mut mono = false;
	// `/EXIT [SECONDS]` closes the window, and ends Windows, after a while (for a test harness that reads the logs).
	let mut exit_after: Option<u32> = None;
	// `/BADSLOT` (a diagnostics build) plants a bad picture-slot state, to test that the exit survives it.
	let badslot = cfg!(feature = "diag")
		&& cmd[..n]
			.windows(8)
			.any(|w| w.eq_ignore_ascii_case(b"/BADSLOT"));
	#[cfg(feature = "bench")]
	let mut bench_file: Option<(usize, usize)> = None;
	let mut at = 0;
	while let Some((s, e)) = cmdline::next_word(&cmd[..n], &mut at) {
		let w = &cmd[s..e];
		#[cfg(feature = "bench")]
		{
			// `/BENCH SCRIPT.TXT [/END]` runs the paint benchmark (bench.rs); `/END` then ends Windows.
			if w.eq_ignore_ascii_case(b"/BENCH") {
				bench_file = cmdline::next_word(&cmd[..n], &mut at);
				continue;
			}
			if w.eq_ignore_ascii_case(b"/END") {
				bench::set_end();
				continue;
			}
		}
		if !cmdline::is_switch(&cmd[..n], s) {
			// A plain file name, quoted or not. A switch's value is taken with it below.
			open = Some((s, e));
		} else if w.eq_ignore_ascii_case(b"/PLAY") {
			play_file = cmdline::next_word(&cmd[..n], &mut at);
		} else if w.eq_ignore_ascii_case(b"/DUMP") {
			dump_file = cmdline::next_word(&cmd[..n], &mut at);
		} else if w.eq_ignore_ascii_case(b"/FAULT") {
			// Logs the registers of a General Protection Fault to FAULT.LOG (a ToolHelp handler).
			w16::fault::install();
		} else if w.eq_ignore_ascii_case(b"/MONO") {
			mono = true;
		} else if w.eq_ignore_ascii_case(b"/EXIT") {
			exit_after = Some(20);
		}
	}
	let gridview = play_file.is_some();
	unsafe {
		MEASURE_DC = CreateCompatibleDC(0);
		sh().grid = gridview;
		sh().hinst = hinst;
	}
	init_app(Gdi16 {
		dc: unsafe { MEASURE_DC },
		grid: gridview,
	});
	if mono {
		app().set_scheme(Scheme::Mono);
	}
	// The windowed build never draws a dialog in text cells (D86); the test mode keeps them, as its goldens have them.
	app().set_native_dialogs(!gridview);
	// The window draws the Reveal Codes pane under the page (W16-100); the test mode's text grid does not, and its words are string resources.
	if !gridview {
		app().set_codes_words(codes::words);
		app().set_codes_pane(true);
	}
	// With a script, files are found beside the program.
	unsafe { USE_HERE = gridview };
	#[cfg(feature = "bench")]
	if bench_file.is_some() {
		unsafe { USE_HERE = true };
	}
	load_settings();
	if !gridview {
		set_clock();
	}
	app().set_about(if gridview {
		"Host test run"
	} else {
		"Windows 3.x, Win16"
	});
	let mut script = None;
	// The file a script names with `@open` wins over one on the command line.
	let mut script_open = ([0u8; 32], 0usize);
	if let Some((s, e)) = play_file {
		if let Some((text, tlen, o, ol)) = load_script(&cmd[s..e]) {
			script = Some((text, tlen));
			script_open = (o, ol);
		}
	}
	#[cfg(feature = "bench")]
	if let Some((s, e)) = bench_file {
		if let Some((text, tlen, o, ol)) = load_script(&cmd[s..e]) {
			bench::set_script(text, tlen);
			script_open = (o, ol);
		}
	}
	if script_open.1 > 0 {
		open_file(&script_open.0[..script_open.1]);
	} else if let Some((s, e)) = open {
		open_file(&cmd[s..e]);
	}
	unsafe {
		if let (Some((s, e)), true) = (dump_file, gridview) {
			let mut buf = [0u8; 128];
			c_name(&cmd[s..e], &mut buf);
			let out = _lcreat(buf.as_ptr() as u32, 0);
			if let Some((text, tlen)) = script {
				PLAY = Some(Play {
					text,
					len: tlen,
					at: 0,
					frames: 0,
					out,
					stage: text + SCRIPT_MAX as u32,
					staged: 0,
				});
			}
		}
		// The size of a cell in the OEM font, for the test mode.
		let dc = GetDC(0);
		SelectObject(dc, GetStockObject(OEM_FIXED_FONT));
		let mut tm = [0u8; 64];
		GetTextMetrics(dc, tm.as_mut_ptr() as u32);
		ReleaseDC(0, dc);
		let h = u32::from(tm[0]) | u32::from(tm[1]) << 8;
		let w = u32::from(tm[10]) | u32::from(tm[11]) << 8;
		if h > 0 && w > 0 {
			CELL = (w, h);
		}
		if !gridview {
			chrome::read_faces();
			chrome::init(hinst);
		}
		let (cw, ch) = CELL;
		if hprev == 0 {
			let class = WndClass {
				style: 0,
				wndproc: code_selector() << 16 | QuillWndProc as usize as u32 & 0xFFFF,
				cls_extra: 0,
				wnd_extra: 0,
				instance: hinst as u16,
				icon: LoadIcon(hinst, far(0, int_resource(1))) as u16,
				cursor: LoadCursor(0, far(0, int_resource(32512))) as u16,
				background: 0,
				menu: 0,
				class_name: far(data_selector(), cs!("QuillWin16")),
			};
			RegisterClass(&class as *const WndClass as u32);
		}
		let menu = build_menu();
		let style = if gridview {
			WS_OVERLAPPEDWINDOW
		} else {
			WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN
		};
		let (x, y, w, h, maximise) = placement(gridview, cw, ch);
		let hwnd = CreateWindow(
			cs!("QuillWin16"),
			cs!("Quill"),
			style,
			x,
			y,
			w,
			h,
			0,
			menu,
			hinst,
			0,
		);
		if !gridview {
			chrome::create_combos(hwnd, hinst);
			// The scroll bars are child windows in the page area, so they do not run up beside the toolbars.
			let bar = |style: u32| {
				CreateWindow(
					cs!("SCROLLBAR"),
					cs!(""),
					WS_CHILD | WS_VISIBLE | style,
					0,
					0,
					16,
					16,
					hwnd,
					0,
					hinst,
					0,
				)
			};
			sh().vbar = bar(SBS_VERT);
			sh().hbar = bar(0);
			sync_chrome(hwnd);
			retitle(hwnd);
			update_scroll(hwnd);
		}
		// SW_SHOWMAXIMIZED when the window does not fit, unless Windows asked for it minimised (2 or 7).
		let how = if maximise && !matches!(show, 2 | 6 | 7) {
			3
		} else {
			show.max(1)
		};
		ShowWindow(hwnd, how);
		UpdateWindow(hwnd);
		if (*core::ptr::addr_of!(PLAY)).is_some() {
			SetTimer(hwnd, 1, 300, 0);
		}
		// A scripted run, a benchmark and `[Quill] Blink=0` keep the caret steady.
		#[cfg(not(feature = "bench"))]
		if !gridview && (*core::ptr::addr_of!(PLAY)).is_none() {
			sh().blink_ok = !app().blink_steady();
			blink_restart(hwnd);
		}
		#[cfg(feature = "bench")]
		if bench::armed() {
			// The window has had its first paint; the script runs from this timer message, with the window up.
			SetTimer(hwnd, 1, 300, 0);
		}
		if let Some(secs) = exit_after {
			SetTimer(hwnd, EXIT_TIMER, secs * 1000, 0);
		}
		if !gridview {
			SetTimer(hwnd, tips::TIMER, 100, 0);
		}
		if badslot {
			diag::plant();
		}
		let mut msg = core::mem::zeroed::<Msg>();
		while GetMessage(&mut msg as *mut Msg as u32, 0, 0, 0) != 0 {
			TranslateMessage(&mut msg as *mut Msg as u32);
			DispatchMessage(&mut msg as *mut Msg as u32);
		}
		if gridview {
			ExitWindows(0, 0);
		} else {
			save_settings();
			// How deep the stack went in this session, beside the program, for `tools/check_stack_log.py`.
			USE_HERE = true;
			write_stack_log();
			picture::write_log();
			if exit_after.is_some() {
				ExitWindows(0, 0);
			}
			// A benchmark ends Windows only when asked: on another system's Windows that would end the session.
			#[cfg(feature = "bench")]
			if bench::end() {
				ExitWindows(0, 0);
			}
		}
	}
	0
}
