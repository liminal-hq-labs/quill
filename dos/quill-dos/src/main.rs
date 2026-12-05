// QUILLDOS.EXE: Quill for DOS.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The editor in 80 by 25 text mode, or 80 by 50 with `/50` or `Rows=50` under `[Quill]` in `QUILL.INI`. `QUILLDOS.EXE [FILE]` opens a file. Set `QUILL_DUMP=D:\DUMP.TXT` to write every screen
//! shown, read back from video memory, as golden frames: how the headless tests compare it with the host's.
//!
//! `/G` (or `/GFX`, or `Graphics=1`) runs in graphics instead: a VBE 640 by 480 mode with 256 colours if the card has one, else VGA mode
//! 12h; `/G16` (or `Graphics=16`) takes mode 12h only; `/T` takes text mode back over the setting. The page is drawn with the bitmap
//! strikes of `QUILL.FNT` (`QUILL_FNT` names another file). If the font or the mode is not there, the editor runs in text mode and says so
//! on leaving. In graphics `QUILL_DUMP` writes `frame N crc32 X video Y` per screen (the shadow's CRC-32 and the CRC-32 of the video
//! memory read back), and `QUILL_TIMES` a line of microseconds per screen, to measure with, and `QUILL_KEYS` types the characters it holds instead of reading the keyboard.
#![no_std]
#![no_main]

extern crate alloc;

mod clock;
mod files;
mod gfx;
mod keys;
mod measure;
mod modules;
mod mouse;
mod ps2;
mod video;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use measure::ScreenMeasure;
use quill_app::mouse::{Ctx, Pointer, TextCells};
use quill_app::recovery::AutosaveMode;
use quill_app::script::Step;
use quill_app::{App, Key, Scheme};
use quill_grid::{Grid, GridMeasure};
use quill_heap::HeapStore;
use quill_mouse::Ev;
use quill_paint::pointer::{Gfx, View};
use quill_paint::raster::AnyRaster;
use quill_paint::shell::{self, Graphics};
use quill_picture::WINDOW;
use quill_session::{Pump, Verdict};
use quill_strike::{StrikeMeasure, Strikes};
use rt::dos::{File, Mode};
use rt::env;

rt::entry!(main);

/// Draws the screen. `frame` writes it to the dump as a golden frame; the pointer's cell goes on after the dump, so the frames are the
/// host's.
/// A line of a test log, built without `core::fmt` (the formatter is some 3 KB the shipped program has no other use for).
struct Line(Vec<u8>);

impl Line {
	fn new() -> Self {
		Line(Vec::new())
	}

	fn s(&mut self, s: &str) -> &mut Self {
		self.0.extend_from_slice(s.as_bytes());
		self
	}

	fn dec(&mut self, v: usize) -> &mut Self {
		let mut v = v;
		let mut digits = [0u8; 20];
		let mut i = digits.len();
		loop {
			i -= 1;
			if let Some(d) = digits.get_mut(i) {
				*d = b'0' + (v % 10) as u8;
			}
			v /= 10;
			if v == 0 {
				break;
			}
		}
		self.0.extend_from_slice(digits.get(i..).unwrap_or(&[]));
		self
	}

	fn hex8(&mut self, v: u32) -> &mut Self {
		for shift in (0..8).rev() {
			let n = ((v >> (shift * 4)) & 15) as u8;
			self.0.push(if n < 10 { b'0' + n } else { b'a' + n - 10 });
		}
		self
	}
}

/// The grid both text screens draw into: the 25 row screen uses its top rows, so the program holds one copy of the painter.
const GRID_ROWS: usize = 50;

