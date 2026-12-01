// The INI text: what the writer writes the parser reads back, and nothing the parser is given makes it panic.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_settings::ini::{parse, Writer};

fn written(entries: &[(Vec<u8>, Vec<u8>, Vec<u8>)]) -> Vec<u8> {
	let mut out = Vec::new();
	let mut writer = Writer::new(|bytes: &[u8]| out.extend_from_slice(bytes));
	for (section, key, value) in entries {
		writer.entry(section, key, value);
	}
	out
}

/// A section, key or value the format can carry: no line ends, no `]` in a section, no `=` in a key, and a key that is not empty.
fn word(allow: &'static str) -> impl Strategy<Value = Vec<u8>> {
	proptest::collection::vec(
		prop_oneof![
			(b'a'..=b'z').prop_map(|b| b),
			(b'A'..=b'Z').prop_map(|b| b),
			(b'0'..=b'9').prop_map(|b| b),
			proptest::sample::select(allow.as_bytes().to_vec()),
		],
		1..12,
	)
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(10_000))]

	#[test]
	fn what_is_written_is_read_back(entries in proptest::collection::vec((word(" _-."), word(" _-."), word(" =_-.\\:")), 0..12)) {
		let text = written(&entries);
		let mut seen = Vec::new();
		parse(&text, |s, k, v| seen.push((s.to_vec(), k.to_vec(), v.to_vec())));
		prop_assert_eq!(seen, entries);
	}

	#[test]
	fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
		let mut count = 0usize;
		parse(&bytes, |_, _, _| count += 1);
		prop_assert!(count <= bytes.len());
	}

	#[test]
	fn a_section_is_headed_once_per_run(entries in proptest::collection::vec((word("_"), word("_"), word("_")), 1..10)) {
		let text = written(&entries);
		let headers = text.windows(2).filter(|w| w[0] == b'\n' && w[1] == b'[' || false).count() + usize::from(text.first() == Some(&b'['));
		let mut runs = 1;
		for pair in entries.windows(2) {
			// A section the writer remembers (16 bytes at most) is headed once; a longer one at every key.
			if pair[0].0 != pair[1].0 || pair[1].0.len() > 16 {
				runs += 1;
			}
		}
		prop_assert_eq!(headers, runs);
	}
}

#[test]
fn the_writer_matches_the_old_layout() {
	let text = written(&[
		(b"Recent".to_vec(), b"File1".to_vec(), b"C:\\A.QLD".to_vec()),
		(b"Quill".to_vec(), b"Zoom".to_vec(), b"Width".to_vec()),
		(b"Quill".to_vec(), b"Blink".to_vec(), b"0".to_vec()),
	]);
	assert_eq!(
		text,
		b"[Recent]\r\nFile1=C:\\A.QLD\r\n[Quill]\r\nZoom=Width\r\nBlink=0\r\n"
	);
}

#[test]
fn the_parser_takes_what_the_old_loader_took() {
	let mut seen = Vec::new();
	parse(
		b"junk\r\n[Quill]\r\nZoom=150\r\n=novalue\r\nBlink=\r\n[Recent]\nFile1=D:\\x=y\n",
		|s, k, v| {
			seen.push((s.to_vec(), k.to_vec(), v.to_vec()));
		},
	);
	let got: Vec<(&[u8], &[u8], &[u8])> = seen
		.iter()
		.map(|(a, b, c)| (&a[..], &b[..], &c[..]))
		.collect();
	assert_eq!(
		got,
		vec![
			(&b"Quill"[..], &b"Zoom"[..], &b"150"[..]),
			(&b"Quill"[..], &b""[..], &b"novalue"[..]),
			(&b"Quill"[..], &b"Blink"[..], &b""[..]),
			(&b"Recent"[..], &b"File1"[..], &b"D:\\x=y"[..]),
		]
	);
}
