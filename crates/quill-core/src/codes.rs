// Reveal Codes: the formatting of a story read as a stream of codes and characters.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Quill keeps no codes. Every run holds a full character format and every paragraph mark a full paragraph format, and this module
//! derives from them the codes a WordPerfect-style Reveal Codes pane shows (CORE-180): `[Bold On]`, `[Font: Arial]`, `[Align: Centred]`,
//! `[HRt]`. Nothing is stored, so the file formats are unchanged. The module reads a [`Doc`] and one story, knows no strings and never
//! edits: [`removal`] says what deleting a code would do, and the editor carries the plan out inside its own undo group.
//!
//! **Tokens.** A story is a sequence of tokens in story order: at each position the codes of its [`Cluster`], then the character there.
//! A caret is a position and a **slot**: the number of tokens at that position that lie before it, `0` to the cluster's length, where
//! the length itself is just before the character. A token is named the same way, `(position, index)`, and the index equal to the
//! cluster's length names the character.
//!
//! **Where codes sit** (CORE-182). The state before a position is the format of the last character before it, and a cluster is the
//! difference between that state and the format at the position, in a fixed order (see [`Code::rank`]): the Off codes, the paragraph
//! codes, the value codes, then the On codes. The mark of a non-empty paragraph takes no codes of its own, and its own format is
//! ignored, so a bold paragraph after a bold paragraph shows no Off and On round the mark; the mark of an empty paragraph is the only
//! character the paragraph has, and it counts. The base is [`BASE`] and [`PFmt::DEFAULT`], so a document typed all in Arial 11
//! starts with `[Font: Arial][Size: 11 pt]` once.
//!
//! **Paragraph codes** (CORE-183). The values of a paragraph that differ from the previous paragraph's (the first is compared with
//! [`PFmt::DEFAULT`]) show at its start and stay in force until the next one. Page break, style, list and restart show on every
//! paragraph that has them. The style is the caller's to say, because the presets live above this crate.
//!
//! The code kinds are one table, [`Code::rank`], which also gives the order of a cluster, and every code a cluster holds goes through
//! [`Cluster`]'s one push, so a filter of kinds is a test in one place.

use crate::doc::{cflag, CFmt, Doc, PFmt, StoryText};
use crate::pos::Pos;
use crate::store::ReadStore;

/// The most codes one cluster can hold: six Off, twelve paragraph, three value and six On codes cannot all apply, so thirty-two is
/// never reached, and the slot fits a `u8`.
pub const MAX_CLUSTER: usize = 32;

/// `PFmt.flags` bit: bullet.
const BULLET: u16 = 1;
/// `PFmt.flags` bit: page break before.
const BREAK: u16 = 2;
/// `PFmt.flags` bit: numbered.
const NUMBER: u16 = 4;
/// `PFmt.flags` bit: restart numbering.
const RESTART: u16 = 8;

/// The format a story starts from: the default of every document, Times New Roman 12 point in the automatic colour with nothing
/// switched on (the format `Doc::init` makes first, and what an RTF file means before it says anything). Format 0 of a document read
/// from a file is the first format its reader met, a bold title for one, which would hide the title's bold behind a base that has it.
pub const BASE: CFmt = CFmt {
	font: 0,
	size: 24,
	colour: 0,
	vpos: 0,
	flags: 0,
};

/// A character attribute that comes in pairs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Flag {
	/// Bold.
	Bold,
	/// Italic.
	Italic,
	/// Underline.
	Underline,
	/// Strikethrough.
	Strike,
	/// Superscript (`CFmt.vpos` 1).
	Super,
	/// Subscript (`CFmt.vpos` 2).
	Sub,
}

impl Flag {
	/// The order Off codes take in a cluster.
	pub const OFF_ORDER: [Flag; 6] = [
		Flag::Sub,
		Flag::Super,
		Flag::Strike,
		Flag::Underline,
		Flag::Italic,
		Flag::Bold,
	];

	/// The order On codes take in a cluster.
	pub const ON_ORDER: [Flag; 6] = [
		Flag::Bold,
		Flag::Italic,
		Flag::Underline,
		Flag::Strike,
		Flag::Super,
		Flag::Sub,
	];

