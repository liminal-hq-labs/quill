// quill-menu: the commands and the menu tree.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What a menu item or a toolbar button asks for: [`Command`], the menu tree every shell builds its menus from ([`menu_items`], [`Item`],
//! the mnemonics, [`slot`]), the tooltips and status-line sentences ([`command_tip`], [`command_hint`]) and the command numbers the
//! Windows menus use ([`command_id`], [`command_for_id`]). `quill-app` re-exports all of it.

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

/// Menus on the bar.
pub const MENU_COUNT: u8 = 9;

/// A command from a menu or a key.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Command {
	/// File > New.
	New,
	/// File > Open.
	Open,
	/// File > Save.
	Save,
	/// File > Save As.
	SaveAs,
	/// File > Exit.
	Exit,
	/// Edit > Undo.
	Undo,
	/// Edit > Redo.
	Redo,
	/// Paragraph > Bullets.
	Bullets,
	/// Paragraph > Numbering.
	Numbering,
	/// Paragraph > Increase Level.
	LevelUp,
	/// Paragraph > Decrease Level.
	LevelDown,
	/// Document > Header, Footer, First Page Header or First Page Footer (1 to 4), or back to the body (0).
	View(u8),
	/// Insert > Page Number, Page Count, Date or File Name (1 to 4).
	Field(u8),
	/// Document > Different First Page.
	FirstPage,
	/// Edit > Cut.
	Cut,
	/// Edit > Copy.
	Copy,
	/// Edit > Paste.
	Paste,
	/// Edit > Select All.
	SelectAll,
	/// Character > Fonts.
	Fonts,
	/// Paragraph > Tabs.
	Tabs,
	/// Help > About Quill.
	About,
	/// Help > Contents (F1): the Windows builds open QUILL.HLP in WinHelp.
	Help,
	/// Insert > Page Break (Ctrl+Enter).
	PageBreak,
	/// Insert > Picture.
	Picture,
	/// File > Print.
	Print,
	/// View > Toolbar (1), Ruler (2), Status Bar (4) or Formatting Bar (8).
	Chrome(u8),
	/// Find > Spelling (F7).
	Spelling,
	/// Find > Check Spelling as You Type.
	SpellAsYouType,
	/// File > Print Preview (Windows builds only).
	Preview,
	/// File > Print Setup (Windows builds only).
	PrintSetup,
	/// File > one of the recent files (0 to 3).
	Recent(u8),
	/// Find > Find.
	Find,
	/// Find > Find Next.
	FindNext,
	/// Find > Replace.
	Replace,
	/// Character > Regular.
	Regular,
	/// Character > Bold.
	Bold,
	/// Character > Italic.
	Italic,
	/// Character > Underline.
	Underline,
	/// Character > Strikethrough.
	Strike,
	/// Character > Superscript.
	Super,
	/// Character > Subscript.
	Sub,
	/// Paragraph > Left, Centred, Right or Justified (0 to 3).
	Align(u8),
	/// Paragraph > Single, 1½ or Double Space (0 to 2).
	Spacing(u8),
	/// View > Zoom: a percentage from 25 to 200, or 0 for the page's width. It changes only the view, so a build with no zoom ignores it.
	Zoom(u16),
	/// View > Zoom In: the next level above the zoom the page is drawn at now (the rule the zoom box's plus button follows). Nothing happens at the top.
	ZoomIn,
	/// View > Zoom Out: the next level below the zoom the page is drawn at now, as the minus button does. Nothing happens at the bottom.
	ZoomOut,
	/// View > Reveal Codes (Alt+F3): shows or hides the pane of formatting codes under the page. A build that draws no pane does nothing.
	RevealCodes,
}

/// Undo step labels.
pub mod label {
	/// Typing.
	pub const TYPING: u8 = 1;
	/// Deleting.
	pub const DELETE: u8 = 2;
	/// Character formatting.
	pub const CHAR_FORMAT: u8 = 3;
	/// Paragraph formatting.
	pub const PARA_FORMAT: u8 = 4;
	/// Sizing a picture.
	pub const SIZE_PICTURE: u8 = 5;
	/// Deleting a code in the Reveal Codes pane (`Delete Code`).
	pub const DELETE_CODE: u8 = 6;
}

impl Command {
	/// True when the command may run again while its key is held: the ones that step through a history or a size.
	pub fn repeats(self) -> bool {
		matches!(
			self,
			Command::Undo | Command::Redo | Command::Zoom(_) | Command::ZoomIn | Command::ZoomOut
		)
	}
}

