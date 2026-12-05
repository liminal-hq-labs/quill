// Reveal Codes' core: the examples of the plan, and the properties of the derivation over random documents.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use proptest::prelude::*;
use quill_core::codes::{
	char_kind, extent, for_each_token, removal, step_left, step_right, token_at, CharChange,
	CharKind, Cluster, Code, Extent, Flag, ParaChange, Removal, Token, BASE,
};
use quill_core::doc::{cflag, CFmt, Colour, Doc, Font, ListDef, PFmt, TabSet, TabStop, NO_TABS};
use quill_core::pos::Pos;
use quill_formats::io::Sink;
use quill_host::HostStore;

const LABEL: u8 = 9;

// ---- A document to build and read -------------------------------------------------------------------------------------

/// A document and its store, with Arial and red in the tables.
struct W {
	doc: Doc,
	s: HostStore,
}

fn plain() -> CFmt {
	CFmt {
		font: 0,
		size: 24,
		colour: 0,
		vpos: 0,
		flags: 0,
	}
}

impl W {
	fn new() -> W {
		let mut s = HostStore::new();
		let mut doc = Doc::new();
		doc.init(&mut s).unwrap();
		doc.fonts.intern(&mut s, Font::new(b"Arial", 2)).unwrap();
		doc.fonts
			.intern(&mut s, Font::new(b"Courier New", 3))
			.unwrap();
		doc.colours
			.intern(&mut s, Colour { r: 255, g: 0, b: 0 })
			.unwrap();
		doc.colours
			.intern(&mut s, Colour { r: 0, g: 0, b: 255 })
			.unwrap();
		// The empty story's mark goes; tests write their own text.
		let n = doc.body.len();
		doc.body.delete(&mut s, 0, n, 0).unwrap();
		W { doc, s }
	}

	fn cf(&mut self, f: impl Fn(CFmt) -> CFmt) -> u16 {
		self.doc.cfmts.intern(&mut self.s, f(plain())).unwrap()
	}

	fn pf(&mut self, f: impl Fn(PFmt) -> PFmt) -> u16 {
		self.doc
			.pfmts
			.intern(&mut self.s, f(PFmt::DEFAULT))
			.unwrap()
	}

	/// Appends `text` in character format `cf`, with the paragraph format `pf` on every character.
	fn put(&mut self, text: &str, cf: u16, pf: u16) {
		let end = self.doc.body.end();
		self.doc
			.body
			.insert_str(&mut self.s, end, text, cf, pf, LABEL)
			.unwrap();
	}

	fn tokens(&self) -> Vec<Token> {
		tokens(&self.doc, &self.s)
	}

	/// The tokens as short words: `<B>` for On(Bold), `</B>` for Off(Bold), `[HRt]`, and ordinary text as it is.
	fn show(&self) -> String {
		show(&self.tokens())
	}
}

fn tokens(doc: &Doc, s: &HostStore) -> Vec<Token> {
	let mut out = Vec::new();
	for_each_token(
		doc,
		&doc.body,
		s,
		doc.body.start(),
		doc.body.end(),
		|_| None,
		|t| out.push(t),
	);
	out
}

fn flag_name(f: Flag) -> &'static str {
	match f {
		Flag::Bold => "B",
		Flag::Italic => "I",
		Flag::Underline => "U",
		Flag::Strike => "S",
		Flag::Super => "sup",
		Flag::Sub => "sub",
	}
}

fn show(tokens: &[Token]) -> String {
	let mut out = String::new();
	for t in tokens {
		match t {
			Token::Code { code, .. } => out.push_str(&match code {
				Code::On(f) => format!("<{}>", flag_name(*f)),
				Code::Off(f) => format!("</{}>", flag_name(*f)),
				Code::Font(n) => format!("<font {n}>"),
				Code::Size(n) => format!("<size {n}>"),
				Code::Colour(n) => format!("<colour {n}>"),
				Code::PageBreak => "<break>".into(),
				Code::Style(n) => format!("<style {n}>"),
				Code::Align(n) => format!("<align {n}>"),
				Code::Spacing(n) => format!("<spacing {n}>"),
				Code::LeftIndent(n) => format!("<left {n}>"),
				Code::RightIndent(n) => format!("<right {n}>"),
				Code::FirstLine(n) => format!("<first {n}>"),
				Code::Before(n) => format!("<before {n}>"),
				Code::After(n) => format!("<after {n}>"),
				Code::TabSet(n) => format!("<tabs {n}>"),
				Code::List {
					numbered,
					list,
					level,
				} => format!(
					"<list {} {list} {level}>",
					if *numbered { "num" } else { "bul" }
				),
				Code::Restart => "<restart>".into(),
			}),
			Token::Char { kind, ch, .. } => out.push_str(&match kind {
				CharKind::Text => ch.to_string(),
				CharKind::Tab => "[Tab]".into(),
				CharKind::ParaEnd => "[HRt]".into(),
				CharKind::LineBreak => "[Line]".into(),
				CharKind::HardSpace => "[HSp]".into(),
				CharKind::SoftHyphen => "[SHy]".into(),
				CharKind::Picture(n) => format!("[Pic {n}]"),
				CharKind::Field(n) => format!("[Field {n}]"),
			}),
		}
	}
	out
}

// ---- The examples --------------------------------------------------------------------------------------------------------