	/// True when `cf` has the attribute.
	pub const fn is_on(self, cf: CFmt) -> bool {
		match self {
			Flag::Bold => cf.flags & cflag::BOLD != 0,
			Flag::Italic => cf.flags & cflag::ITALIC != 0,
			Flag::Underline => cf.flags & cflag::UNDERLINE != 0,
			Flag::Strike => cf.flags & cflag::STRIKE != 0,
			Flag::Super => cf.vpos == 1,
			Flag::Sub => cf.vpos == 2,
		}
	}

	/// `cf` with the attribute on or off. Switching superscript or subscript off gives the normal position, and only when that
	/// is the position `cf` has.
	pub const fn set(self, cf: CFmt, on: bool) -> CFmt {
		let bit = match self {
			Flag::Bold => cflag::BOLD,
			Flag::Italic => cflag::ITALIC,
			Flag::Underline => cflag::UNDERLINE,
			Flag::Strike => cflag::STRIKE,
			Flag::Super | Flag::Sub => 0,
		};
		let mut out = cf;
		if bit != 0 {
			out.flags = if on { cf.flags | bit } else { cf.flags & !bit };
			return out;
		}
		let value = if matches!(self, Flag::Super) { 1 } else { 2 };
		if on {
			out.vpos = value;
		} else if cf.vpos == value {
			out.vpos = 0;
		}
		out
	}
}

/// One code.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Code {
	/// A paired attribute starts.
	On(Flag),
	/// A paired attribute ends.
	Off(Flag),
	/// The font changes to this entry of the font table.
	Font(u16),
	/// The size changes, in half points.
	Size(u16),
	/// The colour changes to this entry of the colour table.
	Colour(u8),
	/// The paragraph starts a page.
	PageBreak,
	/// The paragraph matches this preset (never Normal, 0).
	Style(u8),
	/// The alignment changes (`PFmt.align`).
	Align(u8),
	/// The line spacing changes (`PFmt.spacing`).
	Spacing(u8),
	/// The left indent changes, in twips.
	LeftIndent(i32),
	/// The right indent changes, in twips.
	RightIndent(i32),
	/// The first-line indent changes, in twips (negative is hanging).
	FirstLine(i32),
	/// The space before changes, in twips.
	Before(i32),
	/// The space after changes, in twips.
	After(i32),
	/// The tab set changes to this entry of the tab set table (`NO_TABS` for the default stops).
	TabSet(u16),
	/// The paragraph is a list item.
	List {
		/// Numbered rather than bulleted.
		numbered: bool,
		/// The list definition.
		list: u16,
		/// The level, 0 to 8.
		level: u8,
	},
	/// The paragraph restarts the numbering.
	Restart,
}

impl Code {
	/// The place of the code in a cluster, and the one table of what there is: the Off codes (0 to 5), the paragraph codes (6 to 17),
	/// the value codes (18 to 20) and the On codes (21 to 26). A cluster holds its codes in strictly rising rank.
	pub fn rank(self) -> u8 {
		fn index(order: &[Flag; 6], f: Flag) -> u8 {
			order.iter().position(|x| *x == f).map_or(0, |i| i as u8)
		}
		match self {
			Code::Off(f) => index(&Flag::OFF_ORDER, f),
			Code::PageBreak => 6,
			Code::Style(_) => 7,
			Code::Align(_) => 8,
			Code::Spacing(_) => 9,
			Code::LeftIndent(_) => 10,
			Code::RightIndent(_) => 11,
			Code::FirstLine(_) => 12,
			Code::Before(_) => 13,
			Code::After(_) => 14,
			Code::TabSet(_) => 15,
			Code::List { .. } => 16,
			Code::Restart => 17,
			Code::Font(_) => 18,
			Code::Size(_) => 19,
			Code::Colour(_) => 20,
			Code::On(f) => 21 + index(&Flag::ON_ORDER, f),
		}
	}

	/// True for the codes that describe the paragraph rather than the characters.
	pub fn is_paragraph(self) -> bool {
		matches!(self.rank(), 6..=17)
	}
}

