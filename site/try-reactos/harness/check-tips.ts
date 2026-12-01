// Checks the tips, the Help tab and the folded text on both try pages (SITE-135) in headless Chromium: the card is hidden until the PC runs,
// shows one tip at a time in the plan's order, Next tip walks and wraps, Hide tips is remembered in quill-try-tips across a reload, Show the
// tips again in Settings brings it back, the card is a complementary region named Tip, Privacy is open on the first visit only, and the
// switch between the pages names the page it is on.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Needs the server (bun serve.ts) running, the staged ReactOS desktop (tools/stage-web.py) and the DOS bundle (scripts/build-try.sh).
// usage: BASE=http://127.0.0.1:8086 node --max-old-space-size=512 check-tips.ts [--pages reactos,dos]

import { chromium } from "playwright-core";
import type { Page } from "playwright-core";
import { BASE, CHROMIUM } from "./lib.ts";

const args = process.argv.slice(2);
const at = args.indexOf("--pages");
const wanted = (at >= 0 ? args[at + 1] : "reactos,dos").split(",");

const failures: string[] = [];
const expect = (ok: boolean, message: string): void => {
	console.log((ok ? "ok   " : "FAIL ") + message);
	if (!ok) failures.push(message);
};

interface Case {
	name: string;
	path: string;
	// The tips in order; `after` is how many of them show before the visitor has selected the screen.
	tips: RegExp[];
	shownFirst: number;
	// The folds, in order, and the switch's two links.
	folds: string[];
	current: string;
}

const cases: Case[] = [
	{
		name: "reactos",
		path: "/try-reactos/",
		tips: [/^Select the screen to type\. Esc gives your mouse back\.$/, /^Copy in the PC with Ctrl\+C and paste on your computer\./, /^The Sound button has the volume/, /^Restart under Power puts the saved desktop back\./, /^The Windows 3\.x, slow icon runs inside WineVDM/],
		shownFirst: 4,
		folds: ["Privacy", "Copy and paste", "Sound and the microphone", "The PC's own controls", "The screen and the mouse"],
		current: "ReactOS",
	},
	{
		name: "dos",
		path: "/try/",
		tips: [/^Select the screen to type\. F10 opens the menus\.$/, /^The wheel over the screen scrolls the document, not the page\.$/, /^Display changes between 256 colours, 16 colours and text\./],
		shownFirst: 3,
		folds: ["Privacy", "Mouse and touch", "Keys", "The displays", "What is running"],
		current: "DOS",
	},
];

const tipCount = (page: Page) => page.locator("[data-tip-count]").textContent();
const tipText = (page: Page) => page.locator("[data-tip-text]").textContent();
const cardShown = (page: Page) => page.locator(".qp-tip").isVisible();

// A real click at the control's own pixel: the control is scrolled to the middle of the window first, and what is at that point must be the control (Playwright's own scrolling
// puts the screen's canvas over it on the ReactOS page, which a visitor scrolling does not).
async function press(page: Page, selector: string, label: string): Promise<void> {
	// Esc gives the mouse back from a locked pointer (the first tip says so); the page's own Esc handling is the browser's, so this does what it does.
	await page.evaluate(() => document.exitPointerLock && document.exitPointerLock());
	await page.waitForFunction(() => !document.pointerLockElement);
	const control = page.locator(selector).first();
	await control.evaluate((el) => el.scrollIntoView({ block: "center" }));
	await page.waitForTimeout(600);
	const hit = await control.evaluate((el) => {
		const box = el.getBoundingClientRect();
		const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
		return top === el || el.contains(top);
	});
	expect(hit, `${label} is the element at its own pixel`);
	await control.click({ force: true });
}

async function begin(page: Page, url: string): Promise<void> {
	await page.goto(url);
	await page.locator("[data-start]").first().click();
	// The card shows when the PC runs (and never before).
	await page.waitForSelector(".qp-tip:not([hidden])", { timeout: 300000, state: "attached" });
}

