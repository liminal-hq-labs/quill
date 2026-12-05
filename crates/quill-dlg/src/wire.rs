// The words a program and a dialog module say to each other about keys, parts and file system errors (WP-MOD-4).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Each value is one `u32` (a tag in the top byte, a payload below), so a call carries it as a plain word (`quill-modabi`'s `dlg`). The
//! decoders answer `None` for a word no encoder makes.

use crate::filedlg::{Point, SortBy};
use crate::fs::{DriveKind, FsError};
use crate::types::Kind;
use quill_input::{Dir, Key};

const fn word(tag: u32, payload: u32) -> u32 {
	(tag << 24) | (payload & 0x00FF_FFFF)
}

const DIRS: [Dir; 8] = [
	Dir::Left,
	Dir::Right,
	Dir::Up,
	Dir::Down,
	Dir::Home,
	Dir::End,
	Dir::PageUp,
	Dir::PageDown,
];

/// A key as a word.
pub fn key_word(k: Key) -> u32 {
	match k {
		Key::Char(c) => word(1, c as u32),
		Key::Enter => word(2, 0),
		Key::Backspace => word(3, 0),
		Key::Delete => word(4, 0),
		Key::Esc => word(5, 0),
		Key::Tab => word(6, 0),
		Key::BackTab => word(7, 0),
		Key::Left => word(8, 0),
		Key::Right => word(9, 0),
		Key::Up => word(10, 0),
		Key::Down => word(11, 0),
		Key::Home => word(12, 0),
		Key::End => word(13, 0),
		Key::PageUp => word(14, 0),
		Key::PageDown => word(15, 0),
		Key::CtrlHome => word(16, 0),
		Key::CtrlEnd => word(17, 0),
		Key::Select(d) => word(18, DIRS.iter().position(|x| *x == d).unwrap_or(0) as u32),
		Key::Insert => word(19, 0),
		Key::F(n) => word(20, u32::from(n)),
		Key::Ctrl(c) => word(21, u32::from(c)),
		Key::Alt(c) => word(22, u32::from(c)),
		Key::CtrlEnter => word(23, 0),
		Key::AltF(n) => word(24, u32::from(n)),
	}
}

/// The key a word stands for.
pub fn key_of(w: u32) -> Option<Key> {
	let p = w & 0x00FF_FFFF;
	Some(match w >> 24 {
		1 => Key::Char(char::from_u32(p)?),
		2 => Key::Enter,
		3 => Key::Backspace,
		4 => Key::Delete,
		5 => Key::Esc,
		6 => Key::Tab,
		7 => Key::BackTab,
		8 => Key::Left,
		9 => Key::Right,
		10 => Key::Up,
		11 => Key::Down,
		12 => Key::Home,
		13 => Key::End,
		14 => Key::PageUp,
		15 => Key::PageDown,
		16 => Key::CtrlHome,
		17 => Key::CtrlEnd,
		18 => Key::Select(*DIRS.get(p as usize)?),
		19 => Key::Insert,
		20 => Key::F(p as u8),
		21 => Key::Ctrl(p as u8),
		22 => Key::Alt(p as u8),
		23 => Key::CtrlEnter,
		24 => Key::AltF(p as u8),
		_ => return None,
	})
}

const SORTS: [SortBy; 3] = [SortBy::Name, SortBy::Size, SortBy::Date];

/// A part as a word: the tag says which, the payload is its number.
pub fn point_word(p: Point) -> u32 {
	match p {
		Point::Item(i) => word(1, i as u32),
		Point::Open(i) => word(2, i as u32),
		Point::Place(i) => word(3, i as u32),
		Point::Header(by) => word(4, SORTS.iter().position(|x| *x == by).unwrap_or(0) as u32),
		Point::Button(b) => word(5, u32::from(b)),
		Point::Drop(d) => word(6, u32::from(d)),
		Point::Pick(i) => word(7, i as u32),
		Point::Light(i) => word(8, i as u32),
		Point::Name(n) => word(9, n as u32),
		Point::Bar => word(10, 0),
		Point::Away => word(11, 0),
	}
}

