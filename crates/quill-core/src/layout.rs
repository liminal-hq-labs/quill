// Layout: the Measure trait, line breaking and pagination, all in integer device units.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::doc::{cflag, CFmt, Doc, Font, PFmt, StoryKind, MAX_STOPS, NO_TABS};
use crate::store::ReadStore;
use crate::text::Piece;
use quill_text::utf8::{first_1252, seq_len};

/// Bytes of a piece read at a time.
const BLOCK: usize = 64;

/// Reads the next block of the trimmed piece `p` from `done` into `buf` and returns how many bytes of it to take. Whole characters only:
/// when the block ends inside one, it stops before it and the next block starts there (a piece never ends inside a character).
#[inline(never)]
fn block<S: ReadStore + ?Sized>(
	text: &crate::doc::StoryText,
	s: &S,
	p: &Piece,
	done: u32,
	buf: &mut [u8; BLOCK],
) -> usize {
	let left = p.len - done;
	let take = (left as usize).min(BLOCK);
	if let Some(b) = buf.get_mut(..take) {
		text.read_piece(s, p, done, b);
	}
	if take as u32 == left {
		return take;
	}
	// Look back over at most three bytes for the start of a character the block cuts.
	for back in 1..=3usize {
		let Some(at) = take.checked_sub(back) else {
			break;
		};
		let Some(&b) = buf.get(at) else {
			break;
		};
		if b & 0xC0 != 0x80 {
			return if at + seq_len(b) > take { at } else { take };
		}
	}
	take
}

/// The Windows-1252 byte of the character at `buf[i..take]` (the byte itself for ASCII) and the bytes it takes.
#[inline(always)]
fn decode(buf: &[u8; BLOCK], i: usize, take: usize) -> (u8, usize) {
	let b = buf.get(i).copied().unwrap_or(0);
	if b < 0x80 {
		(b, 1)
	} else {
		first_1252(buf.get(i..take).unwrap_or(&[]))
	}
}

/// Number of characters a width table covers: ANSI 0x20 to 0xFF.
pub const GLYPHS: usize = 224;

/// A font as layout asks for it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FontRef {
	/// Face name.
	pub face: [u8; 31],
	/// Length of the face name.
	pub face_len: u8,
	/// Family, as in the font table.
	pub family: u8,
	/// Size in half points (already reduced for superscript and subscript).
	pub size: u16,
	/// `cflag` bold and italic bits.
	pub flags: u16,
}

/// Vertical metrics of a font, in device units.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FontMetrics {
	/// Above the baseline.
	pub ascent: i32,
	/// Below the baseline.
	pub descent: i32,
	/// External leading.
	pub leading: i32,
}

/// What layout needs from a device: its resolution and its fonts.
pub trait Measure {
	/// Device units per inch across and down: 300 × 300 for a laser printer, 96 × 96 for a VGA screen, 10 × 6 for a text screen.
	fn resolution(&self) -> (u16, u16);
	/// Ascent, descent and external leading of a font, in device units.
	fn metrics(&mut self, font: &FontRef) -> FontMetrics;
	/// Advance widths of ANSI characters 0x20 to 0xFF, in device units.
	fn widths(&mut self, font: &FontRef, out: &mut [u16; GLYPHS]);
}

#[derive(Copy, Clone)]
struct Entry {
	key: FontRef,
	widths: [u16; GLYPHS],
	metrics: FontMetrics,
	used: u32,
}

/// The widths and metrics of the eight fonts used most recently.
pub struct FontCache {
	ents: [Option<Entry>; 8],
	tick: u32,
}

impl Default for FontCache {
	fn default() -> Self {
		Self::new()
	}
}

impl FontCache {
	/// An empty cache.
	pub const fn new() -> Self {
		FontCache {
			ents: [None; 8],
			tick: 0,
		}
	}

	/// The slot holding `key`, asking the measure when it is not cached.
	fn slot<M: Measure + ?Sized>(&mut self, m: &mut M, key: &FontRef) -> usize {
		self.tick += 1;
		let mut oldest = (0usize, u32::MAX);
		for (i, e) in self.ents.iter_mut().enumerate() {
			match e {
				Some(e) if e.key == *key => {
					e.used = self.tick;
					return i;
				}
				Some(e) => {
					if e.used < oldest.1 {
						oldest = (i, e.used);
					}
				}
				None => {
					oldest = (i, 0);
				}
			}
		}
		let mut widths = [0u16; GLYPHS];
		m.widths(key, &mut widths);
		let metrics = m.metrics(key);
		if let Some(slot) = self.ents.get_mut(oldest.0) {
			*slot = Some(Entry {
				key: *key,
				widths,
				metrics,
				used: self.tick,
			});
		}
		oldest.0
	}

