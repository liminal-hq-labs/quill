// A saved state whose COM1 interrupt was raised when it was saved, in headless Chromium: the page's host link must hear the guest. After the restore the
// port's input queue drains, and a paste of about 100 KB (103,500 bytes) completes and is answered. Before the nudge (uart-nudge.js) the queue only
// grew and a paste never got a credit back. It needs the built desktop state: --state, --disk and --audio name its files on the server.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: BASE=http://127.0.0.1:PORT bun check-uart-nudge.ts [--state /images/state.l22.bin.zst] [--disk /images/parts/.img.zst] [--audio /images/state.audio.json]
//          (the server: PORT=... COI=1 IMAGES_DIR=... bun serve.ts). Exits 1 on any miss.
import { chromium } from "playwright-core";
import { BASE, CHROMIUM } from "./lib.ts";

const args = process.argv.slice(2);
const opt = (key: string, fallback: string) => (args.includes("--" + key) ? args[args.indexOf("--" + key) + 1]! : fallback);
const query = new URLSearchParams({ manifest: "none", debug: "1", boot: "hd", state: opt("state", "/images/state.l22.bin.zst"), disk: opt("disk", "/images/parts/.img.zst"), audio: opt("audio", "/images/state.audio.json") });
let failures = 0;
const check = (label: string, pass: boolean, detail = "") => {
	if (!pass) failures += 1;
	console.log(`${pass ? "ok  " : "FAIL"} ${label}${detail ? " (" + detail + ")" : ""}`);
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const browser = await chromium.launch({ executablePath: CHROMIUM, headless: true, args: ["--no-first-run", "--disable-background-timer-throttling", "--disable-renderer-backgrounding"] });
try {
	const context = await browser.newContext({ viewport: { width: 1280, height: 1000 }, serviceWorkers: "block", permissions: ["clipboard-read", "clipboard-write"] });
	const page = await context.newPage();
	await page.goto(`${BASE}/try-reactos/?${query}`);
	await page.locator("[data-start]").first().click();
	const uart = () =>
		page.evaluate(() => {
			const w = window as any;
			const u = w.tryReactos.emulator?.v86?.cpu?.devices?.uart0;
			return u ? { ints: u.ints as number, queued: u.input.length as number, state: w.tryReactos.hostLink?.stats().state as string } : null;
		});
	let ready = false;
	for (let i = 0; i < 120 && !ready; i++) {
		await sleep(1000);
		ready = (await uart())?.state === "ready";
	}
	check("the helper answers the page's hello after the restore", ready);
	await sleep(6000);
	// The queue drains: sampled over four seconds it never holds more than a hello's worth.
	let most = 0;
	for (let i = 0; i < 8; i++) {
		most = Math.max(most, (await uart())?.queued ?? 0);
		await sleep(500);
	}
	check("COM1's input queue is read, not left to grow", most < 200, `most ${most} bytes queued`);
	const text = "line of text 0123456789\r\n".repeat(4140);
	check("the test text is 103,500 bytes", text.length === 103500, String(text.length));
	await page.evaluate((t) => navigator.clipboard.writeText(t), text);
	await page.mouse.click(640, 450);
	await page.evaluate(() => document.exitPointerLock && document.exitPointerLock());
	await sleep(200);
	await page.locator("[data-clip-menu]").click();
	await page.locator("[data-clip-paste]").click();
	let done = false;
	const t0 = Date.now();
	while (Date.now() - t0 < 60000 && !done) {
		await sleep(500);
		done = await page.evaluate(() => (window as any).tryReactos.clipboard.status().counters.pastedIn === 1);
	}
	check("a paste of 103,500 bytes reaches the guest and is answered", done, `${Date.now() - t0} ms`);
} finally {
	await browser.close();
}
console.log(failures === 0 ? "all checks passed" : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
