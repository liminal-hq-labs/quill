// Reveal Codes, the part that needs the core's codes and the labels: the slot, stepping, typing at a slot, the words and the pane's flow model.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Only the builds that draw the pane (feature `codes-text`: the DOS text screen, the host's text player and the terminal client) compile
//! this. A build without it links no label text and no derivation of codes from the document, which keeps the Windows 3.x data segment and
//! code segments where they were (W16-101, W16-102); `codes.rs` leaves the keys it would handle to the editor as they always were.

use quill_core::codes::{
	for_each_token, removal, state_before, step_left, token_at, CharKind, Cluster, Code, Flag,
	Removal, Token,
};
use quill_core::doc::PFmt;
use quill_core::layout::Measure;
use quill_core::pos::Pos;
use quill_core::store::{ReadStore, Store};
use quill_grid::ansi_to_cp437;

use crate::codes::{CodesMetric, Words};
use crate::codes_words::{self as words, id as wd};
use crate::{label, out_of_list, App, NO_EOL};

/// The longest label: a font name of 31 bytes in `[Font: ]` and a margin.
const LABEL_MAX: usize = 48;

/// How a token looks: a code in the code colours, a character as the page draws text, a soft return dimmed.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Look {
	/// A code, or a special character shown as one (`[HRt]`, `[Tab]`).
	Code,
	/// An ordinary character.
	Char,
	/// A soft return at a wrap (`[SRt]`), shown only.
	Wrap,
}

/// One token placed in the pane: its row and column in the pane, the text of its cells (CP437), how it looks, and whether the caret
/// is just before it and the selection holds it.
pub struct Placed<'a> {
	/// The row in the pane, counted from the first.
	pub row: usize,
	/// Where it starts in its row, in the metric's units (a cell, or a pixel).
	pub col: usize,
	/// How wide it is, in the same units.
	pub w: usize,
	/// The cells' text, CP437.
	pub text: &'a [u8],
	/// Where the caret stands when it is put before this token: the position and the slot (`CORE-184`). A soft return has none.
	pub at: u32,
	pub slot: u8,
	/// The token ends its row for good (a paragraph end or a line break), so a point after it on the row is before it.
	pub hard: bool,
	/// How it looks.
	pub look: Look,
	/// The caret is just before this token.
	pub caret: bool,
	/// The selection holds this token.
	pub selected: bool,
}

/// A label under construction, in CP437 cells.
pub struct Label {
	buf: [u8; LABEL_MAX],
	n: usize,
	words: Option<Words>,
}

impl Label {
	fn new(words: Option<Words>) -> Label {
		Label {
			buf: [b' '; LABEL_MAX],
			n: 0,
			words,
		}
	}

	/// The cells, CP437.
	pub fn bytes(&self) -> &[u8] {
		self.buf.get(..self.n).unwrap_or(&[])
	}

	fn byte(&mut self, b: u8) -> &mut Self {
		if let Some(slot) = self.buf.get_mut(self.n) {
			*slot = b;
			self.n += 1;
		}
		self
	}

	/// The word `which` (`codes_words::id`), from the table of the build or the shell's own source.
	fn w(&mut self, which: u8) -> &mut Self {
		let mut word = [0u8; words::LONGEST];
		let n = match self.words {
			Some(f) => f(which, &mut word),
			None => words::builtin(which, &mut word),
		};
		for b in word.get(..n).unwrap_or(&[]) {
			self.byte(*b);
		}
		self
	}

	fn ansi(&mut self, t: &[u8]) -> &mut Self {
		for b in t {
			self.byte(ansi_to_cp437(*b));
		}
		self
	}

	fn dec(&mut self, mut v: u32) -> &mut Self {
		let mut digits = [0u8; 10];
		let mut i = digits.len();
		loop {
			i -= 1;
			if let Some(d) = digits.get_mut(i) {
				*d = b'0' + (v % 10) as u8;
			}
			v /= 10;
			if v == 0 || i == 0 {
				break;
			}
		}
		for d in digits.get(i..).unwrap_or(&[]) {
			self.byte(*d);
		}
		self
	}

