// The accessibility pass over both try pages: axe-core in every state the harness reaches, and a keyboard-only walk (WP-SITE-UI-8).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// axe-core runs in the page (WCAG 2.0 and 2.1 A and AA, plus its best-practice rules) in these states, light and dark, at desktop (1280 by 900) and phone
// (390 by 844, touch) widths: the cover before Start, every toolbar panel open, the Settings and Help drawer on each tab, the debug view (?debug=1), and the
// PC running with each of its panels open. The keyboard walk (desktop, light) uses the keyboard only: it tabs through the page and writes down each stop,
// opens and closes each panel and the drawer with Enter and Esc and checks where the focus goes, starts the PC with Enter, finds that the screen takes Tab (the
// PC's), leaves it and comes back with Shift+Esc, and presses Full screen. Needs the server (bun serve.ts), the staged ReactOS
// desktop (tools/stage-web.py) and the DOS bundle (scripts/build-try.sh).
//
// usage: BASE=http://127.0.0.1:8086 [BROWSER=firefox] node --max-old-space-size=512 a11y.ts OUTDIR [--pages reactos,dos] [--quick]
// `--quick` runs the desktop light case only. It writes OUTDIR/a11y-<browser>.json and exits 1 on any axe violation or failed walk step.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { chromium, firefox } from "playwright-core";
import type { Page } from "playwright-core";
import { BASE, CHROMIUM } from "./lib.ts";

const args = process.argv.slice(2);
const outDir = args[0];
if (!outDir) throw new Error("usage: a11y.ts OUTDIR [--pages reactos,dos] [--quick]");
fs.mkdirSync(outDir, { recursive: true });
const pagesArg = args.indexOf("--pages");
const wanted = (pagesArg >= 0 ? args[pagesArg + 1] : "reactos,dos").split(",");
const quick = args.includes("--quick");
const browserName = process.env.BROWSER === "firefox" ? "firefox" : "chromium";
const axePath = createRequire(import.meta.url).resolve("axe-core/axe.min.js");

const failures: string[] = [];
const expect = (ok: boolean, message: string): void => {
	console.log((ok ? "ok   " : "FAIL ") + message);
	if (!ok) failures.push(message);
};

const PAGES: Record<string, { path: string; query: string }> = {
	reactos: { path: "/try-reactos/", query: "" },
	dos: { path: "/try/", query: "" },
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

interface Violation {
	id: string;
	impact: string | null;
	help: string;
	nodes: string[];
}
const results: Record<string, Violation[]> = {};
const needsReview: Record<string, string[]> = {};
let axeRuns = 0;

// Runs axe on the page as it is now. The emulator's canvas and the js-dos stage's picture are not text, so what axe says about them is the page's labels, nothing more.
async function axe(page: Page, label: string): Promise<void> {
	await page.addScriptTag({ path: axePath }).catch(() => undefined);
	const run = await page.evaluate(async () => {
		const result = await (window as any).axe.run(document, {
			runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "best-practice"] },
			resultTypes: ["violations", "incomplete"],
		});
		const pick = (list: any[]) => list.map((v) => ({ id: v.id, impact: v.impact, help: v.help, nodes: v.nodes.map((n: any) => n.target.join(" ") + " :: " + (n.any[0]?.message || n.all[0]?.message || n.none[0]?.message || "")) }));
		return { violations: pick(result.violations), incomplete: pick(result.incomplete) };
	});
	axeRuns++;
	if (run.violations.length > 0) results[label] = run.violations;
	if (run.incomplete.length > 0) needsReview[label] = run.incomplete.map((v: Violation) => `${v.id} (${v.nodes.length})`);
	expect(run.violations.length === 0, `axe: ${label}` + (run.violations.length ? " -> " + run.violations.map((v: Violation) => `${v.id} [${v.nodes.slice(0, 2).join(" | ")}]`).join("; ") : ""));
}

// Every toolbar button that opens a panel, and the buttons that open the drawer.
async function panelButtons(page: Page): Promise<{ id: string; name: string }[]> {
	return page.evaluate(() =>
		Array.from(document.querySelectorAll('[role="toolbar"] button[aria-controls]'))
			.filter((b) => !(b as HTMLElement).hidden && !(b as HTMLButtonElement).disabled && (b as HTMLElement).offsetParent !== null)
			.map((b) => ({ id: b.getAttribute("aria-controls") as string, name: (b.getAttribute("aria-label") || b.textContent || "").trim().replace(/\s+/g, " ") })),
	);
}

async function panelStates(page: Page, label: string): Promise<void> {
	for (const { id, name } of await panelButtons(page)) {
		const button = page.locator(`[role="toolbar"] button[aria-controls="${id}"]`);
		await button.click();
		await sleep(250);
		await axe(page, `${label}, ${name} panel`);
		await page.keyboard.press("Escape");
		await sleep(150);
	}
}