	fn width(&self, slot: usize, ch: u8) -> i32 {
		let i = usize::from(ch.saturating_sub(0x20));
		self.ents
			.get(slot)
			.and_then(|e| e.as_ref())
			.and_then(|e| e.widths.get(i))
			.map_or(0, |w| i32::from(*w))
	}

	fn metrics(&self, slot: usize) -> FontMetrics {
		self.ents
			.get(slot)
			.and_then(|e| e.as_ref())
			.map_or(FontMetrics::default(), |e| e.metrics)
	}
}

/// One tab stop in device units, measured from the left margin.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Stop {
	/// Position.
	pub x: i32,
	/// 0 left, 1 centre, 2 right, 3 decimal.
	pub kind: u8,
	/// 0 none, 1 dots, 2 hyphens, 3 underline.
	pub leader: u8,
}

/// A paragraph's tab stops and the default step that applies past the last one.
#[derive(Copy, Clone, Debug)]
pub struct Stops {
	/// Stops set.
	pub n: usize,
	/// The stops, in position order.
	pub set: [Stop; MAX_STOPS],
	/// The default step, in device units (every half inch).
	pub step: i32,
}

impl Stops {
	/// The stops of paragraph format `pf`, converted at `rx` units per inch.
	pub fn for_para<S: ReadStore + ?Sized>(doc: &Doc, s: &S, pf: &PFmt, rx: u16) -> Stops {
		let mut st = Stops {
			n: 0,
			set: [Stop::default(); MAX_STOPS],
			step: to_units(720, rx).max(1),
		};
		if pf.tabset != NO_TABS {
			if let Some(ts) = doc.tabsets.get(s, pf.tabset) {
				for (i, t) in ts.stops.iter().take(usize::from(ts.count)).enumerate() {
					if let Some(slot) = st.set.get_mut(i) {
						*slot = Stop {
							x: to_units(t.pos, rx),
							kind: t.kind,
							leader: t.leader,
						};
						st.n = i + 1;
					}
				}
			}
		}
		st
	}

	/// The first stop after `cur` (units from the margin): a set stop, or a default left stop.
	pub fn next(&self, cur: i32) -> Stop {
		for st in self.set.iter().take(self.n) {
			if st.x > cur {
				return *st;
			}
		}
		let last = self.set.get(self.n.wrapping_sub(1)).map_or(0, |s| s.x);
		let from = cur.max(last);
		Stop {
			x: (from / self.step + 1) * self.step,
			kind: 0,
			leader: 0,
		}
	}
}

/// How far a tab at `cur` advances to reach `stop`, given the width of the text that follows it up to the next tab (`seg`) and
/// the part of it before a decimal point (`dec`). A left stop advances to the stop; the others hold the segment back so that it
/// ends, centres or lines up on the stop, and advance nothing when it is wider than the room.
pub fn tab_advance(stop: &Stop, cur: i32, seg: i32, dec: i32) -> i32 {
	match stop.kind {
		1 => (stop.x - seg / 2 - cur).max(0),
		2 => (stop.x - seg - cur).max(0),
		3 => (stop.x - dec - cur).max(0),
		_ => (stop.x - cur).max(1),
	}
}

/// One laid-out line, in device units.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Line {
	/// Paragraph number, from 0.
	pub para: u32,
	/// Line number in the paragraph, from 0.
	pub line: u16,
	/// Position of the first character.
	pub start: u32,
	/// Characters in the line, without the paragraph mark.
	pub len: u32,
	/// Where the line starts across, from the left margin (indent and alignment included).
	pub x: i32,
	/// The indent alone: tab stops count from here, whatever the alignment shift.
	pub indent: i32,
	/// Width of the content, trailing spaces excluded.
	pub width: i32,
	/// Tallest ascent.
	pub ascent: i32,
	/// Deepest descent.
	pub descent: i32,
	/// Page number from 1.
	pub page: u32,
	/// Top of the line from the top of the text area of its page.
	pub y: i32,
}

/// Twips to device units, rounding half up.
pub fn to_units(twips: i32, res: u16) -> i32 {
	let v = i64::from(twips) * i64::from(res) * 2 + 1440;
	v.div_euclid(2880) as i32
}

