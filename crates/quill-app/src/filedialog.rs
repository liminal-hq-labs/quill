// The file dialog of the text screens: Open, Save As and Insert Picture as `Mode::File`, in place of the one-line name prompt.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The logic is `quill_dlg::filedlg::FileDlg`, the geometry is `quill_dlg::filelayout`, and the painter is `filepaint`. This module
// owns what is the editor's: when the dialog opens, how a key reaches it, the message boxes over it (replace this file, a drive
// that is not ready, a name that is not valid) and how an accepted name goes back through the same entry points the Windows
// dialogs use (`open_chosen`, `save_as_chosen`, `picture_chosen`). The dialog opens only when the shell asks for it
// (`App::set_file_dialog`) and its `Files` has a file system to list (`Files::fs`); otherwise the name prompt stays.

use quill_core::layout::Measure;
use quill_core::store::Store;
#[cfg(not(feature = "dlg-module"))]
use quill_dlg::filedlg::FileDlg;
use quill_dlg::filedlg::{PlaceSpec, Point};
use quill_dlg::types::Kind;

use crate::filesession::{OpenSpec, Session, Step};
use crate::{App, Files, Key, Mode, Prompt, NAME_MAX};

/// What the status line says when the dialog module is missing or from another build (CORE-93), cut to the 80 columns of the DOS status line
/// (the sentence of `rt::module::missing_message` is 110).
#[cfg(feature = "dlg-module")]
const DIALOG_MISSING: &str =
	"QUILLDLG.DMD is missing or from another build. Run Setup again to repair Quill.";

/// How many bytes of a box's line.
pub const LINE_MAX: usize = 46;

/// One line of a message box.
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Line {
	buf: [u8; LINE_MAX],
	len: usize,
}

impl Line {
	pub(crate) const fn new() -> Line {
		Line {
			buf: [0; LINE_MAX],
			len: 0,
		}
	}

	pub(crate) fn of(parts: &[&[u8]]) -> Line {
		let mut l = Line::new();
		for p in parts {
			l.push(p);
		}
		l
	}

	fn push(&mut self, b: &[u8]) {
		for &c in b {
			if let Some(slot) = self.buf.get_mut(self.len) {
				*slot = c;
				self.len += 1;
			}
		}
	}

	/// The bytes of the line.
	pub fn bytes(&self) -> &[u8] {
		self.buf.get(..self.len).unwrap_or(&[])
	}
}

/// A message box over the dialog, for a painter to draw.
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum FileBox {
	None,
	/// A question with Yes and No: the focused button (0 Yes, 1 No) and two lines
	Ask(u8, Line, Line),
	/// A notice with OK, or with Retry and Cancel when a drive can be tried again; the focused button
	Say(Option<u8>, u8, Line, Line),
}

/// The open file dialog as a painter sees it.
#[cfg(not(feature = "dlg-module"))]
#[derive(Copy, Clone)]
pub struct FileView<'a> {
	/// The dialog's state: folder, list, fields, drop-downs.
	pub dlg: &'a FileDlg,
	/// The message box over it, if any.
	pub boxed: FileBox,
	/// The date pattern (`MM/dd/yyyy`) for [`crate::filetext::date_text`].
	pub date: &'a [u8],
	/// Whether the clock shows 24 hours.
	pub h24: bool,
}

/// The open file dialog as a painter sees it: the module's session, which says what a pointer needs of it.
#[cfg(feature = "dlg-module")]
#[derive(Copy, Clone)]
pub struct FileView<'a> {
	pub(crate) sess: &'a Session,
	/// The date pattern (`MM/dd/yyyy`) for [`crate::filetext::date_text`].
	pub date: &'a [u8],
	/// Whether the clock shows 24 hours.
	pub h24: bool,
}

