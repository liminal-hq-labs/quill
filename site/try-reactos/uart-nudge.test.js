// Tests for the COM1 interrupt nudge (uart-nudge.js) on a fake UART, CPU and emulator.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, test } from "bun:test";
import { clearPending, keepAlive, nudge, NUDGE_MS } from "./uart-nudge.js";

// v86's pieces as far as the nudge touches them: the port's pending bits and queue, and the CPU's interrupt line (which records each call).
function machine({ ints = 4100, iir = 12, queued = 0 } = {}) {
	const calls = [];
	const uart = { ints, iir, irq: 4, input: new Array(queued).fill(0) };
	const cpu = { devices: { uart0: uart }, device_lower_irq: (irq) => calls.push("lower" + irq), device_raise_irq: (irq) => calls.push("raise" + irq) };
	const listeners = new Map();
	const emulator = {
		v86: { cpu },
		add_listener: (name, fn) => listeners.set(name, [...(listeners.get(name) || []), fn]),
		remove_listener: (name, fn) => listeners.set(name, (listeners.get(name) || []).filter((f) => f !== fn)),
		emit: (name) => (listeners.get(name) || []).slice().forEach((fn) => fn()),
		listeners,
	};
	return { uart, cpu, calls, emulator };
}

describe("clearing what a restored state left pending", () => {
	test("clears ints and iir and lowers the line", () => {
		const { uart, calls, emulator } = machine();
		expect(clearPending(emulator)).toBe(true);
		expect(uart.ints).toBe(0);
		expect(uart.iir).toBe(1);
		expect(calls).toEqual(["lower4"]);
	});
	test("a build of v86 without the port is left alone", () => {
		expect(clearPending({ v86: {} })).toBe(false);
		expect(clearPending({})).toBe(false);
		expect(clearPending({ v86: { cpu: { devices: {} } } })).toBe(false);
	});
});

describe("the nudge", () => {
	test("lowers and raises the line while bytes wait", () => {
		const { calls, emulator } = machine({ queued: 38 });
		expect(nudge(emulator)).toBe(true);
		expect(calls).toEqual(["lower4", "raise4"]);
	});
	test("does nothing when nothing waits, and touches no pending bit", () => {
		const { uart, calls, emulator } = machine({ queued: 0 });
		expect(nudge(emulator)).toBe(false);
		expect(calls).toEqual([]);
		expect(uart.ints).toBe(4100);
	});
	test("a build of v86 without the port does nothing", () => {
		expect(nudge({ v86: {} })).toBe(false);
	});
});

describe("keeping it going", () => {
	const fakeTimers = () => {
		const ticks = [];
		return { ticks, setInterval: (fn, ms) => (ticks.push({ fn, ms }), ticks.length), clearInterval: (id) => (ticks[id - 1] = null) };
	};
	test("ticks about every 300 ms and stops when told", () => {
		const { calls, uart, emulator } = machine({ queued: 5 });
		const timers = fakeTimers();
		const stop = keepAlive(emulator, { timers });
		expect(timers.ticks[0].ms).toBe(NUDGE_MS);
		timers.ticks[0].fn();
		timers.ticks[0].fn();
		expect(calls).toEqual(["lower4", "raise4", "lower4", "raise4"]);
		uart.input.length = 0;
		timers.ticks[0].fn();
		expect(calls.length).toBe(4);
		stop();
		expect(timers.ticks[0]).toBeNull();
	});
	test("a restored state is cleared once the emulator has started, not before", () => {
		const { uart, emulator } = machine();
		const timers = fakeTimers();
		keepAlive(emulator, { restored: true, timers });
		expect(uart.ints).toBe(4100);
		emulator.emit("emulator-started");
		expect(uart.ints).toBe(0);
		expect(uart.iir).toBe(1);
		expect(emulator.listeners.get("emulator-started")).toEqual([]);
	});
	test("a cold boot is never cleared, and stopping before the start removes the listener", () => {
		const cold = machine();
		keepAlive(cold.emulator, { restored: false, timers: fakeTimers() });
		cold.emulator.emit("emulator-started");
		expect(cold.uart.ints).toBe(4100);
		const warm = machine();
		const stop = keepAlive(warm.emulator, { restored: true, timers: fakeTimers() });
		stop();
		warm.emulator.emit("emulator-started");
		expect(warm.uart.ints).toBe(4100);
	});
});
