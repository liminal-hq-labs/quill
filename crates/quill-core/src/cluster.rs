// The cluster rule: what the caret, Delete and the status line's column step over (CORE-212).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A cluster is a base character with the combining marks, variation selectors, emoji modifiers and tags after it, a ZWJ with
//! the pictographic after it, or a pair of regional indicators (`quill_text::cluster`). Left, Right and Delete go by cluster,
//! Backspace by code point except over an emoji sequence, a flag or a keycap, which go whole ([`Text::backspace_start`]). A
//! position is always a [`Pos`], so a cluster never starts inside a code point.

use core::ops::Range;

use quill_text::cluster::{joins_class, Class};

use crate::pos::Pos;
use crate::repertoire::class;
use crate::store::ReadStore;
use crate::text::Text;

/// The class after `k` when `odd` regional indicators came in a row up to the character before: whether an odd number do now.
fn odd_after(k: Class, odd: bool) -> bool {
	k == Class::Regional && !odd
}

impl<const PC: usize, const BC: usize, const UC: usize> Text<PC, BC, UC> {
	/// The start of the cluster after the one that starts at `pos`, or `None` at the end. A position inside a cluster steps to the end of
	/// the cluster it is in.
	pub fn next_cluster<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<Pos> {
		let mut chars = self.chars(s, pos..self.end());
		let (_, first) = chars.next()?;
		let mut prev = class(s, first);
		let mut odd = prev == Class::Regional;
		for (at, c) in chars {
			let k = class(s, c);
			if k == Class::Other || !joins_class(prev, k, odd) {
				return Some(at);
			}
			odd = odd_after(k, odd);
			prev = k;
		}
		Some(self.end())
	}

	/// The start of the cluster that ends at `pos` (the one holding the character before it), or `None` at the start. A position inside a
	/// cluster gives the start of that cluster.
	pub fn prev_cluster<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<Pos> {
		let mut start = self.prev(s, pos)?;
		// Back to a character that cannot join the one before it. A pair of regional indicators joins only by parity, so a run of them is
		// followed from its first.
		while let Some(before) = self.prev(s, start) {
			let (a, b) = (self.char_at(s, before)?, self.char_at(s, start)?);
			if !joins_class(class(s, a), class(s, b), true) {
				break;
			}
			start = before;
		}
		// Then forward by clusters to the last one that starts before `pos`.
		loop {
			match self.next_cluster(s, start) {
				Some(next) if next < pos => start = next,
				_ => return Some(start),
			}
		}
	}

	/// The cluster that holds the character at `pos`: from its start to the start of the next. At the end of the story it is empty.
	pub fn cluster_at<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Range<Pos> {
		let Some(after) = self.next(s, pos) else {
			return pos..pos;
		};
		let start = self.prev_cluster(s, after).unwrap_or(pos);
		start..self.next_cluster(s, start).unwrap_or(self.end())
	}

	/// The start of what Backspace removes with the caret at `pos`: one code point, or the whole cluster for an emoji sequence, a
	/// flag or a keycap (CORE-212).
	pub fn backspace_start<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<Pos> {
		let one = self.prev(s, pos)?;
		// An ASCII character is never the end of an emoji sequence, a flag or a keycap, nor joined to the one before it.
		if self.char_at(s, one).is_some_and(|c| c.is_ascii()) {
			return Some(one);
		}
		let whole = self.prev_cluster(s, pos)?;
		if whole == one {
			return Some(one);
		}
		let first = self.char_at(s, whole)?;
		let last = self.char_at(s, one)?;
		let emoji = matches!(class(s, first), Class::Pictographic | Class::Regional);
		Some(if emoji || last == '\u{20E3}' {
			whole
		} else {
			one
		})
	}

	/// How many clusters start in `range`.
	pub fn clusters_in<S: ReadStore + ?Sized>(&self, s: &S, range: Range<Pos>) -> u32 {
		let (mut count, mut prev, mut odd) = (0u32, None::<Class>, false);
		for (_, c) in self.chars(s, range) {
			let k = class(s, c);
			if k == Class::Other || prev.is_none_or(|p| !joins_class(p, k, odd)) {
				count += 1;
			}
			odd = odd_after(k, odd);
			prev = Some(k);
		}
		count
	}
}