fn show(
	rows: usize,
	app: &App<ScreenMeasure>,
	s: &HeapStore,
	dump: &mut Option<File>,
	n: &mut u32,
	pointer: Option<(i32, i32)>,
	frame: bool,
) {
	let mut g = Grid::<GRID_ROWS>::new(0);
	let cursor = quill_app::draw_rows(app, s, &mut g, rows);
	video::present(&g, rows);
	video::cursor(cursor.map(|(x, y)| (x as u8, y as u8)));
	if cursor.is_some() {
		video::cursor_shape(app.overtype());
	}
	if frame {
		if let Some(f) = dump {
			let mut text = String::new();
			*n += 1;
			let _ = video::read_back::<GRID_ROWS>(rows).dump_rows(*n, rows, &mut text);
			let _ = f.write_all(text.as_bytes());
		}
	}
	if let Some(at) = pointer {
		video::pointer(at, rows);
	}
}

/// The test script `QUILL_MOUSE` names: keys and pointer actions in order, played in place of the keyboard and the mouse driver. A
/// run that holds (`QUILL_HOLD`) goes on to the keyboard when the script ends, which is how a screenshot is taken of its last frame.
fn script_text() -> Option<String> {
	let path = env::var("QUILL_MOUSE")?;
	let bytes = File::open(&path, Mode::Read).ok()?.read_to_vec(0).ok()?;
	String::from_utf8(bytes).ok()
}

/// BIOS clock ticks (18.2 a second) the keyboard and the mouse buttons stay quiet before the spelling scan starts: about 0.3 s.
const SPELL_QUIET: u32 = 6;
/// Words the scan checks each time round the idle loop.
const SPELL_WORDS: u32 = 4;

/// What the idle loop knows about Check Spelling as You Type: when the person last did something, and whether a scan is running.
struct Spell {
	/// BIOS clock ticks at the last key or button; autosave measures its quiet from it too.
	last_input: u32,
	scanning: bool,
	done: bool,
}

impl Spell {
	fn new() -> Self {
		Spell {
			last_input: mouse::ticks(),
			scanning: false,
			done: false,
		}
	}

	/// A key or a button: the scan starts again from the quiet.
	fn input(&mut self) {
		self.last_input = mouse::ticks();
		self.scanning = false;
		self.done = false;
	}

	/// Called each time round the wait for a key. Once the person has been quiet for `SPELL_QUIET` ticks it tells the app which
	/// lines are showing and checks a few words a call, until nothing is left. True when a mark came or went, so the screen is drawn
	/// again. No new scanner: this is the shared `App::spell_idle` (D201), as on Windows 95.
	#[inline(never)]
	fn step(
		&mut self,
		app: &mut App<ScreenMeasure>,
		store: &mut HeapStore,
		files: &mut files::DosFiles,
		text_rows: Option<usize>,
	) -> bool {
		if self.done || !app.spell_live() || !app.editing() {
			return false;
		}
		if !self.scanning {
			if mouse::ticks().wrapping_sub(self.last_input) < SPELL_QUIET {
				return false;
			}
			match text_rows {
				Some(rows) => {
					app.spell_view_rows(store, rows);
				}
				None => shell::spell_view(app, store),
			}
			self.scanning = true;
		}
		if !app.spell_live_ready(store, files) {
			// No dictionary to scan with: nothing is left to wait for until the next key (autosave goes on without it).
			self.scanning = false;
			self.done = true;
			return false;
		}
		if !app.spell_idle(store, SPELL_WORDS) {
			// Nothing is left; the view is looked at again after the next key.
			self.scanning = false;
			self.done = true;
		}
		app.spell_take_changed().is_some()
	}
}

/// Minutes between recovery copies by default (CORE-150): at ten, a power cut cost a long stretch of typing, and at two a write on a 386
/// would stop most pauses. `Autosave=` under `[Quill]` overrides it.
const AUTOSAVE_MINUTES: u8 = 5;

/// Ticks between two looks at the autosave timer: about half a second, so the clock is asked twice a second and not at every turn of
/// the wait.
const AUTOSAVE_LOOK: u32 = 9;

/// What the idle loop knows about autosave: the shared cadence (`quill_session::Pump`, counted in BIOS ticks, 18 to the second).
struct Saver {
	pump: Pump,
}

impl Saver {
	fn new() -> Self {
		Saver {
			pump: Pump::new(mouse::ticks(), AUTOSAVE_LOOK, 18, 1),
		}
	}