#[test]
fn overlapping_bold_and_italic_cross() {
	let mut w = W::new();
	let (p, b, i, bi) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
		w.cf(|c| CFmt {
			flags: cflag::ITALIC,
			..c
		}),
		w.cf(|c| CFmt {
			flags: cflag::BOLD | cflag::ITALIC,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("one ", p, pf);
	w.put("bold ", b, pf);
	w.put("both", bi, pf);
	w.put(" italic", i, pf);
	w.put(" plain\r", p, pf);
	assert_eq!(w.show(), "one <B>bold <I>both</B> italic</I> plain[HRt]");
}

#[test]
fn two_touching_stretches_are_one_pair() {
	let mut w = W::new();
	let (p, b) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("a", p, pf);
	w.put("bc", b, pf);
	w.put("de", b, pf);
	w.put("f\r", p, pf);
	assert_eq!(w.show(), "a<B>bcde</B>f[HRt]");
}

#[test]
fn an_attribute_open_at_the_end_has_no_off() {
	let mut w = W::new();
	let b = w.cf(|c| CFmt {
		flags: cflag::BOLD,
		..c
	});
	let pf = w.pf(|p| p);
	w.put("ab\r", b, pf);
	assert_eq!(w.show(), "<B>ab[HRt]");
}

#[test]
fn a_font_and_size_change_and_back_are_value_codes() {
	let mut w = W::new();
	let (p, a) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			font: 1,
			size: 22,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("x ", p, pf);
	w.put("arial", a, pf);
	w.put(" y\r", p, pf);
	assert_eq!(w.show(), "x <font 1><size 22>arial<font 0><size 24> y[HRt]");
}

#[test]
fn a_document_all_in_arial_eleven_starts_with_its_difference_from_the_base() {
	let mut w = W::new();
	// Format 0 is the base: the first run interned is Times New Roman 12, which no text uses.
	let _base = w.cf(|c| c);
	let a = w.cf(|c| CFmt {
		font: 1,
		size: 22,
		..c
	});
	let pf = w.pf(|p| p);
	w.put("one\rtwo\r", a, pf);
	assert_eq!(w.show(), "<font 1><size 22>one[HRt]two[HRt]");
}

#[test]
fn the_base_is_the_default_and_not_the_documents_first_format() {
	// A reader interns the first format it meets as format 0, a bold title for one; the title's bold must still show.
	let mut s = HostStore::new();
	let mut doc = Doc::new();
	doc.fonts
		.intern(&mut s, Font::new(b"Times New Roman", 1))
		.unwrap();
	doc.colours
		.intern(&mut s, Colour { r: 0, g: 0, b: 0 })
		.unwrap();
	let bold = CFmt {
		flags: cflag::BOLD,
		size: 32,
		..plain()
	};
	let b = doc.cfmts.intern(&mut s, bold).unwrap();
	doc.pfmts.intern(&mut s, PFmt::DEFAULT).unwrap();
	assert_eq!(b, 0);
	doc.body.load(&mut s, b"Title\rtext\r", 0, 0).unwrap();
	assert_eq!(BASE, plain());
	assert_eq!(show(&tokens(&doc, &s)), "<size 32><B>Title[HRt]text[HRt]");
}

#[test]
fn superscript_to_subscript_is_an_off_then_an_on() {
	let mut w = W::new();
	let (p, sup, sub) = (
		w.cf(|c| c),
		w.cf(|c| CFmt { vpos: 1, ..c }),
		w.cf(|c| CFmt { vpos: 2, ..c }),
	);
	let pf = w.pf(|p| p);
	w.put("x", p, pf);
	w.put("2", sup, pf);
	w.put("i", sub, pf);
	w.put("y\r", p, pf);
	assert_eq!(w.show(), "x<sup>2</sup><sub>i</sub>y[HRt]");
}

#[test]
fn the_mark_of_a_non_empty_paragraph_takes_no_codes() {
	let mut w = W::new();
	let (p, b) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	// Both paragraphs are bold; the first mark was stored plain, which a reader may do, and shows nothing.
	w.put("one", b, pf);
	w.put("\r", p, pf);
	w.put("two\r", b, pf);
	assert_eq!(w.show(), "<B>one[HRt]two[HRt]");
	// A bold paragraph's own mark does not keep bold open past the paragraph either.
	let mut w = W::new();
	let (p, b) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("one\r", b, pf);
	w.put("two\r", p, pf);
	assert_eq!(w.show(), "<B>one[HRt]</B>two[HRt]");
}

#[test]
fn an_empty_paragraphs_mark_counts_and_bold_carries_through_it() {
	let mut w = W::new();
	let (p, b) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("a\r", p, pf);
	w.put("\r", b, pf);
	w.put("b\r", b, pf);
	assert_eq!(w.show(), "a[HRt]<B>[HRt]b[HRt]");
}

#[test]
fn paragraph_values_are_changes_from_the_previous_paragraph() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let (j, j2, left) = (
		w.pf(|p| PFmt { align: 3, ..p }),
		w.pf(|p| PFmt {
			align: 3,
			left: 720,
			..p
		}),
		w.pf(|p| p),
	);
	for (text, pf) in [
		("one\r", j),
		("two\r", j),
		("three\r", j2),
		("four\r", left),
	] {
		w.put(text, c, pf);
	}
	assert_eq!(
		w.show(),
		"<align 3>one[HRt]two[HRt]<left 720>three[HRt]<align 0><left 0>four[HRt]"
	);
}

#[test]
fn page_break_style_list_and_restart_show_on_every_paragraph_that_has_them() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let pb = w.pf(|p| PFmt { flags: 2, ..p });
	let num = w.pf(|p| PFmt {
		flags: 4 | 8,
		list: 0,
		level: 2,
		..p
	});
	w.doc.lists.intern(&mut w.s, ListDef::default()).unwrap();
	w.put("a\r", c, pb);
	w.put("b\r", c, pb);
	w.put("c\r", c, num);
	assert_eq!(
		w.show(),
		"<break>a[HRt]<break>b[HRt]<list num 0 2><restart>c[HRt]"
	);
	// A bullet is not a number.
	let mut w = W::new();
	let c = w.cf(|c| c);
	let bul = w.pf(|p| PFmt {
		flags: 1,
		left: 360,
		first: -360,
		..p
	});
	w.put("a\r", c, bul);
	assert_eq!(w.show(), "<left 360><first -360><list bul 0 0>a[HRt]");
}

