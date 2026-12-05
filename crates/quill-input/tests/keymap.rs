// One table of keys: what a Windows virtual key and an INT 16h key each decode to, side by side.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_input::accel::{from_vk, is_ctrl_character, Accel};
use quill_input::bios::decode;
use quill_input::script::parse_token;
use quill_input::Key;
use quill_menu::Command;

const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;

/// One row: the key as each platform reports it, and what the editor gets. `vk` is (code, modifiers) for Windows, `bios` is (ASCII, scan)
/// for DOS; either is `None` where that platform has no such key. A Ctrl chord a shell sees as a character is not here.
struct Row {
	name: &'static str,
	vk: Option<(u16, u8)>,
	bios: Option<(u8, u8)>,
	key: Key,
}

const TABLE: &[Row] = &[
	// The four that a character message cannot tell from Tab, Backspace and Enter.
	Row {
		name: "Ctrl+H",
		vk: Some((0x48, CTRL)),
		bios: Some((0x08, 0x23)),
		key: Key::Ctrl(b'h'),
	},
	Row {
		name: "Ctrl+I",
		vk: Some((0x49, CTRL)),
		bios: Some((0x09, 0x17)),
		key: Key::Ctrl(b'i'),
	},
	Row {
		name: "Ctrl+M",
		vk: Some((0x4D, CTRL)),
		bios: Some((0x0D, 0x32)),
		key: Key::Ctrl(b'm'),
	},
	Row {
		name: "Ctrl+B",
		vk: Some((0x42, CTRL)),
		bios: Some((0x02, 0x30)),
		key: Key::Ctrl(b'b'),
	},
	Row {
		name: "Ctrl+Z",
		vk: Some((0x5A, CTRL)),
		bios: Some((0x1A, 0x2C)),
		key: Key::Ctrl(b'z'),
	},
	// Keys with a code of their own: Windows reads them from WM_CHAR, so only the BIOS decodes them here.
	Row {
		name: "Enter",
		vk: None,
		bios: Some((0x0D, 0x1C)),
		key: Key::Enter,
	},
	Row {
		name: "Backspace",
		vk: None,
		bios: Some((0x08, 0x0E)),
		key: Key::Backspace,
	},
	Row {
		name: "Tab",
		vk: None,
		bios: Some((0x09, 0x0F)),
		key: Key::Tab,
	},
	Row {
		name: "Esc",
		vk: None,
		bios: Some((0x1B, 0x01)),
		key: Key::Esc,
	},
	Row {
		name: "Shift+Tab",
		vk: None,
		bios: Some((0, 0x0F)),
		key: Key::BackTab,
	},
	Row {
		name: "Up",
		vk: None,
		bios: Some((0, 0x48)),
		key: Key::Up,
	},
	Row {
		name: "Down",
		vk: None,
		bios: Some((0xE0, 0x50)),
		key: Key::Down,
	},
	Row {
		name: "Left",
		vk: None,
		bios: Some((0, 0x4B)),
		key: Key::Left,
	},
	Row {
		name: "Right",
		vk: None,
		bios: Some((0, 0x4D)),
		key: Key::Right,
	},
	Row {
		name: "Home",
		vk: None,
		bios: Some((0, 0x47)),
		key: Key::Home,
	},
	Row {
		name: "End",
		vk: None,
		bios: Some((0, 0x4F)),
		key: Key::End,
	},
	Row {
		name: "Page Up",
		vk: None,
		bios: Some((0, 0x49)),
		key: Key::PageUp,
	},
	Row {
		name: "Page Down",
		vk: None,
		bios: Some((0, 0x51)),
		key: Key::PageDown,
	},
	Row {
		name: "Delete",
		vk: None,
		bios: Some((0, 0x53)),
		key: Key::Delete,
	},
	Row {
		name: "Insert",
		vk: None,
		bios: Some((0, 0x52)),
		key: Key::Insert,
	},
	Row {
		name: "Ctrl+Home",
		vk: None,
		bios: Some((0, 0x77)),
		key: Key::CtrlHome,
	},
	Row {
		name: "Ctrl+End",
		vk: None,
		bios: Some((0, 0x75)),
		key: Key::CtrlEnd,
	},
	Row {
		name: "F1",
		vk: None,
		bios: Some((0, 0x3B)),
		key: Key::F(1),
	},
	Row {
		name: "F10",
		vk: None,
		bios: Some((0, 0x44)),
		key: Key::F(10),
	},
	Row {
		name: "F11",
		vk: None,
		bios: Some((0, 0x85)),
		key: Key::F(11),
	},
	Row {
		name: "F12",
		vk: None,
		bios: Some((0, 0x86)),
		key: Key::F(12),
	},
	Row {
		name: "Alt+Backspace",
		vk: None,
		bios: Some((0, 0x0E)),
		key: Key::Alt(8),
	},
	Row {
		name: "Alt+F1",
		vk: None,
		bios: Some((0, 0x68)),
		key: Key::AltF(1),
	},
	Row {
		name: "Alt+F3",
		vk: None,
		bios: Some((0, 0x6A)),
		key: Key::AltF(3),
	},
	Row {
		name: "Alt+F10",
		vk: None,
		bios: Some((0, 0x71)),
		key: Key::AltF(10),
	},
	Row {
		name: "Alt+Q",
		vk: None,
		bios: Some((0, 0x10)),
		key: Key::Alt(b'q'),
	},
	Row {
		name: "Alt+1",
		vk: None,
		bios: Some((0, 0x78)),
		key: Key::Alt(b'1'),
	},
	Row {
		name: "Alt+0",
		vk: None,
		bios: Some((0, 0x81)),
		key: Key::Alt(b'0'),
	},
	Row {
		name: "Alt+minus",
		vk: None,
		bios: Some((0, 0x82)),
		key: Key::Alt(b'-'),
	},
	Row {
		name: "Alt+plus",
		vk: None,
		bios: Some((0, 0x4E)),
		key: Key::Alt(b'+'),
	},
	Row {
		name: "Ctrl+Page Up",
		vk: None,
		bios: Some((0, 0x84)),
		key: Key::Ctrl(0x18),
	},
	Row {
		name: "Ctrl+Page Down",
		vk: None,
		bios: Some((0, 0x76)),
		key: Key::Ctrl(0x19),
	},
	Row {
		name: "a",
		vk: None,
		bios: Some((b'a', 0x1E)),
		key: Key::Char('a'),
	},
	Row {
		name: "Space",
		vk: None,
		bios: Some((b' ', 0x39)),
		key: Key::Char(' '),
	},
];