	/// Called each time round the wait for a key, after spelling has had its turn. Twice a second it hands the app a pass of idle
	/// time: the app decides whether a recovery copy is due, and a key that waits stops the write. True when the status line changed
	/// (`Autosaving LETTER.QLD...`), so the screen is drawn again.
	#[inline(never)]
	fn step(
		&mut self,
		app: &mut App<ScreenMeasure>,
		store: &mut HeapStore,
		files: &mut files::DosFiles,
		last_input: u32,
	) -> bool {
		let Verdict::Call(ctx) = self.pump.poll(mouse::ticks(), last_input, false, false) else {
			return false;
		};
		let before = app.message().len();
		let done = app.idle(store, files, ctx, &mut keys::key_ready);
		// The next pass writes the copy that was just announced.
		self.pump.done(done.more);
		done.more || app.message().len() != before
	}
}

/// The rows `QUILL.INI` asks for (`Rows=` under `[Quill]`), or 25.
fn rows_setting(ini: &[u8]) -> usize {
	let mut rows = 25;
	for line in ini.split(|b| *b == b'\n') {
		let line = line.strip_suffix(b"\r").unwrap_or(line);
		if let Some(v) = line.strip_prefix(&b"Rows="[..]) {
			rows = if v.starts_with(b"50") { 50 } else { 25 };
		}
	}
	rows
}

/// The lines of `QUILL.INI` that `save_settings` does not write and the shell does: the 50-row choice and the graphics setting. Put
/// back at the end of the file after each save.
struct Kept {
	rows_50: bool,
	graphics: Option<Vec<u8>>,
}

impl Kept {
	fn of(ini: &[u8], rows_50: bool) -> Self {
		let mut graphics = None;
		for line in ini.split(|b| *b == b'\n') {
			let line = line.strip_suffix(b"\r").unwrap_or(line);
			if line.starts_with(b"Graphics=") {
				graphics = Some(line.to_vec());
			}
		}
		Kept { rows_50, graphics }
	}

	/// Appends what was kept to the settings file the app just wrote.
	fn put_back(&self) {
		if !self.rows_50 && self.graphics.is_none() {
			return;
		}
		let kept = File::open("QUILL.INI", Mode::Read)
			.ok()
			.and_then(|mut f| f.read_to_vec(0).ok());
		if let (Some(mut text), Ok(mut f)) = (kept, File::open("QUILL.INI", Mode::Create)) {
			if self.rows_50 {
				text.extend_from_slice(b"Rows=50\r\n");
			}
			if let Some(g) = &self.graphics {
				text.extend_from_slice(g);
				text.extend_from_slice(b"\r\n");
			}
			let _ = f.write_all(&text);
		}
	}
}

fn main() -> i32 {
	// A drive with no disk must fail the call, not stop the program on DOS's own "Abort, Retry, Fail?" prompt. The old handler goes
	// back at exit.
	let _ = rt::dos::install_critical_handler();
	keys::watch_repeats();
	let mut ini = [0u8; 512];
	let n = File::open("QUILL.INI", Mode::Read)
		.ok()
		.and_then(|mut f| f.read(&mut ini).ok())
		.unwrap_or(0);
	let mut rows = rows_setting(&ini[..n]);
	let from_ini = rows == 50;
	let mut graphics = Graphics::from_ini(&ini[..n]);
	for a in &env::args() {
		if a.as_str() == "/50" || a.as_str() == "-50" {
			rows = 50;
		}
		if let Some(g) = Graphics::from_arg(a.as_str()) {
			graphics = g;
		}
	}
	let kept = Kept::of(&ini[..n], from_ini);
	let mut note = None;
	if graphics != Graphics::Text {
		match run_gfx(graphics, &kept) {
			Ok(code) => return code,
			Err(why) => note = Some(why),
		}
	}
	// The screen decides: a card with no 50-row mode keeps 25.
	let rows = video::enter(rows);
	let code = run(rows, &kept);
	if let Some(why) = note {
		rt::io::write_str("Quill: graphics mode was not used (");
		rt::io::write_str(why);
		rt::io::write_str("); it ran in text mode.\r\n");
	}
	code
}

