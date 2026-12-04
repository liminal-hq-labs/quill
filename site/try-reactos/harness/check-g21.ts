// The unverified try-page items of the release plan (G21), on the staged ReactOS desktop in headless Chromium or Firefox: a 100 KB paste into Notepad (whole and byte
// for byte on the way back), the Volume Control's views, the Host Link Status window's Sound tab counting live, the tray without a network icon, and a tray started
// after the link is up asking the page for the time. It records what the page sends and receives for the `time` channel, with the time of each message, and saves a
// screenshot after every step (the guest's own pixels) for a person to read. Nothing here is a pass or fail on pixels: the screenshots are the evidence.
// Usage: BASE=http://127.0.0.1:8131 IMAGES_DIR=DIR [BROWSER=firefox] bun check-g21.ts OUTDIR     (unset WAYLAND_DISPLAY)
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { guestTools, openBrowser, pageUrl, save, sleep, startStagedDesktop, waitFor, grab } from "./vendor-lib.ts";

const outDir = process.argv[2];
if (!outDir) throw new Error("usage: check-g21.ts OUTDIR");
const browserName = process.env.BROWSER === "firefox" ? "firefox" : "chromium";
const only = (process.env.ONLY || "").split(",").filter(Boolean);
const wanted = (name: string) => only.length === 0 || only.includes(name);
const failures: string[] = [];
const expect = (ok: boolean, message: string) => {
	if (!ok) failures.push(message);
	console.log((ok ? "ok   " : "FAIL ") + message);
};

const { browser, page } = await openBrowser(browserName);
page.on("pageerror", (e) => failures.push("page error: " + String(e)));
await page.addInitScript(() => {
	(window as any).__wire = [];
});
const { press, run } = guestTools(page);
const ev = <T>(expression: string): Promise<T> => page.evaluate(expression) as Promise<T>;
const shot = async (name: string) => {
	const frame = await grab(page);
	if (frame) save(outDir, `${browserName}-${name}.png`, frame.png);
};
const KEYS = { alt: [0x38], o: [0x18], p: [0x19], tab: [0x0f], enter: [0x1c], esc: [0x01], ctrl: [0x1d], a: [0x1e], c: [0x2e], v: [0x2f], end: [0xe0, 0x4f], home: [0xe0, 0x47], down: [0xe0, 0x50], up: [0xe0, 0x48], right: [0xe0, 0x4d] };
// What the `time` channel carried, in both directions, with the browser's clock at each message (ms since the page started).
const hookWire = () =>
	page.evaluate(() => {
		const w = window as any;
		const host = w.tryReactos.hostLink;
		const t0 = performance.now();
		const note = (dir: string, m: any) => {
			if (m.channel === "time" || (m.channel === "audio" && m.op === "stats")) w.__wire.push({ dir, channel: m.channel, op: m.op, at: Math.round(performance.now() - t0) });
		};
		const send = host.send.bind(host);
		host.send = (channel: string, op: string, ...rest: any[]) => {
			note("page>pc", { channel, op });
			return send(channel, op, ...rest);
		};
		host.on("message", (m: any) => note("pc>page", m));
	});
const wire = () => ev<{ dir: string; channel: string; op: string; at: number }[]>("window.__wire");
const clearWire = () => ev<void>("window.__wire.length = 0");
const report: Record<string, unknown> = { browser: browserName };

