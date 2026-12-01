// The open file dialog when it lives in `QUILLDLG.DMD`: the same `Session` the editor drives, as calls on the module's table.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// This is the module side of the seam (docs/plans/modules.md, WP-MOD-4): `filesession.rs` is the `Static` side with the same names,
// which the host tests, the other shells and the module itself use. Services go to the module per call as tables (DOS-50.1); what the
// editor and the pointer read of the dialog afterwards is the snapshot the module fills with every answer.

use quill_core::store::{ReadStore, Store};
use quill_dlg::filedlg::Point;
use quill_dlg::fs::FileSystem;
use quill_dlg::host;
use quill_dlg::wire::{key_word, kind_of, kind_word, point_word};
use quill_grid::Grid;
use quill_input::Key;
use quill_modabi::dlg::*;
use quill_modabi::QS_OK;

use crate::filedialog::{FileBox, FileView, Line};
pub use crate::filespec::{OpenSpec, Step};
use crate::{Scheme, NAME_MAX};

/// The open dialog, kept by the module.
#[derive(Clone)]
pub struct Session {
	pub(crate) api: &'static DlgTableV1,
	pub(crate) snap: DlgSnapshot,
}

fn text(b: &[u8]) -> Str {
	Str {
		addr: b.as_ptr() as usize as u32,
		len: b.len() as u32,
	}
}

fn bytes(s: &[u8], n: u8) -> &[u8] {
	s.get(..usize::from(n)).unwrap_or(&[])
}

impl Session {
	/// Opens the dialog in the module; `None` when there is no file system or the module could not start it.
	pub fn open<S: Store + ?Sized>(
		spec: &OpenSpec<'_>,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
		api: &'static DlgTableV1,
	) -> Option<Session> {
		let mut fs = fs?;
		let open = api.open?;
		let (mut snap, fs_ops, st_ops) = (
			DlgSnapshot::default(),
			host::fs_ops(),
			host::store_ops::<S>(),
		);
		let mut store: &mut S = s;
		let mut o = DlgOpen {
			size: core::mem::size_of::<DlgOpen>() as u32,
			kind: u32::from(kind_word(spec.kind)),
			graphics: u32::from(spec.graphics),
			text_rows: u32::from(spec.text_rows),
			type_index: spec.type_index as u32,
			folder: text(spec.folder),
			name: text(spec.name),
			folder_count: spec.folders.len().min(4) as u32,
			recent_count: spec.recent.len().min(4) as u32,
			fs: Svc {
				ctx: host::ctx(&mut fs),
				ops: host::addr(&fs_ops),
			},
			store: Svc {
				ctx: host::ctx(&mut store),
				ops: host::addr(&st_ops),
			},
			snap: host::addr_mut(&mut snap),
			..DlgOpen::default()
		};
		for (slot, p) in o.folders.iter_mut().zip(spec.folders) {
			*slot = PlaceWire {
				label: text(p.label),
				path: text(p.path),
			};
		}
		for (slot, r) in o.recent.iter_mut().zip(spec.recent) {
			*slot = text(r);
		}
		// SAFETY: the loader checked the entry lies inside the module; every block named is a live local, and the module keeps none.
		let status = unsafe { open(host::addr_mut(&mut o)) };
		(status == QS_OK).then_some(Session { api, snap })
	}

	/// What a painter draws.
	pub fn view<'a>(&'a self, date: &'a [u8], h24: bool) -> FileView<'a> {
		FileView {
			sess: self,
			date,
			h24,
		}
	}

	/// The box over the dialog.
	pub fn boxed(&self) -> FileBox {
		let (l1, l2) = (
			Line::of(&[bytes(&self.snap.line1, self.snap.line1_len)]),
			Line::of(&[bytes(&self.snap.line2, self.snap.line2_len)]),
		);
		match self.snap.box_kind {
			BOX_ASK => FileBox::Ask(self.snap.box_focus, l1, l2),
			BOX_RETRY => FileBox::Say(Some(self.snap.box_retry), self.snap.box_focus, l1, l2),
			BOX_OK => FileBox::Say(None, self.snap.box_focus, l1, l2),
			_ => FileBox::None,
		}
	}

	/// The New folder box's text, caret and selection, while it is open.
	pub fn new_folder(&self) -> Option<(&[u8], usize, (usize, usize))> {
		(self.snap.flags & 2 != 0).then(|| {
			(
				bytes(&self.snap.folder, self.snap.folder_len),
				usize::from(self.snap.folder_cursor),
				(
					usize::from(self.snap.folder_lo),
					usize::from(self.snap.folder_hi),
				),
			)
		})
	}

	/// The path the dialog chose, and the format index it worked out.
	pub fn chosen(&self) -> (&[u8], Option<u8>) {
		let format = self.snap.chosen_format;
		(
			bytes(&self.snap.chosen, self.snap.chosen_len),
			(format != 0xFF).then_some(format),
		)
	}

	/// Copies the chosen path into `out`; returns its length.
	pub fn chosen_into(&self, out: &mut [u8; NAME_MAX]) -> usize {
		let chosen = self.chosen().0;
		let n = chosen.len().min(NAME_MAX);
		if let (Some(d), Some(sv)) = (out.get_mut(..n), chosen.get(..n)) {
			d.copy_from_slice(sv);
		}
		n
	}