/// The part a word stands for.
pub fn point_of(w: u32) -> Option<Point> {
	let p = w & 0x00FF_FFFF;
	Some(match w >> 24 {
		1 => Point::Item(p as usize),
		2 => Point::Open(p as usize),
		3 => Point::Place(p as usize),
		4 => Point::Header(*SORTS.get(p as usize)?),
		5 => Point::Button(p as u8),
		6 => Point::Drop(p as u8),
		7 => Point::Pick(p as usize),
		8 => Point::Light(p as usize),
		9 => Point::Name(p as usize),
		10 => Point::Bar,
		11 => Point::Away,
		_ => return None,
	})
}

const ERRORS: [FsError; 8] = [
	FsError::NotReady,
	FsError::NotFound,
	FsError::NoPath,
	FsError::Denied,
	FsError::Full,
	FsError::WriteProtected,
	FsError::Unreadable,
	FsError::Unsupported,
];

/// A file system failure as a non-zero word (0 is success).
pub fn error_word(e: FsError) -> u32 {
	ERRORS.iter().position(|x| *x == e).unwrap_or(3) as u32 + 1
}

/// The failure a word stands for; a word no encoder makes is a refusal.
pub fn error_of(w: u32) -> FsError {
	ERRORS
		.get((w as usize).wrapping_sub(1))
		.copied()
		.unwrap_or(FsError::Denied)
}

/// A kind of drive as a word.
pub fn drive_word(k: DriveKind) -> u32 {
	match k {
		DriveKind::Fixed => 0,
		DriveKind::Removable => 1,
		DriveKind::CdRom => 2,
		DriveKind::Network => 3,
	}
}

/// The kind of drive a word stands for.
pub fn drive_of(w: u32) -> DriveKind {
	match w {
		1 => DriveKind::Removable,
		2 => DriveKind::CdRom,
		3 => DriveKind::Network,
		_ => DriveKind::Fixed,
	}
}

/// A dialog kind as a byte.
pub fn kind_word(k: Kind) -> u8 {
	match k {
		Kind::Open => 0,
		Kind::SaveAs => 1,
		Kind::Picture => 2,
	}
}

/// The dialog kind a byte stands for.
pub fn kind_of(b: u8) -> Kind {
	match b {
		1 => Kind::SaveAs,
		2 => Kind::Picture,
		_ => Kind::Open,
	}
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
	use super::*;

	#[test]
	fn keys_and_parts_round_trip() {
		for k in [
			Key::Char('a'),
			Key::Char('é'),
			Key::Enter,
			Key::Select(Dir::PageDown),
			Key::F(5),
			Key::Alt(b'x'),
			Key::Ctrl(b'c'),
			Key::BackTab,
		] {
			assert_eq!(key_of(key_word(k)), Some(k));
		}
		for p in [
			Point::Item(1999),
			Point::Open(3),
			Point::Header(SortBy::Date),
			Point::Button(6),
			Point::Name(78),
			Point::Bar,
			Point::Away,
			Point::Pick(5),
			Point::Light(0),
			Point::Drop(4),
			Point::Place(2),
		] {
			assert_eq!(point_of(point_word(p)), Some(p));
		}
		assert_eq!(key_of(0), None);
		assert_eq!(point_of(0xFF00_0000), None);
	}

	#[test]
	fn errors_and_drives_round_trip() {
		for e in ERRORS {
			assert_eq!(error_of(error_word(e)), e);
		}
		for k in [
			DriveKind::Fixed,
			DriveKind::Removable,
			DriveKind::CdRom,
			DriveKind::Network,
		] {
			assert_eq!(drive_of(drive_word(k)), k);
		}
	}
}
