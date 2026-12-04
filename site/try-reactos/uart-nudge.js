// COM1's receive interrupt, kept alive. A saved state can hold the emulated serial port with an interrupt already raised (v86's `ints` and `iir`
// not clear), and ReactOS's serial driver then never reads what the page sends: the port's input queue grows and no credit comes back. After the
// state is restored the pending interrupt is cleared, and while bytes wait the interrupt line is lowered and raised again about every 300 ms, because
// the receive interrupt is lost again after roughly 14 packets. This reaches into v86's internals (`v86.cpu.devices.uart0`), tied to the pinned
// version; a build without them does nothing. Nothing here sends or reads a byte.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

export const NUDGE_MS = 300;

/** The emulator's COM1 and its CPU, or null when this build of v86 does not have them (yet). */
function port(emulator) {
	try {
		const cpu = emulator.v86.cpu;
		const uart = cpu.devices.uart0;
		return uart && typeof cpu.device_lower_irq === "function" && typeof cpu.device_raise_irq === "function" ? { cpu, uart } : null;
	} catch (error) {
		return null;
	}
}

/** Clears the interrupt a restored state left pending and lowers the line. True when the port was there. */
export function clearPending(emulator) {
	const found = port(emulator);
	if (!found) return false;
	found.uart.ints = 0;
	found.uart.iir = 1;
	found.cpu.device_lower_irq(found.uart.irq);
	return true;
}

/** While bytes wait in the port's input queue, lowers and raises the line once. True when it did. */
export function nudge(emulator) {
	const found = port(emulator);
	if (!found || !(found.uart.input.length > 0)) return false;
	found.cpu.device_lower_irq(found.uart.irq);
	found.cpu.device_raise_irq(found.uart.irq);
	return true;
}

/**
 * Starts the nudge on a timer and, for a restored state, clears the pending interrupt when the emulator has started (before anything is sent, so the
 * page's `hello` is not swallowed). Returns a function that stops both. `timers` is for tests.
 */
export function keepAlive(emulator, { restored = false, every = NUDGE_MS, timers = { setInterval: (...a) => setInterval(...a), clearInterval: (...a) => clearInterval(...a) } } = {}) {
	const onStarted = () => {
		emulator.remove_listener("emulator-started", onStarted);
		clearPending(emulator);
	};
	if (restored) emulator.add_listener("emulator-started", onStarted);
	const timer = timers.setInterval(() => nudge(emulator), every);
	return () => {
		timers.clearInterval(timer);
		if (restored) emulator.remove_listener("emulator-started", onStarted);
	};
}
