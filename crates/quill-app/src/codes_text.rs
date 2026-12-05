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
use quill_grid::{ansi_to_cp437, COLS};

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
	/// The first cell's column.
	pub col: usize,
	/// The cells' text, CP437.
	pub text: &'a [u8],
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
}

impl Label {
	fn new() -> Label {
		Label {
			buf: [b' '; LABEL_MAX],
			n: 0,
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

	fn s(&mut self, t: &str) -> &mut Self {
		for b in t.bytes() {
			self.byte(b);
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
			self.s(".5");
		}
		self.s(" pt")
	}

	/// The label as the long name: without the brackets, and an `On` or `Off` at the end in lower case (`Bold on`).
	fn long(&self) -> Label {
		let inner = self
			.bytes()
			.strip_prefix(b"[")
			.and_then(|b| b.strip_suffix(b"]"))
			.unwrap_or(self.bytes());
		let mut out = Label::new();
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

/// The words of the six pairs.
fn flag_name(f: Flag) -> &'static str {
	match f {
		Flag::Bold => "Bold",
		Flag::Italic => "Italic",
		Flag::Underline => "Underline",
		Flag::Strike => "Strikethrough",
		Flag::Super => "Superscript",
		Flag::Sub => "Subscript",
	}
}

/// The sixteen VGA colours, by their `#rrggbb`, for the colour code's label.
const VGA: [(u32, &str); 16] = [
	(0x000000, "Black"),
	(0x0000AA, "Blue"),
	(0x00AA00, "Green"),
	(0x00AAAA, "Cyan"),
	(0xAA0000, "Red"),
	(0xAA00AA, "Magenta"),
	(0xAA5500, "Brown"),
	(0xAAAAAA, "Grey"),
	(0x555555, "Dark Grey"),
	(0x5555FF, "Light Blue"),
	(0x55FF55, "Light Green"),
	(0x55FFFF, "Light Cyan"),
	(0xFF5555, "Light Red"),
	(0xFF55FF, "Light Magenta"),
	(0xFFFF55, "Yellow"),
	(0xFFFFFF, "White"),
];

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
		let mut l = Label::new();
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
					l.s("[Tab]");
					Look::Code
				}
				CharKind::ParaEnd => {
					l.s("[HRt]");
					Look::Code
				}
				CharKind::LineBreak => {
					l.s("[Line Break]");
					Look::Code
				}
				CharKind::HardSpace => {
					l.s("[Hard Space]");
					Look::Code
				}
				CharKind::SoftHyphen => {
					l.s("[Soft Hyphen]");
					Look::Code
				}
				CharKind::Picture(i) => {
					l.s("[Picture");
					if let Some(p) = self.doc.pictures.get(s, u32::from(i)) {
						l.byte(b' ')
							.dec(u32::from(p.w))
							.s(" x ")
							.dec(u32::from(p.h));
					}
					l.byte(b']');
					Look::Code
				}
				CharKind::Field(k) => {
					l.s(match k {
						1 => "[Page Number]",
						2 => "[Page Count]",
						3 => "[Date]",
						4 => "[File Name]",
						_ => "[Time]",
					});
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
				l.s(flag_name(f)).s(" On");
			}
			Code::Off(f) => {
				l.s(flag_name(f)).s(" Off");
			}
			Code::Font(i) => {
				l.s("Font: ");
				if let Some(f) = self.doc.fonts.get(s, i) {
					l.ansi(f.name());
				}
			}
			Code::Size(half) => {
				l.s("Size: ").half_points(u32::from(half));
			}
			Code::Colour(i) => {
				l.s("Colour: ");
				self.colour_name(s, i, l);
			}
			Code::PageBreak => {
				l.s("Page Break");
			}
			Code::Style(n) => {
				l.s("Style: ");
				l.s(crate::STYLE_NAMES
					.get(usize::from(n))
					.copied()
					.unwrap_or(""));
			}
			Code::Align(a) => {
				l.s("Align: ").s(match a {
					0 => "Left",
					1 => "Centred",
					2 => "Right",
					_ => "Justified",
				});
			}
			Code::Spacing(n) => {
				l.s("Spacing: ");
				match n {
					0 => l.s("Single"),
					1 => l.s("1").byte(0xAB),
					_ => l.s("Double"),
				};
			}
			Code::LeftIndent(v) => {
				l.s("Left Indent: ").inches(v);
			}
			Code::RightIndent(v) => {
				l.s("Right Indent: ").inches(v);
			}
			Code::FirstLine(v) if v < 0 => {
				l.s("Hanging: ").inches(-v);
			}
			Code::FirstLine(v) => {
				l.s("First Line: ").inches(v);
			}
			Code::Before(v) => {
				l.s("Space Before: ").points(v);
			}
			Code::After(v) => {
				l.s("Space After: ").points(v);
			}
			Code::TabSet(_) => {
				l.s("Tab Set");
			}
			Code::List {
				numbered,
				level,
				list: _,
			} => {
				l.s(if numbered { "Number" } else { "Bullet" });
				if level > 0 {
					l.s(": Level ").dec(u32::from(level) + 1);
				}
			}
			Code::Restart => {
				l.s("Restart Numbering");
			}
		}
		l.byte(b']');
	}

	/// A colour by its VGA name when it is one of the sixteen, `Automatic` for the first entry, and `#rrggbb` otherwise.
	fn colour_name<S: ReadStore + ?Sized>(&self, s: &S, index: u8, l: &mut Label) {
		if index == 0 {
			l.s("Automatic");
			return;
		}
		let Some(c) = self.doc.colours.get(s, u16::from(index)) else {
			l.s("?");
			return;
		};
		let rgb = u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b);
		if let Some((_, name)) = VGA.iter().find(|(v, _)| *v == rgb) {
			l.s(name);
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
			return Label::new();
		};
		match token {
			Token::Char {
				kind: CharKind::Text,
				..
			} => {
				let mut l = Label::new();
				l.s("Text");
				l
			}
			Token::Char {
				kind: CharKind::ParaEnd,
				..
			} => {
				let mut l = Label::new();
				l.s("Paragraph end");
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
	pub fn codes_pane<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		rows: usize,
		mut f: impl FnMut(&Placed),
	) {
		let Some((line, _)) = self.caret_line(s) else {
			return;
		};
		let first = line.saturating_sub((rows / 2) as u32);
		// The first pass finds the caret's row, the second shows the rows round it.
		let mut caret_row = None;
		self.codes_walk(s, first, &mut |p: &Placed| {
			if p.caret {
				caret_row = Some(p.row);
			}
			!p.caret
		});
		let skip = caret_row.unwrap_or(0).saturating_sub(rows / 2);
		self.codes_walk(s, first, &mut |p: &Placed| {
			if p.row >= skip + rows {
				return false;
			}
			if p.row >= skip {
				f(&Placed {
					row: p.row - skip,
					col: p.col,
					text: p.text,
					look: p.look,
					caret: p.caret,
					selected: p.selected,
				});
			}
			true
		});
	}

	/// Lays out the tokens from line `first` on, row after row, calling `f` for each until it says false.
	fn codes_walk<S: ReadStore + ?Sized>(
		&self,
		s: &S,
		first: u32,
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
			let mut l = Label::new();
			l.s("[SRt]");
			flow.place(l.bytes(), Look::Wrap, from, u8::MAX, false, true, f);
		}
	}
}

/// The state of one walk of the pane: the row and column the next token goes to, where the caret is and what is selected.
struct Flow {
	row: usize,
	col: usize,
	caret: (Pos, u8),
	sel: Option<(u32, u32)>,
	/// The position of the last code placed and how many codes it has had, so the character after them knows its slot.
	codes_at: (Pos, u8),
	stop: bool,
}

impl Flow {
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
		let width = text.len().min(COLS);
		if self.col > 0 && self.col + width > COLS {
			self.row += 1;
			self.col = 0;
		}
		let caret = look != Look::Wrap && self.caret == (at, index);
		let keep = f(&Placed {
			row: self.row,
			col: self.col,
			text: text.get(..width).unwrap_or(&[]),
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
