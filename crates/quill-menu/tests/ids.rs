// The command numbers of the Windows menus, against the order the resource writer and the shells walk the tree in.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_menu::{
	command_for_id, command_id, commands, menu_items, numbered, Command, COMMAND_BASE, MENU_COUNT,
};

/// The walk `emit-resources` and the Windows shells made before the table: pre-order, a submenu's entries and not the submenu.
fn walked() -> Vec<Command> {
	let mut out = Vec::new();
	for m in 0..MENU_COUNT {
		for item in menu_items(m) {
			if item.sub.is_empty() {
				out.push(item.command);
			} else {
				out.extend(item.sub.iter().map(|e| e.command));
			}
		}
	}
	out
}

#[test]
fn the_numbers_follow_the_tree() {
	let walked = walked();
	assert_eq!(commands().collect::<Vec<_>>(), walked);
	for (n, command) in walked.iter().enumerate() {
		assert_eq!(command_for_id(COMMAND_BASE + n as u16), Some(*command));
	}
	assert_eq!(command_for_id(COMMAND_BASE + walked.len() as u16), None);
	assert_eq!(command_for_id(COMMAND_BASE - 1), None);
	assert_eq!(command_for_id(0), None);
}

#[test]
fn command_id_is_the_first_item_that_runs_the_command() {
	for (id, command) in numbered() {
		let first = command_id(command).expect("a numbered command has a number");
		assert!(first <= id);
		assert_eq!(command_for_id(first), Some(command));
	}
	assert_eq!(command_id(Command::Recent(0)), None);
}

#[test]
fn the_numbers_are_what_the_shells_shipped() {
	// Today's numbering: File's first item is 100, and Paste is the one the Windows 95 shell greys by number.
	assert_eq!(command_for_id(100), Some(Command::New));
	assert!(command_id(Command::Paste).is_some());
	// The Win16 shell kept room for 72 commands; the tree must still fit.
	assert!(walked().len() <= 72, "{}", walked().len());
}

#[test]
fn tips_and_hints_cover_every_menu_command() {
	for command in commands() {
		assert!(!quill_menu::command_hint(command).is_empty(), "{command:?}");
	}
}