#[test]
fn a_tab_set_is_compared_by_index() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let mut set = TabSet {
		count: 1,
		..TabSet::default()
	};
	set.stops[0] = TabStop {
		pos: 1440,
		kind: 0,
		leader: 0,
	};
	let ti = w.doc.tabsets.intern(&mut w.s, set).unwrap();
	let one = w.pf(|p| PFmt { tabset: ti, ..p });
	let none = w.pf(|p| p);
	w.put("a\r", c, one);
	w.put("b\r", c, one);
	w.put("c\r", c, none);
	assert_eq!(
		w.show(),
		format!("<tabs {ti}>a[HRt]b[HRt]<tabs {NO_TABS}>c[HRt]")
	);
}

#[test]
fn the_style_is_the_callers_to_say() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let pf = w.pf(|p| p);
	w.put("one\rtwo\rthree\r", c, pf);
	let mut out = Vec::new();
	for_each_token(
		&w.doc,
		&w.doc.body,
		&w.s,
		w.doc.body.start(),
		w.doc.body.end(),
		|at| {
			(at.raw() == 4)
				.then_some(1)
				.or((at.raw() == 8).then_some(0))
		},
		|t| out.push(t),
	);
	// Preset 0 is Normal and shows nothing.
	assert_eq!(show(&out), "one[HRt]<style 1>two[HRt]three[HRt]");
	let at = w.doc.body.check(&w.s, 4).unwrap();
	assert_eq!(
		Cluster::at(&w.doc, &w.doc.body, &w.s, at, Some(3)).as_slice(),
		&[Code::Style(3)]
	);
	assert_eq!(
		removal(&w.doc, &w.doc.body, &w.s, at, 0, Some(3)),
		Some(Removal::Normal { para: at })
	);
}

#[test]
fn the_special_characters_have_kinds() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let pf = w.pf(|p| p);
	w.put("a\tb\u{b}c\u{a0}d\u{ad}e\r", c, pf);
	let end = w.doc.body.end();
	w.doc
		.body
		.insert_object(&mut w.s, end.raw(), 3, c, pf, LABEL)
		.unwrap();
	let end = w.doc.body.end();
	w.doc
		.body
		.insert_object(&mut w.s, end.raw(), 5 << 16, c, pf, LABEL)
		.unwrap();
	let end = w.doc.body.end();
	w.doc
		.body
		.insert_object(&mut w.s, end.raw(), 2, c, pf, LABEL)
		.unwrap();
	w.put("\r", c, pf);
	assert_eq!(
		w.show(),
		"a[Tab]b[Line]c[HSp]d[SHy]e[HRt][Pic 3][Field 5][Pic 2][HRt]"
	);
	let body = &w.doc.body;
	let kind = |n: u32| char_kind(body, &w.s, body.check(&w.s, n).unwrap());
	assert_eq!(kind(0), Some(CharKind::Text));
	assert_eq!(kind(1), Some(CharKind::Tab));
	assert_eq!(kind(body.len()), None);
}

#[test]
fn the_other_stories_read_like_the_body() {
	let mut w = W::new();
	let b = w.cf(|c| CFmt {
		flags: cflag::BOLD,
		..c
	});
	let pf = w.pf(|p| PFmt { align: 2, ..p });
	let end = w.doc.header.end();
	w.doc
		.header
		.insert_str(&mut w.s, end, "Page ", b, pf, LABEL)
		.unwrap();
	let end = w.doc.header.end();
	w.doc
		.header
		.insert_object(&mut w.s, end.raw(), 1 << 16, b, pf, LABEL)
		.unwrap();
	let end = w.doc.header.end();
	w.doc
		.header
		.insert_str(&mut w.s, end, "\r", b, pf, LABEL)
		.unwrap();
	let mut out = Vec::new();
	for_each_token(
		&w.doc,
		&w.doc.header,
		&w.s,
		w.doc.header.start(),
		w.doc.header.end(),
		|_| None,
		|t| out.push(t),
	);
	assert_eq!(show(&out), "<align 2><B>Page [Field 1][HRt]");
}

#[test]
fn a_walk_that_starts_part_way_reads_the_state_before_it() {
	let mut w = W::new();
	let (p, b) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
	);
	let pf = w.pf(|p| p);
	w.put("ab", p, pf);
	w.put("cd", b, pf);
	w.put("ef\r", p, pf);
	let all = w.tokens();
	let from = w.doc.body.check(&w.s, 3).unwrap();
	let mut part = Vec::new();
	for_each_token(
		&w.doc,
		&w.doc.body,
		&w.s,
		from,
		w.doc.body.end(),
		|_| None,
		|t| part.push(t),
	);
	assert_eq!(show(&part), "d</B>ef[HRt]");
	assert!(all.ends_with(&part));
	for t in &all {
		if let Token::Code { at, slot, code } = t {
			let c = Cluster::at(&w.doc, &w.doc.body, &w.s, *at, None);
			assert_eq!(c.get(usize::from(*slot)), Some(*code));
		}
	}
}

