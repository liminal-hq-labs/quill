// The idle cadence: when a shell calls `App::idle`, and with what.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::idle::Idle;

/// What a `Pump` asks of the shell.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
	/// Call `App::idle` with this, then tell the pump how it went (`Pump::done`).
	Call(Idle),
	/// Do not call it yet: look again after this many of the shell's clock units. 0 means a key or click waits, so handle it first.
	Wait(u32),
}

/// The state machine behind a shell's idle loop. It is fed the time, when the person last did something, whether input waits and
/// whether a dialog, a drag or a composition is open, and answers with the call to make or the wait to make. It reads no clock and
/// holds no memory but when the editor was last asked, so the same trace of input and time gives the same calls on every build.
///
/// Time is in the shell's own unit (the DOS shell passes BIOS ticks, a Windows shell milliseconds) and wraps; `per_second` says how
/// many of them make a second, for the whole seconds of quiet the editor reads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Pump {
	/// Units between two calls.
	look: u32,
	/// Units in a second.
	per_second: u32,
	/// Units of work each call may do.
	units: u32,
	/// When the editor was last asked (or, after `done(true)`, a look ago, so the next poll is due at once).
	at: u32,
}

impl Pump {
	/// Starts at `now`: the first call is due `look` units later. `units` is the budget of each call.
	pub const fn new(now: u32, look: u32, per_second: u32, units: u32) -> Self {
		Pump {
			look,
			per_second,
			units,
			at: now,
		}
	}

	/// Asks what to do at `now`. `last_input` is the time of the last key, click or command. A pass is due once `look` units have gone
	/// by since the last; `input_waiting` holds it back (the key is handled first and the clock is not reset); an open dialog, drag or
	/// composition goes to the editor as `busy`, which writes nothing while it is true.
	pub fn poll(&mut self, now: u32, last_input: u32, input_waiting: bool, open: bool) -> Verdict {
		if input_waiting {
			return Verdict::Wait(0);
		}
		let since = now.wrapping_sub(self.at);
		if since < self.look {
			return Verdict::Wait(self.look - since);
		}
		self.at = now;
		Verdict::Call(Idle {
			quiet: now.wrapping_sub(last_input) / self.per_second.max(1),
			units: self.units,
			busy: open,
		})
	}

	/// Tells the pump how the call went: when work is ready now (`more`), the next poll is due at once and not a look later.
	pub fn done(&mut self, more: bool) {
		if more {
			self.at = self.at.wrapping_sub(self.look);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn idle(quiet: u32) -> Verdict {
		Verdict::Call(Idle {
			quiet,
			units: 1,
			busy: false,
		})
	}

	#[test]
	fn nothing_is_due_before_a_look_has_gone_by() {
		let mut pump = Pump::new(100, 9, 18, 1);
		assert_eq!(pump.poll(100, 100, false, false), Verdict::Wait(9));
		assert_eq!(pump.poll(105, 100, false, false), Verdict::Wait(4));
		assert_eq!(pump.poll(108, 100, false, false), Verdict::Wait(1));
		assert_eq!(pump.poll(109, 100, false, false), idle(0));
	}

	#[test]
	fn quiet_is_whole_seconds_since_the_last_input() {
		let mut pump = Pump::new(0, 9, 18, 1);
		assert_eq!(pump.poll(35, 0, false, false), idle(1));
		assert_eq!(pump.poll(54, 0, false, false), idle(3));
	}

	#[test]
	fn a_call_restarts_the_look_unless_more_is_ready() {
		let mut pump = Pump::new(0, 9, 18, 1);
		assert_eq!(pump.poll(9, 0, false, false), idle(0));
		pump.done(false);
		assert_eq!(pump.poll(10, 0, false, false), Verdict::Wait(8));
		assert_eq!(pump.poll(18, 0, false, false), idle(1));
		pump.done(true);
		assert_eq!(pump.poll(18, 0, false, false), idle(1));
	}

	#[test]
	fn waiting_input_comes_first_and_does_not_reset_the_look() {
		let mut pump = Pump::new(0, 9, 18, 1);
		assert_eq!(pump.poll(50, 0, true, false), Verdict::Wait(0));
		assert_eq!(pump.poll(50, 0, false, false), idle(2));
	}

	#[test]
	fn an_open_dialog_is_busy() {
		let mut pump = Pump::new(0, 9, 18, 1);
		assert_eq!(
			pump.poll(9, 0, false, true),
			Verdict::Call(Idle {
				quiet: 0,
				units: 1,
				busy: true
			})
		);
	}

	#[test]
	fn the_clock_wraps() {
		let mut pump = Pump::new(u32::MAX - 3, 9, 18, 1);
		assert_eq!(
			pump.poll(u32::MAX, u32::MAX - 3, false, false),
			Verdict::Wait(6)
		);
		assert_eq!(pump.poll(5, u32::MAX - 3, false, false), idle(0));
	}

	#[test]
	fn a_millisecond_shell_gets_the_same_seconds() {
		let mut pump = Pump::new(0, 500, 1000, 4);
		assert_eq!(
			pump.poll(2_600, 0, false, false),
			Verdict::Call(Idle {
				quiet: 2,
				units: 4,
				busy: false
			})
		);
	}
}
