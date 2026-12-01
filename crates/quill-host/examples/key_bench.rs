// A key-to-paint timing on the host: type and delete a character in the middle of a long document and paint the text screen after
// each key, for an English sample and a Canadian French one. A proxy for the DOS key-to-paint run (WP-ED-11's speed gate): the
// ratio between two builds of the code is what it reports, not a figure for a 386.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: cargo run --release -p quill-host --example key_bench [keys] [runs]

use std::time::Instant;

use quill_app::{App, Key};
use quill_grid::Grid;
use quill_host::script::MemFiles;
use quill_host::HostStore;

const ENGLISH: &[&str] = &[
	"the",
	"quick",
	"brown",
	"fox",
	"jumps",
	"over",
	"a",
	"lazy",
	"dog",
	"while",
	"writing",
	"letters",
	"to",
	"friends",
	"about",
	"weather",
	"and",
	"gardens",
	"in",
	"spring",
	"when",
	"everything",
	"begins",
	"to",
	"grow",
];
const FRENCH: &[&str] = &[
	"le",
	"café",
	"était",
	"fermé",
	"près",
	"de",
	"l\u{2019}église",
	"où",
	"nous",
	"avons",
	"rencontré",
	"Hélène",
	"et",
	"François",
	"après",
	"la",
	"journée",
	"d\u{2019}hiver",
	"très",
	"longue",
	"à",
	"Québec",
	"pendant",
	"l\u{2019}été",
	"précédent",
];

struct Rng(u32);

impl Rng {
	fn next(&mut self) -> u32 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 17;
		self.0 ^= self.0 << 5;
		self.0
	}
}

fn sample(words: &[&str], paragraphs: usize) -> String {
	let mut rng = Rng(0x2545_f491);
	let mut out = String::new();
	for _ in 0..paragraphs {
		for _ in 0..60 {
			out.push_str(words[rng.next() as usize % words.len()]);
			out.push(' ');
		}
		out.push('\n');
	}
	out
}

fn run(name: &str, text: &str, keys: usize, runs: usize) {
	let mut best = u128::MAX;
	for _ in 0..runs {
		let mut s = HostStore::new();
		let mut f = MemFiles::default();
		let mut app = App::new();
		app.reset(&mut s).unwrap();
		for c in text.chars() {
			match c {
				'\n' => app.key(&mut s, &mut f, Key::Enter),
				c => app.key(&mut s, &mut f, Key::Char(c)),
			}
		}
		// The caret goes to the middle of the document; every key from here is typed or deleted there.
		app.key(&mut s, &mut f, Key::CtrlHome);
		for _ in 0..5 {
			app.key(&mut s, &mut f, Key::PageDown);
		}
		let mut g = Grid::<25>::new(0);
		quill_app::draw(&app, &s, &mut g);
		let start = Instant::now();
		for i in 0..keys {
			if i % 2 == 0 {
				app.key(
					&mut s,
					&mut f,
					Key::Char(if name == "french" { 'é' } else { 'e' }),
				);
			} else {
				app.key(&mut s, &mut f, Key::Backspace);
			}
			quill_app::draw(&app, &s, &mut g);
		}
		best = best.min(start.elapsed().as_nanos());
	}
	println!(
		"{name}: {} characters, {keys} keys, best of {runs}: {} ns a key",
		text.chars().count(),
		best / keys as u128
	);
}

fn main() {
	let mut args = std::env::args().skip(1);
	let keys: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(2000);
	let runs: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(5);
	run("english", &sample(ENGLISH, 12), keys, runs);
	run("french", &sample(FRENCH, 12), keys, runs);
}