/// Everything the two screens share: an empty document, the settings, and the command line (`/MONO`, a file to open).
fn start(app: &mut App<ScreenMeasure>, store: &mut HeapStore, files: &mut files::DosFiles, zoom: Option<u16>) -> bool {
	// The writer a recovery copy records: 0 for the text screens, 1 for the graphics screen.
	let writer = u8::from(zoom.is_some());
	modules::install();
	if app.reset(store).is_err() {
		return false;
	}
	// The graphics screen starts at a zoom of its own; `QUILL.INI` still overrides it.
	if let Some(z) = zoom {
		app.set_zoom(z);
	}
	// A test script that says `@live` or `@spell` runs with Check Spelling as You Type on, as the host's does; otherwise it is off
	// until the Find menu or `AsYouType=1` turns it on (D201).
	if script_text().is_some_and(|t| t.split_whitespace().any(|w| w == "@spell" || w == "@live")) {
		app.set_spell_live_default(true);
	}
	// A recovery copy is written every five minutes (CORE-150) unless `Autosave=` under `[Quill]` says otherwise, or a few seconds after
	// each pause in typing with `AutosaveMode=work` (CORE-161); the questions are asked in the app's own box. The list of documents with a copy is read from `QUILL.INI` with the other settings.
	app.configure_recovery(AUTOSAVE_MINUTES, writer, false);
	app.configure_autosave(AutosaveMode::Minutes, AUTOSAVE_MINUTES, 3);
	app.set_recovery(true);
	app.load_settings_with(store, files);
	// The test runs (`QUILL_DUMP`) keep one fixed line so the DOS screens match the host's; otherwise About says what it runs on.
	if env::var("QUILL_DUMP").is_some() {
		app.set_about("Host test run");
	} else {
		let (dos_major, dos_minor) = rt::dos::dos_version();
		let (dpmi_major, dpmi_minor, ..) = rt::dpmi::version();
		let mem = rt::dpmi::free_memory().unwrap_or_default();
		let free = (mem.free_pages != u32::MAX).then(|| mem.free_pages.saturating_mul(4));
		let mut text = [0u8; 96];
		let n = quill_app::platform::dos_about(
			&mut text,
			(dos_major, dos_minor),
			(dpmi_major, dpmi_minor),
			mem.largest_block / 1024,
			free,
		);
		app.set_about(core::str::from_utf8(text.get(..n).unwrap_or(&[])).unwrap_or(""));
	}
	true
}

fn open_arguments(app: &mut App<ScreenMeasure>, store: &mut HeapStore, files: &mut files::DosFiles) {
	for a in &env::args() {
		if a.eq_ignore_ascii_case("/mono") || a.eq_ignore_ascii_case("-mono") {
			app.set_scheme(Scheme::Mono);
		} else if !a.starts_with('/') && !a.starts_with('-') {
			let _ = app.open(store, files, a.as_bytes());
		}
	}
}

/// A press or a release can run a command (a menu item, a toolbar button) that puts a Date or Time field in the document, which reads
/// the clock the app was last given; so the clock is read before every one, as it is before every key.
fn clock_for(app: &mut App<ScreenMeasure>, ev: Ev) {
	if matches!(ev, Ev::Down { .. } | Ev::Up { .. }) {
		clock::set(app);
	}
}

/// Open, Save As and Insert Picture show the file dialog, on the text screens and on the graphics screen: the folders it offers after
/// the drives, and the date and time as the country writes them.
fn file_dialog(app: &mut App<ScreenMeasure>) {
	app.set_file_dialog(true);
	let places = files::places();
	let places: Vec<(&[u8], &[u8])> = places.iter().map(|(l, p)| (l.as_bytes(), p.as_bytes())).collect();
	app.set_file_places(&places);
	clock::set_file(app);
}

