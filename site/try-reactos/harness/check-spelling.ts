// Checks spelling in one Quill build in the restored saved state, headless: the dictionary is found, the red wave appears and F7 opens the Spelling dialog.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Restores the saved state over the disk parts in headless Chromium and check that spelling works in one of the two Quill builds: the dictionary
// (EN_CA.DIC in the guest's Quill folder) is found, Check Spelling as You Type puts a red wave under a misspelt word, and F7 opens the Spelling dialog
// instead of saying the dictionary was not found. `--build 32` uses the Quill that is open in the saved state; `--build 16` starts the Windows 3.x build
// through WineVDM from the Run box (the same command line as the desktop shortcut) and checks that one. Pixels come from the emulator canvas, never from
// the host desktop; input goes through the page's own emulator API. Prints one JSON line with the timings (the wave and the dialog, in seconds after the
// last key and after F7) and a `failures` list, and exits non-zero when it is not empty.
// Usage: BASE=http://127.0.0.1:8095 bun check-spelling.ts OUTDIR [--build 32|16] [--param k=v ...]
//   defaults: state=/images/state.l22.bin.zst, disk=/images/parts/.img.zst, ram=256

import { BASE, KEY, PROFILES, grab, launch, pageUrl, save, sleep, waitFor } from "./lib.ts";

const args = process.argv.slice(2);
const outDir = args[0];
if (!outDir) throw new Error("usage: check-spelling.ts OUTDIR [--build 32|16] [--param k=v ...]");
const build = args.includes("--build") ? args[args.indexOf("--build") + 1] : "32";
if (build !== "32" && build !== "16") throw new Error("--build is 32 or 16");
const params: Record<string, string> = { state: "/images/state.l22.bin.zst", disk: "/images/parts/.img.zst", ram: "256" };
args.forEach((arg, index) => {
	if (arg === "--param") {
		const eq = args[index + 1].indexOf("=");
		params[args[index + 1].slice(0, eq)] = args[index + 1].slice(eq + 1);
	}
});
if (!("audio" in params) && (await fetch(new URL("/images/state.audio.json", BASE), { method: "HEAD" }).then((r) => r.ok, () => false))) params.audio = "/images/state.audio.json";

// The text typed over the letter's first words: a misspelt word at each end and good words between. The wave is pure red, which the toolbar's red letter
// also is, so the count is taken before the typing and only a rise counts.
// The Spelling dialog covers well over this share of the screen; the one-line message box under it (0.066 against 0.125 on the real image).
const DIALOG_SHARE = 0.09;
const TYPED = "Teh quick brown fox jumpd over ";
const HOME = [0xe0, 0x47];
const F7 = [0x41];
const WIN16_COMMAND = String.raw`"C:\Program Files\otvdm\otvdmw.exe" C:\Quill\QUILL.EXE C:\Quill\DEMO16.QLD`;
// The Win16 window, centred, is wider than the Win32 one: a pixel at its right frame is window grey only while it is on screen (check-win16.sh).
const whiteFraction =
	"(() => { const c = window.tryReactos.canvas(); if (!c || !c.width) return 0; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 16) if (d[i] > 250 && d[i+1] > 250 && d[i+2] > 250) n++; return n / (d.length / 16); })()";
const redCount =
	"(() => { const c = window.tryReactos.canvas(); if (!c || !c.width) return 0; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] > 235 && d[i+1] < 40 && d[i+2] < 40) n++; return n; })()";
// How many of a coarse grid of pixels differ from a reference taken earlier.
const sample =
	"(() => { const c = window.tryReactos.canvas(); return Array.from(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.filter((_, i) => i % 4 === 0 && i % 64 === 0)); })()";
const changedShare = (page: any, reference: number[]) =>
	page.evaluate((ref: number[]) => {
		const c = window.tryReactos.canvas();
		const now = c.getContext("2d").getImageData(0, 0, c.width, c.height).data.filter((_: number, i: number) => i % 4 === 0 && i % 64 === 0);
		let changed = 0;
		for (let i = 0; i < ref.length; i++) if (Math.abs(ref[i] - now[i]) > 24) changed++;
		return changed / ref.length;
	}, reference);