/// The mnemonic of a label written with an `&` before the letter, as the lower-case letter or digit.
pub fn mnemonic(label: &str) -> Option<u8> {
	let mut it = label.bytes();
	while let Some(b) = it.next() {
		if b == b'&' {
			return it.next().map(|c| c.to_ascii_lowercase());
		}
	}
	None
}

/// The menu whose title has the mnemonic `c` (a lower-case letter).
pub fn menu_for_mnemonic(c: u8) -> Option<u8> {
	(0..MENU_COUNT).find(|m| {
		mnemonic(core::str::from_utf8(menu_title(*m)).unwrap_or("")) == Some(c)
			&& !menu_items(*m).is_empty()
	})
}

/// The item of menu `menu` whose mnemonic is `c`, counting the recent files of File (1 to 4) after its own items.
pub fn item_for_mnemonic(menu: u8, c: u8, recents: usize, text: bool) -> Option<usize> {
	let items = menu_items_for(menu, text);
	if let Some(i) = items.iter().position(|it| mnemonic(it.label) == Some(c)) {
		return Some(i);
	}
	let n = usize::from(c.wrapping_sub(b'1'));
	(menu == 0 && n < recents).then(|| items.len().saturating_sub(1) + n)
}

/// The title of menu `menu`, with `&` before its mnemonic.
pub fn menu_title(menu: u8) -> &'static [u8] {
	MENU_TITLES.get(usize::from(menu)).copied().unwrap_or(b"")
}

const MENU_TITLES: [&[u8]; 9] = [
	b"&File",
	b"&Edit",
	b"&Insert",
	b"Fi&nd",
	b"&Character",
	b"&Paragraph",
	b"&Document",
	b"&View",
	b"&Help",
];
/// A pull-down item.
pub struct Item {
	/// The text, with its ellipsis.
	pub label: &'static str,
	/// The accelerator shown at the right.
	pub accel: &'static str,
	/// The command it runs; for an item with a submenu, the command its first entry runs, so a menu that cannot open submenus (the
	/// DOS text menu) still has something sensible to do.
	pub command: Command,
	/// True when a separator rule is drawn above this item, which starts a new group.
	pub rule: bool,
	/// The entries of a submenu that opens from this item; empty for an ordinary item.
	pub sub: &'static [Item],
}

impl Item {
	/// The accelerator as the DOS screens name it: their keys are read from the BIOS, which gives Alt with a digit, minus or the keypad's plus and no Ctrl with those (DOS-105).
	pub const fn dos_accel(&self) -> &'static str {
		match self.command {
			Command::Zoom(0) if !self.accel.is_empty() => "Alt+0",
			Command::ZoomIn => "Alt+Num +",
			Command::ZoomOut => "Alt+-",
			_ => self.accel,
		}
	}
}

const fn item(label: &'static str, accel: &'static str, command: Command) -> Item {
	Item {
		label,
		accel,
		command,
		rule: false,
		sub: &[],
	}
}

/// The same item, with a separator rule above it.
const fn rule(i: Item) -> Item {
	Item { rule: true, ..i }
}

/// An item that opens a submenu.
const fn submenu(label: &'static str, command: Command, sub: &'static [Item]) -> Item {
	Item {
		label,
		accel: "",
		command,
		rule: false,
		sub,
	}
}