#[test]
fn removals_say_what_each_code_governs() {
	let mut w = W::new();
	let (p, b, i, bi, a, a2) = (
		w.cf(|c| c),
		w.cf(|c| CFmt {
			flags: cflag::BOLD,
			..c
		}),
		w.cf(|c| CFmt {
			flags: cflag::ITALIC,
			..c
		}),
		w.cf(|c| CFmt {
			flags: cflag::BOLD | cflag::ITALIC,
			..c
		}),
		w.cf(|c| CFmt { font: 1, ..c }),
		w.cf(|c| CFmt { font: 2, ..c }),
	);
	let pf = w.pf(|p| p);
	// one <B>two <I>both</B> three</I> <font 1>x</font> <font 2>y
	w.put("one ", p, pf);
	w.put("two ", b, pf);
	w.put("both", bi, pf);
	w.put(" three", i, pf);
	w.put(" ", p, pf);
	w.put("x", a, pf);
	w.put("y", a2, pf);
	w.put("\r", a2, pf);
	assert_eq!(
		w.show(),
		"one <B>two <I>both</B> three</I> <font 1>x<font 2>y[HRt]"
	);
	let at = |n: u32| w.doc.body.check(&w.s, n).unwrap();
	let rm = |n: u32, slot: u8| removal(&w.doc, &w.doc.body, &w.s, at(n), slot, None);
	let ex = |n: u32, slot: u8| extent(&w.doc, &w.doc.body, &w.s, at(n), slot, None);
	// Either code of the bold pair gives its whole stretch back to plain.
	let bold = Removal::Chars {
		lo: at(4),
		hi: at(12),
		change: CharChange::Off(Flag::Bold),
	};
	assert_eq!(rm(4, 0), Some(bold));
	assert_eq!(rm(12, 0), Some(bold));
	assert_eq!(
		ex(12, 0),
		Some(Extent::Chars {
			lo: at(4),
			hi: at(12)
		})
	);
	// The italic pair crosses it.
	assert_eq!(
		rm(8, 0),
		Some(Removal::Chars {
			lo: at(8),
			hi: at(18),
			change: CharChange::Off(Flag::Italic)
		})
	);
	// A font code takes the extent back to the font before it.
	assert_eq!(
		rm(19, 0),
		Some(Removal::Chars {
			lo: at(19),
			hi: at(20),
			change: CharChange::Font(0)
		})
	);
	// The mark of the last paragraph follows its text, so the last font runs to the end.
	assert_eq!(
		rm(20, 0),
		Some(Removal::Chars {
			lo: at(20),
			hi: at(22),
			change: CharChange::Font(1)
		})
	);
	// The character after the codes is the token one past them.
	assert_eq!(rm(8, 1), Some(Removal::Char { at: at(8) }));
	assert_eq!(ex(8, 1), Some(Extent::Char { at: at(8) }));
	assert_eq!(rm(8, 2), None);
}

#[test]
fn a_paragraph_value_extent_runs_to_the_next_change() {
	let mut w = W::new();
	let c = w.cf(|c| c);
	let (l, r) = (w.pf(|p| p), w.pf(|p| PFmt { align: 2, ..p }));
	w.put("a\r", c, l);
	w.put("b\r", c, r);
	w.put("c\r", c, r);
	w.put("d\r", c, l);
	let at = |n: u32| w.doc.body.check(&w.s, n).unwrap();
	assert_eq!(
		removal(&w.doc, &w.doc.body, &w.s, at(2), 0, None),
		Some(Removal::Paras {
			first: at(2),
			end: at(6),
			change: ParaChange::Align(0)
		})
	);
	assert_eq!(
		extent(&w.doc, &w.doc.body, &w.s, at(2), 0, None),
		Some(Extent::Paras {
			first: at(2),
			end: at(6)
		})
	);
}

// ---- Random documents ----------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct CSpec {
	font: u16,
	size: u16,
	colour: u8,
	vpos: u8,
	flags: u16,
}

#[derive(Clone, Debug)]
struct PSpec {
	align: u8,
	spacing: u8,
	left: i32,
	right: i32,
	first: i32,
	before: i32,
	after: i32,
	tabs: u8,
	brk: bool,
	list: u8,
	level: u8,
	restart: bool,
}

#[derive(Clone, Debug)]
enum Op {
	Text(u16, Vec<u8>, CSpec),
	Object(u16, u8, CSpec),
	Format(u16, u16, CSpec),
	Para(u16, PSpec),
}

fn cspec() -> impl Strategy<Value = CSpec> {
	(0u16..3, 0u16..3, 0u8..3, 0u8..3, 0u16..16).prop_map(|(font, size, colour, vpos, flags)| {
		CSpec {
			font,
			size: 24 + size * 4 - if size == 2 { 2 } else { 0 },
			colour,
			vpos,
			flags,
		}
	})
}

fn pspec() -> impl Strategy<Value = PSpec> {
	(
		(0u8..4, 0u8..3, 0i32..2, 0i32..2, -1i32..2),
		(0i32..2, 0i32..2, 0u8..3, any::<bool>(), 0u8..3, 0u8..3),
		any::<bool>(),
	)
		.prop_map(
			|(
				(align, spacing, left, right, first),
				(before, after, tabs, brk, list, level),
				restart,
			)| PSpec {
				align,
				spacing,
				left: left * 720,
				right: right * 360,
				first: first * 360,
				before: before * 120,
				after: after * 240,
				tabs,
				brk,
				list,
				level,
				restart,
			},
		)
}

fn op() -> impl Strategy<Value = Op> {
	prop_oneof![
		4 => (any::<u16>(), proptest::collection::vec(0u8..11, 1..8), cspec()).prop_map(|(p, t, c)| Op::Text(p, t, c)),
		1 => (any::<u16>(), 0u8..6, cspec()).prop_map(|(p, k, c)| Op::Object(p, k, c)),
		5 => (any::<u16>(), any::<u16>(), cspec()).prop_map(|(p, l, c)| Op::Format(p, l, c)),
		3 => (any::<u16>(), pspec()).prop_map(|(p, f)| Op::Para(p, f)),
	]
}

/// The characters an insert draws from: paragraph ends are common, and the specials are all there.
const POOL: [char; 11] = [
	'a', 'b', ' ', '\r', '\r', '\t', '\u{b}', '\u{a0}', '\u{ad}', 'c', '\r',
];

