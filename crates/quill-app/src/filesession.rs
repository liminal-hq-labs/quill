// The open file dialog as one value: the dialog's state, the box over it and what a key, a press or a tick does to them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// A `Session` knows nothing of `App`: it takes keys and presses, a file system and a store, and answers with a `Step` for the editor
// to act on. It is the static half of the seam of `QUILLDLG.DMD` (docs/plans/modules.md, WP-MOD-4): the host tests and every shell that
// links the dialog use it directly, and the DOS module wraps the same value behind its table.

use quill_core::store::Store;
use quill_dlg::filedlg::{DlgError, FileDlg, Outcome, PlaceSpec, Point, Question, Start};
use quill_dlg::filelayout::{Layout, Screen};
use quill_dlg::fs::FileSystem;
use quill_dlg::key::DlgKey;
use quill_dlg::name83::NameError;
use quill_dlg::types::Kind;

use crate::filedialog::{FileBox, FileView, Line, LINE_MAX};
use crate::paint::filepaint;
use crate::{Key, NAME_MAX};

/// What the editor tells the dialog it opens with.
pub struct OpenSpec<'a> {
	pub kind: Kind,
	pub folder: &'a [u8],
	pub name: &'a [u8],
	pub type_index: usize,
	/// The text screen's rows (the dialog's height decides its list), or 0 on the graphics screen
	pub text_rows: u16,
	pub graphics: bool,
	pub folders: &'a [PlaceSpec<'a>],
	pub recent: &'a [&'a [u8]],
}

/// What the editor does after the dialog took an input.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Step {
	/// The dialog stays open.
	Stay,
	/// The dialog has nothing left to show but the editor is still in it: the session is dropped.
	Lost,
	/// The person cancelled.
	Cancel,
	/// A name was chosen: `chosen` and `chosen_format` have it.
	Accept,
}

/// The words of the boxes.
pub mod words {
	pub const TOO_LONG: &[u8] = b"That path is too long for Quill.";
	pub const NOT_VALID: &[u8] = b"That is not a valid DOS file name.";
	pub const DEVICE: &[u8] = b" is a name DOS keeps for a device.";
	pub const NOT_FOUND: &[u8] = b" was not found. Check the name.";
	pub const NO_PATH: &[u8] = b"That folder does not exist.";
	pub const READ_ONLY: &[u8] = b" is read-only. Save it under another name.";
	pub const ACCESS: &[u8] = b"Quill cannot use that; access was refused.";
	pub const FULL: &[u8] = b"The disk is full.";
	pub const UNSUPPORTED: &[u8] = b"That is not available here.";
	pub const MEMORY: &[u8] = b"There is not enough memory to complete this.";
	pub const EXISTS: &[u8] = b" already exists.";
	pub const REPLACE: &[u8] = b"Do you want to replace it?";
	pub const TEXT_WARNING: &[u8] = b"Saving in text format will remove all";
	pub const TEXT_WARNING_2: &[u8] = b"formatting and pictures. Save anyway?";
}

/// The open dialog.
#[derive(Clone)]
pub struct Session {
	pub(crate) dlg: FileDlg,
	pub(crate) boxed: FileBox,
	/// The tick and entry of the last press on a list entry, for a double click (`u16::MAX` for none).
	last: (u32, u16),
}

/// The key a dialog sees for an editor key; `None` for one it has no use for.
fn dlg_key(k: Key) -> Option<DlgKey> {
	DlgKey::try_from(k).ok()
}

impl Session {
	/// Opens the dialog; `None` when there is no file system or the start folder cannot be read.
	pub fn open<S: Store + ?Sized>(
		spec: &OpenSpec<'_>,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Option<Session> {
		let screen = if spec.graphics {
			Screen::Graphics
		} else {
			Screen::Text(spec.text_rows)
		};
		let rows = Layout::new(screen, spec.kind).map_or(1, |l| {
			if spec.graphics {
				u16::from(l.graphics_items())
			} else {
				l.list_rows
			}
			.min(255)
		}) as u8;
		let mut start = Start::new(spec.folder, spec.name, rows);
		start.type_index = spec.type_index;
		start.folders = spec.folders;
		start.recent = spec.recent;
		let dlg = FileDlg::new(spec.kind, start, fs?, s).ok()?;
		Some(Session {
			dlg,
			boxed: FileBox::None,
			last: (0, u16::MAX),
		})
	}

	/// The dialog's own state.
	pub fn dlg(&self) -> &FileDlg {
		&self.dlg
	}

	/// The box over the dialog.
	pub fn boxed(&self) -> FileBox {
		self.boxed
	}

	/// Draws the dialog into the text grid, whose first `rows` rows are the screen; the caret's cell when it shows.
	pub fn paint_text<S: quill_core::store::ReadStore + ?Sized, const R: usize>(
		&self,
		s: &S,
		g: &mut quill_grid::Grid<R>,
		rows: usize,
		(scheme, date, h24): (crate::Scheme, &[u8], bool),
	) -> Option<(usize, usize)> {
		filepaint::draw(self, s, g, rows, (scheme, filepaint::Fmt { date, h24 }))
	}

