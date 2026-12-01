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
	/// A printable character (ANSI).
	Char(u8),
	/// Enter.
	Enter,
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