const ZOOM: [Item; 5] = [
	item("&Page Width", "Ctrl+0", Command::Zoom(0)),
	item("&150%", "", Command::Zoom(150)),
	item("1&00%", "", Command::Zoom(100)),
	item("&75%", "", Command::Zoom(75)),
	item("&50%", "", Command::Zoom(50)),
];
const FIND: [Item; 5] = [
	item("&Find...", "Ctrl+F", Command::Find),
	item("Find &Next", "F3", Command::FindNext),
	item("&Replace...", "Ctrl+H", Command::Replace),
	rule(item("&Spelling...", "F7", Command::Spelling)),
	item("&Check Spelling as You Type", "", Command::SpellAsYouType),
];
const INSERT: [Item; 7] = [
	item("Page &Break", "Ctrl+Enter", Command::PageBreak),
	item("&Picture...", "", Command::Picture),
	rule(item("Page &Number", "", Command::Field(1))),
	item("Page &Count", "", Command::Field(2)),
	item("&Date", "", Command::Field(3)),
	item("&File Name", "", Command::Field(4)),
	item("&Time", "", Command::Field(5)),
];
const DOCUMENT: [Item; 6] = [
	item("&Header", "", Command::View(1)),
	item("&Footer", "", Command::View(2)),
	item("Fir&st Page Header", "", Command::View(3)),
	item("First &Page Footer", "", Command::View(4)),
	item("&Different First Page", "", Command::FirstPage),
	rule(item("&Return to Document", "", Command::View(0))),
];
const VIEW: [Item; 8] = [
	item("&Toolbar", "", Command::Chrome(1)),
	item("&Formatting Bar", "", Command::Chrome(8)),
	item("&Ruler", "", Command::Chrome(2)),
	item("&Status Bar", "", Command::Chrome(4)),
	rule(item("Zoom &In", "Ctrl+Num +", Command::ZoomIn)),
	item("Zoom &Out", "Ctrl+-", Command::ZoomOut),
	submenu("&Zoom", Command::Zoom(0), &ZOOM),
	rule(item("Reveal &Codes", "Alt+F3", Command::RevealCodes)),
];
const HELP: [Item; 2] = [
	item("&Contents", "F1", Command::Help),
	item("&About Quill...", "", Command::About),
];
const FILE: [Item; 8] = [
	item("&New", "Ctrl+N", Command::New),
	item("&Open...", "Ctrl+O", Command::Open),
	rule(item("&Save", "Ctrl+S", Command::Save)),
	item("Save &As...", "", Command::SaveAs),
	rule(item("&Print...", "Ctrl+P", Command::Print)),
	item("Print Pre&view", "", Command::Preview),
	item("Print Set&up...", "", Command::PrintSetup),
	rule(item("E&xit", "Ctrl+Q", Command::Exit)),
];
const EDIT: [Item; 6] = [
	item("&Undo", "Ctrl+Z", Command::Undo),
	item("&Redo", "Ctrl+Y", Command::Redo),
	rule(item("Cu&t", "Ctrl+X", Command::Cut)),
	item("&Copy", "Ctrl+C", Command::Copy),
	item("&Paste", "Ctrl+V", Command::Paste),
	rule(item("Select A&ll", "Ctrl+A", Command::SelectAll)),
];
const CHARACTER: [Item; 8] = [
	item("&Regular", "F5", Command::Regular),
	rule(item("&Bold", "Ctrl+B", Command::Bold)),
	item("&Italic", "Ctrl+I", Command::Italic),
	item("&Underline", "Ctrl+U", Command::Underline),
	item("Stri&kethrough", "", Command::Strike),
	rule(item("Su&perscript", "Ctrl+Shift+=", Command::Super)),
	item("Subs&cript", "Ctrl+=", Command::Sub),
	rule(item("&Fonts...", "", Command::Fonts)),
];
const PARAGRAPH: [Item; 12] = [
	item("&Left", "Ctrl+L", Command::Align(0)),
	item("&Centred", "Ctrl+E", Command::Align(1)),
	item("&Right", "Ctrl+R", Command::Align(2)),
	item("&Justified", "Ctrl+J", Command::Align(3)),
	rule(item("&Single Space", "Ctrl+1", Command::Spacing(0))),
	item("&1\u{bd} Space", "Ctrl+5", Command::Spacing(1)),
	item("&Double Space", "Ctrl+2", Command::Spacing(2)),
	rule(item("&Bullets", "", Command::Bullets)),
	item("&Numbering", "", Command::Numbering),
	item("&Increase Level", "", Command::LevelUp),
	item("Decrease Le&vel", "", Command::LevelDown),
	rule(item("&Tabs...", "", Command::Tabs)),
];

/// File as the DOS text menu has it: the SPEC leaves out Print Preview and Print Setup there.
const FILE_TEXT: [Item; 6] = [
	item("&New", "Ctrl+N", Command::New),
	item("&Open...", "Ctrl+O", Command::Open),
	rule(item("&Save", "Ctrl+S", Command::Save)),
	item("Save &As...", "", Command::SaveAs),
	rule(item("&Print...", "Ctrl+P", Command::Print)),
	rule(item("E&xit", "Ctrl+Q", Command::Exit)),
];

/// What a place in an open menu holds: one of its own items, or one of the recent files.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Slot {
	/// The item at this index of the menu's items.
	Item(usize),
	/// The recent file at this index.
	Recent(usize),
}

/// What place `at` of the File menu holds when `recents` recent files are listed: the recent files go between the last group and the
/// last item (Exit), as on Windows. Other menus have no recent files; pass 0.
pub fn slot(items: usize, recents: usize, at: usize) -> Slot {
	let before = items.saturating_sub(1);
	if recents == 0 || at < before {
		Slot::Item(at)
	} else if at < before + recents {
		Slot::Recent(at - before)
	} else {
		Slot::Item(at - recents)
	}
}