/// The font and vertical position a character format asks for, and the format itself.
pub fn font_ref<S: ReadStore + ?Sized>(doc: &Doc, s: &S, cfmt: u16) -> (FontRef, u8, CFmt) {
	let cf = doc
		.cfmts
		.get(s, cfmt)
		.or_else(|| doc.cfmts.get(s, 0))
		.unwrap_or(CFmt {
			font: 0,
			size: 24,
			colour: 0,
			vpos: 0,
			flags: 0,
		});
	let font = doc
		.fonts
		.get(s, cf.font)
		.unwrap_or_else(|| Font::new(b"Times New Roman", 1));
	let size = if cf.vpos == 0 {
		cf.size
	} else {
		cf.size.saturating_mul(2).div_ceil(3)
	};
	let fr = FontRef {
		face: font.name,
		face_len: font.name_len,
		family: font.family,
		size,
		flags: cf.flags & (cflag::BOLD | cflag::ITALIC),
	};
	(fr, cf.vpos, cf)
}

struct LineBreak {
	pos: u32,
	cw: i32,
	asc: i32,
	desc: i32,
}

enum End {
	/// The paragraph mark: the paragraph is done.
	Mark,
	/// A forced line break (0x0B) or a wrapped line; the next line starts at the given position.
	Next(u32),
	/// The text ended without a mark.
	Text,
}

/// Where a layout stands between two paragraphs: everything the rest of the story's layout depends on.
///
/// Layout reads neither the page number, the paragraph number nor the line number (only `y` and the text), so two layouts whose
/// cursors differ in those three alone lay out the rest of the story the same, with those three apart by a constant.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LayoutCursor {
	/// The position of the next paragraph's first character; the length of the text when there is none.
	pub pos: u32,
	/// How many paragraphs came before.
	pub para: u32,
	/// The page the last line was on (1 before the first line).
	pub page: u32,
	/// The y after the last line, from the top of the text area of `page`.
	pub y: i32,
	/// How many lines came before.
	pub line: u32,
}

impl LayoutCursor {
	/// The state at the start of a story.
	pub const START: LayoutCursor = LayoutCursor {
		pos: 0,
		para: 0,
		page: 1,
		y: 0,
		line: 0,
	};
}

/// Lays out one story with `m`, calling `f` for each line, and returns the number of pages.
pub fn layout_story<S, M, F>(doc: &Doc, s: &S, m: &mut M, kind: StoryKind, f: F) -> u32
where
	S: ReadStore + ?Sized,
	M: Measure + ?Sized,
	F: FnMut(&Line),
{
	layout_from(doc, s, m, kind, LayoutCursor::START, f, |_| true).page
}

