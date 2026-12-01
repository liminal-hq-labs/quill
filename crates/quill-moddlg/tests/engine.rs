// The module's logic over the fake file system: open, type a name, accept, and the snapshot the program reads.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use quill_app::filesession::OpenSpec;
use quill_dlg::fake::FakeFs;
use quill_dlg::types::Kind;
use quill_dlg::wire::key_word;
use quill_grid::Grid;
use quill_heap::HeapStore;
use quill_input::Key;
use quill_modabi::dlg::*;
use quill_moddlg::{geometry, Engine};

fn spec(kind: Kind) -> OpenSpec<'static> {
	OpenSpec {
		kind,
		folder: b"C:\\DOCS",
		name: b"",
		type_index: 0,
		text_rows: 25,
		graphics: false,
		folders: &[],
		recent: &[],
	}
}

fn call(op: u32, a: i32) -> DlgCall {
	DlgCall {
		op,
		a,
		..DlgCall::default()
	}
}

#[test]
fn a_typed_name_is_accepted_and_the_snapshot_says_what_was_chosen() {
	let mut fs = FakeFs::dosbox();
	fs.add_dir("C:\\DOCS");
	fs.add_file("C:\\DOCS\\A.QLD", 0);
	let mut store = HeapStore::new();
	let mut engine = Engine::new();
	assert!(engine.open(&spec(Kind::Open), &mut fs, &mut store));
	assert_eq!(engine.snap.kind, 0);
	assert!(engine.snap.list_count >= 1);
	let mut saw = false;
	for ch in "A.QLD".chars() {
		let r = engine.call(
			&call(DLG_KEY, key_word(Key::Char(ch)) as i32),
			&mut fs,
			&mut store,
		);
		assert_eq!(r.step, STEP_STAY);
		saw = true;
	}
	assert!(saw);
	assert_eq!(&engine.snap.name[..engine.snap.name_len as usize], b"A.QLD");
	let r = engine.call(
		&call(DLG_KEY, key_word(Key::Enter) as i32),
		&mut fs,
		&mut store,
	);
	assert_eq!(r.step, STEP_ACCEPT);
	assert_eq!(
		&engine.snap.chosen[..engine.snap.chosen_len as usize],
		b"C:\\DOCS\\A.QLD"
	);
	// The dialog is gone: a further call says so.
	let r = engine.call(&call(DLG_TICK, 0), &mut fs, &mut store);
	assert_eq!(r.step, STEP_LOST);
}

#[test]
fn a_missing_file_opens_a_box_the_snapshot_describes() {
	let mut fs = FakeFs::dosbox();
	fs.add_dir("C:\\DOCS");
	let mut store = HeapStore::new();
	let mut engine = Engine::new();
	assert!(engine.open(&spec(Kind::Open), &mut fs, &mut store));
	for ch in "NOPE.QLD".chars() {
		engine.call(
			&call(DLG_KEY, key_word(Key::Char(ch)) as i32),
			&mut fs,
			&mut store,
		);
	}
	engine.call(
		&call(DLG_KEY, key_word(Key::Enter) as i32),
		&mut fs,
		&mut store,
	);
	assert_eq!(engine.snap.box_kind, BOX_OK);
	assert_eq!(engine.snap.flags & 1, 1);
	assert!(engine.snap.line1_len > 0);
	let r = engine.call(
		&call(DLG_KEY, key_word(Key::Esc) as i32),
		&mut fs,
		&mut store,
	);
	assert_eq!(r.step, STEP_STAY);
	assert_eq!(engine.snap.box_kind, BOX_NONE);
	let r = engine.call(
		&call(DLG_KEY, key_word(Key::Esc) as i32),
		&mut fs,
		&mut store,
	);
	assert_eq!(r.step, STEP_CANCEL);
}

#[test]
fn the_text_painter_and_the_geometry_answer() {
	let mut fs = FakeFs::dosbox();
	fs.add_dir("C:\\DOCS");
	let mut store = HeapStore::new();
	let mut engine = Engine::new();
	let mut gfx = spec(Kind::Open);
	gfx.graphics = true;
	assert!(engine.open(&gfx, &mut fs, &mut store));
	let mut grid = Grid::<50>::new(0);
	let cursor = engine.text(&store, &mut grid, 25, false, (b"MM/dd/yyyy", false));
	assert!(cursor.is_some());
	let mut reply = quill_moddlg::Reply::default();
	geometry(
		&quill_dlg::filedlg::FileDlg::new(
			Kind::Open,
			quill_dlg::filedlg::Start::new(b"C:\\DOCS", b"", 15),
			&mut fs,
			&mut store,
		)
		.unwrap(),
		(0, 0),
		DLG_GEOMETRY,
		&mut reply,
		(0, 0),
	);
	assert_eq!(reply.value, 1);
	assert!(reply.out[2] > reply.out[0]);
}