	/// Twips as inches with at most two decimals: `0.5"`, `1"`, `0.25"`.
	fn inches(&mut self, twips: i32) -> &mut Self {
		if twips < 0 {
			self.byte(b'-');
		}
		let hundredths = (i64::from(twips).unsigned_abs() * 100 + 720) / 1440;
		self.dec((hundredths / 100) as u32);
		let frac = (hundredths % 100) as u8;
		if frac != 0 {
			self.byte(b'.').byte(b'0' + frac / 10);
			if !frac.is_multiple_of(10) {
				self.byte(b'0' + frac % 10);
			}
		}
		self.byte(b'"')
	}

	/// Twips as points, in halves: `6 pt`, `10.5 pt`.
	fn points(&mut self, twips: i32) -> &mut Self {
		let half = (i64::from(twips) * 2 + 20) / 40;
		self.half_points(half.clamp(0, 9999) as u32)
	}

	/// Half points as points: `12 pt`, `10.5 pt`.
	fn half_points(&mut self, half: u32) -> &mut Self {
		self.dec(half / 2);
		if !half.is_multiple_of(2) {
			self.byte(b'.').byte(b'5');
		}
		self.w(wd::PT)
	}

	/// The label as the long name: without the brackets, and an `On` or `Off` at the end in lower case (`Bold on`).
	fn long(&self) -> Label {
		let inner = self
			.bytes()
			.strip_prefix(b"[")
			.and_then(|b| b.strip_suffix(b"]"))
			.unwrap_or(self.bytes());
		let mut out = Label::new(self.words);
		out.ansi_cells(inner);
		let word = if inner.ends_with(b" On") {
			3
		} else if inner.ends_with(b" Off") {
			4
		} else {
			0
		};
		if word > 0 {
			if let Some(c) = out.buf.get_mut(out.n.saturating_sub(word - 1)) {
				*c = c.to_ascii_lowercase();
			}
		}
		out
	}

	fn ansi_cells(&mut self, t: &[u8]) {
		for b in t {
			self.byte(*b);
		}
	}
}

/// The sixteen VGA colours as `#rrggbb`, in the order of the words from `wd::COLOURS`: black, blue, green, cyan, red, magenta, brown, grey, then
/// the same with the intensity bit. Computed rather than tabled, so no build keeps 64 bytes of them in its data (the Windows 3.x data segment).
fn vga(i: u8) -> u32 {
	let level = |bit: u8| u32::from(i >> bit & 1) * 0xAA + u32::from(i >> 3 & 1) * 0x55;
	let (r, mut g, b) = (level(2), level(1), level(0));
	// Brown, not dark yellow.
	if i == 6 {
		g = 0x55;
	}
	r << 16 | g << 8 | b
}

/// The word of a pair's attribute: bold, italic, underline, strikethrough, superscript, subscript.
fn flag_word(f: Flag) -> u8 {
	wd::BOLD
		+ match f {
			Flag::Bold => 0,
			Flag::Italic => 1,
			Flag::Underline => 2,
			Flag::Strike => 3,
			Flag::Super => 4,
			Flag::Sub => 5,
		}
}

impl<M: Measure + Clone> App<M> {
	/// The preset a paragraph starting at or holding `pos` matches, for the style code.
	fn codes_style<S: ReadStore + ?Sized>(&self, s: &S, pos: Pos) -> Option<u8> {
		self.style_at(s, pos.raw()).map(|n| n as u8)
	}

	/// The cluster at the caret.
	fn codes_cluster<S: ReadStore + ?Sized>(&self, s: &S, at: Pos) -> Cluster {
		Cluster::at(&self.doc, &self.doc.body, s, at, self.codes_style(s, at))
	}

	/// The slot the caret takes when nothing has put it elsewhere: the end of the cluster at a paragraph's start, which is exactly the
	/// format typing takes (CORE-40), and 0 everywhere else.
	fn codes_default_slot<S: ReadStore + ?Sized>(&self, s: &S) -> u8 {
		if self.caret != self.para_start(s, self.caret) {
			return 0;
		}
		let at = self.doc.body.snap(s, self.caret);
		self.codes_cluster(s, at).len() as u8
	}

