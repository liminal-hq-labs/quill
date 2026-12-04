// The page's end of the host link against a fake guest (no machine is booted), in headless Chromium: the clipboard menu's words and enablement,
// a paste the PC stops taking (given up, told in words, Cancel, the menu usable again), a paste it refuses or never answers, a large formatted copy,
// Ctrl+V, a copy out of the PC, and the sound card window's statistics (sent although the output never answers). The fake guest is fake-guest.js.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: bun check-link-fake.ts [--shots DIR]      BASE=http://127.0.0.1:PORT uses a server that is already running; without it the repo's static
// server (scripts/pointer/serve.mjs) is started in this process. Exits 1 on any miss.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import type { Browser, BrowserContext, Page } from "playwright-core";
// @ts-ignore: plain JavaScript module shared with the pointer's tests
import { startServer } from "../../../scripts/pointer/serve.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const shotsDir = args.includes("--shots") ? args[args.indexOf("--shots") + 1]! : "";
const CHROMIUM = process.env.CHROMIUM || "/usr/bin/chromium";
const fakeGuestSource = fs.readFileSync(path.join(here, "fake-guest.js"), "utf8");

let failures = 0;
function check(label: string, pass: boolean, detail = "") {
	if (!pass) failures += 1;
	console.log(`${pass ? "ok  " : "FAIL"} ${label}${detail ? " (" + detail + ")" : ""}`);
}
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const served = process.env.BASE ? { base: process.env.BASE, server: null } : await startServer({ port: 0 });
const base: string = served.base;
const browser: Browser = await chromium.launch({ executablePath: CHROMIUM, headless: true, args: ["--no-first-run"] });

/** A fresh page with the fake guest attached through the page's own host-link module. `hello` false leaves the guest silent. */
async function open(context: BrowserContext, options: Record<string, unknown> = {}, hello = true): Promise<Page> {
	const page = await context.newPage();
	page.on("pageerror", (error) => check("no page error", false, error.message));
	await page.goto(`${base}/try-reactos/`);
	await page.addScriptTag({ content: fakeGuestSource });
	const source = await (await fetch(`${base}/try-reactos/try-reactos.js`)).text();
	const hostLink = source.match(/from "\.\/(host-link\.js\?v=[0-9a-f]+)"/)![1]!;
	const vendored = (await (await fetch(`${base}/try-reactos/host-link.js?v=x`)).text()).match(/vendor\/v86-host-link\/host-link\.js\?v=[0-9a-f]+/)![0]!;
	await page.evaluate(
		async ([hostLink, vendored, options, hello]) => {
			const w = window as any;
			// The sound card as the page sees it: counters, and an output that can be made to never answer.
			let frames = 0;
			w.__sinkHangs = false;
			w.tryReactos.soundHandle = {
				stats: () => ({ counters: { dmaFrames: (frames += 1000) }, muted: false, mic: "off", volume: 0.7, guestRate: 22050 }),
				sinkStats: () => (w.__sinkHangs ? new Promise(() => {}) : Promise.resolve({ underrunEvents: 3 })),
				outputState: () => "running",
				setVolume() {},
				codec: () => ({ master: { raw: 0 } }),
			};
			const guest = await w.makeFakeGuest("/try-reactos/" + vendored, options);
			w.__g = guest;
			// The clipboard buttons sit in a part of the toolbar that the page shows only while a machine runs.
			document.querySelector<HTMLElement>("[data-clip-menu]")!.hidden = false;
			const module = await import("/try-reactos/" + hostLink);
			module.attach(guest.emulator, { restored: false });
			if (hello) guest.hello();
		},
		[hostLink, vendored, options, hello] as const,
	);
	return page;
}

const snap = (page: Page) =>
	page.evaluate(() => {
		const q = (s: string) => document.querySelector(s) as HTMLElement;
		const w = window as any;
		return {
			link: w.tryReactos.hostLink.stats().state as string,
			clip: w.tryReactos.clipboard.status(),
			chip: q("[data-clip-chip]").textContent!,
			dot: q("[data-clip-dot]").dataset.tone ?? "none",
			linkLine: q("[data-link-text]").textContent!,
			pasteDisabled: (q("[data-clip-paste]") as HTMLButtonElement).disabled,
			pasteSmall: q("[data-clip-paste] small").textContent!,
			copyDisabled: (q("[data-clip-copy]") as HTMLButtonElement).disabled,
			copySmall: q("[data-clip-copy] small").textContent!,
			cancelHidden: q("[data-clip-cancel]").hidden,
			progress: (q("[data-clip-progress]") as HTMLProgressElement).value,
			status: q("[data-status]").textContent!,
		};
	});
