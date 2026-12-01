// Shortcut keys from virtual-key codes: the Ctrl combinations that a character message cannot tell from Tab, Backspace and Enter.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Windows program that takes its shortcuts from the character messages gets the wrong key for four of them: with Ctrl held, the
//! system turns Ctrl+H into the code for Backspace, Ctrl+I into Tab, Ctrl+J into Line Feed and Ctrl+M into Enter, so Italic inserts a
//! tab and Replace deletes a character. A shell that reads the key-down message, where the virtual-key code and the shift state
//! are separate, asks this table instead and drops the character messages that Ctrl produced. The virtual-key codes are the same on
//! Windows 3.1 and on 32-bit Windows.

use crate::Command;
use quill_input::accel::{lookup, Commands, Shortcut};

pub use quill_input::accel::is_ctrl_character;

/// What a shortcut does: a key the editor's key handler takes, or a command.
pub type Accel = Shortcut<Command>;

impl Commands for Command {
	fn undo() -> Self {
		Command::Undo
	}
	fn cut() -> Self {
		Command::Cut
	}
	fn paste() -> Self {
		Command::Paste
	}
	fn copy() -> Self {
		Command::Copy
	}
	fn zoom(level: u16) -> Self {
		Command::Zoom(level)
	}
	fn zoom_in() -> Self {
		Command::ZoomIn
	}
	fn zoom_out() -> Self {
		Command::ZoomOut
	}
	fn spacing(kind: u8) -> Self {
		Command::Spacing(kind)
	}
	fn superscript() -> Self {
		Command::Super
	}
	fn subscript() -> Self {
		Command::Sub
	}
}

/// The shortcut for virtual key `code` with the given shift state, if it is one. A key that is not a shortcut (a letter typed with
/// no Ctrl, an arrow, a function key) is `None`, and the shell takes it the way it always did. The table is `quill_input::accel::lookup`.
pub fn from_vk(code: u16, ctrl: bool, shift: bool, alt: bool) -> Option<Accel> {
	lookup(code, ctrl, shift, alt)
}