/// A document with fonts, colours, a tab set and two list definitions, then `ops` applied to its body.
fn build(ops: &[Op]) -> W {
	let mut w = W::new();
	let mut set = TabSet {
		count: 2,
		..TabSet::default()
	};
	set.stops[0] = TabStop {
		pos: 720,
		kind: 0,
		leader: 0,
	};
	set.stops[1] = TabStop {
		pos: 2880,
		kind: 1,
		leader: 0,
	};
	w.doc.tabsets.intern(&mut w.s, set).unwrap();
	set.stops[0].pos = 1440;
	w.doc.tabsets.intern(&mut w.s, set).unwrap();
	w.doc.lists.intern(&mut w.s, ListDef::default()).unwrap();
	w.doc
		.fonts
		.intern(&mut w.s, Font::new(b"Symbol", 0))
		.unwrap();
	let base = w.cf(|c| c);
	let pf0 = w.pf(|p| p);
	w.put("\r", base, pf0);
	for op in ops {
		match op {
			Op::Text(p, chars, c) => {
				let cf = intern_c(&mut w, c);
				let at = pick(&w, *p);
				let text: String = chars
					.iter()
					.map(|i| POOL.get(usize::from(*i)).copied().unwrap_or('a'))
					.collect();
				w.doc
					.body
					.insert_str(&mut w.s, at, &text, cf, pf0, LABEL)
					.unwrap();
			}
			Op::Object(p, kind, c) => {
				let cf = intern_c(&mut w, c);
				let at = pick(&w, *p);
				let index = (u32::from(*kind) << 16) | (u32::from(*kind == 0) * 3);
				w.doc
					.body
					.insert_object(&mut w.s, at.raw(), index, cf, pf0, LABEL)
					.unwrap();
			}
			Op::Format(p, l, c) if !w.doc.body.is_empty() => {
				let cf = intern_c(&mut w, c);
				let lo = pick(&w, *p);
				let len = w.doc.body.len() - lo.raw();
				let hi = w.doc.body.snap(&w.s, lo.raw() + u32::from(*l) % (len + 1));
				w.doc
					.body
					.set_cfmt_range(&mut w.s, lo..hi, cf, LABEL)
					.unwrap();
			}
			Op::Para(p, spec) => {
				let pf = intern_p(&mut w, spec);
				let at = pick(&w, *p);
				let (start, end) = para_range(&w, at);
				w.doc
					.body
					.set_pfmt_range(&mut w.s, start..end, pf, LABEL)
					.unwrap();
			}
			_ => {}
		}
		// A story always ends with a mark.
		if !w.doc.body.ends_with_mark(&w.s) {
			w.put("\r", base, pf0);
		}
	}
	w
}

fn intern_c(w: &mut W, c: &CSpec) -> u16 {
	w.cf(|_| CFmt {
		font: c.font,
		size: c.size,
		colour: c.colour,
		vpos: c.vpos,
		flags: c.flags,
	})
}

fn intern_p(w: &mut W, p: &PSpec) -> u16 {
	let flags = u16::from(p.list == 1)
		| (u16::from(p.brk) * 2)
		| (u16::from(p.list == 2) * 4)
		| (u16::from(p.restart) * 8);
	let listed = p.list != 0;
	w.pf(|_| PFmt {
		align: p.align,
		spacing: p.spacing,
		flags,
		list: 0,
		level: if listed { p.level } else { 0 },
		tabset: if p.tabs == 0 {
			NO_TABS
		} else {
			u16::from(p.tabs) - 1
		},
		left: p.left,
		right: p.right,
		first: p.first,
		before: p.before,
		after: p.after,
	})
}

fn pick(w: &W, sel: u16) -> Pos {
	let len = w.doc.body.len();
	w.doc.body.snap(&w.s, u32::from(sel) % (len + 1))
}

/// The paragraph holding `at`: its start and the position after its mark.
fn para_range(w: &W, at: Pos) -> (Pos, Pos) {
	let t = &w.doc.body;
	let mut start = at;
	while let Some(q) = t.prev(&w.s, start) {
		if t.char_at(&w.s, q) == Some('\r') {
			break;
		}
		start = q;
	}
	let mut end = t.end();
	for (p, c) in t.chars(&w.s, at..t.end()) {
		if c == '\r' {
			end = t.next(&w.s, p).unwrap_or(t.end());
			break;
		}
	}
	(start, end)
}

fn pfmt_of_mark(w: &W, mark: Pos) -> PFmt {
	let i = w.doc.body.pfmt_at(&w.s, mark.raw()).unwrap();
	w.doc.pfmts.get(&w.s, i).unwrap()
}

fn cfmt_of(w: &W, at: Pos) -> CFmt {
	let i = w.doc.body.cfmt_at(&w.s, at.raw()).unwrap();
	w.doc.cfmts.get(&w.s, i).unwrap()
}

fn base_of(_: &W) -> CFmt {
	BASE
}

fn apply_char(cf: CFmt, code: Code) -> CFmt {
	match code {
		Code::On(f) => f.set(cf, true),
		Code::Off(f) => f.set(cf, false),
		Code::Font(font) => CFmt { font, ..cf },
		Code::Size(size) => CFmt { size, ..cf },
		Code::Colour(colour) => CFmt { colour, ..cf },
		_ => cf,
	}
}

/// True when the character at `at` is the mark of an empty paragraph (the only character the paragraph has).
fn empty_para_mark(w: &W, at: Pos, c: char) -> bool {
	c == '\r'
		&& w.doc
			.body
			.prev(&w.s, at)
			.is_none_or(|q| w.doc.body.char_at(&w.s, q) == Some('\r'))
}

/// A format's difference from another, as the attributes that differ.
fn attrs(a: CFmt, b: CFmt) -> Vec<String> {
	let mut out = Vec::new();
	for f in Flag::ON_ORDER {
		if f.is_on(a) != f.is_on(b) {
			out.push(flag_name(f).to_string());
		}
	}
	if a.font != b.font {
		out.push("font".into());
	}
	if a.size != b.size {
		out.push("size".into());
	}
	if a.colour != b.colour {
		out.push("colour".into());
	}
	out.sort();
	out
}

fn code_attr(code: Code) -> Option<String> {
	match code {
		Code::On(f) | Code::Off(f) => Some(flag_name(f).to_string()),
		Code::Font(_) => Some("font".into()),
		Code::Size(_) => Some("size".into()),
		Code::Colour(_) => Some("colour".into()),
		_ => None,
	}
}

