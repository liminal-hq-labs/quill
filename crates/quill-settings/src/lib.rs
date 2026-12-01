// quill-settings: the settings file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What `QUILL.INI` is made of, with no editor and no file system in it. [`ini::parse`] reads the text a line at a time into
//! `(section, key, value)` calls and [`ini::Writer`] writes the same text through a byte closure; [`Profile`] is the one-key-at-a-time
//! store a shell with its own profile calls (Windows 95's `GetPrivateProfileString`) reads and writes settings through; [`recent`] is the
//! recent-file list and the way a long path is shortened for a menu; [`keys`] names the sections and keys. Everything works on byte
//! slices and closures, so the crate knows no `Store`, `Source` or `Files`.

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

pub mod ini;
pub mod keys;
pub mod recent;

/// A settings store that is read and written one key at a time, as a platform's profile calls do. The whole-file text of
/// [`ini`] is the other way a build keeps settings.
pub trait Profile {
	/// Reads the value of `key` in `section` into `out` and returns its length; 0 when the key is missing or empty.
	fn get(&mut self, section: &[u8], key: &[u8], out: &mut [u8]) -> usize;
	/// Sets `key` in `section` to `value`; `None` deletes the key.
	fn set(&mut self, section: &[u8], key: &[u8], value: Option<&[u8]>);
}

/// The longest file name the recent list and the editor keep, with room for the terminating NUL: a DOS path (79 bytes) or, with
/// `long-names`, a Windows path.
pub const NAME_MAX: usize = if cfg!(feature = "long-names") {
	260
} else {
	80
};
