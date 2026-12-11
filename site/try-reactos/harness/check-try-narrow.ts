// The ReactOS try-me page at narrow widths (320, 360, 390 and 768 px) in both themes: in the "not available" cover, the cover with a long reason and its details open, and
// the running screen, nothing is clipped or squeezed. The failed-start card sits inside the screen (the screen grows past 4:3 when the card needs it), no card content runs
// past the card, the heading and the ReactOS | DOS switch do not overlap or wrap the title, and the page does not scroll sideways. At 1280 px the screen stays 4:3.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// usage: bun check-try-narrow.ts [--shots DIR]      BASE=http://127.0.0.1:PORT uses a server that is already running; without it the repo's static
// server (scripts/pointer/serve.mjs) is started in this process. The page's data is not needed: the manifest is blocked, so the cover is the "not available" one. Exits 1 on any miss.
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";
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
const LONG = "The disk did not finish downloading. Check your connection, then try again, and if it keeps happening wait a few minutes before the next try.";

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium", headless: true, args: ["--no-first-run"] });
try {
	for (const scheme of ["light", "dark"] as const) {
		for (const width of [320, 360, 390, 768, 1280]) {
			const context = await browser.newContext({ viewport: { width, height: 800 }, colorScheme: scheme, serviceWorkers: "block" });
			await context.route("**/web-manifest.json", (route) => route.fulfill({ status: 404, body: "" }));
			const page = await context.newPage();
			await page.goto(base + "/try-reactos/", { waitUntil: "load" });
			await page.click("[data-start-cover]");
			await page.waitForFunction("document.querySelector('[data-stage]').dataset.power === 'error'", null, { timeout: 10000 });
			await page.waitForTimeout(300);
			const tag = `${scheme} ${width}`;

			const geometry = () =>
				page.evaluate(() => {
					const box = (el: Element) => {
						const r = el.getBoundingClientRect();
						return { x: r.x, y: r.y + scrollY, w: r.width, h: r.height };
					};
					const stage = document.querySelector("[data-stage]")!;
					const card = document.querySelector<HTMLElement>(".qp-card:not([hidden])");
					const h1 = document.querySelector("h1")!;
					const sw = document.querySelector(".try-switch")!;
					const lineHeight = parseFloat(getComputedStyle(h1).lineHeight) || parseFloat(getComputedStyle(h1).fontSize) * 1.25;
					const inner = card ? [...card.querySelectorAll("p, a, button")].filter((el) => (el as HTMLElement).offsetParent !== null).map((el) => box(el)) : [];
					return {
						stage: box(stage),
						card: card ? box(card) : null,
						cardOverflow: card ? card.scrollWidth - card.clientWidth : 0,
						inner,
						h1: box(h1),
						h1Lines: (h1.querySelector("*") ? 1 : Math.round(h1.getBoundingClientRect().height / lineHeight)),
						sw: box(sw),
						sideways: document.documentElement.scrollWidth - document.documentElement.clientWidth,
					};
				});
			const inside = (inner: { x: number; y: number; w: number; h: number }, outer: { x: number; y: number; w: number; h: number }) =>
				inner.x >= outer.x - 0.5 && inner.y >= outer.y - 0.5 && inner.x + inner.w <= outer.x + outer.w + 0.5 && inner.y + inner.h <= outer.y + outer.h + 0.5;

			const verify = (state: string, g: Awaited<ReturnType<typeof geometry>>) => {
				const where = `${tag} ${state}`;
				check(`${where}: the card is inside the screen`, g.card !== null && inside(g.card, g.stage), `card ${JSON.stringify(g.card)} stage ${JSON.stringify(g.stage)}`);
				check(`${where}: everything in the card is inside it`, !!g.card && g.inner.every((b) => inside(b, g.card!)) && g.cardOverflow <= 0);
				check(`${where}: the screen is at least 4:3`, g.stage.h >= g.stage.w * 0.75 - 1, `${g.stage.w} x ${g.stage.h}`);
				check(`${where}: the page does not scroll sideways`, g.sideways <= 0);
			};
			const g0 = await geometry();
			verify("not available", g0);
			if (width >= 768) check(`${tag}: the screen is exactly 4:3 where the screen has room`, Math.abs(g0.stage.h - g0.stage.w * 0.75) < 1.5, `${g0.stage.w} x ${g0.stage.h}`);
			check(`${tag}: the title is one line`, g0.h1Lines === 1, `${g0.h1Lines} lines`);
			const apart = g0.h1.x + g0.h1.w <= g0.sw.x + 0.5 || g0.sw.y >= g0.h1.y + g0.h1.h - 0.5 || g0.h1.y >= g0.sw.y + g0.sw.h - 0.5;
			check(`${tag}: the title and the switch do not overlap`, apart);
			check(`${tag}: the switch is inside the window`, g0.sw.x >= 0 && g0.sw.x + g0.sw.w <= width);
			if (shotsDir) {
				fs.mkdirSync(shotsDir, { recursive: true });
				await page.screenshot({ path: path.join(shotsDir, `narrow-not-available-${scheme}-${width}.png`), fullPage: width < 500 });
			}

			// A long reason, then the details button: the card grows with the words and the screen with the card.
			await page.evaluate((text) => {
				document.querySelector("[data-cover-reason]")!.textContent = text;
			}, LONG);
			await page.click("[data-show-details]");
			await page.waitForTimeout(200);
			const g1 = await geometry();
			verify("long reason, details open", g1);
			if (shotsDir) await page.screenshot({ path: path.join(shotsDir, `narrow-details-${scheme}-${width}.png`), fullPage: width < 500 });

			// Running: the cover is gone and the screen is plain 4:3 again.
			await page.evaluate(() => {
				const stage = document.querySelector("[data-stage]") as HTMLElement;
				stage.setAttribute("data-live", "");
				stage.dataset.power = "on";
			});
			const g2 = await geometry();
			check(`${tag} started: the screen is exactly 4:3`, Math.abs(g2.stage.h - g2.stage.w * 0.75) < 1.5, `${g2.stage.w} x ${g2.stage.h}`);
			if (shotsDir) await page.screenshot({ path: path.join(shotsDir, `narrow-started-${scheme}-${width}.png`) });
			await context.close();
		}
	}
} finally {
	await browser.close();
	if (served.server) served.server.close();
}
console.log(failures === 0 ? "all checks passed" : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
