// A shell with a profile of its own (Windows 95) keeps the same settings as the INI file does.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::{App, Profile};
use quill_host::script::MemFiles;
use std::collections::BTreeMap;

/// A profile held in a map, as `GetPrivateProfileString` holds one.
#[derive(Default)]
struct MapProfile {
	keys: BTreeMap<(Vec<u8>, Vec<u8>), Vec<u8>>,
}

impl Profile for MapProfile {
	fn get(&mut self, section: &[u8], key: &[u8], out: &mut [u8]) -> usize {
		let Some(v) = self.keys.get(&(section.to_vec(), key.to_vec())) else {
			return 0;
		};
		let n = v.len().min(out.len());
		out[..n].copy_from_slice(&v[..n]);
		n
	}
	fn set(&mut self, section: &[u8], key: &[u8], value: Option<&[u8]>) {
		let id = (section.to_vec(), key.to_vec());
		match value {
			Some(v) => self.keys.insert(id, v.to_vec()),
			None => self.keys.remove(&id),
		};
	}
}

fn app_with_settings() -> App {
	let mut app = App::new();
	app.set_recent_section("Recent32");
	for (s, k, v) in [
		("Recent32", "File1", "C:\\DOCS\\ONE.QLD"),
		("Recent32", "File2", "C:\\DOCS\\TWO.QLD"),
		("Quill", "Language", "1"),
		("Quill", "AsYouType", "0"),
		("Quill", "Folder", "C:\\DOCS"),
		("Quill", "Zoom", "150"),
		("Quill", "Ruler", "0"),
	] {
		app.apply_setting(s.as_bytes(), k.as_bytes(), v.as_bytes());
	}
	app
}

fn settings(app: &App) -> Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> {
	let mut all = Vec::new();
	app.each_setting(|s, k, v| all.push((s.to_vec(), k.to_vec(), v.to_vec())));
	all
}

#[test]
fn a_profile_round_trips_the_settings() {
	let app = app_with_settings();
	let mut profile = MapProfile::default();
	app.save_settings_to(&mut profile);
	let mut other = App::new();
	other.set_recent_section("Recent32");
	other.load_settings_from(&mut profile);
	assert_eq!(settings(&other), settings(&app));
}

#[test]
fn the_profile_and_the_file_agree() {
	let app = app_with_settings();
	let mut profile = MapProfile::default();
	app.save_settings_to(&mut profile);
	let mut files = MemFiles::default();
	app.save_settings(&mut files);
	let mut from_file = App::new();
	from_file.set_recent_section("Recent32");
	from_file.load_settings(&mut files);
	assert_eq!(settings(&from_file), settings(&app));
	for (s, k, v) in settings(&app) {
		assert_eq!(profile.keys.get(&(s, k)), Some(&v));
	}
}

#[test]
fn recent_files_that_left_the_list_are_taken_out() {
	let mut profile = MapProfile::default();
	app_with_settings().save_settings_to(&mut profile);
	assert!(profile
		.keys
		.contains_key(&(b"Recent32".to_vec(), b"File2".to_vec())));
	let mut shorter = App::new();
	shorter.set_recent_section("Recent32");
	shorter.apply_setting(b"Recent32", b"File1", b"C:\\DOCS\\ONE.QLD");
	shorter.save_settings_to(&mut profile);
	assert!(profile
		.keys
		.contains_key(&(b"Recent32".to_vec(), b"File1".to_vec())));
	for n in 2..=4u8 {
		assert!(!profile
			.keys
			.contains_key(&(b"Recent32".to_vec(), vec![b'F', b'i', b'l', b'e', b'0' + n])));
	}
}