try {
	const started = await startStagedDesktop(page, pageUrl("", { debug: "1", mouse: "follow" }, { plain: true }));
	report.desktopMs = started.ms;
	await sleep(4000);
	await hookWire();
	const caps: string[] = await ev("window.tryReactos.hostLink.stats().peer.caps");
	expect(caps.includes("time") && caps.includes("audio"), `the helper from the saved desktop says hello with ${caps.join(" ")}`);
	await shot("00-desktop");

	// ---- the tray without a network icon ----
	if (wanted("tray")) {
		const frame = await grab(page);
		if (frame) save(outDir, `${browserName}-01-tray-area.png`, frame.png);
		report.trayNote = "see 01-tray-area.png and the cropped strip beside it: the notification area of the saved desktop";
	}

	// ---- the 100 KB paste ----
	if (wanted("paste")) {
		const lines: string[] = [];
		for (let n = 1; n <= 4140; n++) lines.push(`line ${String(n).padStart(5, "0")} 0123456789 abc`);
		const text = lines.join("\r\n") + "\r\n";
		report.pasteBytes = text.length;
		await run("notepad");
		await sleep(5000);
		await page.click("[data-stage]");
		await shot("02-notepad-open");
		await page.evaluate(() => document.exitPointerLock && document.exitPointerLock());
		await sleep(200);
		const t0 = Date.now();
		// The page reads the browser's clipboard from the Paste item (a gesture), as a visitor's own paste does. Firefox is given its testing clipboard prefs
		// by openBrowser(), since a headless page cannot click Firefox's own Paste button.
		await page.evaluate((t) => navigator.clipboard.writeText(t), text);
		await page.locator("[data-clip-menu]").click();
		await page.locator("[data-clip-paste]").click();
		const done = await waitFor(page, "window.tryReactos.clipboard.status().counters.pastedIn >= 1", 90000, 250);
		report.pasteMs = Date.now() - t0;
		expect(done !== null, `the page reports a ${text.length} byte paste answered by the PC (${report.pasteMs} ms)`);
		await shot("03-paste-answered");
		// In the PC: select the Notepad window, paste, then go to the end of the text.
		await page.click("[data-stage]");
		await sleep(500);
		await press([KEYS.ctrl, KEYS.v]);
		await sleep(6000);
		await shot("04-notepad-pasted-top");
		await press([KEYS.ctrl, KEYS.end]);
		await sleep(2000);
		await shot("05-notepad-pasted-end");
	}

	// ---- the Volume Control ----
	if (wanted("volume")) {
		// The pointer follows the page's mouse over the screen, so a click is a position on the PC's own 1024 by 768 picture.
		const click = async (x: number, y: number) => {
			const box = (await page.locator("[data-stage] canvas").first().boundingBox())!;
			const px = box.x + (x / 1024) * box.width;
			const py = box.y + (y / 768) * box.height;
			await page.mouse.move(px, py, { steps: 6 });
			await sleep(250);
			await page.mouse.down();
			await sleep(200);
			await page.mouse.up();
			await sleep(1200);
		};
		await run("sndvol32");
		await sleep(6000);
		await shot("10-volume-control");
		await click(27, 37); // Options
		await shot("11-volume-options-menu");
		await click(55, 57); // the first item, Properties
		await sleep(1500);
		await shot("12-volume-properties");
	}

	// ---- the Sound tab, counting live ----
	if (wanted("sound")) {
		await clearWire();
		await run("C:\\Quill\\HLTRAY.EXE /sound");
		await sleep(5000);
		await shot("20-sound-tab-a");
		const a = await wire();
		await sleep(4000);
		await shot("21-sound-tab-b");
		// A test sound from the window's own button (Alt+P): the card's counters move while the page keeps sending statistics.
		await press([KEYS.alt, KEYS.p]);
		await sleep(1200);
		await shot("22-sound-tab-playing");
		await sleep(2500);
		await shot("23-sound-tab-after");
		const b = await wire();
		const statsA = a.filter((m) => m.op === "stats").length;
		const statsB = b.filter((m) => m.op === "stats").length;
		report.soundStatsMessages = { atFirstShot: statsA, atSecondShot: statsB };
		expect(statsB > statsA && statsB > 0, `while the Sound tab is open the page sends audio stats (${statsA} then ${statsB} in 4 s)`);
	}

	// ---- a tray started after the link is up asks for the time ----
	if (wanted("late")) {
		await page.click("[data-stage]");
		await run("taskkill /f /im hltray.exe");
		await sleep(4000);
		await shot("30-tray-ended");
		await sleep(2000);
		await clearWire();
		const t0 = Date.now();
		await run("C:\\Quill\\HLTRAY.EXE /time");
		const asked = await waitFor(page, "window.__wire.some(m => m.channel === 'time' && m.op === 'ask')", 60000, 200);
		report.lateAskMs = asked === null ? null : Date.now() - t0;
		await sleep(3000);
		const w = await wire();
		report.lateWire = w.filter((m) => m.channel === "time");
		expect(asked !== null, "a tray started late asks the page for the time");
		expect(w.some((m) => m.dir === "page>pc" && m.channel === "time" && m.op === "set"), "the page answers the late ask with `time set`");
		await shot("31-late-tray-clock-tab");
	}

	// ---- two asks half a second apart: the second is answered once, when the two seconds of the first end ----
	if (wanted("trailing")) {
		await page.click("[data-stage]");
		await run("C:\\Quill\\HLTRAY.EXE /time");
		await sleep(9000);
		await clearWire();
		// The Clock tab's button (Alt+P, "Set from the page now"), pressed twice 0.5 s apart.
		const t0 = Date.now();
		await press([KEYS.alt, KEYS.p]);
		await sleep(450);
		await press([KEYS.alt, KEYS.p]);
		await sleep(5000);
		const w = (await wire()).filter((m) => m.channel === "time");
		report.trailingWire = w;
		const asks = w.filter((m) => m.dir === "pc>page" && m.op === "ask");
		const sets = w.filter((m) => m.dir === "page>pc" && m.op === "set");
		report.trailingAsksSets = { asks: asks.map((m) => m.at), sets: sets.map((m) => m.at), keysTookMs: Date.now() - t0 };
		expect(asks.length === 2, `the PC asked twice (${asks.length})`);
		expect(sets.length === 2, `the page sent two time sets (${sets.length})`);
		if (asks.length === 2 && sets.length === 2) {
			const gap = sets[1]!.at - sets[0]!.at;
			expect(Math.abs(sets[0]!.at - asks[0]!.at) < 300, `the first set answers the first ask at once (${sets[0]!.at - asks[0]!.at} ms)`);
			expect(gap >= 1900 && gap <= 2300, `the second set comes when the two seconds end, ${gap} ms after the first`);
		}
		await shot("40-two-asks");
	}

	report.wireTail = (await wire()).slice(-12);
} catch (e) {
	failures.push(String(e));
	await shot("99-failed").catch(() => {});
} finally {
	save(outDir, `${browserName}-g21-report.json`, JSON.stringify({ ...report, failures }, null, 2));
	await browser.close();
}
console.log(failures.length === 0 ? "done" : `${failures.length} failed: ${failures.join("; ")}`);
