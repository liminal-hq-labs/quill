// The decoder seam: the program's own decoder and the installed one give the same rows, an absent decoder refuses a PNG and shows nothing,
// and plain BMP never asks the seam.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_core::doc::Doc;
use quill_formats::io::Source;
use quill_heap::HeapStore;
use quill_image::ImageError;
use quill_picture::modular::{install, Decoders, Installed, Missing, Static};
use quill_picture::{render, render_with, WINDOW};

fn picture_doc(s: &mut HeapStore, kind: u8, w: u16, h: u16, bytes: &[u8]) -> Doc {
	let mut doc = Doc::new();
	doc.init(s).unwrap();
	let mut at = 0;
	doc.add_picture(s, kind, w, h, 9000, |out| {
		let n = out.len().min(bytes.len() - at);
		out[..n].copy_from_slice(&bytes[at..at + n]);
		at += n;
		n
	})
	.unwrap();
	doc
}

/// A 2 by 2 24-bit bitmap.
fn bmp() -> Vec<u8> {
	let mut out = b"BM".to_vec();
	let pixels = [
		[0u8, 0, 255, 0, 255, 0, 0, 0],
		[255, 0, 0, 255, 255, 255, 0, 0],
	];
	out.extend_from_slice(&(54u32 + 16).to_le_bytes());
	out.extend_from_slice(&[0; 4]);
	out.extend_from_slice(&54u32.to_le_bytes());
	out.extend_from_slice(&40u32.to_le_bytes());
	out.extend_from_slice(&2i32.to_le_bytes());
	out.extend_from_slice(&2i32.to_le_bytes());
	out.extend_from_slice(&1u16.to_le_bytes());
	out.extend_from_slice(&24u16.to_le_bytes());
	out.extend_from_slice(&[0; 24]);
	for row in pixels {
		out.extend_from_slice(&row);
	}
	out
}

type Drawn = (Result<(), ImageError>, Vec<(u32, Vec<u8>)>);

fn rows(decoders: &mut dyn Decoders, doc: &Doc, s: &HeapStore) -> Drawn {
	let mut window = Box::new([0u8; WINDOW]);
	let mut got = Vec::new();
	let result = render_with(decoders, doc, s, 0, 40, 30, &mut window, |row, rgb| {
		got.push((row, rgb.to_vec()));
	});
	(result, got)
}

fn png_bytes() -> Vec<u8> {
	std::fs::read(concat!(
		env!("CARGO_MANIFEST_DIR"),
		"/../../tests/docs/pic.png"
	))
	.unwrap()
}

fn passthrough(
	kind: u16,
	source: &mut dyn Source,
	src_h: u32,
	out_w: usize,
	out_h: u32,
	window: &mut [u8; WINDOW],
	emit: &mut dyn FnMut(u32, &[u8]),
) -> Result<(), ImageError> {
	Static.decode(kind, source, src_h, out_w, out_h, window, emit)
}

#[test]
fn the_program_s_decoder_and_the_installed_one_draw_the_same_rows() {
	let mut s = HeapStore::new();
	let doc = picture_doc(&mut s, 1, 64, 48, &png_bytes());
	let mut window = Box::new([0u8; WINDOW]);
	let mut direct = Vec::new();
	render(&doc, &s, 0, 40, 30, &mut window, |row, rgb| {
		direct.push((row, rgb.to_vec()))
	})
	.unwrap();
	assert_eq!(direct.len(), 30);
	let (result, through_static) = rows(&mut Static, &doc, &s);
	assert_eq!(result, Ok(()));
	assert_eq!(through_static, direct);
	// Before anything is installed, `Installed` refuses; once something is, it is the one asked.
	let (result, got) = rows(&mut Installed, &doc, &s);
	assert_eq!((result, got.len()), (Err(ImageError::Unsupported), 0));
	install(passthrough);
	let (result, through_hook) = rows(&mut Installed, &doc, &s);
	assert_eq!(result, Ok(()));
	assert_eq!(through_hook, direct);
}

#[test]
fn an_absent_decoder_refuses_a_png_and_draws_no_row() {
	let mut s = HeapStore::new();
	let doc = picture_doc(&mut s, 1, 64, 48, &png_bytes());
	let mut missing = Missing::default();
	let (result, got) = rows(&mut missing, &doc, &s);
	assert_eq!(
		(result, got.len(), missing.asked),
		(Err(ImageError::Unsupported), 0, 1)
	);
}

#[test]
fn plain_bmp_never_asks_the_seam() {
	let mut s = HeapStore::new();
	let doc = picture_doc(&mut s, 0, 2, 2, &bmp());
	let mut missing = Missing::default();
	let mut window = Box::new([0u8; WINDOW]);
	let mut count = 0;
	render_with(&mut missing, &doc, &s, 0, 4, 4, &mut window, |_, _| {
		count += 1
	})
	.unwrap();
	assert_eq!((count, missing.asked), (4, 0));
}
