// Key tokens: the names the test scenarios use for keys, as DOSBox's AUTOTYPE spells them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::Key;

/// Turns one token into a key: a letter or digit, or a name such as `enter`, `f10`, `down`, `space`. With the file dialog (feature
/// `text-file-dialog`) also `backtab`, `backslash`, `colon`, `star`, `pipe` and `alt` with a letter or digit (`alt1`).
pub fn parse_token(t: &str) -> Option<Key> {
	Some(match t {
		"enter" => Key::Enter,
		// Ctrl+Enter (Insert > Page Break): a real keyboard or a host play makes it; AUTOTYPE cannot, so a scenario for DOSBox uses the menu.
		"ctrlenter" => Key::CtrlEnter,
		"bspace" => Key::Backspace,
		"delete" => Key::Delete,
		"esc" => Key::Esc,
		"tab" => Key::Tab,
		#[cfg(feature = "text-file-dialog")]
		"backtab" => Key::BackTab,
		"left" => Key::Left,
		"right" => Key::Right,
		"up" => Key::Up,
		"down" => Key::Down,
		"home" => Key::Home,
		"end" => Key::End,
		"pageup" => Key::PageUp,
		"pagedown" => Key::PageDown,
		"space" => Key::Char(' '),
		"period" => Key::Char('.'),
		"minus" => Key::Char('-'),
		"insert" => Key::Insert,
		// The DOS zoom keys: Alt with the minus key (scan code 82h) or the keypad's minus (4Ah), and with the keypad's plus (4Eh).
		"altminus" => Key::Alt(b'-'),
		"altplus" => Key::Alt(b'+'),
		// Ctrl+Page Up and Ctrl+Page Down on DOS: the view scrolls three lines and the caret stays.
		"ctrlpageup" => Key::Ctrl(0x18),
		"ctrlpagedown" => Key::Ctrl(0x19),
		#[cfg(feature = "text-file-dialog")]
		"backslash" => Key::Char('\\'),
		#[cfg(feature = "text-file-dialog")]
		"colon" => Key::Char(':'),
		#[cfg(feature = "text-file-dialog")]
		"star" => Key::Char('*'),
		#[cfg(feature = "text-file-dialog")]
		"pipe" => Key::Char('|'),
		_ => {
			let b = t.as_bytes();
			// `ctrl-i`: Ctrl with a letter. AUTOTYPE has no such token, so only a host play (or a real keyboard) makes it.
			if let Some([c]) = t.strip_prefix("ctrl-").map(str::as_bytes) {
				if c.is_ascii_lowercase() {
					return Some(Key::Ctrl(*c));
				}
			}
			// `alt1`, `altn`: Alt with a letter or a digit, for the mnemonics and the sort keys of a dialog.
			#[cfg(feature = "text-file-dialog")]
			if let Some([c]) = t.strip_prefix("alt").map(str::as_bytes) {
				if c.is_ascii_alphanumeric() {
					return Some(Key::Alt(c.to_ascii_lowercase()));
				}
			}
			if b.len() == 1 && b.first().is_some_and(u8::is_ascii_alphanumeric) {
				return b.first().map(|c| Key::Char(char::from(*c)));
			}
			// `altf3`: Alt with a function key (Alt+F3 is Reveal Codes). AUTOTYPE cannot send it, so only a host play makes it.
			if let Some(n) = t.strip_prefix("altf") {
				return n
					.parse::<u8>()
					.ok()
					.filter(|n| (1..=10).contains(n))
					.map(Key::AltF);
			}
			let n = t.strip_prefix('f')?.parse::<u8>().ok()?;
			Key::F(n)
		}
	})
}
