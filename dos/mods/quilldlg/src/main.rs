// QUILLDLG.DMD: the file dialog of Quill for DOS. The glue between the module interface (`quill-modabi::dlg`: `u32` addresses, a table of
// `extern "C"` entries, services as tables of the program's entries) and the logic (`quill-moddlg`: trait objects in, plain values out).
// Every address is a near offset from the base CS and DS share, so an address is the pointer itself.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
#![no_std]
#![no_main]

extern crate desk_guest; // the panic handler

use core::cell::UnsafeCell;
use core::mem::{size_of, transmute};
use core::slice;

use quill_app::filesession::OpenSpec;
use quill_core::layout::FontRef;
use quill_core::store::{ChunkId, ReadStore, Store};
use quill_dlg::filedlg::PlaceSpec;
use quill_dlg::fs::{DriveKind, FileSystem, Found, FsError};
use quill_dlg::name83::PathBuf;
use quill_dlg::wire::{drive_of, error_of, kind_of};
use quill_grid::Grid;
use quill_modabi::dlg::*;
use quill_modabi::*;
use quill_moddlg::Engine;
use quill_paint::scroll;
use quill_paint::ui::Ui;
use quill_paint::{Rect, Rgb, Surface};

/// The build the module says it is from: `QUILL_BUILD_ID` (decimal) when `build-mods.sh` sets it, a fixed number otherwise.
const BUILD: u32 = parse(option_env!("QUILL_BUILD_ID"));

const fn parse(text: Option<&str>) -> u32 {
	match text {
		None => 0x1A2B_3C4D,
		Some(text) => {
			let bytes = text.as_bytes();
			let mut value: u32 = 0;
			let mut i = 0;
			while i < bytes.len() {
				value = value.wrapping_mul(10).wrapping_add((bytes[i] - b'0') as u32);
				i += 1;
			}
			value
		}
	}
}

struct Cell(UnsafeCell<Engine>);

// SAFETY: one thread, never an interrupt handler (docs/plans/modules.md section 5.5), and the program calls one entry at a time.
unsafe impl Sync for Cell {}

static ENGINE: Cell = Cell(UnsafeCell::new(Engine::new()));

fn engine() -> &'static mut Engine {
	// SAFETY: see `Cell`.
	unsafe { &mut *ENGINE.0.get() }
}

fn fs_ops(svc: Svc) -> &'static FsOps {
	// SAFETY: the program gives the address of its `FsOps` for the length of the call.
	unsafe { &*(svc.ops as usize as *const FsOps) }
}

fn store_ops(svc: Svc) -> &'static StoreOps {
	// SAFETY: as `fs_ops`.
	unsafe { &*(svc.ops as usize as *const StoreOps) }
}

fn surface_ops(svc: Svc) -> &'static SurfaceOps {
	// SAFETY: as `fs_ops`.
	unsafe { &*(svc.ops as usize as *const SurfaceOps) }
}

fn address(bytes: &[u8]) -> u32 {
	bytes.as_ptr() as usize as u32
}

fn text_of(s: Str) -> &'static [u8] {
	if s.len == 0 {
		return &[];
	}
	// SAFETY: the program names `len` readable bytes at `addr` for the length of the call.
	unsafe { slice::from_raw_parts(s.addr as usize as *const u8, s.len as usize) }
}

// ---------------------------------------------------------------------------------------------------------------------------
// The file system
// ---------------------------------------------------------------------------------------------------------------------------

struct HostFs(Svc);

type EachFn = extern "C" fn(user: u32, name: u32, len: u32, attr: u32, size: u32, date: u32, time: u32);

