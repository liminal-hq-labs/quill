// The file dialog drawn and hit-tested by `QUILLDLG.DMD`: the graphics screen's Open, Save As and Insert Picture.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The names `filedlg.rs` has, answered by the module (docs/plans/modules.md, WP-MOD-4). The surface the module draws on is a table of
//! this program's entries over the one the shell gave (DOS-50.1); the geometry it answers comes back as words.

use quill_app::{FileView, Overlay};
use quill_core::store::ReadStore;
use quill_dlg::filelayout::{title, Layout, Screen};
use quill_dlg::host;
use quill_dlg::types::Kind;
use quill_dlg::wire::point_of;
use quill_modabi::dlg::*;

use crate::scroll;
use crate::ui::Ui;
use crate::{Rect, Rgb, Surface};
use quill_dlg::filedlg::Point;

/// The dialog's window as an overlay with a title and a size and no widgets, for [`crate::dialog::draw_dialog`].
pub fn window(kind: Kind, off: (i16, i16)) -> Overlay {
	let mut o = Overlay {
		off,
		..Overlay::default()
	};
	let (w, h) = Layout::new(Screen::Graphics, kind).map_or((0, 0), |l| (l.dialog.w, l.dialog.h));
	let t = title(kind);
	for (d, s) in o.title.iter_mut().zip(t) {
		*d = *s;
	}
	o.title_len = t.len().min(o.title.len()) as u8;
	o.w = w as u8;
	o.h = h as u8;
	o
}

/// The shell's surface and the interface font, as the context of the module's drawing entries.
struct Bridge<'a, Sf: Surface + ?Sized> {
	sf: &'a mut Sf,
	font: Sf::Font,
}