/// A document's formats as the editor would see them: the character format of every character and the paragraph format of every
/// mark, with the text.
fn snapshot(w: &W) -> Vec<(u32, char, CFmt, Option<PFmt>)> {
	let t = &w.doc.body;
	t.chars(&w.s, t.start()..t.end())
		.map(|(p, c)| {
			let pf = (c == '\r').then(|| pfmt_of_mark(w, p));
			(p.raw(), c, cfmt_of(w, p), pf)
		})
		.collect()
}

fn qld_bytes(w: &W) -> Vec<u8> {
	struct V(Vec<u8>);
	impl Sink for V {
		fn write(&mut self, data: &[u8]) -> bool {
			self.0.extend_from_slice(data);
			true
		}
	}
	let mut v = V(Vec::new());
	quill_formats::qld::write(&w.doc, &w.s, &mut v).unwrap();
	v.0
}

/// Decode: the tokens, applied in order from the base, give every character its format and every paragraph its.
fn check_decode(w: &W) {
	let toks = w.tokens();
	let mut cf = base_of(w);
	let (mut align, mut spacing, mut left, mut right, mut first, mut before, mut after, mut tabset) =
		(0, 0, 0, 0, 0, 0, 0, NO_TABS);
	let (mut flags, mut list, mut level) = (0u16, 0u16, 0u8);
	for t in &toks {
		match *t {
			Token::Code { code, .. } => {
				cf = apply_char(cf, code);
				match code {
					Code::Align(v) => align = v,
					Code::Spacing(v) => spacing = v,
					Code::LeftIndent(v) => left = v,
					Code::RightIndent(v) => right = v,
					Code::FirstLine(v) => first = v,
					Code::Before(v) => before = v,
					Code::After(v) => after = v,
					Code::TabSet(v) => tabset = v,
					Code::PageBreak => flags |= 2,
					Code::Restart => flags |= 8,
					Code::List {
						numbered,
						list: l,
						level: lv,
					} => {
						flags |= if numbered { 4 } else { 1 };
						list = l;
						level = lv;
					}
					_ => {}
				}
			}
			Token::Char { at, ch, .. } => {
				if ch == '\r' {
					let want = pfmt_of_mark(w, at);
					let got = PFmt {
						align,
						spacing,
						flags,
						list,
						level,
						tabset,
						left,
						right,
						first,
						before,
						after,
					};
					assert_eq!(got, want, "paragraph ending at {}", at.raw());
					flags = 0;
					list = 0;
					level = 0;
					if empty_para_mark(w, at, ch) {
						assert_eq!(cf, cfmt_of(w, at), "empty paragraph at {}", at.raw());
					}
				} else {
					assert_eq!(cf, cfmt_of(w, at), "character at {}", at.raw());
				}
			}
		}
	}
}

/// Pairs: every Off follows its On with none between; no cluster holds an attribute twice (ranks rise strictly).
fn check_pairs(w: &W) {
	let base = base_of(w);
	let mut open: Vec<(Flag, bool)> = Flag::ON_ORDER.iter().map(|f| (*f, f.is_on(base))).collect();
	let mut last: Option<(Pos, u8)> = None;
	for t in w.tokens() {
		match t {
			Token::Code { at, code, .. } => {
				let rank = code.rank();
				if let Some((p, r)) = last {
					if p == at {
						assert!(rank > r, "cluster at {} out of order", at.raw());
					}
				}
				last = Some((at, rank));
				match code {
					Code::On(f) => {
						let slot = open.iter_mut().find(|(g, _)| *g == f).unwrap();
						assert!(!slot.1, "{f:?} on twice");
						slot.1 = true;
					}
					Code::Off(f) => {
						let slot = open.iter_mut().find(|(g, _)| *g == f).unwrap();
						assert!(slot.1, "{f:?} off with no on");
						slot.1 = false;
					}
					_ => {}
				}
			}
			Token::Char { .. } => last = None,
		}
	}
}

/// Prefix: for every cluster and every k, the first k codes are the difference from the state before to `state_after(k)`, and the
/// rest are the difference from there to the state after. The random-access cluster is the streamed one.
fn check_prefix(w: &W) {
	let t = &w.doc.body;
	let mut cf = base_of(w);
	let mut it = w.tokens().into_iter().peekable();
	for (at, _) in t.chars(&w.s, t.start()..t.end()) {
		let mut codes = Vec::new();
		while let Some(Token::Code { at: a, code, .. }) = it.peek().copied() {
			if a != at {
				break;
			}
			codes.push(code);
			it.next();
		}
		it.next(); // the character
		let cluster = Cluster::at(&w.doc, t, &w.s, at, None);
		assert_eq!(cluster.as_slice(), &codes[..], "cluster at {}", at.raw());
		let before = cf;
		let after = codes.iter().fold(before, |c, k| apply_char(c, *k));
		for k in 0..=codes.len() {
			let mid = cluster.state_after(k, before);
			let mut first: Vec<String> =
				codes.iter().take(k).filter_map(|c| code_attr(*c)).collect();
			first.sort();
			let mut rest: Vec<String> =
				codes.iter().skip(k).filter_map(|c| code_attr(*c)).collect();
			rest.sort();
			assert_eq!(attrs(before, mid), first, "k {k} at {}", at.raw());
			assert_eq!(attrs(mid, after), rest, "k {k} at {}", at.raw());
		}
		cf = after;
	}
}