/// What a character token is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CharKind {
	/// An ordinary character.
	Text,
	/// A tab (0x09).
	Tab,
	/// A paragraph end (0x0D).
	ParaEnd,
	/// A line break (0x0B).
	LineBreak,
	/// A non-breaking space (U+00A0).
	HardSpace,
	/// A soft hyphen (U+00AD).
	SoftHyphen,
	/// A picture, by its index in the document's pictures.
	Picture(u16),
	/// A field: 1 page number, 2 page count, 3 date, 4 file name, 5 time.
	Field(u8),
}

/// One token of a story.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Token {
	/// A code, the `slot`th token at `at` (counting from 0).
	Code {
		/// Where its cluster sits.
		at: Pos,
		/// Its index in the cluster.
		slot: u8,
		/// The code.
		code: Code,
	},
	/// The character at `at`.
	Char {
		/// Where it is.
		at: Pos,
		/// What it is.
		kind: CharKind,
		/// The character; U+0001 for a picture or a field.
		ch: char,
	},
}

/// The kind of a character.
fn kind_of(c: char) -> CharKind {
	match c {
		'\t' => CharKind::Tab,
		'\r' => CharKind::ParaEnd,
		'\u{B}' => CharKind::LineBreak,
		'\u{A0}' => CharKind::HardSpace,
		'\u{AD}' => CharKind::SoftHyphen,
		_ => CharKind::Text,
	}
}

/// The kind of the character at `pos`, or `None` at the end of the story.
pub fn char_kind<S: ReadStore + ?Sized>(story: &StoryText, s: &S, pos: Pos) -> Option<CharKind> {
	if let Some(v) = story.object_at(s, pos.raw()) {
		return Some(match v >> 16 {
			0 => CharKind::Picture((v & 0xFFFF) as u16),
			k => CharKind::Field(k.min(255) as u8),
		});
	}
	story.char_at(s, pos).map(kind_of)
}

/// The codes at one position, in the order of [`Code::rank`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Cluster {
	codes: [Code; MAX_CLUSTER],
	len: u8,
}

/// What a paragraph's first cluster needs to know about its paragraph.
#[derive(Copy, Clone)]
struct ParaIn {
	prev: PFmt,
	cur: PFmt,
	style: Option<u8>,
}

impl Cluster {
	/// No codes.
	pub const EMPTY: Cluster = Cluster {
		codes: [Code::Restart; MAX_CLUSTER],
		len: 0,
	};

	/// The single place a code enters a cluster, so a filter of kinds goes here.
	fn push(&mut self, code: Code) {
		if let Some(slot) = self.codes.get_mut(usize::from(self.len)) {
			*slot = code;
			self.len += 1;
		}
	}

	/// The cluster at `pos`. `style` is the preset of the paragraph that starts at `pos` (the caller's to say, and ignored when `pos`
	/// is not a paragraph start); `None` and `Some(0)` both mean Normal. The end of the story has no codes.
	pub fn at<S: ReadStore + ?Sized>(
		doc: &Doc,
		story: &StoryText,
		s: &S,
		pos: Pos,
		style: Option<u8>,
	) -> Cluster {
		let cx = Ctx { doc, t: story, s };
		let Some(c) = story.char_at(s, pos) else {
			return Cluster::EMPTY;
		};
		let before = cx.state_before(pos);
		let starts = cx.at_para_start(pos);
		let now = if skipped(c, starts) {
			before
		} else {
			cx.cfmt(pos)
		};
		let para = starts.then(|| {
			let (cur, _) = cx.para_pf(pos);
			ParaIn {
				prev: cx.prev_pf(pos),
				cur,
				style,
			}
		});
		build(before, now, para)
	}

	/// How many codes.
	pub fn len(&self) -> usize {
		usize::from(self.len)
	}

	/// True when there are none.
	pub fn is_empty(&self) -> bool {
		self.len == 0
	}

	/// The `i`th code.
	pub fn get(&self, i: usize) -> Option<Code> {
		if i < self.len() {
			self.codes.get(i).copied()
		} else {
			None
		}
	}

	/// The codes, in order.
	pub fn as_slice(&self) -> &[Code] {
		self.codes.get(..self.len()).unwrap_or(&[])
	}

