// The section and key names of QUILL.INI.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/// The section of the editor's own settings.
pub const QUILL: &[u8] = b"Quill";
/// The section of the recent files on DOS and Windows 3.x.
pub const RECENT: &str = "Recent";
/// The section of the recent files on Windows 95 and later, whose names may be long ones the Windows 3.x build cannot open.
pub const RECENT32: &str = "Recent32";
/// The recent file keys are `File` and a digit, `1` to `4`.
pub const FILE: &[u8; 4] = b"File";

/// The spelling language.
pub const LANGUAGE: &[u8] = b"Language";
/// Check Spelling as You Type.
pub const AS_YOU_TYPE: &[u8] = b"AsYouType";
/// The last folder a file dialog used.
pub const FOLDER: &[u8] = b"Folder";
/// The central folder of the text file dialog.
pub const DOC_FOLDER: &[u8] = b"DocFolder";
/// The zoom: a percentage or `Width`.
pub const ZOOM: &[u8] = b"Zoom";
/// `0` keeps the caret steady.
pub const BLINK: &[u8] = b"Blink";
/// The toolbar, ruler, status bar and formatting bar, each `1` or `0`, as bits of the editor's chrome flags (1, 2, 4 and 8).
pub const TOOLBAR: &[u8] = b"Toolbar";
/// See `TOOLBAR`.
pub const RULER: &[u8] = b"Ruler";
/// See `TOOLBAR`.
pub const STATUS_BAR: &[u8] = b"StatusBar";
/// See `TOOLBAR`.
pub const FORMATTING_BAR: &[u8] = b"FormattingBar";

/// The height of the Reveal Codes pane, as a percentage of the page area (15 to 70; 30 when absent).
pub const CODES_SIZE: &[u8] = b"CodesSize";

/// The key of recent file `n` (0 is the most recent): `File1` to `File4`.
pub fn recent_file(n: usize) -> [u8; 5] {
	let [a, b, c, d] = *FILE;
	[
		a,
		b,
		c,
		d,
		b'1'.saturating_add(u8::try_from(n).unwrap_or(0)),
	]
}