	/// What a painter draws.
	pub fn view<'a>(&'a self, date: &'a [u8], h24: bool) -> FileView<'a> {
		FileView {
			dlg: &self.dlg,
			boxed: self.boxed,
			date,
			h24,
		}
	}

	/// The path the dialog chose, and the format index it worked out.
	pub fn chosen(&self) -> (&[u8], Option<u8>) {
		(self.dlg.chosen(), self.dlg.chosen_format().map(|f| f.index() as u8))
	}

	/// A tick of the shell's poll.
	pub fn tick(&mut self) {
		self.dlg.tick();
	}

	/// Scrolls the list so entry `top` is first, unless a box is open.
	pub fn scroll(&mut self, top: i32) {
		if self.boxed == FileBox::None {
			self.dlg.scroll_to(top.max(0) as usize);
		}
	}

	/// A key.
	#[inline(never)]
	pub fn key<S: Store + ?Sized>(
		&mut self,
		k: Key,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		let out = match self.boxed {
			FileBox::None => match dlg_key(k) {
				Some(dk) => match fs {
					Some(fs) => self.dlg.key(dk, fs, s),
					None => Outcome::Cancel,
				},
				None => Outcome::None,
			},
			FileBox::Ask(focus, l1, l2) => match self.ask_key(k, focus, l1, l2) {
				Some(yes) => {
					self.boxed = FileBox::None;
					self.dlg.answer(yes, s)
				}
				None => Outcome::None,
			},
			FileBox::Say(retry, focus, l1, l2) => match self.say_key(k, retry, focus, l1, l2) {
				Some(true) => {
					self.boxed = FileBox::None;
					match (retry, fs) {
						(Some(letter), Some(fs)) => self.dlg.go_drive(letter, fs, s),
						_ => Outcome::None,
					}
				}
				Some(false) => {
					self.boxed = FileBox::None;
					Outcome::None
				}
				None => Outcome::None,
			},
		};
		self.outcome(out)
	}

	/// A pointer press on part `p`; nothing while a box is open.
	#[inline(never)]
	pub fn point<S: Store + ?Sized>(
		&mut self,
		p: Point,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		if self.boxed != FileBox::None {
			return Step::Stay;
		}
		let out = match fs {
			Some(fs) => self.dlg.point(p, fs, s),
			None => Outcome::Cancel,
		};
		self.outcome(out)
	}

	/// A press on the text screen's cell (`x`, `y`) of a screen `rows` tall.
	#[inline(never)]
	pub fn press_cell<S: Store + ?Sized>(
		&mut self,
		(x, y): (u16, u16),
		rows: u16,
		tick: u32,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		let boxed = self.boxed;
		if boxed != FileBox::None {
			if let Some(i) = filepaint::box_button(rows, boxed, x, y) {
				return self.press_box(i, true, fs, s);
			}
			return Step::Stay;
		}
		if self.dlg.new_folder().is_some() {
			return Step::Stay;
		}
		let mut at = filepaint::hit(&self.dlg, rows, x, y);
		if at == Point::Bar {
			let top = filepaint::bar_press(&self.dlg, rows, y);
			self.scroll(top as i32);
		} else if let Point::Item(i) = at {
			let (t, k) = self.last;
			let again = usize::from(k) == i && tick.wrapping_sub(t) <= crate::mouse::DOUBLE_TICKS;
			self.last = if again { (0, u16::MAX) } else { (tick, i as u16) };
			if again {
				at = Point::Open(i);
			}
		}
		if at != Point::Bar {
			return self.point(at, fs, s);
		}
		Step::Stay
	}

	/// Presses button `id` of the box over the dialog, or the New folder box's OK (`ok`) or Cancel.
	pub fn press_box<S: Store + ?Sized>(
		&mut self,
		id: u8,
		ok: bool,
		fs: Option<&mut dyn FileSystem>,
		s: &mut S,
	) -> Step {
		let k = match &mut self.boxed {
			FileBox::Ask(focus, ..) | FileBox::Say(Some(_), focus, ..) => {
				*focus = id;
				Key::Enter
			}
			FileBox::Say(None, ..) => Key::Enter,
			FileBox::None if ok => Key::Enter,
			FileBox::None => Key::Esc,
		};
		self.key(k, fs, s)
	}

	/// Keys of a Yes or No box: `Some(true)` for Yes, `Some(false)` for No, `None` to stay.
	fn ask_key(&mut self, k: Key, focus: u8, l1: Line, l2: Line) -> Option<bool> {
		match k {
			Key::Char('y' | 'Y') => Some(true),
			Key::Char('n' | 'N') | Key::Esc => Some(false),
			Key::Enter => Some(focus == 0),
			Key::Tab | Key::BackTab | Key::Left | Key::Right => {
				self.boxed = FileBox::Ask(1 - focus.min(1), l1, l2);
				None
			}
			_ => None,
		}
	}