fn shortcut(code: u16, mods: u8) -> Option<Accel> {
	from_vk(code, mods & CTRL != 0, mods & SHIFT != 0, mods & ALT != 0)
}

#[test]
fn every_row_decodes_the_same_on_both_platforms() {
	for row in TABLE {
		if let Some((code, mods)) = row.vk {
			assert_eq!(
				shortcut(code, mods),
				Some(Accel::Key(row.key)),
				"{} by virtual key",
				row.name
			);
		}
		if let Some((ascii, scan)) = row.bios {
			assert_eq!(decode(ascii, scan), Some(row.key), "{} by BIOS", row.name);
		}
	}
}

#[test]
fn the_shortcuts_that_are_actions() {
	const BACK: u16 = 0x08;
	const DELETE: u16 = 0x2E;
	const INSERT: u16 = 0x2D;
	let actions = [
		(BACK, ALT, Command::Undo),
		(DELETE, SHIFT, Command::Cut),
		(INSERT, SHIFT, Command::Paste),
		(INSERT, CTRL, Command::Copy),
		(0x30, CTRL, Command::Zoom(0)),
		(0x60, CTRL, Command::Zoom(0)),
		(0x6B, CTRL, Command::ZoomIn),
		(0x6D, CTRL, Command::ZoomOut),
		(0xBD, CTRL, Command::ZoomOut),
		(0x31, CTRL, Command::Spacing(0)),
		(0x32, CTRL, Command::Spacing(2)),
		(0x35, CTRL, Command::Spacing(1)),
		(0xBB, CTRL | SHIFT, Command::Super),
		(0xBB, CTRL, Command::Sub),
		(0x0D, CTRL, Command::PageBreak),
		(0x0D, CTRL | SHIFT, Command::PageBreak),
		(0x72, ALT, Command::RevealCodes),
	];
	for (code, mods, action) in actions {
		assert_eq!(
			shortcut(code, mods),
			Some(Accel::Command(action)),
			"{code:#x} with {mods}"
		);
	}
}

#[test]
fn keys_that_are_not_shortcuts_are_none() {
	// A letter with no Ctrl, AltGr (Ctrl and Alt), an arrow and a function key are the shell's own.
	for (code, mods) in [
		(0x41, 0),
		(0x41, CTRL | ALT),
		(0x25, 0),
		(0x70, 0),
		(0x25, CTRL),
	] {
		assert_eq!(shortcut(code, mods), None, "{code:#x} with {mods}");
	}
	for ascii_scan in [(0x1B, 0x1A), (0x7F, 0x0E), (0, 0xFF)] {
		assert_eq!(decode(ascii_scan.0, ascii_scan.1), None, "{ascii_scan:?}");
	}
}

#[test]
fn ctrl_enter_is_the_page_break_key_on_dos_and_a_command_on_windows() {
	assert_eq!(decode(0x0A, 0x1C), Some(Key::CtrlEnter));
	assert_eq!(parse_token("ctrlenter"), Some(Key::CtrlEnter));
	// Ctrl+J has the same code and the letter's own scan code; Enter alone is not a shortcut.
	assert_eq!(decode(0x0A, 0x24), Some(Key::Ctrl(b'j')));
	assert_eq!(shortcut(0x0D, 0), None);
}

#[test]
fn control_characters_a_shortcut_must_not_insert() {
	for c in (1..=26).chain([0x1B, 0x1F, 0x7F, b'+', b'-', b'0']) {
		assert!(is_ctrl_character(c), "{c:#x}");
	}
	assert!(!is_ctrl_character(b'a'));
	assert!(!is_ctrl_character(b' '));
}

#[test]
fn scenario_tokens_name_the_same_keys() {
	let tokens: &[(&str, Key)] = &[
		("enter", Key::Enter),
		("bspace", Key::Backspace),
		("down", Key::Down),
		("pagedown", Key::PageDown),
		("space", Key::Char(' ')),
		("f10", Key::F(10)),
		("altminus", Key::Alt(b'-')),
		("ctrl-i", Key::Ctrl(b'i')),
		("x", Key::Char('x')),
	];
	for (token, key) in tokens {
		assert_eq!(parse_token(token), Some(*key), "{token}");
	}
	assert_eq!(parse_token("nonsense"), None);
}

#[test]
fn alt_f3_is_reveal_codes_on_dos_and_a_command_on_windows() {
	assert_eq!(parse_token("altf3"), Some(Key::AltF(3)));
	assert_eq!(parse_token("altf10"), Some(Key::AltF(10)));
	assert_eq!(parse_token("altf11"), None);
	// `altf` alone is Alt with the letter F, as `alt1` is Alt with the digit.
	assert_eq!(parse_token("altf"), Some(Key::Alt(b'f')));
	// Alt+F1 to Alt+F10 are the scan codes 68h to 71h and nothing around them.
	assert_eq!(decode(0, 0x67), None);
	assert_eq!(decode(0, 0x72), None);
}
