// What the build shows of the document's characters: the box beside the caret and the open message (CORE-213).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_core::layout::Measure;
use quill_core::repertoire::{show, step, Level, Show};
use quill_core::store::{words, ReadStore};

use crate::App;

impl<M: Measure + Clone> App<M> {
	/// What this build can draw.
	pub(crate) fn level(&self) -> Level {
		self.measure.level()
	}

	/// True when this build has a glyph of its own for a character that is a box on the others: CP437 has the Greek and maths letters
	/// the text screen draws.
	fn own_glyph(&self, c: char) -> bool {
		self.level() == Level::Cells437 && quill_grid::in_cp437(c)
	}

	/// The character beside the caret that this build draws as a box: the first thing after it, or the last thing before it (a letter and
	/// its mark drawn as one letter, or an emoji sequence drawn as one box labelled with its first code point, are one thing).
	pub(crate) fn placeholder_beside<S: ReadStore + ?Sized>(&self, s: &S) -> Option<char> {
		let t = &self.doc.body;
		let at = t.snap(s, self.caret);
		let level = self.level();
		// Plain ASCII on both sides, which is almost always (this runs at every paint): nothing to name.
		let near = [
			t.char_at(s, at),
			t.prev(s, at).and_then(|p| t.char_at(s, p)),
		];
		if near.iter().flatten().all(char::is_ascii) {
			return None;
		}
		let boxed = |show: Show| match show {
			Show::Placeholder(c) if !self.own_glyph(c) => Some(c),
			_ => None,
		};
		let mut buf = [0u8; 64];
		// What follows the caret starts a cluster, so its first character says what is drawn there.
		let after = t.char_at(s, at).map(|c| show(s, level, c)).and_then(boxed);
		if after.is_some() {
			return after;
		}
		// The things of the cluster before the caret; the last is the one beside it.
		let from = t.prev_cluster(s, at)?;
		let want = ((at.raw() - from.raw()) as usize).min(buf.len());
		let n = buf.get_mut(..want).map_or(0, |b| t.read(s, from.raw(), b));
		let (mut i, mut last) = (0, None);
		while i < n {
			let item = step(s, level, buf.get(i..n).unwrap_or(&[]));
			last = Some(item.show);
			i += usize::from(item.len).max(1);
		}
		last.and_then(boxed)
	}

	/// Says once, after a document opens, how many of its characters this build cannot show: "This document has 37 characters that
	/// cannot be shown here. They are kept."
	pub(crate) fn note_placeholders<S: ReadStore + ?Sized>(&mut self, s: &S) {
		let n = self
			.doc
			.body
			.count_placeholders(s, self.level(), |c| self.own_glyph(c));
		if n > 0 {
			let mut text = [0u8; 56];
			let k = s.uni_text(words::OPENED, &mut text);
			self.msg.clear();
			self.msg.push(text.get(..k).unwrap_or(&[]));
			self.msg.push_dec(n);
			let k = s.uni_text(if n == 1 { words::ONE } else { words::MANY }, &mut text);
			self.msg.push(text.get(..k).unwrap_or(&[]));
		}
	}
}