	/// The caret's slot (CORE-184): the one stored while the caret and the story are as they were, the default otherwise.
	pub(crate) fn codes_slot<S: ReadStore + ?Sized>(&self, s: &S) -> u8 {
		let c = &self.codes;
		if c.slot_at == self.caret && c.slot_rev == self.doc.body.revision() {
			c.slot
		} else {
			self.codes_default_slot(s)
		}
	}

	/// The caret as the pane shows it: its position and its slot among the codes there.
	pub fn codes_caret<S: ReadStore + ?Sized>(&self, s: &S) -> (u32, u8) {
		(self.caret, self.codes_slot(s))
	}

	fn codes_put_slot(&mut self, slot: u8) {
		self.codes.slot = slot;
		self.codes.slot_at = self.caret;
		self.codes.slot_rev = self.doc.body.revision();
	}

	/// Left or Right with the pane shown: one token at a time, a code or a character (CORE-185). Returns false when the pane is not
	/// shown, and the key moves the caret as it always did.
	pub(crate) fn codes_step<S: ReadStore + ?Sized>(&mut self, s: &S, right: bool) -> bool {
		if !self.codes_shown() {
			return false;
		}
		self.end_typing();
		self.typing_fmt = None;
		self.anchor = None;
		self.want_x = -1;
		self.eol_at = NO_EOL;
		let slot = self.codes_slot(s);
		let at = self.doc.body.snap(s, self.caret);
		let (to, to_slot) = if right {
			let len = self.codes_cluster(s, at).len() as u8;
			if slot < len {
				(self.caret, slot + 1)
			} else {
				let next = self.after_cluster(s, self.caret);
				// The story's last mark is as far as the caret goes.
				if next >= self.doc.body.len() {
					return true;
				}
				(next, 0)
			}
		} else if slot > 0 {
			(self.caret, slot - 1)
		} else {
			let prev = self.before_cluster(s, self.caret);
			if prev == self.caret {
				return true;
			}
			let q = self.doc.body.snap(s, prev);
			(prev, self.codes_cluster(s, q).len() as u8)
		};
		self.caret = to;
		self.codes_put_slot(to_slot);
		true
	}

	/// Typing at a slot inside a cluster (CORE-187): the format the first `k` codes make becomes the typing format, unless one was
	/// chosen since the caret moved (CORE-40), which wins.
	pub(crate) fn codes_typing<S: Store + ?Sized>(&mut self, s: &mut S) {
		if !self.codes_shown() || self.typing_fmt.is_some() || self.selection().is_some() {
			return;
		}
		let slot = self.codes_slot(s);
		if slot == self.codes_default_slot(s) {
			return;
		}
		let at = self.doc.body.snap(s, self.caret);
		let cluster = self.codes_cluster(s, at);
		let before = state_before(&self.doc, &self.doc.body, s, at);
		let cf = cluster.state_after(usize::from(slot), before);
		self.typing_fmt = self.doc.cfmts.intern(s, cf).ok();
	}