/// Stepping: Right from the start visits every token once and ends at the end; Left from the end visits them in reverse.
fn check_stepping(w: &W) {
	let t = &w.doc.body;
	let toks = w.tokens();
	let style = |_: Pos| None;
	let (mut at, mut slot) = (t.start(), 0u8);
	let mut seen = Vec::new();
	while let Some((p, k)) = step_right(&w.doc, t, &w.s, at, slot, style) {
		seen.push(token_at(&w.doc, t, &w.s, at, slot, None).unwrap());
		at = p;
		slot = k;
	}
	assert_eq!(seen, toks);
	assert_eq!((at, slot), (t.end(), 0));
	let mut back = Vec::new();
	while let Some((p, k)) = step_left(&w.doc, t, &w.s, at, slot, style) {
		back.push(token_at(&w.doc, t, &w.s, p, k, None).unwrap());
		at = p;
		slot = k;
	}
	back.reverse();
	assert_eq!(back, toks);
	assert_eq!((at, slot), (t.start(), 0));
}

/// Carries out a removal plan with the text's own calls, in one undo group.
fn carry_out(w: &mut W, plan: Removal) {
	w.doc.body.begin_group(LABEL);
	match plan {
		Removal::Chars { lo, hi, change } => {
			let mut runs = Vec::new();
			w.doc
				.body
				.for_each_run(&w.s, lo.raw(), hi.raw() - lo.raw(), |p, piece| {
					runs.push((p, piece.len, piece.cfmt));
				});
			for (p, len, cfi) in runs {
				let cf = w.doc.cfmts.get(&w.s, cfi).unwrap();
				let idx = w.doc.cfmts.intern(&mut w.s, change.apply(cf)).unwrap();
				w.doc.body.set_cfmt(&mut w.s, p, len, idx, LABEL).unwrap();
			}
		}
		Removal::Paras { first, end, change } => {
			let mut at = first;
			while at < end {
				let (start, after) = para_range(w, at);
				let mark = w.doc.body.prev(&w.s, after).unwrap();
				let new = change.apply(pfmt_of_mark(w, mark));
				let idx = w.doc.pfmts.intern(&mut w.s, new).unwrap();
				w.doc
					.body
					.set_pfmt_range(&mut w.s, start..after, idx, LABEL)
					.unwrap();
				at = after;
			}
		}
		Removal::ParaFlag { para, bit } => {
			let (start, after) = para_range(w, para);
			let mark = w.doc.body.prev(&w.s, after).unwrap();
			let pf = pfmt_of_mark(w, mark);
			let idx = w
				.doc
				.pfmts
				.intern(
					&mut w.s,
					PFmt {
						flags: pf.flags & !bit,
						..pf
					},
				)
				.unwrap();
			w.doc
				.body
				.set_pfmt_range(&mut w.s, start..after, idx, LABEL)
				.unwrap();
		}
		Removal::EndList { para } => {
			let (start, after) = para_range(w, para);
			let mark = w.doc.body.prev(&w.s, after).unwrap();
			let pf = pfmt_of_mark(w, mark);
			let idx = w
				.doc
				.pfmts
				.intern(
					&mut w.s,
					PFmt {
						flags: pf.flags & !5,
						left: 0,
						first: 0,
						level: 0,
						..pf
					},
				)
				.unwrap();
			w.doc
				.body
				.set_pfmt_range(&mut w.s, start..after, idx, LABEL)
				.unwrap();
		}
		Removal::Normal { .. } | Removal::Char { .. } => unreachable!("not generated here"),
	}
	w.doc.body.end_group();
}