async function drawerStates(page: Page, label: string, phone: boolean): Promise<void> {
	const opener = page.locator(phone ? "[data-drawer-open]:visible" : "[data-settings]").first();
	await opener.click();
	await sleep(300);
	const tabs = await page.locator("dialog.qp-drawer [role=tab]").all();
	for (const tab of tabs) {
		await tab.click();
		await sleep(200);
		await axe(page, `${label}, drawer ${(await tab.textContent())?.trim()}`);
	}
	await page.keyboard.press("Escape");
	await sleep(200);
}

async function startAndWait(page: Page): Promise<boolean> {
	await page.locator("[data-start]").first().click();
	try {
		await page.waitForSelector(".qp-tip:not([hidden])", { timeout: 240000, state: "attached" });
	} catch {
		return false;
	}
	await sleep(1500);
	return true;
}

async function launch() {
	return browserName === "firefox" ? firefox.launch({ headless: true }) : chromium.launch({ executablePath: CHROMIUM, headless: true, args: ["--no-first-run"] });
}

async function axeCase(name: string, size: "desktop" | "phone"): Promise<void> {
	const phone = size === "phone";
	const browser = await launch();
	try {
		const context = await browser.newContext(
			phone && browserName === "chromium"
				? { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, serviceWorkers: "block" }
				: { viewport: phone ? { width: 390, height: 844 } : { width: 1280, height: 900 }, serviceWorkers: "block" },
		);
		const page = await context.newPage();
		page.on("pageerror", (e) => failures.push(`page error on ${name}: ${e}`));
		const info = PAGES[name];
		for (const [stage, query] of [
			["idle", ""],
			["debug", "?debug=1"],
		] as const) {
			await page.goto(BASE + info.path + query);
			await sleep(800);
			for (const scheme of ["light", "dark"] as const) {
				await page.emulateMedia({ colorScheme: scheme, reducedMotion: "reduce" });
				await sleep(200);
				const label = `${name} ${size} ${scheme} ${stage}`;
				await axe(page, label);
				if (stage === "idle") {
					await panelStates(page, label);
					await drawerStates(page, label, phone);
				}
			}
		}
		// Running: start once on this page and run the panels and the drawer in both themes.
		await page.goto(BASE + info.path);
		await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
		const up = await startAndWait(page);
		expect(up, `${name} ${size}: the PC started`);
		if (up) {
			for (const scheme of ["light", "dark"] as const) {
				await page.emulateMedia({ colorScheme: scheme, reducedMotion: "reduce" });
				await sleep(300);
				const label = `${name} ${size} ${scheme} running`;
				await axe(page, label);
				await panelStates(page, label);
				await drawerStates(page, label, phone);
			}
		}
	} finally {
		await browser.close();
	}
}

// One step of the walk: the focused element, named the way a screen reader would name it (aria-label, then its text).
const focusInfo = (page: Page) =>
	page.evaluate(() => {
		const el = document.activeElement as HTMLElement | null;
		if (!el || el === document.body) return { desc: "body", inDialog: false, key: "body" };
		const name = (el.getAttribute("aria-label") || el.textContent || el.getAttribute("title") || "").trim().replace(/\s+/g, " ").slice(0, 40);
		const tag = el.tagName.toLowerCase() + (el.getAttribute("role") ? `[${el.getAttribute("role")}]` : "") + (el.getAttribute("type") ? `(${el.getAttribute("type")})` : "");
		const dialog = el.closest("dialog[open], [role=dialog]:not([hidden])");
		// A stop seen before is a stop the walk has come back to (the page wrapped round): the element itself carries the mark, so two buttons with one name are two stops.
		const key = el.hasAttribute("data-a11y-seen") ? "repeat|" + tag + "|" + name : tag + "|" + name + "|" + document.querySelectorAll("[data-a11y-seen]").length;
		el.setAttribute("data-a11y-seen", "");
		return { desc: `${tag} "${name}"` + (el.closest(".qp-bar") ? " (toolbar)" : "") + (dialog ? " (in a dialog)" : ""), inDialog: !!dialog, key };
	});

