// The Try Quill page's controls that sit in panels of the player shell: the display choice, and Restart.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { Page } from "playwright-core";

// Chooses the display (gfx, g16 or text) before Start. The radios live in the Display panel; on a page that still has them in the open
// (the page before the shell), they are checked where they are.
export async function pickMode(page: Page, key: string): Promise<void> {
	const radio = page.locator(`input[name=mode][value=${key}]`);
	if (await radio.isVisible()) {
		await radio.check();
		return;
	}
	await page.click("[data-display-menu]");
	await radio.check();
	await page.keyboard.press("Escape");
}

// Restart Quill, from the Power panel.
export async function restartQuill(page: Page): Promise<void> {
	await page.click("[data-power-menu]");
	await page.click("[data-restart]");
}