	/// The character format that applying the first `k` codes to `before` gives: what text typed after the `k`th code takes
	/// (CORE-187). Paragraph codes change nothing here.
	pub fn state_after(&self, k: usize, before: CFmt) -> CFmt {
		let mut cf = before;
		for code in self.as_slice().iter().take(k) {
			cf = match *code {
				Code::On(f) => f.set(cf, true),
				Code::Off(f) => f.set(cf, false),
				Code::Font(font) => CFmt { font, ..cf },
				Code::Size(size) => CFmt { size, ..cf },
				Code::Colour(colour) => CFmt { colour, ..cf },
				_ => cf,
			};
		}
		cf
	}
}

/// The cluster that takes the state `before` to `now`, with the paragraph codes when it starts a paragraph.
fn build(before: CFmt, now: CFmt, para: Option<ParaIn>) -> Cluster {
	let mut c = Cluster::EMPTY;
	for f in Flag::OFF_ORDER {
		if f.is_on(before) && !f.is_on(now) {
			c.push(Code::Off(f));
		}
	}
	if let Some(p) = para {
		let (prev, cur) = (p.prev, p.cur);
		if cur.flags & BREAK != 0 {
			c.push(Code::PageBreak);
		}
		if let Some(n) = p.style.filter(|n| *n != 0) {
			c.push(Code::Style(n));
		}
		if cur.align != prev.align {
			c.push(Code::Align(cur.align));
		}
		if cur.spacing != prev.spacing {
			c.push(Code::Spacing(cur.spacing));
		}
		if cur.left != prev.left {
			c.push(Code::LeftIndent(cur.left));
		}
		if cur.right != prev.right {
			c.push(Code::RightIndent(cur.right));
		}
		if cur.first != prev.first {
			c.push(Code::FirstLine(cur.first));
		}
		if cur.before != prev.before {
			c.push(Code::Before(cur.before));
		}
		if cur.after != prev.after {
			c.push(Code::After(cur.after));
		}
		if cur.tabset != prev.tabset {
			c.push(Code::TabSet(cur.tabset));
		}
		if cur.flags & (BULLET | NUMBER) != 0 {
			c.push(Code::List {
				numbered: cur.flags & BULLET == 0,
				list: cur.list,
				level: cur.level,
			});
		}
		if cur.flags & RESTART != 0 {
			c.push(Code::Restart);
		}
	}
	if now.font != before.font {
		c.push(Code::Font(now.font));
	}
	if now.size != before.size {
		c.push(Code::Size(now.size));
	}
	if now.colour != before.colour {
		c.push(Code::Colour(now.colour));
	}
	for f in Flag::ON_ORDER {
		if f.is_on(now) && !f.is_on(before) {
			c.push(Code::On(f));
		}
	}
	c
}

/// True when the character `c` is the mark of a paragraph that has text (`starts` says whether it starts its paragraph), so it
/// carries no codes and its own format is ignored.
fn skipped(c: char, starts: bool) -> bool {
	c == '\r' && !starts
}

/// Reads of one story, shared by every function below.
struct Ctx<'a, S: ReadStore + ?Sized> {
	doc: &'a Doc,
	t: &'a StoryText,
	s: &'a S,
}

