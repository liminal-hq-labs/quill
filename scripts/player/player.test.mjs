// Tests for the player shell (site/js/player.js) on a small stand-in for the browser's DOM.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";

await import("../../site/js/player.js");
const { toolbar, drawer, tips, status, cover, icons } = globalThis.QuillPlayer;
const here = fileURLToPath(new URL(".", import.meta.url));

// A tree of elements with attributes, events that bubble, focus, and the handful of selectors the shell uses: tag, .class, [attr],
// [attr="value"], compounds of those, and comma lists.
class Node {
	constructor(tag, doc) {
		this.tag = tag;
		this.ownerDocument = doc;
		this.attrs = new Map();
		this.children = [];
		this.parentNode = null;
		this.listeners = new Map();
		this.hidden = false;
		this.disabled = false;
		this.style = {};
		this._text = "";
	}
	// Keeps a failed assertion from printing the whole tree (nodes point at their parents and at the document).
	[Symbol.for("nodejs.util.inspect.custom")]() {
		return "<" + this.tag + "#" + this.getAttribute("id") + ">";
	}
	get firstElementChild() {
		return this.children.find((c) => c.tag !== "#text") || null;
	}
	get textContent() {
		return this.children.length ? this.children.map((c) => c.textContent).join("") : this._text;
	}
	set textContent(value) {
		this.children = [];
		this._text = String(value);
	}
	setAttribute(name, value) {
		this.attrs.set(name, String(value));
	}
	getAttribute(name) {
		return this.attrs.has(name) ? this.attrs.get(name) : null;
	}
	removeAttribute(name) {
		this.attrs.delete(name);
	}
	hasAttribute(name) {
		return this.attrs.has(name);
	}
	appendChild(child) {
		child.parentNode = this;
		this.children.push(child);
		return child;
	}
	contains(node) {
		for (let n = node; n; n = n.parentNode) if (n === this) return true;
		return false;
	}
	matches(selector) {
		return selector.split(",").some((part) => {
			const text = part.trim();
			const tag = /^[a-z][a-z0-9]*/.exec(text);
			if (tag && tag[0] !== this.tag) return false;
			for (const match of text.matchAll(/\.([\w-]+)|\[([\w-]+)(?:=(?:"([^"]*)"|([^\]]*)))?\]/g)) {
				if (match[1]) {
					if (!(this.getAttribute("class") || "").split(/\s+/).includes(match[1])) return false;
				} else if (!this.hasAttribute(match[2])) return false;
				else if (match[3] !== undefined && this.getAttribute(match[2]) !== match[3]) return false;
			}
			return true;
		});
	}
	closest(selector) {
		for (let n = this; n && n.tag; n = n.parentNode) if (n.matches && n.matches(selector)) return n;
		return null;
	}
	querySelectorAll(selector) {
		const found = [];
		const walk = (node) => {
			for (const child of node.children) {
				if (child.tag === "#text") continue;
				if (child.matches(selector)) found.push(child);
				walk(child);
			}
		};
		walk(this);
		return found;
	}
	querySelector(selector) {
		return this.querySelectorAll(selector)[0] || null;
	}
	addEventListener(type, fn) {
		if (!this.listeners.has(type)) this.listeners.set(type, []);
		this.listeners.get(type).push(fn);
	}
	dispatch(type, props = {}, { bubbles = true } = {}) {
		const event = { type, target: this, defaultPrevented: false, stopped: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() { this.stopped = true; }, ...props };
		const path = [];
		for (let n = this; n; n = bubbles ? n.parentNode : null) path.push(n);
		if (bubbles && !path.includes(this.ownerDocument)) path.push(this.ownerDocument);
		for (const node of path) {
			for (const fn of node.listeners.get(type) || []) fn(event);
			if (event.stopped) break;
		}
		return event;
	}
	focus() {
		const doc = this.ownerDocument;
		const before = doc.activeElement;
		if (before === this) return;
		if (before) before.dispatch("focusout", { relatedTarget: this });
		doc.activeElement = this;
		this.dispatch("focusin", { relatedTarget: before });
	}
	click() {
		return this.dispatch("click");
	}
	press(key, props = {}) {
		return this.dispatch("keydown", { key, ...props });
	}
}

function makeDocument({ storage } = {}) {
	const timers = [];
	const win = { innerWidth: 1280, localStorage: storage, setTimeout: (fn, ms) => timers.push({ fn, ms }), clearTimeout() {}, addEventListener() {} };
	const doc = new Node("#document", null);
	doc.ownerDocument = doc;
	doc.defaultView = win;
	doc.activeElement = null;
	doc.createElement = (tag) => new Node(tag, doc);
	doc.timers = timers;
	return doc;
}

// h("button", { id: "start", hidden: true }, child, ...) builds a node; hidden and disabled are properties as in the browser.
function h(doc, tag, attrs = {}, ...children) {
	const node = new Node(tag, doc);
	for (const [name, value] of Object.entries(attrs)) {
		if (name === "hidden" || name === "disabled") node[name] = value;
		else node.setAttribute(name, value);
	}
	for (const child of children) node.appendChild(typeof child === "string" ? Object.assign(new Node("#text", doc), { _text: child }) : child);
	return node;
}

// A player with the groups of a ReactOS page: power, sound, clipboard, view, more; every panel closed.
function player(overrides = {}) {
	const doc = makeDocument(overrides);
	const b = (id, extra = {}) => h(doc, "button", { id, ...extra });
	const panel = (id, ...items) => h(doc, "div", { id, role: "dialog", class: "qp-pop", hidden: true }, ...items);
	doc.start = b("start");
	doc.power = b("power", { "aria-controls": "p-power", "aria-expanded": "false", hidden: true });
	doc.sound = b("sound", { "aria-controls": "p-sound", "aria-expanded": "false", hidden: true });
	doc.clip = b("clip", { "aria-controls": "p-clip", "aria-expanded": "false", hidden: true });
	doc.full = b("full", { hidden: true });
	doc.help = b("help", { "data-drawer-open": "help" });
	doc.settings = b("settings", { "data-drawer-open": "settings" });
	doc.popPower = panel("p-power", b("m-shutdown", { disabled: true }), b("m-restart"), b("m-stop"));
	doc.popSound = panel("p-sound", b("s-on"), b("s-mic"));
	doc.popClip = panel("p-clip", b("m-copy"), b("m-paste", { "data-autofocus": "" }));
	doc.groups = {
		power: h(doc, "div", { class: "qp-group", "data-group": "power" }, doc.start, doc.power, doc.popPower),
		sound: h(doc, "div", { class: "qp-group", "data-group": "sound" }, doc.sound, doc.popSound),
		clipboard: h(doc, "div", { class: "qp-group", "data-group": "clipboard" }, doc.clip, doc.popClip),
		view: h(doc, "div", { class: "qp-group", "data-group": "view" }, doc.full),
		more: h(doc, "div", { class: "qp-group", "data-group": "more" }, doc.help, doc.settings),
	};
	doc.bar = h(doc, "div", { role: "toolbar" }, ...Object.values(doc.groups));
	doc.stage = h(doc, "div", { id: "stage", tabindex: "0" });
	doc.root = h(doc, "section", { class: "qp" }, doc.bar, doc.stage);
	doc.appendChild(doc.root);
	return doc;
}

const stops = (doc) => [...doc.bar.querySelectorAll("button")].filter((el) => !el.closest('[role="dialog"]') && el.getAttribute("tabindex") === "0").map((el) => el.getAttribute("id"));
const hidden = (doc) => Object.entries(doc.groups).filter(([, g]) => g.hidden).map(([name]) => name);
const running = (doc) => {
	for (const button of [doc.start]) button.hidden = true;
	for (const button of [doc.power, doc.sound, doc.clip, doc.full]) button.hidden = false;
};

test("empty groups are hidden, and come back when a control does", () => {
	const doc = player();
	const bar = toolbar(doc.root);
	assert.deepEqual(hidden(doc), ["sound", "clipboard", "view"]);
	running(doc);
	bar.refresh();
	assert.deepEqual(hidden(doc), []);
	doc.sound.hidden = true;
	bar.refresh();
	assert.deepEqual(hidden(doc), ["sound"]);
});

test("a group's panel buttons do not keep it drawn, and the first drawn group is marked", () => {
	const doc = player();
	toolbar(doc.root);
	assert.equal(doc.groups.power.hasAttribute("data-first"), true);
	assert.equal(doc.groups.more.hasAttribute("data-first"), false);
	doc.start.hidden = true;
	toolbar(doc.root);
	assert.equal(doc.groups.power.hidden, true);
	assert.equal(doc.groups.more.hasAttribute("data-first"), true);
});

test("one roving tab stop, moved by the arrow keys, Home and End, skipping hidden and disabled controls", () => {
	const doc = player();
	running(doc);
	doc.sound.disabled = true;
	const bar = toolbar(doc.root);
	assert.deepEqual(stops(doc), ["power"]);
	assert.equal(doc.sound.getAttribute("tabindex"), "-1");
	doc.power.focus();
	doc.power.press("ArrowRight");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.clip.getAttribute("id"), "the disabled Sound is skipped");
	assert.deepEqual(stops(doc), ["clip"]);
	doc.clip.press("End");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.settings.getAttribute("id"));
	doc.settings.press("ArrowRight");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.power.getAttribute("id"), "wraps to the first");
	doc.power.press("ArrowLeft");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.settings.getAttribute("id"), "wraps to the last");
	doc.settings.press("Home");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.power.getAttribute("id"));
	assert.equal(stops(doc).length, 1);
	bar.refresh();
	assert.deepEqual(stops(doc), ["power"], "refresh keeps the stop");
});

