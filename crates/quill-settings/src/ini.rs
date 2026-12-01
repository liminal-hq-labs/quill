// INI text: reading it a line at a time and writing it through a byte closure.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/// Reads `text` a line at a time: `[name]` sets the section and `key=value` calls `f(section, key, value)`. Lines end at `\n` with an
/// optional `\r` before it; anything else is skipped. The value is everything after the first `=`, as it stands.
pub fn parse(text: &[u8], mut f: impl FnMut(&[u8], &[u8], &[u8])) {
	let mut section: &[u8] = b"";
	for line in text.split(|b| *b == b'\n') {
		let line = line.strip_suffix(b"\r").unwrap_or(line);
		if let Some(name) = line.strip_prefix(b"[").and_then(|l| l.strip_suffix(b"]")) {
			section = name;
		} else if let Some(eq) = line.iter().position(|b| *b == b'=') {
			if let (Some(k), Some(v)) = (line.get(..eq), line.get(eq + 1..)) {
				f(section, k, v);
			}
		}
	}
}

/// The longest section name the writer remembers; a longer one is written under a header again at every key.
const SECTION_MAX: usize = 16;

/// Writes settings as INI text through `write`, a header for each run of one section, with `\r\n` line ends.
pub struct Writer<W: FnMut(&[u8])> {
	write: W,
	section: [u8; SECTION_MAX],
	len: usize,
}

impl<W: FnMut(&[u8])> Writer<W> {
	/// A writer with nothing written yet.
	pub fn new(write: W) -> Self {
		Writer {
			write,
			section: [0; SECTION_MAX],
			len: usize::MAX,
		}
	}

	/// Writes `key=value` under `section`, starting a header when the section is not the last one written.
	pub fn entry(&mut self, section: &[u8], key: &[u8], value: &[u8]) {
		if self.section.get(..self.len) != Some(section) {
			(self.write)(b"[");
			(self.write)(section);
			(self.write)(b"]\r\n");
			self.len = section.len().min(SECTION_MAX);
			if let Some(d) = self.section.get_mut(..self.len) {
				d.copy_from_slice(section.get(..self.len).unwrap_or(&[]));
			}
		}
		(self.write)(key);
		(self.write)(b"=");
		(self.write)(value);
		(self.write)(b"\r\n");
	}
}
