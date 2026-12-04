// The rules for a paste into the PC that stops moving: what has really reached the PC, when the page gives up, and when a formatted copy goes as plain
// text. Pure functions, so bun test covers them; host-link.js holds the state and acts on the answers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/** No packet left the queue and no credit came back for this long: the PC is not reading. */
export const PASTE_IDLE_MS = 8000;
/** A paste that keeps moving may still run this long in all. */
export const PASTE_MAX_MS = 120000;
/** A formatted part (HTML or rich text) over this many characters is left behind: the link carries about one 4 KB packet per round trip. */
export const RICH_MAX = 128 * 1024;

/** Bytes the PC has credited back: what has really reached it (the library counts written bytes, up to one window ahead). */
export function ackedBytes(stats) {
	return stats ? Math.max(0, stats.bytesOut - stats.credit.outstanding) : 0;
}

/** The library's fraction (bytes written) scaled to the share of those bytes the PC has credited. `sent0` is the byte count when the paste began. */
export function ackedProgress(progress, sent0, stats) {
	if (!stats) return progress;
	const written = stats.bytesOut - sent0;
	if (written <= 0) return 0;
	return progress * Math.max(0, Math.min(1, (ackedBytes(stats) - sent0) / written));
}

/**
 * Whether a paste in flight should be given up now: `"idle"`, `"slow"` or null. `paste` is { startedAt, moved, movedAt }, updated here. Movement is a
 * packet leaving the queue or a credit coming back; a `hello` sent again moves the byte count and is neither.
 */
export function pasteVerdict(paste, stats, now) {
	const moved = stats.queued + ":" + stats.credit.outstanding;
	if (moved !== paste.moved) {
		paste.moved = moved;
		paste.movedAt = now;
	}
	if (now - paste.movedAt >= PASTE_IDLE_MS) return "idle";
	if (now - paste.startedAt >= PASTE_MAX_MS) return "slow";
	return null;
}

/** The copy with its formatted parts taken off when they are over the limit and the plain text can go alone. `plain` says that it happened. */
export function plainIfLarge(content) {
	if (content.text && ((content.html || "").length > RICH_MAX || (content.rtf || "").length > RICH_MAX)) return { content: { ...content, html: undefined, rtf: undefined }, plain: true };
	return { content, plain: false };
}

export const WORDS = {
	idle: "The PC stopped answering, so the paste was cancelled. Nothing was changed there. Try again in a moment.",
	slow: "The paste was taking too long, so it was cancelled. Nothing was changed in the PC. Try a smaller piece.",
	plain: "Sent as plain text: the formatting was too large for the link to the PC.",
};