test("the stop follows focus, and moves when its control goes away", () => {
	const doc = player();
	running(doc);
	const bar = toolbar(doc.root);
	doc.full.focus();
	assert.deepEqual(stops(doc), ["full"]);
	doc.full.hidden = true;
	bar.refresh();
	assert.deepEqual(stops(doc), ["power"], "falls back to the first control left");
});

test("Start is the stop before the PC runs", () => {
	const doc = player();
	toolbar(doc.root);
	assert.deepEqual(stops(doc), ["start"]);
});

test("a panel opens on click, takes focus on its first enabled item, and the button says so", () => {
	const doc = player();
	running(doc);
	const bar = toolbar(doc.root);
	doc.power.click();
	assert.equal(doc.popPower.hidden, false);
	assert.equal(doc.power.getAttribute("aria-expanded"), "true");
	assert.equal(doc.activeElement.getAttribute("id"), "m-restart", "the disabled first item is skipped");
	assert.equal(typeof bar.close, "function");
});

test("data-autofocus picks the item that takes focus", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.clip.click();
	assert.equal(doc.activeElement.getAttribute("id"), "m-paste");
});

test("Esc closes the panel, returns focus to its button and does not reach the page", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	let reached = 0;
	doc.addEventListener("keydown", () => reached++);
	doc.sound.click();
	const event = doc.activeElement.press("Escape");
	assert.equal(doc.popSound.hidden, true);
	assert.equal(doc.sound.getAttribute("aria-expanded"), "false");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.sound.getAttribute("id"));
	assert.equal(event.defaultPrevented, true);
	assert.equal(reached, 0, "the emulator never sees that Esc");
	doc.sound.press("Escape");
	assert.equal(reached, 1, "with nothing open, Esc passes on");
});