	/// Delete (`forward`) or Backspace with the pane shown, when the token it names is a code (CORE-186): the removal plan of
	/// `quill_core::codes` is carried out in one `Delete Code` undo step, with the range forms of the character and paragraph commands.
	/// The caret and its slot stay, so the next token is the one that followed the code. Returns false when the pane is hidden, there
	/// is a selection or the token is a character, and the key does what it always did.
	pub(crate) fn codes_delete<S: Store + ?Sized>(&mut self, s: &mut S, forward: bool) -> bool {
		if !self.codes_shown() || self.selection().is_some() {
			return false;
		}
		let at = self.doc.body.snap(s, self.caret);
		let slot = self.codes_slot(s);
		let (at, slot) = if forward {
			(at, slot)
		} else {
			match step_left(&self.doc, &self.doc.body, s, at, slot, |p| {
				self.codes_style(s, p)
			}) {
				Some(to) => to,
				None => return false,
			}
		};
		// The token before a caret at slot 0 is the previous position's character; only one inside the cluster at the caret is a code.
		if at != self.doc.body.snap(s, self.caret) {
			return false;
		}
		let style = self.codes_style(s, at);
		let Some(plan) = removal(&self.doc, &self.doc.body, s, at, slot, style) else {
			return false;
		};
		self.end_typing();
		self.typing_fmt = None;
		self.want_x = -1;
		self.eol_at = NO_EOL;
		let step = label::DELETE_CODE;
		match plan {
			Removal::Chars { lo, hi, change } => {
				self.char_range(s, lo.raw(), hi.raw(), &|c| change.apply(c), None, step)
			}
			Removal::Paras { first, end, change } => self.para_range(
				s,
				first.raw(),
				end.raw().saturating_sub(1),
				&|p| change.apply(p),
				step,
			),
			Removal::ParaFlag { para, bit } => self.para_range(
				s,
				para.raw(),
				para.raw(),
				&|p| PFmt {
					flags: p.flags & !bit,
					..p
				},
				step,
			),
			Removal::EndList { para } => {
				self.para_range(s, para.raw(), para.raw(), &out_of_list, step)
			}
			Removal::Normal { para } => {
				self.doc.body.begin_group(step);
				self.apply_preset(s, 0, para.raw(), para.raw());
				self.doc.body.end_group();
				self.modified = true;
			}
			// A character is deleted by Delete's and Backspace's own rules.
			Removal::Char { .. } => return false,
		}
		let len = self.codes_cluster(s, at).len() as u8;
		self.codes_put_slot(slot.min(len));
		true
	}

	/// The cells of one token's label, and how it looks.
	fn codes_label<S: ReadStore + ?Sized>(&self, s: &S, token: Token) -> (Label, Look) {
		let mut l = Label::new(self.codes.words);
		let look = match token {
			Token::Code { code, .. } => {
				self.code_text(s, code, &mut l);
				Look::Code
			}
			Token::Char { kind, ch, .. } => match kind {
				CharKind::Text => {
					let b = quill_input::Key::narrow(ch).map_or_else(
						|| quill_grid::cell(quill_core::repertoire::Show::Placeholder(ch)),
						|b| Some(ansi_to_cp437(b)),
					);
					l.byte(b.unwrap_or(0xB0));
					Look::Char
				}
				CharKind::Tab => {
					l.w(wd::TAB);
					Look::Code
				}
				CharKind::ParaEnd => {
					l.w(wd::HRT);
					Look::Code
				}
				CharKind::LineBreak => {
					l.w(wd::LINE_BREAK);
					Look::Code
				}
				CharKind::HardSpace => {
					l.w(wd::HARD_SPACE);
					Look::Code
				}
				CharKind::SoftHyphen => {
					l.w(wd::SOFT_HYPHEN);
					Look::Code
				}
				CharKind::Picture(i) => {
					l.w(wd::PICTURE);
					if let Some(p) = self.doc.pictures.get(s, u32::from(i)) {
						l.byte(b' ')
							.dec(u32::from(p.w))
							.w(wd::BY)
							.dec(u32::from(p.h));
					}
					l.byte(b']');
					Look::Code
				}
				CharKind::Field(k) => {
					l.w(wd::FIELDS + k.clamp(1, 5) - 1);
					Look::Code
				}
			},
		};
		(l, look)
	}