fn run(rows: usize, kept: &Kept) -> i32 {
	let mut store = HeapStore::new();
	let mut app = Box::new(App::with_measure(ScreenMeasure::Grid(GridMeasure)));
	let mut files = files::DosFiles;
	if !start(&mut app, &mut store, &mut files, None) {
		video::leave();
		rt::io::write_str("Quill: there is not enough memory.\r\n");
		return 1;
	}
	app.set_rows(rows - 2);
	// The text screen draws the Reveal Codes pane.
	app.set_codes_pane(true);
	file_dialog(&mut app);
	// A copy left by a session that stopped without saving is offered before the file named on the command line opens.
	app.recovery_check_launch(&mut store, &mut files);
	app.recovery_prompt(&mut store, &mut files);
	open_arguments(&mut app, &mut store, &mut files);
	clock::set(&mut app);
	let mut dump = env::var("QUILL_DUMP").and_then(|p| File::open(&p, Mode::Create).ok());
	let mut n = 0;
	let target = TextCells { rows: (rows - 2) as i32 };
	let mut ptr = Pointer::default();
	let mut mouse = mouse::open(80, rows as i32, (8, 8));
	let mut spell = Spell::new();
	let mut saver = Saver::new();
	let script = script_text();
	let mut at = None;
	show(rows, &app, &store, &mut dump, &mut n, at, true);
	// A test script plays first, in place of the keyboard and the driver; the steps are the host's (`quill_host::script::play`).
	let mut hold = false;
	let mut last_tick = mouse::ticks();
	if let Some(text) = &script {
		let mut tick = 0;
		for step in quill_app::script::steps(text) {
			match step {
				Step::Key(k) => app.key(&mut store, &mut files, k),
				other => other.play(&mut tick, |ev, ctx| {
					clock_for(&mut app, ev);
					ptr.handle(&mut app, &mut store, &mut files, &target, ev, ctx);
					at = Some(ptr.at());
				}),
			}
			show(rows, &app, &store, &mut dump, &mut n, at, true);
			// The keyboard goes quiet after each step: the whole scan runs, as the host's `drain` does, and the marks show from the
			// next screen on.
			if app.spell_live() && app.spell_live_ready(&mut store, &mut files) {
				app.spell_view_rows(&store, rows - 2);
				while app.spell_idle(&mut store, SPELL_WORDS) {}
			}
			if app.quit() {
				break;
			}
		}
		hold = env::var("QUILL_HOLD").is_some() && !app.quit();
	}
	while (script.is_none() || hold) && !app.quit() {
		let mut clicked = false;
		let waited = keys::wait_until(&mut || {
			// A tick of the BIOS clock ages the file dialog's type-ahead.
			let now = mouse::ticks();
			for _ in 0..now.wrapping_sub(last_tick).min(16) {
				app.file_tick();
			}
			last_tick = now;
			let mut any = false;
			if let Some(m) = mouse.as_mut() {
				m.poll(|ev| {
					any = true;
					clicked |= !matches!(ev, Ev::Move { .. });
					if !matches!(ev, Ev::Move { .. }) {
						spell.input();
					}
					let ctx = Ctx {
						shift: keys::shift_down(),
						tick: mouse::ticks(),
					};
					clock_for(&mut app, ev);
					ptr.handle(&mut app, &mut store, &mut files, &target, ev, ctx);
				});
			}
			// Nothing happened and the keyboard is quiet: a few words of spelling, and the screen again when a mark came or went.
			if !any && spell.step(&mut app, &mut store, &mut files, Some(rows - 2)) {
				any = true;
				clicked = true;
			}
			// Spelling is done or off, and the keyboard is quiet: the recovery copy, when one is due.
			if !any && (spell.done || !app.spell_live()) && saver.step(&mut app, &mut store, &mut files, spell.last_input) {
				any = true;
				clicked = true;
			}
			any
		});
		at = mouse.as_ref().map(|m| m.at()).or(at);
		match waited {
			keys::Wait::Key(Some(k)) => {
				spell.input();
				clock::set(&mut app);
				app.key(&mut store, &mut files, k);
				show(rows, &app, &store, &mut dump, &mut n, at, true);
			}
			keys::Wait::Held(k) => {
				spell.input();
				clock::set(&mut app);
				app.key_held(&mut store, &mut files, k);
				show(rows, &app, &store, &mut dump, &mut n, at, true);
			}
			keys::Wait::Key(None) | keys::Wait::Scroll(_) => {}
			keys::Wait::Break => show(rows, &app, &store, &mut dump, &mut n, at, clicked),
		}
	}
	if let Some(m) = mouse {
		m.close();
	}
	app.save_settings_with(&store, &mut files);
	// `save_settings` writes only the keys the app knows, so what the shell keeps goes back at the end of `[Quill]`.
	kept.put_back();
	if let Some(f) = &mut dump {
		let _ = f.write_all(b"=== end ===\n");
	}
	video::leave();
	0
}