const until = async (page: Page, test: (s: Awaited<ReturnType<typeof snap>>) => boolean, ms: number) => {
	const t0 = Date.now();
	for (;;) {
		const s = await snap(page);
		if (test(s)) return { ok: true, s, ms: Date.now() - t0 };
		if (Date.now() - t0 > ms) return { ok: false, s, ms: Date.now() - t0 };
		await sleep(150);
	}
};
const setClipboard = (page: Page, text: string, html?: string) =>
	page.evaluate(
		async ([text, html]) => {
			const items: Record<string, Blob> = { "text/plain": new Blob([text as string], { type: "text/plain" }) };
			if (html) items["text/html"] = new Blob([html as string], { type: "text/html" });
			await navigator.clipboard.write([new ClipboardItem(items)]);
		},
		[text, html] as const,
	);
const openMenu = async (page: Page) => {
	if (!(await page.locator("[data-clip-paste]").isVisible())) await page.locator("[data-clip-menu]").click();
};
const lines = (n: number) => "line of text 0123456789\r\n".repeat(Math.ceil(n / 25)).slice(0, n);
const shot = async (page: Page, name: string) => {
	if (!shotsDir) return;
	fs.mkdirSync(shotsDir, { recursive: true });
	await page.screenshot({ path: path.join(shotsDir, name + ".png") });
};

const context = await browser.newContext({ viewport: { width: 1280, height: 1000 }, serviceWorkers: "block", permissions: ["clipboard-read", "clipboard-write"] });
await context.addInitScript(() => {
	// The browser's clipboard writes, recorded (the page's own call still goes through).
	const w = window as any;
	w.__written = [];
	const writeText = navigator.clipboard.writeText.bind(navigator.clipboard);
	const write = navigator.clipboard.write.bind(navigator.clipboard);
	navigator.clipboard.writeText = (t: string) => (w.__written.push(t), writeText(t));
	navigator.clipboard.write = async (items: ClipboardItem[]) => {
		for (const item of items) if (item.types.includes("text/plain")) w.__written.push(await (await item.getType("text/plain")).text());
		return write(items);
	};
});