	/// The label of a code, in brackets.
	fn code_text<S: ReadStore + ?Sized>(&self, s: &S, code: Code, l: &mut Label) {
		l.byte(b'[');
		match code {
			Code::On(f) => {
				l.w(flag_word(f)).w(wd::ON);
			}
			Code::Off(f) => {
				l.w(flag_word(f)).w(wd::OFF);
			}
			Code::Font(i) => {
				l.w(wd::FONT);
				if let Some(f) = self.doc.fonts.get(s, i) {
					l.ansi(f.name());
				}
			}
			Code::Size(half) => {
				l.w(wd::SIZE).half_points(u32::from(half));
			}
			Code::Colour(i) => {
				l.w(wd::COLOUR);
				self.colour_name(s, i, l);
			}
			Code::PageBreak => {
				l.w(wd::PAGE_BREAK);
			}
			Code::Style(n) => {
				l.w(wd::STYLE);
				l.ansi(
					crate::STYLE_NAMES
						.get(usize::from(n))
						.map_or(&[][..], |name| name.as_bytes()),
				);
			}
			Code::Align(a) => {
				l.w(wd::ALIGN).w(wd::ALIGNS + a.min(3));
			}
			Code::Spacing(n) => {
				l.w(wd::SPACING);
				match n {
					0 => l.w(wd::SINGLE),
					1 => l.byte(b'1').byte(0xAB),
					_ => l.w(wd::DOUBLE),
				};
			}
			Code::LeftIndent(v) => {
				l.w(wd::LEFT_INDENT).inches(v);
			}
			Code::RightIndent(v) => {
				l.w(wd::RIGHT_INDENT).inches(v);
			}
			Code::FirstLine(v) if v < 0 => {
				l.w(wd::HANGING).inches(-v);
			}
			Code::FirstLine(v) => {
				l.w(wd::FIRST_LINE).inches(v);
			}
			Code::Before(v) => {
				l.w(wd::BEFORE).points(v);
			}
			Code::After(v) => {
				l.w(wd::AFTER).points(v);
			}
			Code::TabSet(_) => {
				l.w(wd::TAB_SET);
			}
			Code::List {
				numbered,
				level,
				list: _,
			} => {
				l.w(if numbered { wd::NUMBER } else { wd::BULLET });
				if level > 0 {
					l.w(wd::LEVEL).dec(u32::from(level) + 1);
				}
			}
			Code::Restart => {
				l.w(wd::RESTART);
			}
		}
		l.byte(b']');
	}

