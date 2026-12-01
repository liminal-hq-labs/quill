// The player shell in headless Chromium and Firefox, on the fixture (scripts/player/fixture.html), at desktop and phone width.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// Usage: env -u WAYLAND_DISPLAY DISPLAY=:99 node player-shell.ts [--browser chromium|firefox] [--shots DIR]
// BASE=http://127.0.0.1:PORT uses a server that is already running (scripts/pointer/serve.mjs); without it the script starts one in this
// process on a free port. The fixture is not under site/, so it is served by a route at /__player-fixture.html with its relative links
// pointed at the site root. Chromium is /usr/bin/chromium (CHROMIUM overrides); Firefox is Playwright's build.
//
// Checked at 1280 by 900 and 390 by 844: no horizontal scroll in any state; one roving tab stop and the arrow, Home and End keys; each
// panel opens by keyboard, takes focus, closes on Esc with focus back, closes on an outside click, one open at a time, and stays on screen;
// empty groups are not drawn (the DOS page has no Sound, Clipboard or CD); the drawer's tabs, focus trap, Esc and focus return; the tips'
// order, Next, the one waiting for a click, Hide, and that Hide survives a reload; touch targets of 44 by 44 on the phone; reduced motion.
// With --shots DIR it also writes a frame of each state in both themes. Exits 1 on any miss.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, firefox } from "playwright-core";
import type { Browser, BrowserContext, Page } from "playwright-core";
// @ts-ignore: plain JavaScript module shared with the pointer's tests
import { startServer } from "../../../scripts/pointer/serve.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const opt = (name: string, fallback: string) => (args.includes("--" + name) ? args[args.indexOf("--" + name) + 1] : fallback);
const only = opt("browser", "");
const shotsDir = opt("shots", "");
const fixtureFile = path.resolve(here, "..", "..", "..", "scripts", "player", "fixture.html");
const VIEWPORTS = [
	{ name: "desktop", width: 1280, height: 900 },
	{ name: "phone", width: 390, height: 844 },
];

let failures = 0;
function check(label: string, pass: boolean, detail = "") {
	if (!pass) failures += 1;
	console.log(`${pass ? "ok  " : "FAIL"} ${label}${detail ? " (" + detail + ")" : ""}`);
}

async function open(context: BrowserContext, base: string, query: string): Promise<Page> {
	const page = await context.newPage();
	await page.route("**/__player-fixture.html*", (route) => {
		const html = fs.readFileSync(fixtureFile, "utf8").replaceAll("../../site/", "/");
		return route.fulfill({ status: 200, contentType: "text/html; charset=utf-8", body: html });
	});
	await page.goto(`${base}/__player-fixture.html?${query}`);
	await page.waitForSelector("html[data-ready]");
	return page;
}

const active = (page: Page) => page.evaluate(() => (document.activeElement ? document.activeElement.id || document.activeElement.tagName : ""));
const noSideScroll = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);
const insideViewport = (page: Page, selector: string) =>
	page.evaluate((sel) => {
		const rect = document.querySelector(sel)!.getBoundingClientRect();
		return rect.left >= -0.5 && rect.right <= window.innerWidth + 0.5 && rect.top >= -0.5 && rect.bottom <= window.innerHeight + 0.5;
	}, selector);
const visibleGroups = (page: Page) => page.evaluate(() => [...document.querySelectorAll(".qp-group")].filter((g) => getComputedStyle(g).display !== "none").map((g) => (g as HTMLElement).dataset.group));
const stops = (page: Page) => page.evaluate(() => [...document.querySelectorAll(".qp-bar button")].filter((b) => !b.closest('[role="dialog"]') && b.getAttribute("tabindex") === "0").map((b) => b.id));

