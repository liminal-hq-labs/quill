// The try pages' heading row and screen focus ring in headless Chromium, at two widths and in both themes: the ReactOS | DOS switch has the same
// bounding box on /try/ and /try-reactos/ (a longer lede or title never moves it), and the gold focus ring around the screen shows on all four sides
// (the toolbar sits over the top edge when the screen is under it, and over the bottom edge on a phone).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: bun check-try-header.ts [--shots DIR]      BASE=http://127.0.0.1:PORT uses a server that is already running; without it the repo's static
// server (scripts/pointer/serve.mjs) is started in this process. Exits 1 on any miss.
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";
import type { Page } from "playwright-core";
// @ts-ignore: plain JavaScript module shared with the pointer's tests
import { startServer } from "../../../scripts/pointer/serve.mjs";

const args = process.argv.slice(2);
const shotsDir = args.includes("--shots") ? args[args.indexOf("--shots") + 1]! : "";
const served = process.env.BASE ? { base: process.env.BASE, server: null } : await startServer({ port: 0 });
const base: string = served.base;
let failures = 0;
function check(label: string, pass: boolean, detail = "") {
	if (!pass) failures += 1;
	console.log(`${pass ? "ok  " : "FAIL"} ${label}${detail ? " (" + detail + ")" : ""}`);
}
const PAGES = { reactos: "/try-reactos/", dos: "/try/" } as const;
const WIDTHS = [1280, 390];

/** The colour of one pixel of a PNG, read through a canvas in the page. */
const pixels = (page: Page, png: Buffer, points: [number, number][]) =>
	page.evaluate(
		async ([b64, points]) => {
			const bytes = Uint8Array.from(atob(b64 as string), (c) => c.charCodeAt(0));
			const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
			const canvas = document.createElement("canvas");
			canvas.width = bitmap.width;
			canvas.height = bitmap.height;
			const context = canvas.getContext("2d")!;
			context.drawImage(bitmap, 0, 0);
			return (points as [number, number][]).map(([x, y]) => Array.from(context.getImageData(x, y, 1, 1).data.slice(0, 3)));
		},
		[png.toString("base64"), points] as const,
	);
const parse = (css: string) => (css.match(/\d+(\.\d+)?/g) || []).slice(0, 3).map(Number);

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium", headless: true, args: ["--no-first-run"] });
try {
	for (const scheme of ["light", "dark"] as const) {
		for (const width of WIDTHS) {
			const boxes: Record<string, { x: number; y: number; width: number; height: number }> = {};
			for (const [name, url] of Object.entries(PAGES)) {
				const context = await browser.newContext({ viewport: { width, height: 1000 }, colorScheme: scheme });
				const page = await context.newPage();
				await page.goto(base + url);
				await page.waitForTimeout(400);
				boxes[name] = (await page.locator(".try-switch").boundingBox())!;

				// The ring: the screen has the keyboard; each side's ring (3 px wide, 3 px out) is the focus colour in a screenshot.
				await page.evaluate(() => document.querySelector<HTMLElement>("[data-stage]")!.focus());
				await page.waitForTimeout(150);
				const colour = parse(await page.evaluate(() => getComputedStyle(document.querySelector("[data-stage]")!).outlineColor));
				const rect = (await page.locator("[data-stage]").boundingBox())!;
				await page.evaluate((y) => window.scrollTo(0, y), Math.max(0, rect.y - 150));
				await page.waitForTimeout(100);
				const shown = (await page.locator("[data-stage]").boundingBox())!;
				const png = await page.screenshot();
				if (shotsDir) {
					fs.mkdirSync(shotsDir, { recursive: true });
					await page.screenshot({ path: path.join(shotsDir, `ring-${name}-${scheme}-${width}.png`), clip: { x: Math.max(0, shown.x - 40), y: Math.max(0, shown.y - 60), width: Math.min(width - Math.max(0, shown.x - 40), shown.width + 80), height: 160 } });
				}
				// The ring is drawn 3 px outside the 3 px border: the middle of it is 4.5 px outside the screen's edge.
				const midX = shown.x + shown.width / 2;
				const midY = shown.y + shown.height / 2;
				const out = 4.5;
				const sides: [string, [number, number]][] = [
					["top", [midX, shown.y - out]],
					["bottom", [midX, shown.y + shown.height + out]],
					["left", [shown.x - out, Math.min(midY, 900)]],
					["right", [shown.x + shown.width + out, Math.min(midY, 900)]],
				];
				const found = await pixels(page, png, sides.map(([, [x, y]]) => [Math.round(x), Math.round(y)]));
				sides.forEach(([side], at) => {
					const got = found[at]!;
					const near = got.every((value, channel) => Math.abs(value - colour[channel]!) <= 6);
					check(`${name} ${scheme} ${width}: the focus ring shows on the ${side}`, near, `pixel ${got.join(",")} against ${colour.join(",")}`);
				});
				await context.close();
			}
			const a = boxes.reactos!;
			const b = boxes.dos!;
			const same = ["x", "y", "width", "height"].every((k) => Math.abs((a as any)[k] - (b as any)[k]) < 0.5);
			check(`${scheme} ${width}: the ReactOS | DOS switch has the same box on both pages`, same, `reactos ${JSON.stringify(a)}, dos ${JSON.stringify(b)}`);
		}
	}
} finally {
	await browser.close();
	if (served.server) served.server.close();
}
console.log(failures === 0 ? "all checks passed" : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