test("a click outside closes the panel without moving focus; a click inside does not", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.sound.click();
	doc.popSound.querySelector("button").click();
	assert.equal(doc.popSound.hidden, false);
	doc.stage.focus();
	doc.stage.click();
	assert.equal(doc.popSound.hidden, true);
	assert.equal(doc.sound.getAttribute("aria-expanded"), "false");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.stage.getAttribute("id"), "focus stays where the click put it");
});

test("only one panel is open at a time, and the same button closes its own", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.power.click();
	doc.clip.click();
	assert.equal(doc.popPower.hidden, true);
	assert.equal(doc.power.getAttribute("aria-expanded"), "false");
	assert.equal(doc.popClip.hidden, false);
	doc.clip.click();
	assert.equal(doc.popClip.hidden, true);
});

test("a click on another toolbar button closes the open panel", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.power.click();
	doc.full.click();
	assert.equal(doc.popPower.hidden, true);
});

test("moving along the toolbar with the arrows closes the open panel", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.power.click();
	doc.power.focus();
	doc.power.press("ArrowRight");
	assert.equal(doc.popPower.hidden, true);
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.sound.getAttribute("id"));
});

test("a panel whose button goes away or is disabled closes", () => {
	const doc = player();
	running(doc);
	const bar = toolbar(doc.root);
	doc.sound.click();
	doc.sound.hidden = true;
	bar.refresh();
	assert.equal(doc.popSound.hidden, true);
	assert.equal(doc.sound.getAttribute("aria-expanded"), "false");
});

