// The PDF module's calls and the program's side of them, run against each other on the host: the whole document through the module's
// structs is the file `quill-pdf` writes in the program, byte for byte, and every bad call answers a status.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::mem::size_of;

use quill_app::App;
use quill_host::script::MemFiles;
use quill_host::HostStore;
use quill_modabi::*;
use quill_modpdf::addr::to_flat;
use quill_modpdf::flat::{self, Session};
use quill_modpdf::host::{Ops, Remote};
use quill_pdfdoc::{export, export_with, Options, Std14Measure, Writer};

const DPI: u16 = 600;

/// The operations as the module's table gives them, with the session the DLL would hold in its own statics. `read_limit` caps how many
/// bytes one `read` gives, to run the loop that collects a file in pieces.
struct Direct {
	session: Session,
	read_limit: Option<u32>,
	calls: Vec<&'static str>,
}

impl Direct {
	fn new() -> Direct {
		Direct {
			session: Session::new(),
			read_limit: None,
			calls: Vec::new(),
		}
	}
}

impl Ops for Direct {
	fn open(&mut self, addr: usize) -> Status {
		self.calls.push("open");
		unsafe { flat::open(&mut self.session, addr) }
	}
	fn page(&mut self, addr: usize) -> Status {
		self.calls.push("page");
		unsafe { flat::page(&mut self.session, addr) }
	}
	fn text(&mut self, addr: usize) -> Status {
		unsafe { flat::text(&mut self.session, addr) }
	}
	fn rect(&mut self, addr: usize) -> Status {
		unsafe { flat::rect(&mut self.session, addr) }
	}
	fn image(&mut self, addr: usize) -> Status {
		self.calls.push("image");
		unsafe { flat::image(&mut self.session, addr) }
	}
	fn end_page(&mut self) -> Status {
		flat::end(&mut self.session)
	}
	fn finish(&mut self, addr: usize) -> Status {
		self.calls.push("finish");
		unsafe { flat::finish(&mut self.session, addr) }
	}
	fn read(&mut self, chunk: usize, written: usize) -> Status {
		self.calls.push("read");
		if let Some(limit) = self.read_limit {
			let mut capped = unsafe { *(chunk as *const Chunk) };
			capped.len = capped.len.min(limit);
			return unsafe {
				flat::read_file(&mut self.session, &capped as *const Chunk as usize, written)
			};
		}
		unsafe { flat::read_file(&mut self.session, chunk, written) }
	}
	fn close(&mut self) -> Status {
		self.calls.push("close");
		flat::close(&mut self.session)
	}
}

fn open_doc(path: &str) -> (App, HostStore) {
	let mut s = HostStore::new();
	let mut f = MemFiles::default();
	f.files.insert(
		"DOC".into(),
		std::fs::read(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap(),
	);
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	app.open(&mut s, &mut f, b"DOC").unwrap();
	(app, s)
}

fn options(dated: bool) -> Options<'static> {
	Options {
		title: b"Test \x93quoted\x94",
		created: dated.then_some(b"20260101000000"),
		..Options::default()
	}
}

fn through_the_module(
	path: &str,
	dated: bool,
	read_limit: Option<u32>,
) -> (Vec<u8>, Vec<u8>, Direct) {
	let (app, s) = open_doc(path);
	let mut measure = Std14Measure { dpi: DPI };
	let direct = export(&app, &s, &mut measure, &options(dated));
	let mut ops = Direct::new();
	ops.read_limit = read_limit;
	let mut remote = Remote::new(ops);
	let mut measure = Std14Measure { dpi: DPI };
	let modular = export_with(&app, &s, &mut measure, &options(dated), &mut remote)
		.expect("the module writes the file");
	assert_eq!(remote.status(), QS_OK);
	(direct, modular, remote.into_ops())
}

#[test]
fn the_letter_through_the_module_is_the_file_written_in_the_program() {
	let (direct, modular, ops) = through_the_module("tests/docs/letter.qld", true, None);
	assert_eq!(modular, direct);
	assert!(
		!ops.session.is_open(),
		"the session is closed after the file is read"
	);
}

