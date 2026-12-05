// `quill codes`: the golden for the Reveal Codes fixture, and the command's options.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::PathBuf;
use std::process::{Command, Output};

fn root() -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn quill(args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_quill"))
		.args(args)
		.current_dir(root().join("tests/docs"))
		.output()
		.unwrap()
}

fn stdout(args: &[&str]) -> String {
	let o = quill(args);
	assert!(
		o.status.success(),
		"quill {args:?}: {}",
		String::from_utf8_lossy(&o.stderr)
	);
	String::from_utf8(o.stdout).unwrap()
}

/// Compares with `tests/golden/cli/NAME`, or rewrites it under `QUILL_UPDATE_GOLDEN`.
fn golden(name: &str, actual: &str) {
	let file = root().join("tests/golden/cli").join(name);
	if std::env::var_os("QUILL_UPDATE_GOLDEN").is_some() {
		std::fs::write(&file, actual).unwrap();
		return;
	}
	let want = std::fs::read_to_string(&file)
		.unwrap_or_else(|_| panic!("missing golden {name}; run with QUILL_UPDATE_GOLDEN=1"));
	assert_eq!(
		want, actual,
		"{name} differs; QUILL_UPDATE_GOLDEN=1 rewrites it"
	);
}

#[test]
fn codes_prints_every_kind_of_code_for_the_fixture() {
	let text = stdout(&["codes", "codes.rtf"]);
	golden("codes.txt", &text);
	// Every kind of code and character a document can hold through RTF is in it.
	for want in [
		"code On(Bold)",
		"code Off(Italic)",
		"code On(Underline)",
		"code On(Strike)",
		"code On(Super)",
		"code On(Sub)",
		"code Font(1) \"Arial\"",
		"code Size(22)",
		"code Colour(1) #ff0000",
		"code Align(3)",
		"code Spacing(2)",
		"code LeftIndent(720)",
		"code RightIndent(360)",
		"code FirstLine(-360)",
		"code Before(120)",
		"code After(240)",
		"code TabSet(0) left 1440, centre 4680",
		"code PageBreak",
		"code List { numbered: false",
		"code List { numbered: true",
		"char Tab",
		"char LineBreak",
		"char HardSpace",
		"char SoftHyphen",
		"char Picture(0)",
		"char Field(1)",
		"char Field(4)",
		"char ParaEnd",
	] {
		assert!(
			text.lines().any(|l| l.contains(want)),
			"no line with {want}"
		);
	}
	assert!(text.lines().any(|l| l.ends_with("char Text 'q'")));
}

#[test]
fn codes_reads_the_other_stories_and_refuses_what_it_does_not_know() {
	let header = stdout(&["codes", "--story", "header", "headers.rtf"]);
	assert!(header.contains("code Align(2)"), "{header}");
	assert!(header.contains("char Field(1)"), "{header}");
	let footer = stdout(&["codes", "--story", "footer", "headers.rtf"]);
	assert!(footer.contains("code Align(1)"), "{footer}");
	assert_ne!(header, footer);
	assert_eq!(
		stdout(&["codes", "--story", "first-header", "headers.rtf"]),
		""
	);
	for args in [
		&["codes"][..],
		&["codes", "--story", "left", "codes.rtf"],
		&["codes", "--story"],
		&["codes", "--nope", "codes.rtf"],
		&["codes", "codes.rtf", "plain.qld"],
	] {
		assert_eq!(quill(args).status.code(), Some(2), "{args:?}");
	}
	assert_eq!(quill(&["codes", "missing.rtf"]).status.code(), Some(1));
}
