// quill-moddlg: the file dialog as a module's logic (QUILLDLG.DMD, WP-MOD-4).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The module keeps one open dialog (`quill_app::filesession::Session`) and answers the program's calls on it. This crate is the part
//! of the module that is plain Rust: services come as trait objects (`FileSystem`, `Store`, `Surface`) and answers as plain values, so
//! the host tests drive it directly; the glue in `dos/mods/quilldlg` turns the program's addresses into those objects and back.
//! It is the same code the program links when it has no module (the `Static` side of the seam).

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

use quill_app::filesession::{OpenSpec, Session, Step};
use quill_app::{FileBox, Scheme};
use quill_core::store::{ReadStore, Store};
use quill_dlg::filedlg::FileDlg;
use quill_dlg::fs::FileSystem;
use quill_dlg::wire::{key_of, kind_word, point_of, point_word};
use quill_grid::Grid;
use quill_modabi::dlg::*;
use quill_paint::filedlg;
use quill_paint::scroll;
use quill_paint::ui::Ui;
use quill_paint::Surface;

/// What a call answers.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
	pub step: u32,
	pub value: u32,
	pub out: [i32; 24],
}

/// The module's state: the open dialog and the snapshot the program reads.
pub struct Engine {
	session: Option<Session>,
	pub snap: DlgSnapshot,
}

impl Default for Engine {
	fn default() -> Self {
		Self::new()
	}
}

fn copy(dst: &mut [u8], src: &[u8]) -> u8 {
	let n = src.len().min(dst.len());
	if let (Some(d), Some(s)) = (dst.get_mut(..n), src.get(..n)) {
		d.copy_from_slice(s);
	}
	n as u8
}

impl Engine {
	pub const fn new() -> Engine {
		Engine {
			session: None,
			snap: DlgSnapshot {
				kind: 0,
				flags: 0,
				box_kind: 0,
				box_focus: 0,
				box_retry: 0,
				line1_len: 0,
				line2_len: 0,
				folder_len: 0,
				folder_cursor: 0,
				folder_lo: 0,
				folder_hi: 0,
				name_len: 0,
				name_cursor: 0,
				chosen_len: 0,
				chosen_format: 0xFF,
				pad: 0,
				list_top: 0,
				list_count: 0,
				list_rows: 0,
				line1: [0; BOX_LINE],
				line2: [0; BOX_LINE],
				folder: [0; FOLDER_BYTES],
				name: [0; NAME_BYTES],
				chosen: [0; NAME_BYTES],
			},
		}
	}

	/// Opens the dialog, replacing any open one. False when it could not start.
	pub fn open<S: Store + ?Sized>(
		&mut self,
		spec: &OpenSpec<'_>,
		fs: &mut dyn FileSystem,
		s: &mut S,
	) -> bool {
		self.session = Session::open(spec, Some(fs), s);
		self.refresh(false);
		self.session.is_some()
	}

	/// Refills the snapshot from the open dialog; `keep_chosen` leaves what an accepted dialog chose.
	fn refresh(&mut self, keep_chosen: bool) {
		let mut snap = DlgSnapshot::default();
		if keep_chosen {
			snap.chosen = self.snap.chosen;
			snap.chosen_len = self.snap.chosen_len;
			snap.chosen_format = self.snap.chosen_format;
		}
		if let Some(sess) = &self.session {
			let dlg = sess.dlg();
			snap.kind = kind_word(dlg.kind());
			let boxed = sess.boxed();
			let nf = dlg.new_folder();
			snap.flags = u8::from(boxed != FileBox::None || nf.is_some()) | (u8::from(nf.is_some()) << 1);
			match boxed {
				FileBox::None => {}
				FileBox::Ask(focus, l1, l2) => {
					snap.box_kind = BOX_ASK;
					snap.box_focus = focus;
					snap.line1_len = copy(&mut snap.line1, l1.bytes());
					snap.line2_len = copy(&mut snap.line2, l2.bytes());
				}
				FileBox::Say(retry, focus, l1, l2) => {
					snap.box_kind = if retry.is_some() { BOX_RETRY } else { BOX_OK };
					snap.box_retry = retry.unwrap_or(0);
					snap.box_focus = focus;
					snap.line1_len = copy(&mut snap.line1, l1.bytes());
					snap.line2_len = copy(&mut snap.line2, l2.bytes());
				}
			}
			if let Some(f) = nf {
				snap.folder_len = copy(&mut snap.folder, f.as_bytes());
				snap.folder_cursor = f.cursor() as u8;
				let (lo, hi) = f.selection();
				snap.folder_lo = lo as u8;
				snap.folder_hi = hi as u8;
			}
			let name = dlg.name();
			snap.name_len = copy(&mut snap.name, name.as_bytes());
			snap.name_cursor = name.cursor() as u8;
			snap.list_top = dlg.list().top() as u32;
			snap.list_count = dlg.list().count() as u32;
			snap.list_rows = dlg.list().rows() as u32;
		}
		self.snap = snap;
	}