/// The items menu `menu` shows in a shell: `text` is true for the text menu bar (DOS), which has fewer items in File than the
/// Windows menus have; everywhere else it is [`menu_items`].
pub fn menu_items_for(menu: u8, text: bool) -> &'static [Item] {
	if text && menu == 0 {
		&FILE_TEXT
	} else {
		menu_items(menu)
	}
}

/// The items of menu `menu` (0 File to 7 Help); empty for a menu that has none yet.
pub fn menu_items(menu: u8) -> &'static [Item] {
	match menu {
		0 => &FILE,
		1 => &EDIT,
		2 => &INSERT,
		3 => &FIND,
		4 => &CHARACTER,
		5 => &PARAGRAPH,
		6 => &DOCUMENT,
		7 => &VIEW,
		8 => &HELP,
		_ => &[],
	}
}

/// The short name of a command, as a tooltip on its toolbar button shows it.
pub fn command_tip(c: Command) -> &'static str {
	match c {
		Command::New => "New",
		Command::Open => "Open",
		Command::Save => "Save",
		Command::SaveAs => "Save As",
		Command::Print => "Print",
		Command::Preview => "Print Preview",
		Command::PrintSetup => "Print Setup",
		Command::Exit => "Exit",
		Command::Cut => "Cut",
		Command::Copy => "Copy",
		Command::Paste => "Paste",
		Command::Undo => "Undo",
		Command::Redo => "Redo",
		Command::SelectAll => "Select All",
		Command::Spelling => "Spelling",
		Command::SpellAsYouType => "Check Spelling as You Type",
		Command::Find => "Find",
		Command::FindNext => "Find Next",
		Command::Replace => "Replace",
		Command::Bold => "Bold",
		Command::Italic => "Italic",
		Command::Underline => "Underline",
		Command::Strike => "Strikethrough",
		Command::Super => "Superscript",
		Command::Sub => "Subscript",
		Command::Regular => "Regular",
		Command::Fonts => "Fonts",
		Command::Align(0) => "Align Left",
		Command::Align(1) => "Centre",
		Command::Align(2) => "Align Right",
		Command::Align(_) => "Justify",
		Command::Spacing(0) => "Single Space",
		Command::Spacing(1) => "1\u{bd} Space",
		Command::Spacing(_) => "Double Space",
		Command::Bullets => "Bullets",
		Command::Numbering => "Numbering",
		Command::LevelUp => "Increase Level",
		Command::LevelDown => "Decrease Level",
		Command::Tabs => "Tabs",
		Command::PageBreak => "Page Break",
		Command::Picture => "Picture",
		Command::Field(1) => "Page Number",
		Command::Field(2) => "Page Count",
		Command::Field(3) => "Date",
		Command::Field(4) => "File Name",
		Command::Field(_) => "Time",
		Command::Help => "Help Contents",
		Command::About => "About Quill",
		Command::RevealCodes => "Reveal Codes",
		_ => "",
	}
}

/// The tooltip of the drop-down boxes on the formatting bar: 0 the style box, 1 the font box, anything else the size box.
pub fn combo_tip(i: u8) -> &'static str {
	match i {
		0 => "Style",
		1 => "Font",
		_ => "Font Size",
	}
}

/// The status-line sentence for the drop-down boxes, by the same numbers as [`combo_tip`].
pub fn combo_hint(i: u8) -> &'static str {
	match i {
		0 => "Choose a paragraph style",
		1 => "Choose a font",
		_ => "Choose a size for the text",
	}
}

/// The tooltip and the status-line sentence of the text colour button.
pub const COLOUR_TIP: &str = "Font Colour";
/// The status-line sentence of the text colour button.
pub const COLOUR_HINT: &str = "Choose a colour for the selected text";