impl<S: ReadStore + ?Sized> Ctx<'_, S> {
	/// The character format stored with the character at `pos`.
	fn cfmt(&self, pos: Pos) -> CFmt {
		self.t
			.cfmt_at(self.s, pos.raw())
			.and_then(|i| self.doc.cfmts.get(self.s, i))
			.unwrap_or(BASE)
	}

	/// True when `pos` is the first position of a paragraph.
	fn at_para_start(&self, pos: Pos) -> bool {
		self.t
			.prev(self.s, pos)
			.is_none_or(|q| self.t.char_at(self.s, q) == Some('\r'))
	}

	/// The format of the story just before `pos`: the last character that counts, or [`BASE`] at the start.
	fn state_before(&self, pos: Pos) -> CFmt {
		let mut at = pos;
		// A mark of a non-empty paragraph is skipped, and the character before it is not a mark, so two steps at most.
		for _ in 0..2 {
			let Some(q) = self.t.prev(self.s, at) else {
				return BASE;
			};
			let c = self.t.char_at(self.s, q);
			if c == Some('\r') && !self.at_para_start(q) {
				at = q;
				continue;
			}
			return self.cfmt(q);
		}
		BASE
	}

	/// The format the character at `pos` is shown with: its own, or the state before it for a skipped mark.
	fn fmt_at(&self, pos: Pos) -> CFmt {
		let starts = self.at_para_start(pos);
		match self.t.char_at(self.s, pos) {
			Some(c) if !skipped(c, starts) => self.cfmt(pos),
			_ => self.state_before(pos),
		}
	}

	/// The paragraph format on the mark at `mark`.
	fn mark_pf(&self, mark: Pos) -> PFmt {
		self.t
			.pfmt_at(self.s, mark.raw())
			.and_then(|i| self.doc.pfmts.get(self.s, i))
			.unwrap_or(PFmt::DEFAULT)
	}

	/// `lo`, or the mark just before it when that is the mark of a paragraph that has text: its stored format is not shown and a
	/// selection can put it in step with the text after it, so a change that starts at `lo` starts there, and the runs merge again.
	fn reach(&self, lo: Pos) -> Pos {
		match self.t.prev(self.s, lo) {
			Some(q) if self.t.char_at(self.s, q) == Some('\r') && !self.at_para_start(q) => q,
			_ => lo,
		}
	}

	/// `hi`, or the mark just before it when that is the mark of a paragraph that has text and its stored format is the next
	/// character's: the mark belongs with the text after it, so the change leaves it alone and the runs stay merged.
	fn trim(&self, hi: Pos) -> Pos {
		match self.t.prev(self.s, hi) {
			Some(m)
				if self.t.char_at(self.s, m) == Some('\r')
					&& !self.at_para_start(m)
					&& hi < self.t.end()
					&& self.t.cfmt_at(self.s, m.raw()) == self.t.cfmt_at(self.s, hi.raw()) =>
			{
				m
			}
			_ => hi,
		}
	}

	/// The format of the paragraph starting at `start`, and the position after its mark (the end of the story when it has none).
	fn para_pf(&self, start: Pos) -> (PFmt, Pos) {
		for (p, c) in self.t.chars(self.s, start..self.t.end()) {
			if c == '\r' {
				let after = self.t.next(self.s, p).unwrap_or(self.t.end());
				return (self.mark_pf(p), after);
			}
		}
		(PFmt::DEFAULT, self.t.end())
	}

	/// The format of the paragraph before the one that starts at `start`; the default for the first.
	fn prev_pf(&self, start: Pos) -> PFmt {
		self.t
			.prev(self.s, start)
			.map_or(PFmt::DEFAULT, |m| self.mark_pf(m))
	}
}

/// Calls `f` for every token in `from..to`, in story order: each position's codes, then its character. `style` gives the preset of
/// the paragraph that starts at a position. A story's tokens are the same whatever the range, apart from the first position's
/// state, which is read from the text before it.
pub fn for_each_token<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	from: Pos,
	to: Pos,
	style: impl Fn(Pos) -> Option<u8>,
	mut f: impl FnMut(Token),
) {
	let cx = Ctx { doc, t: story, s };
	let mut before = cx.state_before(from);
	let mut starts = cx.at_para_start(from);
	// The previous paragraph's format, kept as the walk crosses each mark; the first paragraph of the walk reads it directly.
	let mut prev_pf = if starts {
		cx.prev_pf(from)
	} else {
		PFmt::DEFAULT
	};
	for (at, c) in story.chars(s, from..to) {
		let skipped = skipped(c, starts);
		let now = if skipped { before } else { cx.cfmt(at) };
		let para = starts.then(|| ParaIn {
			prev: prev_pf,
			cur: cx.para_pf(at).0,
			style: style(at),
		});
		let cluster = build(before, now, para);
		for (i, code) in cluster.as_slice().iter().enumerate() {
			f(Token::Code {
				at,
				slot: i as u8,
				code: *code,
			});
		}
		f(Token::Char {
			at,
			kind: char_kind(story, s, at).unwrap_or(CharKind::Text),
			ch: c,
		});
		before = now;
		if c == '\r' {
			prev_pf = cx.mark_pf(at);
		}
		starts = c == '\r';
	}
}

