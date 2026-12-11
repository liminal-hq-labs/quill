// Takes pictures of the try-me pages from a local preview, headless: the DOS page, the ReactOS page (light and dark, at a desktop width and at 360 px), both licences
// pages, and, when the preview has data, the ReactOS page after Start (the guest's own canvas, never the host's screen). Writes PNG files and report.json.
// Usage: BASE=http://127.0.0.1:8080/quill bun preview-shots.ts OUTDIR [--no-start]
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";

const base = (process.env.BASE || "http://127.0.0.1:8080/quill").replace(/\/$/, "");
const chromiumPath = process.env.CHROMIUM || "/usr/bin/chromium";
const outDir = process.argv[2];
if (!outDir) throw new Error("usage: preview-shots.ts OUTDIR [--no-start]");
const tryStart = !process.argv.includes("--no-start");
fs.mkdirSync(outDir, { recursive: true });

const report: Record<string, unknown> = { base, shots: [] as string[], failures: [] as string[] };
const failures = report.failures as string[];
const shots = report.shots as string[];
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const browser = await chromium.launch({ executablePath: chromiumPath, headless: true, args: ["--no-first-run"] });
try {
	const pages: Array<[string, string]> = [
		["dos", "/try/"],
		["dos-licences", "/try/licences.html"],
		["reactos", "/try-reactos/"],
		["reactos-licences", "/try-reactos/licences.html"],
	];
	for (const [scheme, width, height] of [["light", 1280, 900], ["dark", 1280, 900], ["light", 360, 800], ["dark", 360, 800]] as Array<[string, number, number]>) {
		const context = await browser.newContext({ viewport: { width, height }, colorScheme: scheme as "light" | "dark", serviceWorkers: "block" });
		for (const [name, route] of pages) {
			const page = await context.newPage();
			const errors: string[] = [];
			page.on("pageerror", (e) => errors.push(String(e)));
			const response = await page.goto(base + route, { waitUntil: "load" });
			if (!response || !response.ok()) failures.push(`${route} answered ${response ? response.status() : "nothing"}`);
			await sleep(600);
			const file = `${name}-${scheme}-${width}.png`;
			await page.screenshot({ path: path.join(outDir, file), fullPage: width < 500 });
			shots.push(file);
			// The page must not scroll sideways at any width (the cover, the table and the footer stay inside the window).
			const wide = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth + 1);
			if (wide) failures.push(`${name} scrolls sideways at ${width} px (${scheme})`);
			if (errors.length) failures.push(`${name}: ${errors.join("; ")}`);
			await page.close();
		}
		await context.close();
	}

	// The ReactOS page with its data: Start, then the guest's own pixels once the desktop is up.
	const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, serviceWorkers: "block" });
	const page = await context.newPage();
	await page.goto(base + "/try-reactos/", { waitUntil: "load" });
	await page.waitForFunction("document.querySelector('[data-build]') && document.querySelector('[data-build]').textContent !== 'Build: loading'", null, { timeout: 15000 });
	report.buildLine = await page.textContent("[data-build]");
	const hasData = await page.evaluate(async () => (await fetch("web-manifest.json", { cache: "no-store" })).ok);
	report.hasData = hasData;
	if (hasData && tryStart) {
		await page.click("[data-start-cover]");
		let up = false;
		for (let i = 0; i < 240 && !up; i++) {
			await sleep(500);
			up = await page.evaluate(() => {
				const c = (window as any).tryReactos && (window as any).tryReactos.canvas && (window as any).tryReactos.canvas();
				if (!c || !c.width) return false;
				const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
				let lit = 0;
				for (let k = 0; k < d.length; k += 64) if (d[k] + d[k + 1] + d[k + 2] > 60) lit++;
				return lit > d.length / 64 / 4 && document.querySelector("[data-start-cover]") !== null && (document.querySelector("[data-stage]") as HTMLElement).dataset.power === "on";
			});
		}
		report.desktopUp = up;
		if (!up) failures.push("the desktop did not come up within 120 s");
		await sleep(3000);
		await page.screenshot({ path: path.join(outDir, "reactos-started-page.png") });
		shots.push("reactos-started-page.png");
		const png = await page.evaluate(() => (window as any).tryReactos.canvas().toDataURL("image/png"));
		fs.writeFileSync(path.join(outDir, "reactos-started-guest.png"), Buffer.from(png.split(",")[1], "base64"));
		shots.push("reactos-started-guest.png");
		report.status = await page.textContent("[data-status]");
		// The same running page in a phone's width: the screen stays 4:3 under the heading and above the toolbar.
		await page.setViewportSize({ width: 360, height: 800 });
		await sleep(800);
		await page.screenshot({ path: path.join(outDir, "reactos-started-page-360.png"), fullPage: true });
		shots.push("reactos-started-page-360.png");
	} else if (!hasData) {
		report.note = "no web-manifest.json is served, so the page shows its \"not available\" cover";
		await page.click("[data-start-cover]").catch(() => {});
		await sleep(1500);
		await page.screenshot({ path: path.join(outDir, "reactos-not-available.png") });
		shots.push("reactos-not-available.png");
		report.cover = await page.evaluate(() => (document.querySelector("[data-cover]") as HTMLElement).innerText);
	}
	await context.close();
} finally {
	await browser.close();
}
fs.writeFileSync(path.join(outDir, "report.json"), JSON.stringify(report, null, "\t") + "\n");
console.log(JSON.stringify(report, null, "\t"));
process.exit(failures.length ? 1 : 0);
