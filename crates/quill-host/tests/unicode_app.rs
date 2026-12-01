// Unicode in files, through the editor (WP-UNI-4): what opening and saving say, and which encoding a save keeps.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::{App, TextEncoding};
use quill_host::script::MemFiles;
use quill_host::HostStore;

fn setup() -> (App, HostStore, MemFiles) {
	let mut s = HostStore::new();
	let mut app = App::new();
	app.reset(&mut s).unwrap();
	(app, s, MemFiles::default())
}

fn doc(name: &str) -> Vec<u8> {
	std::fs::read(format!(
		"{}/../../tests/docs/unicode/{name}",
		env!("CARGO_MANIFEST_DIR")
	))
	.unwrap()
}

/// A file as the editor wrote it: created names are kept as given, upper case.
fn file<'a>(f: &'a MemFiles, name: &str) -> &'a [u8] {
	f.files
		.get(name)
		.or_else(|| f.files.get(&format!("C:\\{name}")))
		.unwrap_or_else(|| panic!("no file {name} in {:?}", f.files.keys().collect::<Vec<_>>()))
}

fn say(app: &App) -> String {
	String::from_utf8_lossy(app.message()).into_owned()
}

fn text(app: &App, s: &HostStore) -> String {
	let t = &app.doc().body;
	let mut b = vec![0u8; t.len() as usize];
	let n = t.read(s, 0, &mut b);
	String::from_utf8(b[..n].to_vec()).unwrap()
}

#[test]
fn a_russian_rtf_opens_with_its_letters_and_a_text_save_says_what_it_lost() {
	let (mut app, mut s, mut f) = setup();
	f.files.insert("C:\\RU.RTF".into(), doc("ru-1251.rtf"));
	app.open(&mut s, &mut f, b"RU.RTF").unwrap();
	assert!(text(&app, &s).starts_with("Привет, мир!"));
	// The characters stay, and the open message says the build cannot show them.
	assert_eq!(
		say(&app),
		"This document has 61 characters that cannot be shown here. They are kept."
	);
	// A Windows text save writes a ? for each and says how many.
	app.save_as_chosen(&mut s, &mut f, b"RU.TXT").unwrap();
	assert_eq!(
		say(&app),
		"61 characters could not be saved as Windows text and were written as ?."
	);
	assert_eq!(&file(&f, "RU.TXT")[..6], b"??????");
	// Text (UTF-8), chosen in the dialog (the fourth type), keeps them and says nothing.
	app.remember_save_type(4);
	app.save_as_chosen(&mut s, &mut f, b"RU8.TXT").unwrap();
	assert_eq!(say(&app), "");
	assert!(file(&f, "RU8.TXT").starts_with("Привет".as_bytes()));
	// Opened again, the file is UTF-8 and is saved back as UTF-8 under its own name.
	app.open(&mut s, &mut f, b"RU8.TXT").unwrap();
	assert!(text(&app, &s).starts_with("Привет"));
	assert!(app.is_utf8_text());
	app.save(&mut s, &mut f).unwrap();
	assert!(file(&f, "RU8.TXT").starts_with("Привет".as_bytes()));
}

#[test]
fn an_encoding_is_kept_when_the_file_is_saved_again() {
	for (name, bom) in [
		("utf8-bom.txt", &[0xEF, 0xBB, 0xBF][..]),
		("utf16le-bom.txt", &[0xFF, 0xFE][..]),
		("utf16be-bom.txt", &[0xFE, 0xFF][..]),
	] {
		let (mut app, mut s, mut f) = setup();
		f.files.insert("C:\\IN.TXT".into(), doc(name));
		app.open(&mut s, &mut f, b"IN.TXT").unwrap();
		assert!(!say(&app).contains("not valid UTF-8"), "{name}");
		app.key(&mut s, &mut f, quill_app::Key::Char('x'));
		app.save(&mut s, &mut f).unwrap();
		assert!(file(&f, "IN.TXT").starts_with(bom), "{name}");
	}
}

#[test]
fn a_file_that_is_not_utf8_says_which_page_it_was_read_in() {
	let (mut app, mut s, mut f) = setup();
	f.files
		.insert("C:\\BAD.TXT".into(), doc("invalid-utf8.txt"));
	app.open(&mut s, &mut f, b"BAD.TXT").unwrap();
	assert_eq!(
		say(&app),
		"This file is not valid UTF-8 and was read as Windows-1252 text."
	);
	// The default type of the build is the page the file was read in, and a save back writes the same bytes.
	app.key(&mut s, &mut f, quill_app::Key::Char('x'));
	app.save(&mut s, &mut f).unwrap();
	assert_eq!(say(&app), "");
	// Where plain text is UTF-8 (GTK), the same file is saved as UTF-8.
	let (mut app, mut s, mut f) = setup();
	app.set_plain_text(TextEncoding::Utf8);
	f.files
		.insert("C:\\BAD.TXT".into(), doc("invalid-utf8.txt"));
	app.open(&mut s, &mut f, b"BAD.TXT").unwrap();
	app.save(&mut s, &mut f).unwrap();
	assert!(std::str::from_utf8(file(&f, "BAD.TXT")).is_ok());
}

#[test]
fn a_damaged_unic_says_so_and_shows_question_marks() {
	let (mut app, mut s, mut f) = setup();
	f.files
		.insert("C:\\D.QLD".into(), doc("unic-damaged-order.qld"));
	app.open(&mut s, &mut f, b"D.QLD").unwrap();
	assert_eq!(
		say(&app),
		"Some characters in this document could not be read and show as ?."
	);
	assert!(text(&app, &s).contains('?'));
	// A good file says nothing of the kind.
	f.files.insert("C:\\M.QLD".into(), doc("mixed-1-1.qld"));
	app.open(&mut s, &mut f, b"M.QLD").unwrap();
	assert!(!say(&app).contains("could not be read"));
	assert!(text(&app, &s).contains("καφές"));
}

#[test]
fn a_recovery_copy_of_a_document_with_unic_reads_back() {
	let (mut app, mut s, mut f) = setup();
	f.files.insert("C:\\M.QLD".into(), doc("mixed-1-1.qld"));
	app.open(&mut s, &mut f, b"M.QLD").unwrap();
	let before = text(&app, &s);
	app.save_as_chosen(&mut s, &mut f, b"COPY.QLD").unwrap();
	let (mut app2, mut s2, mut f2) = setup();
	f2.files
		.insert("C:\\COPY.QLD".into(), file(&f, "COPY.QLD").to_vec());
	app2.open(&mut s2, &mut f2, b"COPY.QLD").unwrap();
	assert_eq!(text(&app2, &s2), before);
}
