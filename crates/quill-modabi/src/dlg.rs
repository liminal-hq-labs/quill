// The dialog kind, version 1: the file dialog of the DOS text and graphics screens as a module.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What crosses between `QUILLDOS.EXE` and `QUILLDLG.DMD` (WP-MOD-4, DOS-50.1). The module keeps the open dialog; every call names the
//! services it may use for the length of that call (the file system, the store the lists live in, the screen's surface) as a [`Svc`]: a
//! context word and the address of a table of entries of the program's, each taking the context first. Nothing is bound at load beyond
//! SDK 1, nothing is global on the program's side, and a module keeps none of the blocks it is given.
//!
//! Every address is a `u32` module address (a near offset on DOS). Every struct is `#[repr(C)]` of `u32` and `u8`.

use crate::Status;

/// `call`'s operations (`DlgCall::op`).
pub const DLG_KEY: u32 = 1;
/// A pointer press on part `a` (the wire form of `quill_dlg::filedlg::Point`).
pub const DLG_POINT: u32 = 2;
/// A press on the text screen's cell (`a`, `b`) of a screen `c` rows tall, at tick `d`.
pub const DLG_PRESS_CELL: u32 = 3;
/// A press on button `a` of the box over the dialog; `b` non-zero when it is the OK of the New folder box.
pub const DLG_PRESS_BOX: u32 = 4;
/// A tick of the shell's poll.
pub const DLG_TICK: u32 = 5;
/// Scrolls the list to entry `a`.
pub const DLG_SCROLL: u32 = 6;
/// Forgets the dialog.
pub const DLG_CLOSE: u32 = 7;
/// The part of the graphics dialog under pixel (`a`, `b`) with the window dragged by (`c`, `d`): the answer is `value`.
pub const DLG_HIT: u32 = 8;
/// The geometry of the graphics dialog with the window dragged by (`c`, `d`): `out` is the name field's rectangle (4 words) then the list's scroll bar (vertical, up, down, track and thumb as 4 words each, travel).
pub const DLG_GEOMETRY: u32 = 9;

/// What a step of the dialog asks of the editor (`DlgCall::step`).
pub const STEP_STAY: u32 = 0;
/// The dialog is gone but the editor is still in it.
pub const STEP_LOST: u32 = 1;
/// The person cancelled.
pub const STEP_CANCEL: u32 = 2;
/// A path was chosen: `DlgSnapshot::chosen`.
pub const STEP_ACCEPT: u32 = 3;

/// Boxes over the dialog (`DlgSnapshot::box_kind`).
pub const BOX_NONE: u8 = 0;
/// A question: Yes and No.
pub const BOX_ASK: u8 = 1;
/// A notice with Retry and Cancel (`box_retry` is the drive's letter).
pub const BOX_RETRY: u8 = 2;
/// A notice with OK.
pub const BOX_OK: u8 = 3;

/// The longest line of a box.
pub const BOX_LINE: usize = 46;
/// The longest name the name field holds, and a chosen path.
pub const NAME_BYTES: usize = 79;
/// The longest name of the New folder box.
pub const FOLDER_BYTES: usize = 12;

/// A service handed to one call: `ctx` is the first argument of every entry of the table at `ops`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Svc {
	/// The program's context word for the service.
	pub ctx: u32,
	/// The module address of the table ([`FsOps`], [`StoreOps`] or [`SurfaceOps`]); 0 for no service.
	pub ops: u32,
}

/// The file system. An entry of the table is `extern "C" fn(ctx, ...) -> u32`; a failure answers `error + 1` of `FsError`'s index.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FsOps {
	/// `size_of::<FsOps>()`.
	pub size: u32,
	/// `list(ctx, dir, dir_len, each, user)`: calls `each(user, name, name_len, attr, size, date, time)` for every entry.
	pub list: u32,
	/// `drives(ctx)`: the bit mask of drives.
	pub drives: u32,
	/// `drive_kind(ctx, letter)`: 0 fixed, 1 removable, 2 CD-ROM, 3 network.
	pub drive_kind: u32,
	/// `current_dir(ctx, drive, out, cap)`: the length written, or `0x8000_0000 | error`.
	pub current_dir: u32,
	/// `exists(ctx, path, len)`: the attributes, or `0xFFFF_FFFF` for none.
	pub exists: u32,
	/// `mkdir(ctx, path, len)`.
	pub mkdir: u32,
	/// `rename(ctx, from, from_len, to, to_len)`.
	pub rename: u32,
	/// `remove(ctx, path, len)`.
	pub remove: u32,
}

/// The store the lists live in: `alloc(ctx, len)` (a chunk id, or `0xFFFF_FFFF`), `free(ctx, id)`, `read(ctx, id, offset, out, len)`,
/// `write(ctx, id, offset, data, len)` and `copy(ctx, from_id, from_offset, to_id, to_offset, len)`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreOps {
	/// `size_of::<StoreOps>()`.
	pub size: u32,
	pub alloc: u32,
	pub free: u32,
	pub read: u32,
	pub write: u32,
	pub copy: u32,
}

/// One glyph of a run: the pen's x and the character.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glyph {
	pub x: i32,
	pub ch: u32,
}

/// The graphics screen's surface, colours as `0x00RRGGBB`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceOps {
	/// `size_of::<SurfaceOps>()`.
	pub size: u32,
	/// `clip(ctx, on, left, top, right, bottom)`.
	pub clip: u32,
	/// `advance(ctx, ch)`.
	pub advance: u32,
	/// `fill_rect(ctx, left, top, right, bottom, rgb)`.
	pub fill_rect: u32,
	/// `hline(ctx, x0, x1, y, rgb)`.
	pub hline: u32,
	/// `vline(ctx, x, y0, y1, rgb)`.
	pub vline: u32,
	/// `glyph_run(ctx, base_y, glyphs, count, rgb, smooth)`, at most 32 glyphs.
	pub glyph_run: u32,
}