const run = `check-spelling-${Date.now().toString(36)}`;
const session = await launch(run, PROFILES.unthrottled, false);
const failures: string[] = [];
const page = session.page;
const press = (codes: number[][]) =>
	page.evaluate((keys) => {
		for (const code of keys) window.tryReactos.input.key(code);
		for (const code of [...keys].reverse()) window.tryReactos.input.key(code.map((value: number) => value | 0x80));
	}, codes);
const type = async (text: string, every = 110) => {
	for (const ch of text) {
		await page.evaluate((x) => window.tryReactos.input.text(x), ch);
		await sleep(every);
	}
};
const timings: Record<string, number | null> = {};
try {
	await page.goto(pageUrl(run, params));
	await page.click("[data-start]");
	if ((await waitFor(page, "window.__m.taskbarScore() > 0.3", 240000)) === null) failures.push("no themed taskbar after the restore");
	if ((await waitFor(page, `${whiteFraction} > 0.3`, 60000)) === null) failures.push("no Quill window (a large white document area) after the restore");
	await sleep(4000);

	if (build === "16") {
		// Win+R, the shortcut's command line, Enter. WineVDM inside the emulator is slow, so the window is waited for patiently: the wave check below is the proof it is up.
		await press([KEY.win, KEY.r]);
		await sleep(2500);
		await type(WIN16_COMMAND);
		await sleep(500);
		await press([KEY.enter]);
		const started = Date.now();
		// The Windows 3.x window draws the same white page as the Win32 one, so the pause is time, not a pixel: a good share of a minute, then a picture to see.
		await sleep(45000);
		timings.win16LaunchWaitedS = Math.round((Date.now() - started) / 1000);
		const launched = await grab(page);
		if (launched) save(outDir, `quill${build}-launched.png`, launched.png);
	}

	const redBefore: number = await page.evaluate(redCount);
	await press([HOME]);
	await sleep(500);
	await type(TYPED);
	const typedAt = Date.now();
	const typed = await grab(page);
	if (typed) save(outDir, `quill${build}-typed.png`, typed.png);
	// Check Spelling as You Type: a quiet 0.3 s, then the line's words a few at a time; the first scan also reads the dictionary.
	const waveMs = await waitFor(page, `${redCount} > ${redBefore + 20}`, build === "16" ? 180000 : 60000, 250);
	timings.waveAfterTypingS = waveMs === null ? null : Math.round(waveMs / 100) / 10;
	timings.redBefore = redBefore;
	timings.redAfter = await page.evaluate(redCount);
	if (waveMs === null) failures.push(`Quill ${build}: no red wave under the misspelt words (the dictionary was not found, or the check did not run): red pixels ${redBefore} before, ${timings.redAfter} after`);
	await sleep(3000);
	const waved = await grab(page);
	if (waved) save(outDir, `quill${build}-wave.png`, waved.png);

	// F7: the Spelling dialog (a window with a suggestion list) or, with no dictionary, a one-line message box. The share of the screen that changes tells them apart.
	const before: number[] = await page.evaluate(sample);
	await press([F7]);
	const f7At = Date.now();
	// WineVDM inside the emulator is slow to open the dialog (the first check reads the dictionary again), so the Windows 3.x build is polled for up to two minutes.
	const f7Deadline = Date.now() + (build === "16" ? 120000 : 6000);
	await sleep(build === "16" ? 15000 : 6000);
	let share: number = await changedShare(page, before);
	while (share < DIALOG_SHARE && Date.now() < f7Deadline) {
		await sleep(2000);
		share = await changedShare(page, before);
	}
	await sleep(1000);
	const f7 = await grab(page);
	if (f7) save(outDir, `quill${build}-f7.png`, f7.png);
	share = await changedShare(page, before);
	timings.f7ChangedShare = Math.round(share * 10000) / 10000;
	if (share < DIALOG_SHARE) failures.push(`Quill ${build}: F7 changed only ${(share * 100).toFixed(2)}% of the screen, less than the Spelling dialog's ${(DIALOG_SHARE * 100).toFixed(1)}%: the dictionary was not found`);
	void typedAt;
	void f7At;
	await press([KEY.esc]);
	console.log(JSON.stringify({ build, timings, failures }));
} finally {
	await session.close();
}
if (failures.length > 0) {
	console.error(failures.join("\n"));
	process.exit(1);
}
