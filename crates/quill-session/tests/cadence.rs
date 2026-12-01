// The DOS idle loop's old schedule against `Pump`, step by step, on seeded traces of input and time.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use quill_app::idle::Idle;
use quill_job::{Event, Sim};
use quill_session::{Pump, Verdict};

const LOOK: u32 = 9;

/// The loop as `dos/quill-dos/src/main.rs` had it before `Pump`: `Saver::step`, with the call replaced by what it would pass.
struct Old {
	at: u32,
}

impl Old {
	fn step(&mut self, now: u32, last_input: u32, more: impl FnOnce(Idle) -> bool) -> Option<Idle> {
		if now.wrapping_sub(self.at) < LOOK {
			return None;
		}
		self.at = now;
		let ctx = Idle {
			quiet: now.wrapping_sub(last_input) / 18,
			units: 1,
			busy: false,
		};
		if more(ctx) {
			self.at = now.wrapping_sub(LOOK);
		}
		Some(ctx)
	}
}

/// One run: the calls the old loop and the pump make, which must be the same, recorded in `sim`.
fn run(sim: &mut Sim, start: u32, steps: u32) {
	let mut old = Old { at: start };
	let mut pump = Pump::new(start, LOOK, 18, 1);
	let mut now = start;
	let mut last_input = start;
	for _ in 0..steps {
		now = now.wrapping_add(sim.below(14));
		if sim.chance(1, 6) {
			last_input = now;
		}
		let more = sim.chance(1, 5);
		let from_old = old.step(now, last_input, |_| more);
		let from_pump = match pump.poll(now, last_input, false, false) {
			Verdict::Call(ctx) => {
				pump.done(more);
				Some(ctx)
			}
			Verdict::Wait(left) => {
				assert!((1..=LOOK).contains(&left));
				None
			}
		};
		assert_eq!(from_old, from_pump, "at {now}");
		sim.record(Event::Pass {
			budget: from_pump.map_or(0, |c| c.quiet + 1),
			spent: u32::from(more),
		});
	}
}

#[test]
fn the_pump_makes_the_calls_the_dos_loop_made() {
	for seed in 1..200 {
		let mut sim = Sim::new(seed);
		run(&mut sim, 0, 400);
		// A run that starts near the wrap of the 32-bit tick count.
		let mut sim = Sim::new(seed);
		run(&mut sim, u32::MAX - 700, 400);
	}
}

#[test]
fn the_same_seed_gives_the_same_calls() {
	for seed in [1, 7, 4242, 0xDEAD_BEEF] {
		let mut a = Sim::new(seed);
		let mut b = Sim::new(seed);
		run(&mut a, 100, 500);
		run(&mut b, 100, 500);
		assert_eq!(a.trace_hash(), b.trace_hash());
		assert_eq!(a.count(), b.count());
	}
}