/// The character format of the story just before `pos`, the state a cluster at `pos` starts from: with [`Cluster::state_after`] it
/// gives the format that text typed at a slot takes (CORE-187).
pub fn state_before<S: ReadStore + ?Sized>(doc: &Doc, story: &StoryText, s: &S, pos: Pos) -> CFmt {
	Ctx { doc, t: story, s }.state_before(pos)
}

/// The token at `(at, slot)`: a code when `slot` is below the cluster's length, the character when it is equal.
pub fn token_at<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: Option<u8>,
) -> Option<Token> {
	let cluster = Cluster::at(doc, story, s, at, style);
	if let Some(code) = cluster.get(usize::from(slot)) {
		return Some(Token::Code { at, slot, code });
	}
	if usize::from(slot) != cluster.len() {
		return None;
	}
	let ch = story.char_at(s, at)?;
	Some(Token::Char {
		at,
		kind: char_kind(story, s, at)?,
		ch,
	})
}

/// The caret after stepping over one token to the right of `(at, slot)`; `None` at the end of the story.
pub fn step_right<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: impl Fn(Pos) -> Option<u8>,
) -> Option<(Pos, u8)> {
	let len = Cluster::at(doc, story, s, at, style(at)).len();
	if usize::from(slot) < len {
		return Some((at, slot + 1));
	}
	story.next(s, at).map(|q| (q, 0))
}

/// The caret after stepping over one token to the left of `(at, slot)`; `None` at the start of the story.
pub fn step_left<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: impl Fn(Pos) -> Option<u8>,
) -> Option<(Pos, u8)> {
	if slot > 0 {
		let len = Cluster::at(doc, story, s, at, style(at)).len();
		return Some((at, slot.saturating_sub(1).min(len as u8)));
	}
	let q = story.prev(s, at)?;
	let len = Cluster::at(doc, story, s, q, style(q)).len();
	Some((q, len as u8))
}

/// What a code governs: the stretch from it to the next change of its attribute (CORE-186).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Extent {
	/// The characters `lo..hi`, marks included. A pair's extent is its whole stretch from either code; a value code's runs to the
	/// next change of the value.
	Chars {
		/// The first character.
		lo: Pos,
		/// The position after the last (or the end of the story).
		hi: Pos,
	},
	/// The whole paragraphs from the one starting at `first` up to the start of the next paragraph that changes the value
	/// (or the end of the story).
	Paras {
		/// The start of the first paragraph.
		first: Pos,
		/// The start of the paragraph after the last.
		end: Pos,
	},
	/// The one paragraph starting at `start`: page break, style, list and restart.
	Para {
		/// Its start.
		start: Pos,
	},
	/// The one character at `at`.
	Char {
		/// Where it is.
		at: Pos,
	},
}

/// What to do to the character format of every run in a stretch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CharChange {
	/// Switch the attribute off (the normal position for superscript and subscript).
	Off(Flag),
	/// Take this font.
	Font(u16),
	/// Take this size.
	Size(u16),
	/// Take this colour.
	Colour(u8),
}

impl CharChange {
	/// `cf` with the change made.
	pub const fn apply(self, cf: CFmt) -> CFmt {
		match self {
			CharChange::Off(f) => f.set(cf, false),
			CharChange::Font(font) => CFmt { font, ..cf },
			CharChange::Size(size) => CFmt { size, ..cf },
			CharChange::Colour(colour) => CFmt { colour, ..cf },
		}
	}
}

/// What to do to the paragraph format of every paragraph in a stretch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ParaChange {
	/// Take this alignment.
	Align(u8),
	/// Take this line spacing.
	Spacing(u8),
	/// Take this left indent.
	LeftIndent(i32),
	/// Take this right indent.
	RightIndent(i32),
	/// Take this first-line indent.
	FirstLine(i32),
	/// Take this space before.
	Before(i32),
	/// Take this space after.
	After(i32),
	/// Take this tab set.
	TabSet(u16),
}