/// Draws the whole screen into the shadow.
fn paint(
	scr: &mut gfx::Screen,
	fnt: &mut files::FntFile,
	strikes: &'static Strikes<'static>,
	app: &App<ScreenMeasure>,
	store: &HeapStore,
	window: &mut [u8; WINDOW],
	view: &View,
) {
	let mut ui = StrikeMeasure::new(strikes);
	// One surface for both modes, so the painter is linked once (DOS-43).
	let sf = match scr.kind {
		gfx::Kind::Planar16 => AnyRaster::planar(&mut scr.shadow, *strikes, fnt),
		gfx::Kind::Linear256 => AnyRaster::linear(&mut scr.shadow, 640, 480, 640, *strikes, fnt),
	};
	if let Some(mut sf) = sf {
		shell::paint_screen_view(&mut sf, app, &mut ui, store, window, view);
	}
}

/// Opens the font: `QUILL_FNT` if it is set, else the `QUILL.FNT` beside the program (so `C:\QUILL\QUILLDOS /G` works from any folder),
/// else the one in the current folder (a program run from a build folder, or one DOS did not leave a path for).
fn open_font() -> Result<(files::FntFile, &'static Strikes<'static>), &'static str> {
	if let Some(path) = env::var("QUILL_FNT") {
		return files::FntFile::open(&path);
	}
	if let Some(path) = env::program_path() {
		if let Some(end) = path.rfind(['\\', '/', ':']) {
			let mut beside = String::from(&path[..=end]);
			beside.push_str("QUILL.FNT");
			if let Ok(found) = files::FntFile::open(&beside) {
				return Ok(found);
			}
		}
	}
	files::FntFile::open("QUILL.FNT")
}

