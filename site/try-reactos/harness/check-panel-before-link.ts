// The Diagnostics panel opened before the link is up (SITE-124): the System row and the log must be asked for as soon as the helper has said hello,
// not only when the panel is toggled. Opens the panel, then presses Start (the saved desktop), then Reset, and each time expects the System row to
// show the PC's own line (not "Waiting for the PC…") and the page to be asking `sys get` about once a second. Needs the staged page (tools/stage-web.py)
// and the server (bun serve.ts) running. Exits non-zero on a failed check.
// Usage: BASE=http://127.0.0.1:8095 bun check-panel-before-link.ts OUTDIR
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { PROFILES, grab, launch, pageUrl, save, sleep, waitFor } from "./lib.ts";

const outDir = process.argv[2];
if (!outDir) throw new Error("usage: check-panel-before-link.ts OUTDIR");

const failures: string[] = [];
const expect = (ok: boolean, message: string) => {
	console.log((ok ? "ok   " : "FAIL ") + message);
	if (!ok) failures.push(message);
};

const session = await launch("", PROFILES.unthrottled, false);
const page = session.page;
const system = () => page.evaluate(() => [...document.querySelectorAll("[data-kit-diag] dt")].find((d) => d.textContent === "System")?.nextElementSibling?.textContent ?? "");
const sysGets = () => page.evaluate(() => (window as any).__sysGets as number);
const press = (selector: string) => page.evaluate((s: string) => (document.querySelector(s) as HTMLElement).click(), selector);
const PC_LINE = "document.querySelector('[data-kit-diag]') && /memory/.test(document.querySelector('[data-kit-diag]').textContent)";

// Counts the page's `sys get` messages whenever a link is attached (a Reset makes a new one).
await page.addInitScript(() => {
	const w = window as any;
	w.__sysGets = 0;
	setInterval(() => {
		const host = w.tryReactos && w.tryReactos.hostLink;
		if (!host || host.__counted) return;
		host.__counted = true;
		const send = host.send.bind(host);
		host.send = (channel: string, op: string, ...rest: unknown[]) => {
			if (channel === "sys" && op === "get") w.__sysGets++;
			return send(channel, op, ...rest);
		};
	}, 5);
});

try {
	await page.goto(pageUrl("", {}, { plain: true }));
	await page.waitForFunction("document.querySelector('[data-build]').textContent !== 'Build: loading'", null, { timeout: 30000 });
	// The panel first, then the machine.
	await page.evaluate(() => ((document.querySelector("[data-diag]") as HTMLDetailsElement).open = true));
	await press("[data-start]");
	const first = await waitFor(page, PC_LINE, 40000, 250);
	await sleep(1500);
	expect(first !== null, `panel open before Start: the System row has the PC's line (${(await system()).slice(0, 60)})`);
	expect((await sysGets()) >= 1, `panel open before Start: the page asked sys get (${await sysGets()})`);
	const shot = await grab(page);
	if (shot) save(outDir, "panel-before-start.png", shot.png);

	// Reset builds a new machine and a new link, with the panel still open.
	await press("[data-reset]");
	await page.waitForFunction("window.tryReactos.hostLink && window.tryReactos.hostLink.stats().state === 'ready'", null, { timeout: 40000 });
	const again = await waitFor(page, `(() => { const dt = [...document.querySelectorAll('[data-kit-diag] dt')].find((d) => d.textContent === 'System'); return dt && /memory/.test(dt.nextElementSibling.textContent); })()`, 20000, 250);
	expect(again !== null, `panel open through Reset: the System row has the PC's line again (${(await system()).slice(0, 60)})`);

	// Closing the panel still stops the asking.
	await page.evaluate(() => ((document.querySelector("[data-diag]") as HTMLDetailsElement).open = false));
	await sleep(1500);
	const after = await sysGets();
	await sleep(3000);
	expect((await sysGets()) === after, "panel closed: no more sys get");
} finally {
	await session.close();
}
if (failures.length > 0) {
	console.log(`${failures.length} failed`);
	process.exit(1);
}
console.log("all passed");