/// The sentence the status line shows while a menu item or a toolbar button is under the pointer.
pub fn command_hint(c: Command) -> &'static str {
	match c {
		Command::New => "Start a new, empty document",
		Command::Open => "Open an existing document",
		Command::Save => "Save the document under its own name",
		Command::SaveAs => "Save the document under a new name",
		Command::Print => "Print the document",
		Command::Preview => "Show the pages as they will print",
		Command::PrintSetup => "Choose the printer and the paper",
		Command::Exit => "Quit Quill",
		Command::Recent(_) => "Open this document",
		Command::Cut => "Move the selection to the clipboard",
		Command::Copy => "Copy the selection to the clipboard",
		Command::Paste => "Insert the clipboard's contents at the caret",
		Command::Undo => "Undo the last change",
		Command::Redo => "Redo the change that was undone",
		Command::SelectAll => "Select the whole document",
		Command::Spelling => "Check the spelling of the document",
		Command::SpellAsYouType => "Underline misspelled words as you type",
		Command::Find => "Find text in the document",
		Command::FindNext => "Find the next match",
		Command::Replace => "Find text and replace it",
		Command::Bold => "Make the selection bold",
		Command::Italic => "Make the selection italic",
		Command::Underline => "Underline the selection",
		Command::Strike => "Strike through the selection",
		Command::Super => "Raise the selection above the line",
		Command::Sub => "Lower the selection below the line",
		Command::Regular => "Remove bold, italic, underline and the other effects",
		Command::Fonts => "Choose the font, style and size",
		Command::Align(0) => "Align the paragraph with the left margin",
		Command::Align(1) => "Centre the paragraph between the margins",
		Command::Align(2) => "Align the paragraph with the right margin",
		Command::Align(_) => "Spread the paragraph between both margins",
		Command::Spacing(0) => "Single-space the paragraph",
		Command::Spacing(1) => "Space the paragraph at one and a half lines",
		Command::Spacing(_) => "Double-space the paragraph",
		Command::Bullets => "Start or stop a bulleted list",
		Command::Numbering => "Start or stop a numbered list",
		Command::LevelUp => "Move the list item in a level",
		Command::LevelDown => "Move the list item out a level",
		Command::Tabs => "Set the tab stops",
		Command::PageBreak => "Start a new page at the caret",
		Command::Picture => "Insert a picture from a file",
		Command::Field(1) => "Insert the number of the page",
		Command::Field(2) => "Insert the number of pages",
		Command::Field(3) => "Insert today's date",
		Command::Field(4) => "Insert the name of the file",
		Command::Field(_) => "Insert the time",
		Command::View(0) => "Go back to the body of the document",
		Command::View(_) => "Edit the text that repeats on every page",
		Command::FirstPage => "Give the first page its own header and footer",
		Command::Chrome(1) => "Show or hide the toolbar",
		Command::Chrome(2) => "Show or hide the ruler",
		Command::Chrome(4) => "Show or hide the status bar",
		Command::Chrome(_) => "Show or hide the formatting bar",
		Command::Zoom(0) => "Fit the page to the width of the window",
		Command::Zoom(_) => "Show the page larger or smaller",
		Command::ZoomIn => "Show the page larger",
		Command::ZoomOut => "Show the page smaller",
		Command::RevealCodes => "Show or hide the formatting codes under the page",
		Command::Help => "Open the help contents",
		Command::About => "Show the version and the licence",
	}
}

/// The number of the first command in a Windows menu: the Windows shells number the leaf items of the tree from here, in menu order.
pub const COMMAND_BASE: u16 = 100;

/// The entries of `item` that carry a command: the item itself, or the entries of its submenu when it has one (a submenu's entries are
/// leaves, as every shell and `emit-resources` read them).
fn entries(item: &'static Item) -> &'static [Item] {
	if item.sub.is_empty() {
		core::slice::from_ref(item)
	} else {
		item.sub
	}
}

/// The commands of the menus in the order the Windows shells number them: the entries of each menu in turn (an item with a submenu
/// numbers its entries, not itself), so the n-th is command number `COMMAND_BASE + n`. The tree is the only table: there is none to keep
/// in step with it, and no data of its own.
pub fn commands() -> impl Iterator<Item = Command> {
	(0..MENU_COUNT).flat_map(|m| {
		menu_items(m)
			.iter()
			.flat_map(entries)
			.map(|entry| entry.command)
	})
}

/// The number the Windows menus give `command`, or `None` when no item of the menus runs it (the first item that does, when two do).
pub fn command_id(command: Command) -> Option<u16> {
	let n = commands().position(|c| c == command)?;
	COMMAND_BASE.checked_add(u16::try_from(n).ok()?)
}

/// The command behind menu number `id`, or `None` for a number that is no command's.
pub fn command_for_id(id: u16) -> Option<Command> {
	commands().nth(usize::from(id.checked_sub(COMMAND_BASE)?))
}

/// Every command with its number, in order: what a shell walks to tick or grey the items that follow the editor's state.
pub fn numbered() -> impl Iterator<Item = (u16, Command)> {
	(COMMAND_BASE..).zip(commands())
}
