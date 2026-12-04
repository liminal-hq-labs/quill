// Tests for the paste rules (paste-rules.js): what has reached the PC, when a paste is given up, and when a formatted copy goes as plain text.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, test } from "bun:test";
import { ackedBytes, ackedProgress, pasteVerdict, plainIfLarge, PASTE_IDLE_MS, PASTE_MAX_MS, RICH_MAX } from "./paste-rules.js";

const stats = (bytesOut, outstanding, queued = 0) => ({ bytesOut, queued, credit: { window: 4352, outstanding, available: 4352 - outstanding } });

describe("what has reached the PC", () => {
	test("bytes written less the bytes the PC has not credited", () => {
		expect(ackedBytes(stats(10000, 4130))).toBe(5870);
		expect(ackedBytes(stats(100, 4130))).toBe(0);
		expect(ackedBytes(null)).toBe(0);
	});
	test("the library's fraction is scaled to the credited share, never raised", () => {
		// 100000 bytes written since the paste began, 4130 of them not yet credited: 84 % written is 80.5 % credited.
		const honest = ackedProgress(0.84, 0, stats(100000, 4130));
		expect(honest).toBeCloseTo(0.84 * (95870 / 100000), 5);
		expect(honest).toBeLessThan(0.84);
		expect(ackedProgress(0.5, 0, stats(1000, 0))).toBe(0.5);
	});
	test("a paste that has written nothing has reached nothing", () => {
		expect(ackedProgress(0, 500, stats(500, 0))).toBe(0);
	});
	test("a count from before the paste began is not counted", () => {
		// 296 bytes had gone before this paste (sent0); 4130 are outstanding of the 20296 now written.
		expect(ackedProgress(0.5, 296, stats(20296, 4130))).toBeCloseTo(0.5 * ((20296 - 4130 - 296) / 20000), 5);
	});
});

describe("giving up", () => {
	const begin = (now) => ({ startedAt: now, moved: "", movedAt: now });
	test("a paste that keeps moving is left alone", () => {
		const paste = begin(0);
		for (let t = 0; t <= 60000; t += 1000) expect(pasteVerdict(paste, stats(1000 + t, 4130, 100 - t / 1000), t)).toBeNull();
	});
	test("no packet out and no credit in for the idle time is idle", () => {
		const paste = begin(0);
		expect(pasteVerdict(paste, stats(5000, 4130, 40), 1000)).toBeNull();
		expect(pasteVerdict(paste, stats(5000, 4130, 40), 1000 + PASTE_IDLE_MS - 1)).toBeNull();
		expect(pasteVerdict(paste, stats(5000, 4130, 40), 1000 + PASTE_IDLE_MS)).toBe("idle");
	});
	test("a hello sent again moves the byte count but not the paste", () => {
		const paste = begin(0);
		pasteVerdict(paste, stats(5000, 4130, 40), 0);
		expect(pasteVerdict(paste, stats(5134, 4130, 40), PASTE_IDLE_MS)).toBe("idle");
	});
	test("a credit that comes back is movement", () => {
		const paste = begin(0);
		pasteVerdict(paste, stats(5000, 4130, 40), 0);
		expect(pasteVerdict(paste, stats(5000, 3000, 40), PASTE_IDLE_MS - 1)).toBeNull();
		expect(pasteVerdict(paste, stats(5000, 3000, 40), PASTE_IDLE_MS * 2 - 2)).toBeNull();
		expect(pasteVerdict(paste, stats(5000, 3000, 40), PASTE_IDLE_MS * 2 - 1)).toBe("idle");
	});
	test("a paste that moves for too long is slow", () => {
		const paste = begin(0);
		let verdict = null;
		for (let t = 0; t <= PASTE_MAX_MS && !verdict; t += 1000) verdict = pasteVerdict(paste, stats(1000 + t, 4130, 5000 - t / 10), t);
		expect(verdict).toBe("slow");
	});
});

describe("a large formatted copy", () => {
	test("goes as plain text alone", () => {
		const copy = { text: "hello", html: "x".repeat(RICH_MAX + 1) };
		const { content, plain } = plainIfLarge(copy);
		expect(plain).toBe(true);
		expect(content.text).toBe("hello");
		expect(content.html).toBeUndefined();
	});
	test("a small one keeps its formatting, and a copy with no text is left whole", () => {
		const small = { text: "hello", html: "<b>hello</b>" };
		expect(plainIfLarge(small)).toEqual({ content: small, plain: false });
		const picture = { html: "x".repeat(RICH_MAX + 1) };
		expect(plainIfLarge(picture)).toEqual({ content: picture, plain: false });
	});
});