async function walk(name: string): Promise<Record<string, unknown>> {
	const report: Record<string, unknown> = {};
	const browser = await launch();
	try {
		const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, serviceWorkers: "block" });
		const page = await context.newPage();
		page.on("pageerror", (e) => failures.push(`page error on ${name} walk: ${e}`));
		await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
		await page.goto(BASE + PAGES[name].path);
		await sleep(800);

		// 1. Tab from the top to the end of the page, and count what takes the focus.
		const stops: string[] = [];
		const keys: string[] = [];
		let i0 = 0;
		for (let i = 0; i < 80; i++) {
			i0 = i;
			await page.keyboard.press("Tab");
			const f = await focusInfo(page);
			if (f.key === "body" || f.key.startsWith("repeat|")) break;
			stops.push(f.desc);
			keys.push(f.key);
		}
		report.idleTabStops = stops;
		await page.evaluate(() => document.querySelectorAll("[data-a11y-seen]").forEach((el) => el.removeAttribute("data-a11y-seen")));
		const toolbarStops = stops.filter((s) => s.includes("(toolbar)")).length;
		expect(toolbarStops === 1, `${name} walk: the toolbar is one tab stop (${toolbarStops})`);
		expect(i0 < 79, `${name} walk: Tab reaches the end of the page and wraps (no keyboard trap before Start; ${stops.length} stops)`);
		expect(stops.length > 4, `${name} walk: the page has ${stops.length} stops`);
		expect(!stops.some((s) => /canvas/.test(s)), `${name} walk: nothing inside the canvas takes the focus`);

		// 2. The toolbar by keyboard: Home reaches the first button, End the last; Enter opens a panel, focus moves into it, Esc closes it and the button has the focus again.
		await page.evaluate(() => (document.querySelector('[role="toolbar"] button[tabindex="0"]') as HTMLElement).focus());
		const panels = await panelButtons(page);
		for (const { id, name: label } of panels) {
			await page.evaluate((target: string) => (document.querySelector(`[role="toolbar"] button[aria-controls="${target}"]`) as HTMLElement).focus(), id);
			await page.keyboard.press("Enter");
			await sleep(300);
			const inside = await page.evaluate((target: string) => !!document.getElementById(target)?.contains(document.activeElement), id);
			expect(inside, `${name} walk: Enter on ${label} moves the focus into its panel`);
			await page.keyboard.press("Escape");
			await sleep(200);
			const back = await page.evaluate((target: string) => document.activeElement?.getAttribute("aria-controls") === target, id);
			expect(back, `${name} walk: Esc closes the ${label} panel and the focus is on its button`);
		}
		await page.keyboard.press("End");
		const last = await focusInfo(page);
		await page.keyboard.press("Home");
		const first = await focusInfo(page);
		expect(first.desc !== last.desc, `${name} walk: Home and End move along the toolbar (${first.desc} .. ${last.desc})`);

		// 3. The drawer: Settings by keyboard, Tab stays inside, Esc returns the focus to Settings.
		await page.evaluate(() => (document.querySelector("[data-settings]") as HTMLElement).focus());
		await page.keyboard.press("Enter");
		await sleep(400);
		const inDrawer = await focusInfo(page);
		expect(inDrawer.inDialog, `${name} walk: Settings moves the focus into the drawer (${inDrawer.desc})`);
		let escaped = false;
		for (let i = 0; i < 40; i++) {
			await page.keyboard.press("Tab");
			if (!(await focusInfo(page)).inDialog) escaped = true;
		}
		expect(!escaped, `${name} walk: Tab keeps to the open drawer`);
		await page.keyboard.press("Shift+Tab");
		expect((await focusInfo(page)).inDialog, `${name} walk: Shift+Tab keeps to the open drawer`);
		await page.keyboard.press("Escape");
		await sleep(300);
		expect(await page.evaluate(() => document.activeElement?.hasAttribute("data-settings") === true), `${name} walk: Esc closes the drawer and the focus is back on Settings`);

		// 4. Start with the keyboard, wait for the PC, and then try to leave the screen with the keyboard.
		await page.evaluate(() => (document.querySelector("[data-start]") as HTMLElement).focus());
		await page.keyboard.press("Enter");
		let up = true;
		try {
			await page.waitForSelector(".qp-tip:not([hidden])", { timeout: 240000, state: "attached" });
		} catch {
			up = false;
		}
		expect(up, `${name} walk: Enter on Start starts the PC`);
		if (up) {
			await sleep(1500);
			const after = await focusInfo(page);
			report.focusAfterStart = after.desc;
			const stage = await page.evaluate(() => {
				const s = document.querySelector("[data-stage]") as HTMLElement;
				return { tabindex: s.getAttribute("tabindex"), focused: document.activeElement === s || s.contains(document.activeElement) };
			});
			report.stage = stage;
			// Where does Tab from the toolbar go? Does the screen take a tab stop?
			await page.evaluate(() => (document.querySelector('[role="toolbar"] button[tabindex="0"]') as HTMLElement).focus());
			const order: string[] = [];
			let reachedScreen = false;
			for (let i = 0; i < 12; i++) {
				await page.keyboard.press("Tab");
				const f = await page.evaluate(() => {
					const el = document.activeElement as HTMLElement;
					return { screen: !!el?.closest("[data-stage]"), desc: el ? el.tagName.toLowerCase() + "." + (el.className || "").toString().slice(0, 30) : "" };
				});
				order.push(f.desc);
				if (f.screen) {
					reachedScreen = true;
					break;
				}
			}
			report.tabToScreen = { reachedScreen, order };
			if (reachedScreen) {
				await page.keyboard.press("Tab");
				await sleep(200);
				const left = !(await page.evaluate(() => !!document.activeElement?.closest("[data-stage]")));
				await page.keyboard.press("Shift+Tab");
				await sleep(200);
				report.tabLeavesScreen = left;
				expect(left, `${name} walk: Tab leaves the screen (a keyboard user is not trapped there)`);
			} else {
				report.tabLeavesScreen = "the screen takes no tab stop";
				expect(!reachedScreen && stage.focused, `${name} walk: the screen is not a tab stop (tabindex ${stage.tabindex}), so the Tab order runs past it; Start hands it the focus: ${stage.focused}`);
			}
			// With the focus on the screen the PC has the keyboard, and Tab is the PC's. Say whether it is (information), then leave with Shift+Esc and check Tab goes on from the toolbar.
			await page.evaluate(() => ((document.querySelector("[data-stage]") as HTMLElement).focus(), 0));
			const onScreen = () => page.evaluate(() => !!document.activeElement?.closest("[data-stage]"));
			await page.keyboard.press("Tab");
			report.tabLeavesScreenWithTab = !(await onScreen());
			await page.evaluate(() => (document.querySelector("[data-stage]") as HTMLElement).focus());
			await page.keyboard.press("Shift+Escape");
			await sleep(200);
			const onToolbar = await page.evaluate(() => !!document.activeElement?.closest('[role="toolbar"]'));
			expect(onToolbar, `${name} walk: Shift+Esc on the screen gives the focus to the toolbar`);
			const sayLine = await page.evaluate(() => document.querySelector("#player-status, [data-status]")?.textContent ?? "");
			expect(/keyboard is back on the page/.test(sayLine), `${name} walk: the status line says so: "${sayLine}"`);
			let moved = 0;
			for (let i = 0; i < 3; i++) {
				const was = await page.evaluate(() => (document.activeElement as HTMLElement | null)?.outerHTML.slice(0, 80));
				await page.keyboard.press("Tab");
				const now = await page.evaluate(() => (document.activeElement as HTMLElement | null)?.outerHTML.slice(0, 80));
				if (was !== now) moved++;
			}
			report.tabAfterShiftEsc = moved;
			expect(moved === 3, `${name} walk: three Tabs after Shift+Esc move the focus three times (${moved})`);
			// And back: Shift+Esc from the page (here a fold's heading) gives the screen the keyboard.
			await page.evaluate(() => (document.querySelector(".about summary, .try-about summary") as HTMLElement).focus());
			await page.keyboard.press("Shift+Escape");
			await sleep(200);
			expect(await onScreen(), `${name} walk: Shift+Esc from the page gives the PC the keyboard`);
			await page.keyboard.press("Shift+Escape");
			await sleep(200);
			expect(!(await onScreen()), `${name} walk: Shift+Esc again takes it back`);
			// Full screen by keyboard: the button takes Enter and the page is full screen; leaving it (headless Chromium ignores an Esc from the harness) puts the page back.
			const full = page.locator("[data-fullscreen]");
			if (await full.isVisible()) {
				await full.focus();
				await page.keyboard.press("Enter");
				await sleep(700);
				const entered = await page.evaluate(() => !!document.fullscreenElement);
				report.fullscreenEntered = entered;
				// Headless Firefox does not grant full screen to a page: the press is made and the page stays as it was, which is noted, not failed.
				expect(entered || browserName === "firefox", `${name} walk: Enter on Full screen makes the screen full screen${entered ? "" : " (not granted in this browser)"}`);
				await page.evaluate(() => (document.fullscreenElement ? document.exitFullscreen() : undefined)).catch(() => undefined);
				await sleep(500);
				expect(!(await page.evaluate(() => !!document.fullscreenElement)), `${name} walk: the page leaves full screen`);
			}
		}
	} finally {
		await browser.close();
	}
	return report;
}

const walks: Record<string, unknown> = {};
for (const name of wanted) {
	console.log("== " + name);
	for (const size of quick ? (["desktop"] as const) : (["desktop", "phone"] as const)) await axeCase(name, size);
	walks[name] = await walk(name);
}

fs.writeFileSync(path.join(outDir, `a11y-${browserName}.json`), JSON.stringify({ browserName, axeRuns, violations: results, needsReview, walks, failures }, null, 1));
console.log(`${browserName}: ${axeRuns} axe runs, ${Object.keys(results).length} states with violations, ${failures.length} failures`);
if (failures.length > 0) process.exit(1);
