// The program's side of the dialog module's services: a file system and a store as tables of entries a module calls (WP-MOD-4).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A call on the module names each service as a [`Svc`](quill_modabi::dlg::Svc): a context word and the address of a table. The context
//! is the address of a local holding the reference the table's entries use, so nothing is global. Addresses are 32-bit near offsets (DOS);
//! the entries are `extern "C"` and never unwind. Only the DOS program builds with this module.
#![allow(clippy::missing_safety_doc)]

use core::mem::transmute;
use core::slice;

use crate::fs::{FileSystem, Found};
use crate::name83::PathBuf;
use crate::wire::{drive_word, error_word};
use quill_core::store::{ChunkId, ReadStore, Store};
use quill_modabi::dlg::{FsOps, StoreOps};

/// A reference as a context word: the address of the local that holds it.
pub fn ctx<T: ?Sized>(r: &mut T) -> u32 {
	r as *mut T as *mut u8 as usize as u32
}

/// The address of a block the module writes.
pub fn addr_mut<T>(r: &mut T) -> u32 {
	r as *mut T as usize as u32
}

/// The address of a table or a block, as the module takes it.
pub fn addr<T>(r: &T) -> u32 {
	r as *const T as usize as u32
}

fn fnaddr(p: *const ()) -> u32 {
	p as usize as u32
}

type Each = extern "C" fn(u32, u32, u32, u32, u32, u32, u32);

unsafe fn fs_of<'a>(c: u32) -> &'a mut dyn FileSystem {
	// SAFETY: `c` is the address of a `&mut dyn FileSystem` local of the call in progress.
	unsafe { &mut **(c as usize as *mut &mut dyn FileSystem) }
}

unsafe fn bytes<'a>(p: u32, n: u32) -> &'a [u8] {
	if n == 0 {
		return &[];
	}
	// SAFETY: the module names `n` readable bytes at `p` for the length of the call.
	unsafe { slice::from_raw_parts(p as usize as *const u8, n as usize) }
}

extern "C" fn fs_list(c: u32, dir: u32, len: u32, each: u32, user: u32) -> u32 {
	// SAFETY: see `fs_of` and `bytes`; `each` is the module's entry of the `Each` signature.
	unsafe {
		let each = transmute::<usize, Each>(each as usize);
		match fs_of(c).list(bytes(dir, len), &mut |f: Found<'_>| {
			each(
				user,
				f.name.as_ptr() as usize as u32,
				f.name.len() as u32,
				u32::from(f.attr),
				f.size,
				u32::from(f.date),
				u32::from(f.time),
			)
		}) {
			Ok(()) => 0,
			Err(e) => error_word(e),
		}
	}
}

extern "C" fn fs_drives(c: u32) -> u32 {
	// SAFETY: see `fs_of`.
	unsafe { fs_of(c).drives() }
}

extern "C" fn fs_drive_kind(c: u32, letter: u32) -> u32 {
	// SAFETY: see `fs_of`.
	drive_word(unsafe { fs_of(c).drive_kind(letter as u8) })
}

extern "C" fn fs_current_dir(c: u32, drive: u32, out: u32, cap: u32) -> u32 {
	let mut path = PathBuf::new();
	// SAFETY: see `fs_of`; the module gives `cap` writable bytes at `out`.
	unsafe {
		match fs_of(c).current_dir(drive as u8, &mut path) {
			Ok(()) => {
				let p = path.as_bytes();
				let n = p.len().min(cap as usize);
				slice::from_raw_parts_mut(out as usize as *mut u8, n)
					.copy_from_slice(p.get(..n).unwrap_or(&[]));
				n as u32
			}
			Err(e) => 0x8000_0000 | error_word(e),
		}
	}
}

extern "C" fn fs_exists(c: u32, p: u32, n: u32) -> u32 {
	// SAFETY: see `fs_of` and `bytes`.
	unsafe { fs_of(c).exists(bytes(p, n)).map_or(0xFFFF_FFFF, u32::from) }
}

extern "C" fn fs_mkdir(c: u32, p: u32, n: u32) -> u32 {
	// SAFETY: see `fs_of` and `bytes`.
	unsafe { fs_of(c).mkdir(bytes(p, n)).map_or_else(error_word, |()| 0) }
}