fn rgb(c: u32) -> Rgb {
	Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The bridge a context word names.
///
/// # Safety
///
/// `c` is the address of the `Bridge` of the `draw` call in progress.
unsafe fn bridge<'a, Sf: Surface + ?Sized>(c: u32) -> &'a mut Bridge<'a, Sf> {
	// SAFETY: as documented above.
	unsafe { &mut *(c as usize as *mut Bridge<'a, Sf>) }
}

extern "C" fn sf_clip<Sf: Surface + ?Sized>(c: u32, on: u32, l: i32, t: i32, r: i32, b: i32) {
	// SAFETY: see `bridge`.
	unsafe { bridge::<Sf>(c) }
		.sf
		.clip((on != 0).then(|| Rect::new(l, t, r, b)));
}

extern "C" fn sf_advance<Sf: Surface + ?Sized>(c: u32, ch: u32) -> i32 {
	// SAFETY: see `bridge`.
	let b = unsafe { bridge::<Sf>(c) };
	b.sf.advance(b.font, ch as u8)
}

extern "C" fn sf_fill<Sf: Surface + ?Sized>(c: u32, l: i32, t: i32, r: i32, b: i32, col: u32) {
	// SAFETY: see `bridge`.
	unsafe { bridge::<Sf>(c) }
		.sf
		.fill_rect(Rect::new(l, t, r, b), rgb(col));
}

extern "C" fn sf_hline<Sf: Surface + ?Sized>(c: u32, x0: i32, x1: i32, y: i32, col: u32) {
	// SAFETY: see `bridge`.
	unsafe { bridge::<Sf>(c) }.sf.hline(x0, x1, y, rgb(col));
}

extern "C" fn sf_vline<Sf: Surface + ?Sized>(c: u32, x: i32, y0: i32, y1: i32, col: u32) {
	// SAFETY: see `bridge`.
	unsafe { bridge::<Sf>(c) }.sf.vline(x, y0, y1, rgb(col));
}

extern "C" fn sf_glyphs<Sf: Surface + ?Sized>(
	c: u32,
	base: i32,
	glyphs: u32,
	n: u32,
	col: u32,
	smooth: u32,
) {
	let mut run = [(0u8, 0i32); 32];
	let n = (n as usize).min(32);
	// SAFETY: the module gives `n` glyphs at `glyphs`.
	let src = unsafe { core::slice::from_raw_parts(glyphs as usize as *const Glyph, n) };
	for (slot, g) in run.iter_mut().zip(src) {
		*slot = (g.ch as u8, g.x);
	}
	// SAFETY: see `bridge`.
	let b = unsafe { bridge::<Sf>(c) };
	b.sf.glyph_run(
		b.font,
		base,
		run.get(..n).unwrap_or(&[]),
		rgb(col),
		smooth != 0,
	);
}

/// Draws the dialog's parts inside its window `win` (drawn already by [`crate::dialog::draw_dialog`]): the module draws on `sf` through a
/// table of this program's entries.
pub fn draw<Sf: Surface + ?Sized, S: ReadStore + ?Sized>(
	sf: &mut Sf,
	ui: &Ui<Sf::Font>,
	win: &Overlay,
	v: &FileView<'_>,
	s: &S,
	(held, bar): (Option<usize>, Option<scroll::Part>),
) {
	let Some(gfx) = v.table().gfx else {
		return;
	};
	let ops = SurfaceOps {
		size: core::mem::size_of::<SurfaceOps>() as u32,
		clip: fnaddr(sf_clip::<Sf> as *const ()),
		advance: fnaddr(sf_advance::<Sf> as *const ()),
		fill_rect: fnaddr(sf_fill::<Sf> as *const ()),
		hline: fnaddr(sf_hline::<Sf> as *const ()),
		vline: fnaddr(sf_vline::<Sf> as *const ()),
		glyph_run: fnaddr(sf_glyphs::<Sf> as *const ()),
	};
	let st_ops = host::read_ops::<S>();
	let mut store: &S = s;
	let mut bridge = Bridge { sf, font: ui.font };
	let mut g = DlgGfx {
		size: core::mem::size_of::<DlgGfx>() as u32,
		off_x: i32::from(win.off.0),
		off_y: i32::from(win.off.1),
		held: held.map_or(255, |h| h.min(254) as u32),
		bar: bar.map_or(255, |p| match p {
			scroll::Part::LineUp => 0,
			scroll::Part::LineDown => 1,
			scroll::Part::PageUp => 2,
			scroll::Part::PageDown => 3,
			scroll::Part::Thumb => 4,
		}),
		date: Str {
			addr: v.date.as_ptr() as usize as u32,
			len: v.date.len() as u32,
		},
		h24: u32::from(v.h24),
		ascent: ui.ascent,
		height: ui.height,
		store: Svc {
			ctx: host::ctx(&mut store),
			ops: host::addr(&st_ops),
		},
		sf: Svc {
			ctx: host::ctx(&mut bridge),
			ops: host::addr(&ops),
		},
	};
	// SAFETY: the loader checked the entry lies inside the module; every block named is a live local, and the module keeps none.
	unsafe { gfx(host::addr_mut(&mut g)) };
}

fn fnaddr(p: *const ()) -> u32 {
	p as usize as u32
}

/// The part of the open dialog under pixel (`x`, `y`) in the window `win`, as the press it is.
pub fn view_hit(win: &Overlay, v: &FileView<'_>, x: i32, y: i32) -> Point {
	v.ask(
		DLG_HIT,
		(x, y),
		(i32::from(win.off.0), i32::from(win.off.1)),
	)
	.and_then(|c| point_of(c.value))
	.unwrap_or(Point::Away)
}

/// The list's scroll bar as it is drawn.
pub fn view_list_bar(win: &Overlay, v: &FileView<'_>) -> Option<scroll::Parts> {
	let c = v.ask(
		DLG_GEOMETRY,
		(0, 0),
		(i32::from(win.off.0), i32::from(win.off.1)),
	)?;
	if c.value == 0 {
		return None;
	}
	let r = |i: usize| {
		let w = c.out.get(i..i + 4).unwrap_or(&[0; 4]);
		Rect::new(w[0], w[1], w[2], w[3])
	};
	Some(scroll::Parts {
		vertical: c.out.get(4).copied().unwrap_or(0) != 0,
		up: r(5),
		down: r(9),
		track: r(13),
		thumb: r(17),
		travel: c.out.get(21).copied().unwrap_or(0),
	})
}

/// The file name field's rectangle, for a press to find the character under it.
pub fn view_name_rect(win: &Overlay, v: &FileView<'_>) -> Rect {
	v.ask(
		DLG_GEOMETRY,
		(0, 0),
		(i32::from(win.off.0), i32::from(win.off.1)),
	)
	.map_or(Rect::new(0, 0, 0, 0), |c| {
		let w = c.out.get(..4).unwrap_or(&[0; 4]);
		Rect::new(w[0], w[1], w[2], w[3])
	})
}