/// Runs the editor in graphics. `Err` (with the screen untouched) when the font or the mode is not there.
fn run_gfx(want: Graphics, kept: &Kept) -> Result<i32, &'static str> {
	let (mut fnt, strikes) = open_font()?;
	let mut scr = gfx::enter(want)?;
	let mut store = HeapStore::new();
	let mut app = Box::new(App::with_measure(ScreenMeasure::Strikes(StrikeMeasure::new(strikes))));
	let mut files = files::DosFiles;
	if !start(&mut app, &mut store, &mut files, Some(shell::START_ZOOM)) {
		gfx::leave();
		return Err("there is not enough memory");
	}
	// The graphics screen draws the Reveal Codes pane too (DOS-92).
	app.set_codes_pane(true);
	shell::sync_view(&mut app, &store);
	// QUILL_PROMPT keeps the one-line name prompt, for the scenarios that show the prompt's own frames.
	if env::var("QUILL_PROMPT").is_none() {
		app.set_file_dialog_graphics(true);
		file_dialog(&mut app);
	}
	app.recovery_check_launch(&mut store, &mut files);
	app.recovery_prompt(&mut store, &mut files);
	open_arguments(&mut app, &mut store, &mut files);
	clock::set(&mut app);
	let mut window = Box::new([0u8; WINDOW]);
	let mut dump = env::var("QUILL_DUMP").and_then(|p| File::open(&p, Mode::Create).ok());
	let mut times = env::var("QUILL_TIMES").and_then(|p| File::open(&p, Mode::Create).ok());
	if times.is_some() {
		gfx::timer_start();
	}
	// QUILL_KEYS=text plays the characters of `text` as typed keys and then leaves, so a run that measures does not depend on the pace
	// the emulator types at (`|` is Enter, `<` is Backspace).
	let script = env::var("QUILL_KEYS");
	let mut played = 0;
	let mut n = 0u32;
	// QUILL_MOUSE names a script of keys and pointer actions (places in pixels), played in place of the keyboard and the driver.
	let steps: Option<Vec<Step>> = script_text().map(|t| quill_app::script::steps(&t).collect());
	let hold = steps.is_some() && env::var("QUILL_HOLD").is_some();
	let mut step = 0;
	let mut tick = 0;
	let mut mouse = mouse::open(shell::SCREEN_W, shell::SCREEN_H, (1, 1));
	let mut gfx = Gfx::new(&mut StrikeMeasure::new(strikes));
	let mut at: Option<(i32, i32)> = None;
	let mut repaint = true;
	let mut repaint_after = false;
	let mut spell = Spell::new();
	let mut saver = Saver::new();
	loop {
		if repaint {
			// A pass over the laid-out lines is what the painter does several times a screen; timing one shows what layout costs.
			let layout = times.as_ref().map(|_| {
				let a = gfx::clocks();
				let mut lines = 0u32;
				app.for_each_line(&store, |_, _| lines += 1);
				(gfx::clocks().wrapping_sub(a), lines)
			});
			let t0 = gfx::clocks();
			paint(&mut scr, &mut fnt, strikes, &app, &store, &mut window, &gfx.view());
			let t1 = gfx::clocks();
			let rows = scr.present();
			// A picture the program could not decode for want of its module is said once, on the status line, from the next frame on.
			if let Some(notice) = modules::take_notice() {
				app.set_message(notice);
				repaint_after = true;
			}
			let t2 = gfx::clocks();
			n += 1;
			if let Some(f) = &mut dump {
				// The arrow is on the card and not in the shadow: it comes off for the read-back, so a frame's two sums compare.
				scr.hide_pointer();
				let mut line = Line::new();
				line.s("frame ")
					.dec(n as usize)
					.s(" crc32 ")
					.hex8(quill_paint::crc32(&scr.shadow));
				line.s(" video ").hex8(scr.read_back_crc()).s("\n");
				let _ = f.write_all(&line.0);
			}
			if let Some(f) = &mut times {
				let mut line = Line::new();
				line.s("frame ")
					.dec(n as usize)
					.s(" paint_us ")
					.dec(gfx::micros(t1.wrapping_sub(t0)) as usize);
				line.s(" present_us ")
					.dec(gfx::micros(t2.wrapping_sub(t1)) as usize)
					.s(" rows ")
					.dec(rows);
				line.s(" layout_pass_us ")
					.dec(layout.map_or(0, |l| l.0) as usize)
					.s(" lines ");
				line.dec(layout.map_or(0, |l| l.1) as usize).s("\n");
				let _ = f.write_all(&line.0);
			}
			if let Some(p) = at {
				scr.show_pointer(p);
			}
			repaint = repaint_after;
			repaint_after = false;
			// A test script goes quiet after each frame: the whole scan runs, as the host's does, and the marks show from the next
			// frame on.
			if steps.is_some() && app.spell_live() && app.spell_live_ready(&mut store, &mut files) {
				shell::spell_view(&mut app, &store);
				while app.spell_idle(&mut store, SPELL_WORDS) {}
			}
		} else if let Some(p) = at {
			if scr.pointer() != Some(p) {
				scr.show_pointer(p);
			}
		}
		if app.quit() {
			break;
		}
		// The notice about a missing module is drawn at once, not at the next key.
		if repaint {
			continue;
		}
		let mut held = false;
		let key = match (&steps, &script) {
			(Some(list), _) if step < list.len() => {
				let this = list.get(step).copied();
				step += 1;
				match this {
					Some(Step::Key(k)) => Some(k),
					Some(other) => {
						other.play(&mut tick, |ev, ctx| {
							clock_for(&mut app, ev);
							gfx.handle(&mut app, &mut store, &mut files, ev, ctx);
							at = Some(gfx.at());
						});
						repaint = true;
						None
					}
					None => None,
				}
			}
			(Some(_), _) if !hold => break,
			(None, Some(text)) => match text.as_bytes().get(played) {
				Some(b) => {
					played += 1;
					Some(match b {
						b'|' => Key::Enter,
						b'<' => Key::Backspace,
						c => Key::ansi(*c),
					})
				}
				None => break,
			},
			_ => {
				let mut moved = false;
				let waited = keys::wait_until(&mut || {
					let Some(m) = mouse.as_mut() else {
						return false;
					};
					let mut any = false;
					m.poll(|ev| {
						any = true;
						let ctx = Ctx {
							shift: keys::shift_down(),
							tick: mouse::ticks(),
						};
						if !matches!(ev, Ev::Move { .. }) {
							spell.input();
						}
						clock_for(&mut app, ev);
						// A press, a release, the wheel, a drag, a lit menu item, a held button: whatever the pointer changed on the
						// screen. A plain move is the arrow's.
						moved |= gfx.handle(&mut app, &mut store, &mut files, ev, ctx);
					});
					// A pointer at rest lets a tip's time run out.
					let ctx = Ctx {
						shift: false,
						tick: mouse::ticks(),
					};
					if gfx.handle(&mut app, &mut store, &mut files, Ev::Tick, ctx) {
						moved = true;
						any = true;
					}
					// Nothing happened and the keyboard is quiet: a few words of spelling, and the page again when a mark came or went.
					if !any && spell.step(&mut app, &mut store, &mut files, None) {
						moved = true;
						any = true;
					}
					if !any && (spell.done || !app.spell_live()) && saver.step(&mut app, &mut store, &mut files, spell.last_input)
					{
						moved = true;
						any = true;
					}
					any
				});
				at = mouse.as_ref().map(|m| m.at()).or(at);
				repaint |= moved;
				match waited {
					keys::Wait::Key(k) => k,
					keys::Wait::Held(k) => {
						held = true;
						Some(k)
					}
					keys::Wait::Break => None,
					keys::Wait::Scroll(dx) => {
						// Ctrl+Left and Ctrl+Right: the page sideways, with the caret left where it is.
						repaint |= shell::hscroll_by(&mut app, &store, dx);
						None
					}
				}
			}
		};
		// A key still held down acts again only if it is one that repeats; a toggle waits for the next press.
		if let Some(k) = key.filter(|k| !held || app.key_repeats(*k)) {
			spell.input();
			// An open drop-down list takes its own keys; every other key goes to the app.
			if !gfx.key(&mut app, &mut store, k) {
				clock::set(&mut app);
				app.key(&mut store, &mut files, k);
			}
			// The View menu can hide the bars, which changes how much page there is.
			shell::sync_view(&mut app, &store);
			shell::follow_caret(&mut app, &store);
			repaint = true;
		}
	}
	if let Some(m) = mouse {
		m.close();
	}
	app.save_settings_with(&store, &mut files);
	kept.put_back();
	if let Some(f) = &mut times {
		let mut line = Line::new();
		line.s("heap_bytes ")
			.dec(rt::heap::HEAP.total_bytes())
			.s(" font_pages_read ")
			.dec(fnt.loaded as usize);
		line.s(" font_bytes_resident ")
			.dec(fnt.resident())
			.s(" shadow_bytes ")
			.dec(scr.shadow.len())
			.s("\n");
		let _ = f.write_all(&line.0);
	}
	if let Some(f) = &mut dump {
		let _ = f.write_all(b"=== end ===\n");
	}
	gfx::leave();
	Ok(0)
}