#[test]
fn a_document_with_pages_and_a_picture_is_byte_equal() {
	for dated in [false, true] {
		let (direct, modular, ops) = through_the_module("tests/docs/print3.rtf", dated, None);
		assert_eq!(modular, direct, "dated: {dated}");
		assert!(
			ops.calls.contains(&"image"),
			"the picture reached the module as rows"
		);
	}
	let (direct, modular, _) = through_the_module("samples/demo-reactos.qld", false, None);
	assert_eq!(modular, direct);
}

#[test]
fn the_file_comes_back_in_pieces() {
	let (direct, modular, ops) = through_the_module("tests/docs/print3.rtf", true, Some(1000));
	assert_eq!(modular, direct);
	let reads = ops.calls.iter().filter(|c| **c == "read").count();
	assert!(
		reads >= direct.len() / 1000,
		"{reads} reads for {} bytes",
		direct.len()
	);
}

#[test]
fn the_font_count_is_the_writers() {
	assert_eq!(usize::from(PDF_FONT_COUNT), quill_pdf::FONT_COUNT);
}

// ---- bad calls ------------------------------------------------------------------------------------------------------------------

fn addr<T>(value: &T) -> usize {
	value as *const T as usize
}

fn addr_mut<T>(value: &mut T) -> usize {
	value as *mut T as usize
}

fn open_call(session: &mut Session) {
	let call = PdfOpen {
		size: size_of::<PdfOpen>() as u16,
		..PdfOpen::default()
	};
	assert_eq!(unsafe { flat::open(session, addr(&call)) }, QS_OK);
}

fn page_call(session: &mut Session) {
	let call = PdfPage {
		size: size_of::<PdfPage>() as u16,
		dpi: 72,
		width: 612,
		height: 792,
	};
	assert_eq!(unsafe { flat::page(session, addr(&call)) }, QS_OK);
}

#[test]
fn null_misaligned_and_short_structs_are_refused() {
	let mut session = Session::new();
	let call = PdfOpen {
		size: size_of::<PdfOpen>() as u16,
		..PdfOpen::default()
	};
	assert_eq!(unsafe { flat::open(&mut session, 0) }, QS_CORRUPT);
	// A struct whose own size is below the struct's is read no further.
	let short = [4u16, 0, 0, 0];
	assert_eq!(
		unsafe { flat::open(&mut session, short.as_ptr() as usize) },
		QS_CORRUPT
	);
	// Four bytes in is aligned for the struct only if the struct is: one byte in is not.
	let words = [0u32; 8];
	assert_eq!(
		unsafe { flat::open(&mut session, words.as_ptr() as usize + 1) },
		QS_CORRUPT
	);
	assert!(!session.is_open());
	assert_eq!(unsafe { flat::open(&mut session, addr(&call)) }, QS_OK);
	assert_eq!(unsafe { flat::open(&mut session, addr(&call)) }, QS_BUSY);
	assert_eq!(flat::close(&mut session), QS_OK);
	assert_eq!(
		flat::close(&mut session),
		QS_OK,
		"closing twice is harmless"
	);
	assert_eq!(unsafe { flat::open(&mut session, addr(&call)) }, QS_OK);
}

#[test]
fn drawing_before_a_document_or_a_page_is_refused() {
	let mut session = Session::new();
	let page = PdfPage {
		size: size_of::<PdfPage>() as u16,
		..PdfPage::default()
	};
	assert_eq!(unsafe { flat::page(&mut session, addr(&page)) }, QS_CORRUPT);
	open_call(&mut session);
	let rect = PdfRect {
		size: size_of::<PdfRect>() as u16,
		w: 1,
		h: 1,
		..PdfRect::default()
	};
	assert_eq!(
		unsafe { flat::rect(&mut session, addr(&rect)) },
		QS_CORRUPT,
		"no page yet"
	);
	page_call(&mut session);
	assert_eq!(unsafe { flat::rect(&mut session, addr(&rect)) }, QS_OK);
	let mut done = PdfFinish {
		size: size_of::<PdfFinish>() as u16,
		..PdfFinish::default()
	};
	assert_eq!(
		unsafe { flat::finish(&mut session, addr_mut(&mut done)) },
		QS_OK
	);
	assert!(done.len > 100);
	assert_eq!(
		unsafe { flat::finish(&mut session, addr_mut(&mut done)) },
		QS_CORRUPT,
		"the document is already finished"
	);
	assert_eq!(unsafe { flat::finish(&mut session, 0) }, QS_CORRUPT);
}