impl ParaChange {
	/// `pf` with the change made.
	pub const fn apply(self, pf: PFmt) -> PFmt {
		match self {
			ParaChange::Align(align) => PFmt { align, ..pf },
			ParaChange::Spacing(spacing) => PFmt { spacing, ..pf },
			ParaChange::LeftIndent(left) => PFmt { left, ..pf },
			ParaChange::RightIndent(right) => PFmt { right, ..pf },
			ParaChange::FirstLine(first) => PFmt { first, ..pf },
			ParaChange::Before(before) => PFmt { before, ..pf },
			ParaChange::After(after) => PFmt { after, ..pf },
			ParaChange::TabSet(tabset) => PFmt { tabset, ..pf },
		}
	}

	/// The same change with the value `pf` has: what the paragraph holds of the attribute this change sets.
	const fn of(self, pf: PFmt) -> ParaChange {
		match self {
			ParaChange::Align(_) => ParaChange::Align(pf.align),
			ParaChange::Spacing(_) => ParaChange::Spacing(pf.spacing),
			ParaChange::LeftIndent(_) => ParaChange::LeftIndent(pf.left),
			ParaChange::RightIndent(_) => ParaChange::RightIndent(pf.right),
			ParaChange::FirstLine(_) => ParaChange::FirstLine(pf.first),
			ParaChange::Before(_) => ParaChange::Before(pf.before),
			ParaChange::After(_) => ParaChange::After(pf.after),
			ParaChange::TabSet(_) => ParaChange::TabSet(pf.tabset),
		}
	}
}

/// The plan for deleting a token. A plan, not an edit: the editor carries it out inside one undo group, with the range forms of its
/// character and paragraph commands, so the caret, the modified flag and the layout stay where they are.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Removal {
	/// Give every run in `lo..hi` the change. The range is the extent, moved by the stored format of the marks of non-empty
	/// paragraphs at its two ends, which is never shown: `lo` is the mark just before the extent, and `hi` the mark that ends it
	/// when it belongs with the text after it, so the runs stay merged as they were.
	Chars {
		/// The first character.
		lo: Pos,
		/// The position after the last.
		hi: Pos,
		/// The change to each run's format.
		change: CharChange,
	},
	/// Give every paragraph from the one starting at `first` to the one before `end` the change.
	Paras {
		/// The start of the first paragraph.
		first: Pos,
		/// The start of the paragraph after the last.
		end: Pos,
		/// The change to each paragraph's format: the previous paragraph's value.
		change: ParaChange,
	},
	/// Clear this bit of `PFmt.flags` on the paragraph starting at `para` (page break, restart).
	ParaFlag {
		/// The paragraph's start.
		para: Pos,
		/// The bit.
		bit: u16,
	},
	/// Take the paragraph starting at `para` out of its list, as Backspace at its start does.
	EndList {
		/// The paragraph's start.
		para: Pos,
	},
	/// Apply the Normal preset to the paragraph starting at `para`, as the style box does.
	Normal {
		/// The paragraph's start.
		para: Pos,
	},
	/// Delete the character at `at` by Delete's own rules (the join at a paragraph end, a picture, a field).
	Char {
		/// Where it is.
		at: Pos,
	},
}