test("a panel that would run off the right edge is aligned to its button's right", () => {
	const doc = player();
	running(doc);
	toolbar(doc.root);
	doc.popClip.getBoundingClientRect = () => ({ right: 1400 });
	doc.clip.click();
	assert.equal(doc.popClip.getAttribute("data-align"), "end");
	doc.clip.click();
	doc.popClip.getBoundingClientRect = () => ({ right: 600 });
	doc.clip.click();
	assert.equal(doc.popClip.hasAttribute("data-align"), false);
});

test("a disabled or hidden panel button does not open", () => {
	const doc = player();
	const bar = toolbar(doc.root);
	assert.equal(bar.open(doc.power), undefined);
	assert.equal(doc.popPower.hidden, true);
});

test("Help and Settings buttons open the drawer on their tab and close the open panel", () => {
	const doc = player();
	running(doc);
	const calls = [];
	toolbar(doc.root, { drawer: { open: (name, from) => calls.push([name, from.getAttribute("id")]) } });
	doc.power.click();
	doc.settings.click();
	doc.help.click();
	assert.deepEqual(calls, [["settings", "settings"], ["help", "help"]]);
	assert.equal(doc.popPower.hidden, true);
});

// The drawer: a dialog with two tabs, a close button, and a few controls in each panel.
function drawerDoc() {
	const doc = player();
	const b = (id, extra = {}) => h(doc, "button", { id, type: "button", ...extra });
	doc.tabSettings = b("tab-settings", { role: "tab", "data-tab": "settings", "aria-controls": "panel-settings", "aria-selected": "true" });
	doc.tabHelp = b("tab-help", { role: "tab", "data-tab": "help", "aria-controls": "panel-help", "aria-selected": "false" });
	doc.tabHelp._text = "Help";
	doc.tabSettings._text = "Settings";
	doc.close = b("close", { "data-drawer-close": "" });
	doc.title = h(doc, "h2", { "data-drawer-title": "" });
	doc.field = b("field");
	doc.last = b("last");
	doc.panelSettings = h(doc, "div", { id: "panel-settings", role: "tabpanel" }, doc.field, doc.last);
	doc.panelHelp = h(doc, "div", { id: "panel-help", role: "tabpanel", hidden: true }, b("link"));
	doc.dialog = h(doc, "dialog", {}, doc.title, doc.close, h(doc, "div", { role: "tablist" }, doc.tabSettings, doc.tabHelp), doc.panelSettings, doc.panelHelp);
	doc.dialog.open = false;
	doc.dialog.showModal = () => { doc.dialog.open = true; doc.modal = (doc.modal || 0) + 1; };
	doc.dialog.close = () => { doc.dialog.open = false; doc.dialog.dispatch("close", {}, { bubbles: false }); };
	doc.appendChild(doc.dialog);
	return doc;
}

test("the drawer opens modal on the asked tab with focus on it, and the title follows", () => {
	const doc = drawerDoc();
	const control = drawer(doc.dialog);
	control.open("help", doc.help);
	assert.equal(doc.modal, 1);
	assert.equal(doc.tabHelp.getAttribute("aria-selected"), "true");
	assert.equal(doc.tabSettings.getAttribute("aria-selected"), "false");
	assert.equal(doc.panelHelp.hidden, false);
	assert.equal(doc.panelSettings.hidden, true);
	assert.equal(doc.title.textContent, "Help");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.tabHelp.getAttribute("id"));
	assert.equal(doc.tabHelp.getAttribute("tabindex"), "0");
	assert.equal(doc.tabSettings.getAttribute("tabindex"), "-1");
});

test("clicking a tab switches panels; arrows, Home and End move between tabs", () => {
	const doc = drawerDoc();
	drawer(doc.dialog).open("settings", doc.settings);
	doc.tabHelp.click();
	assert.equal(doc.panelHelp.hidden, false);
	assert.equal(doc.title.textContent, "Help");
	doc.tabHelp.focus();
	doc.tabHelp.press("ArrowRight");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.tabSettings.getAttribute("id"), "wraps");
	assert.equal(doc.panelSettings.hidden, false);
	doc.tabSettings.press("End");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.tabHelp.getAttribute("id"));
	doc.tabHelp.press("Home");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.tabSettings.getAttribute("id"));
});