/// Lays out one story from the paragraph boundary `start`, calling `f` for each line and `after_para` with the cursor after each
/// paragraph; `after_para` returns false to stop. Returns the cursor where it stopped, which is the cursor to start the next call from:
/// the lines of a story laid out in several calls are the lines `layout_story` gives. From [`LayoutCursor::START`] with an
/// `after_para` that always says true it is `layout_story`.
pub fn layout_from<S, M, F, G>(
	doc: &Doc,
	s: &S,
	m: &mut M,
	kind: StoryKind,
	start: LayoutCursor,
	mut f: F,
	mut after_para: G,
) -> LayoutCursor
where
	S: ReadStore + ?Sized,
	M: Measure + ?Sized,
	F: FnMut(&Line),
	G: FnMut(&LayoutCursor) -> bool,
{
	let (rx, ry) = m.resolution();
	let text = doc.story(kind);
	let total = text.len();
	let text_w = to_units(doc.page.text_w(), rx);
	let text_h = to_units(doc.page.text_h(), ry);
	let mut cache = FontCache::new();
	let mut page = start.page;
	let mut y = start.y;
	let mut pos = start.pos;
	let mut para = start.para;
	let mut lines = start.line;
	while pos < total {
		let end = para_end(text, s, pos, total);
		let mark = end
			.checked_sub(1)
			.filter(|p| text.read_byte(s, *p) == Some(0x0D));
		let pf = mark
			.and_then(|p| text.pfmt_at(s, p))
			.and_then(|i| doc.pfmts.get(s, i))
			.unwrap_or(PFmt::DEFAULT);
		let stops = Stops::for_para(doc, s, &pf, rx);
		let left = to_units(pf.left, rx);
		let right = to_units(pf.right, rx);
		let first = to_units(pf.first, rx);
		let before = to_units(pf.before, ry);
		let after = to_units(pf.after, ry);
		let mult = i32::from(pf.spacing.min(2)) + 2;
		if pf.flags & 2 != 0 && y > 0 {
			page += 1;
			y = 0;
		}
		let mut line_start = pos;
		let mut line_no = 0u16;
		loop {
			// A list label sits in the hanging indent, so the text of the first line starts at the left indent.
			let listed = pf.flags & 5 != 0;
			let x0 = if line_no == 0 && !listed {
				(left + first).max(0)
			} else {
				left.max(0)
			};
			let avail = (text_w - right - x0).max(1);
			let mut width = 0i32;
			let mut cw = 0i32;
			let mut asc = 0i32;
			let mut desc = 0i32;
			let mut bp: Option<LineBreak> = None;
			let mut result: Option<(End, u32, i32, i32, i32)> = None; // end, line end position, width, ascent, descent
			let span = end - line_start;
			text.for_each_run(s, line_start, span, |at, piece: Piece| {
				if result.is_some() {
					return;
				}
				let (fr, vpos, _) = font_ref(doc, s, piece.cfmt);
				let slot = cache.slot(m, &fr);
				let met = cache.metrics(slot);
				let (mut a, mut d) = (met.ascent, met.descent);
				if vpos != 0 {
					let (full, _, _) = font_ref(doc, s, 0);
					let fslot = cache.slot(
						m,
						&FontRef {
							size: doc.cfmts.get(s, piece.cfmt).map_or(full.size, |c| c.size),
							..fr
						},
					);
					let shift = cache.metrics(fslot).ascent / 3;
					if vpos == 1 {
						a += shift;
					} else {
						d += shift;
					}
				}
				let mut buf = [0u8; BLOCK];
				let mut done = 0u32;
				while done < piece.len && result.is_none() {
					let take = block(text, s, &piece, done, &mut buf);
					let mut i = 0usize;
					while i < take {
						let (c, len) = decode(&buf, i, take);
						let p = at + done + i as u32;
						i += len;
						if c == 0x0D {
							if p == line_start {
								// An empty paragraph takes its height from the mark's font.
								asc = asc.max(a);
								desc = desc.max(d);
							}
							result = Some((End::Mark, p, cw, asc, desc));
							return;
						}
						if c == 0x0B {
							asc = asc.max(a);
							desc = desc.max(d);
							result = Some((End::Next(p + 1), p, cw, asc, desc));
							return;
						}
						let mut pic_h = 0;
						let w = if c == 0x09 {
							let cur = x0 + width;
							let stop = stops.next(cur);
							let (seg, dec) = if stop.kind == 0 {
								(0, 0)
							} else {
								segment(doc, s, &mut cache, m, p + 1, end)
							};
							tab_advance(&stop, cur, seg, dec)
						} else if c == 0x01 {
							match picture_size(doc, s, text, p, rx, ry) {
								Some((pw, ph)) => {
									pic_h = ph;
									pw
								}
								// A field is measured as two digits, so the layout does not move from page to page.
								None => {
									cache.width(slot, b'8') * field_digits(text.object_at(s, p), rx)
								}
							}
						} else {
							cache.width(slot, c)
						};
						if width + w > avail && p > line_start && c != b' ' {
							match bp.take() {
								Some(b) => {
									result = Some((End::Next(b.pos), b.pos, b.cw, b.asc, b.desc))
								}
								None => result = Some((End::Next(p), p, cw, asc, desc)),
							}
							return;
						}
						width += w;
						asc = asc.max(a).max(pic_h);
						desc = desc.max(d);
						if c != b' ' {
							cw = width;
						}
						if c == b' ' || c == b'-' {
							bp = Some(LineBreak {
								pos: p + 1,
								cw,
								asc,
								desc,
							});
						}
					}
					done += i as u32;
				}
			});
			let (end_kind, line_end, lw, la, ld) =
				result.unwrap_or((End::Text, end, cw, asc, desc));
			let last = !matches!(end_kind, End::Next(_));
			let shift = match pf.align {
				1 => ((avail - lw) / 2).max(0),
				2 => (avail - lw).max(0),
				_ => 0,
			};
			let h = (la + ld) * mult / 2;
			let extra_before = if line_no == 0 { before } else { 0 };
			let extra_after = if last { after } else { 0 };
			if y > 0 && y + extra_before + h > text_h {
				page += 1;
				y = 0;
			}
			let top = y + if y == 0 { 0 } else { extra_before };
			lines += 1;
			f(&Line {
				para,
				line: line_no,
				start: line_start,
				len: line_end - line_start,
				x: x0 + shift,
				indent: x0,
				width: lw,
				ascent: la,
				descent: ld,
				page,
				y: top,
			});
			y = top + h + extra_after;
			match end_kind {
				End::Next(n) => {
					line_start = n;
					line_no = line_no.saturating_add(1);
				}
				End::Mark | End::Text => break,
			}
		}
		pos = end;
		para += 1;
		let here = LayoutCursor {
			pos,
			para,
			page,
			y,
			line: lines,
		};
		if !after_para(&here) {
			return here;
		}
	}
	LayoutCursor {
		pos,
		para,
		page,
		y,
		line: lines,
	}
}