	/// A colour by its VGA name when it is one of the sixteen, `Automatic` for the first entry, and `#rrggbb` otherwise.
	fn colour_name<S: ReadStore + ?Sized>(&self, s: &S, index: u8, l: &mut Label) {
		if index == 0 {
			l.w(wd::AUTOMATIC);
			return;
		}
		let Some(c) = self.doc.colours.get(s, u16::from(index)) else {
			l.byte(b'?');
			return;
		};
		let rgb = u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b);
		if let Some(i) = (0..16u8).find(|i| vga(*i) == rgb) {
			l.w(wd::COLOURS + i);
			return;
		}
		l.byte(b'#');
		for shift in [20u32, 16, 12, 8, 4, 0] {
			let nibble = ((rgb >> shift) & 15) as u8;
			l.byte(if nibble < 10 {
				b'0' + nibble
			} else {
				b'a' + nibble - 10
			});
		}
	}

	/// The long name of the token the caret stands before, for the separator (CORE-193): `Bold on`, `Font: Arial`, `Paragraph end`.
	pub fn codes_name<S: ReadStore + ?Sized>(&self, s: &S) -> Label {
		let at = self.doc.body.snap(s, self.caret);
		let slot = self.codes_slot(s);
		let Some(token) = token_at(
			&self.doc,
			&self.doc.body,
			s,
			at,
			slot,
			self.codes_style(s, at),
		) else {
			return Label::new(self.codes.words);
		};
		match token {
			Token::Char {
				kind: CharKind::Text,
				..
			} => {
				let mut l = Label::new(self.codes.words);
				l.w(wd::TEXT_WORD);
				l
			}
			Token::Char {
				kind: CharKind::ParaEnd,
				..
			} => {
				let mut l = Label::new(self.codes.words);
				l.w(wd::PARA_END);
				l
			}
			_ => self.codes_label(s, token).0.long(),
		}
	}

	/// Cuts the story into the pane's rows and calls `f` for each token that stands in rows `skip` to `skip + rows`, with the row
	/// counted from the first. `f` is told nothing about rows above `skip` and is not called for rows below the last.
	///
	/// The walk starts `rows / 2` lines above the caret's line, so the caret's row is at least the middle one when the document is
	/// long enough, and the rows above it are skipped until it is the middle one.
	pub fn codes_pane<S: ReadStore + ?Sized>(&self, s: &S, rows: usize, f: impl FnMut(&Placed)) {
		self.codes_pane_in(s, rows, CodesMetric::CELLS, f);
	}

	/// [`App::codes_pane`] in the units of `metric`.
	pub fn codes_pane_in<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		rows: usize,
		metric: CodesMetric<'_>,
		mut f: impl FnMut(&Placed),
	) {
		let Some((line, _)) = self.caret_line(s) else {
			return;
		};
		let first = line.saturating_sub((rows / 2) as u32);
		// The first pass finds the caret's row, the second shows the rows round it.
		let mut caret_row = None;
		self.codes_walk(s, first, metric, &mut |p: &Placed| {
			if p.caret {
				caret_row = Some(p.row);
			}
			!p.caret
		});
		let skip = caret_row.unwrap_or(0).saturating_sub(rows / 2);
		self.codes_walk(s, first, metric, &mut |p: &Placed| {
			if p.row >= skip + rows {
				return false;
			}
			if p.row >= skip {
				f(&Placed {
					row: p.row - skip,
					col: p.col,
					w: p.w,
					text: p.text,
					at: p.at,
					slot: p.slot,
					hard: p.hard,
					look: p.look,
					caret: p.caret,
					selected: p.selected,
				});
			}
			true
		});
	}

	/// The place a click on cell (`col`, `row`) of a pane of `rows` rows puts the caret (DOS-93): before the first token whose middle is
	/// past the point, in row order, so the left half of a token is before it and the right half after it. A paragraph end or a line break
	/// has no right half, because the caret cannot go past it along the row, and a point beyond the last token is before the story's
	/// last one. Returns the position and the slot.
	pub fn codes_hit<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		rows: usize,
		metric: CodesMetric<'_>,
		col: usize,
		row: usize,
	) -> Option<(u32, u8)> {
		let mut hit = None;
		let mut last = None;
		self.codes_pane_in(s, rows, metric, |p| {
			if p.look == Look::Wrap || hit.is_some() {
				return;
			}
			last = Some((p.at, p.slot));
			// The first column past the token's left part, or past the row for a token that ends it.
			let mid = if p.hard {
				usize::MAX
			} else {
				p.col + p.w.div_ceil(2)
			};
			if (p.row, mid) > (row, col) {
				hit = Some((p.at, p.slot));
			}
		});
		hit.or(last)
	}

	/// A press in the pane: puts the caret where [`App::codes_hit`] says, extending the selection with `extend`, and keeps the slot. Returns the
	/// position, which a drag selects from.
	pub fn codes_press<S: ReadStore + ?Sized>(
		&mut self,
		s: &S,
		rows: usize,
		metric: CodesMetric<'_>,
		(col, row): (usize, usize),
		extend: bool,
	) -> Option<u32> {
		let (at, slot) = self.codes_hit(s, rows, metric, col, row)?;
		self.place_caret(s, at, extend);
		self.codes_put_slot(slot);
		Some(self.caret)
	}

	/// A drag in the pane: the selection runs from `from` to the token under the pointer.
	pub fn codes_drag<S: ReadStore + ?Sized>(
		&mut self,
		s: &S,
		rows: usize,
		metric: CodesMetric<'_>,
		(col, row): (usize, usize),
		from: u32,
	) {
		if let Some((at, slot)) = self.codes_hit(s, rows, metric, col, row) {
			self.select_range(s, from, at);
			self.codes_put_slot(slot);
		}
	}

	/// Lays out the tokens from line `first` on, row after row, calling `f` for each until it says false.
	fn codes_walk<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		first: u32,
		metric: CodesMetric<'_>,
		f: &mut dyn FnMut(&Placed) -> bool,
	) {
		let t = &self.doc.body;
		let at = t.snap(s, self.caret);
		let mut flow = Flow {
			row: 0,
			col: 0,
			caret: (at, self.codes_slot(s)),
			sel: self.selection(),
			codes_at: (at, 0),
			stop: false,
			metric,
		};
		let mut prev: Option<u32> = None;
		self.lines_from(s, first, |i, l| {
			if i < first {
				return true;
			}
			if let Some(a) = prev {
				self.codes_range(s, &mut flow, a, l.start, true, f);
			}
			prev = Some(l.start);
			!flow.stop
		});
		if !flow.stop {
			if let Some(a) = prev {
				self.codes_range(s, &mut flow, a, t.len(), false, f);
			}
		}
	}

	/// The tokens of `a..b`, a line's worth, then a soft return when the line ends at a wrap.
	fn codes_range<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		flow: &mut Flow,
		a: u32,
		b: u32,
		wrap: bool,
		f: &mut dyn FnMut(&Placed) -> bool,
	) {
		let t = &self.doc.body;
		let (Some(from), Some(to)) = (t.check(s, a), t.check(s, b)) else {
			return;
		};
		let mut hard = false;
		for_each_token(
			&self.doc,
			t,
			s,
			from,
			to,
			|p| self.codes_style(s, p),
			|token| {
				if flow.stop {
					return;
				}
				let (label, look) = self.codes_label(s, token);
				let (at, index, selected) = flow.index_of(token);
				hard = matches!(
					token,
					Token::Char {
						kind: CharKind::ParaEnd | CharKind::LineBreak,
						..
					}
				);
				flow.place(label.bytes(), look, at, index, selected, hard, f);
			},
		);
		if wrap && !hard && !flow.stop {
			let mut l = Label::new(self.codes.words);
			l.w(wd::SRT);
			flow.place(l.bytes(), Look::Wrap, from, u8::MAX, false, true, f);
		}
	}
}

