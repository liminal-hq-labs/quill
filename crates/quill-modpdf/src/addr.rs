// Flat addresses: the 32-bit numbers the module interface passes for caller memory.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! On Windows 95 a pointer is 32 bits and a flat address is the pointer itself: [`to_flat`] and [`from_flat`] are casts. A host test runs
//! on 64-bit pointers, which a `u32` cannot hold, so there the two go through a ring of the last 65,536 addresses handed out, and a flat
//! address is the ring slot (never zero). That path exists to run the real marshalling and module code on the host; nothing ships on it.

#[cfg(target_pointer_width = "32")]
mod imp {
	/// The flat address of `ptr`.
	pub fn to_flat(ptr: *const u8) -> u32 {
		ptr as usize as u32
	}

	/// The pointer a flat address names.
	pub fn from_flat(addr: u32) -> usize {
		addr as usize
	}
}

#[cfg(not(target_pointer_width = "32"))]
mod imp {
	use core::sync::atomic::{AtomicUsize, Ordering};

	const SLOTS: usize = 1 << 16;
	static RING: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];
	static NEXT: AtomicUsize = AtomicUsize::new(0);

	/// The flat address of `ptr`: a null pointer is 0, any other is its slot in the ring plus one.
	pub fn to_flat(ptr: *const u8) -> u32 {
		if ptr.is_null() {
			return 0;
		}
		let slot = NEXT.fetch_add(1, Ordering::Relaxed) % SLOTS;
		if let Some(entry) = RING.get(slot) {
			entry.store(ptr as usize, Ordering::Relaxed);
		}
		slot as u32 + 1
	}

	/// The pointer a flat address names, or 0 for an address that is not in the ring.
	pub fn from_flat(addr: u32) -> usize {
		(addr as usize)
			.checked_sub(1)
			.and_then(|slot| RING.get(slot))
			.map_or(0, |entry| entry.load(Ordering::Relaxed))
	}
}

pub use imp::{from_flat, to_flat};