try {
	// ---- the words, before and after the PC answers ----
	{
		const page = await open(context, {}, false);
		await sleep(700);
		const s = await snap(page);
		check("before the PC speaks, the menu and the status line say the same: connecting", s.chip === "Waiting for the PC" && s.linkLine === "Connecting to the PC…" && s.dot === "part", `${s.chip} | ${s.linkLine} | ${s.dot}`);
		check("before the PC speaks, Paste is greyed with its reason", s.pasteDisabled && s.pasteSmall === "Available when the PC is connected.", s.pasteSmall);
		await page.evaluate(() => (window as any).__g.hello());
		const r = await until(page, (x) => x.link === "ready" && x.chip === "Shared with the PC", 3000);
		check("when the PC answers, the menu follows within a second", r.ok && r.ms < 1500 && r.s.linkLine === "PC connected" && !r.s.pasteDisabled && r.s.dot === "ok", `${r.ms} ms: ${r.s.chip} | ${r.s.linkLine}`);
		check("with nothing copied in the PC, Copy from the PC says so", r.s.copyDisabled && r.s.copySmall === "Nothing copied in the PC yet.", r.s.copySmall);
		await page.close();
	}

	// ---- a paste, small and then a large one with formatting ----
	{
		const page = await open(context, {});
		await until(page, (x) => x.link === "ready", 3000);
		await setClipboard(page, "Tiny text ünïcode");
		await openMenu(page);
		await page.locator("[data-clip-paste]").click();
		const r = await until(page, (x) => x.clip.counters.pastedIn === 1, 4000);
		const g = await page.evaluate(() => (window as any).__g.commits);
		check("a small paste reaches the PC whole", r.ok && g.length === 1 && g[0].text.startsWith("Tiny text"), JSON.stringify(g));
		check("after it, the menu is idle and Paste is on again", r.ok && !r.s.pasteDisabled && r.s.cancelHidden, r.s.chip);
		const big = "<p><b>x</b></p>".repeat(20000);
		await setClipboard(page, lines(5000), big);
		await page.locator("[data-clip-paste]").click();
		const r2 = await until(page, (x) => x.clip.counters.pastedIn === 2, 20000);
		const g2 = await page.evaluate(() => (window as any).__g.commits);
		check("a large formatted copy goes as plain text alone", r2.ok && Object.keys(g2[1] || {}).join() === "text", Object.keys(g2[1] || {}).join());
		await page.close();
	}

	// ---- a paste the PC stops taking part way ----
	{
		const page = await open(context, { creditAfterBytes: 50000 });
		await until(page, (x) => x.link === "ready", 3000);
		await setClipboard(page, lines(200000));
		await openMenu(page);
		await page.locator("[data-clip-paste]").click();
		const stalled = await until(page, (x) => x.link === "stalled", 9000);
		check("a stalled link is named: not answering, not waiting", stalled.ok && stalled.s.chip.startsWith("The PC is not answering") && stalled.s.linkLine === "The PC is not answering" && stalled.s.dot === "part", `${stalled.s.chip} | ${stalled.s.linkLine}`);
		const shown = Number((stalled.s.chip.match(/(\d+) %/) || [])[1] ?? -1);
		const written = Math.round(stalled.s.clip.progress * 100);
		check("the percentage is what the PC has credited, not what was written", shown >= 0 && shown <= written, `${shown} % shown, ${written} % written`);
		check("the stalled menu offers Cancel and greys Paste", !stalled.s.cancelHidden && stalled.s.pasteDisabled, stalled.s.pasteSmall);
		await shot(page, "paste-stalled");
		const gaveUp = await until(page, (x) => x.clip.busy === "idle", 14000);
		check("the paste is given up within 14 s of the last movement", gaveUp.ok, `${gaveUp.ms} ms`);
		check("the visitor is told in words and the status line says it", /stopped answering, so the paste was cancelled/.test(gaveUp.s.chip) && /stopped answering/.test(gaveUp.s.status), gaveUp.s.chip);
		check("the menu is not left stuck: no Cancel, no progress bar", gaveUp.s.cancelHidden, `cancel hidden ${gaveUp.s.cancelHidden}`);
		await shot(page, "paste-given-up");
		const back = await until(page, (x) => x.link === "ready" && !x.pasteDisabled, 5000);
		check("the link says hello again and Paste is usable again", back.ok, `${back.s.link}, ${back.s.pasteSmall}`);
		await page.close();
	}

	// ---- Cancel during a stall ----
	{
		const page = await open(context, { creditAfterBytes: 30000 });
		await until(page, (x) => x.link === "ready", 3000);
		await setClipboard(page, lines(120000));
		await openMenu(page);
		await page.locator("[data-clip-paste]").click();
		const sending = await until(page, (x) => x.clip.busy === "sending" && !x.cancelHidden, 4000);
		check("while a paste is sending, Cancel is offered", sending.ok);
		await page.locator("[data-clip-cancel]").click();
		const r = await until(page, (x) => x.clip.busy === "idle", 3000);
		check("Cancel ends the paste at once", r.ok && r.ms < 1500, `${r.ms} ms: ${r.s.chip}`);
		check("and the menu is usable", r.ok && r.s.cancelHidden, r.s.chip);
		await page.close();
	}

	// ---- a paste the PC takes but never answers, and one it refuses ----
	{
		const page = await open(context, { ok: false });
		await until(page, (x) => x.link === "ready", 3000);
		await setClipboard(page, "no answer to this");
		await openMenu(page);
		await page.locator("[data-clip-paste]").click();
		const r = await until(page, (x) => x.clip.busy === "idle" && /stopped answering|did not take/.test(x.chip), 20000);
		check("a paste that is never answered is given up and says why", r.ok, `${r.ms} ms: ${r.s.chip}`);
		await page.close();
		const page2 = await open(context, { ok: false, refuse: "busy" });
		await until(page2, (x) => x.link === "ready", 3000);
		await setClipboard(page2, "refused");
		await openMenu(page2);
		await page2.locator("[data-clip-paste]").click();
		const r2 = await until(page2, (x) => x.clip.busy === "idle" && x.clip.counters.refused === 1, 5000);
		check("a refused paste says the PC did not take it", r2.ok && /did not take the paste \(busy\)/.test(r2.s.chip), r2.s.chip);
		await page2.close();
	}

	// ---- Ctrl+V with the screen selected ----
	{
		const page = await open(context, {});
		await until(page, (x) => x.link === "ready", 3000);
		await setClipboard(page, "via the keyboard");
		const box = (await page.locator("[data-stage]").boundingBox())!;
		await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
		await page.keyboard.press("Control+v");
		const r = await until(page, (x) => x.clip.counters.pastedIn === 1, 4000);
		const keys = await page.evaluate(() => (window as any).__g.keys || []);
		check("Ctrl+V on the screen pushes the clipboard, then sends the V to the PC", r.ok && keys.includes(0x2f), `${r.ms} ms, keys ${keys.length}`);
		await page.close();
	}

	// ---- a copy in the PC ----
	{
		const page = await open(context, {});
		await until(page, (x) => x.link === "ready", 3000);
		await page.evaluate(() => (window as any).tryReactos.clipboard.setActive(false));
		await page.evaluate(() => (window as any).__g.offerText("copied in the PC"));
		const r = await until(page, (x) => !x.copyDisabled, 3000);
		check("a copy in the PC enables Copy from the PC", r.ok, r.s.copySmall);
		check("and the menu says to use it, since the screen was not selected", /Copy from the PC|Select the screen/.test(r.s.chip), r.s.chip);
		await openMenu(page);
		await page.locator("[data-clip-copy]").click();
		const w = await until(page, (x) => x.clip.counters.copiedOut === 1, 3000);
		const written = await page.evaluate(() => (window as any).__written);
		check("Copy from the PC puts the text on the browser's clipboard", w.ok && written.includes("copied in the PC"), JSON.stringify(written));
		await page.close();
	}

	// ---- the sound card window ----
	{
		const page = await open(context, {});
		await until(page, (x) => x.link === "ready", 3000);
		await page.evaluate(() => ((window as any).__sinkHangs = true));
		await page.evaluate(() => (window as any).__g.send("audio", "watch", [["state", "open"]]));
		await sleep(2600);
		const got = await page.evaluate(() => (window as any).__g.got.filter((m: any) => m.channel === "audio").map((m: any) => m.op));
		const stats = got.filter((op: string) => op === "stats").length;
		check("the page answers an open sound card window with its host line", got.includes("host"), got.join());
		check("and sends statistics twice a second although the output never answers", stats >= 3, `${stats} in 2.6 s`);
		const mic = () => page.evaluate(() => { const m = (window as any).__g.got.filter((x: any) => x.channel === "audio" && x.op === "host").pop(); return m ? m.fields.find((f: any) => f[0] === "mic")[1] : null; });
		check("a microphone that is off is said as off, not as missing", (await mic()) === "off", String(await mic()));
		await page.evaluate(() => ((window as any).tryReactos.soundHandle.stats = ((was) => () => ({ ...was(), mic: "denied" }))((window as any).tryReactos.soundHandle.stats)));
		await sleep(1200);
		check("a blocked microphone is said as denied", (await mic()) === "denied", String(await mic()));
		await page.evaluate(() => ((window as any).__sinkHangs = false));
		await sleep(6500);
		const underruns = await page.evaluate(() => { const m = (window as any).__g.got.filter((x: any) => x.op === "stats").pop(); return m ? m.fields.find((f: any) => f[0] === "underruns")[1] : null; });
		check("once the output answers, its underrun count is in them", underruns === "3", String(underruns));
		await page.close();
	}
	// ---- the PC asks for the time ----
	{
		const page = await open(context, { caps: "clip,time,time-zone" });
		await until(page, (x) => x.link === "ready", 3000);
		await sleep(600);
		const sets = () => page.evaluate(() => (window as any).__g.got.filter((m: any) => m.channel === "time" && m.op === "set").length);
		const before = await sets();
		check("the page sends the time when the link comes up", before >= 1, String(before));
		await page.evaluate(() => (window as any).__g.send("time", "ask", []));
		await sleep(400);
		const afterAsk = await sets();
		check("a `time ask` from the PC is answered with a fresh `time set`", afterAsk === before + 1, `${before} then ${afterAsk}`);
		const last = await page.evaluate(() => Object.fromEntries((window as any).__g.got.filter((m: any) => m.channel === "time" && m.op === "set").pop().fields));
		check("the answer has the wall time, the instant and the zone", /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}$/.test(last.local) && /^\d{10,16}$/.test(String(last.utc)), JSON.stringify(last));
		await page.evaluate(() => { (window as any).__g.send("time", "ask", []); (window as any).__g.send("time", "ask", []); });
		await sleep(400);
		check("asks inside two seconds of the one answered are not answered at once", (await sets()) === afterAsk, String(await sets()));
		await sleep(1600);
		check("and are answered once, when the two seconds end", (await sets()) === afterAsk + 1, String(await sets()));
		await sleep(2200);
		check("no further answer follows", (await sets()) === afterAsk + 1, String(await sets()));
		await page.evaluate(() => (window as any).__g.send("time", "ask", []));
		await sleep(400);
		check("an ask after a quiet two seconds is answered at once", (await sets()) === afterAsk + 2, String(await sets()));
		await page.close();
		const quiet = await open(context, { caps: "clip,sys" });
		await until(quiet, (x) => x.link === "ready", 3000);
		await quiet.evaluate(() => (window as any).__g.send("time", "ask", []));
		await sleep(400);
		const none = await quiet.evaluate(() => (window as any).__g.got.filter((m: any) => m.channel === "time").length);
		check("a PC without the time module is not sent the time, ask or no ask", none === 0, String(none));
		await quiet.close();
	}
} finally {
	await browser.close();
	if (served.server) served.server.close();
}
console.log(failures === 0 ? "all checks passed" : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