/// What the program reads of the open dialog after every call, so a pointer or an overlay never has to ask.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DlgSnapshot {
	pub kind: u8,
	/// Bit 0: a box or the New folder box is open over the dialog. Bit 1: the New folder box is open.
	pub flags: u8,
	pub box_kind: u8,
	pub box_focus: u8,
	pub box_retry: u8,
	pub line1_len: u8,
	pub line2_len: u8,
	pub folder_len: u8,
	pub folder_cursor: u8,
	pub folder_lo: u8,
	pub folder_hi: u8,
	pub name_len: u8,
	pub name_cursor: u8,
	pub chosen_len: u8,
	/// The format index the dialog worked out, or 0xFF for none.
	pub chosen_format: u8,
	pub pad: u8,
	pub list_top: u32,
	pub list_count: u32,
	pub list_rows: u32,
	pub line1: [u8; BOX_LINE],
	pub line2: [u8; BOX_LINE],
	pub folder: [u8; FOLDER_BYTES],
	pub name: [u8; NAME_BYTES],
	pub chosen: [u8; NAME_BYTES],
}

impl Default for DlgSnapshot {
	fn default() -> Self {
		DlgSnapshot {
			kind: 0,
			flags: 0,
			box_kind: 0,
			box_focus: 0,
			box_retry: 0,
			line1_len: 0,
			line2_len: 0,
			folder_len: 0,
			folder_cursor: 0,
			folder_lo: 0,
			folder_hi: 0,
			name_len: 0,
			name_cursor: 0,
			chosen_len: 0,
			chosen_format: 0xFF,
			pad: 0,
			list_top: 0,
			list_count: 0,
			list_rows: 0,
			line1: [0; BOX_LINE],
			line2: [0; BOX_LINE],
			folder: [0; FOLDER_BYTES],
			name: [0; NAME_BYTES],
			chosen: [0; NAME_BYTES],
		}
	}
}

/// A string of the program's: an address and a length.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Str {
	pub addr: u32,
	pub len: u32,
}

/// A named folder among the places.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceWire {
	pub label: Str,
	pub path: Str,
}

/// What `open` is given: the start, the services, and where the snapshot goes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DlgOpen {
	/// `size_of::<DlgOpen>()`.
	pub size: u32,
	pub kind: u32,
	pub graphics: u32,
	pub text_rows: u32,
	pub type_index: u32,
	pub folder: Str,
	pub name: Str,
	pub folder_count: u32,
	pub folders: [PlaceWire; 4],
	pub recent_count: u32,
	pub recent: [Str; 4],
	pub fs: Svc,
	pub store: Svc,
	/// Out: the module address of a [`DlgSnapshot`] the program gives.
	pub snap: u32,
}

/// A call on the open dialog.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DlgCall {
	/// `size_of::<DlgCall>()`.
	pub size: u32,
	/// One of the `DLG_*` operations.
	pub op: u32,
	pub a: i32,
	pub b: i32,
	pub c: i32,
	pub d: i32,
	pub fs: Svc,
	pub store: Svc,
	/// Out: one of the `STEP_*` answers.
	pub step: u32,
	/// Out: an operation's single answer ([`DLG_HIT`]).
	pub value: u32,
	/// Out: [`DLG_GEOMETRY`].
	pub out: [i32; 24],
	/// The module address of the [`DlgSnapshot`] the program keeps; filled after the call.
	pub snap: u32,
}

/// What `text` is given: the grid of cells (`rows_cap` rows of 80, two bytes a cell) to draw into and how.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DlgText {
	/// `size_of::<DlgText>()`.
	pub size: u32,
	pub grid: u32,
	pub rows_cap: u32,
	/// The screen's rows.
	pub rows: u32,
	/// 0 colour, 1 monochrome.
	pub mono: u32,
	pub date: Str,
	pub h24: u32,
	pub store: Svc,
	/// Out: the caret's column and row, or -1 for none.
	pub cursor_x: i32,
	pub cursor_y: i32,
}

/// What `gfx` is given: the surface to draw on and how.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DlgGfx {
	/// `size_of::<DlgGfx>()`.
	pub size: u32,
	pub off_x: i32,
	pub off_y: i32,
	/// The control held down, or 255.
	pub held: u32,
	/// The scroll bar part held down (0 up arrow, 1 down, 2 page up, 3 page down, 4 thumb), or 255.
	pub bar: u32,
	pub date: Str,
	pub h24: u32,
	/// The interface font: from the top of a line to its baseline, and a line's height.
	pub ascent: i32,
	pub height: i32,
	pub store: Svc,
	pub sf: Svc,
}

/// `info(info) -> Status`.
pub type DlgInfoFn = unsafe extern "C" fn(info: u32) -> Status;
/// An entry that takes the address of its block and answers a [`Status`] (`open`, `call`, `text`, `gfx`).
pub type DlgBlockFn = unsafe extern "C" fn(block: u32) -> Status;

/// The DOS operation table of the dialog kind, version 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DlgTableV1 {
	/// `size_of::<DlgTableV1>()`.
	pub size: u32,
	pub info: Option<DlgInfoFn>,
	/// `open(*DlgOpen)`: [`crate::QS_OK`], or [`crate::QS_UNSUPPORTED`] when the dialog could not start (the program asks for a name instead).
	pub open: Option<DlgBlockFn>,
	/// `call(*DlgCall)`.
	pub call: Option<DlgBlockFn>,
	/// `text(*DlgText)`.
	pub text: Option<DlgBlockFn>,
	/// `gfx(*DlgGfx)`.
	pub gfx: Option<DlgBlockFn>,
}
