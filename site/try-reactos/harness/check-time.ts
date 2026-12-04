// The visitor's own time in the PC (SITE-142): the staged ReactOS desktop in headless Chromium with the browser's zone and clock faked, once for each case below. In
// each, the page must move the PC's clock and the helper's time module must set the zone, so that the PC's own `sys info` (its clock and its zone bias) and the
// taskbar clock agree with what the browser says. A state saved before the time module existed has an older helper in it; that one is ended from the Run box and the
// helper on a CD made from the vendored guest programs takes its place, as check-kit-link.ts does. The last case crosses a daylight saving change while the page
// is open: the browser's clock is moved forward past it and the page's own repeat must put the PC's zone right.
// Usage: BASE=http://127.0.0.1:8171 IMAGES_DIR=DIR bun check-time.ts OUTDIR     (unset WAYLAND_DISPLAY)
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import os from "node:os";
import path from "node:path";
import { chromium } from "playwright-core";
import type { Page } from "playwright-core";
import { BASE, guestTools, insertCd, makeTestCd, pageUrl, save, sleep, waitFor } from "./vendor-lib.ts";
import { CHROMIUM, grab } from "./lib.ts";

const outDir = process.argv[2];
if (!outDir) throw new Error("usage: check-time.ts OUTDIR");
const imagesDir = process.env.IMAGES_DIR || path.join(os.homedir(), ".cache/quill-vend-images");
const failures: string[] = [];
const expect = (ok: boolean, message: string) => {
	if (!ok) failures.push(message);
	console.log((ok ? "ok   " : "FAIL ") + message);
};

interface Case {
	name: string;
	zone: string;
	at: string;
	/** The offset in minutes west of UTC the browser has at `at` (what `Date.getTimezoneOffset` says). */
	bias: number;
	/** Move the browser's clock forward this many minutes after the first set, and expect the PC to follow with `then`. */
	forward?: number;
	then?: number;
}
const cases: Case[] = [
	{ name: "toronto-winter", zone: "America/Toronto", at: "2026-12-04T17:14:00Z", bias: 300 },
	{ name: "toronto-summer", zone: "America/Toronto", at: "2026-07-01T16:00:00Z", bias: 240 },
	{ name: "kolkata", zone: "Asia/Kolkata", at: "2026-12-04T17:14:00Z", bias: -330 },
	{ name: "auckland-summer", zone: "Pacific/Auckland", at: "2026-12-04T17:14:00Z", bias: -780 },
	{ name: "auckland-winter", zone: "Pacific/Auckland", at: "2026-07-01T16:00:00Z", bias: -720 },
	{ name: "utc", zone: "UTC", at: "2026-12-04T17:14:00Z", bias: 0 },
	// Toronto's clocks go forward at 07:00 UTC on 2026-03-08.
	{ name: "toronto-spring-forward", zone: "America/Toronto", at: "2026-03-08T06:50:00Z", bias: 300, forward: 20, then: 240 },
];

const cdUrl = makeTestCd(imagesDir);
const browser = await chromium.launch({ executablePath: CHROMIUM, headless: true, args: ["--no-first-run", "--disable-background-timer-throttling", "--disable-renderer-backgrounding"] });

/** The browser's wall time as the PC reports it, `YYYY-MM-DDTHH:MM:SS`, and the browser's offset, read in the page. */
const browserNow = (page: Page) =>
	page.evaluate(() => {
		const d = new Date();
		const p = (n: number, w = 2) => String(n).padStart(w, "0");
		return { wall: `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`, bias: d.getTimezoneOffset() };
	});
const seconds = (wall: string) => Date.parse(wall + "Z") / 1000;

