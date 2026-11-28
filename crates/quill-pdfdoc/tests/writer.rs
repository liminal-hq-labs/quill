// The Writer seam (ARCH-42): `Static` gives the golden bytes, a recording writer sees the same calls in the same order, and a writer that
// fails makes the export fail without touching `export`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::App;
use quill_host::script::MemFiles;
use quill_host::HostStore;
use quill_pdfdoc::{
	export, export_with, Info, Options, Picture, Rgb, Run, Static, Std14Measure, Writer,
};

const DPI: u16 = 600;

fn open(path: &str) -> (App, HostStore) {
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

fn options() -> Options<'static> {
	Options {
		title: b"Test",
		created: Some(b"20260101000000"),
		..Options::default()
	}
}

/// What was asked of the writer, in order: one letter for each call.
struct Recording {
	inner: Static,
	calls: String,
	pictures: usize,
}

impl Writer for Recording {
	fn begin(&mut self, info: &Info<'_>) -> bool {
		self.calls.push('B');
		self.inner.begin(info)
	}
	fn begin_page(&mut self, width: i32, height: i32, dpi: u16) {
		self.calls.push('P');
		self.inner.begin_page(width, height, dpi);
	}
	fn text(&mut self, run: &Run<'_>) {
		self.calls.push('T');
		self.inner.text(run);
	}
	fn rect(&mut self, colour: Rgb, x: i32, y: i32, w: i32, h: i32) {
		self.calls.push('R');
		self.inner.rect(colour, x, y, w, h);
	}
	fn image(&mut self, pic: &Picture<'_>) -> bool {
		self.calls.push('I');
		self.pictures += 1;
		self.inner.image(pic)
	}
	fn end_page(&mut self) {
		self.calls.push('E');
		self.inner.end_page();
	}
	fn finish(&mut self) -> Option<Vec<u8>> {
		self.calls.push('F');
		self.inner.finish()
	}
}

fn recording() -> Recording {
	Recording {
		inner: Static::new(),
		calls: String::new(),
		pictures: 0,
	}
}

#[test]
fn static_through_a_writer_is_the_golden_letter() {
	let (app, s) = open("tests/docs/letter.qld");
	let golden = std::fs::read(format!(
		"{}/tests/golden/letter.pdf",
		env!("CARGO_MANIFEST_DIR")
	))
	.unwrap();
	let mut measure = Std14Measure { dpi: DPI };
	assert_eq!(export(&app, &s, &mut measure, &options()), golden);
	let mut measure = Std14Measure { dpi: DPI };
	let through = export_with(&app, &s, &mut measure, &options(), &mut Static::new()).unwrap();
	assert_eq!(through, golden);
	// The letter has underlined and struck text, so rules are drawn as rectangles.
	let mut measure = Std14Measure { dpi: DPI };
	let mut rec = recording();
	export_with(&app, &s, &mut measure, &options(), &mut rec).unwrap();
	assert!(rec.calls.contains('R') && rec.calls.contains('T'));
}

#[test]
fn the_recording_writer_sees_a_begin_pages_and_a_finish_in_order() {
	let (app, s) = open("tests/docs/print3.rtf");
	let mut measure = Std14Measure { dpi: DPI };
	let mut rec = recording();
	let bytes = export_with(&app, &s, &mut measure, &options(), &mut rec).unwrap();
	let mut measure = Std14Measure { dpi: DPI };
	assert_eq!(bytes, export(&app, &s, &mut measure, &options()));

	assert!(
		rec.calls.starts_with('B') && rec.calls.ends_with("EF"),
		"{}",
		rec.calls
	);
	assert_eq!(rec.calls.matches('B').count(), 1);
	assert_eq!(rec.calls.matches('F').count(), 1);
	assert_eq!(rec.calls.matches('P').count(), 3, "three pages");
	assert_eq!(rec.calls.matches('E').count(), 3);
	// Each page starts with its begin, ends with its end, and draws only in between.
	let mut open_page = false;
	for call in rec.calls.chars() {
		match call {
			'P' => {
				assert!(!open_page);
				open_page = true;
			}
			'E' => {
				assert!(open_page);
				open_page = false;
			}
			'T' | 'R' | 'I' => assert!(open_page, "{call} outside a page"),
			_ => assert!(!open_page, "{call} inside a page"),
		}
	}
	assert!(rec.calls.contains('T'));
	assert_eq!(rec.pictures, 1, "print3.rtf has one picture");
}

struct Failing;

impl Writer for Failing {
	fn begin(&mut self, _: &Info<'_>) -> bool {
		true
	}
	fn begin_page(&mut self, _: i32, _: i32, _: u16) {}
	fn text(&mut self, _: &Run<'_>) {}
	fn rect(&mut self, _: Rgb, _: i32, _: i32, _: i32, _: i32) {}
	fn image(&mut self, _: &Picture<'_>) -> bool {
		false
	}
	fn end_page(&mut self) {}
	fn finish(&mut self) -> Option<Vec<u8>> {
		None
	}
}

struct Refusing;

impl Writer for Refusing {
	fn begin(&mut self, _: &Info<'_>) -> bool {
		false
	}
	fn begin_page(&mut self, _: i32, _: i32, _: u16) {
		panic!("a refused document gets no pages");
	}
	fn text(&mut self, _: &Run<'_>) {}
	fn rect(&mut self, _: Rgb, _: i32, _: i32, _: i32, _: i32) {}
	fn image(&mut self, _: &Picture<'_>) -> bool {
		false
	}
	fn end_page(&mut self) {}
	fn finish(&mut self) -> Option<Vec<u8>> {
		None
	}
}

#[test]
fn a_writer_that_fails_makes_the_export_fail() {
	let (app, s) = open("tests/docs/letter.qld");
	let mut measure = Std14Measure { dpi: DPI };
	assert!(export_with(&app, &s, &mut measure, &options(), &mut Failing).is_none());
	assert!(export_with(&app, &s, &mut measure, &options(), &mut Refusing).is_none());
}
