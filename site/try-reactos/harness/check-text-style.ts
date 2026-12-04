// Every line of a typed paragraph is drawn in the one font: on a cold boot of a disk, Quill opens a new document, types the paragraph the host
// link's QA pasted (one line of it came out in a small monospace face on ReactOS when the page was drawn at 100 percent and at Page Width),
// and the check reads the ink density of each text line from the emulator canvas at Page Width and 150 percent. A line whose ink is
// much thinner than the others is in another font. Pixels come from the canvas, never the host desktop. Exits non-zero on a miss.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: BASE=http://127.0.0.1:18490 bun check-text-style.ts OUTDIR [--disk NAME]     (the server: PORT=18490 IMAGES_DIR=DIR bun serve.ts; DIR/NAME.img is the QAGRR disk, default qagrr)
import path from "node:path";
import { KEY, PROFILES, grab, launch, pageUrl, save, sleep, waitFor } from "./lib.ts";

const args = process.argv.slice(2);
const outDir = args[0];
if (!outDir) throw new Error("usage: check-text-style.ts OUTDIR [--disk NAME]");
const disk = args.includes("--disk") ? args[args.indexOf("--disk") + 1]! : "qagrr";

const PARAGRAPH = [
	"The builder checked each of your points in headless Chromium:",
	"",
	"- Network card: it's gone, and the tray shows only the speaker, power, keyboard layout and host link icons.",
	'- Sound test: it\'s now under Start > Programs > Afterglow, and it plays "Dusk melody".',
	'- Host link: double-clicking its tray icon opens the status window with four tabs. The Sound tab shows live stats, with no "Waiting for the page". In the test it read 8000 Hz, 77,942 frames played and 0 underruns.',
	"- Recording mixer: Volume Control lists the Microphone and has it selected. With the page's mic on and a fake 1 kHz tone, Sound Recorder recorded a real waveform, with no silent frames.",
];
const KEYS = { ctrl: [0x1d], n: [0x31], minus: [0x0c], zero: [0x0b], plus: [0x4e], enter: [0x1c] };

const failures: string[] = [];
const run = `text-style-${Date.now().toString(36)}`;
const session = await launch(run, PROFILES.unthrottled, false);
const page = session.page;
const press = (codes: number[][]) =>
	page.evaluate((keys) => {
		for (const code of keys) window.tryReactos.input.key(code);
		for (const code of [...keys].reverse()) window.tryReactos.input.key(code.map((value: number) => value | 0x80));
	}, codes);

// The ink density of each text line in the page area: the dark pixels of the line's slot (one line pitch of rows, 17 pixels at 100 percent)
// per column between its first and last dark column. A line drawn in a small thin face has a fraction of the density of one in the
// document's font, whatever letters it holds. Slots that hold a short line or none are left out.
const lineDensities = (scale: number) =>
	page.evaluate((scale: number) => {
		const canvas = window.tryReactos.canvas() as HTMLCanvasElement;
		const g = canvas.getContext("2d")!;
		// The page area of Quill's window on the page's 1024 by 768 screen.
		const left = 100;
		const top = 170;
		const width = 810;
		const height = 495;
		const data = g.getImageData(left, top, width, height).data;
		const dark = (x: number, y: number) => {
			const i = (y * width + x) * 4;
			return data[i]! < 110 && data[i + 1]! < 110 && data[i + 2]! < 110;
		};
		const rowInk = (y: number) => {
			let n = 0;
			for (let x = 0; x < width; x++) if (dark(x, y)) n++;
			return n;
		};
		// The first text row, below the sheet's edge.
		let first = 10;
		while (first < height && rowInk(first) === 0) first++;
		const pitch = 17 * scale;
		const densities: number[] = [];
		for (let k = 0; first - 3 + (k + 1) * pitch < height; k++) {
			const from = Math.round(first - 3 + k * pitch);
			const to = Math.round(first - 3 + (k + 1) * pitch);
			let total = 0;
			let lo = width;
			let hi = 0;
			for (let y = from; y < to; y++) {
				for (let x = 0; x < width; x++) {
					if (dark(x, y)) {
						total++;
						lo = Math.min(lo, x);
						hi = Math.max(hi, x);
					}
				}
			}
			if (hi - lo > 250) densities.push(Number((total / (hi - lo + 1)).toFixed(2)));
		}
		return densities;
	}, scale);

try {
	await page.goto(pageUrl(run, { disk: `/images/${disk}.img`, boot: "hd", ram: "256" }));
	await page.click("[data-start]");
	const desktop = await waitFor(page, "window.__m.taskbarScore() > 0.3", 1500000, 2000);
	if (desktop === null) throw new Error("the desktop never came up");
	const white =
		"(() => { const c = window.tryReactos.canvas(); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 16) if (d[i] > 250 && d[i+1] > 250 && d[i+2] > 250) n++; return n / (d.length / 16); })() > 0.3";
	if ((await waitFor(page, white, 600000, 3000)) === null) throw new Error("Quill's window never showed");
	await sleep(8000);
	await press([KEYS.ctrl, KEYS.n]);
	await sleep(3000);
	for (const line of PARAGRAPH) {
		for (const ch of line) {
			await page.evaluate((c: string) => window.tryReactos.input.text(c), ch);
			await sleep(15);
		}
		await press([KEYS.enter]);
	}
	await sleep(3000);
	// Page Width is 100 percent at this window size; then the steps up the zoom list from there.
	const steps: [string, number[][], number][] = [
		["page-width", [KEYS.ctrl, KEYS.zero], 1],
		["125", [KEYS.ctrl, KEYS.plus], 0],
		["150", [KEYS.ctrl, KEYS.plus], 1.5],
	];
	for (const [name, keys, scale] of steps) {
		await press(keys);
		await sleep(4000);
		const frame = await grab(page);
		if (frame) save(outDir, `${name}.png`, frame.png);
		// 125 percent has a line pitch of 21.25 pixels, which the slots cannot follow; its frame is saved and not measured.
		if (scale === 0) continue;
		const densities = await lineDensities(scale);
		const sorted = [...densities].sort((x, y) => x - y);
		const median = sorted[Math.floor(sorted.length / 2)] ?? 0;
		const odd = densities.filter((d) => d < median * 0.8);
		console.log(JSON.stringify({ zoom: name, lines: densities.length, median, odd }));
		if (densities.length < 6) failures.push(`${name}: only ${densities.length} text lines found`);
		if (odd.length > 0) failures.push(`${name}: ${odd.length} line(s) are drawn thinner than the rest (${odd.join(", ")} against ${median})`);
	}
} finally {
	await session.close();
}
if (failures.length > 0) {
	console.log("FAIL\n" + failures.join("\n"));
	process.exit(1);
}
console.log("ok: every line is in one font at " + path.resolve(outDir));