	/// Keys of a notice: `Some(true)` to try the drive again, `Some(false)` to close it, `None` to stay.
	fn say_key(
		&mut self,
		k: Key,
		retry: Option<u8>,
		focus: u8,
		l1: Line,
		l2: Line,
	) -> Option<bool> {
		match (k, retry) {
			(Key::Esc, _) => Some(false),
			(Key::Char('r' | 'R'), Some(_)) => Some(true),
			(Key::Char('c' | 'C'), Some(_)) => Some(false),
			(Key::Enter | Key::Char(' '), Some(_)) => Some(focus == 0),
			(Key::Enter | Key::Char(' '), None) => Some(false),
			(Key::Tab | Key::BackTab | Key::Left | Key::Right, Some(_)) => {
				self.boxed = FileBox::Say(retry, 1 - focus.min(1), l1, l2);
				None
			}
			_ => None,
		}
	}

	/// Acts on what the dialog said: keeps it, asks, shows an error, or ends.
	fn outcome(&mut self, out: Outcome) -> Step {
		match out {
			Outcome::None => {}
			Outcome::Ask(q) => {
				let path = self.dlg.chosen();
				let (l1, l2) = match q {
					Question::Overwrite => {
						let mut shown = [0u8; LINE_MAX];
						let n = crate::recent::shorten_path(
							path,
							LINE_MAX - words::EXISTS.len(),
							&mut shown,
						);
						(
							Line::of(&[shown.get(..n).unwrap_or(&[]), words::EXISTS]),
							Line::of(&[words::REPLACE]),
						)
					}
					Question::TextWarning => (
						Line::of(&[words::TEXT_WARNING]),
						Line::of(&[words::TEXT_WARNING_2]),
					),
				};
				// Replacing a file defaults to No; the text warning to Yes.
				let focus = if q == Question::Overwrite { 1 } else { 0 };
				self.boxed = FileBox::Ask(focus, l1, l2);
			}
			Outcome::Error(e) => {
				let (l1, l2, retry) = error_words(&self.dlg, e);
				self.boxed = FileBox::Say(retry, 0, l1, l2);
			}
			Outcome::Cancel => {
				self.boxed = FileBox::None;
				return Step::Cancel;
			}
			Outcome::Accept => {
				self.boxed = FileBox::None;
				return Step::Accept;
			}
		}
		if self.dlg.is_done() {
			Step::Lost
		} else {
			Step::Stay
		}
	}

	/// Copies the chosen path into `out`; returns its length.
	pub fn chosen_into(&self, out: &mut [u8; NAME_MAX]) -> usize {
		let chosen = self.dlg.chosen();
		let n = chosen.len().min(NAME_MAX);
		if let (Some(d), Some(sv)) = (out.get_mut(..n), chosen.get(..n)) {
			d.copy_from_slice(sv);
		}
		n
	}
}

fn file_name(path: &[u8]) -> &[u8] {
	quill_dlg::name83::last_part(path)
}

/// The letter of the drive the dialog is on, for the words about its disk.
fn drive_of(dlg: &FileDlg) -> [u8; 1] {
	[dlg.folder().first().map_or(b'A', u8::to_ascii_uppercase)]
}

/// The words of a refusal: two lines, and a drive that can be tried again.
fn error_words(dlg: &FileDlg, e: DlgError) -> (Line, Line, Option<u8>) {
	let name = file_name(dlg.chosen());
	let one = |t: &[u8]| (Line::of(&[t]), Line::new(), None);
	match e {
		DlgError::BadName(NameError::PathTooLong) => one(words::TOO_LONG),
		DlgError::BadName(NameError::Reserved) => {
			(Line::of(&[name, words::DEVICE]), Line::new(), None)
		}
		DlgError::BadName(_) => one(words::NOT_VALID),
		DlgError::NotFound => (Line::of(&[name, words::NOT_FOUND]), Line::new(), None),
		DlgError::NoPath => one(words::NO_PATH),
		DlgError::ReadOnly => (Line::of(&[name, words::READ_ONLY]), Line::new(), None),
		DlgError::NotReady(d) => (
			Line::of(&[b"Drive ", &[d], b": is not ready."]),
			Line::of(&[b"Insert a disk and choose Retry."]),
			Some(d),
		),
		DlgError::Fs(quill_dlg::fs::FsError::Full) => one(words::FULL),
		DlgError::Fs(quill_dlg::fs::FsError::WriteProtected) => (
			Line::of(&[
				b"The disk in drive ",
				&drive_of(dlg),
				b": is write-protected.",
			]),
			Line::new(),
			None,
		),
		DlgError::Fs(quill_dlg::fs::FsError::Unreadable) => (
			Line::of(&[b"The disk in drive ", &drive_of(dlg), b": cannot be read."]),
			Line::of(&[b"It may not be formatted."]),
			None,
		),
		DlgError::Fs(quill_dlg::fs::FsError::Unsupported) => one(words::UNSUPPORTED),
		DlgError::Fs(_) => one(words::ACCESS),
		DlgError::NoMemory => one(words::MEMORY),
	}
}