	/// The kind of dialog.
	pub fn kind(&self) -> quill_dlg::types::Kind {
		kind_of(self.snap.kind)
	}

	/// An operation that needs no service.
	fn simple(&mut self, op: u32, a: i32) {
		let Some(call) = self.api.call else {
			return;
		};
		let mut c = DlgCall {
			size: core::mem::size_of::<DlgCall>() as u32,
			op,
			a,
			snap: host::addr_mut(&mut self.snap),
			..DlgCall::default()
		};
		// SAFETY: see `open`.
		unsafe { call(host::addr_mut(&mut c)) };
	}

	/// An operation that may use the file system and the store.
	fn serve<S: Store + ?Sized>(
		&mut self,
		op: u32,
		args: [i32; 4],
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		let (Some(call), Some(mut fs)) = (self.api.call, fs) else {
			return Step::Cancel;
		};
		let (fs_ops, st_ops) = (host::fs_ops(), host::store_ops::<S>());
		let mut store: &mut S = s;
		let mut c = DlgCall {
			size: core::mem::size_of::<DlgCall>() as u32,
			op,
			a: args[0],
			b: args[1],
			c: args[2],
			d: args[3],
			fs: Svc {
				ctx: host::ctx(&mut fs),
				ops: host::addr(&fs_ops),
			},
			store: Svc {
				ctx: host::ctx(&mut store),
				ops: host::addr(&st_ops),
			},
			snap: host::addr_mut(&mut self.snap),
			..DlgCall::default()
		};
		// SAFETY: see `open`.
		unsafe { call(host::addr_mut(&mut c)) };
		match c.step {
			STEP_LOST => Step::Lost,
			STEP_CANCEL => Step::Cancel,
			STEP_ACCEPT => Step::Accept,
			_ => Step::Stay,
		}
	}

	/// A tick of the shell's poll.
	pub fn tick(&mut self) {
		self.simple(DLG_TICK, 0);
	}

	/// Scrolls the list so entry `top` is first, unless a box is open.
	pub fn scroll(&mut self, top: i32) {
		self.simple(DLG_SCROLL, top);
	}

	/// A key.
	pub fn key<S: Store + ?Sized>(
		&mut self,
		k: Key,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		self.serve(DLG_KEY, [key_word(k) as i32, 0, 0, 0], fs, s)
	}

	/// A pointer press on part `p`.
	pub fn point<S: Store + ?Sized>(
		&mut self,
		p: Point,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		self.serve(DLG_POINT, [point_word(p) as i32, 0, 0, 0], fs, s)
	}

	/// A press on the text screen's cell (`x`, `y`) of a screen `rows` tall.
	pub fn press_cell<S: Store + ?Sized>(
		&mut self,
		(x, y): (u16, u16),
		rows: u16,
		tick: u32,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		self.serve(
			DLG_PRESS_CELL,
			[i32::from(x), i32::from(y), i32::from(rows), tick as i32],
			fs,
			s,
		)
	}

	/// Presses button `id` of the box over the dialog, or the New folder box's OK (`ok`) or Cancel.
	pub fn press_box<S: Store + ?Sized>(
		&mut self,
		id: u8,
		ok: bool,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		self.serve(DLG_PRESS_BOX, [i32::from(id), i32::from(ok), 0, 0], fs, s)
	}

	/// Draws the dialog into the text grid, whose first `rows` rows are the screen; the caret's cell when it shows.
	pub fn paint_text<S: ReadStore + ?Sized, const R: usize>(
		&self,
		s: &S,
		g: &mut Grid<R>,
		rows: usize,
		(scheme, date, h24): (Scheme, &[u8], bool),
	) -> Option<(usize, usize)> {
		let draw = self.api.text?;
		let ops = host::read_ops::<S>();
		let mut store: &S = s;
		let mut t = DlgText {
			size: core::mem::size_of::<DlgText>() as u32,
			grid: host::addr_mut(g),
			rows_cap: R as u32,
			rows: rows as u32,
			mono: u32::from(scheme == Scheme::Mono),
			date: text(date),
			h24: u32::from(h24),
			store: Svc {
				ctx: host::ctx(&mut store),
				ops: host::addr(&ops),
			},
			cursor_x: -1,
			cursor_y: -1,
		};
		// SAFETY: see `open`; the grid is `R` rows of 80 two-byte cells.
		unsafe { draw(host::addr_mut(&mut t)) };
		(t.cursor_x >= 0).then_some((t.cursor_x as usize, t.cursor_y as usize))
	}

	/// A call that answers a number or a geometry from the dialog (the graphics pointer's hit test): `op` with the window dragged by `off`.
	pub fn ask(&self, op: u32, at: (i32, i32), off: (i32, i32)) -> Option<DlgCall> {
		let call = self.api.call?;
		let mut snap = self.snap;
		let mut c = DlgCall {
			size: core::mem::size_of::<DlgCall>() as u32,
			op,
			a: at.0,
			b: at.1,
			c: off.0,
			d: off.1,
			snap: host::addr_mut(&mut snap),
			..DlgCall::default()
		};
		// SAFETY: see `open`. The hit test uses no service, and the session answers on its own copy of the snapshot.
		unsafe { call(host::addr_mut(&mut c)) };
		Some(c)
	}
}