/// The plan for the token `(at, slot)` and the extent it governs, `None` when there is no such token.
fn plan<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: Option<u8>,
) -> Option<(Extent, Removal)> {
	let cluster = Cluster::at(doc, story, s, at, style);
	let Some(code) = cluster.get(usize::from(slot)) else {
		story.char_at(s, at)?;
		return (usize::from(slot) == cluster.len())
			.then_some((Extent::Char { at }, Removal::Char { at }));
	};
	let cx = Ctx { doc, t: story, s };
	let chars = |lo: Pos, hi: Pos, change: CharChange| {
		Some((
			Extent::Chars { lo, hi },
			Removal::Chars {
				lo: cx.reach(lo),
				hi: cx.trim(hi),
				change,
			},
		))
	};
	let para = |start: Pos, removal: Removal| Some((Extent::Para { start }, removal));
	match code {
		Code::On(f) => {
			let mut hi = story.end();
			for (q, _) in story.chars(s, story.next(s, at)?..story.end()) {
				if !f.is_on(cx.fmt_at(q)) {
					hi = q;
					break;
				}
			}
			chars(at, hi, CharChange::Off(f))
		}
		Code::Off(f) => {
			let mut lo = at;
			while let Some(q) = story.prev(s, lo) {
				if !f.is_on(cx.fmt_at(q)) {
					break;
				}
				lo = q;
			}
			chars(lo, at, CharChange::Off(f))
		}
		Code::Font(_) | Code::Size(_) | Code::Colour(_) => {
			let before = cx.state_before(at);
			let here = cx.fmt_at(at);
			let (same, change): (fn(CFmt, CFmt) -> bool, CharChange) = match code {
				Code::Font(_) => (|a, b| a.font == b.font, CharChange::Font(before.font)),
				Code::Size(_) => (|a, b| a.size == b.size, CharChange::Size(before.size)),
				_ => (
					|a, b| a.colour == b.colour,
					CharChange::Colour(before.colour),
				),
			};
			let mut hi = story.end();
			for (q, _) in story.chars(s, story.next(s, at)?..story.end()) {
				if !same(cx.fmt_at(q), here) {
					hi = q;
					break;
				}
			}
			chars(at, hi, change)
		}
		Code::PageBreak => para(
			at,
			Removal::ParaFlag {
				para: at,
				bit: BREAK,
			},
		),
		Code::Restart => para(
			at,
			Removal::ParaFlag {
				para: at,
				bit: RESTART,
			},
		),
		Code::Style(_) => para(at, Removal::Normal { para: at }),
		Code::List { .. } => para(at, Removal::EndList { para: at }),
		Code::Align(_)
		| Code::Spacing(_)
		| Code::LeftIndent(_)
		| Code::RightIndent(_)
		| Code::FirstLine(_)
		| Code::Before(_)
		| Code::After(_)
		| Code::TabSet(_) => {
			let prev = cx.prev_pf(at);
			let change = match code {
				Code::Align(_) => ParaChange::Align(prev.align),
				Code::Spacing(_) => ParaChange::Spacing(prev.spacing),
				Code::LeftIndent(_) => ParaChange::LeftIndent(prev.left),
				Code::RightIndent(_) => ParaChange::RightIndent(prev.right),
				Code::FirstLine(_) => ParaChange::FirstLine(prev.first),
				Code::Before(_) => ParaChange::Before(prev.before),
				Code::After(_) => ParaChange::After(prev.after),
				_ => ParaChange::TabSet(prev.tabset),
			};
			// The extent runs to the next paragraph whose value differs from the one before it.
			let (mut last, mut next) = cx.para_pf(at);
			let mut end = story.end();
			while next < story.end() {
				let (pf, after) = cx.para_pf(next);
				if change.of(last) != change.of(pf) {
					end = next;
					break;
				}
				last = pf;
				next = after;
			}
			Some((
				Extent::Paras { first: at, end },
				Removal::Paras {
					first: at,
					end,
					change,
				},
			))
		}
	}
}

/// What the token `(at, slot)` governs (CORE-186), or `None` when there is no such token. `style` is the preset of the paragraph
/// starting at `at`, as for [`Cluster::at`].
pub fn extent<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: Option<u8>,
) -> Option<Extent> {
	plan(doc, story, s, at, slot, style).map(|(e, _)| e)
}

/// The plan for deleting the token `(at, slot)` (CORE-186), or `None` when there is no such token. Deleting either code of a pair, or
/// a value code, gives its extent the value it had before the code; a paragraph value code gives the paragraphs of its extent the
/// previous paragraph's value; a per-paragraph code clears that property of its paragraph; a character is deleted as Delete does.
pub fn removal<S: ReadStore + ?Sized>(
	doc: &Doc,
	story: &StoryText,
	s: &S,
	at: Pos,
	slot: u8,
	style: Option<u8>,
) -> Option<Removal> {
	plan(doc, story, s, at, slot, style).map(|(_, r)| r)
}