test("Tab is trapped in the drawer, both ways, ignoring controls in hidden panels and tabs that are not selected", () => {
	const doc = drawerDoc();
	drawer(doc.dialog).open("settings", doc.settings);
	doc.last.focus();
	let event = doc.last.press("Tab");
	assert.equal(event.defaultPrevented, true);
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.close.getAttribute("id"), "wraps to the first, the close button");
	event = doc.close.press("Tab", { shiftKey: true });
	assert.equal(event.defaultPrevented, true);
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.last.getAttribute("id"), "and back to the last");
	doc.tabSettings.focus();
	event = doc.tabSettings.press("Tab");
	assert.equal(event.defaultPrevented, false, "in the middle the browser moves on its own");
	doc.activeElement = doc.stage;
	event = doc.dialog.press("Tab");
	assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.close.getAttribute("id"), "focus that escaped is pulled back");
});

test("Esc, the close button and a click on the backdrop close the drawer, and focus goes back to the opener", () => {
	for (const how of ["Escape", "button", "backdrop"]) {
		const doc = drawerDoc();
		drawer(doc.dialog).open("settings", doc.settings);
		if (how === "Escape") doc.field.press("Escape");
		else if (how === "button") doc.close.click();
		else doc.dialog.click();
		assert.equal(doc.dialog.open, false, how);
		assert.equal(doc.activeElement && doc.activeElement.getAttribute("id"), doc.settings.getAttribute("id"), how);
	}
});

test("a click on the drawer's own content does not close it", () => {
	const doc = drawerDoc();
	drawer(doc.dialog).open("settings", doc.settings);
	doc.field.click();
	assert.equal(doc.dialog.open, true);
});

// Tips.
function tipCard(doc) {
	const part = (attr) => h(doc, attr === "text" ? "p" : attr === "count" ? "span" : "button", { ["data-tip-" + attr]: "" });
	const card = h(doc, "aside", { hidden: true }, part("text"), part("count"), part("next"), part("hide"));
	doc.appendChild(card);
	return card;
}
const memory = () => {
	const data = new Map();
	return { data, getItem: (key) => (data.has(key) ? data.get(key) : null), setItem: (key, value) => data.set(key, String(value)), removeItem: (key) => data.delete(key) };
};
const cardText = (card) => card.querySelector("[data-tip-text]").textContent;
const cardCount = (card) => card.querySelector("[data-tip-count]").textContent;
const LIST = ["First `Esc` tip", { text: "After a click", after: "screen" }, "Third", "Last"];

test("tips: the card stays hidden until running, then shows the first, in order, wrapping", () => {
	const doc = makeDocument();
	const card = tipCard(doc);
	const control = tips(card, LIST, "k", { storage: memory() });
	assert.equal(card.hidden, true);
	control.setActive(true);
	assert.equal(card.hidden, false);
	assert.equal(cardText(card), "First Esc tip");
	assert.equal(cardCount(card), "Tip 1 of 3", "the tip that waits for a click is not counted yet");
	card.querySelector("[data-tip-next]").click();
	assert.equal(cardText(card), "Third");
	assert.equal(cardCount(card), "Tip 2 of 3");
	control.next();
	assert.equal(cardText(card), "Last");
	control.next();
	assert.equal(cardText(card), "First Esc tip", "wraps");
	control.setActive(false);
	assert.equal(card.hidden, true);
});

test("tips: a tip that waits joins the list in its place when its moment comes, and the current tip stays", () => {
	const doc = makeDocument();
	const card = tipCard(doc);
	const control = tips(card, LIST, "k", { storage: memory() });
	control.setActive(true);
	control.next();
	assert.equal(cardText(card), "Third");
	control.ready("screen");
	assert.equal(cardText(card), "Third", "what the visitor is reading does not change under them");
	assert.equal(cardCount(card), "Tip 3 of 4");
	control.ready("screen");
	assert.equal(cardCount(card), "Tip 3 of 4", "twice is the same");
});

test("tips: `code` becomes a kbd node, and no markup is ever parsed", () => {
	const doc = makeDocument();
	const card = tipCard(doc);
	const control = tips(card, ["Press `Ctrl`+`C` <b>now</b>"], "k", { storage: memory() });
	control.setActive(true);
	const body = card.querySelector("[data-tip-text]");
	assert.deepEqual(body.children.map((c) => c.tag), ["span", "kbd", "span", "kbd", "span"]);
	assert.equal(body.children[1].textContent, "Ctrl");
	assert.equal(body.children[4].textContent, " <b>now</b>");
});