/// The state of one walk of the pane: the row and column the next token goes to, where the caret is and what is selected.
struct Flow<'a> {
	metric: CodesMetric<'a>,
	row: usize,
	col: usize,
	caret: (Pos, u8),
	sel: Option<(u32, u32)>,
	/// The position of the last code placed and how many codes it has had, so the character after them knows its slot.
	codes_at: (Pos, u8),
	stop: bool,
}

impl Flow<'_> {
	/// A token's position, its index among the tokens there and whether the selection holds it: a character in `lo..hi`, a cluster
	/// strictly inside it (the clusters at its ends are outside).
	fn index_of(&mut self, token: Token) -> (Pos, u8, bool) {
		let (lo, hi) = self.sel.unwrap_or((1, 0));
		match token {
			Token::Code { at, slot, .. } => {
				self.codes_at = (at, slot + 1);
				(at, slot, at.raw() > lo && at.raw() < hi)
			}
			Token::Char { at, .. } => {
				let index = if self.codes_at.0 == at {
					self.codes_at.1
				} else {
					0
				};
				(at, index, at.raw() >= lo && at.raw() < hi)
			}
		}
	}

	/// Puts a token in the next free place of the row, or at the start of the next when it does not fit, and after a hard end of line
	/// starts the next row.
	#[allow(clippy::too_many_arguments)]
	fn place(
		&mut self,
		text: &[u8],
		look: Look,
		at: Pos,
		index: u8,
		selected: bool,
		ends_row: bool,
		f: &mut dyn FnMut(&Placed) -> bool,
	) {
		let width = self
			.metric
			.width(text, look == Look::Code)
			.min(self.metric.cap);
		if self.col > 0 && self.col + width > self.metric.cap {
			self.row += 1;
			self.col = 0;
		}
		let caret = look != Look::Wrap && self.caret == (at, index);
		let keep = f(&Placed {
			row: self.row,
			col: self.col,
			w: width,
			text,
			at: at.raw(),
			slot: index,
			hard: ends_row && look != Look::Wrap,
			look,
			caret,
			selected,
		});
		self.col += width;
		if !keep {
			self.stop = true;
		}
		if ends_row {
			self.row += 1;
			self.col = 0;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::vga;

	#[test]
	fn the_sixteen_vga_colours_are_the_standard_ones() {
		let table = [
			0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
			0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
		];
		for (i, want) in table.into_iter().enumerate() {
			assert_eq!(vga(i as u8), want, "colour {i}");
		}
	}
}
