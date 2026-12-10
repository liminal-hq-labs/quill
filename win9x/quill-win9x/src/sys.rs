// The Win32 calls Quill makes: ANSI entry points only, imported by name from the DLLs (raw-dylib), nothing newer than Windows 95.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use core::ffi::c_void;

/// A Win32 handle.
pub type Handle = *mut c_void;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_TIMER: u32 = 0x0113;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const CS_OWNDC: u32 = 0x0020;
pub const IDC_ARROW: usize = 32512;
pub const OEM_FIXED_FONT: i32 = 10;
pub const ETO_OPAQUE: u32 = 2;
pub const TA_BASELINE: u32 = 24;
pub const TRANSPARENT: i32 = 1;
pub const OPAQUE: i32 = 2;
pub const FW_NORMAL: i32 = 400;
pub const FW_BOLD: i32 = 700;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const WS_MAXIMIZE: u32 = 0x0100_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_SYSCOLORCHANGE: u32 = 0x0015;
pub const WM_HSCROLL: u32 = 0x0114;
pub const SIZE_MINIMIZED: usize = 1;
pub const SB_HORZ: i32 = 0;
pub const SB_VERT: i32 = 1;
pub const SB_LINEUP: usize = 0;
pub const SB_LINEDOWN: usize = 1;
pub const SB_PAGEUP: usize = 2;
pub const SB_PAGEDOWN: usize = 3;
pub const SB_TOP: usize = 6;
pub const SB_BOTTOM: usize = 7;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const VK_MENU: i32 = 0x12;
pub const MF_BYPOSITION: u32 = 0x400;
pub const MF_BYCOMMAND: u32 = 0;
pub const IDC_IBEAM: usize = 32513;
pub const IDC_SIZENWSE: usize = 32642;
pub const IDC_SIZENESW: usize = 32643;
pub const IDC_SIZEWE: usize = 32644;
pub const IDC_SIZENS: usize = 32645;
pub const SB_LINELEFT: usize = 0;
pub const SB_LINERIGHT: usize = 1;
pub const SB_PAGELEFT: usize = 2;
pub const SB_PAGERIGHT: usize = 3;
pub const SB_THUMBPOSITION: usize = 4;
pub const SB_THUMBTRACK: usize = 5;
pub const SB_LEFT: usize = 6;
pub const SB_RIGHT: usize = 7;
pub const SIF_ALL: u32 = 0x17;
pub const SPI_GETWORKAREA: u32 = 48;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const MF_STRING: u32 = 0;
pub const MF_CHECKED: u32 = 0x8;
pub const MF_POPUP: u32 = 0x10;
pub const MF_SEPARATOR: u32 = 0x800;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
pub const FILE_SHARE_READ: u32 = 1;
pub const CREATE_ALWAYS: u32 = 2;
pub const OPEN_EXISTING: u32 = 3;
pub const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;

#[repr(C)]
pub struct WndClassA {
	pub style: u32,
	pub wnd_proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
	pub cls_extra: i32,
	pub wnd_extra: i32,
	pub instance: Handle,
	pub icon: Handle,
	pub cursor: Handle,
	pub background: Handle,
	pub menu_name: *const u8,
	pub class_name: *const u8,
}

#[repr(C)]
pub struct Point {
	pub x: i32,
	pub y: i32,
}