test("tips: with one tip there is no Next, and the count says so", () => {
	const doc = makeDocument();
	const card = tipCard(doc);
	const control = tips(card, ["Only"], "k", { storage: memory(), format: (n, total) => `${n}/${total}` });
	control.setActive(true);
	assert.equal(card.querySelector("[data-tip-next]").hidden, true);
	assert.equal(cardCount(card), "1/1");
});

test("tips: Hide hides the card, remembers it under the key, calls onHide, and a new card stays hidden", () => {
	const doc = makeDocument();
	const store = memory();
	let said = 0;
	const card = tipCard(doc);
	const control = tips(card, LIST, "quill-try-tips", { storage: store, onHide: () => said++ });
	control.setActive(true);
	card.querySelector("[data-tip-hide]").click();
	assert.equal(card.hidden, true);
	assert.equal(store.data.get("quill-try-tips"), "hidden");
	assert.equal(said, 1);
	const again = tips(tipCard(doc), LIST, "quill-try-tips", { storage: store });
	again.setActive(true);
	assert.equal(doc.children.at(-1).hidden, true, "a later visit still has them hidden");
	again.show();
	assert.equal(doc.children.at(-1).hidden, false);
	assert.equal(store.data.has("quill-try-tips"), false, "Show the tips again forgets the choice");
	assert.equal(cardText(doc.children.at(-1)), "First Esc tip", "and starts at the first");
});

test("tips: storage that throws, or none, costs nothing but the memory", () => {
	const broken = { getItem() { throw new Error("blocked"); }, setItem() { throw new Error("blocked"); }, removeItem() { throw new Error("blocked"); } };
	for (const storage of [broken, null]) {
		const doc = makeDocument();
		const card = tipCard(doc);
		const control = tips(card, LIST, "k", { storage });
		control.setActive(true);
		assert.equal(card.hidden, false);
		card.querySelector("[data-tip-hide]").click();
		assert.equal(card.hidden, true, "hidden for this visit");
		control.show();
		assert.equal(card.hidden, false);
	}
});

test("tips: with no storage option the page's localStorage is used, and a throwing getter is survived", () => {
	const doc = makeDocument();
	const saved = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	Object.defineProperty(globalThis, "localStorage", { configurable: true, get() { throw new Error("denied"); } });
	try {
		const card = tipCard(doc);
		const control = tips(card, LIST, "k");
		control.setActive(true);
		assert.equal(card.hidden, false);
	} finally {
		if (saved) Object.defineProperty(globalThis, "localStorage", saved);
		else delete globalThis.localStorage;
	}
});

// Status and cover.
test("status: say sets the line, echo shows a result then restores it, and say wins over a pending echo", () => {
	const doc = makeDocument();
	const line = h(doc, "p", {});
	doc.appendChild(line);
	const timers = [];
	const realSet = globalThis.setTimeout;
	const realClear = globalThis.clearTimeout;
	const cleared = [];
	globalThis.setTimeout = (fn, ms) => timers.push({ fn, ms }) && timers.length;
	globalThis.clearTimeout = (id) => cleared.push(id);
	try {
		const control = status(line);
		assert.equal(line.getAttribute("role"), "status");
		control.say("Running.");
		control.echo("Copied to your computer.");
		assert.equal(line.textContent, "Copied to your computer.");
		assert.equal(timers[0].ms, 5000);
		timers[0].fn();
		assert.equal(line.textContent, "Running.");
		control.echo("Pasted.");
		control.say("Stopped.");
		assert.equal(line.textContent, "Stopped.");
		assert.ok(cleared.length >= 1, "the pending echo is cancelled");
		control.echo("Later.", 900);
		assert.equal(timers.at(-1).ms, 900);
	} finally {
		globalThis.setTimeout = realSet;
		globalThis.clearTimeout = realClear;
	}
});

