// The picture session against quill-image's own pipeline (the decoder and the scaler `quill_picture::render` runs): the rows it hands out
// in slices of 1, 7 and all at once are byte-equal to it, on every PNG in tests/docs and a few of the screenshots in docs/media.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_formats::io::SliceSource;
use quill_image::png;
use quill_image::scale::Scaler;
use quill_modabi::{QS_CORRUPT, QS_UNSUPPORTED};
use quill_modpic::{Session, KIND_PNG, WINDOW};
use std::path::PathBuf;

fn repo(path: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("../..")
		.join(path)
}

fn pictures() -> Vec<(String, Vec<u8>)> {
	let mut found = Vec::new();
	for dir in ["tests/docs", "docs/media"] {
		let mut names: Vec<_> = std::fs::read_dir(repo(dir))
			.unwrap()
			.map(|e| e.unwrap().path())
			.filter(|p| p.extension().is_some_and(|e| e == "png"))
			.collect();
		names.sort();
		for path in names
			.into_iter()
			.take(if dir == "docs/media" { 4 } else { 99 })
		{
			let bytes = std::fs::read(&path).unwrap();
			if png::read_size(&mut SliceSource::new(&bytes)).is_ok() && bytes.len() < 120_000 {
				found.push((path.display().to_string(), bytes));
			}
		}
	}
	found
}

/// What `quill_picture::render` makes of a PNG: the decoder into the scaler, rows in the scaler's order.
fn reference(bytes: &[u8], width: usize, height: u32) -> Vec<Vec<u8>> {
	let (_, src_h) = png::read_size(&mut SliceSource::new(bytes)).unwrap();
	let mut scaler = Scaler::new(src_h, width, height);
	let mut rows = vec![Vec::new(); height as usize];
	let mut window = Box::new([0u8; WINDOW]);
	png::decode_rows(&mut SliceSource::new(bytes), &mut window, |_, rgb| {
		scaler.push(rgb, |k, row| rows[k as usize] = row[..width * 3].to_vec());
	})
	.unwrap();
	rows
}

fn session_rows(
	bytes: &[u8],
	parts: &[&[u8]],
	width: usize,
	height: u32,
	slice: u32,
) -> Vec<Vec<u8>> {
	let _ = bytes;
	let mut session = Session::open(KIND_PNG, parts).unwrap();
	let mut window = Box::new([0u8; WINDOW]);
	let stride = width * 3 + 5;
	let mut out = Vec::new();
	loop {
		let mut block = vec![0xEEu8; stride * slice.min(height) as usize];
		let (n, done) = session
			.rows(&mut window, &mut block, stride, width, height, slice)
			.unwrap();
		for r in 0..n as usize {
			out.push(block[r * stride..r * stride + width * 3].to_vec());
			// The bytes between a row and the next stay as the caller left them.
			if width * 3 + 5 > width * 3 && r + 1 < slice.min(height) as usize {
				assert!(block[r * stride + width * 3..(r + 1) * stride]
					.iter()
					.all(|b| *b == 0xEE));
			}
		}
		if done {
			break;
		}
		assert_eq!(n, slice);
	}
	assert_eq!(session.next_row(), height);
	out
}

#[test]
fn rows_in_slices_equal_the_reference() {
	let pics = pictures();
	assert!(pics.iter().any(|(name, _)| name.ends_with("pic.png")));
	for (name, bytes) in pics {
		let (w, h) = png::read_size(&mut SliceSource::new(&bytes)).unwrap();
		// Shown smaller, the same and larger than the picture.
		for (sw, sh) in [
			(w as usize / 2 + 1, h / 2 + 1),
			(w as usize, h),
			(80usize, 70u32),
		] {
			let sw = sw.clamp(1, 1024);
			let want = reference(&bytes, sw, sh);
			// One chunk, and the same file cut into three.
			let third = bytes.len() / 3;
			let cut: [&[u8]; 3] = [
				&bytes[..third],
				&bytes[third..2 * third],
				&bytes[2 * third..],
			];
			for slice in [1u32, 7, sh] {
				// A slice decodes the picture again for each call: keep the small slices to the small pictures.
				if slice != sh && sh > 60 {
					continue;
				}
				assert_eq!(
					session_rows(&bytes, &[&bytes], sw, sh, slice),
					want,
					"{name} {sw}x{sh} slice {slice}"
				);
			}
			assert_eq!(
				session_rows(&bytes, &cut, sw, sh, sh),
				want,
				"{name} {sw}x{sh} in three chunks"
			);
		}
	}
}

#[test]
fn a_header_and_the_refusals() {
	let (_, bytes) = pictures().remove(0);
	let session = Session::open(KIND_PNG, &[&bytes]).unwrap();
	assert_eq!(
		png::read_size(&mut SliceSource::new(&bytes)).unwrap(),
		(session.header().width, session.header().height)
	);
	assert_eq!(Session::open(0, &[&bytes]).err(), Some(QS_UNSUPPORTED));
	assert_eq!(
		Session::open(
			KIND_PNG,
			&[b"not a picture at all, not even close".as_slice()]
		)
		.err(),
		Some(QS_CORRUPT)
	);
	assert_eq!(Session::open(KIND_PNG, &[]).err(), Some(QS_CORRUPT));
}

#[test]
fn a_cut_file_is_corrupt_and_never_panics() {
	let (_, bytes) = pictures().remove(0);
	let mut window = Box::new([0u8; WINDOW]);
	for keep in [30, bytes.len() / 2] {
		let Ok(mut session) = Session::open(KIND_PNG, &[&bytes[..keep]]) else {
			continue;
		};
		let mut block = vec![0u8; 3 * 40 * 40];
		let result = session.rows(&mut window, &mut block, 120, 40, 40, 40);
		assert!(result.is_err(), "kept {keep} of {}", bytes.len());
	}
}

#[test]
fn streaming_gives_every_row_once_in_the_references_order() {
	let mut window = Box::new([0u8; WINDOW]);
	for (name, bytes) in pictures() {
		let (w, h) = png::read_size(&mut SliceSource::new(&bytes)).unwrap();
		let (sw, sh) = ((w as usize / 2).clamp(1, 1024), h / 2 + 1);
		let session = Session::open(KIND_PNG, &[&bytes]).unwrap();
		let mut got = vec![Vec::new(); sh as usize];
		let mut order = Vec::new();
		session
			.stream(&mut window, sw, sh, &mut |k, row| {
				order.push(k);
				got[k as usize] = row.to_vec();
			})
			.unwrap();
		assert_eq!(got, reference(&bytes, sw, sh), "{name}");
		assert!(
			order.windows(2).all(|pair| pair[0] < pair[1]),
			"{name}: rows arrive top first, once each"
		);
	}
}