#[repr(C)]
pub struct Msg {
	pub hwnd: Handle,
	pub message: u32,
	pub wparam: usize,
	pub lparam: isize,
	pub time: u32,
	pub pt: Point,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Rect {
	pub left: i32,
	pub top: i32,
	pub right: i32,
	pub bottom: i32,
}

/// The `DRAWITEMSTRUCT` of `WM_DRAWITEM`: what an owner-drawn pane or control asks its parent to paint.
#[repr(C)]
pub struct DrawItem {
	pub control_type: u32,
	pub control_id: u32,
	pub item_id: u32,
	pub action: u32,
	pub state: u32,
	pub window: Handle,
	pub dc: Handle,
	pub rect: Rect,
	pub data: usize,
}

/// `GetSysColor` indexes of the button text, shadow and highlight.
pub const COLOR_BTNSHADOW: i32 = 16;
pub const COLOR_BTNTEXT: i32 = 18;
pub const COLOR_BTNHIGHLIGHT: i32 = 20;

/// What `SetScrollInfo` is told about a scroll bar.
#[repr(C)]
pub struct ScrollInfo {
	pub size: u32,
	pub mask: u32,
	pub min: i32,
	pub max: i32,
	pub page: u32,
	pub pos: i32,
	pub track_pos: i32,
}

#[repr(C)]
pub struct PaintStruct {
	pub hdc: Handle,
	pub erase: i32,
	pub paint: Rect,
	pub restore: i32,
	pub inc_update: i32,
	pub reserved: [u8; 32],
}

#[repr(C)]
pub struct TextMetricA {
	pub height: i32,
	pub ascent: i32,
	pub descent: i32,
	pub internal_leading: i32,
	pub external_leading: i32,
	pub ave_char_width: i32,
	pub max_char_width: i32,
	pub weight: i32,
	pub overhang: i32,
	pub digitized_aspect_x: i32,
	pub digitized_aspect_y: i32,
	pub first_char: u8,
	pub last_char: u8,
	pub default_char: u8,
	pub break_char: u8,
	pub italic: u8,
	pub underlined: u8,
	pub struck_out: u8,
	pub pitch_and_family: u8,
	pub char_set: u8,
}

/// Declares imports from one DLL. The product build re-exports them as they are; the `bench` build puts a counting function of the same
/// name in front of each, so that every call from the paint and key paths is counted (see `bench.rs`).
macro_rules! counted {
	($m:ident, $dll:literal, { $( $(#[$meta:meta])* fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? $(=> $hook:block)?; )* }) => {
		#[allow(unused_imports, dead_code)]
		pub(crate) mod $m {
			use super::*;
			#[link(name = $dll, kind = "raw-dylib", import_name_type = "undecorated")]
			extern "system" {
				$( $(#[$meta])* pub fn $name($($arg: $ty),*) $(-> $ret)?; )*
			}
		}
		#[cfg(not(feature = "bench"))]
		#[allow(unused_imports)]
		pub use $m::{$($name),*};
		$(
			#[cfg(feature = "bench")]
			$(#[$meta])*
			#[allow(non_snake_case)]
			pub unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
				static mut ID: u16 = 0;
				crate::bench::hit(&raw mut ID, stringify!($name));
				$( $hook; )?
				$m::$name($($arg),*)
			}
		)*
	};
}

#[link(name = "kernel32", kind = "raw-dylib", import_name_type = "undecorated")]
extern "system" {
	pub fn ExitProcess(code: u32) -> !;
	pub fn GetModuleHandleA(name: *const u8) -> Handle;
	pub fn GetModuleFileNameA(module: Handle, name: *mut u8, size: u32) -> u32;
	pub fn GetCommandLineA() -> *const u8;
	pub fn GetEnvironmentVariableA(name: *const u8, buf: *mut u8, size: u32) -> u32;
	pub fn GetProcessHeap() -> Handle;
	pub fn GlobalMemoryStatus(status: *mut MemoryStatus);
	pub fn GetVersionExA(info: *mut OsVersionInfo) -> i32;
	pub fn GetProcAddress(module: Handle, name: *const u8) -> *const u8;
	pub fn HeapAlloc(heap: Handle, flags: u32, bytes: usize) -> *mut u8;
	pub fn HeapFree(heap: Handle, flags: u32, p: *mut u8) -> i32;
	pub fn CreateFileA(
		name: *const u8,
		access: u32,
		share: u32,
		security: *const c_void,
		disposition: u32,
		flags: u32,
		template: Handle,
	) -> Handle;
	pub fn ReadFile(file: Handle, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
	pub fn WriteFile(file: Handle, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
	pub fn CloseHandle(h: Handle) -> i32;
	pub fn FlushFileBuffers(file: Handle) -> i32;
	pub fn DeleteFileA(name: *const u8) -> i32;
	pub fn CreateDirectoryA(path: *const u8, security: *const c_void) -> i32;
	pub fn MoveFileA(from: *const u8, to: *const u8) -> i32;
	pub fn GetFileSize(file: Handle, high: *mut u32) -> u32;
	pub fn GetTickCount() -> u32;
	pub fn GetPrivateProfileStringA(
		section: *const u8,
		key: *const u8,
		default: *const u8,
		out: *mut u8,
		size: u32,
		file: *const u8,
	) -> u32;
	pub fn WritePrivateProfileStringA(section: *const u8, key: *const u8, value: *const u8, file: *const u8) -> i32;
	pub fn GetWindowsDirectoryA(buf: *mut u8, size: u32) -> u32;
	pub fn SetFilePointer(file: Handle, distance: i32, high: *mut i32, method: u32) -> u32;
}

#[link(name = "user32", kind = "raw-dylib", import_name_type = "undecorated")]
extern "system" {
	/// Greys (or enables) the menu item `id`, as `MF_BYCOMMAND | MF_GRAYED` or `MF_ENABLED` says.
	pub fn EnableMenuItem(menu: Handle, id: u32, flags: u32) -> i32;
}

#[link(name = "user32", kind = "raw-dylib", import_name_type = "undecorated")]
extern "system" {
	pub fn DialogBoxParamA(
		instance: Handle,
		template: *const u8,
		owner: Handle,
		proc_: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
		lparam: isize,
	) -> isize;
	pub fn EndDialog(dlg: Handle, result: isize) -> i32;
	pub fn GetDlgItem(dlg: Handle, id: i32) -> Handle;
	pub fn SetDlgItemTextA(dlg: Handle, id: i32, text: *const u8) -> i32;
	pub fn GetDlgItemTextA(dlg: Handle, id: i32, text: *mut u8, max: i32) -> u32;
	pub fn SendDlgItemMessageA(dlg: Handle, id: i32, msg: u32, wparam: usize, lparam: isize) -> isize;
	pub fn CheckDlgButton(dlg: Handle, id: i32, state: u32) -> i32;
	pub fn IsDlgButtonChecked(dlg: Handle, id: i32) -> u32;
	pub fn CheckRadioButton(dlg: Handle, first: i32, last: i32, check: i32) -> i32;
	pub fn MessageBoxA(hwnd: Handle, text: *const u8, caption: *const u8, flags: u32) -> i32;
	pub fn WinHelpA(hwnd: Handle, file: *const u8, command: u32, data: usize) -> i32;
	pub fn TrackPopupMenu(menu: Handle, flags: u32, x: i32, y: i32, reserved: i32, hwnd: Handle, rect: *const Rect) -> i32;
	pub fn DestroyMenu(menu: Handle) -> i32;
	pub fn SetCapture(hwnd: Handle) -> Handle;
	pub fn ReleaseCapture() -> i32;
	pub fn RegisterClassA(class: *const WndClassA) -> u16;
	pub fn CreateWindowExA(
		ex_style: u32,
		class_name: *const u8,
		title: *const u8,
		style: u32,
		x: i32,
		y: i32,
		width: i32,
		height: i32,
		parent: Handle,
		menu: Handle,
		instance: Handle,
		param: *const c_void,
	) -> Handle;
	pub fn DefWindowProcA(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
	pub fn GetMessageA(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
	pub fn TranslateMessage(msg: *const Msg) -> i32;
	pub fn DispatchMessageA(msg: *const Msg) -> isize;
	pub fn PostQuitMessage(code: i32);
	pub fn LoadCursorA(instance: Handle, name: *const u8) -> Handle;
	pub fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
	pub fn DestroyWindow(hwnd: Handle) -> i32;
	pub fn LoadMenuA(instance: Handle, name: *const u8) -> Handle;
	pub fn LoadIconA(instance: Handle, name: *const u8) -> Handle;
	pub fn CreateMenu() -> Handle;
	pub fn CreatePopupMenu() -> Handle;
	pub fn AppendMenuA(menu: Handle, flags: u32, id: usize, item: *const u8) -> i32;
	pub fn SystemParametersInfoA(action: u32, param: u32, data: *mut c_void, update: u32) -> i32;
	pub fn GetParent(hwnd: Handle) -> Handle;
	pub fn RegisterWindowMessageA(name: *const u8) -> u32;
	pub fn InsertMenuA(menu: Handle, pos: u32, flags: u32, id: usize, item: *const u8) -> i32;
	pub fn DeleteMenu(menu: Handle, pos: u32, flags: u32) -> i32;
	pub fn GetDoubleClickTime() -> u32;
	pub fn SetWindowLongA(hwnd: Handle, index: i32, value: isize) -> isize;
	pub fn CallWindowProcA(previous: isize, hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
}

// The clock calls of the paint path.
counted! {
	raw_kernel, "kernel32", {
		fn GetDateFormatA(locale: u32, flags: u32, time: *const u8, format: *const u8, out: *mut u8, size: i32) -> i32;
		fn GetTimeFormatA(locale: u32, flags: u32, time: *const u8, format: *const u8, out: *mut u8, size: i32) -> i32;
	}
}

// The USER calls of the paint and key paths.
counted! {
	raw_user, "user32", {
		fn GetWindowRect(hwnd: Handle, r: *mut Rect) -> i32;
		fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
		fn SendMessageA(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
		fn MoveWindow(hwnd: Handle, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
		fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
		fn SetFocus(hwnd: Handle) -> Handle;
		fn ClientToScreen(hwnd: Handle, p: *mut Point) -> i32;
		fn CheckMenuItem(menu: Handle, id: u32, flags: u32) -> i32;
		fn GetMenu(hwnd: Handle) -> Handle;
		fn BeginPaint(hwnd: Handle, ps: *mut PaintStruct) -> Handle;
		fn EndPaint(hwnd: Handle, ps: *const PaintStruct) -> i32;
		fn InvalidateRect(hwnd: Handle, rect: *const Rect, erase: i32) -> i32;
		fn GetKeyState(vk: i32) -> i16;
		fn SetTimer(hwnd: Handle, id: usize, ms: u32, proc_: *const c_void) -> usize;
		fn GetDC(hwnd: Handle) -> Handle;
		fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
		fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32 => { crate::bench::fill_rect(rect) };
		fn SetWindowTextA(hwnd: Handle, text: *const u8) -> i32;
		fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
		fn GetSystemMetrics(index: i32) -> i32;
		fn GetSysColor(index: i32) -> u32;
		fn SetScrollInfo(hwnd: Handle, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
		fn GetCursorPos(p: *mut Point) -> i32;
		fn KillTimer(hwnd: Handle, id: usize) -> i32;
		fn GetCaretBlinkTime() -> u32;
		fn GetSubMenu(menu: Handle, pos: i32) -> Handle;
		fn GetMenuItemCount(menu: Handle) -> i32;
		fn UpdateWindow(hwnd: Handle) -> i32;
		fn SetCursor(cursor: Handle) -> Handle;
		fn EnableWindow(hwnd: Handle, enable: i32) -> i32;
	}
}

#[link(name = "comctl32", kind = "raw-dylib", import_name_type = "undecorated")]
extern "system" {
	/// Registers the common controls' window classes; comctl32 4.00, the version Windows 95 shipped, has it.
	pub fn InitCommonControls();
}

/// What `GetVersionExA` and `RtlGetVersion` fill in (`OSVERSIONINFOA`; `RtlGetVersion`'s wide record has the same first five fields).
///
/// The record is the size of the wide one (276 bytes), because `RtlGetVersion` writes and clears the whole of its 128-wide-character
/// CSD string when it is told that size, and ReactOS does; a smaller buffer is a stack overrun. `GetVersionExA` is told 148.
#[repr(C)]
pub struct OsVersionInfo {
	pub size: u32,
	pub major: u32,
	pub minor: u32,
	pub build: u32,
	pub platform: u32,
	pub csd: [u8; 256],
}

/// What `GlobalMemoryStatusEx` fills in (Windows 98 and NT 4.0 SP3 and later; it is looked up at run time).
#[repr(C)]
pub struct MemoryStatusEx {
	pub length: u32,
	pub load: u32,
	pub total_phys: u64,
	pub avail_phys: u64,
	pub total_page: u64,
	pub avail_page: u64,
	pub total_virtual: u64,
	pub avail_virtual: u64,
	pub avail_extended: u64,
}

/// What `GlobalMemoryStatus` fills in.
#[repr(C)]
pub struct MemoryStatus {
	pub length: u32,
	pub load: u32,
	pub total_phys: u32,
	pub avail_phys: u32,
	pub total_page: u32,
	pub avail_page: u32,
	pub total_virtual: u32,
	pub avail_virtual: u32,
}

/// What `StartDoc` is told about a print job.
#[repr(C)]
pub struct DocInfoA {
	pub size: i32,
	pub doc_name: *const u8,
	pub output: *const u8,
	pub datatype: *const u8,
	pub kind: u32,
}

/// The header of a device-independent bitmap.
#[repr(C)]
pub struct BitmapInfoHeader {
	pub size: u32,
	pub width: i32,
	pub height: i32,
	pub planes: u16,
	pub bit_count: u16,
	pub compression: u32,
	pub size_image: u32,
	pub x_pels: i32,
	pub y_pels: i32,
	pub clr_used: u32,
	pub clr_important: u32,
}

// The GDI calls.
counted! {
	raw_gdi, "gdi32", {
		fn IntersectClipRect(dc: Handle, left: i32, top: i32, right: i32, bottom: i32) -> i32;
		fn Polygon(dc: Handle, points: *const Point, count: i32) -> i32;
		fn EnumFontFamiliesA(
			dc: Handle,
			face: *const u8,
			proc_: unsafe extern "system" fn(*const u8, *const u8, u32, isize) -> i32,
			lparam: isize,
		) -> i32;
		fn CreateCompatibleDC(dc: Handle) -> Handle;
		fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
		fn BitBlt(dest: Handle, x: i32, y: i32, w: i32, h: i32, src: Handle, sx: i32, sy: i32, rop: u32) -> i32 => { crate::bench::blit(dest, w, h) };
		fn SaveDC(dc: Handle) -> i32;
		fn RestoreDC(dc: Handle, saved: i32) -> i32;
		fn SetMapMode(dc: Handle, mode: i32) -> i32;
		fn SetWindowExtEx(dc: Handle, x: i32, y: i32, old: *mut Point) -> i32;
		fn SetViewportExtEx(dc: Handle, x: i32, y: i32, old: *mut Point) -> i32;
		fn SetViewportOrgEx(dc: Handle, x: i32, y: i32, old: *mut Point) -> i32;
		fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
		fn DeleteDC(dc: Handle) -> i32;
		fn StartDocA(dc: Handle, info: *const DocInfoA) -> i32;
		fn EndDoc(dc: Handle) -> i32;
		fn AbortDoc(dc: Handle) -> i32;
		fn StartPage(dc: Handle) -> i32;
		fn EndPage(dc: Handle) -> i32;
		#[allow(clippy::too_many_arguments)]
		fn StretchDIBits(
			dc: Handle,
			x: i32,
			y: i32,
			w: i32,
			h: i32,
			src_x: i32,
			src_y: i32,
			src_w: i32,
			src_h: i32,
			bits: *const u8,
			info: *const BitmapInfoHeader,
			usage: u32,
			rop: u32,
		) -> i32 => { crate::bench::blit(dc, w, h) };
		#[allow(clippy::too_many_arguments)]
		fn SetDIBitsToDevice(
			dc: Handle,
			x: i32,
			y: i32,
			w: u32,
			h: u32,
			src_x: i32,
			src_y: i32,
			start_scan: u32,
			lines: u32,
			bits: *const u8,
			info: *const BitmapInfoHeader,
			usage: u32,
		) -> i32 => { crate::bench::blit(dc, w as i32, h as i32) };
		fn CreateFontA(
			height: i32,
			width: i32,
			escapement: i32,
			orientation: i32,
			weight: i32,
			italic: u32,
			underline: u32,
			strike: u32,
			charset: u32,
			out_precision: u32,
			clip_precision: u32,
			quality: u32,
			pitch_family: u32,
			face: *const u8,
		) -> Handle;
		fn DeleteObject(obj: Handle) -> i32;
		fn GetCharWidthA(dc: Handle, first: u32, last: u32, out: *mut i32) -> i32;
		fn SetTextAlign(dc: Handle, mode: u32) -> u32;
		fn SetBkMode(dc: Handle, mode: i32) -> i32;
		fn CreateSolidBrush(colour: u32) -> Handle;
		fn TextOutA(dc: Handle, x: i32, y: i32, text: *const u8, len: i32) -> i32 => { crate::bench::text(len as u32) };
		fn MoveToEx(dc: Handle, x: i32, y: i32, old: *mut Point) -> i32;
		fn LineTo(dc: Handle, x: i32, y: i32) -> i32;
		fn CreatePen(style: i32, width: i32, colour: u32) -> Handle;
		fn GetStockObject(index: i32) -> Handle;
		fn SelectObject(dc: Handle, obj: Handle) -> Handle;
		fn SetTextColor(dc: Handle, colour: u32) -> u32;
		fn SetBkColor(dc: Handle, colour: u32) -> u32;
		fn ExtTextOutA(
			dc: Handle,
			x: i32,
			y: i32,
			options: u32,
			rect: *const Rect,
			text: *const u8,
			len: u32,
			dx: *const i32,
		) -> i32 => { crate::bench::text(len) };
		fn GetTextMetricsA(dc: Handle, tm: *mut TextMetricA) -> i32;
	}
}