const browser = await chromium.launch({ executablePath: CHROMIUM, headless: true, args: ["--no-first-run"] });
try {
	for (const c of cases.filter((x) => wanted.includes(x.name))) {
		console.log("== " + c.name);
		const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, serviceWorkers: "block" });
		const page = await context.newPage();
		const url = BASE + c.path;
		await page.goto(url);
		expect(!(await cardShown(page)), `${c.name}: no tip before Start`);
		const folds = await page.locator(".about summary, .try-about summary").allTextContents();
		expect(JSON.stringify(folds) === JSON.stringify(c.folds), `${c.name}: the folds are ${folds.join(" | ")}`);
		expect((await page.locator(".about details[open] > summary, .try-about details[open] > summary").allTextContents()).join() === "Privacy", `${c.name}: Privacy is open on the first visit`);
		const switchLinks = await page.locator(".try-switch a").evaluateAll((links) => links.map((a) => [a.textContent, a.getAttribute("aria-current")]));
		expect(JSON.stringify(switchLinks) === JSON.stringify([["ReactOS", c.current === "ReactOS" ? "page" : null], ["DOS", c.current === "DOS" ? "page" : null]]), `${c.name}: the switch is ${JSON.stringify(switchLinks)}`);
		// Open Help and look at its text before the PC runs.
		await page.locator("[data-help]").click();
		expect(/Esc/.test((await page.locator("#panel-help").textContent()) ?? "") && (await page.locator("#panel-help dt").count()) >= 4, `${c.name}: the Help tab has the keys`);
		await page.keyboard.press("Escape");

		await begin(page, url);
		expect(await cardShown(page), `${c.name}: the tip shows once the PC runs`);
		const role = await page.getByRole("complementary", { name: "Tip" }).count();
		expect(role === 1, `${c.name}: the card is one complementary region named Tip`);
		expect((await page.locator(".qp-tip [aria-live]").count()) === 0, `${c.name}: the card is not a live region`);
		expect(c.tips[0].test((await tipText(page)) ?? ""), `${c.name}: first tip is "${await tipText(page)}"`);
		expect((await tipCount(page)) === `Tip 1 of ${c.shownFirst}`, `${c.name}: count says "${await tipCount(page)}"`);

		// Walk: each Next tip gives the next in order; the whole list shows after the visitor selects the screen (ReactOS), and it wraps.
		await page.locator("[data-stage]").click({ position: { x: 40, y: 40 } });
		const total = c.tips.length;
		const seen: string[] = [];
		for (let i = 0; i < total; i++) {
			seen.push((await tipText(page)) ?? "");
			await press(page, "[data-tip-next]", "Next tip");
		}
		expect(seen.every((t, i) => c.tips[i].test(t)), `${c.name}: Next tip walks the tips in order: ${JSON.stringify(seen)}`);
		expect(c.tips[0].test((await tipText(page)) ?? ""), `${c.name}: Next tip wraps to the first`);
		expect((await tipCount(page)) === `Tip 1 of ${total}`, `${c.name}: count after the click says "${await tipCount(page)}"`);

		// Hide tips: gone, remembered, and still gone after a reload and a restart.
		await press(page, "[data-tip-hide]", "Hide tips");
		expect(!(await cardShown(page)), `${c.name}: Hide tips hides the card`);
		expect((await page.evaluate(() => localStorage.getItem("quill-try-tips"))) === "hidden", `${c.name}: quill-try-tips is "hidden"`);
		await page.reload();
		await page.locator("[data-start]").first().click();
		await page.waitForSelector(c.name === "reactos" ? "[data-power-menu]:not([hidden])" : "[data-power-menu]:not([hidden])", { timeout: 300000 });
		await page.waitForTimeout(1500);
		expect(!(await cardShown(page)), `${c.name}: the card stays hidden after a reload`);
		expect((await page.locator(".about details[open], .try-about details[open]").count()) === 0, `${c.name}: Privacy is closed on the next visit`);

		// Show the tips again, in Settings.
		await page.locator("[data-settings]").click();
		await page.locator("[data-tips-show]").click();
		await page.keyboard.press("Escape");
		expect(await cardShown(page), `${c.name}: Show the tips again brings the card back`);
		expect((await page.evaluate(() => localStorage.getItem("quill-try-tips"))) === null, `${c.name}: quill-try-tips is cleared`);
		await context.close();
	}
} finally {
	await browser.close();
}
if (failures.length > 0) {
	console.error(`${failures.length} failed`);
	process.exit(1);
}
console.log("all tips checks passed");