/// Delete: carrying out the plan for a code changes only that attribute and only inside the extent, never raises the piece count,
/// makes the code (and its partner) go, and Undo gives the document back byte for byte, Redo the deleted form.
fn check_delete(w: &mut W, pick: usize) {
	let toks: Vec<(Pos, u8, Code)> = w
		.tokens()
		.into_iter()
		.filter_map(|t| match t {
			Token::Code { at, slot, code } => Some((at, slot, code)),
			_ => None,
		})
		.collect();
	if toks.is_empty() {
		return;
	}
	let (at, slot, code) = toks[pick % toks.len()];
	let plan = removal(&w.doc, &w.doc.body, &w.s, at, slot, None).unwrap();
	let shown = extent(&w.doc, &w.doc.body, &w.s, at, slot, None).unwrap();
	// The format tables only grow, so a first round puts every format the edit needs in them and takes it back; the byte for byte
	// comparison below is then about the text and its runs.
	carry_out(w, plan);
	assert!(w.doc.body.undo(&mut w.s).unwrap());
	w.doc.body.forget_history(&mut w.s);
	let before = snapshot(w);
	let bytes = qld_bytes(w);
	let pieces = w.doc.body.piece_count();
	let in_range = |p: u32, lo: Pos, hi: Pos| p >= lo.raw() && p < hi.raw();
	// What each character and mark should become.
	let mut want = before.clone();
	match (plan, shown) {
		(Removal::Chars { lo, hi, change }, Extent::Chars { lo: l, hi: h }) => {
			// The plan may start at the mark of a non-empty paragraph just before the extent.
			let t = &w.doc.body;
			assert!(
				lo == l || (t.next(&w.s, lo) == Some(l) && t.char_at(&w.s, lo) == Some('\r')),
				"{code:?}: plan {lo:?}, extent {l:?}"
			);
			assert!(
				hi == h || (t.next(&w.s, hi) == Some(h) && t.char_at(&w.s, hi) == Some('\r')),
				"{code:?}: plan {hi:?}, extent {h:?}"
			);
			assert!(l <= at && at < h || h == at, "{code:?} outside its extent");
			for e in &mut want {
				if in_range(e.0, lo, hi) {
					e.2 = change.apply(e.2);
				}
			}
		}
		(Removal::Paras { first, end, change }, Extent::Paras { first: f, end: n }) => {
			assert_eq!((first, end), (f, n));
			assert_eq!(first, at);
			for e in &mut want {
				if let (true, Some(pf)) = (in_range(e.0, first, end), e.3) {
					e.3 = Some(change.apply(pf));
				}
			}
		}
		(Removal::ParaFlag { para, bit }, Extent::Para { start }) => {
			assert_eq!((para, para), (start, at));
			let (_, after) = para_range(w, para);
			for e in &mut want {
				if let (true, Some(pf)) = (in_range(e.0, para, after), e.3) {
					e.3 = Some(PFmt {
						flags: pf.flags & !bit,
						..pf
					});
				}
			}
		}
		(Removal::EndList { para }, Extent::Para { start }) => {
			assert_eq!((para, para), (start, at));
			let (_, after) = para_range(w, para);
			for e in &mut want {
				if let (true, Some(pf)) = (in_range(e.0, para, after), e.3) {
					e.3 = Some(PFmt {
						flags: pf.flags & !5,
						left: 0,
						first: 0,
						level: 0,
						..pf
					});
				}
			}
		}
		other => panic!("{code:?}: {other:?}"),
	}
	carry_out(w, plan);
	let after = snapshot(w);
	assert!(
		after == want,
		"{code:?} at {}: {after:?} against {want:?}",
		at.raw()
	);
	// A character change only merges runs. A paragraph change writes the format on every piece of the paragraph, as the editor's
	// own paragraph commands do, so it may split a piece that held stale paragraph formats: that is not held to the count.
	if matches!(plan, Removal::Chars { .. }) {
		assert!(
			w.doc.body.piece_count() <= pieces,
			"pieces rose from {pieces} to {}: {code:?} at {}",
			w.doc.body.piece_count(),
			at.raw()
		);
	}
	// The code is gone; its partner is too.
	let here = Cluster::at(&w.doc, &w.doc.body, &w.s, at, None);
	assert!(!here.as_slice().contains(&code), "{code:?} still there");
	if let (Code::On(f), Extent::Chars { hi, .. }) = (code, shown) {
		if hi < w.doc.body.end() {
			let c = Cluster::at(&w.doc, &w.doc.body, &w.s, hi, None);
			assert!(
				!c.as_slice().contains(&Code::Off(f)),
				"partner of {code:?} still there"
			);
		}
	}
	if let (Code::Off(f), Extent::Chars { lo, .. }) = (code, shown) {
		let c = Cluster::at(&w.doc, &w.doc.body, &w.s, lo, None);
		assert!(
			!c.as_slice().contains(&Code::On(f)),
			"partner of {code:?} still there"
		);
	}
	// Undo is one step and byte for byte; Redo deletes again.
	assert!(w.doc.body.undo(&mut w.s).unwrap());
	assert!(snapshot(w) == before, "undo of {code:?} at {}", at.raw());
	assert!(qld_bytes(w) == bytes, "undo of {code:?} at {}", at.raw());
	assert!(w.doc.body.redo(&mut w.s).unwrap());
	assert!(snapshot(w) == after, "redo of {code:?} at {}", at.raw());
	assert!(w.doc.body.undo(&mut w.s).unwrap());
}

/// Typing: text typed at `(p, k)` in the format the first k codes make has the first k character codes before it and the rest after.
fn check_typing(w: &mut W, sel: usize, k_sel: usize) {
	let t = &w.doc.body;
	let ats: Vec<Pos> = t.chars(&w.s, t.start()..t.end()).map(|(p, _)| p).collect();
	if ats.is_empty() {
		return;
	}
	let at = ats[sel % ats.len()];
	let c = t.char_at(&w.s, at).unwrap();
	let cluster = Cluster::at(&w.doc, t, &w.s, at, None);
	let k = k_sel % (cluster.len() + 1);
	// The state before `at`: decode up to it.
	let mut cf = base_of(w);
	for tok in w.tokens() {
		match tok {
			Token::Code { at: a, code, .. } if a < at => cf = apply_char(cf, code),
			Token::Char { at: a, .. } if a >= at => break,
			_ => {}
		}
	}
	let was_empty_mark = empty_para_mark(w, at, c);
	let typed = cluster.state_after(k, cf);
	let idx = w.doc.cfmts.intern(&mut w.s, typed).unwrap();
	let pf0 = 0;
	w.doc
		.body
		.insert_str(&mut w.s, at, "z", idx, pf0, LABEL)
		.unwrap();
	let char_codes = |c: &Cluster, from: usize, to: usize| -> Vec<Code> {
		c.as_slice()
			.iter()
			.skip(from)
			.take(to - from)
			.copied()
			.filter(|x| !x.is_paragraph())
			.collect()
	};
	let t = &w.doc.body;
	let new = Cluster::at(&w.doc, t, &w.s, at, None);
	let new_chars: Vec<Code> = new
		.as_slice()
		.iter()
		.copied()
		.filter(|x| !x.is_paragraph())
		.collect();
	assert_eq!(
		new_chars,
		char_codes(&cluster, 0, k),
		"before the typed character"
	);
	let next = t.next(&w.s, at).unwrap();
	let rest = Cluster::at(&w.doc, t, &w.s, next, None);
	if was_empty_mark {
		// The mark's own format no longer counts: its paragraph has text now.
		assert!(rest.is_empty());
	} else {
		assert_eq!(
			rest.as_slice(),
			&char_codes(&cluster, k, cluster.len())[..],
			"after the typed character"
		);
	}
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(10_000))]

	#[test]
	fn codes_decode_pair_prefix_and_step(ops in proptest::collection::vec(op(), 0..14)) {
		let w = build(&ops);
		check_decode(&w);
		check_pairs(&w);
		check_prefix(&w);
		check_stepping(&w);
	}

	#[test]
	fn deleting_a_code_changes_only_its_extent_and_undoes(
		ops in proptest::collection::vec(op(), 0..14),
		pick in any::<usize>(),
	) {
		let mut w = build(&ops);
		check_delete(&mut w, pick);
	}

	#[test]
	fn typing_at_a_slot_splits_the_cluster(
		ops in proptest::collection::vec(op(), 0..14),
		sel in any::<usize>(),
		k in any::<usize>(),
	) {
		let mut w = build(&ops);
		check_typing(&mut w, sel, k);
	}
}