	/// One call on the open dialog.
	pub fn call<S: Store + ?Sized>(
		&mut self,
		c: &DlgCall,
		fs: &mut dyn FileSystem,
		s: &mut S,
	) -> Reply {
		let mut reply = Reply::default();
		let Some(mut sess) = self.session.take() else {
			reply.step = STEP_LOST;
			self.refresh(false);
			return reply;
		};
		let step = match c.op {
			DLG_KEY => match key_of(c.a as u32) {
				Some(k) => sess.key(k, Some(fs), s),
				None => Step::Stay,
			},
			DLG_POINT => match point_of(c.a as u32) {
				Some(p) => sess.point(p, Some(fs), s),
				None => Step::Stay,
			},
			DLG_PRESS_CELL => sess.press_cell(
				(c.a as u16, c.b as u16),
				c.c as u16,
				c.d as u32,
				Some(fs),
				s,
			),
			DLG_PRESS_BOX => sess.press_box(c.a as u8, c.b != 0, Some(fs), s),
			DLG_TICK => {
				sess.tick();
				Step::Stay
			}
			DLG_SCROLL => {
				sess.scroll(c.a);
				Step::Stay
			}
			DLG_CLOSE => Step::Cancel,
			DLG_HIT | DLG_GEOMETRY => {
				geometry(sess.dlg(), (c.c, c.d), c.op, &mut reply, (c.a, c.b));
				Step::Stay
			}
			_ => Step::Stay,
		};
		reply.step = match step {
			Step::Stay => STEP_STAY,
			Step::Lost => STEP_LOST,
			Step::Cancel => STEP_CANCEL,
			Step::Accept => STEP_ACCEPT,
		};
		match step {
			Step::Stay => {
				self.session = Some(sess);
				self.refresh(false);
			}
			Step::Accept => {
				let mut snap_chosen = [0u8; NAME_BYTES];
				let (path, format) = sess.chosen();
				let n = copy(&mut snap_chosen, path);
				self.refresh(false);
				self.snap.chosen = snap_chosen;
				self.snap.chosen_len = n;
				self.snap.chosen_format = format.unwrap_or(0xFF);
			}
			Step::Lost | Step::Cancel => self.refresh(false),
		}
		reply
	}

	/// Draws the dialog into the text grid.
	pub fn text<S: ReadStore + ?Sized, const R: usize>(
		&self,
		s: &S,
		g: &mut Grid<R>,
		rows: usize,
		mono: bool,
		(date, h24): (&[u8], bool),
	) -> Option<(usize, usize)> {
		let scheme = if mono { Scheme::Mono } else { Scheme::Colour };
		self.session.as_ref()?.paint_text(s, g, rows, (scheme, date, h24))
	}

	/// Draws the dialog on the graphics screen, in the window dragged by `off`.
	pub fn gfx<Sf: Surface + ?Sized, S: ReadStore + ?Sized>(
		&self,
		sf: &mut Sf,
		ui: &Ui<Sf::Font>,
		s: &S,
		off: (i16, i16),
		(held, bar): (Option<usize>, Option<scroll::Part>),
		(date, h24): (&[u8], bool),
	) {
		let Some(sess) = self.session.as_ref() else {
			return;
		};
		let v = sess.view(date, h24);
		let win = filedlg::window(v.dlg.kind(), off);
		quill_paint::dialog::draw_dialog(sf, ui, &win);
		filedlg::draw(sf, ui, &win, &v, s, (held, bar));
	}
}

/// Writes `rect` at word `at` of `out`.
fn put_rect(out: &mut [i32; 24], at: usize, r: quill_paint::Rect) {
	for (slot, v) in out.iter_mut().skip(at).zip([r.left, r.top, r.right, r.bottom]) {
		*slot = v;
	}
}

/// The answers of [`DLG_HIT`] and [`DLG_GEOMETRY`], from the graphics painter's geometry.
pub fn geometry(dlg: &FileDlg, off: (i32, i32), op: u32, reply: &mut Reply, at: (i32, i32)) {
	let win = filedlg::window(dlg.kind(), (off.0 as i16, off.1 as i16));
	if op == DLG_HIT {
		reply.value = point_word(filedlg::hit(&win, dlg, at.0, at.1));
		return;
	}
	put_rect(&mut reply.out, 0, filedlg::name_rect(&win, dlg));
	if let Some(p) = filedlg::list_bar(&win, dlg) {
		if let Some(v) = reply.out.get_mut(4) {
			*v = i32::from(p.vertical);
		}
		put_rect(&mut reply.out, 5, p.up);
		put_rect(&mut reply.out, 9, p.down);
		put_rect(&mut reply.out, 13, p.track);
		put_rect(&mut reply.out, 17, p.thumb);
		if let Some(v) = reply.out.get_mut(21) {
			*v = p.travel;
		}
		reply.value = 1;
	}
}