async function runViewport(browserName: string, browser: Browser, viewport: (typeof VIEWPORTS)[number], base: string) {
	const tag = `${browserName} ${viewport.name}`;
	const phone = viewport.width < 640;
	const context = await browser.newContext({ viewport: { width: viewport.width, height: viewport.height }, hasTouch: phone, isMobile: phone && browserName === "chromium" });
	let page = await open(context, base, "state=idle");

	// Idle: only Start, Help (wide only) and Settings are drawn; the cover has its Start.
	check(`${tag}: idle draws only the power and more groups`, JSON.stringify(await visibleGroups(page)) === JSON.stringify(["power", "more"]), JSON.stringify(await visibleGroups(page)));
	check(`${tag}: idle has no horizontal scroll`, await noSideScroll(page));
	check(`${tag}: idle cover shows its Start`, await page.locator('[data-cover-state="idle"] [data-start-cover]').isVisible());

	// Roving tab stop.
	await page.focus("#theme");
	await page.keyboard.press("Tab");
	check(`${tag}: Tab from the header lands on the toolbar's one stop`, (await active(page)) === "start", await active(page));
	check(`${tag}: exactly one tab stop in the toolbar`, (await stops(page)).length === 1, (await stops(page)).join());
	await page.keyboard.press("Tab");
	check(`${tag}: a second Tab leaves the toolbar for the screen`, (await active(page)) === "stage", await active(page));
	await page.keyboard.press("Shift+Tab");
	await page.keyboard.press("End");
	check(`${tag}: End goes to the last control`, (await active(page)) === "settings", await active(page));
	await page.keyboard.press("ArrowRight");
	check(`${tag}: ArrowRight wraps to the first`, (await active(page)) === "start", await active(page));
	await page.keyboard.press("ArrowLeft");
	check(`${tag}: ArrowLeft wraps to the last`, (await active(page)) === "settings", await active(page));
	await page.keyboard.press("Home");
	check(`${tag}: Home goes to the first`, (await active(page)) === "start", await active(page));
	await page.keyboard.press("Shift+Tab");
	await page.keyboard.press("Tab");
	check(`${tag}: the stop is remembered`, (await active(page)) === "start", await active(page));

	// Start from the keyboard, then running.
	await page.focus("#start");
	await page.keyboard.press("Enter");
	await page.waitForFunction(() => document.getElementById("player")!.dataset.power === "running");
	const running = ["power", "sound", "clipboard", "disc", "view", "more"];
	check(`${tag}: running draws every group in order`, JSON.stringify(await visibleGroups(page)) === JSON.stringify(running), JSON.stringify(await visibleGroups(page)));
	check(`${tag}: running has no horizontal scroll`, await noSideScroll(page));
	check(`${tag}: the cover is gone while running`, !(await page.locator("[data-cover]").isVisible()));

	// Panels.
	for (const [button, panel] of [["power", "p-power"], ["sound", "p-sound"], ["clip", "p-clip"], ["disc", "p-disc"]] as const) {
		await page.focus("#" + button);
		await page.keyboard.press("Enter");
		const open = await page.getAttribute("#" + button, "aria-expanded");
		const inside = await page.evaluate((id) => !!document.activeElement && document.getElementById(id)!.contains(document.activeElement), panel);
		check(`${tag}: ${button} opens by keyboard with focus inside`, open === "true" && inside, `${open} ${inside}`);
		check(`${tag}: ${button} panel stays on screen`, await insideViewport(page, "#" + panel));
		check(`${tag}: ${button} open has no horizontal scroll`, await noSideScroll(page));
		await page.keyboard.press("Escape");
		check(`${tag}: ${button} closes on Esc, focus back`, (await page.getAttribute("#" + button, "aria-expanded")) === "false" && (await active(page)) === button, await active(page));
	}
	await page.focus("#clip");
	await page.keyboard.press("Enter");
	check(`${tag}: the amber call to action takes focus first`, (await active(page)) === "m-copy", await active(page));
	await page.locator("#sound").click();
	check(`${tag}: one panel at a time`, (await page.locator(".qp-pop:visible").count()) === 1 && (await page.getAttribute("#clip", "aria-expanded")) === "false");
	await page.locator("#stage").click({ position: { x: 20, y: 20 } });
	check(`${tag}: a click outside closes the panel`, (await page.locator(".qp-pop:visible").count()) === 0);
	await page.focus("#sound");
	await page.keyboard.press("Enter");
	await page.keyboard.press("Tab");
	await page.keyboard.press("Tab");
	check(`${tag}: Tab walks the panel's controls`, (await active(page)) === "s-mic", await active(page));
	await page.keyboard.press("Escape");

	// The Keys toggle (phone only), the Full screen button and its target sizes.
	if (phone) {
		const small = await page.evaluate(() => [...document.querySelectorAll(".qp-bar > .qp-group:not([hidden]) > button")].filter((b) => (b as HTMLElement).offsetParent).map((b) => ({ id: b.id, rect: b.getBoundingClientRect() })).filter((b) => b.rect.width < 44 || b.rect.height < 44).map((b) => b.id));
		check(`${tag}: every toolbar button is at least 44 by 44`, small.length === 0, small.join());
		check(`${tag}: the toolbar sits under the screen`, await page.evaluate(() => document.querySelector(".qp-bar")!.getBoundingClientRect().top >= document.querySelector(".qp-stage")!.getBoundingClientRect().bottom - 1));
		check(`${tag}: the screen starts in the first 420 pixels`, await page.evaluate(() => document.querySelector(".qp-stage")!.getBoundingClientRect().top < 420));
	}

	// The drawer.
	await page.focus("#settings");
	await page.keyboard.press("Enter");
	check(`${tag}: Settings opens the modal drawer`, await page.evaluate(() => (document.getElementById("drawer") as HTMLDialogElement).open));
	check(`${tag}: drawer shows the Settings tab`, (await page.textContent("#drawer-title")) === "Settings" && (await page.getAttribute("#tab-settings", "aria-selected")) === "true");
	check(`${tag}: drawer stays on screen`, await insideViewport(page, "#drawer"));
	await page.keyboard.press("ArrowRight");
	check(`${tag}: ArrowRight selects the Help tab`, (await page.textContent("#drawer-title")) === "Help" && (await page.isVisible("#panel-help")) && !(await page.isVisible("#panel-settings")));
	await page.keyboard.press("ArrowLeft");
	let trapped = true;
	for (let i = 0; i < 14; i++) {
		await page.keyboard.press("Tab");
		trapped = trapped && (await page.evaluate(() => document.getElementById("drawer")!.contains(document.activeElement)));
	}
	for (let i = 0; i < 14; i++) {
		await page.keyboard.press("Shift+Tab");
		trapped = trapped && (await page.evaluate(() => document.getElementById("drawer")!.contains(document.activeElement)));
	}
	check(`${tag}: Tab and Shift+Tab stay inside the drawer`, trapped);
	await page.keyboard.press("Escape");
	check(`${tag}: Esc closes the drawer, focus back on Settings`, !(await page.evaluate(() => (document.getElementById("drawer") as HTMLDialogElement).open)) && (await active(page)) === "settings", await active(page));
	await page.locator("#settings").click();
	await page.mouse.click(viewport.width > 640 ? 100 : 195, 20);
	check(`${tag}: a click on the backdrop closes the drawer`, !(await page.evaluate(() => (document.getElementById("drawer") as HTMLDialogElement).open)));
	check(`${tag}: drawer open and closed leave no horizontal scroll`, await noSideScroll(page));

	// Tips: order, the one that waits, Hide, reload (a fresh page, so no click on the screen has happened yet).
	await page.close();
	page = await open(context, base, "state=running");
	const tip = () => page.evaluate(() => ({ shown: !document.getElementById("tip")!.hidden, text: document.querySelector("[data-tip-text]")!.textContent, count: document.querySelector("[data-tip-count]")!.textContent }));
	let state = await tip();
	check(`${tag}: the first tip is shown once running`, state.shown && /^Select the screen to type\./.test(state.text || "") && state.count === "Tip 1 of 4", JSON.stringify(state));
	await page.locator("[data-tip-next]").click();
	state = await tip();
	check(`${tag}: Next tip moves in the fixed order, skipping the one that waits`, /Sound button/.test(state.text || "") && state.count === "Tip 2 of 4", JSON.stringify(state));
	await page.locator("#stage").click({ position: { x: 20, y: 20 } });
	state = await tip();
	check(`${tag}: the tip that waited for a click joins the list`, state.count === "Tip 3 of 5", JSON.stringify(state));
	await page.locator("[data-tip-hide]").click();
	check(`${tag}: Hide tips hides the card and says where to bring them back`, !(await tip()).shown && /Settings can show them again/.test((await page.textContent("#status")) || ""));
	await page.reload();
	await page.waitForSelector("html[data-ready]");
	await page.evaluate(() => (window as any).fixture.setState("running"));
	check(`${tag}: hidden tips stay hidden after a reload`, !(await tip()).shown);
	await page.evaluate(() => (window as any).fixture.setState("running"));
	await page.locator("#settings").click();
	await page.locator("#tips-reset").click();
	await page.keyboard.press("Escape");
	check(`${tag}: Show the tips again brings the card back`, (await tip()).shown);

	// The cover's states and the starting bar.
	for (const power of ["loading", "shutdown", "error", "idle"]) {
		await page.evaluate((value) => (window as any).fixture.setState(value), power);
		check(`${tag}: ${power} shows its cover`, await page.locator(`[data-cover-state="${power}"]`).isVisible());
		check(`${tag}: ${power} has no horizontal scroll`, await noSideScroll(page));
	}

	// The DOS page: no Sound, Clipboard or CD; Display and Keys instead.
	await page.goto(`${base}/__player-fixture.html?page=dos&state=running`);
	await page.waitForSelector("html[data-ready]");
	const dosButtons = await page.evaluate(() => [...document.querySelectorAll(".qp-bar > .qp-group:not([hidden]) > button")].filter((b) => (b as HTMLElement).offsetParent).map((b) => b.id));
	check(`${tag}: the DOS page draws Power, Display, Full screen and the end buttons only`, !["sound", "clip", "disc"].some((id) => dosButtons.includes(id)) && ["power", "display", "full", "settings"].every((id) => dosButtons.includes(id)), dosButtons.join());
	check(`${tag}: the DOS page's empty groups are not drawn`, !(await visibleGroups(page)).some((g) => ["sound", "clipboard", "disc"].includes(g as string)), JSON.stringify(await visibleGroups(page)));
	if (phone) check(`${tag}: the keys row shows on a phone`, await page.locator("#keybar").isVisible());
	await page.focus("#display");
	await page.keyboard.press("Enter");
	check(`${tag}: Display opens with the first radio focused`, (await page.evaluate(() => (document.activeElement as HTMLInputElement).name)) === "mode");
	check(`${tag}: DOS has no horizontal scroll`, await noSideScroll(page));
	await context.close();

	// Reduced motion: no transitions, no moving stripe.
	const quiet = await browser.newContext({ viewport: { width: viewport.width, height: viewport.height }, reducedMotion: "reduce" });
	const calm = await open(quiet, base, "state=loading");
	const motion = await calm.evaluate(() => {
		const input = document.getElementById("s-on") as HTMLElement;
		const bar = document.querySelector(".qp-meter") as HTMLElement;
		bar.setAttribute("data-indeterminate", "");
		const span = bar.firstElementChild as HTMLElement;
		return { transition: getComputedStyle(input, "::before").transitionDuration, animation: getComputedStyle(span).animationName };
	});
	check(`${tag}: reduced motion has no switch transition`, motion.transition.split(", ").every((value) => parseFloat(value) <= 0.001), motion.transition);
	check(`${tag}: reduced motion stops the indeterminate stripe`, motion.animation === "none", motion.animation);
	await quiet.close();

	// And with motion allowed, the same stripe moves (so the check above can fail).
	const lively = await browser.newContext({ viewport: { width: viewport.width, height: viewport.height }, reducedMotion: "no-preference" });
	const busy = await open(lively, base, "state=loading");
	const moving = await busy.evaluate(() => {
		const bar = document.querySelector(".qp-meter") as HTMLElement;
		bar.setAttribute("data-indeterminate", "");
		return getComputedStyle(bar.firstElementChild as HTMLElement).animationName;
	});
	check(`${tag}: with motion allowed the stripe moves`, moving !== "none", moving);
	await lively.close();
}