extern "C" fn fs_rename(c: u32, a: u32, an: u32, b: u32, bn: u32) -> u32 {
	// SAFETY: see `fs_of` and `bytes`.
	unsafe {
		fs_of(c)
			.rename(bytes(a, an), bytes(b, bn))
			.map_or_else(error_word, |()| 0)
	}
}

extern "C" fn fs_remove(c: u32, p: u32, n: u32) -> u32 {
	// SAFETY: see `fs_of` and `bytes`.
	unsafe { fs_of(c).remove(bytes(p, n)).map_or_else(error_word, |()| 0) }
}

/// The file system's table. The context is [`ctx`] of a `&mut dyn FileSystem`.
pub fn fs_ops() -> FsOps {
	FsOps {
		size: core::mem::size_of::<FsOps>() as u32,
		list: fnaddr(fs_list as *const ()),
		drives: fnaddr(fs_drives as *const ()),
		drive_kind: fnaddr(fs_drive_kind as *const ()),
		current_dir: fnaddr(fs_current_dir as *const ()),
		exists: fnaddr(fs_exists as *const ()),
		mkdir: fnaddr(fs_mkdir as *const ()),
		rename: fnaddr(fs_rename as *const ()),
		remove: fnaddr(fs_remove as *const ()),
	}
}

extern "C" fn st_alloc<S: Store + ?Sized>(c: u32, len: u32) -> u32 {
	// SAFETY: `c` is the address of a `&mut S` local of the call in progress.
	unsafe {
		(**(c as usize as *mut &mut S))
			.alloc(len as u16)
			.map_or(0xFFFF_FFFF, |id| u32::from(id.0))
	}
}

extern "C" fn st_free<S: Store + ?Sized>(c: u32, id: u32) {
	// SAFETY: see `st_alloc`.
	unsafe { (**(c as usize as *mut &mut S)).free(ChunkId(id as u16)) }
}

extern "C" fn st_read<S: Store + ?Sized>(c: u32, id: u32, off: u32, out: u32, len: u32) {
	// SAFETY: see `st_alloc`; the module gives `len` writable bytes at `out`.
	unsafe {
		let out = slice::from_raw_parts_mut(out as usize as *mut u8, len as usize);
		(**(c as usize as *mut &mut S)).read(ChunkId(id as u16), off as u16, out)
	}
}

extern "C" fn st_write<S: Store + ?Sized>(c: u32, id: u32, off: u32, data: u32, len: u32) {
	// SAFETY: see `st_alloc` and `bytes`.
	unsafe {
		(**(c as usize as *mut &mut S)).write(ChunkId(id as u16), off as u16, bytes(data, len))
	}
}

extern "C" fn st_copy<S: Store + ?Sized>(
	c: u32,
	from: u32,
	from_off: u32,
	to: u32,
	to_off: u32,
	len: u32,
) {
	// SAFETY: see `st_alloc`.
	unsafe {
		(**(c as usize as *mut &mut S)).copy(
			(ChunkId(from as u16), from_off as u16),
			(ChunkId(to as u16), to_off as u16),
			len as u16,
		)
	}
}

/// The store's table. The context is [`ctx`] of a `&mut S` local.
pub fn store_ops<S: Store + ?Sized>() -> StoreOps {
	StoreOps {
		size: core::mem::size_of::<StoreOps>() as u32,
		alloc: fnaddr(st_alloc::<S> as *const ()),
		free: fnaddr(st_free::<S> as *const ()),
		read: fnaddr(st_read::<S> as *const ()),
		write: fnaddr(st_write::<S> as *const ()),
		copy: fnaddr(st_copy::<S> as *const ()),
	}
}

extern "C" fn rd_read<S: ReadStore + ?Sized>(c: u32, id: u32, off: u32, out: u32, len: u32) {
	// SAFETY: `c` is the address of a `&S` local of the call in progress; the module gives `len` writable bytes at `out`.
	unsafe {
		let out = slice::from_raw_parts_mut(out as usize as *mut u8, len as usize);
		(**(c as usize as *const &S)).read(ChunkId(id as u16), off as u16, out)
	}
}

/// A store's table for painting: only `read`. The context is [`ctx`] of a `&S` local.
pub fn read_ops<S: ReadStore + ?Sized>() -> StoreOps {
	StoreOps {
		size: core::mem::size_of::<StoreOps>() as u32,
		read: fnaddr(rd_read::<S> as *const ()),
		..StoreOps::default()
	}
}
