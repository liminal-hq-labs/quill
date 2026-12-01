// The optional modules QUILLDOS.EXE loads from its own folder: QUILLPIC.DMD decodes the PNG pictures the program no longer carries
// (docs/plans/modules.md, WP-MOD-3), and QUILLDLG.DMD keeps the file dialog (WP-MOD-4: `dialog` loads it on the first Open, Save As or Insert
// Picture and hands the program its table, or `None` when it is missing or from another build, and the name prompt takes over). The seam is `quill_picture::modular`: this file installs the decoder at start, loads the module on the
// first PNG, and answers `Unsupported` when it is missing or from another build, so the painter shows the grey box and the shell says why
// once (CORE-93).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use alloc::vec::Vec;
use core::cell::UnsafeCell;
use quill_formats::io::Source;
use quill_image::ImageError;
use quill_modabi::dlg::DlgTableV1;
use quill_modabi::{
	self as abi, Chunk, ChunkList, PicCloseFn, PicOpen, PicOpenFn, PicRows, PicRowsFn, Status, KIND_DLG, KIND_PIC,
};
use quill_picture::WINDOW;
use rt::module::{self, Module, Options, Policy};

/// The build this program says it is from (`dos/build.sh` passes `QUILL_BUILD_ID`); its modules must say the same in a release build.
const BUILD: u32 = parse(option_env!("QUILL_BUILD_ID"));

