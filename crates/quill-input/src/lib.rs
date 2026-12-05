// quill-input: the keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What a key press is to Quill: [`Key`] and [`Dir`], the decoders that turn a platform's key codes into them ([`bios`] for INT 16h,
//! [`accel`] for Windows virtual keys) and the names the test scenarios spell keys with ([`script`]). `quill-app` re-exports all of it,
//! so a shell's `quill_app::Key` is this `Key`.

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

pub mod accel;
pub mod bios;
pub mod script;

/// A key, as the platform decodes it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Key {
	/// A printable character. A shell hands the character it has (`Key::ansi` for a Windows-1252 byte); the editor narrows it to
	/// Windows-1252 where it types it and refuses what that lacks.
	Char(char),
	/// Enter.
	Enter,
	/// Ctrl+Enter: Insert > Page Break. Shells that read the BIOS (DOS) pass it as a key; the Windows shells take it from the
	/// shortcut table as a command.
	CtrlEnter,
	/// Backspace.
	Backspace,
	/// Delete.
	Delete,
	/// Escape.
	Esc,
	/// Tab.
	Tab,
	/// Shift+Tab: with a picture selected, the previous picture; otherwise nothing.
	BackTab,
	/// Cursor keys.
	Left,
	/// Right arrow.
	Right,
	/// Up arrow.
	Up,
	/// Down arrow.
	Down,
	/// Home.
	Home,
	/// End.
	End,
	/// Page Up.
	PageUp,
	/// Page Down.
	PageDown,
	/// Ctrl+Home.
	CtrlHome,
	/// Ctrl+End.
	CtrlEnd,
	/// Shift with an arrow, Home, End or a page key: the same movement, extending the selection.
	Select(Dir),
	/// The Insert key.
	Insert,
	/// A function key, 1 to 12.
	F(u8),
	/// Ctrl with a letter, as the lower-case letter.
	Ctrl(u8),
	/// Alt with a letter or digit (the lower-case letter), or with Backspace (8). A shell without native menus passes it so Alt+letter
	/// opens the menu with that mnemonic.
	Alt(u8),
	/// Alt with a function key, 1 to 10 (INT 16h gives Alt+F1 to Alt+F10 scan codes 68h to 71h). Alt+F3 is Reveal Codes.
	AltF(u8),
}

impl Key {
	/// The key for a Windows-1252 byte, as the BIOS and the Windows message loops deliver it.
	#[inline(never)]
	pub fn ansi(b: u8) -> Key {
		Key::Char(quill_text::cp1252::to_char(b))
	}

	/// The Windows-1252 byte a character types, or `None` when the code page has no form for it.
	#[inline(never)]
	pub fn narrow(c: char) -> Option<u8> {
		quill_text::cp1252::from_char(c)
	}
}

/// A direction for the movement keys.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dir {
	/// Left arrow.
	Left,
	/// Right arrow.
	Right,
	/// Up arrow.
	Up,
	/// Down arrow.
	Down,
	/// Home.
	Home,
	/// End.
	End,
	/// Page Up.
	PageUp,
	/// Page Down.
	PageDown,
}