impl FileView<'_> {
	/// True when a box is open over the dialog: a question, a notice or the name of a new folder. The dialog under it is drawn as it
	/// is and takes no part in the keys.
	#[cfg(not(feature = "dlg-module"))]
	pub fn covered(&self) -> bool {
		self.boxed != FileBox::None || self.dlg.new_folder().is_some()
	}

	/// See the other build's.
	#[cfg(feature = "dlg-module")]
	pub fn covered(&self) -> bool {
		self.sess.snap.flags & 1 != 0
	}

	/// The module's table, for a painter that draws through it.
	#[cfg(feature = "dlg-module")]
	pub fn table(&self) -> &'static quill_modabi::dlg::DlgTableV1 {
		self.sess.api
	}

	/// Asks the module a question about the graphics dialog (a hit test, its geometry) with the window dragged by `off`.
	#[cfg(feature = "dlg-module")]
	pub fn ask(
		&self,
		op: u32,
		at: (i32, i32),
		off: (i32, i32),
	) -> Option<quill_modabi::dlg::DlgCall> {
		self.sess.ask(op, at, off)
	}

	/// Which dialog it is.
	pub fn kind(&self) -> Kind {
		#[cfg(not(feature = "dlg-module"))]
		return self.dlg.kind();
		#[cfg(feature = "dlg-module")]
		return self.sess.kind();
	}

	/// The first entry the list shows, how many entries there are and how many rows the list has.
	pub fn list(&self) -> (usize, usize, usize) {
		#[cfg(not(feature = "dlg-module"))]
		return (
			self.dlg.list().top(),
			self.dlg.list().count(),
			self.dlg.list().rows(),
		);
		#[cfg(feature = "dlg-module")]
		return (
			self.sess.snap.list_top as usize,
			self.sess.snap.list_count as usize,
			self.sess.snap.list_rows as usize,
		);
	}

	/// The file name field's text and caret.
	pub fn name(&self) -> (&[u8], usize) {
		#[cfg(not(feature = "dlg-module"))]
		return (self.dlg.name().as_bytes(), self.dlg.name().cursor());
		#[cfg(feature = "dlg-module")]
		return (
			self.sess
				.snap
				.name
				.get(..usize::from(self.sess.snap.name_len))
				.unwrap_or(&[]),
			usize::from(self.sess.snap.name_cursor),
		);
	}
}

/// A folder the shell names among the places.
#[derive(Copy, Clone)]
struct Named {
	label: [u8; 12],
	label_len: u8,
	path: [u8; NAME_MAX],
	path_len: u8,
}

impl Named {
	const NONE: Named = Named {
		label: [0; 12],
		label_len: 0,
		path: [0; NAME_MAX],
		path_len: 0,
	};

	fn label(&self) -> &[u8] {
		self.label.get(..usize::from(self.label_len)).unwrap_or(&[])
	}

	fn path(&self) -> &[u8] {
		self.path.get(..usize::from(self.path_len)).unwrap_or(&[])
	}
}

/// Everything the file dialog adds to an app.
#[derive(Clone)]
pub(crate) struct State {
	/// The shell uses this dialog in place of the name prompt.
	pub on: bool,
	/// The dialog is laid out for the graphics screen: its list shows the graphics painter's items, not text rows.
	pub graphics: bool,
	pub session: Option<Session>,
	pub kind: Kind,
	shell_places: [Named; 2],
	doc: Named,
	/// The date pattern for the list and the preview (`MM/dd/yyyy`), and whether the clock shows 24 hours
	pub date: [u8; 10],
	pub date_len: u8,
	pub h24: bool,
}

impl State {
	/// The date pattern in use.
	pub(crate) fn date_pattern(&self) -> &[u8] {
		self.date.get(..usize::from(self.date_len)).unwrap_or(&[])
	}

	pub(crate) const fn new() -> State {
		State {
			on: false,
			graphics: false,
			session: None,
			kind: Kind::Open,
			shell_places: [Named::NONE; 2],
			doc: Named::NONE,
			date: *b"MM/dd/yyyy",
			date_len: 10,
			h24: false,
		}
	}
}

fn named(label: &[u8], path: &[u8]) -> Named {
	let mut n = Named::NONE;
	let ll = label.len().min(12);
	let pl = path.len().min(NAME_MAX).min(usize::from(u8::MAX));
	if let (Some(d), Some(s)) = (n.label.get_mut(..ll), label.get(..ll)) {
		d.copy_from_slice(s);
	}
	if let (Some(d), Some(s)) = (n.path.get_mut(..pl), path.get(..pl)) {
		d.copy_from_slice(s);
	}
	n.label_len = ll as u8;
	n.path_len = pl as u8;
	n
}

impl<M: Measure + Clone> App<M> {
	/// Says whether Open, Save As and Insert Picture use the file dialog (when the `Files` has a file system) instead of the name
	/// prompt. The host's text screen and the terminal client turn it on; a shell turns it on once its `Files::fs` works.
	pub fn set_file_dialog(&mut self, on: bool) {
		self.fd.on = on;
	}

	/// Says the file dialog is drawn on the graphics screen, where its list shows 15 items of 16 pixels (`Layout::graphics_items`)
	/// and not the text screen's rows. Call it with `set_file_dialog`.
	pub fn set_file_dialog_graphics(&mut self, on: bool) {
		self.fd.graphics = on;
	}

	/// The folders the file dialog shows among its places after the drives: `label` at most 12 bytes. The shell gives the program's
	/// own folder and the samples folder when there is one; at most two are kept.
	pub fn set_file_places(&mut self, places: &[(&[u8], &[u8])]) {
		self.fd.shell_places = [Named::NONE; 2];
		for (slot, (label, path)) in self.fd.shell_places.iter_mut().zip(places) {
			*slot = named(label, path);
		}
	}