async function frames(browserName: string, browser: Browser, base: string) {
	if (!shotsDir) return;
	fs.mkdirSync(shotsDir, { recursive: true });
	for (const viewport of VIEWPORTS) {
		for (const theme of ["light", "dark"]) {
			const context = await browser.newContext({ viewport: { width: viewport.width, height: viewport.height }, colorScheme: theme as "light" | "dark", hasTouch: viewport.width < 640, reducedMotion: "reduce" });
			const prefix = path.join(shotsDir, `${browserName}-${viewport.name}-${theme}`);
			const shot = async (page: Page, name: string) => page.screenshot({ path: `${prefix}-${name}.png`, fullPage: true });
			const page = await open(context, base, `theme=${theme}&state=idle`);
			await shot(page, "idle");
			await page.evaluate(() => (window as any).fixture.setState("loading"));
			await shot(page, "loading");
			await page.evaluate(() => (window as any).fixture.setState("running"));
			await page.evaluate(() => (document.getElementById("s-mic") as HTMLInputElement).click());
			await shot(page, "running");
			for (const [button, name] of [["power", "power"], ["sound", "sound"], ["clip", "clipboard"], ["disc", "cd"]]) {
				await page.locator("#" + button).click();
				await shot(page, "panel-" + name);
				await page.keyboard.press("Escape");
			}
			await page.locator("#settings").click();
			await shot(page, "drawer-settings");
			await page.locator("#tab-help").click();
			await shot(page, "drawer-help");
			await page.keyboard.press("Escape");
			await page.evaluate(() => (window as any).fixture.setState("shutdown"));
			await shot(page, "shutdown");
			await page.evaluate(() => (window as any).fixture.setState("error"));
			await shot(page, "error");
			await page.goto(`${base}/__player-fixture.html?page=dos&state=running&theme=${theme}`);
			await page.waitForSelector("html[data-ready]");
			await shot(page, "dos-running");
			await page.locator("#display").click();
			await shot(page, "dos-display");
			await context.close();
		}
	}
}

const own = await startServer({ port: 0 });
const base = process.env.BASE || own.base;
for (const name of ["chromium", "firefox"]) {
	if (only && only !== name) continue;
	const browser = name === "chromium" ? await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM || "/usr/bin/chromium" }) : await firefox.launch({ headless: true });
	try {
		for (const viewport of VIEWPORTS) await runViewport(name, browser, viewport, base);
		await frames(name, browser, base);
	} finally {
		await browser.close();
	}
}
own.server.close();
console.log(failures ? `${failures} check(s) failed` : "player-shell: ok");
process.exit(failures ? 1 : 0);