test("cover: shows one card, hides the rest, and hides the layer when none matches", () => {
	const doc = makeDocument();
	const cards = ["idle", "loading", "error"].map((name) => h(doc, "div", { "data-cover-state": name, hidden: true }));
	const bar = h(doc, "div", { role: "progressbar" }, h(doc, "span"));
	cards[1].appendChild(bar);
	const text = h(doc, "p", { "data-cover-progress": "" });
	cards[1].appendChild(text);
	const layer = h(doc, "div", { "data-cover": "" }, ...cards);
	const stage = h(doc, "div", {}, layer);
	doc.appendChild(stage);
	const control = cover(stage);
	assert.equal(control.show("idle"), true);
	assert.deepEqual(cards.map((c) => c.hidden), [false, true, true]);
	assert.equal(layer.hidden, false);
	control.show("error");
	assert.deepEqual(cards.map((c) => c.hidden), [true, true, false]);
	assert.equal(control.show("running"), false);
	assert.equal(layer.hidden, true);
	assert.deepEqual(cards.map((c) => c.hidden), [true, true, true]);
	control.show("loading");
	control.progress(0.375, "6 of 16 MB");
	assert.equal(bar.getAttribute("aria-valuenow"), "38");
	assert.equal(bar.firstElementChild.style.width, "38%");
	assert.equal(bar.hasAttribute("data-indeterminate"), false);
	assert.equal(text.textContent, "6 of 16 MB");
	control.progress(null);
	assert.equal(bar.hasAttribute("data-indeterminate"), true);
	assert.equal(bar.hasAttribute("aria-valuenow"), false);
	assert.equal(bar.firstElementChild.style.width, "");
	assert.equal(text.textContent, "6 of 16 MB", "no label given leaves the words alone");
});

// The icons and the stylesheet.
test("icons: the sprite defines every symbol the fixture uses, and ensure injects it once", () => {
	const sprite = icons.sprite();
	const ids = new Set([...sprite.matchAll(/<symbol id="(i-[\w-]+)"/g)].map((m) => m[1]));
	const fixture = fs.readFileSync(here + "fixture.html", "utf8");
	const used = new Set([...fixture.matchAll(/href="#(i-[\w-]+)"/g)].map((m) => m[1]));
	assert.ok(used.size >= 15);
	for (const id of used) assert.ok(ids.has(id), id + " is in the sprite");
	assert.ok(!/ S\/>/.test(sprite), "every stroke shorthand is expanded");
	const doc = makeDocument();
	doc.body = { html: "", insertAdjacentHTML(where, html) { this.html += html; } };
	doc.getElementById = (id) => (doc.body.html.includes('id="' + id + '"') ? {} : null);
	assert.equal(icons.ensure(doc), true);
	assert.equal(icons.ensure(doc), false);
	assert.equal(icons.ensure(null), false);
});

test("css: motion exists only where reduced motion is not asked for, and every colour is a token", () => {
	const css = fs.readFileSync(here + "../../site/css/player.css", "utf8");
	let rest = css;
	for (;;) {
		const at = rest.indexOf("@media (prefers-reduced-motion:no-preference){");
		if (at < 0) break;
		let depth = 0;
		let end = at;
		for (let i = rest.indexOf("{", at); i < rest.length; i++) {
			if (rest[i] === "{") depth++;
			if (rest[i] === "}" && --depth === 0) {
				end = i + 1;
				break;
			}
		}
		rest = rest.slice(0, at) + rest.slice(end);
	}
	assert.ok(css.length > rest.length, "there is a no-preference block");
	assert.ok(!/transition\s*:/.test(rest), "no transition outside it");
	const animations = [...rest.matchAll(/animation\s*:\s*([^;}]+)/g)].map((m) => m[1]);
	assert.deepEqual(animations, ["qp-tip 0.01s 0.5s both".replace("0.01s", ".01s").replace("0.5s", ".5s")], "the only other animation is the tooltip's 10 ms reveal after its delay");
	assert.ok(/prefers-reduced-motion:no-preference\)\{\.qp-meter\[data-indeterminate\] span\{animation:/.test(css), "the stripe moves only when motion is allowed");
});

test("css: the budgets hold", () => {
	assert.ok(fs.statSync(here + "../../site/css/player.css").size <= 10 * 1024);
	assert.ok(fs.statSync(here + "../../site/js/player.js").size <= 14 * 1024);
});

test("css: every class the fixture and script use is prefixed, so the pages' own styles never meet them", () => {
	const css = fs.readFileSync(here + "../../site/css/player.css", "utf8");
	const classes = new Set([...css.matchAll(/\.([a-z][\w-]*)/g)].map((m) => m[1]).filter((name) => !/^\d/.test(name)));
	for (const name of classes) assert.ok(name.startsWith("qp-") || name === "qp", name);
});
