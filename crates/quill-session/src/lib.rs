// quill-session: the idle cadence and the end of a session.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Two things every shell otherwise decides for itself. [`Pump`] is the state machine that says when to hand the editor a pass of idle
//! time (`App::idle`) and what to tell it; [`end`] is the verdict when the operating system asks whether the session may end. Both are
//! pure: `Pump` has no clock of its own and counts in whatever unit the shell's clock ticks in, and `end` reads only what it is given.

#![no_std]
#![deny(
	clippy::unwrap_used,
	clippy::expect_used,
	clippy::panic,
	clippy::indexing_slicing
)]

pub mod end;
mod pump;

pub use pump::{Pump, Verdict};