	/// How the file dialog writes dates (a pattern for `datefmt::format`, such as `MM/dd/yyyy`) and whether its clock shows 24 hours.
	pub fn set_file_clock(&mut self, date_pattern: &[u8], h24: bool) {
		let n = date_pattern.len().min(self.fd.date.len());
		self.fd.date = [0; 10];
		if let (Some(d), Some(s)) = (self.fd.date.get_mut(..n), date_pattern.get(..n)) {
			d.copy_from_slice(s);
		}
		self.fd.date_len = n as u8;
		self.fd.h24 = h24;
	}

	/// The `[Quill] DocFolder` setting: where the person keeps documents, shown among the places when it is set.
	pub(crate) fn set_doc_folder(&mut self, path: &[u8]) {
		self.fd.doc = if path.is_empty() {
			Named::NONE
		} else {
			named(b"Documents", path)
		};
	}

	/// What a painter of the file dialog draws: the dialog, the box over it and how dates and times are written. `None` when the dialog
	/// is not open.
	pub fn file_view(&self) -> Option<FileView<'_>> {
		let sess = self
			.fd
			.session
			.as_ref()
			.filter(|_| self.file_dialog_open())?;
		Some(sess.view(self.fd.date_pattern(), self.fd.h24))
	}

	/// True while the file dialog is open.
	pub fn file_dialog_open(&self) -> bool {
		matches!(self.mode, Mode::File)
	}

	/// A tick of the shell's poll (about 55 ms): a type-ahead prefix in the file dialog ages.
	pub fn file_tick(&mut self) {
		if let Some(d) = &mut self.fd.session {
			d.tick();
		}
	}

	/// Opens the file dialog for `kind` of prompt when the shell wants it and can list files. False leaves everything as it was.
	pub(crate) fn try_file_dialog<S: Store + ?Sized, F: Files>(
		&mut self,
		s: &mut S,
		f: &mut F,
		kind: Prompt,
	) -> bool {
		let kind = match kind {
			Prompt::Open => Kind::Open,
			Prompt::SaveAs => Kind::SaveAs,
			Prompt::Picture => Kind::Picture,
			Prompt::Print => return false,
		};
		if !self.fd.on {
			return false;
		}
		// What the Save As dialog starts with, and the places, are the editor's to say.
		let start_as = self.save_as_start();
		let (name, type_index) = if kind == Kind::SaveAs {
			(start_as.name, start_as.type_index)
		} else {
			(&[][..], 0)
		};
		let mut folders: [PlaceSpec<'_>; 4] = [PlaceSpec {
			label: b"",
			path: b"",
		}; 4];
		let mut n = 0;
		// The folder is remembered with its closing backslash; the dialog is given it without, as a path it lists.
		let last = self.last_folder();
		let last = match last.split_last() {
			Some((b'\\', rest)) if last.len() > 3 => rest,
			_ => last,
		};
		fn put<'a>(folders: &mut [PlaceSpec<'a>; 4], spec: PlaceSpec<'a>, n: &mut usize) {
			if let Some(slot) = folders.get_mut(*n) {
				*slot = spec;
				*n += 1;
			}
		}
		let doc = self.fd.doc;
		if doc.label_len > 0 {
			put(
				&mut folders,
				PlaceSpec {
					label: doc.label(),
					path: doc.path(),
				},
				&mut n,
			);
		}
		for p in &self.fd.shell_places {
			if p.label_len > 0 {
				put(
					&mut folders,
					PlaceSpec {
						label: p.label(),
						path: p.path(),
					},
					&mut n,
				);
			}
		}
		if !last.is_empty() {
			put(
				&mut folders,
				PlaceSpec {
					label: b"Last used",
					path: last,
				},
				&mut n,
			);
		}
		let mut recent: [&[u8]; 4] = [&[]; 4];
		let mut nr = 0;
		if kind != Kind::Picture {
			for (slot, r) in recent.iter_mut().zip(self.recent.iter()) {
				*slot = r;
				nr += 1;
			}
		}
		let spec = OpenSpec {
			kind,
			folder: last,
			name,
			type_index,
			text_rows: self.rows as u16 + 2,
			graphics: self.fd.graphics,
			folders: folders.get(..n).unwrap_or(&[]),
			recent: recent.get(..nr).unwrap_or(&[]),
		};
		// A start folder that cannot be read leaves the name prompt, which at least takes a path.
		#[cfg(feature = "dlg-module")]
		let Some(api) = f.dialog_module() else {
			// CORE-93: say why the name prompt takes over.
			self.set_message(DIALOG_MISSING);
			return false;
		};
		#[cfg(feature = "dlg-module")]
		let opened = Session::open(&spec, f.fs(), s, api);
		#[cfg(not(feature = "dlg-module"))]
		let opened = Session::open(&spec, f.fs(), s);
		match opened {
			Some(sess) => {
				self.fd.session = Some(sess);
				self.fd.kind = kind;
				self.mode = Mode::File;
				true
			}
			None => false,
		}
	}

	/// A key while the file dialog is open.
	#[inline(never)] // keeps the dialog's locals out of `key`'s frame
	pub(crate) fn key_file<S: Store + ?Sized, F: Files>(&mut self, s: &mut S, f: &mut F, k: Key) {
		let Some(mut sess) = self.fd.session.take() else {
			self.mode = Mode::Edit;
			return;
		};
		let step = sess.key(k, f.fs(), s);
		self.file_step(s, f, sess, step);
	}

	/// A pointer press on part `p` of the file dialog, as the painter's hit test names it. It does nothing while a box is open over
	/// the dialog (the box's own buttons are the overlay's widgets).
	#[inline(never)]
	pub fn file_point<S: Store + ?Sized, F: Files>(&mut self, s: &mut S, f: &mut F, p: Point) {
		let Some(mut sess) = self.fd.session.take() else {
			return;
		};
		let step = sess.point(p, f.fs(), s);
		self.file_step(s, f, sess, step);
	}

	/// A press on the text screen's cell (`col`, `row`) while the file dialog is open.
	#[inline(never)]
	pub(crate) fn file_cell_press<S: Store + ?Sized, F: Files>(
		&mut self,
		s: &mut S,
		f: &mut F,
		(col, row): (i32, i32),
		tick: u32,
	) {
		let (x, y) = (
			u16::try_from(col).unwrap_or(u16::MAX),
			u16::try_from(row).unwrap_or(u16::MAX),
		);
		let rows = self.rows as u16 + 2;
		let Some(mut sess) = self.fd.session.take() else {
			return;
		};
		let step = sess.press_cell((x, y), rows, tick, f.fs(), s);
		self.file_step(s, f, sess, step);
	}

	/// Scrolls the file dialog's list so entry `top` is the first shown, as its scroll bar and the wheel do.
	pub fn file_scroll(&mut self, top: i32) {
		if let Some(d) = &mut self.fd.session {
			d.scroll(top);
		}
	}

	/// Presses button `id` of the box over the file dialog: Yes or No, Retry or Cancel, OK, or the New folder box's OK and Cancel.
	pub(crate) fn press_file_box<S: Store + ?Sized, F: Files>(
		&mut self,
		s: &mut S,
		f: &mut F,
		id: u8,
		ok: bool,
	) {
		let Some(mut sess) = self.fd.session.take() else {
			self.mode = Mode::Edit;
			return;
		};
		let step = sess.press_box(id, ok, f.fs(), s);
		self.file_step(s, f, sess, step);
	}

	/// Acts on what the dialog said: keeps it, or ends and hands the name to the flow.
	fn file_step<S: Store + ?Sized, F: Files>(
		&mut self,
		s: &mut S,
		f: &mut F,
		sess: Session,
		step: Step,
	) {
		match step {
			Step::Stay => self.fd.session = Some(sess),
			Step::Lost => {}
			Step::Cancel => {
				self.mode = Mode::Edit;
				self.pending = None;
			}
			Step::Accept => {
				let mut path = [0u8; NAME_MAX];
				let n = sess.chosen_into(&mut path);
				let format = sess.chosen().1;
				let kind = self.fd.kind;
				self.mode = Mode::Edit;
				let path = path.get(..n).unwrap_or(&[]);
				self.file_chosen(s, f, kind, path, format);
			}
		}
	}

	/// The dialog returned `path`: the same entry points the Windows dialogs answer through.
	fn file_chosen<S: Store + ?Sized, F: Files>(
		&mut self,
		s: &mut S,
		f: &mut F,
		kind: Kind,
		path: &[u8],
		format: Option<u8>,
	) {
		let result = match kind {
			Kind::Open => self.open_chosen(s, f, path),
			Kind::Picture => self.picture_chosen(s, f, path),
			Kind::SaveAs => {
				// The format the dialog worked out (a known extension, else the type) is the one the save writes.
				let old = self.fmt;
				if let Some(fm) = format {
					self.fmt = fm;
				}
				let r = self.save_as_chosen(s, f, path);
				if r.is_err() {
					self.fmt = old;
				}
				r
			}
		};
		// A failure has already put its words on the status line.
		let _ = result;
	}
}
