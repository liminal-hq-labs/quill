// QUILL.INI as a whole file: read through `Files`, written the same way.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_core::layout::Measure;
use quill_formats::io::{Sink, Source};
use quill_settings::ini;

use crate::{App, Emit, Files};

/// The settings file of a shell that keeps it as one file (DOS, Windows 3.x and the host): `QUILL.INI` in the program's own folder.
/// A shell with a profile of its own reads and writes through `App::load_settings_from` and `save_settings_to` instead.
pub struct IniFile<'a, F: Files> {
	files: &'a mut F,
}

/// The name of the settings file.
const NAME: &[u8] = b"QUILL.INI";

impl<'a, F: Files> IniFile<'a, F> {
	/// The settings file reached through `files`.
	pub fn new(files: &'a mut F) -> Self {
		IniFile { files }
	}

	/// Reads the file into `app`; a missing file is fine.
	pub fn load<M: Measure + Clone>(&mut self, app: &mut App<M>) {
		let Some(mut r) = self.files.open(NAME) else {
			return;
		};
		let mut buf = [0u8; 1536];
		let n = r.read(&mut buf);
		ini::parse(buf.get(..n).unwrap_or(&[]), |section, key, value| {
			app.apply_setting(section, key, value);
		});
	}

	/// Writes the file whole: the editor's settings, then what `extra` adds, through one set of section headers.
	pub fn save<M: Measure + Clone>(&mut self, app: &App<M>, extra: &mut dyn FnMut(&mut Emit<'_>)) {
		let Some(mut w) = self.files.create(NAME) else {
			return;
		};
		let mut writer = ini::Writer::new(|bytes: &[u8]| {
			let _ = w.write(bytes);
		});
		let mut emit = |section: &[u8], key: &[u8], value: &[u8]| writer.entry(section, key, value);
		app.each_setting(&mut emit);
		extra(&mut emit);
		self.files.close(w);
	}
}