/// The position after the paragraph mark that ends the paragraph starting at `pos` (or the end of the text).
fn para_end<S: ReadStore + ?Sized>(
	text: &crate::doc::StoryText,
	s: &S,
	pos: u32,
	total: u32,
) -> u32 {
	let mut at = pos;
	let mut buf = [0u8; 128];
	while at < total {
		let n = text.read(s, at, &mut buf);
		if n == 0 {
			break;
		}
		for (i, b) in buf.iter().take(n).enumerate() {
			if *b == 0x0D {
				return at + i as u32 + 1;
			}
		}
		at += n as u32;
	}
	total
}

/// The width of the text from `from` to the next tab, line break or paragraph mark (at most 200 characters), and the part of it
/// before the first decimal point (all of it when there is none).
fn segment<S, M>(
	doc: &Doc,
	s: &S,
	cache: &mut FontCache,
	m: &mut M,
	from: u32,
	end: u32,
) -> (i32, i32)
where
	S: ReadStore + ?Sized,
	M: Measure + ?Sized,
{
	let text = &doc.body;
	let (mut total, mut dec) = (0i32, None::<i32>);
	let mut done = false;
	let span = (end.saturating_sub(from)).min(200);
	text.for_each_run(s, from, span, |_, piece| {
		if done {
			return;
		}
		let (fr, _, _) = font_ref(doc, s, piece.cfmt);
		let slot = cache.slot(m, &fr);
		let mut buf = [0u8; BLOCK];
		let mut at = 0u32;
		while at < piece.len && !done {
			let take = block(text, s, &piece, at, &mut buf);
			let mut i = 0usize;
			while i < take {
				let (c, len) = decode(&buf, i, take);
				i += len;
				if c == 0x09 || c == 0x0D || c == 0x0B {
					done = true;
					break;
				}
				if c == b'.' && dec.is_none() {
					dec = Some(total);
				}
				total += cache.width(slot, c);
			}
			at += i as u32;
		}
	});
	(total, dec.unwrap_or(total))
}

/// Calls `f(position, character, x, width, leader, cfmt)` for each character of a laid-out line, where `character` is the Windows-1252
/// byte the painters draw (`?` for one that code page lacks) and `position` the byte offset it starts at, with the x a character is drawn at
/// (from the left margin, the line's alignment included). Tabs take the width layout gave them, so a painter and the layout agree.
pub fn walk_line<S, M, F>(doc: &Doc, s: &S, m: &mut M, kind: StoryKind, line: &Line, mut f: F)
where
	S: ReadStore + ?Sized,
	M: Measure + ?Sized,
	F: FnMut(u32, u8, i32, i32, u8, u16),
{
	let text = doc.story(kind);
	let (rx, ry) = m.resolution();
	let total = text.len();
	let end = para_end(text, s, line.start, total);
	let mark = end
		.checked_sub(1)
		.filter(|p| text.read_byte(s, *p) == Some(0x0D));
	let pf = mark
		.and_then(|p| text.pfmt_at(s, p))
		.and_then(|i| doc.pfmts.get(s, i))
		.unwrap_or(PFmt::DEFAULT);
	let stops = Stops::for_para(doc, s, &pf, rx);
	let mut cache = FontCache::new();
	let mut x = line.x;
	text.for_each_run(s, line.start, line.len, |at, piece| {
		let (fr, _, _) = font_ref(doc, s, piece.cfmt);
		let slot = cache.slot(m, &fr);
		let mut buf = [0u8; BLOCK];
		let mut done = 0u32;
		while done < piece.len {
			let take = block(text, s, &piece, done, &mut buf);
			let mut i = 0usize;
			while i < take {
				let (c, len) = decode(&buf, i, take);
				let p = at + done + i as u32;
				i += len;
				let (w, leader) = if c == 0x09 {
					let cur = line.indent + (x - line.x);
					let stop = stops.next(cur);
					let (seg, dec) = if stop.kind == 0 {
						(0, 0)
					} else {
						segment(doc, s, &mut cache, m, p + 1, end)
					};
					(tab_advance(&stop, cur, seg, dec), stop.leader)
				} else if c == 0x01 {
					match picture_size(doc, s, text, p, rx, ry) {
						Some((pw, _)) => (pw, 0),
						None => (
							cache.width(slot, b'8') * field_digits(text.object_at(s, p), rx),
							0,
						),
					}
				} else {
					(cache.width(slot, c), 0)
				};
				f(p, c, x, w, leader, piece.cfmt);
				x += w;
			}
			done += i as u32;
		}
	});
}