/** Asks the PC for `sys info` and returns its clock and bias, or null when it does not answer in time. */
const ask = async (page: Page) => {
	await page.evaluate(() => {
		const w = window as any;
		w.__sys = null;
		if (!w.__sysListener) {
			w.__sysListener = true;
			w.tryReactos.hostLink.on("message", (m: any) => m.channel === "sys" && m.op === "info" && (w.__sys = Object.fromEntries(m.fields)));
		}
		w.tryReactos.hostLink.send("sys", "get", []);
	});
	const got = await waitFor(page, "window.__sys !== null", 8000, 200);
	return got === null ? null : await page.evaluate(() => (window as any).__sys as { clock: string; bias: string; zone?: string });
};

for (const c of cases) {
	console.log(`\n--- ${c.name}: ${c.zone} at ${c.at}`);
	const context = await browser.newContext({ viewport: { width: 1280, height: 1100 }, serviceWorkers: "block", timezoneId: c.zone });
	await context.addInitScript({ path: new URL("./inpage.js", import.meta.url).pathname });
	const page = await context.newPage();
	await page.clock.install({ time: new Date(c.at) });
	page.on("pageerror", (e) => failures.push(`${c.name}: page error ${String(e)}`));
	const { press, run } = guestTools(page);
	await page.goto(pageUrl("", {}, { plain: true }));
	await page.waitForFunction("document.querySelector('[data-build]').textContent !== 'Build: loading'", null, { timeout: 30000 });
	await page.click("[data-start]");
	expect((await waitFor(page, "window.__m.taskbarScore() > 0.3", 240000, 200)) !== null, `${c.name}: the desktop came up`);
	await sleep(4000);
	const peerHas = (token: string) => page.evaluate((t: string) => (window as any).tryReactos.hostLink.stats().peer?.caps.includes(t) ?? false, token);
	let swapped = false;
	if (!(await peerHas("time-zone"))) {
		// The saved state's helper has no time module: end it and start the vendored one from the CD.
		swapped = true;
		await insertCd(page, cdUrl);
		await sleep(3000);
		await run("C:\\Quill\\HOSTLINK.EXE /quit");
		await sleep(6000);
		await run("D:\\HOSTLINK.EXE");
	}
	expect((await waitFor(page, "window.tryReactos.hostLink.stats().state === 'ready' && window.tryReactos.hostLink.stats().peer?.caps.includes('time-zone')", 60000, 250)) !== null, `${c.name}: the helper lists time-zone${swapped ? " (swapped from the CD)" : ""}`);
	expect((await waitFor(page, "window.tryReactos.kitLink.state() && window.tryReactos.kitLink.state().timeSentAt !== null", 20000, 250)) !== null, `${c.name}: the page sent the time`);
	await sleep(4000);

	const check = async (why: string, bias: number) => {
		const info = await ask(page);
		const now = await browserNow(page);
		expect(info !== null, `${why}: the PC answered sys get`);
		if (!info) return;
		const apart = Math.abs(seconds(info.clock) - seconds(now.wall));
		expect(now.bias === bias, `${why}: the browser's offset is ${now.bias}, wanted ${bias}`);
		expect(Number(info.bias) === bias, `${why}: the PC's zone bias is ${info.bias}, wanted ${bias}`);
		expect(apart <= 30, `${why}: the PC's clock ${info.clock} is ${apart} s from the browser's ${now.wall}`);
		console.log(`     PC clock ${info.clock}, bias ${info.bias}, zone ${info.zone}; browser ${now.wall}, offset ${now.bias}`);
		const frame = await grab(page);
		if (frame) save(outDir, `${c.name}-${why.replace(/\W+/g, "-")}.png`, frame.png);
	};
	await check(`${c.name} first set`, c.bias);
	if (c.forward !== undefined && c.then !== undefined) {
		await page.clock.fastForward(c.forward * 60_000);
		await sleep(8000);
		await check(`${c.name} after ${c.forward} minutes`, c.then);
	}
	await context.close();
}
await browser.close();
if (failures.length > 0) {
	console.log(`\n${failures.length} FAILED`);
	process.exit(1);
}
console.log("\nall ok");
