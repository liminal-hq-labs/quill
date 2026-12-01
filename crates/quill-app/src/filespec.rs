// What the editor and the file dialog say to each other, whether the dialog is linked in or a module.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_dlg::filedlg::PlaceSpec;
use quill_dlg::types::Kind;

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