/// Writes a story's layout as text: a header, then one line per line box with its text after a bar. The host's goldens and the Windows
/// builds' self-checks both use it, so they can be compared byte for byte.
pub fn dump_story<S, M, W>(
	doc: &Doc,
	s: &S,
	m: &mut M,
	name: &str,
	kind: StoryKind,
	w: &mut W,
) -> core::fmt::Result
where
	S: ReadStore + ?Sized,
	M: Measure + ?Sized,
	W: core::fmt::Write,
{
	let (rx, ry) = m.resolution();
	writeln!(w, "# quill layout dump 1")?;
	writeln!(w, "# measure {name}, {rx} x {ry} units per inch")?;
	let text = doc.story(kind);
	let mut lines = 0u32;
	let pages = layout_story(doc, s, m, kind, |_| lines += 1);
	writeln!(
		w,
		"# {} characters, {} lines, {} pages",
		text.chars_between(s, 0, text.len()),
		lines,
		pages
	)?;
	// Positions are written as character counts, so the dump reads the same whatever the story stores.
	let mut result = Ok(());
	let mut seen = (0u32, 0u32);
	layout_story(doc, s, m, kind, |l| {
		if result.is_err() {
			return;
		}
		let start = seen.1 + text.chars_between(s, seen.0, l.start);
		seen = (l.start, start);
		result = write_line(text, s, l, start, w);
	});
	result
}

fn write_line<S: ReadStore + ?Sized, W: core::fmt::Write>(
	text: &crate::doc::StoryText,
	s: &S,
	l: &Line,
	start: u32,
	w: &mut W,
) -> core::fmt::Result {
	write!(
		w,
		"page {} y {} para {} line {} start {} len {} x {} width {} ascent {} descent {} | ",
		l.page,
		l.y,
		l.para,
		l.line,
		start,
		text.chars_between(s, l.start, l.start + l.len),
		l.x,
		l.width,
		l.ascent,
		l.descent
	)?;
	let mut at = 0u32;
	let mut buf = [0u8; 64];
	while at < l.len {
		let want = ((l.len - at) as usize).min(buf.len());
		let (n, used) = buf
			.get_mut(..want)
			.map_or((0, 0), |b| text.read_1252(s, l.start + at, b));
		if used == 0 {
			break;
		}
		for &c in buf.iter().take(n) {
			w.write_char(match c {
				0x09 => '\u{2192}',
				0x0b => '\u{21b5}',
				0x20..=0x7e => char::from(c),
				_ => '.',
			})?;
		}
		at += used;
	}
	writeln!(w)
}

/// How many digits' width a field object takes in a line: two for a page number or count, so the layout does not move from page to
/// page, and room for the longest a date, a file name or a time usually is.
fn field_digits(object: Option<u32>, rx: u16) -> i32 {
	// The text screen shows a field as a two-column mark.
	if rx <= 10 {
		return 2;
	}
	match object.map(|v| v >> 16) {
		Some(3) => 10,
		Some(4) => 12,
		Some(5) => 8,
		_ => 2,
	}
}

/// The size in device units of the picture at `pos`, when the object there is one (kind 0).
pub fn picture_size<S: ReadStore + ?Sized>(
	doc: &Doc,
	s: &S,
	text: &crate::doc::StoryText,
	pos: u32,
	rx: u16,
	ry: u16,
) -> Option<(i32, i32)> {
	let v = text.object_at(s, pos)?;
	if v >> 16 != 0 {
		return None;
	}
	let p = doc.pictures.get(s, v & 0xFFFF)?;
	Some((
		to_units(p.shown_w, rx).max(1),
		to_units(p.shown_h, ry).max(1),
	))
}