#[test]
fn a_bad_run_is_refused_without_a_panic() {
	let mut session = Session::new();
	open_call(&mut session);
	page_call(&mut session);
	let text = b"Hello";
	let advances = [10i32; 5];
	let good = PdfRun {
		size: size_of::<PdfRun>() as u16,
		font: 0,
		size_half: 24,
		pad: 0,
		colour: 0,
		x: 10,
		baseline: 100,
		text: Chunk {
			addr: to_flat(text.as_ptr()),
			len: 5,
		},
		advances: to_flat(advances.as_ptr().cast()),
	};
	assert_eq!(unsafe { flat::text(&mut session, addr(&good)) }, QS_OK);
	for broken in [
		PdfRun {
			font: PDF_FONT_COUNT,
			..good
		},
		PdfRun {
			font: u16::MAX,
			..good
		},
		PdfRun {
			advances: 0,
			..good
		},
		PdfRun {
			text: Chunk { addr: 0, len: 5 },
			..good
		},
		PdfRun {
			text: Chunk {
				addr: good.text.addr,
				len: u32::MAX,
			},
			..good
		},
	] {
		assert_eq!(
			unsafe { flat::text(&mut session, addr(&broken)) },
			QS_CORRUPT,
			"{broken:?}"
		);
	}
	// Extreme numbers are the writer's to clamp, not a panic.
	let wild = PdfRun {
		x: i32::MIN,
		baseline: i32::MAX,
		size_half: u16::MAX,
		..good
	};
	assert_eq!(unsafe { flat::text(&mut session, addr(&wild)) }, QS_OK);
	let rect = PdfRect {
		size: size_of::<PdfRect>() as u16,
		x: i32::MAX,
		y: i32::MIN,
		w: i32::MAX,
		h: i32::MAX,
		..PdfRect::default()
	};
	assert_eq!(unsafe { flat::rect(&mut session, addr(&rect)) }, QS_OK);
}

#[test]
fn a_picture_that_is_not_the_size_it_says_draws_nothing() {
	let mut session = Session::new();
	open_call(&mut session);
	page_call(&mut session);
	let pixels = [0x80u8; 2 * 2 * 3];
	let good = PdfImage {
		size: size_of::<PdfImage>() as u16,
		pad: 0,
		x: 0,
		y: 0,
		w: 20,
		h: 20,
		px_w: 2,
		px_h: 2,
		rgb: Chunk {
			addr: to_flat(pixels.as_ptr()),
			len: pixels.len() as u32,
		},
	};
	assert_eq!(unsafe { flat::image(&mut session, addr(&good)) }, QS_OK);
	let short = PdfImage {
		rgb: Chunk {
			len: 11,
			..good.rgb
		},
		..good
	};
	assert_eq!(
		unsafe { flat::image(&mut session, addr(&short)) },
		QS_CORRUPT
	);
	let huge = PdfImage {
		px_w: u32::MAX,
		px_h: u32::MAX,
		..good
	};
	assert_eq!(
		unsafe { flat::image(&mut session, addr(&huge)) },
		QS_CORRUPT
	);
	let none = PdfImage {
		rgb: Chunk { addr: 0, len: 12 },
		..good
	};
	assert_eq!(
		unsafe { flat::image(&mut session, addr(&none)) },
		QS_CORRUPT
	);
}