const fn parse(text: Option<&str>) -> u32 {
	match text {
		None => 0,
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

/// The picture module's entries, once it is loaded and accepted.
#[derive(Clone, Copy)]
struct Entries {
	open: PicOpenFn,
	rows: PicRowsFn,
	close: PicCloseFn,
}

enum Slot {
	/// Not asked for yet.
	Idle,
	/// Loaded and kept until the program ends (DOS-54). The module is held, never read: dropping it would unload the entries.
	Loaded(#[allow(dead_code)] Module, Entries),
	/// Asked for, and missing or refused: not tried again.
	Absent,
}

/// The row function of the picture being drawn, as a pointer the program keeps for the length of one decode.
type Emit = *mut (dyn FnMut(u32, &[u8]) + 'static);

struct State {
	slot: Slot,
	/// A picture was refused for want of the module and the person has not been told yet.
	unsaid: bool,
	/// The person has been told, so it is said once a session (CORE-93).
	told: bool,
	/// The row function of the picture being drawn.
	emit: Option<Emit>,
}

struct Holder(UnsafeCell<State>);

// SAFETY: the program has one thread, and nothing here runs from an interrupt handler.
unsafe impl Sync for Holder {}

static STATE: Holder = Holder(UnsafeCell::new(State {
	slot: Slot::Idle,
	unsaid: false,
	told: false,
	emit: None,
}));

fn state() -> &'static mut State {
	// SAFETY: see `Holder`.
	unsafe { &mut *STATE.0.get() }
}

/// Puts the module-backed decoder in place of the PNG decoder this program no longer has, and sends the loader's last log line to the file
/// `QUILL_LOG` names when it is set (and nowhere otherwise: DOS has no console in graphics).
pub fn install() {
	quill_picture::modular::install(decode);
	module::set_log_sink(log);
}

fn log(_line: &[u8]) {}

/// What the status line says once, after a picture was refused for want of its module (CORE-93), if it has not been said yet.
pub fn take_notice() -> Option<&'static str> {
	let state = state();
	if !state.unsaid {
		return None;
	}
	state.unsaid = false;
	state.told = true;
	Some(module::missing_message(KIND_PIC))
}

/// The entries of the picture module, loading it on the first call.
fn entries() -> Option<Entries> {
	let state = state();
	if let Slot::Idle = state.slot {
		let policy = if abi::is_dirty(BUILD) {
			Policy::Development
		} else {
			Policy::Release
		};
		state.slot = match module::load(&Options::new(KIND_PIC, BUILD, policy)) {
			Ok(module) => match module.pic().map(|t| (t.open, t.rows, t.close)) {
				Some((Some(open), Some(rows), Some(close))) => Slot::Loaded(module, Entries { open, rows, close }),
				_ => Slot::Absent,
			},
			Err(_) => Slot::Absent,
		};
	}
	match &state.slot {
		Slot::Loaded(_, entries) => Some(*entries),
		_ => {
			state.unsaid = !state.told;
			None
		}
	}
}

/// The dialog module, once it is loaded and accepted: held until the program ends (DOS-54), its table valid as long as it is.
enum DlgSlot {
	Idle,
	Loaded(Module),
	Absent,
}

struct DlgHolder(UnsafeCell<DlgSlot>);

// SAFETY: the program has one thread, and nothing here runs from an interrupt handler.
unsafe impl Sync for DlgHolder {}

static DLG: DlgHolder = DlgHolder(UnsafeCell::new(DlgSlot::Idle));

/// The dialog module's table, loading the module on the first call; `None` when it is missing, damaged or from another build.
pub fn dialog() -> Option<&'static DlgTableV1> {
	// SAFETY: see `DlgHolder`.
	let slot = unsafe { &mut *DLG.0.get() };
	if let DlgSlot::Idle = slot {
		let policy = if abi::is_dirty(BUILD) {
			Policy::Development
		} else {
			Policy::Release
		};
		*slot = match module::load(&Options::new(KIND_DLG, BUILD, policy)) {
			Ok(module) if module.dlg().is_some() => DlgSlot::Loaded(module),
			_ => DlgSlot::Absent,
		};
	}
	match slot {
		// SAFETY: the module is never dropped or moved out of the slot, so its table lives as long as the program.
		DlgSlot::Loaded(module) => module.dlg().map(|t| unsafe { &*(t as *const DlgTableV1) }),
		_ => None,
	}
}

fn image_error(status: Status) -> ImageError {
	match status {
		abi::QS_UNSUPPORTED => ImageError::Unsupported,
		abi::QS_TOO_LARGE => ImageError::TooLarge,
		_ => ImageError::BadFile,
	}
}

/// The module calls this with each row of the picture as it is made.
extern "C" fn row(index: u32, rgb: u32, len: u32) {
	if let Some(emit) = state().emit {
		// SAFETY: `emit` is the closure `decode` stored for the length of its `rows` call, and the module passes `len` readable bytes.
		unsafe { (*emit)(index, core::slice::from_raw_parts(rgb as usize as *const u8, len as usize)) };
	}
}

/// `quill_picture::modular::Hook`: the picture's bytes are read into memory (the module reads chunks of memory), the module decodes them
/// scaled to the shown size, and each row goes to `emit` as the module makes it.
fn decode(
	kind: u16,
	source: &mut dyn Source,
	_src_h: u32,
	out_w: usize,
	out_h: u32,
	_window: &mut [u8; WINDOW],
	emit: &mut dyn FnMut(u32, &[u8]),
) -> Result<(), ImageError> {
	if out_w > usize::from(u16::MAX) || out_h > u32::from(u16::MAX) {
		return Err(ImageError::TooLarge);
	}
	let entries = entries().ok_or(ImageError::Unsupported)?;
	let mut bytes: Vec<u8> = Vec::new();
	loop {
		bytes.try_reserve(4096).map_err(|_| ImageError::TooLarge)?;
		let at = bytes.len();
		bytes.resize(at + 4096, 0);
		let n = source.read(&mut bytes[at..]);
		bytes.truncate(at + n);
		if n == 0 {
			break;
		}
	}
	let chunk = Chunk {
		addr: bytes.as_ptr() as usize as u32,
		len: bytes.len() as u32,
	};
	let list = ChunkList {
		count: 1,
		pad: 0,
		chunks: &chunk as *const Chunk as usize as u32,
	};
	let mut open = PicOpen {
		kind,
		..PicOpen::default()
	};
	let mut call = PicRows {
		dst: row as *const () as usize as u32,
		stride: 0,
		shown_width: out_w as u16,
		rows: out_h as u16,
		done: 0,
		shown_height: out_h as u16,
		palette: 0,
	};
	// SAFETY: the entries are the module's, checked to lie inside it; every block passed is a live local or `bytes`, and the module keeps none
	// past `close`. `emit` lives until `rows` returns and is cleared before then.
	let status = unsafe {
		let opened = (entries.open)(
			0,
			kind,
			&list as *const ChunkList as usize as u32,
			&mut open as *mut PicOpen as usize as u32,
		);
		if opened != abi::QS_OK {
			opened
		} else {
			state().emit = Some(core::mem::transmute::<
				&mut dyn FnMut(u32, &[u8]),
				*mut (dyn FnMut(u32, &[u8]) + 'static),
			>(emit));
			let done = (entries.rows)(&mut call as *mut PicRows as usize as u32);
			state().emit = None;
			(entries.close)();
			done
		}
	};
	if status == abi::QS_OK {
		Ok(())
	} else {
		Err(image_error(status))
	}
}
