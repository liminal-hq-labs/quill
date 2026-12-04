// Letter spacing at every zoom: on a cold boot of a disk, Quill opens a new document, types a few paragraphs of ordinary prose, and the
// page is saved from the emulator canvas at 50, 75, 100, 125, 150 and 200 percent. The pictures are read by `tools/zoom_spacing.py`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: BASE=http://127.0.0.1:18491 bun check-zoom-spacing.ts OUTDIR [--disk NAME]     (the server: PORT=18491 IMAGES_DIR=DIR bun serve.ts; DIR/NAME.img is the QAGRR disk, default qagrr)
import {
	PROFILES,
	grab,
	launch,
	pageUrl,
	save,
	sleep,
	waitFor,
} from "./lib.ts";

const args = process.argv.slice(2);
const outDir = args[0];
if (!outDir)
	throw new Error("usage: check-zoom-spacing.ts OUTDIR [--disk NAME]");
const disk = args.includes("--disk")
	? args[args.indexOf("--disk") + 1]!
	: "qagrr";

const PARAGRAPHS = [
	"The new try page is up at http://127.0.0.1:8121/try-reactos/, and the DOS page is at http://127.0.0.1:8121/try/. Both return 200. They're served only on this machine.",
	"Clipboard, page to Quill: text arrives by the menu and by Ctrl+V. A 97 KB paste arrived whole in about 3 seconds, and a 100 KB paste by Ctrl+V. It's a fake tone, not a real mic, and the Sound tab shows live stats.",
	"Please try the mic with a real microphone, and the sound if you can. Those are the two checks I couldn't do. Whole words wide, narrow, little, mill and wow.",
];
const KEYS = {
	ctrl: [0x1d],
	n: [0x31],
	minus: [0x0c],
	zero: [0x0b],
	plus: [0x4e],
	enter: [0x1c],
};

const run = `zoom-spacing-${Date.now().toString(36)}`;
const session = await launch(run, PROFILES.unthrottled, false);
const page = session.page;
const press = (codes: number[][]) =>
	page.evaluate((keys) => {
		for (const code of keys) window.tryReactos.input.key(code);
		for (const code of [...keys].reverse())
			window.tryReactos.input.key(code.map((value: number) => value | 0x80));
	}, codes);

try {
	await page.goto(
		pageUrl(run, { disk: `/images/${disk}.img`, boot: "hd", ram: "256" }),
	);
	await page.click("[data-start]");
	const desktop = await waitFor(
		page,
		"window.__m.taskbarScore() > 0.3",
		1500000,
		2000,
	);
	if (desktop === null) throw new Error("the desktop never came up");
	const white =
		"(() => { const c = window.tryReactos.canvas(); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 16) if (d[i] > 250 && d[i+1] > 250 && d[i+2] > 250) n++; return n / (d.length / 16); })() > 0.3";
	if ((await waitFor(page, white, 600000, 3000)) === null)
		throw new Error("Quill's window never showed");
	await sleep(8000);
	await press([KEYS.ctrl, KEYS.n]);
	await sleep(3000);
	for (const line of PARAGRAPHS) {
		for (const ch of line) {
			await page.evaluate((c: string) => window.tryReactos.input.text(c), ch);
			await sleep(15);
		}
		await press([KEYS.enter]);
		await press([KEYS.enter]);
	}
	await sleep(3000);
	// Page Width is 100 percent at this window size; the zoom list steps from there.
	const steps: [string, number[][]][] = [
		["100", [KEYS.ctrl, KEYS.zero]],
		["125", [KEYS.ctrl, KEYS.plus]],
		["150", [KEYS.ctrl, KEYS.plus]],
		["200", [KEYS.ctrl, KEYS.plus]],
		["200b", [KEYS.ctrl, KEYS.zero]],
		["75", [KEYS.ctrl, KEYS.minus]],
		["50", [KEYS.ctrl, KEYS.minus]],
	];
	for (const [name, keys] of steps) {
		await press(keys);
		await sleep(4000);
		const frame = await grab(page);
		if (frame) save(outDir, `${name}.png`, frame.png);
	}
} finally {
	await session.close();
}
console.log("saved to " + outDir);