#[test]
fn read_gives_the_file_once_and_only_after_finish() {
	let mut session = Session::new();
	let mut buffer = [0u8; 16];
	let chunk = Chunk {
		addr: to_flat(buffer.as_mut_ptr()),
		len: 16,
	};
	let mut written = 0u32;
	assert_eq!(
		unsafe { flat::read_file(&mut session, addr(&chunk), addr_mut(&mut written)) },
		QS_CORRUPT,
		"no file yet"
	);
	open_call(&mut session);
	page_call(&mut session);
	let mut done = PdfFinish {
		size: size_of::<PdfFinish>() as u16,
		..PdfFinish::default()
	};
	assert_eq!(
		unsafe { flat::finish(&mut session, addr_mut(&mut done)) },
		QS_OK
	);
	assert_eq!(
		unsafe { flat::read_file(&mut session, 0, addr_mut(&mut written)) },
		QS_CORRUPT
	);
	assert_eq!(
		unsafe { flat::read_file(&mut session, addr(&chunk), 0) },
		QS_CORRUPT
	);
	assert_eq!(
		unsafe { flat::read_file(&mut session, addr(&chunk), addr_mut(&mut written)) },
		QS_MORE
	);
	assert_eq!((written, &buffer[..5]), (16, &b"%PDF-"[..]));
	let mut total = 16usize;
	loop {
		let status = unsafe { flat::read_file(&mut session, addr(&chunk), addr_mut(&mut written)) };
		total += written as usize;
		if status == QS_OK {
			break;
		}
		assert_eq!(status, QS_MORE);
	}
	assert_eq!(total, done.len as usize);
	assert_eq!(
		unsafe { flat::read_file(&mut session, addr(&chunk), addr_mut(&mut written)) },
		QS_OK
	);
	assert_eq!(written, 0, "past the end it gives nothing");
	flat::close(&mut session);
	assert_eq!(
		unsafe { flat::read_file(&mut session, addr(&chunk), addr_mut(&mut written)) },
		QS_CORRUPT
	);
}

/// A module that answers every call with one status, to see what the program's side does with a failure.
struct Failing(Status, usize);

impl Ops for Failing {
	fn open(&mut self, _: usize) -> Status {
		self.1 += 1;
		self.0
	}
	fn page(&mut self, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn text(&mut self, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn rect(&mut self, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn image(&mut self, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn end_page(&mut self) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn finish(&mut self, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn read(&mut self, _: usize, _: usize) -> Status {
		self.1 += 1;
		QS_OK
	}
	fn close(&mut self) -> Status {
		QS_OK
	}
}

#[test]
fn a_module_that_refuses_the_document_is_called_no_more() {
	let (app, s) = open_doc("tests/docs/letter.qld");
	let mut measure = Std14Measure { dpi: DPI };
	let mut remote = Remote::new(Failing(QS_BUSY, 0));
	assert!(export_with(&app, &s, &mut measure, &options(false), &mut remote).is_none());
	assert_eq!(remote.status(), QS_BUSY);
	assert_eq!(remote.into_ops().1, 1, "only the open reached the module");
}

/// A module whose file is 10 bytes long but whose `read` always answers MORE and gives nothing.
struct Stalling;

impl Ops for Stalling {
	fn open(&mut self, _: usize) -> Status {
		QS_OK
	}
	fn page(&mut self, _: usize) -> Status {
		QS_OK
	}
	fn text(&mut self, _: usize) -> Status {
		QS_OK
	}
	fn rect(&mut self, _: usize) -> Status {
		QS_OK
	}
	fn image(&mut self, _: usize) -> Status {
		QS_OK
	}
	fn end_page(&mut self) -> Status {
		QS_OK
	}
	fn finish(&mut self, at: usize) -> Status {
		unsafe { (*(at as *mut PdfFinish)).len = 10 };
		QS_OK
	}
	fn read(&mut self, _: usize, written: usize) -> Status {
		unsafe { *(written as *mut u32) = 0 };
		QS_MORE
	}
	fn close(&mut self) -> Status {
		QS_OK
	}
}

#[test]
fn a_module_that_gives_no_bytes_ends_the_read_loop() {
	let (app, s) = open_doc("tests/docs/letter.qld");
	let mut measure = Std14Measure { dpi: DPI };
	let mut remote = Remote::new(Stalling);
	assert!(export_with(&app, &s, &mut measure, &options(false), &mut remote).is_none());
	assert_eq!(remote.status(), QS_CORRUPT);
}

#[test]
fn a_direct_writer_is_still_a_writer() {
	// The program's side is generic: a `Remote` over the module is interchangeable with `Static`.
	fn takes<W: Writer>(_: &W) {}
	takes(&Remote::new(Direct::new()));
}