/// The program calls this with each entry; `user` is the address of the `&mut dyn FnMut` of the `list` call.
extern "C" fn each(user: u32, name: u32, len: u32, attr: u32, size: u32, date: u32, time: u32) {
	// SAFETY: `user` is the address of a `&mut dyn FnMut(Found)` local of `list`, alive for the whole call, and the program names `len`
	// readable bytes at `name`.
	unsafe {
		let call = &mut *(user as usize as *mut &mut dyn FnMut(Found<'_>));
		let name = slice::from_raw_parts(name as usize as *const u8, len as usize);
		call(Found {
			name,
			attr: attr as u8,
			size,
			date: date as u16,
			time: time as u16,
		});
	}
}

impl FileSystem for HostFs {
	fn list(&mut self, dir: &[u8], each_entry: &mut dyn FnMut(Found<'_>)) -> Result<(), FsError> {
		let ops = fs_ops(self.0);
		type F = unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let f = unsafe { transmute::<usize, F>(ops.list as usize) };
		let mut cb: &mut dyn FnMut(Found<'_>) = each_entry;
		let cb_ref = &mut cb as *mut &mut dyn FnMut(Found<'_>);
		let each_fn: EachFn = each;
		// SAFETY: the entry reads `dir` and calls `each` only for the length of the call.
		let r = unsafe {
			f(
				self.0.ctx,
				address(dir),
				dir.len() as u32,
				each_fn as usize as u32,
				cb_ref as usize as u32,
			)
		};
		if r == 0 {
			Ok(())
		} else {
			Err(error_of(r))
		}
	}

	fn drives(&mut self) -> u32 {
		type F = unsafe extern "C" fn(u32) -> u32;
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(fs_ops(self.0).drives as usize)(self.0.ctx) }
	}

	fn drive_kind(&mut self, letter: u8) -> DriveKind {
		type F = unsafe extern "C" fn(u32, u32) -> u32;
		// SAFETY: see `entry!`.
		drive_of(unsafe { transmute::<usize, F>(fs_ops(self.0).drive_kind as usize)(self.0.ctx, u32::from(letter)) })
	}

	fn current_dir(&mut self, drive: u8, out: &mut PathBuf) -> Result<(), FsError> {
		type F = unsafe extern "C" fn(u32, u32, u32, u32) -> u32;
		let mut buf = [0u8; 96];
		// SAFETY: see `entry!`; the entry writes at most `cap` bytes at `out`.
		let r = unsafe {
			transmute::<usize, F>(fs_ops(self.0).current_dir as usize)(
				self.0.ctx,
				u32::from(drive),
				buf.as_mut_ptr() as usize as u32,
				buf.len() as u32,
			)
		};
		if r & 0x8000_0000 != 0 {
			return Err(error_of(r & 0x7FFF_FFFF));
		}
		let path = buf.get(..(r as usize).min(buf.len())).unwrap_or(&[]);
		*out = PathBuf::from_bytes(path).ok_or(FsError::Denied)?;
		Ok(())
	}

	fn exists(&mut self, path: &[u8]) -> Option<u8> {
		type F = unsafe extern "C" fn(u32, u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let r = unsafe { transmute::<usize, F>(fs_ops(self.0).exists as usize)(self.0.ctx, address(path), path.len() as u32) };
		(r != 0xFFFF_FFFF).then_some(r as u8)
	}

	fn mkdir(&mut self, path: &[u8]) -> Result<(), FsError> {
		type F = unsafe extern "C" fn(u32, u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let r = unsafe { transmute::<usize, F>(fs_ops(self.0).mkdir as usize)(self.0.ctx, address(path), path.len() as u32) };
		if r == 0 {
			Ok(())
		} else {
			Err(error_of(r))
		}
	}

	fn rename(&mut self, from: &[u8], to: &[u8]) -> Result<(), FsError> {
		type F = unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let r = unsafe {
			transmute::<usize, F>(fs_ops(self.0).rename as usize)(
				self.0.ctx,
				address(from),
				from.len() as u32,
				address(to),
				to.len() as u32,
			)
		};
		if r == 0 {
			Ok(())
		} else {
			Err(error_of(r))
		}
	}

	fn remove(&mut self, path: &[u8]) -> Result<(), FsError> {
		type F = unsafe extern "C" fn(u32, u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let r = unsafe { transmute::<usize, F>(fs_ops(self.0).remove as usize)(self.0.ctx, address(path), path.len() as u32) };
		if r == 0 {
			Ok(())
		} else {
			Err(error_of(r))
		}
	}
}

// ---------------------------------------------------------------------------------------------------------------------------
// The store
// ---------------------------------------------------------------------------------------------------------------------------

struct HostStore(Svc);

impl ReadStore for HostStore {
	fn read(&self, id: ChunkId, offset: u16, out: &mut [u8]) {
		type F = unsafe extern "C" fn(u32, u32, u32, u32, u32);
		// SAFETY: see `entry!`; the entry writes `out.len()` bytes at `out`.
		unsafe {
			transmute::<usize, F>(store_ops(self.0).read as usize)(
				self.0.ctx,
				u32::from(id.0),
				u32::from(offset),
				out.as_mut_ptr() as usize as u32,
				out.len() as u32,
			)
		}
	}

	// The dialog reads no table of Unicode: these keep the program's tables out of the module.
	fn to_unicode(&self, _cp: quill_text::codepage::CodePage, _byte: u8) -> char {
		'\0'
	}

	fn uni(&self, _q: quill_text::unitab::Query) -> u32 {
		0
	}

	fn uni_text(&self, _id: u8, _out: &mut [u8]) -> usize {
		0
	}
}

impl Store for HostStore {
	fn alloc(&mut self, len: u16) -> Option<ChunkId> {
		type F = unsafe extern "C" fn(u32, u32) -> u32;
		// SAFETY: see `entry!`.
		let r = unsafe { transmute::<usize, F>(store_ops(self.0).alloc as usize)(self.0.ctx, u32::from(len)) };
		(r != 0xFFFF_FFFF).then_some(ChunkId(r as u16))
	}

	fn free(&mut self, id: ChunkId) {
		type F = unsafe extern "C" fn(u32, u32);
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(store_ops(self.0).free as usize)(self.0.ctx, u32::from(id.0)) }
	}

	fn write(&mut self, id: ChunkId, offset: u16, data: &[u8]) {
		type F = unsafe extern "C" fn(u32, u32, u32, u32, u32);
		// SAFETY: see `entry!`.
		unsafe {
			transmute::<usize, F>(store_ops(self.0).write as usize)(
				self.0.ctx,
				u32::from(id.0),
				u32::from(offset),
				address(data),
				data.len() as u32,
			)
		}
	}

	fn copy(&mut self, from: (ChunkId, u16), to: (ChunkId, u16), len: u16) {
		type F = unsafe extern "C" fn(u32, u32, u32, u32, u32, u32);
		// SAFETY: see `entry!`.
		unsafe {
			transmute::<usize, F>(store_ops(self.0).copy as usize)(
				self.0.ctx,
				u32::from(from.0 .0),
				u32::from(from.1),
				u32::from(to.0 .0),
				u32::from(to.1),
				u32::from(len),
			)
		}
	}
}

// ---------------------------------------------------------------------------------------------------------------------------
// The surface
// ---------------------------------------------------------------------------------------------------------------------------

struct HostSurface(Svc);

fn rgb(c: Rgb) -> u32 {
	(u32::from(c.0) << 16) | (u32::from(c.1) << 8) | u32::from(c.2)
}

impl Surface for HostSurface {
	type Font = ();

	fn size(&self) -> (i32, i32) {
		(640, 480)
	}

	fn clip(&mut self, r: Option<Rect>) {
		type F = unsafe extern "C" fn(u32, u32, i32, i32, i32, i32);
		let (on, r) = match r {
			Some(r) => (1, r),
			None => (0, Rect::new(0, 0, 0, 0)),
		};
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(surface_ops(self.0).clip as usize)(self.0.ctx, on, r.left, r.top, r.right, r.bottom) }
	}

	fn font(&mut self, _f: &FontRef) -> Self::Font {}

	fn advance(&mut self, _f: Self::Font, ch: u8) -> i32 {
		type F = unsafe extern "C" fn(u32, u32) -> i32;
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(surface_ops(self.0).advance as usize)(self.0.ctx, u32::from(ch)) }
	}

	fn fill_rect(&mut self, r: Rect, c: Rgb) {
		type F = unsafe extern "C" fn(u32, i32, i32, i32, i32, u32);
		// SAFETY: see `entry!`.
		unsafe {
			transmute::<usize, F>(surface_ops(self.0).fill_rect as usize)(self.0.ctx, r.left, r.top, r.right, r.bottom, rgb(c))
		}
	}

	fn hline(&mut self, x0: i32, x1: i32, y: i32, c: Rgb) {
		type F = unsafe extern "C" fn(u32, i32, i32, i32, u32);
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(surface_ops(self.0).hline as usize)(self.0.ctx, x0, x1, y, rgb(c)) }
	}

	fn vline(&mut self, x: i32, y0: i32, y1: i32, c: Rgb) {
		type F = unsafe extern "C" fn(u32, i32, i32, i32, u32);
		// SAFETY: see `entry!`.
		unsafe { transmute::<usize, F>(surface_ops(self.0).vline as usize)(self.0.ctx, x, y0, y1, rgb(c)) }
	}

	fn glyph_run(&mut self, _f: Self::Font, base_y: i32, glyphs: &[(u8, i32)], fg: Rgb, smooth: bool) {
		type F = unsafe extern "C" fn(u32, i32, u32, u32, u32, u32);
		for chunk in glyphs.chunks(32) {
			let mut run = [Glyph::default(); 32];
			for (slot, (ch, x)) in run.iter_mut().zip(chunk) {
				*slot = Glyph {
					x: *x,
					ch: u32::from(*ch),
				};
			}
			// SAFETY: see `entry!`; the entry reads `chunk.len()` glyphs at `run`.
			unsafe {
				transmute::<usize, F>(surface_ops(self.0).glyph_run as usize)(
					self.0.ctx,
					base_y,
					run.as_ptr() as usize as u32,
					chunk.len() as u32,
					rgb(fg),
					u32::from(smooth),
				)
			}
		}
	}

	fn bitmap4(&mut self, _x: i32, _y: i32, _rows: &[u8], _w: i32, _h: i32, _pal: &[Rgb; 16]) {}

	fn rgb_row(&mut self, _x: i32, _y: i32, _rgb: &[u8]) {}

	fn invert_rect(&mut self, _r: Rect) {}
}

// ---------------------------------------------------------------------------------------------------------------------------
// The entries
// ---------------------------------------------------------------------------------------------------------------------------

unsafe extern "C" fn info(out: u32) -> Status {
	if out == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `ModInfo`-sized block at `out` for the length of the call.
	unsafe {
		(out as usize as *mut ModInfo).write(ModInfo {
			size: size_of::<ModInfo>() as u16,
			abi_major: ABI_MAJOR,
			abi_minor: ABI_MINOR,
			kind: KIND_DLG,
			build_id: BUILD,
			arena: 0,
			limit: 0,
		})
	};
	QS_OK
}

unsafe extern "C" fn open(block: u32) -> Status {
	if block == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `DlgOpen` at `block` and a `DlgSnapshot` at its `snap`, for the length of the call.
	let (o, snap) = unsafe {
		let o = &*(block as usize as *const DlgOpen);
		(o, &mut *(o.snap as usize as *mut DlgSnapshot))
	};
	if (o.size as usize) < size_of::<DlgOpen>() || o.snap == 0 {
		return QS_CORRUPT;
	}
	let mut folders = [PlaceSpec { label: b"", path: b"" }; 4];
	let nf = (o.folder_count as usize).min(4);
	for (slot, w) in folders.iter_mut().zip(o.folders.iter()).take(nf) {
		*slot = PlaceSpec {
			label: text_of(w.label),
			path: text_of(w.path),
		};
	}
	let mut recent: [&[u8]; 4] = [&[]; 4];
	let nr = (o.recent_count as usize).min(4);
	for (slot, r) in recent.iter_mut().zip(o.recent.iter()).take(nr) {
		*slot = text_of(*r);
	}
	let spec = OpenSpec {
		kind: kind_of(o.kind as u8),
		folder: text_of(o.folder),
		name: text_of(o.name),
		type_index: o.type_index as usize,
		text_rows: o.text_rows as u16,
		graphics: o.graphics != 0,
		folders: folders.get(..nf).unwrap_or(&[]),
		recent: recent.get(..nr).unwrap_or(&[]),
	};
	let (mut fs, mut store) = (HostFs(o.fs), HostStore(o.store));
	let ok = engine().open(&spec, &mut fs, &mut store);
	*snap = engine().snap;
	if ok {
		QS_OK
	} else {
		QS_UNSUPPORTED
	}
}

unsafe extern "C" fn call(block: u32) -> Status {
	if block == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `DlgCall` at `block` and a `DlgSnapshot` at its `snap`, for the length of the call.
	let (c, snap) = unsafe {
		let c = &mut *(block as usize as *mut DlgCall);
		let snap = c.snap as usize as *mut DlgSnapshot;
		(c, snap)
	};
	if (c.size as usize) < size_of::<DlgCall>() || snap.is_null() {
		return QS_CORRUPT;
	}
	let (mut fs, mut store) = (HostFs(c.fs), HostStore(c.store));
	let reply = engine().call(c, &mut fs, &mut store);
	c.step = reply.step;
	c.value = reply.value;
	c.out = reply.out;
	// SAFETY: `snap` is the program's block.
	unsafe { *snap = engine().snap };
	QS_OK
}

unsafe extern "C" fn text(block: u32) -> Status {
	if block == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `DlgText` at `block` and `rows_cap` rows of 80 two-byte cells at its `grid`, for the length of the call.
	let t = unsafe { &mut *(block as usize as *mut DlgText) };
	if (t.size as usize) < size_of::<DlgText>() || t.grid == 0 || t.rows_cap != 50 {
		return QS_CORRUPT;
	}
	// SAFETY: a `Grid<50>` is exactly 50 rows of 80 cells of two bytes, with no other field.
	let grid = unsafe { &mut *(t.grid as usize as *mut Grid<50>) };
	let store = HostStore(t.store);
	let cursor = engine().text(&store, grid, t.rows as usize, t.mono != 0, (text_of(t.date), t.h24 != 0));
	(t.cursor_x, t.cursor_y) = cursor.map_or((-1, -1), |(x, y)| (x as i32, y as i32));
	QS_OK
}

unsafe extern "C" fn gfx(block: u32) -> Status {
	if block == 0 {
		return QS_CORRUPT;
	}
	// SAFETY: the program gives a `DlgGfx` at `block`, for the length of the call.
	let g = unsafe { &*(block as usize as *const DlgGfx) };
	if (g.size as usize) < size_of::<DlgGfx>() {
		return QS_CORRUPT;
	}
	let mut sf = HostSurface(g.sf);
	let store = HostStore(g.store);
	let ui = Ui {
		font: (),
		ascent: g.ascent,
		height: g.height,
	};
	let held = (g.held < 255).then_some(g.held as usize);
	let bar = match g.bar {
		0 => Some(scroll::Part::LineUp),
		1 => Some(scroll::Part::LineDown),
		2 => Some(scroll::Part::PageUp),
		3 => Some(scroll::Part::PageDown),
		4 => Some(scroll::Part::Thumb),
		_ => None,
	};
	engine().gfx(
		&mut sf,
		&ui,
		&store,
		(g.off_x as i16, g.off_y as i16),
		(held, bar),
		(text_of(g.date), g.h24 != 0),
	);
	QS_OK
}

static TABLE: DlgTableV1 = DlgTableV1 {
	size: size_of::<DlgTableV1>() as u32,
	info: Some(info),
	open: Some(open),
	call: Some(call),
	text: Some(text),
	gfx: Some(gfx),
};

/// The program's block in, the table out. A program of another major or kind is refused; one of another build is accepted, because a
/// release build checks the build itself on the `info` this module answers.
///
/// # Safety
///
/// `start` is a writable `ModStart` of `size` bytes, as the loader passes it.
#[no_mangle]
pub unsafe extern "C" fn app_start(_app: u32, start: *mut ModStart, size: u32) -> i32 {
	if start.is_null() || (size as usize) < size_of::<ModStart>() {
		return QS_CORRUPT as i32;
	}
	// SAFETY: as documented above.
	let start = unsafe { &mut *start };
	if let Err(status) = check_start(start, KIND_DLG, BUILD, Policy::Development) {
		return status as i32;
	}
	start.table = &TABLE as *const DlgTableV1 as usize as u32;
	start.table_len = size_of::<DlgTableV1>() as u32;
	0
}

#[no_mangle]
pub extern "C" fn app_stop(_app: u32) {
	*engine() = Engine::new();
}
